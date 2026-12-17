//! 演示与测试用的假 provider：把原文包装成"译文"，不发起任何网络请求。

use std::thread;
use std::time::Duration;

use crate::provider::{CancelToken, ProviderError, TranslationProvider, TranslationRequest};

/// 逐段返回"译文"的假 provider。
///
/// 用于无 API key 时端到端验证翻译闭环（进度、中断、缓存、导出），以及单元测试
/// （standards/01 §2：外部交互一律 mock，测试不发真实网络请求）。
pub struct EchoProvider {
    /// 每段之间的模拟延迟——用来观察进度与中断。
    pub delay: Duration,
}

impl EchoProvider {
    /// 不延迟的假 provider。(`Default` 已按审计 18·20 删除:全仓无人调用;
    /// 构造一律走 [`EchoProvider::new`] / [`EchoProvider::with_delay`]。)
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            delay: Duration::ZERO,
        }
    }

    /// 带模拟延迟的假 provider。
    pub fn with_delay(delay: Duration) -> Self {
        Self { delay }
    }
}

impl TranslationProvider for EchoProvider {
    fn name(&self) -> &str {
        "echo（演示用假 provider）"
    }

    fn translate(
        &self,
        request: &TranslationRequest,
        cancel: &CancelToken,
        on_chunk: &mut dyn FnMut(&str),
    ) -> Result<String, ProviderError> {
        // 按字符分片推送，便于界面观察流式增量；每片之间检查取消。
        // 标题把前缀插在 `#` 之后，保持标题标记仍在行首（否则演示时标题会退化成段落）。
        let marker_len = request.source.len() - request.source.trim_start_matches('#').len();
        let (marker, body) = request.source.split_at(marker_len);
        let translation = if !marker.is_empty() && !body.trim().is_empty() {
            format!("{marker} 【译文】{}", body.trim_start())
        } else {
            format!("【译文】{}", request.source)
        };
        for chunk in translation.chars().collect::<Vec<_>>().chunks(8) {
            if cancel.is_cancelled() {
                return Err(ProviderError::Cancelled);
            }
            let text: String = chunk.iter().collect();
            on_chunk(&text);
            if !self.delay.is_zero() {
                thread::sleep(self.delay);
            }
        }
        if cancel.is_cancelled() {
            return Err(ProviderError::Cancelled);
        }
        Ok(translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echoes_source_and_streams_chunks() {
        let provider = EchoProvider::new();
        let cancel = CancelToken::new();
        let mut chunks = Vec::new();
        let translation = provider
            .translate(
                &TranslationRequest::to_chinese("Hello"),
                &cancel,
                &mut |chunk| chunks.push(chunk.to_owned()),
            )
            .unwrap();

        assert_eq!(translation, "【译文】Hello");
        assert_eq!(chunks.concat(), translation);
    }

    #[test]
    fn heading_prefix_stays_after_the_markers() {
        let provider = EchoProvider::new();
        let cancel = CancelToken::new();
        let translation = provider
            .translate(
                &TranslationRequest::to_chinese("## 标题"),
                &cancel,
                &mut |_| {},
            )
            .unwrap();
        assert_eq!(translation, "## 【译文】标题");
    }

    #[test]
    fn cancelled_before_start_returns_cancelled() {
        let provider = EchoProvider::new();
        let cancel = CancelToken::new();
        cancel.cancel();

        let error = provider
            .translate(
                &TranslationRequest::to_chinese("Hello"),
                &cancel,
                &mut |_| {},
            )
            .unwrap_err();
        assert_eq!(error, ProviderError::Cancelled);
    }

    #[test]
    fn cancel_mid_stream_stops_translation() {
        let provider = EchoProvider::with_delay(Duration::from_millis(2));
        let cancel = CancelToken::new();
        let mut seen = 0;
        let result = provider.translate(
            &TranslationRequest::to_chinese("一段足够长的原文，让分片推送有多个来回"),
            &cancel,
            &mut |_| {
                seen += 1;
                if seen == 2 {
                    cancel.cancel();
                }
            },
        );

        assert_eq!(result.unwrap_err(), ProviderError::Cancelled);
        assert!(seen <= 3, "停止后不应继续推送分片（实际 {seen}）");
    }
}
