# 15-全仓健康审计（ponytail-audit，2026-12-16）

- 状态：定稿
- 日期：2026-12-16
- 关联：[research/13 上一轮审计](13-ponytail-audit-2026-12-15.md) · [standards/07 测试](../standards/07-testing.md) · 看板 backlog（发现清单供建 Q 行认领）
- 方法：按 `ponytail-audit` 技能执行的一次性只读审查；**不改任何代码**。范围：当前 `main`（6040547，Phase-6 验收收尾）全仓。
  精读：app 入口/文档切换/保存/文件操作/快捷键/菜单/翻译调度/设置读写/Phase-4~6 新模块（links、scroll_sync、
  scroll_motion、reading_geometry、reading、table、callout、footnote、gif、code、typography 接线、i18n 重写）、
  aimio-update 远程图片与下载/更新、aimio-translate 的 OpenAI/免费源协议、aimio-md 的 highlights 与解析入口。
  扫描：preview 各渲染环节、gallery、config、xtask/examples/tests。未读部分列在文末 `Not checked:`。
- 证据：`cargo test --workspace --locked` 首轮失败 2 个 `layout.rs` 时序用例（见发现 16），随后
  `--no-fail-fast` 全量重跑通过（约 470 个测试）；未发真实网络请求。`cargo fmt --check` / `clippy` /
  `scripts/check-size` / `scripts/check-secrets` 未运行（本机 `bash` 是未安装发行版的 WSL 占位，无法执行脚本）。

What this repo does: Aimio-MD is a single-user Windows desktop Markdown reader/translator written in Rust on the
CPU-rendered immediate-mode `cpui` UI toolkit. It opens Markdown files, shows source / split / preview layouts,
renders a self-built Markdown pipeline (syntax highlighting, TeX math, Mermaid, SVG, GIF, HTML subset, tables,
footnotes, callouts), translates blocks through free web sources or OpenAI-compatible models with a per-document
SHA-256 block cache, and exports `.zh.md`. Assumed load: one person, one process (named-mutex single instance),
a personal library of a few hundred to a few thousand `.md` files, documents up to ~100k characters, 1-8
translation worker threads, local files plus user-configured HTTP endpoints. No server, no multi-user.

## Must fix

**1. HTML entity decoder panics on multibyte text** (`crates/aimio-app/src/preview/html/parse.rs:299-315`, `:347-356`)
- **What this is:** `decode_entities` slices `&input[amp..find_limit(input, amp)]`; `find_limit` stops after 32 bytes without checking a UTF-8 boundary.
- **Problem:** A Markdown paragraph with inline HTML `&一二三四五六七八九十甲` (byte 33 falls inside a 3-byte character) panics on a non-char-boundary slice. This runs on every HTML text node and every attribute of every open document, so a crafted or pasted document crashes the window (no `catch_unwind` on the render path).
- **Fix:** Clamp the end to `is_char_boundary` (scan to a boundary or search for `;` with `char_indices`), plus one unit test with a multibyte `&` run.
- **If we skip it:** Opening or previewing one ordinary Chinese HTML text run can crash the app.

**2. Recorded shortcuts are saved in a format the keymap cannot parse** (`crates/aimio-app/src/shell/shortcuts.rs:392-412`, `:290-304`)
- **What this is:** Capture stores `shortcut.to_string()` (Display form, e.g. `"Ctrl+S"`) into `config.shortcuts`.
- **Problem:** `keymap()` formats overrides as `name = Ctrl+S` and feeds `Keymap::with_overrides`, which calls `Shortcut::parse`; the parser only accepts `-` syntax (`"mod-shift-s"`), so the line fails as `UnknownKey` and is ignored. Every recorded key with Ctrl/Alt/Shift never takes effect (defaults stay bound), `conflicting_action` compares `"Ctrl+S"` to default `"mod-s"` and never detects conflicts, and the only test records `F5` (where Display and parse happen to agree).
- **Fix:** Use `shortcut.to_text()` (canonical `"mod-shift-s"`), reject `None`; compare conflicts by parsing both sides to `Shortcut` instead of comparing strings.
- **If we skip it:** The shortcut recorder looks like it works but rebinding any modifier combo does nothing and can silently create duplicate bindings.

**3. File dialog results are only collected while the "More" menu renders** (`crates/aimio-app/src/shell/more_menu.rs:160`, `crates/aimio-app/src/shell/title_bar.rs:225-266`, `crates/aimio-app/src/shell/prompts.rs:162-183`)
- **What this is:** `prompts::collect_results` (the only consumer of `"open-file"`, `"save-as"`, `"export-to"` results) is called at the end of `more_menu::render`; that function only runs when `has_document` is true and the bar width budget is at least 64.
- **Problem:** On the empty startup window, `Ctrl+O` opens the OS dialog, but the result is never collected, so nothing opens. In a narrow window (budget < 64, e.g. sidebar open on a small window) `Ctrl+O`, `Ctrl+Shift+S` and "export to" also lose their result silently. Also `prompts.rs` listens for `"open-folder"`, which nothing produces (folder dialogs use `"add-folder"`).
- **Fix:** Call `prompts::collect_results` from `title_bar::root` every frame (or from `App::ui`), fold the `"add-folder"` result there too, and delete the dead `"open-folder"` branch.
- **If we skip it:** The main way to open a file/save-as/export fails silently in empty state and on narrow windows.

**4. Task checkbox can rewrite the wrong bytes** (`crates/aimio-app/src/preview/md_list.rs:109-117`, `crates/aimio-app/src/workspace/links.rs:22-44`)
- **What this is:** `task_checkbox_start` searches `"[ ]"` first, then `"[x]"`/`"[X]"` anywhere in the first line of a list item; the click handler applies the saved AST offset to `self.source` and only checks `editor == source`.
- **Problem:** For `- [x] write [ ] here`, clicking the checked box replaces the unrelated `[ ]` inside the text instead of `[x]`. Separately, after an edit is debounced `editor == source` is already true while `source_doc` still holds the previous parse (`units_ready == false`); clicking a task box in that window rewrites whatever 3 bytes now sit at the old offset. Both edit user text at the wrong place and get saved to disk.
- **Fix:** Require `self.units_ready` before toggling, and compute the marker from the item's prefix (pick the smallest offset among all three markers, or store the parser range).
- **If we skip it:** Clicking a task box can corrupt unrelated text; the next save writes the corruption to disk.

**5. Untrusted HTML/SVG can overflow the stack or allocate before the budget check** (`crates/aimio-app/src/preview/html/parse.rs:35-114`, `crates/aimio-app/src/preview/html/build.rs:103-254`, `crates/aimio-app/src/preview/md_image/svg/parse.rs:151-246`, `crates/aimio-app/src/preview/md_image/svg/geom.rs:245-414`)
- **What this is:** HTML blocks build arbitrarily deep element trees and `collect`/drop recurse per level; SVG `walk`/`walk_use`/`walk_symbol` recurse per `<g>`/`<svg>`/`<a>` (the 5000-element cap does not limit depth); `parse_path` pushes all curve sample points before `charge()` runs in `emit`.
- **Problem:** A document with ~50k nested `<div>` (HTML) or ~5k nested `<g>` (~20 KB SVG) overflows the render thread stack and aborts the app. A 4 MB SVG repeating `C 0 0 0 0 0 0` builds millions of points (~64 MB+) before the 200k `MAX_POINTS` rejection.
- **Fix:** Cap nesting depth in both parsers (e.g. reject above 64, render the rest as text/unsupported) and pass the remaining point budget into `parse_path` so it charges while appending.
- **If we skip it:** A downloaded Markdown file with crafted HTML/SVG can crash the process or spike memory; depth caps are a few lines each.

## Should fix

**6. Table virtual mode has wrong height offscreen and redoes full-table work every frame** (`crates/aimio-app/src/preview/table.rs:263-284`, `:316-350`, `:381-399`)
- **What this is:** For tables over 120 rows, `render` still computes `max_chars` (`plain_text` per cell), builds and hashes the full TSV, and calls `system.measure` plus `plain_text` for every cell of every row to build `spans` on every frame. When `visible` finds no intersecting row, `start` stays `row_count` and `end` stays `1`, so the render path adds both the leading spacer `spans[start] - spans[1]` and the tail spacer `total_h - spans[1]`.
- **Problem:** A 500-row x 6-column table does thousands of text measurements and a full-table TSV allocation every frame while only ~20 rows are drawn. Separately, a >120-row table 240-800 px outside the viewport (still inside the block overscan window) is laid out about twice as tall; when rows enter the viewport the height halves and the scroll offset jumps backward.
- **Fix:** Cache widths, TSV hash and row spans in `TableSession` keyed by `(content_hash, available_width, font_size)`. When no row intersects, emit header plus one spacer of `total_h - spans[1]`.
- **If we skip it:** Long tables both drop frame rate continuously and make scrolling jump near the viewport boundary.

**7. Code block line-width cache survives font-size changes; per-frame hash and split remain** (`crates/aimio-app/src/preview/code.rs:34-48`, `:108`, `:123-171`, `:232-244`, `:465-475`)
- **What this is:** `LinesMeta.max_line_width` is cached per content hash only, but it is measured with `spec.size`; every visible block also re-hashes all bytes and re-splits all lines into a `Vec<&str>` each frame.
- **Problem:** After the Phase-6 reading font-size slider changes the size, cached `max_line_width` stays at the old size. In scroll mode (`wrap = false`) `render_code_line` truncates to `line_width`, so increasing the font clips long lines (and decreasing leaves too much scroll width) until the block content changes. Large code blocks still pay O(block bytes) hash + split per frame.
- **Fix:** Put `spec.size.to_bits()` into `BlockKey`/`LinesMeta` so width recomputes, and cache the split lines alongside the meta.
- **If we skip it:** Long code lines get cut off when users enlarge reading text; large code blocks keep burning CPU while scrolling.

**8. Callouts and HTML blocks re-parse Markdown/HTML on every frame** (`crates/aimio-app/src/preview/callout.rs:107-120`, `:146-149`, `crates/aimio-app/src/preview/html/mod.rs:25-38`, `:83-102`, `:317`)
- **What this is:** Each visible callout calls `parse_callout` and `Document::parse(&parsed.body)` (full mdast build plus `catch_unwind`) per frame; each paragraph/heading runs `node_has_image` which calls `blocks_of(value, false)` on every HTML node, and `render_paragraph`/`render_block` parse the same HTML again.
- **Problem:** A page with a few long callouts or one large HTML table/block re-parses identical text several times per frame, directly on the render path. This is the same "cache derived data" rule the repo already applies to highlight/math/mermaid caches.
- **Fix:** Cache parsed callout bodies and HTML `blocks_of` results by content hash (and dark flag) in `CodeSession`/a small map; at minimum avoid double parsing inside `render_paragraph` and pass the real `colors.is_dark` to `node_has_image`.
- **If we skip it:** Documents heavy in callouts or HTML spend milliseconds per frame re-parsing unchanged content.

**9. Changing the model during a running batch writes old results into the new model's cache scope** (`crates/aimio-app/src/settings/config_store.rs:11-14`, `crates/aimio-app/src/translate/mod.rs:188-198`, `crates/aimio-app/src/translate/translate_run.rs:260-282`, `crates/aimio-translate/src/cache.rs:91-98`, `:134-138`)
- **What this is:** Every save calls `refresh_translation_engine`, which can change `cache.scope()`; worker threads hold the old provider but `commit_unit` inserts into `self.cache`, whose `insert` uses the current scope.
- **Problem:** Start a translation with model A, switch to model B in Settings while the batch is running: results still arriving from model A are stored under model B's scope key. Later, switching to B shows A's translations as cached B output (and the cache is not self-correcting until entries are pruned).
- **Fix:** Cancel the running batch (or reject commits) when the cache scope changes, or capture the scope string when spawning and refuse `cache.insert` if the current scope differs. Only rebuild the provider when translation-related config actually changed.
- **If we skip it:** Cache poisoning across models: users see the wrong model's translations and lose trust in cache correctness.

**10. Dragging reading sliders writes config to disk on every tick and rebuilds the provider** (`crates/aimio-app/src/settings/reading.rs:36-44`, `:60-77`, `crates/aimio-app/src/settings/config_store.rs:11-14`)
- **What this is:** Both sliders call `save_config(app)` whenever `changed()` is true (every drag step); `save_config` always calls `refresh_translation_engine()` then atomic-writes + fsyncs the full config JSON.
- **Problem:** Dragging a slider for a second triggers dozens of blocking disk writes (atomic temp file + `sync_all` + rename) and allocates a new provider each time. Sidebar width and proxy address already debounce their config writes; slider drags do not.
- **Fix:** Debounce slider saves (same 300-350 ms pattern as `settings_proxy` / `title_bar`), or save on release; in `save_config` skip `refresh_translation_engine` when provider-relevant fields are unchanged.
- **If we skip it:** UI hitches and unnecessary SSD wear while adjusting typography; repeated provider rebuilds during unrelated setting changes.

**11. Moving or renaming the open document leaves `image_base` on the old folder** (`crates/aimio-app/src/files/file_ops.rs:233-300`, compare `crates/aimio-app/src/files/save.rs:99`)
- **What this is:** `rewrite_path_prefix` updates `document_path`, `Document.name`, `cache_file`, workspaces, recent, expanded and selection when the current document moves, but not `self.image_base`.
- **Problem:** Move the open document from `A/` to `B/` via "Move to": relative image links keep resolving against `A/`, so preview images break (or show wrong files if names collide) until the document is reopened. `save_as` updates `image_base`; the move/rename path missed it.
- **Fix:** When `document_moved`, set `self.image_base` to the new parent directory (same two lines as `save_as`).
- **If we skip it:** Preview shows missing or wrong images after moving a document; reopening fixes it, which hides the bug.

**12. Network readers have no body/line cap, ignore cancel while blocked, and accept truncated SSE as success** (`crates/aimio-translate/src/openai.rs:271-274`, `:281`, `:284-309`, `:316-341`, `crates/aimio-translate/src/free/google.rs:39-42`, `crates/aimio-translate/src/free/microsoft.rs:38-41`, `crates/aimio-update/src/github.rs:69-72`)
- **What this is:** `read_sse_stream` iterates `reader.lines()` (unbounded line allocation before the 1 MB check) and checks cancel only once per line with a 120 s read timeout; `list_models`/free sources/`fetch_latest` call unbounded `read_json()`/`read_to_string()`. At clean EOF, `read_sse_stream` returns any non-empty accumulated text as `Ok` without requiring `[DONE]` or `finish_reason`.
- **Problem:** A misbehaving endpoint/proxy can allocate unbounded memory from a long line/body. A server stalled inside a line keeps the batch frozen after Stop until timeout. A connection dropped after some chunks is accepted as a complete translation and cached permanently, so users silently keep truncated text.
- **Fix:** Read bodies through `Read::take(limit + 1)` and use a capped line reader; require `[DONE]`/`finish_reason` before returning `Ok`; shorten read timeouts or use a cancellable reader so Stop interrupts promptly. Add tests for oversized line and missing `[DONE]`.
- **If we skip it:** Bad networks/endpoints can exhaust memory, hang Stop for two minutes, or permanently cache truncated translations.

**13. Image cache thrashes: arbitrary eviction and oversized images never cached** (`crates/aimio-app/src/preview/md_image/mod.rs:110-135`)
- **What this is:** `load` evicts `entries.keys().next()` (unordered HashMap order, not LRU) when over 32 entries/64 MB, and when one image's decoded size exceeds 64 MB it returns the result without inserting it.
- **Problem:** A local 5000x4000 photo (~80 MB decoded, small compressed file under the 64 MB file gate) is re-read and re-decoded from disk on every frame. With more than 32 images in one document, each miss can evict a still-visible entry and immediately re-decode it next frame (churn). The comment calls this "random eviction" but the working set is not random.
- **Fix:** Store a last-used tick and evict the oldest; allow one oversized entry by evicting everything else and accounting its bytes (never re-decode an unchanged image every frame).
- **If we skip it:** Documents with large or many images stutter continuously in preview.

**14. Remote image fetch has no local/private address guard and prunes other downloads' temp files** (`crates/aimio-update/src/remote_image.rs:73-77`, `:123-150`, `:165-172`, `:246-249`)
- **What this is:** `is_supported_url` only checks `http(s)://`; loopback, private LAN, link-local and redirect targets are fetched when an image block becomes visible. `fetch_with_limit` calls `prune_remote_image_cache_at` before every download, and prune deletes every file whose name contains `.tmp`.
- **Problem:** Untrusted Markdown can trigger GET requests to local services (e.g. `http://127.0.0.1:<port>/...`) and follow redirects there; responses may be shown as images or leak via load/fail state. Concurrent image downloads delete each other's active temp file (`{...}.tmp-{pid}-{seq}`), making the other download's rename fail and causing repeated retries.
- **Fix:** Reject non-public resolved IPs (loopback/private/link-local) and re-check on each redirect, or require explicit opt-in; in prune, delete only `.tmp` files older than e.g. 10 minutes (or skip temp files during fetch).
- **If we skip it:** Opening a crafted document probes the user's local network, and multi-image pages intermittently fail downloads.

**15. Invalid proxy URLs are silently dropped, sending traffic direct** (`crates/aimio-config/src/proxy.rs:84-109`, `crates/aimio-translate/src/lib.rs:64-73`, `crates/aimio-update/src/proxy.rs:71-80`)
- **What this is:** `valid_host_port` for bracketed IPv6 treats any tail that does not start with `:` as "no port" (`t.strip_prefix(':')` returns `None`), so `[::1]junk` passes validation. `apply_proxy` calls `ureq::Proxy::new(url).ok()` and drops parse errors, leaving the agent without a proxy; `test_proxy` then tests a direct connection.
- **Problem:** A typo in a manual proxy address (or such an IPv6 tail) leaves the UI showing "proxy enabled" while all translation/update/image traffic goes direct, leaking requests the user intended to tunnel; "test connection" can report OK through the direct path.
- **Fix:** Reject any tail after `]` except `""` or `:<valid port>`; propagate proxy parse errors to the UI instead of `builder.proxy(None)` when a proxy was requested.
- **If we skip it:** Users who rely on a proxy can unknowingly send traffic directly while believing it is tunneled.

**16. UI layout tests are timing-sensitive and flaked in a full parallel run** (`crates/aimio-app/tests/layout.rs:101`, `:968`, `crates/aimio-app/src/workspace/scroll_motion.rs:9-14`, `:39-41`)
- **What this is:** `Harness::settle` drives frames against wall-clock animation state (`Instant::now` in ScrollJump/transition); assertions check mid-animation/after-scroll labels.
- **Problem:** In one `cargo test --workspace --locked` run, `document_card_enters_with_a_transition_and_renders_the_page` and `long_outline_reveals_the_active_item` failed; an immediate rerun passed 37/37 and a second full run passed everything. Under CPU load the fixed settle loop does not advance the animation/reveal state enough, so CI/local gates can fail randomly.
- **Fix:** Make animation/test time deterministic (harness virtual clock or poll-until-condition with timeout), avoid asserting transient frame state, and loop these tests to confirm stability.
- **If we skip it:** The gate flakes; developers re-run tests to guess, and real regressions hide in noise.

## Nice to have

**17. Markdown extension checks are duplicated and inconsistent; gallery misses `.markdown`/`.MD`** (`crates/aimio-app/src/gallery/data.rs:148`, `:286`, `crates/aimio-app/src/workspace/mod.rs:235-241`, `crates/aimio-app/src/files/file_ops_fs.rs:75-82`, `crates/aimio-app/src/files/save.rs:74-82`, `crates/aimio-app/src/workspace/links.rs:148-151`)
- **What this is:** Five copies of the Markdown extension check exist; gallery `walk_md_files` compares `ext == Some("md")` exactly and `display_name` strips only lowercase `.md`.
- **Problem:** Sidebar scan lists `notes.MD` and `guide.markdown`, but folder paper sources ignore them, and gallery cards keep the full `.markdown` suffix in their title. Future extension changes need five edits.
- **Fix:** One shared helper (`is_markdown`, `markdown_stem`) used by scan, file ops, links, save-as and gallery.
- **If we skip it:** Uppercase/long-extension documents are inconsistently previewed and named across views.

**18. Save As extension rewrite can overwrite an existing file without confirmation** (`crates/aimio-app/src/files/save.rs:72-107`)
- **What this is:** If the chosen save path has a non-Markdown extension, `save_as` replaces it with `.md` and then calls `write_document` directly.
- **Problem:** The OS dialog confirmed overwrite for the path the user picked (e.g. `notes.txt`); if `notes.md` already exists, it is overwritten silently. Also `save_as` switches `cache_file` to the new path without flushing/moving the old path's cache first (old cache becomes an orphan; latest memory cache is saved only to the new path).
- **Fix:** If the adjusted path differs from the chosen path and exists, show the overwrite confirmation (or only append extension inside the dialog); move/save the old cache file before switching.
- **If we skip it:** A narrow but real data-loss path when saving over an existing `.md` via another extension.

**19. Update flow is half-wired, and its unwired download path is unsafe when enabled** (`crates/aimio-app/src/settings/mod.rs:538-550`, `crates/aimio-config/src/model.rs:470-486`, `crates/aimio-update/src/download.rs:58-105`, `crates/aimio-update/src/github.rs:91-113`, `:129-139`)
- **What this is:** The About switch persists `config.updates.auto_check`, but nothing reads it; `fetch_latest`/`download`/`run_installer` have no production callers. In that unwired path, download writes directly to the final installer path and deletes it on any error/digest mismatch; `parse_release` accepts any installer asset whose version parses without matching the release tag; if `asset.sha256` is `None` (missing/invalid `digest`), hashing is skipped.
- **Problem:** The switch misleads users today. Once wired, a retry/cancel can delete a previously valid installer, a `v0.2.0` release carrying a stale `aimio-0.1.0-setup.exe` installs the wrong version, and an update without a valid digest executes unverified bytes.
- **Fix:** Hide the switch until the flow is wired (or call `fetch_latest` on startup when enabled). Before wiring: download to a unique `.part` file, verify size and a required valid SHA-256 digest, match asset version to tag version, then rename to the final path.
- **If we skip it:** Misleading UI now and a classic unsigned/partial self-update path later.

**20. Free-source markup sends reference links to the translator** (`crates/aimio-translate/src/free/markup.rs:208-218`, `crates/aimio-translate/src/free/markup/inline.rs:22-29`)
- **What this is:** `prepare_inline` only protects inline `[label](url)` links (plus images/code/URLs); `[label][ref]`, `[ref]` and `![alt][ref]` fall through as translatable text.
- **Problem:** The free translator can change the reference identifier or add spaces/punctuation inside `[ref]`, breaking reference-style links in translated output (rendered/exported `.zh.md` links become plain text or wrong targets).
- **Fix:** Recognize `[label][ref]`/`[ref]` in `prepare_inline`: keep the reference id literal and translate only the visible label; add a test.
- **If we skip it:** Reference-style links are corrupted whenever free translation is used.

Verdict: The codebase is in good shape: the 13th-audit Must fix is resolved, Phase-6 compiles and the full ~470-test suite passes (apart from timing flakes), and the architecture boundaries hold (no tokio, network isolated, atomic writes). The new findings are mostly concrete bugs introduced by the recent Phase-6 work plus a few older edge cases on untrusted input/network paths: one reachable HTML-parser panic, a shortcut recorder that saves unparseable strings, file-dialog results only harvested when the More menu happens to render, task checkboxes that can rewrite the wrong bytes, and several per-frame re-parse/re-measure paths (tables, callouts, HTML, large images). Fix the 5 Must items first, then the cache/perf cluster and the network/proxy/SSRF issues; the rest are small local patches.

Lean: -~40 lines, -0 dependencies possible. (Delete `session_generation` and its increments — write-only in `app.rs:179,415` / `document.rs:108,211`; the dead `"open-folder"` branch in `prompts.rs:168-172`; the per-block `AIMIO_DBG_JUMP` env lookup in `md_view.rs:156-161`; unused palette fields and stale `#[allow(dead_code)]` in `document_theme.rs:303-307,318` and `typography.rs:137`; the empty `<br/>` branch in `html/parse.rs:86-88`; duplicate Markdown-extension checks; rename unused `aimio-md::footnote_definition`/duplicate `apply_proxy`/duplicate `CancelToken` if update wiring stays deferred.)

Not checked: full line-by-line reads of `preview/highlight/lexer/*`, `preview/math/tex/*` and `math/layout/*` layout algorithms, `preview/mermaid/*` layout/parser internals, `preview/html/build.rs` beyond parse/size checks, `preview/md_image/svg/{css,style,marker,gradient}.rs`, `aimio-translate/src/free/markup.rs` beyond the checks noted, `aimio-config/src/preset.rs`, `aimio-i18n/src/catalog.rs`, `crates/aimio-app/examples/*`, `xtask`, `.ftl` locale texts, and docs content. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `scripts/check-size`, `scripts/check-secrets` were not run (bash unavailable); no real network, installer, or OS file-dialog interaction was exercised.
