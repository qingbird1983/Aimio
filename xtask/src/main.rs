//! 开发自动化（standards/01 §2）：样本生成 / 性能预算判定；不进入发布产物。
//! 经 `.cargo/config.toml` 的 alias 以 `cargo xtask <cmd>` 调用。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aimio_i18n::Locale;
use aimio_md::Document;
use aimio_translate::{TranslationCache, ViewMode, plan, render_view, split_units};

/// 10 万字长文下限（Q-002 实测与 Q-005 滚动预算验收共用）。
const LONG_SAMPLE_CHARS: usize = 100_000;

/// 样本文档输出目录（临时产物，已 gitignore）。
const SAMPLES_DIR: &str = "tmp/samples";

/// bench 每项测量轮数：取中位数看典型耗时，取峰值做预算判定（偶发抖动不误报）。
const ROUNDS: usize = 5;

/// UI 线程链路预算：编辑停止后 UI 线程承担的纯逻辑（块切分 → 失效判定 → 对照渲染），
/// 必须落在一帧（16.7ms）内，给 TextView 的排版与绘制留出余量。
///
/// 整篇解析自 Q-010 起在后台线程执行，不占 UI 线程预算——它仍照旧测量并打印（无预算），
/// 以便回归时看得见；口径修订见 roadmap §4 决策日志。
const CHAIN_BUDGET: Duration = Duration::from_millis(16);

/// 小样例模板：覆盖验收要求的全部块——中英混排、表格、代码块、任务列表、删除线、脚注，
/// 图片用 `{{IMAGE}}` 占位（运行时填入 data URL，样本自包含、不依赖外部文件）。
const SAMPLE_TEMPLATE: &str = r#"# Aimio 预览样本文档

这是一段中英混排的正文：The quick brown fox jumps over the lazy dog，
混有 **中文粗体**、*斜体*、`inline_code()`、[链接](https://example.com) 与 ~~删除线~~。

## 任务列表

- [x] 已完成的任务
- [ ] 待办任务
- 普通列表项

## 表格

| 栏目 | English | 备注 |
| :-- | :-: | --: |
| **折行** | 中文按字 | *英文按词* |
| 滚动 | `virtualization` | 只渲染可视行 |
| 链接 | [示例](https://example.com) | ~~删除线~~ |

## 宽表

| 列一 | 列二 | 列三 | 列四 | 列五 | 列六 |
| :-- | :-: | --: | :-- | :-: | --: |
| 很宽的列内容甲很宽很宽的列 | wide column content text more | 12345 | 很宽的列内容乙很宽很宽 | more words extra | 67890 |

## 代码块

```rust
fn main() {
    println!("Hello, Aimio");
}
```

```python
def greet(name: str) -> str:
    return f"Hello, {name}"
```

```bash
printf '%s\n' "this is a deliberately long shell line used to exercise code block horizontal scrolling and wrapping behavior in the sample document"
```

```text
plain text block without highlighting
```

## 公式

块级公式：

$$
\int_0^1 x^2 \, dx = \frac{1}{3}
$$

$$
\sum_{i=1}^{n} i = \frac{n(n+1)}{2}, \qquad \sqrt[3]{x^2} \le \left( \frac{x+1}{2} \right)^2
$$

矩阵与多行：

$$
A = \begin{pmatrix} a & b \\ c & d \end{pmatrix}, \quad
f(x) = \begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}
$$

重音与字体：

$$
\hat{x} + \bar{y} + \vec{v}, \qquad \mathbb{R},\ \mathcal{A},\ \mathfrak{g},\ \mathsf{ABC},\ \mathtt{code},\ \mathbf{v}
$$

行内公式 $E = mc^2$ 与正文混排：质能方程 $E = mc^2$，以及 $a_i^2 + b_j^2 = c^2$ 与中文正文一起换行；行内失败公式 $\unknowncommand{x}$ 回退原文。

块级失败回退：

$$
\unknowncommand{x} + 1
$$

## 图表

```mermaid
graph LR
    A[开始] --> B[渲染]
    B --> C[完成]
```

```mermaid
flowchart TD
    A[读取 Markdown] --> B{代码块?}
    B -->|是| C[高亮渲染]
    B -->|否| D[普通段落]
    C --> E((完成))
    D --> E
    subgraph 语法
        C
    end
```

```mermaid
sequenceDiagram
    participant U as 用户
    participant A as Aimio
    U->>A: 打开文档
    A-->>U: 渲染预览
    Note over U,A: 实时重排
```

```mermaid
pie showData title 预览块占比
    "文本" : 45
    "代码" : 30
    "图表" : 25
```

```mermaid
classDiagram
    A <|-- B
```

## 高亮与引用链接

这里有 ==重点高亮== 文本，以及引用式链接 [示例][ref] 与引用式图片：

![引用图片][imgref]

## 引用

> 引用块里的中英混排，with `inline code` and **bold**.

## 图片

{{IMAGE}}

![GIF 样例](data:image/gif;base64,R0lGODdhGAAQAIEAAP+IAE6D/TTHJAAAACwAAAAAGAAQAEAIUAADCBwoUIDBgwYBKFyokCBBhAgZMnQ4EOJBiQspFrQoAGNDjRw7etQYIKRHACRNjgTJ8WTKlispqsT40qJLljZjOpwpsSbEmzJh0sT502NAADs=)

## HTML 图片

<img src="https://example.com/remote.png" alt="远程 HTML 图片样例" width="160">

段落内联按键 <kbd>Ctrl</kbd> + <kbd>S</kbd> 与普通文本。

![远程图片样例](https://example.com/remote.png)

## HTML

<div align="center">居中的 <kbd>Ctrl</kbd> 示例</div>

## 脚注

正文带脚注引用[^note]。

[^note]: 脚注内容：footnote definition with 中英混排。

[ref]: https://example.com "引用标题"
[imgref]: {{REF_IMAGE}}
"#;

/// 样例图片（内联进 data URL；gpui-kit 的 TextView 会内联解码 SVG）。
const SAMPLE_IMAGE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120" viewBox="0 0 320 120">
  <rect width="320" height="120" rx="12" fill="#e5e7eb"/>
  <circle cx="48" cy="60" r="24" fill="#4e83fd" stroke="#1f2329" stroke-width="2"/>
  <path d="M90 78 L110 42 L130 78 Z" fill="#34c724"/>
  <line x1="20" y1="20" x2="300" y2="20" stroke="#9aa0a8" stroke-width="2"/>
  <text x="165" y="104" font-size="20" text-anchor="middle" fill="#374151">Aimio sample image</text>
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
        Some("bench") => {
            if let Err(error) = bench() {
                eprintln!("xtask bench: {error}");
                std::process::exit(1);
            }
        }
        Some("gallery-bench") => {
            if let Err(error) = gallery_bench() {
                eprintln!("xtask gallery-bench: {error}");
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!("usage: cargo xtask <samples|bench|gallery-bench>");
            std::process::exit(2);
        }
    }
}

/// 一项测量结果。
struct Row {
    name: &'static str,
    median: Duration,
    peak: Duration,
    budget: Option<Duration>,
}

impl Row {
    fn new(
        name: &'static str,
        (median, peak): (Duration, Duration),
        budget: Option<Duration>,
    ) -> Self {
        Self {
            name,
            median,
            peak,
            budget,
        }
    }
}

/// 跑 [`ROUNDS`] 轮，返回（中位数，峰值）；结果经 `black_box` 防止被优化掉。
fn measure<T>(mut run: impl FnMut() -> T) -> (Duration, Duration) {
    let mut times = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        let start = Instant::now();
        std::hint::black_box(run());
        times.push(start.elapsed());
    }
    times.sort_unstable();
    (times[ROUNDS / 2], times[ROUNDS - 1])
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// 打印全部测量行；全部在预算内返回 `true`。
fn print_rows(rows: &[Row]) -> bool {
    let mut ok = true;
    for row in rows {
        let (budget, verdict) = match row.budget {
            Some(budget) if row.peak > budget => {
                ok = false;
                (format!("{:>6.2} ms", ms(budget)), "FAIL")
            }
            Some(budget) => (format!("{:>6.2} ms", ms(budget)), "PASS"),
            None => ("      —".to_owned(), "—"),
        };
        println!(
            "  {:<26} 中位数 {:>7.2} ms   峰值 {:>7.2} ms   预算 {}   {verdict}",
            row.name,
            ms(row.median),
            ms(row.peak),
            budget
        );
    }
    ok
}

/// 纯逻辑预算判定：10 万字文档的解析 / 块切分 / 失效判定 / 对照渲染耗时。
///
/// 预算只判 UI 线程链路（Q-010 起整篇解析在后台线程执行）；解析成本照旧测量打印，不设预算。
/// UI 帧耗预算（滚动 ≤16.7ms、按键 ≤33ms）无法在 CLI 里量，需在真实窗口用性能 HUD 读数判定。
fn bench() -> Result<(), Box<dyn std::error::Error>> {
    let source = long_sample();
    let doc = Document::parse(&source).map_err(|error| error.to_string())?;
    let units = split_units(&doc);
    let mut cache = TranslationCache::new();
    for unit in &units {
        if unit.is_translatable() {
            cache.insert(unit.key(), format!("【译文】{}", unit.source()));
        }
    }

    let rows = [
        Row::new(
            "to_mdast（解析库原始）",
            measure(|| markdown::to_mdast(&source, &markdown::ParseOptions::gfm()).is_ok()),
            None,
        ),
        Row::new(
            "parse（后台线程）",
            measure(|| Document::parse(&source).is_ok()),
            None,
        ),
        Row::new("split_units", measure(|| split_units(&doc).len()), None),
        Row::new("plan", measure(|| plan(&units, &cache).missing.len()), None),
        Row::new(
            "render_view（逐段对照）",
            measure(|| render_view(&source, &units, &cache, ViewMode::Both, Locale::ZhCn).len()),
            None,
        ),
        Row::new(
            "UI 线程链路：split+plan+render",
            measure(|| {
                let units = split_units(&doc);
                let missing = plan(&units, &cache).missing.len();
                render_view(&source, &units, &cache, ViewMode::Both, Locale::ZhCn).len() + missing
            }),
            Some(CHAIN_BUDGET),
        ),
        Row::new(
            "后台链路：parse+split+render",
            measure(|| {
                let doc = Document::parse(&source).ok()?;
                let units = split_units(&doc);
                Some(render_view(&source, &units, &cache, ViewMode::Both, Locale::ZhCn).len())
            }),
            None,
        ),
    ];

    println!("xtask bench — 纯逻辑预算判定");
    if cfg!(debug_assertions) {
        println!(
            "警告：当前是 debug 构建，预算按 release 性能设定，数字仅供参考（请用 `cargo xtask bench`）。"
        );
    }
    println!(
        "样本：10 万字长文模板（{} 字符，{} 个翻译单元），每项 {ROUNDS} 轮\n",
        source.chars().count(),
        units.len()
    );
    let ok = print_rows(&rows);

    println!("\n整篇解析自 Q-010 起在后台线程执行，不占 UI 线程预算——成本仍在上表打印以便回归。");
    println!("UI 帧耗预算（滚动 ≤16.7ms、按键到出帧 ≤33ms，Q-002 定案）只能在真实窗口里量：");
    println!("  cargo run --release -p aimio -- tmp/samples/long.md");
    println!("  顶栏「性能 HUD：开」后滚动 / 输入，读 FRAME 与 P95。");

    if !ok {
        return Err("有预算项未通过".into());
    }
    println!("\n纯逻辑预算：全部通过");
    Ok(())
}

/// 宫格缩略图前缀候选：卡片 0.28 字号约显示 40 行，2–4KB 字符即填满可视区；
/// 取 4 / 8 / 16KB 看解析成本随前缀的增长（Q-024）。
const GALLERY_PREFIX_CHARS: [usize; 3] = [4_096, 8_192, 16_384];

/// 缩略图截断预算（Q-024）：量「只解析每卡前缀」的解析成本。
///
/// 宫格不为每张卡解析整篇文档——10 万字整篇 138ms、20 卡就是 2.7s 首屏。
/// 卡片只显示前几十行，读文件时只取前缀（实装计划 8KB）再交给 TextView 排版。
fn gallery_bench() -> Result<(), Box<dyn std::error::Error>> {
    let full = long_sample();
    println!("xtask gallery-bench — 宫格缩略图截断预算（Q-024）");
    println!("完整长文 {} 字符\n", full.chars().count());
    println!(
        "  {:<12} {:<16} {:<16}",
        "前缀字符", "parse 中位", "to_mdast 中位"
    );
    for chars in GALLERY_PREFIX_CHARS {
        let prefix = take_chars(&full, chars);
        let (parse, _) = measure(|| Document::parse(prefix).is_ok());
        let (mdast, _) =
            measure(|| markdown::to_mdast(prefix, &markdown::ParseOptions::gfm()).is_ok());
        println!(
            "  {:<12} {:>8.2} ms       {:>8.2} ms",
            prefix.chars().count(),
            ms(parse),
            ms(mdast)
        );
    }
    println!("\n实装：读文件只取 8KB 前缀（UTF-8 边界处截断）→ 每卡成本与文档总长解耦；");
    println!("卡片可视区见视觉重做 §4.1，整篇解析仍只在打开文档时执行一次。");
    Ok(())
}

/// 取前 `chars` 个字符（不切开 UTF-8）。
fn take_chars(source: &str, chars: usize) -> &str {
    match source.char_indices().nth(chars) {
        Some((offset, _)) => &source[..offset],
        None => source,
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
    let data_url = format!(
        "data:image/svg+xml;base64,{}",
        base64(SAMPLE_IMAGE_SVG.as_bytes())
    );
    let image = format!("![样例图片]({data_url})");
    SAMPLE_TEMPLATE
        .replace("{{IMAGE}}", &image)
        .replace("{{REF_IMAGE}}", &data_url)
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
            "| **折行** |",
            "| 链接 |",
            "| 列一 |",
            "```rust",
            "```python",
            "```bash",
            "```text",
            "plain text block without highlighting",
            "```mermaid",
            "sequenceDiagram",
            "pie showData",
            "classDiagram",
            "$$",
            "$E = mc^2$",
            "\\mathbb{R}",
            "\\begin{pmatrix}",
            "\\unknowncommand{x}",
            "==重点高亮==",
            "[示例][ref]",
            "![引用图片][imgref]",
            "[ref]: https://example.com",
            "[imgref]: data:image/svg+xml;base64,",
            "<div align=\"center\">",
            "> 引用块",
            "[^note]",
            "![样例图片](data:image/svg+xml;base64,",
            "data:image/gif;base64,",
            "https://example.com/remote.png",
        ] {
            assert!(sample.contains(marker), "sample must cover {marker}");
        }
        assert!(!sample.contains("{{IMAGE}}"));
    }

    #[test]
    fn take_chars_stops_on_a_character_boundary() {
        assert_eq!(take_chars("中文abc", 2), "中文");
        assert_eq!(take_chars("abc", 10), "abc");
        assert_eq!(take_chars("", 3), "");
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn measure_peak_is_never_below_median() {
        let (median, peak) = measure(|| (0..10_000u64).sum::<u64>());
        assert!(peak >= median);
    }

    #[test]
    fn over_budget_row_fails_the_report() {
        let over = [Row::new(
            "over",
            (Duration::from_millis(20), Duration::from_millis(20)),
            Some(Duration::from_millis(10)),
        )];
        assert!(!print_rows(&over));

        let within = [Row::new(
            "within",
            (Duration::from_millis(5), Duration::from_millis(5)),
            Some(Duration::from_millis(10)),
        )];
        assert!(print_rows(&within));
    }
}
