//! xtask 样本文档与内联测试图（Phase-6 W0 自 main.rs 拆出守单文件行数）。

use crate::{LONG_SAMPLE_CHARS, LONG_UNIT};

/// 小样例模板：覆盖验收要求的全部块——中英混排、表格、代码块、任务列表、删除线、脚注，
/// 图片用 `{{IMAGE}}` 占位（运行时填入 data URL，样本自包含、不依赖外部文件）。
const SAMPLE_TEMPLATE: &str = r#"# Aimio 预览样本文档

这是一段中英混排的正文：The quick brown fox jumps over the lazy dog，
混有 **中文粗体**、*斜体*、`inline_code()`、[链接](https://example.com) 与 ~~删除线~~。
上下标示例：H<sub>2</sub>O 与 x<sup>2</sup>，行内按键 <kbd>Ctrl</kbd> + <kbd>S</kbd>。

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

```mermaid
stateDiagram-v2
    [*] --> 空闲
    空闲 --> 渲染 : 打开文档
    渲染 --> [*]
```

```mermaid
erDiagram
    USER ||--o{ ORDER : places
    USER {
        int id PK
        string name
    }
    ORDER {
        int id PK
        string status
    }
```

## 高亮与引用链接

这里有 ==重点高亮== 文本，以及引用式链接 [示例][ref] 与引用式图片：

![引用图片][imgref]

## 引用

> 引用块里的中英混排，with `inline code` and **bold**.

## 提示块

> [!NOTE]
> 普通提示块，支持 **粗体** 与 `行内代码`。

> [!TIP]
> 小技巧提示块。

> [!IMPORTANT]
> 重要提示块。

> [!WARNING]
> 警告提示块。

> [!CAUTION]
> 危险提示块。

## 图片

{{IMAGE}}

![GIF 样例](data:image/gif;base64,R0lGODdhGAAQAIEAAP+IAE6D/TTHJAAAACwAAAAAGAAQAEAIUAADCBwoUIDBgwYBKFyokCBBhAgZMnQ4EOJBiQspFrQoAGNDjRw7etQYIKRHACRNjgTJ8WTKlispqsT40qJLljZjOpwpsSbEmzJh0sT502NAADs=)

## HTML 图片

<img src="https://example.com/remote.png" alt="远程 HTML 图片样例" width="160">

段落内联按键 <kbd>Ctrl</kbd> + <kbd>S</kbd> 与普通文本。

![远程图片样例](https://example.com/remote.png)

## HTML

<div align="center">居中的 <kbd>Ctrl</kbd> 示例</div>

<table>
<thead><tr><th>列名</th><th>样例</th></tr></thead>
<tbody><tr><td>子集</td><td>HTML 表格</td></tr></tbody>
</table>

## 脚注

正文带脚注引用[^note]，再次引用同一脚注[^note]。

[^note]: 脚注内容：footnote definition with 中英混排。

    脚注第二段（多段定义）。

    - 脚注列表项甲
    - 脚注列表项乙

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

pub(crate) fn sample() -> String {
    let data_url = format!(
        "data:image/svg+xml;base64,{}",
        base64(SAMPLE_IMAGE_SVG.as_bytes())
    );
    let image = format!("![样例图片]({data_url})");
    SAMPLE_TEMPLATE
        .replace("{{IMAGE}}", &image)
        .replace("{{REF_IMAGE}}", &data_url)
}

pub(crate) fn long_sample() -> String {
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
pub(crate) fn base64(bytes: &[u8]) -> String {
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
