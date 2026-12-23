//! Flowchart 分层布局的四个阶段（自 graph.rs 外移守 600 行门禁；审计 33.8）：
//! 装配（回边分类/分层/虚节点/邻接表）→ 主轴几何（层间距与层心）→
//! 交叉轴定位（居中/PAV/拉直/子图打包）→ 收尾（走廊极值与组装）。
//!
//! 全部几何在 canonical（交叉轴 cross, 主轴 primary）坐标内计算；类型定义在
//! [`super::graph`]。

use super::super::parse::{Dir, Flow};
use super::graph::{EdgeInfo, EdgeKind, Graph, Item, NodeInfo};
use super::graph_algo::{
    assign_ranks, common_group, dummy_size, item_gap, mark_reversed, pack_subgraphs, relax_rank,
    sort_rank, straighten_multi_dummies,
};
use crate::render::diagram::DiagramSpec;

pub(super) fn build(
    flow: &Flow,
    sizes: &[(f32, f32)],
    edge_labels: &[Option<(f32, f32)>],
    spec: &DiagramSpec,
) -> Graph {
    let mut assembled = assemble(flow, sizes, edge_labels);
    let rank_geo = rank_geometry(&mut assembled, flow, spec);
    position_cross(&mut assembled, flow, spec, &rank_geo);
    finalize(flow, spec, assembled, rank_geo)
}

/// build 的装配产物（拆分自原 448 行单函数；审计 33.8）。
struct Assembled {
    horizontal: bool,
    reversed: bool,
    items: Vec<Item>,
    edges: Vec<EdgeInfo>,
    rank_rows: Vec<Vec<usize>>,
    ranks_of: Vec<usize>,
    max_rank: usize,
    preds: Vec<Vec<usize>>,
    succs: Vec<Vec<usize>>,
    fwd_out: Vec<usize>,
    fwd_in: Vec<usize>,
}

/// 主轴几何（层厚/层心/跨段边界）。
struct RankGeometry {
    label_half: Vec<f32>,
    rank_gap: Vec<f32>,
    rank_center: Vec<f32>,
    ch_start: Vec<f32>,
    ch_end: Vec<f32>,
    rank_thick: Vec<f32>,
}

/// 装配：方向与回边标记、分层、节点/虚节点项、边信息与前驱/后驱表。
fn assemble(flow: &Flow, sizes: &[(f32, f32)], edge_labels: &[Option<(f32, f32)>]) -> Assembled {
    let n = flow.nodes.len();
    let m = flow.edges.len();
    let horizontal = matches!(flow.dir, Dir::Right | Dir::Left);
    let reversed = matches!(flow.dir, Dir::Up | Dir::Left);

    let reversed_flags = mark_reversed(n, flow);
    let ranks_of = assign_ranks(n, flow, &reversed_flags);
    let max_rank = ranks_of.iter().copied().max().unwrap_or(0);
    let node_group: Vec<i32> = (0..n)
        .map(|i| {
            flow.groups
                .iter()
                .rposition(|g| g.members.contains(&i))
                .map(|g| g as i32)
                .unwrap_or(-1)
        })
        .collect();

    let mut items: Vec<Item> = (0..n)
        .map(|i| {
            let (w, h) = if horizontal {
                (sizes[i].1, sizes[i].0)
            } else {
                (sizes[i].0, sizes[i].1)
            };
            Item {
                rank: ranks_of[i],
                cross: 0.0,
                w,
                h,
                order: 0,
                subgraph: node_group[i],
            }
        })
        .collect();

    let mut edges: Vec<EdgeInfo> = Vec::with_capacity(m);
    let mut virt_adj: Vec<(usize, usize)> = Vec::new();
    for (ei, e) in flow.edges.iter().enumerate() {
        let ls = edge_labels.get(ei).and_then(|x| *x).unwrap_or((0.0, 0.0));
        let has_label = ls.0 > 0.0;
        let r_u = ranks_of[e.from];
        let kind = if e.from == e.to {
            EdgeKind::SelfLoop
        } else if reversed_flags[ei] || ranks_of[e.to] <= r_u {
            EdgeKind::Back
        } else {
            EdgeKind::Forward
        };
        let mut dummies = Vec::new();
        let mut label_dummy = None;
        if kind == EdgeKind::Forward {
            let r_v = ranks_of[e.to];
            let span = r_v - r_u;
            if span <= 1 {
                virt_adj.push((e.from, e.to));
            } else {
                let sg = common_group(flow, e.from, e.to);
                let label_rank = r_u + span / 2;
                let mut prev = e.from;
                for r in r_u + 1..r_v {
                    let is_lbl = r == label_rank && has_label;
                    let (w, h) = dummy_size(horizontal, is_lbl, has_label, ls);
                    let idx = items.len();
                    items.push(Item {
                        rank: r,
                        cross: 0.0,
                        w,
                        h,
                        order: 0,
                        subgraph: sg,
                    });
                    if is_lbl {
                        label_dummy = Some(idx);
                    }
                    dummies.push(idx);
                    virt_adj.push((prev, idx));
                    prev = idx;
                }
                virt_adj.push((prev, e.to));
            }
        }
        edges.push(EdgeInfo {
            from: e.from,
            to: e.to,
            kind,
            label_size: ls,
            header_gap: 0.0,
            dummies,
            label_dummy,
        });
    }

    let item_count = items.len();
    let mut rank_rows: Vec<Vec<usize>> = vec![Vec::new(); max_rank + 1];
    // item_count 供后继/前驱表初始化。
    for (i, it) in items.iter().enumerate() {
        rank_rows[it.rank].push(i);
    }
    for row in &mut rank_rows {
        for (ord, &i) in row.iter().enumerate() {
            items[i].order = ord;
        }
    }

    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); item_count];
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); item_count];
    for &(u, v) in &virt_adj {
        succs[u].push(v);
        preds[v].push(u);
    }

    // 交叉最小化：交替向下/向上 barycenter 扫描。
    let sweeps = if flow.groups.is_empty() { 6 } else { 7 };
    for sweep in 0..sweeps {
        if sweep % 2 == 0 {
            for row in rank_rows.iter_mut().skip(1) {
                sort_rank(row, &preds, &mut items);
            }
        } else {
            for row in rank_rows.iter_mut().rev().skip(1) {
                sort_rank(row, &succs, &mut items);
            }
        }
    }

    let mut fwd_out = vec![0usize; n];
    let mut fwd_in = vec![0usize; n];
    for e in edges.iter() {
        if e.kind == EdgeKind::Forward {
            fwd_out[e.from] += 1;
            fwd_in[e.to] += 1;
        }
    }

    Assembled {
        horizontal,
        reversed,
        items,
        edges,
        rank_rows,
        ranks_of,
        max_rank,
        preds,
        succs,
        fwd_out,
        fwd_in,
    }
}

/// 主轴几何：子图层范围与标题预留、层间距（含标签让位）、层厚与层心、跨段边界。
fn rank_geometry(assembled: &mut Assembled, flow: &Flow, spec: &DiagramSpec) -> RankGeometry {
    let Assembled {
        horizontal,
        reversed,
        ref items,
        ref mut edges,
        ref ranks_of,
        max_rank,
        ref fwd_out,
        ref fwd_in,
        ..
    } = *assembled;
    let n = flow.nodes.len();
    // 子图 (扁平) 层范围与标题预留。
    let mut sg_min = vec![max_rank + 1; flow.groups.len()];
    let mut sg_max = vec![0usize; flow.groups.len()];
    let mut sg_any = vec![false; flow.groups.len()];
    for (gi, group) in flow.groups.iter().enumerate() {
        for &mi in &group.members {
            if mi < n {
                sg_min[gi] = sg_min[gi].min(ranks_of[mi]);
                sg_max[gi] = sg_max[gi].max(ranks_of[mi]);
                sg_any[gi] = true;
            }
        }
    }
    let edge_header_gap = |from: usize, to: usize| -> f32 {
        if horizontal {
            return 0.0;
        }
        let mut best = 0.0f32;
        for (gi, group) in flow.groups.iter().enumerate() {
            let has_from = group.members.contains(&from);
            let has_to = group.members.contains(&to);
            if !reversed {
                if has_to && !has_from && sg_min[gi] == ranks_of[to] {
                    best = best.max(26.0);
                }
            } else if has_from && !has_to && sg_max[gi] == ranks_of[from] {
                best = best.max(26.0);
            }
        }
        best
    };
    for e in edges.iter_mut() {
        if e.kind == EdgeKind::Forward && ranks_of[e.to] == ranks_of[e.from] + 1 {
            let hdr = edge_header_gap(e.from, e.to);
            e.header_gap = hdr;
        }
    }

    let base_gap = if horizontal {
        spec.flow_rank_gap_h
    } else {
        spec.flow_rank_gap_v
    };
    let mut rank_gap = vec![base_gap; max_rank];
    const SG_TOP_PAD: f32 = 26.0;
    if !horizontal {
        for gi in 0..flow.groups.len() {
            if !sg_any[gi] {
                continue;
            }
            if reversed {
                let r = sg_max[gi];
                if r < max_rank {
                    rank_gap[r] = rank_gap[r].max(SG_TOP_PAD + 28.0);
                }
            } else {
                let r = sg_min[gi];
                if r > 0 {
                    rank_gap[r - 1] = rank_gap[r - 1].max(SG_TOP_PAD + 28.0);
                }
            }
        }
    }

    let mut label_half = vec![0.0f32; items.len()];
    for e in edges.iter() {
        if e.label_size.0 <= 0.0 || e.kind != EdgeKind::Forward {
            continue;
        }
        let r_u = ranks_of[e.from];
        let r_v = ranks_of[e.to];
        if r_v != r_u + 1 {
            continue;
        }
        let (lw, lh) = e.label_size;
        if horizontal {
            rank_gap[r_u] = rank_gap[r_u].max(lw + 44.0);
        } else {
            rank_gap[r_u] = rank_gap[r_u].max(e.header_gap + lh + 44.0);
        }
        let owner = if fwd_out[e.from] == 1 && fwd_in[e.to] > 1 {
            e.from
        } else {
            e.to
        };
        let span = if horizontal {
            lh / 2.0 + 2.0
        } else {
            lw / 2.0 + 4.0
        };
        label_half[owner] = label_half[owner].max(span);
    }

    let mut rank_thick = vec![0.0f32; max_rank + 1];
    for it in items.iter() {
        rank_thick[it.rank] = rank_thick[it.rank].max(it.h);
    }
    let mut rank_center = vec![0.0f32; max_rank + 1];
    let mut cur = 0.0f32;
    for r in 0..=max_rank {
        rank_center[r] = cur + rank_thick[r] / 2.0;
        cur += rank_thick[r];
        if r < max_rank {
            cur += rank_gap[r];
        }
    }
    let mut ch_start = vec![0.0f32; max_rank];
    let mut ch_end = vec![0.0f32; max_rank];
    for r in 0..max_rank {
        ch_start[r] = rank_center[r] + rank_thick[r] / 2.0;
        ch_end[r] = rank_center[r + 1] - rank_thick[r + 1] / 2.0;
    }

    RankGeometry {
        label_half,
        rank_gap,
        rank_center,
        ch_start,
        ch_end,
        rank_thick,
    }
}

/// 交叉轴定位：初始居中 → PAV 松弛 → 多级虚节点拉直 → 单节点层居中 → 子图打包回写。
fn position_cross(
    assembled: &mut Assembled,
    flow: &Flow,
    spec: &DiagramSpec,
    rank_geo: &RankGeometry,
) {
    let Assembled {
        horizontal,
        reversed,
        ref mut items,
        ref edges,
        ref mut rank_rows,
        ref preds,
        ref succs,
        ..
    } = *assembled;
    let RankGeometry {
        ref label_half,
        ref rank_center,
        ..
    } = *rank_geo;
    // 交叉轴定位：初始居中 → PAV 松弛 → 多级虚节点拉直 → 单节点层居中。
    let count = items.len();
    let mut left_half = vec![0.0f32; count];
    let mut right_half = vec![0.0f32; count];
    for i in 0..count {
        let half = (items[i].w / 2.0).max(label_half[i]);
        left_half[i] = half;
        right_half[i] = half;
    }
    let cross_gap = spec.node_gap;
    for row in rank_rows.iter() {
        if row.is_empty() {
            continue;
        }
        let mut total = 0.0f32;
        for (k, &ii) in row.iter().enumerate() {
            if k > 0 {
                total += item_gap(items, row[k - 1], ii, cross_gap);
            }
            total += left_half[ii] + right_half[ii];
        }
        let mut cur_c = -total / 2.0;
        for (k, &ii) in row.iter().enumerate() {
            if k > 0 {
                cur_c += item_gap(items, row[k - 1], ii, cross_gap);
            }
            items[ii].cross = cur_c + left_half[ii];
            cur_c += left_half[ii] + right_half[ii];
        }
    }
    let passes = if flow.groups.is_empty() { 5 } else { 6 };
    for pass in 0..passes {
        if pass % 2 == 0 {
            for row in rank_rows.iter().skip(1) {
                relax_rank(row, preds, items, &left_half, &right_half, cross_gap);
            }
        } else {
            for row in rank_rows.iter().rev().skip(1) {
                relax_rank(row, succs, items, &left_half, &right_half, cross_gap);
            }
        }
    }

    straighten_multi_dummies(edges, rank_rows, items, &left_half, &right_half, cross_gap);

    for row in rank_rows.iter() {
        if row.len() == 1 {
            let ii = row[0];
            if preds[ii].is_empty() || succs[ii].is_empty() {
                let mut sum = 0.0f32;
                let mut count = 0;
                for &nb in preds[ii].iter().chain(succs[ii].iter()) {
                    sum += items[nb].cross;
                    count += 1;
                }
                if count > 0 {
                    items[ii].cross = sum / count as f32;
                }
            }
        }
    }

    // 子图框与跨层非成员让位；顺序变化后回写层内 order（回边侧别用）。
    if !flow.groups.is_empty() {
        pack_subgraphs(
            flow,
            items,
            rank_center,
            horizontal,
            reversed,
            spec.cluster_pad,
        );
        for row in rank_rows.iter_mut() {
            row.sort_by(|&a, &b| items[a].cross.total_cmp(&items[b].cross).then(a.cmp(&b)));
            for (ord, &i) in row.iter().enumerate() {
                items[i].order = ord;
            }
        }
    }
}

/// 收尾：节点信息、回边外侧走廊的跨轴极值、总主轴范围与翻转基线，组装 Graph。
fn finalize(
    flow: &Flow,
    spec: &DiagramSpec,
    assembled: Assembled,
    rank_geo: RankGeometry,
) -> Graph {
    let Assembled {
        horizontal,
        reversed,
        items,
        edges,
        rank_rows,
        fwd_out,
        fwd_in,
        max_rank,
        ..
    } = assembled;
    let RankGeometry {
        label_half: _,
        rank_gap,
        rank_center,
        ch_start,
        ch_end,
        rank_thick,
    } = rank_geo;
    let n = flow.nodes.len();
    let nodes: Vec<NodeInfo> = (0..n)
        .map(|i| NodeInfo {
            shape: flow.nodes[i].shape,
            cross: items[i].cross,
            primary: rank_center[items[i].rank],
            cross_size: items[i].w,
            primary_size: items[i].h,
            rank: items[i].rank,
        })
        .collect();

    // 回边外侧走廊的跨轴极值（含子图框范围）。
    let mut rank_min_cross = vec![f32::INFINITY; max_rank + 1];
    let mut rank_max_cross = vec![f32::NEG_INFINITY; max_rank + 1];
    for r in 0..=max_rank {
        for &ii in &rank_rows[r] {
            let half = items[ii].w / 2.0;
            rank_min_cross[r] = rank_min_cross[r].min(items[ii].cross - half);
            rank_max_cross[r] = rank_max_cross[r].max(items[ii].cross + half);
        }
    }
    let pad = spec.cluster_pad;
    for group in &flow.groups {
        if group.members.is_empty() {
            continue;
        }
        let mut c_min = f32::INFINITY;
        let mut c_max = f32::NEG_INFINITY;
        let mut p_min = f32::INFINITY;
        let mut p_max = f32::NEG_INFINITY;
        for &mi in &group.members {
            if mi >= n {
                continue;
            }
            let it = &items[mi];
            c_min = c_min.min(it.cross - it.w / 2.0);
            c_max = c_max.max(it.cross + it.w / 2.0);
            let p = rank_center[it.rank];
            p_min = p_min.min(p - it.h / 2.0);
            p_max = p_max.max(p + it.h / 2.0);
        }
        if !c_min.is_finite() {
            continue;
        }
        c_min -= pad;
        c_max += pad;
        if horizontal {
            c_min -= 24.0;
        }
        p_min -= pad;
        p_max += pad;
        if !horizontal {
            if reversed {
                p_max += 24.0;
            } else {
                p_min -= 24.0;
            }
        }
        for r in 0..=max_rank {
            let lo = rank_center[r] - rank_thick[r] / 2.0;
            let hi = rank_center[r] + rank_thick[r] / 2.0;
            if p_min < hi && p_max > lo {
                rank_min_cross[r] = rank_min_cross[r].min(c_min);
                rank_max_cross[r] = rank_max_cross[r].max(c_max);
            }
        }
    }
    for r in 0..=max_rank {
        if !rank_min_cross[r].is_finite() {
            rank_min_cross[r] = 0.0;
            rank_max_cross[r] = 0.0;
        }
    }

    let mut p_min = f32::INFINITY;
    let mut p_max = f32::NEG_INFINITY;
    for i in 0..n {
        let c = rank_center[items[i].rank];
        let half = items[i].h / 2.0;
        p_min = p_min.min(c - half);
        p_max = p_max.max(c + half);
    }
    let flip = if p_min.is_finite() {
        p_min + p_max
    } else {
        0.0
    };

    Graph {
        horizontal,
        reversed,
        flip,
        nodes,
        items,
        edges,
        ranks: rank_rows,
        rank_gap,
        rank_center,
        ch_start,
        ch_end,
        rank_min_cross,
        rank_max_cross,
        fwd_out,
        fwd_in,
        max_rank,
    }
}
