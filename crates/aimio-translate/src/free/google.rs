//! Google 翻译的匿名接口（Chrome 词典协议）：GET 一段纯文本，返回译文。

use serde_json::Value;

use crate::provider::{CancelToken, ProviderError, TranslationProvider, TranslationRequest};

use super::markup::prepare;
use super::{agent, http_error};

const URL: &str = "https://clients5.google.com/translate_a/t";
/// 单个 q 的 UTF-8 字节上限：百分号编码后仍远低于 URL 长度限制。
const MAX_TEXT_BYTES: usize = 1600;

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
            let mut joined = String::new();
            for chunk in chunks(text, MAX_TEXT_BYTES) {
                if cancel.is_cancelled() {
                    return Err(ProviderError::Cancelled);
                }
                joined.push_str(&self.request(chunk)?);
            }
            translations.push(joined);
        }
        let translation = prepared.restore(&translations)?;
        on_chunk(&translation);
        Ok(translation)
    }
}

/// 按 UTF-8 字节切分，尽量在空白处断开（不切断多字节字符）。
fn chunks(text: &str, max_bytes: usize) -> Vec<&str> {
    if text.len() <= max_bytes {
        return vec![text];
    }
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let mut end = (start + max_bytes).min(text.len());
        while end > start && !text.is_char_boundary(end) {
            end -= 1;
        }
        if end == start {
            end = start + text[start..].chars().next().map_or(1, char::len_utf8);
        }
        if end < text.len()
            && let Some((offset, ch)) = text[start..end]
                .char_indices()
                .rev()
                .find(|(_, ch)| ch.is_whitespace())
            && offset > (end - start) / 2
        {
            end = start + offset + ch.len_utf8();
        }
        chunks.push(&text[start..end]);
        start = end;
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_one_chunk() {
        assert_eq!(chunks("hello", 100), ["hello"]);
    }

    #[test]
    fn long_text_splits_on_whitespace_without_breaking_chars() {
        let text = "中文 ".repeat(800);
        let pieces = chunks(&text, 1600);
        assert!(pieces.len() > 1);
        assert!(pieces.iter().all(|piece| piece.len() <= 1600));
        assert_eq!(pieces.concat(), text);
        assert!(pieces.iter().all(|piece| !piece.is_empty()));
    }

    #[test]
    fn long_text_with_multibyte_whitespace_does_not_panic() {
        for space in ["\u{3000}", "\u{00A0}"] {
            let text = format!("这是一段包含多字节空白的文本{space}").repeat(120);
            let pieces = chunks(&text, MAX_TEXT_BYTES);
            assert!(pieces.len() > 1);
            assert!(pieces.iter().all(|piece| piece.len() <= MAX_TEXT_BYTES));
            assert_eq!(pieces.concat(), text);
        }
    }
}
