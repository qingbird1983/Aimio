//! Flowchart 图模型与分层布局：回边分类、rank、虚节点、barycenter 层序、
//! 通道/层间距、交叉轴 PAV 与子图标题预留。
//!
//! 全部几何在 canonical（交叉轴 cross, 主轴 primary）坐标内计算：rank 增大方向恒为
//! primary 正方向（与四方向无关）；输出前由 [`Graph::map`] 统一映射到最终方向。

use super::super::parse::Shape;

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

pub(super) use super::graph_layout::build;
