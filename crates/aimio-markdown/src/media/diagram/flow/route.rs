//! Flowchart 连线路由：端口分配与形状边界、六类路径（直连/相邻弯/多级/同层回边/
//! 自环/平行边）、标签落点、共线压缩。全部几何为 canonical `(cross, primary)` 坐标。

use std::collections::HashMap;

use super::super::parse::Shape;
use super::graph::{EdgeKind, Graph, NodeInfo, Pt};

pub(super) struct Route {
    /// canonical `(cross, primary)` 折线点列（已压缩共线点）。
    pub(super) points: Vec<Pt>,
    pub(super) label_anchor: Pt,
}

struct Ports {
    start: Vec<Pt>,
    end: Vec<Pt>,
    out_idx: Vec<usize>,
    out_total: Vec<usize>,
    in_idx: Vec<usize>,
    in_total: Vec<usize>,
}

pub(super) fn route_edges(g: &Graph) -> Vec<Route> {
    let n = g.nodes.len();
    let m = g.edges.len();
    let ports = allocate_ports(g);

    // 平行边编号只统计同对节点的相邻层正向边（回边/自环不参与折弯错开）。
    let pair_key = |e: &super::graph::EdgeInfo| (e.from.min(e.to), e.from.max(e.to));
    let mut pair_count: HashMap<(usize, usize), usize> = HashMap::new();
    for e in &g.edges {
        if e.kind == EdgeKind::Forward && e.dummies.is_empty() {
            *pair_count.entry(pair_key(e)).or_insert(0) += 1;
        }
    }
    let mut pair_seen: HashMap<(usize, usize), usize> = HashMap::new();
    let mut self_seen = vec![0usize; n];
    let mut back_min = 0usize;
    let mut back_max = 0usize;
    let mut routes = Vec::with_capacity(m);
    for ei in 0..m {
        let e = &g.edges[ei];
        let (pidx, ptotal) = if e.kind == EdgeKind::Forward && e.dummies.is_empty() {
            let key = pair_key(e);
            let pidx = *pair_seen.get(&key).unwrap_or(&0);
            pair_seen.insert(key, pidx + 1);
            (pidx, *pair_count.get(&key).unwrap_or(&1))
        } else {
            (0, 1)
        };
        let route = match e.kind {
            EdgeKind::SelfLoop => route_self(g, ei, &mut self_seen),
            EdgeKind::Back => route_back(g, ei, &mut back_min, &mut back_max),
            EdgeKind::Forward => {
                if !e.dummies.is_empty() {
                    route_multi(g, ei, &ports)
                } else {
                    route_adjacent(g, ei, &ports, pidx, ptotal)
                }
            }
        };
        routes.push(route);
    }
    routes
}

fn allocate_ports(g: &Graph) -> Ports {
    let n = g.nodes.len();
    let m = g.edges.len();
    let mut out_lists: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_lists: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (ei, e) in g.edges.iter().enumerate() {
        if e.kind == EdgeKind::Forward {
            out_lists[e.from].push(ei);
            in_lists[e.to].push(ei);
        }
    }
    let target_cross = |ei: usize| -> f32 {
        let e = &g.edges[ei];
        match e.dummies.first() {
            Some(&d) => g.items[d].cross,
            None => g.nodes[e.to].cross,
        }
    };
    let source_cross = |ei: usize| -> f32 {
        let e = &g.edges[ei];
        match e.dummies.last() {
            Some(&d) => g.items[d].cross,
            None => g.nodes[e.from].cross,
        }
    };
    let mut start = vec![(0.0f32, 0.0f32); m];
    let mut end = vec![(0.0f32, 0.0f32); m];
    let mut out_idx = vec![0usize; m];
    let mut out_total = vec![0usize; m];
    let mut in_idx = vec![0usize; m];
    let mut in_total = vec![0usize; m];
    for u in 0..n {
        let list = &mut out_lists[u];
        list.sort_by(|&a, &b| {
            target_cross(a)
                .partial_cmp(&target_cross(b))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        let total = list.len();
        for (k, &ei) in list.iter().enumerate() {
            out_idx[ei] = k;
            out_total[ei] = total;
            let off = port_offset(&g.nodes[u], k, total);
            start[ei] = port_point(&g.nodes[u], g.horizontal, true, off);
        }
    }
    for v in 0..n {
        let list = &mut in_lists[v];
        list.sort_by(|&a, &b| {
            source_cross(a)
                .partial_cmp(&source_cross(b))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        let total = list.len();
        for (k, &ei) in list.iter().enumerate() {
            in_idx[ei] = k;
            in_total[ei] = total;
            let off = port_offset(&g.nodes[v], k, total);
            end[ei] = port_point(&g.nodes[v], g.horizontal, false, off);
        }
    }
    Ports {
        start,
        end,
        out_idx,
        out_total,
        in_idx,
        in_total,
    }
}

fn port_offset(node: &NodeInfo, k: usize, total: usize) -> f32 {
    if total <= 1 {
        return 0.0;
    }
    let side_len = node.cross_size;
    let usable = match node.shape {
        Shape::Diamond => side_len * 0.44,
        Shape::Circle | Shape::DoubleCircle => side_len * 0.50,
        Shape::Hexagon | Shape::Stadium | Shape::Cylinder => {
            (side_len - 16.0).min(side_len * 0.56).max(0.0)
        }
        _ => (side_len - 18.0).min(side_len * 0.64).max(0.0),
    };
    let step = (usable / (total - 1) as f32).min(26.0);
    (k as f32 - (total - 1) as f32 / 2.0) * step
}

/// 节点朝向侧的端口点（canonical）：沿交叉轴偏移 `off`，主轴按形状边界求交点。
fn port_point(node: &NodeInfo, horizontal: bool, outgoing: bool, off: f32) -> Pt {
    let max_half = (node.cross_size / 2.0).max(1.0);
    let off = off.clamp(-max_half, max_half);
    let t = (off.abs() / max_half).clamp(0.0, 1.0);
    let fin_w = if horizontal {
        node.primary_size
    } else {
        node.cross_size
    };
    let fin_h = if horizontal {
        node.cross_size
    } else {
        node.primary_size
    };
    let dp = match node.shape {
        Shape::Diamond => (node.primary_size / 2.0) * (1.0 - t),
        Shape::Circle | Shape::DoubleCircle => {
            let r = fin_w.min(fin_h) / 2.0;
            let d = off.abs().min(r);
            (r * r - d * d).max(0.0).sqrt()
        }
        Shape::Stadium if horizontal => {
            let r = fin_h / 2.0;
            let d = off.abs().min(r);
            (node.primary_size / 2.0 - r).max(0.0) + (r * r - d * d).max(0.0).sqrt()
        }
        Shape::Hexagon if horizontal => {
            // 与 draw_node 的六边形斜边一致。
            let inset = (fin_w * 0.18).min(16.0);
            node.primary_size / 2.0 - inset * t
        }
        Shape::Lean | Shape::LeanLeft | Shape::Trapezoid | Shape::TrapezoidDown if horizontal => {
            let skew = (fin_w * 0.16).min(14.0);
            node.primary_size / 2.0 - skew * 0.5
        }
        _ => node.primary_size / 2.0,
    };
    let primary = node.primary + if outgoing { dp } else { -dp };
    (node.cross + off, primary)
}

fn elbow_inset(span: f32, index: usize, total: usize, going_neg: bool) -> f32 {
    let first = 14.0f32.min(span / 4.0);
    let denom = total.saturating_sub(1).max(1) as f32;
    let step = 7.0f32.min((span / 2.0 - first) / denom);
    let stagger = if total <= 1 {
        0.0
    } else if going_neg {
        index as f32
    } else {
        (total - 1 - index) as f32
    };
    first + stagger * step
}

fn route_self(g: &Graph, ei: usize, seen: &mut [usize]) -> Route {
    let e = &g.edges[ei];
    let k = seen[e.from];
    seen[e.from] += 1;
    let off = 28.0 + k as f32 * 18.0;
    let node = &g.nodes[e.from];
    let it = &g.items[e.from];
    let row_len = g.ranks[node.rank].len();
    let ord = it.order;
    let side: f32 = if g.horizontal {
        if ord + 1 == row_len && ord > 0 {
            1.0
        } else {
            -1.0
        }
    } else if ord == 0 && row_len > 1 {
        -1.0
    } else {
        1.0
    };
    let np = node.primary;
    let outer = node.cross + side * (node.cross_size / 2.0 + off);
    let a = attach_cross(node, side, -8.0);
    let b = attach_cross(node, side, 8.0);
    let points = vec![
        (a, np - 8.0),
        (outer, np - 8.0),
        (outer, np + 8.0),
        (b, np + 8.0),
    ];
    let label_cross = if g.horizontal {
        e.label_size.1
    } else {
        e.label_size.0
    };
    let anchor = (
        node.cross + side * (node.cross_size / 2.0 + off + label_cross / 2.0 + 6.0),
        np,
    );
    Route {
        points: compact(points),
        label_anchor: anchor,
    }
}

/// 自环在节点侧边上、距主轴中心 `primary_off` 处的交叉轴边界（菱形/圆形内收）。
fn attach_cross(node: &NodeInfo, side: f32, primary_off: f32) -> f32 {
    let half_p = (node.primary_size / 2.0).max(1.0);
    let t = (primary_off.abs() / half_p).clamp(0.0, 1.0);
    match node.shape {
        Shape::Diamond => node.cross + side * (node.cross_size / 2.0) * (1.0 - t),
        Shape::Circle | Shape::DoubleCircle => {
            let r = node.cross_size.min(node.primary_size) / 2.0;
            let d = primary_off.abs().min(r);
            node.cross + side * (r * r - d * d).max(0.0).sqrt()
        }
        _ => node.cross + side * node.cross_size / 2.0,
    }
}

fn route_back(g: &Graph, ei: usize, min_count: &mut usize, max_count: &mut usize) -> Route {
    let e = &g.edges[ei];
    let u = &g.nodes[e.from];
    let v = &g.nodes[e.to];
    let iu = &g.items[e.from];
    let iv = &g.items[e.to];
    let r_lo = u.rank.min(v.rank);
    let r_hi = u.rank.max(v.rank);
    let mut outer_min = f32::INFINITY;
    let mut outer_max = f32::NEG_INFINITY;
    for r in r_lo..=r_hi {
        if r < g.rank_min_cross.len() {
            outer_min = outer_min.min(g.rank_min_cross[r]);
            outer_max = outer_max.max(g.rank_max_cross[r]);
        }
    }
    if !outer_min.is_finite() {
        outer_min = u.cross.min(v.cross);
        outer_max = u.cross.max(v.cross);
    }
    let u_len = g.ranks[u.rank].len();
    let v_len = g.ranks[v.rank].len();
    let block_min = (iu.order > 0) as usize + (iv.order > 0) as usize;
    let block_max = (iu.order + 1 < u_len) as usize + (iv.order + 1 < v_len) as usize;
    let mut use_min = block_min < block_max;
    if block_min == block_max {
        let dist_min = (u.cross - outer_min) + (v.cross - outer_min);
        let dist_max = (outer_max - u.cross) + (outer_max - v.cross);
        use_min = dist_min < dist_max - 1.0;
    }
    let has_label = e.label_size.0 > 0.0;
    let label_cross = if g.horizontal {
        e.label_size.1
    } else {
        e.label_size.0
    };
    let corridor = if use_min {
        let mut c = outer_min - 24.0 - *min_count as f32 * 20.0;
        if has_label {
            c -= label_cross * 0.4;
        }
        *min_count += 1;
        c
    } else {
        let mut c = outer_max + 24.0 + *max_count as f32 * 20.0;
        if has_label {
            c += label_cross * 0.4;
        }
        *max_count += 1;
        c
    };
    let same_rank = u.rank == v.rank;
    let s = back_start(g, e.from, e.to, use_min, corridor, same_rank);
    let t = back_start(g, e.to, e.from, use_min, corridor, same_rank);
    let mut points = s.clone();
    for &pt in t.iter().rev() {
        points.push(pt);
    }
    let anchor = if same_rank {
        let mid_p = s.get(1).map(|q| q.1).unwrap_or(u.primary);
        ((u.cross + v.cross) / 2.0, mid_p)
    } else {
        let s_end = s.last().map(|q| q.1).unwrap_or(u.primary);
        let t_end = t.last().map(|q| q.1).unwrap_or(v.primary);
        (corridor, (s_end + t_end) / 2.0)
    };
    Route {
        points: compact(points),
        label_anchor: anchor,
    }
}

fn back_start(
    g: &Graph,
    from: usize,
    other: usize,
    use_min: bool,
    corridor: f32,
    force_blocked: bool,
) -> Vec<Pt> {
    let node = &g.nodes[from];
    let it = &g.items[from];
    let row_len = g.ranks[node.rank].len();
    if g.max_rank == 0 {
        let p_edge = node.primary - node.primary_size / 2.0;
        let ch_mid = p_edge - 24.0;
        return vec![
            (node.cross, p_edge),
            (node.cross, ch_mid),
            (corridor, ch_mid),
        ];
    }
    let blocked =
        force_blocked || (use_min && it.order > 0) || (!use_min && it.order + 1 < row_len);
    if !blocked {
        let edge_cross = node.cross
            + if use_min {
                -node.cross_size / 2.0
            } else {
                node.cross_size / 2.0
            };
        return vec![(edge_cross, node.primary), (corridor, node.primary)];
    }
    let other_rank = g.nodes[other].rank;
    let toward_high = if other_rank == node.rank {
        node.rank < g.max_rank
    } else {
        other_rank > node.rank
    };
    let ch_idx = if toward_high {
        node.rank
    } else {
        node.rank.saturating_sub(1)
    }
    .min(g.max_rank - 1);
    let ch_mid = (g.ch_start[ch_idx] + g.ch_end[ch_idx]) / 2.0;
    let p_edge = node.primary
        + if toward_high {
            node.primary_size / 2.0
        } else {
            -node.primary_size / 2.0
        };
    vec![
        (node.cross, p_edge),
        (node.cross, ch_mid),
        (corridor, ch_mid),
    ]
}

fn route_multi(g: &Graph, ei: usize, ports: &Ports) -> Route {
    let e = &g.edges[ei];
    let sp = ports.start[ei];
    let ep = ports.end[ei];
    let r_u = g.nodes[e.from].rank;
    let r_v = g.nodes[e.to].rank;
    let mut pts: Vec<Pt> = vec![sp];
    let first = &g.items[e.dummies[0]];
    if (sp.0 - first.cross).abs() >= 1.0 {
        let bend = g.ch_start[r_u]
            + elbow_inset(
                g.rank_gap[r_u],
                ports.out_idx[ei],
                ports.out_total[ei],
                first.cross < sp.0,
            );
        pts.push((sp.0, bend));
        pts.push((first.cross, bend));
    }
    for (j, &di) in e.dummies.iter().enumerate() {
        let d = &g.items[di];
        if j > 0 {
            let prev = &g.items[e.dummies[j - 1]];
            if (prev.cross - d.cross).abs() >= 1.0 {
                let mid = (g.ch_start[prev.rank] + g.ch_end[prev.rank]) / 2.0;
                pts.push((prev.cross, mid));
                pts.push((d.cross, mid));
            }
        }
        pts.push((d.cross, g.rank_center[d.rank]));
    }
    if let Some(&last_idx) = e.dummies.last() {
        let last = &g.items[last_idx];
        if (last.cross - ep.0).abs() >= 1.0 {
            let bend = g.ch_end[r_v - 1]
                - elbow_inset(
                    g.rank_gap[r_v - 1],
                    ports.in_idx[ei],
                    ports.in_total[ei],
                    last.cross < ep.0,
                );
            pts.push((last.cross, bend));
            pts.push((ep.0, bend));
        }
    }
    pts.push(ep);
    let anchor = match e.label_dummy {
        Some(ld) => {
            let it = &g.items[ld];
            (it.cross, g.rank_center[it.rank])
        }
        None => polyline_midpoint(&pts),
    };
    Route {
        points: compact(pts),
        label_anchor: anchor,
    }
}

fn route_adjacent(g: &Graph, ei: usize, ports: &Ports, pidx: usize, ptotal: usize) -> Route {
    let e = &g.edges[ei];
    let sp = ports.start[ei];
    let ep = ports.end[ei];
    let r_u = g.nodes[e.from].rank;
    let span = g.rank_gap[r_u];
    let mut eff_start = g.ch_start[r_u];
    let mut eff_end = g.ch_end[r_u];
    if e.header_gap > 0.0 {
        if g.reversed {
            eff_start += e.header_gap + 4.0;
        } else {
            eff_end -= e.header_gap + 4.0;
        }
    }
    let ch_span = (eff_end - eff_start).abs();
    let has_label = e.label_size.0 > 0.0;
    let bend_near_target = g.fwd_out[e.from] == 1 && g.fwd_in[e.to] > 1;
    let label_cross = if g.horizontal {
        e.label_size.1
    } else {
        e.label_size.0
    };
    // 端口本身已错开约 26px；按标签跨轴宽度补足余量，长标签不互相压框。
    let bow_step = (label_cross - 16.0).max(14.0);
    let parallel_bow = if ptotal > 1 && has_label {
        (pidx as f32 - (ptotal - 1) as f32 / 2.0) * bow_step
    } else {
        0.0
    };
    if (sp.0 - ep.0).abs() < 1.0 {
        if parallel_bow.abs() >= 1.0 {
            let mid = (eff_start + eff_end) / 2.0;
            let bow_c = sp.0 + parallel_bow;
            let inset = (ch_span * 0.25).min(12.0);
            let b1 = eff_start + inset;
            let b2 = eff_end - inset;
            let points = vec![sp, (sp.0, b1), (bow_c, b1), (bow_c, b2), (ep.0, b2), ep];
            return Route {
                points: compact(points),
                label_anchor: (bow_c, mid),
            };
        }
        return Route {
            points: compact(vec![sp, ep]),
            label_anchor: (sp.0, (eff_start + eff_end) / 2.0),
        };
    }
    if bend_near_target {
        let bend = eff_end - elbow_inset(span, ports.in_idx[ei], ports.in_total[ei], ep.0 < sp.0);
        let points = vec![sp, (sp.0, bend), (ep.0, bend), ep];
        Route {
            points: compact(points),
            label_anchor: (sp.0, (eff_start + bend) / 2.0),
        }
    } else {
        let bend =
            eff_start + elbow_inset(span, ports.out_idx[ei], ports.out_total[ei], ep.0 < sp.0);
        let points = vec![sp, (sp.0, bend), (ep.0, bend), ep];
        Route {
            points: compact(points),
            label_anchor: (ep.0, (bend + eff_end) / 2.0),
        }
    }
}

fn polyline_midpoint(pts: &[Pt]) -> Pt {
    if pts.is_empty() {
        return (0.0, 0.0);
    }
    if pts.len() == 1 {
        return pts[0];
    }
    let mut segs = Vec::with_capacity(pts.len() - 1);
    let mut total = 0.0f64;
    for pair in pts.windows(2) {
        let d = ((pair[1].0 - pair[0].0) as f64).hypot((pair[1].1 - pair[0].1) as f64);
        segs.push(d);
        total += d;
    }
    let target = total * 0.5;
    let mut acc = 0.0f64;
    for (i, &d) in segs.iter().enumerate() {
        if acc + d >= target && d > 0.0 {
            let t = ((target - acc) / d) as f32;
            return (
                pts[i].0 + (pts[i + 1].0 - pts[i].0) * t,
                pts[i].1 + (pts[i + 1].1 - pts[i].1) * t,
            );
        }
        acc += d;
    }
    pts[pts.len() - 1]
}

fn compact(pts: Vec<Pt>) -> Vec<Pt> {
    if pts.len() <= 2 {
        return pts;
    }
    let first = pts[0];
    let last = *pts.last().unwrap();
    let mut out: Vec<Pt> = Vec::with_capacity(pts.len());
    for pt in pts {
        if let Some(&prev) = out.last()
            && (prev.0 - pt.0).abs() < 0.5
            && (prev.1 - pt.1).abs() < 0.5
        {
            continue;
        }
        if out.len() >= 2 {
            let n = out.len();
            let a = out[n - 2];
            let b = out[n - 1];
            let same_c = (a.0 - b.0).abs() < 0.5 && (b.0 - pt.0).abs() < 0.5;
            let same_p = (a.1 - b.1).abs() < 0.5 && (b.1 - pt.1).abs() < 0.5;
            if same_c || same_p {
                out[n - 1] = pt;
                continue;
            }
        }
        out.push(pt);
    }
    if out.len() < 2 {
        return vec![first, last];
    }
    out
}
