//! 工作区标识色与首字母（Q-233）：纯逻辑，零 UI。
//!
//! 颜色持久化在 `Config.workspace_colors`（路径 → `#rrggbb`）：添加工作区 / 首次补齐时
//! 随机生成低饱和彩色；查询按 `same_path` 容错大小写与 `\\?\` 前缀。

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hash};
use std::path::Path;

use aimio_config::Config;

/// 低饱和范围：饱和度 0.38~0.52、亮度 0.42~0.52（中暗柔和色，白字徽标可读）。
const SAT_STEPS: u64 = 15;
const LIGHT_STEPS: u64 = 11;

/// 工作区颜色表的键（工作区路径原文，与 `Config.workspaces` 同写法）。
pub fn workspace_color_key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// 添加工作区 / 首次补色时的随机低饱和彩色（`#rrggbb`）。
pub fn generate_workspace_color(seed: impl Hash) -> String {
    color_from_bits(RandomState::new().hash_one(seed))
}

/// 工作区当前颜色 hex：优先持久化值（same_path 匹配），缺失时按路径确定性回退。
pub fn workspace_color_hex(config: &Config, path: &Path) -> String {
    if let Some((_, color)) = config
        .workspace_colors
        .iter()
        .find(|(key, color)| crate::same_path(Path::new(key.as_str()), path) && is_hex_color(color))
    {
        return color.clone();
    }
    fallback_color(path)
}

/// 为指定工作区生成并写入一份新的随机低饱和标识色（覆盖同路径旧色）；返回该 hex。
pub fn assign_workspace_color(config: &mut Config, path: &Path) -> String {
    forget_workspace_color(config, path);
    let salt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let color = generate_workspace_color((path.to_string_lossy().as_ref(), salt));
    config
        .workspace_colors
        .insert(workspace_color_key(path), color.clone());
    color
}

/// 为 `config.workspaces` 中缺色的工作区随机补色并写入 map；有变化返回 true。
pub fn ensure_workspace_colors(config: &mut Config) -> bool {
    let mut changed = false;
    let workspaces = config.workspaces.clone();
    for ws in workspaces {
        let path = Path::new(ws.as_str());
        let has = config.workspace_colors.iter().any(|(key, color)| {
            crate::same_path(Path::new(key.as_str()), path) && is_hex_color(color)
        });
        if !has {
            assign_workspace_color(config, path);
            changed = true;
        }
    }
    changed
}

/// 移除工作区时清掉其颜色（重新添加会生成新色）。
pub fn forget_workspace_color(config: &mut Config, path: &Path) {
    config
        .workspace_colors
        .retain(|key, _| !crate::same_path(Path::new(key.as_str()), path));
}

/// 工作区名首字母（徽标）：首个字母数字字符，拉丁字母大写；空/无字母数字 → `?`。
pub fn workspace_initial(label: &str) -> String {
    label
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().next().unwrap_or(ch).to_string())
        .unwrap_or_else(|| "?".to_owned())
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn fallback_color(path: &Path) -> String {
    let key = workspace_color_key(path).to_ascii_lowercase();
    // FNV-1a 64：跨重启稳定的确定性哈希（不依赖进程随机种子）。
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in key.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    color_from_bits(hash)
}

fn color_from_bits(bits: u64) -> String {
    let hue = (bits % 360) as f32;
    let sat = 0.38 + ((bits >> 9) % SAT_STEPS) as f32 / 100.0;
    let light = 0.42 + ((bits >> 17) % LIGHT_STEPS) as f32 / 100.0;
    hsl_hex(hue, sat, light)
}

fn hsl_hex(hue: f32, sat: f32, light: f32) -> String {
    let chroma = (1. - (2. * light - 1.).abs()) * sat;
    let hp = (hue / 60.).rem_euclid(6.);
    let x = chroma * (1. - (hp % 2. - 1.).abs());
    let (r, g, b) = match hp as u32 {
        0 => (chroma, x, 0.),
        1 => (x, chroma, 0.),
        2 => (0., chroma, x),
        3 => (0., x, chroma),
        4 => (x, 0., chroma),
        _ => (chroma, 0., x),
    };
    let m = light - chroma / 2.;
    let to = |v: f32| ((v + m) * 255.).round().clamp(0., 255.) as u8;
    format!("#{:02x}{:02x}{:02x}", to(r), to(g), to(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hsl_of(hex: &str) -> (f32, f32, f32) {
        let r = u32::from_str_radix(&hex[1..3], 16).expect("r") as f32 / 255.;
        let g = u32::from_str_radix(&hex[3..5], 16).expect("g") as f32 / 255.;
        let b = u32::from_str_radix(&hex[5..7], 16).expect("b") as f32 / 255.;
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let l = (max + min) / 2.;
        let d = max - min;
        let s = if d == 0. {
            0.
        } else {
            d / (1. - (2. * l - 1.).abs())
        };
        (0., s, l)
    }

    #[test]
    fn generated_colors_are_low_saturation_hex() {
        for seed in 0..64u32 {
            let hex = generate_workspace_color(seed);
            assert!(is_hex_color(&hex), "bad hex {hex}");
            let (_, sat, light) = hsl_of(&hex);
            assert!((0.34..=0.56).contains(&sat), "saturation {sat} for {hex}");
            assert!(
                (0.40..=0.55).contains(&light),
                "lightness {light} for {hex}"
            );
        }
        let unique: std::collections::HashSet<_> =
            (0..32u32).map(generate_workspace_color).collect();
        assert!(
            unique.len() > 8,
            "colors vary across seeds: {}",
            unique.len()
        );
    }

    #[test]
    fn ensure_persists_once_and_lookup_matches_same_path() {
        let mut config = Config {
            workspaces: vec!["E:\\Work\\One".to_owned(), "E:\\Work\\Two".to_owned()],
            ..Config::default()
        };
        assert!(
            ensure_workspace_colors(&mut config),
            "first pass fills colors"
        );
        assert_eq!(config.workspace_colors.len(), 2);
        let first: Vec<String> = config.workspace_colors.values().cloned().collect();
        assert!(
            !ensure_workspace_colors(&mut config),
            "second pass is stable"
        );
        assert_eq!(
            first,
            config
                .workspace_colors
                .values()
                .cloned()
                .collect::<Vec<_>>()
        );
        let hex = workspace_color_hex(&config, Path::new("E:\\Work\\One"));
        assert!(config.workspace_colors.values().any(|v| v == &hex));

        forget_workspace_color(&mut config, Path::new("e:\\work\\one"));
        assert_eq!(config.workspace_colors.len(), 1);
        let fallback = workspace_color_hex(&config, Path::new("E:\\Work\\One"));
        assert!(is_hex_color(&fallback));
        assert_eq!(
            fallback,
            workspace_color_hex(&config, Path::new("e:\\work\\one")),
            "fallback is deterministic"
        );
    }

    #[test]
    fn initial_takes_first_alphanumeric_uppercased() {
        assert_eq!(workspace_initial("Aimio-MD"), "A");
        assert_eq!(workspace_initial("  aimio"), "A");
        assert_eq!(workspace_initial("中文项目"), "中");
        assert_eq!(workspace_initial(""), "?");
        assert_eq!(workspace_initial("---"), "?");
        assert_eq!(workspace_initial("9lives"), "9");
    }
}
