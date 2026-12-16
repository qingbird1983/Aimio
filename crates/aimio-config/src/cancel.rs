//! 协作式取消令牌：翻译 provider（Q-004）与更新下载（Q-062）共用同一语义实现。
//!
//! 放在零依赖的 [`crate`]（基础层）：两个网络 crate 都依赖 config，单向收敛成
//! 一份拷贝，消除「改一处漏一面」的人肉同步（审计 16·20）。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// 取消令牌：UI 线程置位，后台线程轮询。
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// 未取消的令牌。
    pub fn new() -> Self {
        Self::default()
    }

    /// 请求取消。
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// 是否已请求取消。
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_is_visible_across_clones() {
        let token = CancelToken::new();
        let cloned = token.clone();
        assert!(!cloned.is_cancelled());
        token.cancel();
        assert!(cloned.is_cancelled(), "clone shares the flag");
    }
}
