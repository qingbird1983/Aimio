//! 脚注索引公开路径（设计 00：semantic::footnote）；实现位于 document::footnote
//! （按分层守卫，语义层不直接读 parse AST）。

pub use crate::document::footnote::*;
