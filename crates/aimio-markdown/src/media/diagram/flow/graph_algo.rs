//! Flowchart 布局算法辅助：回边标记、rank、barycenter、PAV 交叉轴、子图打包。

use super::super::parse::Flow;
use super::graph::{EdgeInfo, Item};

pub(super) fn mark_reversed(n: usize, flow: &Flow) -> Vec<bool> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (ei, e) in flow.edges.iter().enumerate() {
        if e.from != e.to {
            adj[e.from].push(ei);
        }
    }
    let mut state = vec![0u8; n];
    let mut reversed = vec![false; flow.edges.len()];
    for start in 0..n {
        if state[start] != 0 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some(&(u, idx)) = stack.last() {
            if idx < adj[u].len() {
                if let Some(top) = stack.last_mut() {
                    top.1 += 1;
                }
                let ei = adj[u][idx];
                let v = flow.edges[ei].to;
                if state[v] == 1 {
                    reversed[ei] = true;
                } else if state[v] == 0 {
                    state[v] = 1;
                    stack.push((v, 0));
                }
            } else {
                state[u] = 2;
                stack.pop();
            }
        }
    }
    reversed
}

pub(super) fn assign_ranks(n: usize, flow: &Flow, reversed: &[bool]) -> Vec<usize> {
    let mut dag_out: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg = vec![0usize; n];
    for (ei, e) in flow.edges.iter().enumerate() {
        if e.from == e.to {
            continue;
        }
        let (u, v) = if reversed[ei] {
            (e.to, e.from)
        } else {
            (e.from, e.to)
        };
        dag_out[u].push(v);
        in_deg[v] += 1;
    }
    let mut queue: Vec<usize> = (0..n).filter(|&u| in_deg[u] == 0).collect();
    let mut topo = Vec::with_capacity(n);
    let mut head = 0;
    let mut rank = vec![0usize; n];
    while head < queue.len() {
        let u = queue[head];
        head += 1;
        topo.push(u);
        for &v in &dag_out[u] {
            rank[v] = rank[v].max(rank[u] + 1);
            in_deg[v] = in_deg[v].saturating_sub(1);
            if in_deg[v] == 0 {
                queue.push(v);
            }
        }
    }
    if topo.len() < n {
        return rank;
    }
    let max_rank = rank.iter().copied().max().unwrap_or(0);
    let mut out_counts = vec![0usize; n];
    let mut in_counts = vec![0usize; n];
    for u in 0..n {
        for &v in &dag_out[u] {
            out_counts[u] += 1;
            in_counts[v] += 1;
        }
    }
    for &u in topo.iter().rev() {
        if out_counts[u] == 0 || out_counts[u] < in_counts[u] {
            continue;
        }
        let min_succ = dag_out[u]
            .iter()
            .map(|&v| rank[v])
            .min()
            .unwrap_or(max_rank);
        if min_succ.saturating_sub(1) > rank[u] {
            rank[u] = min_succ - 1;
        }
    }
    rank
}

pub(super) fn common_group(flow: &Flow, a: usize, b: usize) -> i32 {
    flow.groups
        .iter()
        .rposition(|g| g.members.contains(&a) && g.members.contains(&b))
        .map(|g| g as i32)
        .unwrap_or(-1)
}

pub(super) fn dummy_size(
    horizontal: bool,
    is_label: bool,
    has_label: bool,
    ls: (f32, f32),
) -> (f32, f32) {
    if is_label {
        if horizontal {
            (ls.1 + 4.0, ls.0 + 8.0)
        } else {
            (ls.0 + 8.0, ls.1 + 4.0)
        }
    } else if horizontal && has_label {
        ((ls.1 + 4.0).clamp(16.0, 30.0), 16.0)
    } else {
        (16.0, 16.0)
    }
}

pub(super) fn sort_rank(row: &mut [usize], neighbors: &[Vec<usize>], items: &mut [Item]) {
    if row.len() <= 1 {
        return;
    }
    let mut keyed: Vec<(usize, f64, usize)> = row
        .iter()
        .map(|&ii| {
            let ns = &neighbors[ii];
            let bary = if ns.is_empty() {
                items[ii].order as f64
            } else {
                ns.iter().map(|&nb| items[nb].order as f64).sum::<f64>() / ns.len() as f64
            };
            (ii, bary, items[ii].order)
        })
        .collect();
    keyed.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.2.cmp(&b.2))
    });
    for (ord, (ii, _, _)) in keyed.into_iter().enumerate() {
        row[ord] = ii;
        items[ii].order = ord;
    }
}

pub(super) fn item_gap(items: &[Item], a: usize, b: usize, base: f32) -> f32 {
    let mut g = base;
    if items[a].subgraph != items[b].subgraph {
        g += 24.0;
    }
    g
}

pub(super) fn relax_rank(
    row: &[usize],
    neighbors: &[Vec<usize>],
    items: &mut [Item],
    left: &[f32],
    right: &[f32],
    base_gap: f32,
) {
    let k = row.len();
    if k == 0 {
        return;
    }
    let mut target = vec![0.0f32; k];
    for (i, &ii) in row.iter().enumerate() {
        let ns = &neighbors[ii];
        target[i] = if ns.is_empty() {
            items[ii].cross
        } else {
            ns.iter().map(|&nb| items[nb].cross).sum::<f32>() / ns.len() as f32
        };
    }
    if k == 1 {
        items[row[0]].cross = target[0];
        return;
    }
    let mut offset = vec![0.0f32; k];
    for i in 1..k {
        offset[i] = offset[i - 1]
            + right[row[i - 1]]
            + item_gap(items, row[i - 1], row[i], base_gap)
            + left[row[i]];
    }
    let mut blocks: Vec<(f32, usize)> = Vec::with_capacity(k);
    for i in 0..k {
        blocks.push((target[i] - offset[i], 1));
        while blocks.len() >= 2 {
            let len = blocks.len();
            let a = blocks[len - 2];
            let b = blocks[len - 1];
            if a.0 / a.1 as f32 <= b.0 / b.1 as f32 {
                break;
            }
            blocks[len - 2] = (a.0 + b.0, a.1 + b.1);
            blocks.pop();
        }
    }
    let mut idx = 0;
    for (sum, count) in blocks {
        let val = sum / count as f32;
        for _ in 0..count {
            items[row[idx]].cross = val + offset[idx];
            idx += 1;
        }
    }
}

pub(super) fn straighten_multi_dummies(
    edges: &[EdgeInfo],
    ranks: &[Vec<usize>],
    items: &mut [Item],
    left: &[f32],
    right: &[f32],
    base_gap: f32,
) {
    let mut multi: Vec<usize> = (0..edges.len())
        .filter(|&ei| edges[ei].dummies.len() >= 2)
        .collect();
    multi.sort_by(|&a, &b| {
        let avg = |ei: usize| {
            let ds = &edges[ei].dummies;
            ds.iter().map(|&d| items[d].order as f64).sum::<f64>() / ds.len() as f64
        };
        avg(b)
            .partial_cmp(&avg(a))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    for ei in multi {
        let dummies = &edges[ei].dummies;
        let mut all_last = true;
        let mut all_first = true;
        let mut max_lane = f32::NEG_INFINITY;
        let mut min_lane = f32::INFINITY;
        let mut sum_lane = 0.0f32;
        let mut global_lo = f32::NEG_INFINITY;
        let mut global_hi = f32::INFINITY;
        for &di in dummies {
            let (rank, order, cross) = (items[di].rank, items[di].order, items[di].cross);
            let row = &ranks[rank];
            if order + 1 != row.len() {
                all_last = false;
            }
            if order != 0 {
                all_first = false;
            }
            max_lane = max_lane.max(cross);
            min_lane = min_lane.min(cross);
            sum_lane += cross;
            if order > 0 {
                let prev = row[order - 1];
                let lo = items[prev].cross
                    + right[prev]
                    + item_gap(items, prev, di, base_gap)
                    + left[di];
                global_lo = global_lo.max(lo);
            }
            if order + 1 < row.len() {
                let next = row[order + 1];
                let hi = items[next].cross
                    - left[next]
                    - item_gap(items, di, next, base_gap)
                    - right[di];
                global_hi = global_hi.min(hi);
            }
        }
        if all_last {
            for &di in dummies {
                items[di].cross = max_lane;
            }
        } else if all_first {
            for &di in dummies {
                items[di].cross = min_lane;
            }
        } else if global_lo <= global_hi {
            let target = (sum_lane / dummies.len() as f32).clamp(global_lo, global_hi);
            for &di in dummies {
                items[di].cross = target;
            }
        } else {
            for &di in dummies {
                let (rank, order) = (items[di].rank, items[di].order);
                let row = &ranks[rank];
                let mut pos = max_lane;
                if order > 0 {
                    let prev = row[order - 1];
                    pos = pos.max(
                        items[prev].cross
                            + right[prev]
                            + item_gap(items, prev, di, base_gap)
                            + left[di],
                    );
                }
                if order + 1 < row.len() {
                    let next = row[order + 1];
                    pos = pos.min(
                        items[next].cross
                            - left[next]
                            - item_gap(items, di, next, base_gap)
                            - right[di],
                    );
                }
                items[di].cross = pos;
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Target {
    Group(usize),
    Item(usize),
}

struct ChildBox {
    c_lo: f32,
    c_hi: f32,
    p_lo: f32,
    p_hi: f32,
    target: Target,
}

/// 子图框与同层非成员节点/子图框的跨轴让位（canonical：沿交叉轴平移）。
pub(super) fn pack_subgraphs(
    flow: &Flow,
    items: &mut [Item],
    rank_center: &[f32],
    horizontal: bool,
    reversed: bool,
    pad: f32,
) {
    let ng = flow.groups.len();
    if ng == 0 {
        return;
    }
    let mut parent = vec![-1i32; ng];
    for gi in 0..ng {
        let mlen = flow.groups[gi].members.len();
        let mut best: Option<(usize, usize)> = None;
        for gj in 0..ng {
            if gi == gj {
                continue;
            }
            let gl = flow.groups[gj].members.len();
            if gl < mlen || (gl == mlen && gj >= gi) {
                continue;
            }
            if !flow.groups[gi]
                .members
                .iter()
                .all(|m| flow.groups[gj].members.contains(m))
            {
                continue;
            }
            let key = (gl, gj);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
        parent[gi] = best.map(|(_, gj)| gj as i32).unwrap_or(-1);
    }
    let mut depth = vec![0usize; ng];
    for gi in 0..ng {
        let mut d = 0usize;
        let mut p = parent[gi];
        while p >= 0 && d <= ng {
            d += 1;
            p = parent[p as usize];
        }
        depth[gi] = d;
    }
    let mut order: Vec<usize> = (0..ng).collect();
    order.sort_by(|&a, &b| depth[b].cmp(&depth[a]).then(a.cmp(&b)));

    let mut hull = vec![(0.0f32, 0.0f32, 0.0f32, 0.0f32); ng];
    let mut has_children = vec![false; ng];
    let mut group_shift = vec![0.0f32; ng];
    for &gi in &order {
        let mut boxes: Vec<ChildBox> = Vec::new();
        let mut has_group_child = false;
        for gc in 0..ng {
            if parent[gc] == gi as i32 && has_children[gc] {
                let (c_lo, c_hi, p_lo, p_hi) = hull[gc];
                boxes.push(ChildBox {
                    c_lo,
                    c_hi,
                    p_lo,
                    p_hi,
                    target: Target::Group(gc),
                });
                has_group_child = true;
            }
        }
        for (i, it) in items.iter().enumerate() {
            if it.subgraph == gi as i32 {
                let p = rank_center[it.rank];
                boxes.push(ChildBox {
                    c_lo: it.cross - it.w / 2.0,
                    c_hi: it.cross + it.w / 2.0,
                    p_lo: p - it.h / 2.0,
                    p_hi: p + it.h / 2.0,
                    target: Target::Item(i),
                });
            }
        }
        if boxes.is_empty() {
            continue;
        }
        if has_group_child {
            separate_boxes(&mut boxes, &mut group_shift, items);
        }
        let mut c_lo = f32::INFINITY;
        let mut c_hi = f32::NEG_INFINITY;
        let mut p_lo = f32::INFINITY;
        let mut p_hi = f32::NEG_INFINITY;
        for b in &boxes {
            c_lo = c_lo.min(b.c_lo);
            c_hi = c_hi.max(b.c_hi);
            p_lo = p_lo.min(b.p_lo);
            p_hi = p_hi.max(b.p_hi);
        }
        c_lo -= pad + if horizontal { 24.0 } else { 0.0 };
        c_hi += pad;
        if !horizontal && !reversed {
            p_lo -= 24.0;
        }
        if !horizontal && reversed {
            p_hi += 24.0;
        }
        p_lo -= pad;
        p_hi += pad;
        hull[gi] = (c_lo, c_hi, p_lo, p_hi);
        has_children[gi] = true;
    }

    let mut root_boxes: Vec<ChildBox> = Vec::new();
    let mut has_root_group = false;
    for gi in 0..ng {
        if parent[gi] == -1 && has_children[gi] {
            let (c_lo, c_hi, p_lo, p_hi) = hull[gi];
            root_boxes.push(ChildBox {
                c_lo,
                c_hi,
                p_lo,
                p_hi,
                target: Target::Group(gi),
            });
            has_root_group = true;
        }
    }
    for (i, it) in items.iter().enumerate() {
        if it.subgraph < 0 {
            let p = rank_center[it.rank];
            root_boxes.push(ChildBox {
                c_lo: it.cross - it.w / 2.0,
                c_hi: it.cross + it.w / 2.0,
                p_lo: p - it.h / 2.0,
                p_hi: p + it.h / 2.0,
                target: Target::Item(i),
            });
        }
    }
    if has_root_group {
        separate_boxes(&mut root_boxes, &mut group_shift, items);
    }
    for it in items.iter_mut() {
        let mut p = it.subgraph;
        let mut total = 0.0f32;
        while p >= 0 {
            total += group_shift[p as usize];
            p = parent[p as usize];
        }
        it.cross += total;
    }
}

fn separate_boxes(boxes: &mut [ChildBox], group_shift: &mut [f32], items: &mut [Item]) {
    let k = boxes.len();
    if k < 2 {
        return;
    }
    boxes.sort_by(|a, b| ((a.c_lo + a.c_hi) * 0.5).total_cmp(&((b.c_lo + b.c_hi) * 0.5)));
    let mut stops: Vec<f32> = Vec::with_capacity(k * 2);
    for b in boxes.iter() {
        stops.push(b.p_lo);
        stops.push(b.p_hi);
    }
    stops.sort_by(|a, b| a.total_cmp(b));
    stops.dedup_by(|a, b| *a == *b);
    if stops.len() < 2 {
        return;
    }
    let mut spans: Vec<(usize, usize, f32, f32)> = Vec::with_capacity(k);
    for b in boxes.iter() {
        let begin = stops
            .binary_search_by(|s| s.total_cmp(&b.p_lo))
            .unwrap_or(0);
        let end = stops
            .binary_search_by(|s| s.total_cmp(&b.p_hi))
            .unwrap_or(stops.len());
        let size = b.c_hi - b.c_lo;
        spans.push((begin, end, b.c_lo, size));
    }
    let mut shifts = vec![0.0f32; k];
    let frame_gap = 12.0f32;
    for reverse in [false, true] {
        let mut limits = vec![f32::NEG_INFINITY; stops.len() - 1];
        for j in 0..k {
            let i = if reverse { k - 1 - j } else { j };
            let (begin, end, c_lo, size) = spans[i];
            let start = if reverse { -c_lo - size } else { c_lo };
            let mut pos = start;
            for limit in limits.iter().skip(begin).take(end.saturating_sub(begin)) {
                pos = pos.max(*limit);
            }
            for kk in begin..end.min(limits.len()) {
                limits[kk] = pos + size + frame_gap;
            }
            let delta = (pos - start) / 2.0;
            if reverse {
                shifts[i] -= delta;
            } else {
                shifts[i] += delta;
            }
        }
    }
    for (i, b) in boxes.iter_mut().enumerate() {
        let d = shifts[i];
        if d == 0.0 {
            continue;
        }
        b.c_lo += d;
        b.c_hi += d;
        match b.target {
            Target::Group(g) => group_shift[g] += d,
            Target::Item(it) => items[it].cross += d,
        }
    }
}
