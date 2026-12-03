//! 开发自动化（standards/01 §2）：样本生成 / 性能预算判定；不进入发布产物。
//! 经 `.cargo/config.toml` 的 alias 以 `cargo xtask <cmd>` 调用。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// 10 万字长文下限（Q-002 实测与 Q-005 滚动预算验收共用）。
const LONG_SAMPLE_CHARS: usize = 100_000;

/// 样本文档输出目录（临时产物，已 gitignore）。
const SAMPLES_DIR: &str = "tmp/samples";

/// 小样例模板：覆盖验收要求的全部块——中英混排、表格、代码块、任务列表、删除线、脚注，
/// 图片用 `{{IMAGE}}` 占位（运行时填入 data URL，样本自包含、不依赖外部文件）。
const SAMPLE_TEMPLATE: &str = r#"# LoomMD 预览样本文档

这是一段中英混排的正文：The quick brown fox jumps over the lazy dog，
混有 **中文粗体**、*斜体*、`inline_code()`、[链接](https://example.com) 与 ~~删除线~~。

## 任务列表

- [x] 已完成的任务
- [ ] 待办任务
- 普通列表项

## 表格

| 栏目 | English | 备注 |
| :-- | :-: | --: |
| 折行 | 中文按字 | 英文按词 |
| 滚动 | virtualization | 只渲染可视行 |

## 代码块

```rust
fn main() {
    println!("Hello, LoomMD");
}
```

## 引用

> 引用块里的中英混排，with `inline code` and **bold**.

## 图片

{{IMAGE}}

## 脚注

正文带脚注引用[^note]。

[^note]: 脚注内容：footnote definition with 中英混排。
"#;

/// 样例图片（内联进 data URL；gpui-kit 的 TextView 会内联解码 SVG）。
const SAMPLE_IMAGE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120" viewBox="0 0 320 120">
  <rect width="320" height="120" rx="12" fill="#e5e7eb"/>
  <text x="160" y="68" font-size="20" text-anchor="middle" fill="#374151">LoomMD sample image</text>
</svg>"##;

/// 长文档的重复单元：中文段落 + 粗体 + 行内代码 + 中英混排 + 列表 + 表格 + 代码块 + 引用，
/// 一单元 ≈ 200 字符，重复到超过 [`LONG_SAMPLE_CHARS`]。
const LONG_UNIT: &str = "\
## 中文小节与 **粗体混排** 段落

这是一段用于滚动性能实测的中文正文，混有 English words 与 `inline_code()`，行宽足够触发多次折行；
后续句子补充长度：排版引擎需要在大文档中保持每帧只布局可视区，这正是本样例要验证的关键行为。

- 列表项甲：包含 **中文粗体** 与 *斜体*
- 列表项乙：`monospace` 片段

| 栏目 | 数值 | 备注 |
|---|---|---|
| 折行 | 中文按字 | 英文按词 |
| 滚动 | 虚拟化 | 只渲染可视行 |

```rust
fn main() {
    println!(\"长文档中的代码块，验证 fence 内外的性能差异\");
}
```

> 引用块：紧跟表格，覆盖相邻块类型的滚动渲染。

";

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("samples") => {
            if let Err(error) = samples() {
                eprintln!("xtask samples: {error}");
                std::process::exit(1);
            }
        }
        Some("bench") => println!("TODO(Q-008, 2026-12-04): perf budget check not implemented yet"),
        _ => {
            eprintln!("usage: cargo xtask <samples|bench>");
            std::process::exit(2);
        }
    }
}

fn samples() -> io::Result<()> {
    let dir = project_root().join(SAMPLES_DIR);
    fs::create_dir_all(&dir)?;

    let sample = sample();
    fs::write(dir.join("sample.md"), &sample)?;

    let long = long_sample();
    fs::write(dir.join("long.md"), &long)?;

    println!("样本文档已写入 {}", dir.display());
    println!(
        "  sample.md  {} 字符（GFM 全覆盖 + 内联图片）",
        sample.chars().count()
    );
    println!(
        "  long.md    {} 字符（滚动预算验收用）",
        long.chars().count()
    );
    Ok(())
}

fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives inside the workspace")
        .to_path_buf()
}

fn sample() -> String {
    let image = format!(
        "![样例图片](data:image/svg+xml;base64,{})",
        base64(SAMPLE_IMAGE_SVG.as_bytes())
    );
    SAMPLE_TEMPLATE.replace("{{IMAGE}}", &image)
}

fn long_sample() -> String {
    let header =
        "# 性能实测：10 万字长文档\n\n本文档由 `cargo xtask samples` 生成，用于滚动预算验收。\n\n";
    let unit_chars = LONG_UNIT.chars().count();
    let repeats = LONG_SAMPLE_CHARS / unit_chars + 1;
    let mut text = String::with_capacity(header.len() + LONG_UNIT.len() * repeats);
    text.push_str(header);
    for section in 0..repeats {
        text.push_str(&format!("\n### 第 {section} 组\n\n"));
        text.push_str(LONG_UNIT);
    }
    text
}

/// 标准 base64（含 `=` 填充）——样本图片要内联进 data URL，而 xtask 保持零依赖。
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let triple = (u32::from(chunk[0]) << 16)
            | (u32::from(chunk.get(1).copied().unwrap_or(0)) << 8)
            | u32::from(chunk.get(2).copied().unwrap_or(0));
        out.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        out.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_sample_reaches_budget_length() {
        assert!(long_sample().chars().count() >= LONG_SAMPLE_CHARS);
    }

    #[test]
    fn sample_covers_acceptance_blocks() {
        let sample = sample();
        for marker in [
            "**中文粗体**",
            "~~删除线~~",
            "- [x]",
            "- [ ]",
            "| 栏目 |",
            "```rust",
            "> 引用块",
            "[^note]",
            "![样例图片](data:image/svg+xml;base64,",
        ] {
            assert!(sample.contains(marker), "sample must cover {marker}");
        }
        assert!(!sample.contains("{{IMAGE}}"));
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
