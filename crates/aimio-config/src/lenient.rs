//! 宽容反序列化(审计 18·7):手改配置写错一个枚举值 / 数值溢出,只回退该字段,
//! 整份配置不再报废换默认(`.json.bad`)——数值字段已有 clamp 先例,
//! `LocaleChoice` 是第一个宽容枚举,本模块把同一策略铺到其余偏好类枚举与
//! u8 字段上(值只落合法档位,不影响安全面)。覆盖测试见 tests/config.rs 的
//! `a_bad_enum_value_degrades_that_field_instead_of_the_whole_config`。

use serde::Deserialize as _;

/// 为「未知值回默认」的枚举生成 `Deserialize` 实现;
/// `$literal` 是 serde rename 后的字面量,可多选一(`"a" | "b" => Ctor`)。
macro_rules! lenient_enum {
    ($name:ident { $($($literal:literal)|+ => $ctor:expr),+ $(,)? }) => {
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                // 先取 Value 再比对（审计 43·14，与 lenient_u8 同口径）：直接
                // `String::deserialize` 会让类型写错（如 `"theme": 5`）报废整份
                // 配置；非字符串值回 Default 只降级本字段。
                let value = serde_json::Value::deserialize(deserializer)?;
                let raw = value.as_str().unwrap_or_default();
                Ok(match raw {
                    $($($literal)|+ => $ctor,)+
                    _ => <$name as Default>::default(),
                })
            }
        }
    };
}
pub(crate) use lenient_enum;

/// u8 字段宽容读取:装不下的手改值(如 `"rail_opacity": 300`)收敛到 `u8::MAX`,
/// load 入口已有的 clamp 会把它压回合法档位;类型写坏(null / 字符串)回 0 走下限。
pub(crate) fn lenient_u8<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(u8::try_from(value.as_u64().unwrap_or_default()).unwrap_or(u8::MAX))
}
