//! 新图类型（class / state / er）共用的分层布局、边界交点与连线绘制辅助。

use cpui::{Color, FontSystem, Rect};

use super::layout::{
    DrawItem, TextBlock, baseline_offset, dashed_lines, push_centered_block, segments, single_line,
};
use crate::preview::document_theme::DiagramSpec;

pub(super) struct LayeredLayout {
    pub(super) rects: Vec<Rect>,
    pub(super) centers: Vec<(f32, f32)>,
    pub(super) width: f32,
    pub(super) height: f32,
}

/// 从上到下的分层网格布局（坐标已含 `spec.margin`）。
pub(super) fn layered(sizes: &[(f32, f32)], ranks: &[usize], spec: &DiagramSpec) -> LayeredLayout {
    let n = sizes.len();
    if n == 0 {
        return LayeredLayout {
            rects: Vec::new(),
            centers: Vec::new(),
            width: 1.0,
            height: 1.0,
        };
    }
    let max_rank = ranks.iter().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_rank + 1];
    for (index, &rank) in ranks.iter().enumerate() {
        layers[rank].push(index);
    }
    let layer_h: Vec<f32> = layers
        .iter()
        .map(|layer| layer.iter().map(|&i| sizes[i].1).fold(0.0f32, f32::max))
        .collect();
    let layer_w: Vec<f32> = layers
        .iter()
        .map(|layer| {
            let total: f32 = layer.iter().map(|&i| sizes[i].0).sum();
            total + spec.node_gap * layer.len().saturating_sub(1) as f32
        })
        .collect();
    let total_cross = layer_w.iter().copied().fold(0.0f32, f32::max);
    let total_along: f32 =
        layer_h.iter().sum::<f32>() + spec.layer_gap * layers.len().saturating_sub(1) as f32;
    let width = spec.margin * 2.0 + total_cross;
    let height = spec.margin * 2.0 + total_along;
    let mut centers = vec![(0.0f32, 0.0f32); n];
    let mut y = spec.margin;
    for (r, layer) in layers.iter().enumerate() {
        let cy = y + layer_h[r] / 2.0;
        let mut x = spec.margin + (total_cross - layer_w[r]) / 2.0;
        for &i in layer {
            let w = sizes[i].0;
            centers[i] = (x + w / 2.0, cy);
            x += w + spec.node_gap;
        }
        y += layer_h[r] + spec.layer_gap;
    }
    let rects = centers
        .iter()
        .zip(sizes)
        .map(|(&(cx, cy), &(w, h))| Rect::new(cx - w / 2.0, cy - h / 2.0, w, h))
        .collect();
    LayeredLayout {
        rects,
        centers,
        width,
        height,
    }
}

/// 有向边求层号：迭代 DFS 跳过回边，再按拓扑序求最长路径。
pub(super) fn compute_ranks(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(from, to) in edges {
        if from != to && from < n && to < n {
            adj[from].push(to);
        }
    }
    let mut state = vec![0u8; n];
    let mut postorder = Vec::with_capacity(n);
    for start in 0..n {
        if state[start] != 0 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some((node, next)) = stack.last_mut() {
            let node = *node;
            if *next < adj[node].len() {
                let child = adj[node][*next];
                *next += 1;
                if state[child] == 0 {
                    state[child] = 1;
                    stack.push((child, 0));
                }
            } else {
                state[node] = 2;
                postorder.push(node);
                stack.pop();
            }
        }
    }
    let mut topo_pos = vec![0usize; n];
    for (pos, &node) in postorder.iter().rev().enumerate() {
        topo_pos[node] = pos;
    }
    let mut rank = vec![0usize; n];
    for &u in postorder.iter().rev() {
        for &v in &adj[u] {
            if topo_pos[u] < topo_pos[v] {
                rank[v] = rank[v].max(rank[u] + 1);
            }
        }
    }
    rank
}

/// 从中心朝 `toward` 方向的线段与矩形边界的交点。
pub(super) fn boundary_point(center: (f32, f32), toward: (f32, f32), rect: Rect) -> (f32, f32) {
    let (dx, dy) = (toward.0 - center.0, toward.1 - center.1);
    if dx.abs() < f32::EPSILON && dy.abs() < f32::EPSILON {
        return center;
    }
    let tx = if dx.abs() > f32::EPSILON {
        (rect.w / 2.0) / dx.abs()
    } else {
        f32::MAX
    };
    let ty = if dy.abs() > f32::EPSILON {
        (rect.h / 2.0) / dy.abs()
    } else {
        f32::MAX
    };
    let t = tx.min(ty).min(1.0);
    (center.0 + dx * t, center.1 + dy * t)
}

/// 两节点间的直线端点（同一节点时走右侧小回环）。
pub(super) fn edge_points(
    from_rect: Rect,
    to_rect: Rect,
    from_center: (f32, f32),
    to_center: (f32, f32),
    spec: &DiagramSpec,
) -> Vec<(f32, f32)> {
    if (from_center.0 - to_center.0).abs() < 0.5 && (from_center.1 - to_center.1).abs() < 0.5 {
        let u = spec.font_size / 14.0;
        let right = from_rect.x + from_rect.w;
        let cy = from_rect.y + from_rect.h / 2.0;
        return vec![
            (right, cy - 4.0 * u),
            (right + 18.0 * u, cy - 14.0 * u),
            (right + 18.0 * u, cy + 14.0 * u),
            (right, cy + 4.0 * u),
        ];
    }
    vec![
        boundary_point(from_center, to_center, from_rect),
        boundary_point(to_center, from_center, to_rect),
    ]
}

/// 连线（可选虚线）。
#[allow(clippy::too_many_arguments)]
pub(super) fn push_edge_line(
    items: &mut Vec<DrawItem>,
    points: &[(f32, f32)],
    dashed: bool,
    width: f32,
    color: Color,
    dash: f32,
    gap: f32,
) {
    let lines = if dashed {
        dashed_lines(points, dash, gap)
    } else {
        segments(points, false)
    };
    items.push(DrawItem::Lines {
        lines,
        width,
        color,
    });
}

/// 在 `(cx, cy)` 居中画一行文字（可选底色）。
#[allow(clippy::too_many_arguments)]
pub(super) fn push_label(
    items: &mut Vec<DrawItem>,
    text: &str,
    cx: f32,
    cy: f32,
    size: f32,
    color: Color,
    background: Option<Color>,
    system: &FontSystem,
) {
    if text.trim().is_empty() {
        return;
    }
    let block = single_line(text, size, system);
    push_centered_block(items, &block, cx, cy, color, false, background, system);
}

/// 在 `(x, top)` 左对齐画一个单行文本块。
pub(super) fn push_line(
    items: &mut Vec<DrawItem>,
    block: &TextBlock,
    x: f32,
    top: f32,
    color: Color,
    bold: bool,
    system: &FontSystem,
) {
    let Some((line, _)) = block.lines.first() else {
        return;
    };
    let baseline = top + baseline_offset(block.size, block.line_height, system);
    items.push(DrawItem::Text {
        x,
        baseline,
        text: line.clone(),
        size: block.size,
        color,
        bold,
        background: None,
    });
}

/// 折线中点（多段时取平均）。
pub(super) fn points_center(points: &[(f32, f32)]) -> (f32, f32) {
    if points.is_empty() {
        return (0.0, 0.0);
    }
    let mut x = 0.0;
    let mut y = 0.0;
    for point in points {
        x += point.0;
        y += point.1;
    }
    let count = points.len() as f32;
    (x / count, y / count)
}

/// 沿 `tip` 到 `from` 的反方向/垂直方向推算标记几何：返回 (方向单位向量, 法向量)。
pub(super) fn direction(tip: (f32, f32), from: (f32, f32)) -> Option<(f32, f32, f32, f32)> {
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= f32::EPSILON {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    Some((ux, uy, -uy, ux))
}
