//! 无头端口实现：确定性 FixedMetrics（`TextEngine`）、媒体桩（`MediaProvider`）与占位文案。

use std::collections::HashMap;
use std::fs;
use std::io::Read;

use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaProvider, TextEngine,
};
use aimio_markdown::scene::{Color, FontMetrics, FontSpec};
use serde_json::Value;

use crate::error::{CliError, ErrorCode, io_error};

pub const MAX_METRICS_BYTES: usize = 1024 * 1024;

/// 字符度量表：所有数值均为相对字号的系数（`measure = factor * font.size`、度量为 `ratio * font.size`）。
#[derive(Debug, Clone)]
pub struct MetricsConfig {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    pub x_height: f32,
    pub cap_height: f32,
    pub cell: f32,
    pub space: f32,
    pub default: f32,
    pub wide: f32,
    pub widths: HashMap<char, f32>,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            ascent: 0.8,
            descent: 0.2,
            line_gap: 0.0,
            x_height: 0.5,
            cap_height: 0.7,
            cell: 0.6,
            space: 0.28,
            default: 0.55,
            wide: 1.0,
            widths: HashMap::new(),
        }
    }
}

fn non_negative(value: &Value, field: &str) -> Result<f32, String> {
    let Some(number) = value.as_f64() else {
        return Err(format!("metrics field `{field}` must be a number"));
    };
    if !number.is_finite() || number < 0.0 {
        return Err(format!(
            "metrics field `{field}` must be a finite non-negative number"
        ));
    }
    let converted = number as f32;
    if !converted.is_finite() {
        return Err(format!("metrics field `{field}` is out of range"));
    }
    Ok(converted)
}

impl MetricsConfig {
    /// `--metrics` 参数：以 `{` 开头按内联 JSON，否则按 JSON 文件路径读取。
    pub fn from_arg(raw: &str) -> Result<Self, CliError> {
        let text = if raw.trim_start().starts_with('{') {
            raw.to_owned()
        } else {
            read_metrics_file(raw)?
        };
        let value: Value = serde_json::from_str(&text).map_err(|error| {
            CliError::invalid_argument(format!("invalid metrics JSON: {error}"))
        })?;
        Self::from_value(&value).map_err(CliError::invalid_argument)
    }

    pub fn from_value(value: &Value) -> Result<Self, String> {
        let Some(object) = value.as_object() else {
            return Err("metrics JSON must be an object".to_owned());
        };
        let mut config = Self::default();
        for (key, item) in object {
            match key.as_str() {
                "ascent" => config.ascent = non_negative(item, key)?,
                "descent" => config.descent = non_negative(item, key)?,
                "line_gap" => config.line_gap = non_negative(item, key)?,
                "x_height" => config.x_height = non_negative(item, key)?,
                "cap_height" => config.cap_height = non_negative(item, key)?,
                "cell" => config.cell = non_negative(item, key)?,
                "space" => config.space = non_negative(item, key)?,
                "default" => config.default = non_negative(item, key)?,
                "wide" => config.wide = non_negative(item, key)?,
                "widths" => {
                    let Some(widths) = item.as_object() else {
                        return Err("metrics field `widths` must be an object".to_owned());
                    };
                    for (text, width) in widths {
                        let mut chars = text.chars();
                        let Some(ch) = chars.next() else {
                            return Err(
                                "metrics `widths` keys must be single characters".to_owned()
                            );
                        };
                        if chars.next().is_some() {
                            return Err(format!(
                                "metrics `widths` key `{text}` must be a single character"
                            ));
                        }
                        config.widths.insert(ch, non_negative(width, "widths")?);
                    }
                }
                other => {
                    return Err(format!("unknown metrics field `{other}`"));
                }
            }
        }
        Ok(config)
    }
}

fn read_metrics_file(path: &str) -> Result<String, CliError> {
    let file = fs::File::open(path).map_err(|error| io_error("open metrics file", &error))?;
    let mut bytes = Vec::new();
    file.take((MAX_METRICS_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| io_error("read metrics file", &error))?;
    if bytes.len() > MAX_METRICS_BYTES {
        return Err(CliError::new(
            ErrorCode::InputTooLarge,
            format!("metrics file exceeds {MAX_METRICS_BYTES} bytes"),
        ));
    }
    String::from_utf8(bytes).map_err(|error| {
        CliError::new(
            ErrorCode::InvalidInput,
            format!("metrics file is not valid UTF-8: {error}"),
        )
    })
}

/// 确定性无头文本度量：不读系统字体、不依赖平台。
#[derive(Debug, Clone)]
pub struct FixedMetrics {
    config: MetricsConfig,
}

impl FixedMetrics {
    pub fn new(config: MetricsConfig) -> Self {
        Self { config }
    }

    fn safe_size(font: &FontSpec) -> f32 {
        if font.size.is_finite() && font.size > 0.0 {
            font.size
        } else {
            16.0
        }
    }

    fn factor(&self, ch: char, font: &FontSpec) -> f32 {
        if let Some(width) = self.config.widths.get(&ch) {
            return *width;
        }
        if ch == ' ' {
            return self.config.space;
        }
        if font.monospace {
            return self.config.cell;
        }
        if ch.is_ascii() {
            return self.config.default;
        }
        if (ch as u32) >= 0x2E80 {
            return self.config.wide;
        }
        self.config.default
    }
}

impl TextEngine for FixedMetrics {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        let sum: f32 = text.chars().map(|ch| self.factor(ch, font)).sum();
        let width = sum * Self::safe_size(font);
        if width.is_finite() { width } else { 0.0 }
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        let size = Self::safe_size(font);
        FontMetrics {
            ascent: self.config.ascent * size,
            descent: self.config.descent * size,
            line_gap: self.config.line_gap * size,
            x_height: self.config.x_height * size,
            cap_height: self.config.cap_height * size,
            cell: self.config.cell * size,
        }
    }
}

/// 无头媒体桩：不解码图片、不排版公式/图表（后续由独立适配器接入）。
pub struct HeadlessMedia;

impl MediaProvider for HeadlessMedia {
    fn load_image(&self, _request: &ImageRequest<'_>) -> Option<ImageAsset> {
        None
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        None
    }

    fn layout_math(
        &self,
        _source: &str,
        _display: bool,
        _size: f32,
        _color: Color,
    ) -> Option<MathAsset> {
        None
    }

    fn layout_mermaid(
        &self,
        _source: &str,
        _width: f32,
        _background: Color,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        Err("mermaid layout unavailable in headless core".to_owned())
    }
}

/// 占位本地化端口：返回稳定 key 文本（不依赖 i18n 资源）。
pub struct PlainLocalizer;

impl Localizer for PlainLocalizer {
    fn text(&self, key: &str) -> String {
        key.to_owned()
    }
}
