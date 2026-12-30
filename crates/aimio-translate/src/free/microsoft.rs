//! Microsoft Edge 翻译的匿名接口：POST 一组纯文本，返回逐条译文。

use serde::Deserialize;

use crate::provider::{CancelToken, ProviderError, TranslationProvider, TranslationRequest};

use super::markup::prepare;
use super::{agent, batches, http_error, status_error};

const URL: &str =
    "https://edge.microsoft.com/translate/translatetext?from=&to=zh-Hans&isEnterpriseClient=false";
const MAX_BATCH_ITEMS: usize = 32;
const MAX_BATCH_CHARS: usize = 4500;

/// 匿名免费源；无需 key，目标固定简体中文。
pub struct MicrosoftFree {
    agent: ureq::Agent,
}

impl MicrosoftFree {
    pub fn new(proxy: Option<&str>) -> Self {
        Self {
            agent: agent(proxy),
        }
    }

    /// 发送一批**已 escape** 的文本；返回逐条译文（调用方按原顺序恢复）。
    fn translate_batch(&self, escaped: &[String]) -> Result<Vec<String>, ProviderError> {
        let response = self
            .agent
            .post(URL)
            .send_json(escaped)
            .map_err(http_error)?;
        let code = response.status().as_u16();
        if !(200..300).contains(&code) {
            return Err(status_error(response, code));
        }
        let body: Vec<Entry> = super::read_json_limited(response, super::MAX_FREE_RESPONSE_BYTES)?;
        if body.len() != escaped.len() {
            return Err(ProviderError::Protocol(format!(
                "microsoft returned {} of {} items",
                body.len(),
                escaped.len()
            )));
        }
        body.into_iter()
            .map(|entry| {
                entry
                    .translations
                    .into_iter()
                    .next()
                    .map(|translation| decode_html(&translation.text))
                    .ok_or_else(|| ProviderError::Protocol("microsoft returned no text".into()))
            })
            .collect()
    }
}

impl Default for MicrosoftFree {
    fn default() -> Self {
        Self::new(None)
    }
}

#[derive(Deserialize)]
struct Entry {
    translations: Vec<MicrosoftTranslation>,
}

#[derive(Deserialize)]
struct MicrosoftTranslation {
    text: String,
}

impl TranslationProvider for MicrosoftFree {
    fn name(&self) -> &str {
        "free:microsoft"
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
        // 按真正发送的 escape 后文本计预算：`<` → `&lt;` 等 1→4 膨胀可让「按原长
        // 分批」的批次超接口限制整批 400（审计 16 备忘）。
        let escaped: Vec<String> = prepared
            .texts()
            .iter()
            .map(|text| escape_html(text))
            .collect();
        for batch in batches(&escaped, MAX_BATCH_ITEMS, MAX_BATCH_CHARS) {
            if cancel.is_cancelled() {
                return Err(ProviderError::Cancelled);
            }
            translations.extend(self.translate_batch(batch)?);
        }
        let translation = prepared.restore(&translations)?;
        on_chunk(&translation);
        Ok(translation)
    }
}

/// 接口按 HTML 处理文本：`& < >` 先转义，返回后统一解码一次。
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn decode_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        // 实体窗口上限 32 字符：无分号的长串（异常响应可达 2MB）不再每遇 `&`
        // 重扫到末尾，避免 O(n²)（审计 45 附录）。
        let end = after
            .char_indices()
            .take(32)
            .find_map(|(offset, ch)| (ch == ';').then_some(offset));
        let Some(end) = end else {
            out.push('&');
            rest = after;
            continue;
        };
        let entity = &after[..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            _ => entity.strip_prefix('#').and_then(|number| {
                let code = if let Some(hex) = number
                    .strip_prefix('x')
                    .or_else(|| number.strip_prefix('X'))
                {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    number.parse().ok()
                }?;
                char::from_u32(code)
            }),
        };
        match decoded {
            Some(ch) => out.push(ch),
            None => {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escaping_round_trips_common_text() {
        let text = "a < b & c > d";
        assert_eq!(decode_html(&escape_html(text)), text);
    }

    #[test]
    fn named_and_numeric_entities_decode() {
        assert_eq!(decode_html("&lt;&gt;&amp;&#39;&#x4F60;"), "<>&'你");
    }

    #[test]
    fn unknown_entity_is_left_alone() {
        assert_eq!(decode_html("&unknown;"), "&unknown;");
    }

    /// 密集 `<`/`&` 的单条在 escape 后也不得超批字符预算（审计 18·16：1→4/1→5
    /// 膨胀可让不预切的 1600 字节单条顶过 4500 字符限整批 400）。预切预算
    /// `MAX_TEXT_BYTES=900` 按膨胀上界收紧后，任一条 escape 后都贴线内。
    #[test]
    fn escaped_pieces_stay_within_the_batch_char_budget() {
        for text in [
            format!("a<{}", "<b".repeat(700)),
            "amper&".repeat(200),
            "汉字<混合&".repeat(180),
        ] {
            let prepared = prepare(&text);
            for piece in prepared.texts() {
                let escaped = escape_html(piece);
                assert!(
                    escaped.chars().count() <= MAX_BATCH_CHARS,
                    "{}-byte piece escapes to {} chars",
                    piece.len(),
                    escaped.chars().count()
                );
            }
        }
    }

    #[test]
    fn decode_html_unterminated_ampersands_stay_linear() {
        // 审计 45 附录：无分号 `&` 长串不再每遇 `&` 重扫到末尾（O(n²)）；未知实体上下文原样保留。
        let text = format!("{}&amp;tail", "&".repeat(200_000));
        let started = std::time::Instant::now();
        let decoded = decode_html(&text);
        let elapsed = started.elapsed();
        assert_eq!(
            decoded, text,
            "unknown entity context preserved byte-for-byte"
        );
        assert_eq!(decode_html("&amp;tail"), "&tail");
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "decode_html must be linear, took {elapsed:?}"
        );
    }
}
