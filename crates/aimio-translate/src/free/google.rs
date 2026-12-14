//! Google 翻译的匿名接口（Chrome 词典协议）：GET 一段纯文本，返回译文。

use serde_json::Value;

use crate::provider::{CancelToken, ProviderError, TranslationProvider, TranslationRequest};

use super::markup::{MAX_TEXT_BYTES, prepare};
use super::{agent, http_error, status_error};

const URL: &str = "https://clients5.google.com/translate_a/t";

/// 匿名免费源；无需 key，目标固定简体中文。
pub struct GoogleFree {
    agent: ureq::Agent,
}

impl GoogleFree {
    pub fn new(proxy: Option<&str>) -> Self {
        Self {
            agent: agent(proxy),
        }
    }

    /// 请求一段文本；过长时由调用方先切分。
    fn request(&self, text: &str) -> Result<String, ProviderError> {
        let response = self
            .agent
            .get(URL)
            .query("client", "dict-chrome-ex")
            .query("sl", "auto")
            .query("tl", "zh-CN")
            .query("q", text)
            .call()
            .map_err(http_error)?;
        let code = response.status().as_u16();
        if !(200..300).contains(&code) {
            return Err(status_error(response, code));
        }
        let payload: Value = response
            .into_body()
            .read_json()
            .map_err(|error| ProviderError::Protocol(error.to_string()))?;
        let item = payload
            .as_array()
            .and_then(|items| items.first())
            .ok_or_else(|| ProviderError::Protocol("google returned no translation".into()))?;
        // 常见格式 `[["译文","en"]]`；兼容纯字符串与扁平数组。
        let translated = item
            .as_array()
            .and_then(|pair| pair.first())
            .and_then(Value::as_str)
            .or_else(|| item.as_str())
            .ok_or_else(|| ProviderError::Protocol("google returned no text".into()))?;
        Ok(translated.to_owned())
    }
}

impl Default for GoogleFree {
    fn default() -> Self {
        Self::new(None)
    }
}

impl TranslationProvider for GoogleFree {
    fn name(&self) -> &str {
        "free:google"
    }

    fn translate(
        &self,
        request: &TranslationRequest,
        cancel: &CancelToken,
        on_chunk: &mut dyn FnMut(&str),
    ) -> Result<String, ProviderError> {
        let prepared = prepare(&request.source);
        if prepared.texts().is_empty() {
            return Ok(request.source.clone());
        }
        let mut translations = Vec::with_capacity(prepared.texts().len());
        for text in prepared.texts() {
            if cancel.is_cancelled() {
                return Err(ProviderError::Cancelled);
            }
            // prepare 已按与本接口一致的 `MAX_TEXT_BYTES` 字节预算切分（切点优先标点 /
            // 空白，绝不切断多字节字符），这里不再做第二次硬切。
            debug_assert!(text.len() <= MAX_TEXT_BYTES);
            translations.push(self.request(text)?);
        }
        let translation = prepared.restore(&translations)?;
        on_chunk(&translation);
        Ok(translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepared_segments_satisfy_the_google_byte_budget() {
        // 600 汉字 ≈1800 字节：markup 按字符（1800）预切时不触发，本源再按字节硬切
        // 在句中（审计发现 9）。统一字节口径后 prepare 的输出直接满足本接口的字节限，
        // 每个切点都在字符边界，拼回与原文逐字符一致。
        let text = "汉".repeat(600);
        let prepared = prepare(&text);
        assert!(prepared.texts().len() > 1);
        assert!(
            prepared
                .texts()
                .iter()
                .all(|text| text.len() <= MAX_TEXT_BYTES)
        );
        let owned: Vec<String> = prepared
            .texts()
            .iter()
            .map(|text| (*text).to_owned())
            .collect();
        let restored = prepared.restore(&owned).expect("restore");
        assert_eq!(restored, text);
        assert_eq!(restored.chars().count(), 600);
    }
}
