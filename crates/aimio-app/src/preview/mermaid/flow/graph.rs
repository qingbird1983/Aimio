//! Flowchart 图模型与分层布局：回边分类、rank、虚节点、barycenter 层序、
//! 通道/层间距、交叉轴 PAV 与子图标题预留。
//!
//! 全部几何在 canonical（交叉轴 cross, 主轴 primary）坐标内计算：rank 增大方向恒为
//! primary 正方向（与四方向无关）；输出前由 [`Graph::map`] 统一映射到最终方向。

use super::super::parse::{Dir, Flow, Shape};
use super::graph_algo::{
    assign_ranks, common_group, dummy_size, item_gap, mark_reversed, pack_subgraphs, relax_rank,
    sort_rank, straighten_multi_dummies,
};
use crate::preview::document_theme::DiagramSpec;

/// canonical 坐标点：`(cross, primary)`。
pub(super) type Pt = (f32, f32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum EdgeKind {
    Forward,
    Back,
    SelfLoop,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct NodeInfo {
    pub(super) shape: Shape,
    pub(super) cross: f32,
    pub(super) primary: f32,
    /// canonical 交叉轴尺寸。
    pub(super) cross_size: f32,
    /// canonical 主轴尺寸。
    pub(super) primary_size: f32,
    pub(super) rank: usize,
}

#[derive(Clone, Debug)]
pub(super) struct Item {
    pub(super) rank: usize,
    pub(super) cross: f32,
    /// canonical 交叉轴尺寸。
    pub(super) w: f32,
    /// canonical 主轴尺寸。
    pub(super) h: f32,
    pub(super) order: usize,
    pub(super) subgraph: i32,
}

#[derive(Clone, Debug)]
pub(super) struct EdgeInfo {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) kind: EdgeKind,
    /// 折行后标签尺寸 + 内边距 (宽, 高)，终坐标轴口径；无标签为 (0, 0)。
    pub(super) label_size: (f32, f32),
    /// 相邻层边在目标侧/源侧需避让的子图标题高（横向为 0）。
    pub(super) header_gap: f32,
    pub(super) dummies: Vec<usize>,
    pub(super) label_dummy: Option<usize>,
}

pub(super) struct Graph {
    pub(super) horizontal: bool,
    pub(super) reversed: bool,
    /// 主轴镜像轴：`flip - primary`（仅 reversed 方向使用）。
    pub(super) flip: f32,
    pub(super) nodes: Vec<NodeInfo>,
    pub(super) items: Vec<Item>,
    pub(super) edges: Vec<EdgeInfo>,
    pub(super) ranks: Vec<Vec<usize>>,
    pub(super) rank_gap: Vec<f32>,
    pub(super) rank_center: Vec<f32>,
    pub(super) ch_start: Vec<f32>,
    pub(super) ch_end: Vec<f32>,
    pub(super) rank_min_cross: Vec<f32>,
    pub(super) rank_max_cross: Vec<f32>,
    pub(super) fwd_out: Vec<usize>,
    pub(super) fwd_in: Vec<usize>,
    pub(super) max_rank: usize,
}

impl Graph {
    /// canonical `(cross, primary)` → 最终绘图坐标。
    pub(super) fn map(&self, cross: f32, primary: f32) -> (f32, f32) {
        let p = if self.reversed {
            self.flip - primary
        } else {
            primary
        };
        if self.horizontal {
            (p, cross)
        } else {
            (cross, p)
        }
    }
}

pub(super) fn build(
    flow: &Flow,
    sizes: &[(f32, f32)],
    edge_labels: &[Option<(f32, f32)>],
    spec: &DiagramSpec,
) -> Graph {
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
    for e in &edges {
        if e.kind == EdgeKind::Forward {
            fwd_out[e.from] += 1;
            fwd_in[e.to] += 1;
        }
    }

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
    for e in &edges {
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
    for it in &items {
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
    for row in &rank_rows {
        if row.is_empty() {
            continue;
        }
        let mut total = 0.0f32;
        for (k, &ii) in row.iter().enumerate() {
            if k > 0 {
                total += item_gap(&items, row[k - 1], ii, cross_gap);
            }
            total += left_half[ii] + right_half[ii];
        }
        let mut cur_c = -total / 2.0;
        for (k, &ii) in row.iter().enumerate() {
            if k > 0 {
                cur_c += item_gap(&items, row[k - 1], ii, cross_gap);
            }
            items[ii].cross = cur_c + left_half[ii];
            cur_c += left_half[ii] + right_half[ii];
        }
    }
    let passes = if flow.groups.is_empty() { 5 } else { 6 };
    for pass in 0..passes {
        if pass % 2 == 0 {
            for row in rank_rows.iter().skip(1) {
                relax_rank(row, &preds, &mut items, &left_half, &right_half, cross_gap);
            }
        } else {
            for row in rank_rows.iter().rev().skip(1) {
                relax_rank(row, &succs, &mut items, &left_half, &right_half, cross_gap);
            }
        }
    }

    straighten_multi_dummies(
        &edges,
        &rank_rows,
        &mut items,
        &left_half,
        &right_half,
        cross_gap,
    );

    for row in &rank_rows {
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
            &mut items,
            &rank_center,
            horizontal,
            reversed,
            spec.cluster_pad,
        );
        for row in &mut rank_rows {
            row.sort_by(|&a, &b| items[a].cross.total_cmp(&items[b].cross).then(a.cmp(&b)));
            for (ord, &i) in row.iter().enumerate() {
                items[i].order = ord;
            }
        }
    }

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
