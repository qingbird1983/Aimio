//! `aimio-md` 兼容门面：解析实现已迁入 `aimio-markdown::parse`（Phase-12 M1）。
//! 迁移期保留旧 crate 名供既有调用方使用，最终删除（ADR-0015）。

pub use aimio_markdown::parse::*;
