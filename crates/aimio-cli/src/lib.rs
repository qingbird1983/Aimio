//! aimio-core 的核心无头 CLI 库（零 UI 依赖）。
//!
//! CLI 只做参数解析、端口注入（确定性度量/无头媒体桩/占位文案）、
//! 调用 `aimio-markdown` 公开入口、JSON 序列化与错误/退出码映射。

pub mod args;
pub mod commands;
pub mod envelope;
pub mod error;
pub mod metrics;

pub use commands::{dispatch, known_command};
pub use envelope::{OutputFormat, SCHEMA_VERSION};
