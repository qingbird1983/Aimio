//! 应用层：窗口与 gpui-kit 组件组装（预览 / 编辑器 / 对照视图 / 翻译界面）。
//!
//! 依赖边界（standards/01 §2）：组合各库 crate + gpui-kit——**gpui-kit 的接触面收在本 crate**，
//! 其余 crate 保持零框架依赖（升级 gpui-kit 时只核对本层，见方案 §6）。

mod preview;

pub use preview::run;
