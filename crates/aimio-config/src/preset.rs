//! 内置模型商预设：种类与默认连接参数（设置页下拉顺序与填充值）。

use serde::Serialize;

/// 内置模型商预设。`Custom` 表示用户自己填地址与模型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    #[default]
    DeepSeek,
    OpenCodeGo,
    ZhipuGlm,
    Custom,
}

crate::lenient::lenient_enum!(ProviderKind {
    "deepseek" => ProviderKind::DeepSeek,
    "open_code_go" => ProviderKind::OpenCodeGo,
    "zhipu_glm" => ProviderKind::ZhipuGlm,
    "custom" => ProviderKind::Custom,
});

/// 模型商的默认连接参数。
pub struct ProviderPreset {
    pub base_url: &'static str,
    pub model: &'static str,
}

impl ProviderKind {
    /// 全部预设（设置页下拉顺序）。
    pub const ALL: [Self; 4] = [
        Self::DeepSeek,
        Self::OpenCodeGo,
        Self::ZhipuGlm,
        Self::Custom,
    ];

    /// 选中模型商时填入的默认 base_url / 模型；`Custom` 不覆盖用户输入。
    pub fn preset(self) -> ProviderPreset {
        match self {
            // DeepSeek：根域名，不带 /v1（官方 OpenAI 兼容接口）。
            Self::DeepSeek => ProviderPreset {
                base_url: "https://api.deepseek.com",
                model: "deepseek-flash",
            },
            // OpenCode Go：OpenAI 兼容网关（官方文档 console/go 与 docker-agent 均为 zen/go/v1）。
            Self::OpenCodeGo => ProviderPreset {
                base_url: "https://opencode.ai/zen/go/v1",
                model: "deepseek-v4-pro",
            },
            // 智谱 GLM：OpenAI 兼容入口；GLM-5.2 是仍支持 thinking.type = disabled 的最新模型
            // （GLM-5.3 起传 disabled 会报错）。
            Self::ZhipuGlm => ProviderPreset {
                base_url: "https://open.bigmodel.cn/api/paas/v4",
                model: "glm-5.2",
            },
            Self::Custom => ProviderPreset {
                base_url: "",
                model: "",
            },
        }
    }
}
