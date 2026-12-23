# aimio-translate

翻译域纯逻辑。Q-004 交付块切分、内容哈希键、失效判定与译文缓存；Q-007 交付 provider 与翻译闭环。

## 用途

- **块切分**（`split_units`）：把 `aimio-markdown::parse` 的文档切成翻译单元——可翻译叶子块（段落 / 标题 / 整张表格）
  与原样保留块（代码块、数学、HTML、分隔线、链接定义），按原文顺序覆盖全文。
- **内容哈希键**（`content_key`）：单元原文归一化（CRLF / CR → LF、去首尾空白）后的 SHA-256 hex。
- **失效判定**（`plan`）：对照缓存给出 `hits`（直接用译文）与 `missing`（需送译，同内容键只出现一次）。
- **译文缓存**（`TranslationCache`）：按键存取译文，JSON 落盘（格式带版本号，文件缺失视为空缓存）。
- **翻译 provider**（Q-007）：`TranslationProvider` trait（`name` / `translate`，带 `CancelToken` 与流式回调）、
  `OpenAiCompatible`（OpenAI 兼容接口，SSE 流式，环境变量 `AIMIO_MD_API_KEY` / `AIMIO_MD_BASE_URL` /
  `AIMIO_MD_MODEL`）、`EchoProvider`（假实现，端到端验证用）。
- **对照视图与导出**（Q-007）：`render_view`（逐段对照 / 仅译文 / 仅原文，未译段落给
  `aimio://translate/<键>` 入口）、`export_translation`、`export_path`（`doc.md` → `doc.zh.md`）、
  `cache_path`（`doc.zh.cache.json`）。
- **无头翻译会话/窗口/导出/探测/解析**（Phase-15 P3 / ADR-0016）：`window`（`translation_targets` /
  `visible_source_blocks` / `select_window_targets` / `should_pump_window`）、`export`（`is_source_target` /
  `export_is_expected` / `clear_cache_directory`）、`session`（`TranslateEvent` / `UnitResult` /
  `spawn_session` 注入唤醒端口 / `should_flush_cache`）、`probe`（`catalog_path` / `catalog_age_days` /
  `load_catalog` / `refresh_catalog` / `fetch_models` / `test_connection` / `test_free_source` / `test_model`）、
  `parse`（`Parsed` / `parse_units`）。

## 安装 / 用法

workspace 内依赖：`aimio-translate = { workspace = true }`；单独构建 `cargo build -p aimio-translate`。

```rust
use aimio_markdown::parse::Document;
use aimio_translate::{TranslationCache, plan, split_units};

let doc = Document::parse("# 标题\n\n正文").unwrap();
let units = split_units(&doc);

// 首轮：全部待译
let first = plan(&units, &TranslationCache::new());
for index in &first.missing {
    // 调 provider 拿译文，然后写回缓存
    let _ = units[*index].key();
}

// 译文写回缓存后，同一文档不再重复翻译
let mut cache = TranslationCache::new();
cache.insert(units[0].key(), "标题的译文");
assert_eq!(plan(&units, &cache).hits, vec![0]);
```

单元原文按**源码切片**（含 Markdown 标记）参与哈希：译文保留标记，标记变了就该重译；
换行风格与块尾空行不改键，避免无谓失效。

## 测试

```bash
cargo test -p aimio-translate
```

> provider 测试一律用假实现（standards/01 §2 测试分层），**测试不发真实网络请求**。

## 依赖边界

依赖 `aimio-markdown`（`parse`/`document` 解析成单元与 `RichDoc`，块切分输入）+
`aimio-config`（缓存目录）+ `aimio-update`（代理复用）+ serde / serde_json（缓存落盘）+ sha2（稳定内容键）+
ureq（provider）；零 UI；**网络只在本 crate 的 provider 层**。
设计决策见 roadmap §4 决策日志；解析库偏移语义见 `.agents/pitfalls/P-002-markdown-rs-解析行为与偏移语义.md`；
翻译闭环的实测坑见 `.agents/pitfalls/P-004-翻译闭环实测与编辑器-observe-噪声.md`。
