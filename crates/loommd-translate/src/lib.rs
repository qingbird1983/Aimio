//! 翻译域纯逻辑：块切分与哈希键、原文块 → 译文块映射、provider 抽象、译文缓存、重试与限流。
//!
//! 依赖边界（standards/01 §2）：零 UI；**网络只在此 crate**（provider 实现层）。
//! HTTP 客户端选型（reqwest vs ureq）随 Q-002 定，见 standards/02 附录 A。
