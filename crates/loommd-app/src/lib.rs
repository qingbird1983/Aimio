//! 应用层：窗口与 gpui-kit 组件组装（编辑器 / 预览 / 对照视图 / 翻译界面）。
//!
//! 依赖边界（standards/01 §2）：组合各库 crate + gpui-kit——**gpui-kit 的接触面收在本 crate**，
//! 其余 crate 保持零框架依赖（升级 gpui-kit 时只核对本层，见方案 §6）。

/// TODO(Q-005, 2026-12-04): 窗口与视图组装占位，真正入口随 Q-005 落地。
pub fn run() {
    println!("loommd skeleton (Q-001): UI lands in Q-005");
}
