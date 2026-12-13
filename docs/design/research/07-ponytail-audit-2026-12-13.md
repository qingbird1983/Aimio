# 07-全仓健康审计（ponytail-audit）

- 状态：定稿
- 日期：2026-12-13
- 关联：[research/06 翻译链路审计](06-translation-pipeline-audit.md) · [standards/07 测试](../standards/07-testing.md) · Q-076（缓存分类布局）
- 方法：按 `ponytail-audit` 技能执行的一次性只读审查；**不改任何代码**，发现清单供后续建 Q 行认领。

## 背景与问题

Phase-1 UI 功能面已落地、进入实机验收。本轮回答一个问题：**以"继承全部代码、出事要背锅"的老手视角，当前仓库有什么必须修、值得修、可精简的地方**。审查顺序按出错代价排序：正确 → 安全 → 扛得住负载 → 有测试 → 快 → 精简。

## 方法与来源

- **通读**（全文件）：`aimio-md` 全部、`aimio-translate` 全部（lib/cache/key/unit/plan/commit/view/catalog/provider/openai/free/*）、`aimio-config`（lib/model/atomic）、`aimio-update`（download/install/version/github）、`aimio-app` 的数据面（app/boot/save/file_ops/file_ops_fs/document/workspace/sidebar/translate/translate_run/translate_window/translate_export/md_image/md_window/settings_probe/config_store/gallery 读取路径/find_replace 抽查）、`aimio-md` 薄壳入口、`scripts/check-size`、`scripts/check-secrets`。
- **抽查**（入口与写路径）：prompts 删除确认链、`render_unsaved` 三选落点、查找替换。
- **验证**：`cargo fmt --check`、`cargo clippy --all-targets --locked -- -D warnings`（exit 0）、`cargo test --locked`（约 190 例全过）、`check-size`（过，briefs 66>30 软提醒为既有状态）、`check-secrets`（过）。
- **假设的负载**：单用户 Windows 桌面应用；个人文档库（几百～几千篇 md，单篇最大十万字级）；翻译走免费源或 OpenAI 兼容 API，N≤8 路并发。规模结论均按此负载判定。

## 系统概览

Aimio-MD 是把外文 Markdown 翻成中文来读的桌面阅读编辑器：cpui（CPU 渲染、immediate-mode）UI 层 + 五个零 UI 依赖的逻辑 crate。主流程：打开文件（UTF-8）→ `aimio-md` 解析（后台线程，panic 兜底）→ 编辑/预览/保存（唯一写原文路径，原子写）→ 翻译（块切分 → SHA-256 内容键 → 缓存 → 免费源/LLM 并发 → 按块序回填）→ 导出 `.zh.md`。配置与译文缓存在 `%APPDATA%\Aimio-MD`，全部原子写。

## 发现（编号连续，可按号认领）

### Must fix

**1. 「清除译文缓存」删不到任何真实缓存**（`crates/aimio-app/src/translate_export.rs:126-137`）
- **是什么**：设置›翻译的清除按钮遍历 `cache/` 根，只删**直接子级**的 `*.json`（保留 `models-dev.json`）。
- **问题**：Q-076 起全部译文缓存在 `cache/translation/<哈希>.json` 子目录（`aimio-translate/src/view.rs:244-249`）；`translation` 目录无 `.json` 扩展名被整体跳过——一个真实缓存都删不到。UI 报「清除完成」，内存清空、视图回未译，但下次打开同一文档 `load_cache` 把译文全部从磁盘读回。配套测试 `clear_cache_directory_preserves_model_catalog` 建的也是旧布局的直接子文件——测试绿、功能坏。
- **修法**：递归清理 `cache/` 下的子目录（保留 `models-dev.json`），并把测试改用真实布局（`translation/<哈希>.json`）。最小改动一处函数 + 一处测试。
- **不修的后果**：清除缓存是安慰剂；用户以为删掉的译文永远在盘上，设置页的承诺失效。

### Should fix

**2. Q-076 声称的旧缓存迁移只有注释、没有实现**（`crates/aimio-translate/src/view.rs:239-241`）
- **是什么**：注释称「旧版 `cache/` 根下的散落文件由启动迁移搬运」。
- **问题**：全仓检索无迁移代码；`load_cache` 只读新位置与「文档同目录」旧位置（`legacy_cache_path`），不读 `cache/` 根的中间形态 `<hash>.json`。经历过中间版本的用户缓存永久失效（可重建，代价是重译耗 token）；注释与实现不符会误导后续维护。
- **修法**：若中间形态确实存在于真实机器，写启动迁移（`cache/*.json` → `cache/translation/`）；若只存在于开发期且无真实数据，删注释、在 Q-076 记录「不做迁移」。二选一，别留假注释。
- **不修的后果**：行为与文档不符；修复发现 1 时这些文件反而会被「清除缓存」顺手删掉，窗口期就此关闭。

**3. 每段译文完成触发全文档重建**（`crates/aimio-app/src/translate_run.rs:213-220` → `translate.rs:161-175`）
- **是什么**：并发回填每解锁一段就 `rebuild_translation_rows()`，即 `render_blocks` 对**全文档每个顶层块**重新渲染。
- **问题**：十万字文档数千顶层块，一批几千段时是 O(段数 × 全文档) 的字符串工作且全在 UI 线程；免费源 / 本地 Ollama 回段快时，一帧收割多个事件就连续重建多次，滚动与输入可感卡顿。流式路径已经局部化（`render_blocks_for_key` 只重渲染命中块，`translate.rs:177` 注释自述了这个动机），完成路径却仍是全量——同一问题在同一文件里修了一半。
- **修法**：`on_unit_done` 提交后改走 `render_blocks_for_key(key, 译文)` 局部更新（译文已入缓存，与 `partial` 参数等价）；或同帧事件合批后只重建一次。
- **不修的后果**：长文档翻译期间 UI 帧时间随批次推进恶化，文档越大越明显。

**4. 工作区扫描无条目 / 深度上限**（`crates/aimio-app/src/workspace.rs:157-192`）
- **是什么**：侧栏工作区递归收集全部目录与 `.md`，只跳过点开头目录与 `node_modules`/`target`，不跟符号链接。
- **问题**：误把大盘当工作区（如 `D:\`）时后台线程全量递归，几十万条目全部驻内存（每条 Entry 含 PathBuf+String+Vec），首扫久、内存无界。cpui tree 有虚拟化渲染，瓶颈在数据本身。预期负载是个人文档库，整盘属边缘但真实会发生。
- **修法**：递归加总条目上限（如 5 万条后停止并在树上提示「已截断」）。一处循环计数。
- **不修的后果**：一次误操作让应用内存膨胀、扫描遥遥无期，只能重启。

**5. `write_atomic` 双实现已经分叉**（`aimio-config/src/atomic.rs:28-45` vs `aimio-translate/src/cache.rs:239-253`）
- **是什么**：同一「同目录唯一临时文件 → fsync → 改名覆盖」逻辑两份拷贝（各自还有一份相同的 `temp_path_for`）。
- **问题**：已分叉——config 版自动建父目录（Q-076 依赖），translate 版不建（调用方各自手动 `create_dir_all`）。两份必须同步演化的拷贝是未来坑的温床。
- **修法**：留 config 版并 `pub`，`aimio-translate` 增加对 `aimio-config` 的依赖（config 零依赖、不构成环；translate→aimio-md 已有先例），删 translate 侧拷贝。若不愿加依赖，至少把两版行为对齐并在注释里互相指认。
- **不修的后果**：下次给原子写加能力（如权限处理、Windows rename 重试）时改一漏一。

### Nice to have

**6. models.dev 目录先整读内存、后查上限**（`aimio-translate/src/catalog.rs:127-133`）
- **是什么**：`read_to_string` 把响应整体读进内存，之后才检查 8MB 上限。
- **问题**：HTTPS + 固定 URL 下风险小；但响应无界增长后才拒绝，异常服务端（或被劫持的代理响应）可把内存推到任意大。
- **修法**：循环 `read` 累计超过 `MAX_CATALOG_BYTES` 即中断。几行改动。

**7. `aimio-update` 尚未接线，其 `image_agent` 零消费者**（`aimio-update/src/github.rs:165-172`）
- **是什么**：远程图片下载客户端（Q-073）预铺在还没被 `aimio-app` 依赖的 crate 里（Cargo.toml 注释明说随 M6 再登记）。
- **问题**：按项目自己的「只登记已被使用的依赖」口径，这是先铺线后接线的状态；Q-073 未见于 roadmap。接线前是零调用代码。
- **修法**：随 M6 一起接（保留）；或 M6 未排期前先删，接线时重写。跟着 roadmap 决定即可。

## 结论（Verdict）

**底子健康：分层红线、原子写、后台线程纪律、取消语义、缓存作用域隔离都执行到位，门禁全绿。** 必修只有一处（发现 1，功能完全失效但无数据破坏）；发现 3 是长文档体验的最大变量，建议第二顺位。整体质量高于同阶段项目的平均线。

- 精简空间：`write_atomic` 合并约 −30 行、`image_agent` 删除 −10 行、`set_fallback_scope`（单数版，`cache.rs:104`，仅剩测试调用）−5 行——合计约 **−45 行、0 个外部依赖**（若按发现 5 方案 A 需引入 1 个内部 crate 依赖）。
- `node_at`（`aimio-md/src/lib.rs:103`）生产代码无调用、仅文档示例与测试使用——它是解析器「原文偏移 → 节点」能力面的一部分且有测试，**不判删除**；若未来一个里程碑后仍无消费者再议。

## 未检查范围

- `aimio-app` 的纯展示层未逐行读：`title_bar` / `panes` / `md_view` / `md_inline` / `translate_view` / `outline` / `settings*`（5 个文件）/ `gallery/card` / `menu*` / `sidebar_tree` / `components` / `tokens` / `document_theme` / `motion` / `notice` / `status_bar`（约 5k 行）——渲染正确性由像素自检（`tests/layout.rs` 19 例）与所有者目测兜底。
- `aimio-i18n` 双语文案表的键一致性由编译期枚举保证，未逐条核对文案质量。
- `cpui` 与 `plinth`（外部 path 依赖）不在本仓审查范围。
- 真实网络端到端（免费源 / LLM / GitHub Releases）未发真实请求——本审计为零联网的静态审查，网络行为结论全部来自代码与单测。

## 对本项目的影响

建议按此顺序建 Q 行：① 发现 1（必修，含测试改真实布局）；② 发现 3（长文档翻译体验）；③ 发现 2+5（一起做：迁移取舍与 `write_atomic` 归一都在缓存层）；④ 发现 4、6 视 backlog 余量顺延。发现 7 跟随 M6 排期，无需单独行动。

## 更新记录

- 2026-12-13：初稿（门禁证据：fmt / clippy -D warnings / 约 190 测试全过；check-size / check-secrets 过）。
