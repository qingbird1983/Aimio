//! 薄门面：核心 L3 数据类型重导出（app 侧路径兼容；部分类型仅测试消费）。

// 门面性质：导出按路径兼容保留，非测试构建下个别项暂无生产消费方。
#![allow(unused_imports)]

pub(crate) use aimio_markdown::typeset::types::{
    DisplayOptions, Item, LaidDoc, MarkVisibility, UiState,
};
