# 方案：Q-156 设置页「显示」分区与按功能类的显示格式筛选

- 状态：已验收（2026-12-18 所有者实机验收通过：设置页显示分区、格式过滤、空态引导）
- 日期：2026-12-18
- 关联：[roadmap §1.1](../roadmap/00-roadmap.md) · [Phase-8 设计稿 §2.6/§6.4](../specs/phase-8/00-sidebar-sections.md) ·
  [调研 17](../research/17-sidebar-sections-tree-eval.md) · [architecture/02](../../architecture/02-app-modules.md) ·
  [pages.md](../ui/pages.md)
- 何时读：实现或改动设置页「显示」分区、资料库文件树/宫格显示过滤、内容格式扩展、分组权限选择之前

## 1. 背景与已确认决策

侧栏分组改造后，资料库的扫描/展示固定只收 Markdown。所有者希望设置页有一个独立分组，按
**功能类（侧栏分组）** 配置显示范围：例如资料库默认勾选 `.md`，只显示包含 `.md` 文档的目录
（多层递归）与所选格式的文件；以后开放 `.txt` / `.png` / `.jpeg` / `.pdf` 等查看能力时，
在设置页增加对应格式选项；后期新增功能分组（知识库、仓库管理类等）也能各自勾选配置；
并询问只读 / 读写权限能否也在设置页选择。

2026-12-18 所有者确认（本方案依据）：

| # | 决策 | 结论 |
|---|---|---|
| 1 | 设置入口 | **新增独立设置分区**（「显示」），内部按功能类分卡片；未来新分组加卡片 |
| 2 | 权限范围 | **本轮只做显示格式筛选**；只读/读写选择与门禁留到知识库阶段（方案 §6 记录设计） |
| 3 | 空目录规则 | **隐藏不含所选格式文档的目录**；新建目录与当前目录（及祖先链）例外 |
| 4 | 全不选 | **允许全部取消**，资料库文件树/宫格显示「未选择显示格式」空态并给出去设置的引导 |

## 2. 范围

### 做

- 设置页新增独立分区「显示」（`Section::Display`，中英 `.ftl`），本轮只有「资料库」卡片：
  多选勾选格式（当前唯一开放项 `.md 文档`，默认勾选）。
- 配置新增按功能类的显示设置（`config.display` 只含现有消费者 `library`；缺字段默认补齐，不升格式版本）。
- 资料库**文件树（侧栏）与宫格**统一应用显示过滤：只显示勾选格式的文件；目录按子树递归判断，
  不含所选格式文档的目录隐藏；新建/当前目录例外（§4）。
- 空选空态：侧栏与宫格显示引导文案 + 去设置入口（切到设置页「显示」分区）。
- 缓存/派生数据同步失效（宫格卡、文件夹纸源、快照）；文档打开/最近打开/链接跳转不受过滤影响。
- 测试与 shot、`pages.md` / roadmap / CHANGELOG 同步。

### 不做（本轮）

- 不新增任何非 Markdown 格式的读取/预览/打开能力，也不在设置里列出未开放格式。
- 不做权限选择 UI、不新增权限配置字段、不实现只读门禁（所有者 2026-12-17 裁决顺延至知识库阶段；
  选择与门禁设计见 §6）。
- 不实现知识库/仓库管理等分组本身；自定义分组、多格式查看器另立设计。
- 不改侧栏/宫格视觉规格，不新增依赖，不改配置文件 `version`（仍 v7）。

## 3. 配置模型（aimio-config）

```rust
/// 内容显示格式（Q-156）；配置值小写：md，未来按查看能力增加 txt / png / jpeg / pdf …
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentFormat {
    Md, // 涵盖 .md / .markdown（与现有扫描口径一致）
}

/// 单个功能类的显示设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SectionDisplay {
    pub formats: Vec<ContentFormat>, // 选中要显示的格式；空 = 全不选（合法）
}

/// 按功能类的显示设置；v1 只有已启用的资料库。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    pub library: SectionDisplay,
}
```

- `Default`：`SectionDisplay.formats = ContentFormat::AVAILABLE`（已开放格式；默认值与设置页共用同一列表，
  当前 `[Md]`）；`Config::display` 加入 `Config`（`#[serde(default)]`），**不升 `FORMAT_VERSION`**（沿用
  `scroll_sync` / `updates` 等新增字段按默认补齐的惯例）。
- **宽容读取**（同 `lenient.rs` 口径）：`formats` 反序列化时逐项尝试解析 `ContentFormat`，未知值**跳过**；
  整字段不是数组时回默认值；空数组保持为空（不替换为默认，否则用户全不选无法持久）。缺 `display`
  或 `display.library` 时取默认 `[Md]`；写回时按正常序列化。
- 未来分组：在 `DisplaySettings` 加字段（如 `knowledge_base: SectionDisplay`，默认 `[Md]`）即可，
  老配置缺字段自动补齐；**不预建无消费者的字段**（Phase-8 §7 口径）。
- 未来格式：`ContentFormat` 加变体并加入 `ContentFormat::AVAILABLE`；**已有配置不自动勾选新格式**（避免升级后
  资料库突然混入其它文件），新配置默认值取加入新格式时的已开放列表。当前只有 `Md`，设置里不会出现
  选了却打不开的格式。

## 4. 过滤规则与数据流

### 4.1 纯逻辑（`crates/aimio-app/src/workspace/filter.rs`，不碰 UI）

- `format_of(path) -> Option<ContentFormat>`：按文件名后缀（ASCII 大小写不敏感）识别格式；
  `.md` / `.markdown` → `Md`，其它 → `None`（现在与 `is_markdown` 同口径，未来扩展只改这里与 `workspace::scan`）。
- `filter_tree(entries, formats, keep) -> Vec<Entry>`：
  - **文件**：`format_of` 在 `formats` 中才保留；否则丢弃。
  - **目录**：先递归过滤 children；保留当且仅当「过滤后 children 非空」或者目录在例外集合内。
  - **例外集合** = 新建且尚未含匹配文档的目录（`file_ops::create_folder` 成功后登记，会话内保留）
    ∪ 当前定位目录（宫格栈顶目录 / 当前打开文档所在目录）。判断用谓词
    `keep.iter().any(|k| k.starts_with(&entry.path))`：`k` 自身与其到工作区根的祖先全部保留，
    其它空目录、空子目录、空祖先链（无例外）照常隐藏。
  - `formats` 为空：返回空树（走空态，不保留例外）。
  - 一级文件夹（工作区/资料库条目）与普通目录同规则：其子树无匹配格式且非例外时隐藏；
    配置本身仍在设置页「资料库」区可管理。
- 复杂度 O(n)（每条目一次），只重算一次不逐帧；现有 50k 截断上限不变。

### 4.2 接入点与失效

- 原始扫描树 `app.scanned` 保持全量（重启/重扫不变）；渲染/Snapshot/离线重建统一经
  `App` 的**可见树缓存**（key = `scan_epoch` + 当前分组 `display` 的格式集合 + 例外集合 + 当前定位目录）
  取过滤结果；key 未变不重算。
- 以下事件令可见树重算：扫描落地（`scan_epoch += 1`）；设置页勾选变更（写配置 + 提升可见修订并
  `scan_epoch += 1`，令 `gallery_cards` / `folder_docs` / 缩略预取缓存按既有代次机制重建；
  缩略图内容缓存本身不必清）；新建目录登记例外；进入目录/打开文档改变当前定位目录。
- 侧栏：`sidebar::model::build_rows` 接收可见树（找不到工作区行/条目即不显示；`expanded` 等状态集合
  保留，隐藏路径无害）；`sync_to` 照旧。
- 宫格：`entries_for` / `entries_under` / `snapshot_state` / `rebuild.rs` 读可见树——文件与目录一致；
  目录卡 `child_count` 按过滤后当前层直接支持格式文件数计数（不含子目录、不递归更深层）；文件夹纸源 `folder_docs_from_walk` 只收所选格式文档。
- 文档打开、最近打开、相对链接、查找替换等**不经过**显示过滤（过滤只决定资料库浏览中显示什么）。
- 空选空态：侧栏资料库区显示提示行（既有空态行样式，文案 + 点击进设置「显示」分区）；宫格显示空态
  提示 + 「去设置」按钮；已打开的文档视图不受影响。

## 5. 设置页「显示」分区（aimio-app/settings）

- `Section` 增加 `Display`，`Section::ALL` 置于 `Appearance` 之后：通用 / 外观 / **显示** / 模型 / 翻译 /
  文档库 / 快捷键 / 关于。`label()` 文案 `settings-display`（显示 / Display）；`icon()` 取 cpui 已有
  图标（如 `Eye` 类，不新增资源）；`boot.rs` 的 `--page` 识别加 `display`（供 shot 用）。
- 页面结构（沿用 `group_label` + `card` + `setting_row` 与间距 token）：
  - `group_label`「资料库」+ `card`：
    - 行标题「显示的文件格式」+ 说明：「资料库的文件树与宫格只显示勾选的格式；不含所选格式文档的
      目录会自动隐藏（新建与当前目录除外）。」
    - 多选列表项（cpui `ui.checkbox`）：`.md 文档`（说明可注明含 `.markdown`；默认勾选）。
      选项来自 `ContentFormat::AVAILABLE`（当前仅 `Md`）。
    - 全不选时卡片内显示一行 `muted_foreground` 提示：「未选择任何格式，资料库将不显示文件；可在
      资料库视图的提示里回到此处勾选。」
    - 勾选变更：写 `app.config.display.library.formats` → `save_config` → 提升缓存代次（§4.2）。
  - 未来分组卡片：每个已启用、支持显示筛选的分组追加 `group_label` + `card`，配置取
    `DisplaySettings` 对应字段；未启用分组**不渲染**（不出现假配置）。本轮只有资料库一张卡。
  - 权限行（只读｜读写）本轮不渲染；设计见 §6。
- 文案入 `crates/aimio-i18n/locales/{zh-CN,en-US}/settings.ftl`（`settings-display*` 前缀，中英齐全）；
  图标/颜色/字号全部沿用设置页现有 token，不写裸值。

## 6. 未来扩展路径

- **其他格式（.txt / .png / .jpeg / .pdf …）**：查看能力落地时给 `ContentFormat` 加变体、
  `workspace::filter::format_of` 识别扩展名、`workspace::scan` 收该格式文件、显示名/卡片/打开链路按格式
  分派、`ContentFormat::AVAILABLE` 加入该格式 → 设置页「显示」自动多出一个勾选项（已有配置默认不勾）。属多格式
  查看器的独立设计，不在本轮；backlog 已登记触发条件。
- **表单 UI 升级方向（2026-12-18 所有者验收时确定，记 backlog）**：格式只有一个时保持直接的勾选列表；
  等支持多格式（开放第二个格式）后，把「显示」分区的格式勾选改成**一个按钮 → 弹窗面板**，面板内按
  **文档类 / 图片类 / 代码类** 三类分组列出可选格式（列表勾选）。`ContentFormat` 届时补类别字段供分组，
  不改变 `config.display` 的存储形态（仍是格式列表）。
- **其他分组**：分组上线时在 `DisplaySettings` 加字段、确定默认格式（建议 `[Md]`），设置页自动多一张
  卡片；浏览滤波按当前 `active_section` 取对应配置（本轮所有浏览都在资料库，故路径固定读 `library`）。
- **只读 / 读写权限选择**（本轮不做，仅记录设计）：沿用 Phase-8 §2.6 的 `Capabilities`，对每个功能类
  暴露二态 `AccessLevel { ReadOnly, ReadWrite }`（默认：资料库只读、知识库读写、仓库类另行扩展）。
  设置页同一功能类卡片内增加一行分段选择「只读｜读写」（用分段而非勾选：两态互斥，勾选语义不清）。
  实施前置：Phase-8 §6.4 只读门禁清单（编辑/保存/新建/重命名/移动/删除/副本/导出译文/预览任务勾选/
  查找替换全仓写入口）先落地并有命令层兜底与测试；与知识库阶段一并做。本轮不新增配置字段与 UI，
  避免出现不生效的权限选项。

## 7. 实施拆分

| 单元 | 内容 | 自验 |
|---|---|---|
| W0 配置与格式 | `aimio-config`：`ContentFormat` / `SectionDisplay` / `DisplaySettings` / `Config.display`，默认与宽容反序列化；格式元数据辅助 | 单测：缺字段→`[Md]`；未知格式被跳过；空数组保持空；非数组回默认；序列化往返 |
| W1 过滤与视图 | `workspace/filter.rs`；`App` 可见树缓存与失效；侧栏 `model`/`tree`、宫格 `data`/`rebuild`/`snapshot` 统一读可见树；`create_folder` 登记例外；空选空态（侧栏行 + 宫格空态 + 去设置）；`--page display` | 过滤单测（多层/空目录/例外/全空）；行为测试（勾选变化后树与宫格变化、新建目录例外、当前目录例外、空态引导跳设置） |
| W2 设置页分区 | `Section::Display`、导航/图标/标题、资料库卡片与 checkbox、全不选提示、保存与失效、中英 `.ftl`；`pages.md` 设置页行更新 | 布局/命中测试；行为测试（默认勾选、取消/恢复、配置写回、设置返回保留表面）；亮暗 shot |
| W3 自测与收尾 | 回归测试补齐；`shot` 新页：设置「显示」默认/全不选、资料库树过滤、宫格过滤、空态提示；50k 过滤一次性耗时记录；CHANGELOG；roadmap 结项 | fmt / clippy -D warnings / test / check-size / check-secrets；所有者实机验收 |

## 8. 验收要点

- 设置页左侧出现「显示」分区，进入后默认 `.md 文档` 已勾选；取消后重新勾选可恢复。
- 取消 `.md` 后：资料库文件树与宫格不再显示任何文档及其目录，出现空态提示，点击可进入设置「显示」
  分区；已打开的文档仍正常显示；重新勾选后恢复显示（多层嵌套目录中只有含 `.md` 的分支可见）。
- 新建空文件夹立刻在树/宫格可见（例外）；离开后无匹配文档按规则隐藏；当前正在浏览的空目录保持可见。
- 宫格文件夹卡「N 项」只统计当前层所选格式文件数（不含子目录、不递归更深层），纸源只展示所选格式文档；侧栏与宫格过滤口径一致。
- 切换格式设置后无残留旧卡/旧快照；亮暗主题与 `reduce_motion` 下正常。50k 场景过滤不逐帧重算。

## 9. 风险与边界

- 扫描仍只收 Markdown：当前取消 `.md` = 全部隐藏；未开放格式不列入选项，避免「选了打不开」。
- 隐藏一级文件夹（资料库）后不能从侧栏点入：设置页「资料库」区仍可移除；若所有者希望资料库根始终可见，
  把其加入例外即可（规则可逆）。
- 可见树缓存失效点（扫描落地、设置变更、新建目录、当前定位变化）是主要回归风险，用行为测试锁住。
- 过滤是一次性 O(n) 遍历，50k 条目重算成本需在 W3 记录；不逐帧调用、不影响现有虚拟列表/卡片缓存结构。
- 权限选择为后续工作，本轮明确不出现；知识库阶段需先落只读门禁再接设置项。

## 10. 文档同步清单

- 实现时：`docs/design/ui/pages.md` 设置页行（新分区与卡片）、`docs/architecture/02-app-modules.md`（若新增模块
  `workspace/filter.rs`）、`CHANGELOG.md`、roadmap 看板 Q-156 状态。
- 本轮已更新：roadmap §1.1（Q-156 行）、§4（决策日志）、§3.1（多格式查看 backlog 触发条目）、
  §3.3（权限顺延行补设置项归属）。不写 ADR（可逆小功能，未达门槛）。

## 11. 实施记录（2026-12-18，待所有者验收）

- 配置：`aimio-config/src/display.rs`（`ContentFormat::AVAILABLE` 供默认值与设置页同源；宽容 `lenient_formats`）
  + `Config.display`。
- 过滤：`aimio-app/src/workspace/filter.rs`（`format_of` / `is_selected` / `filter_outcome` / `ensure_visible` +
  `Visibility` 缓存）；`App::visibility`；侧栏 `model`（`RowKind::LibraryFormatEmpty` 提示行）与 `tree`、宫格
  `data` / `rebuild` / `snapshot` / `breadcrumb` / `mod`、缩略预取统一读可见树；`file_ops::create_folder` 登记例外；
  `remove_workspace` 提升 `scan_epoch` 即时失效。
- 设置：`settings/settings_display.rs` + `Section::Display`（`Eye` 图标，导航置于外观之后）；中英 `.ftl`；
  `--page settings/display` 与离屏后缀 `+formats-empty`（`settings/display+formats-empty`、`gallery+formats-empty`）。
- 测试：`aimio-config` display 断言、`workspace::filter` 5 条单测、`tests/display_filter.rs` 2 条行为测试、
  `smoke_pages` 三新页；既有 `layout::clicking_a_workspace_folds_the_other` 的空目录子项改为 `.md` 文件
  （空目录现按规则隐藏）。
- 自检证据：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`、`check-size` / `check-secrets`（Git Bash）通过；亮/暗 shot 自查
  （设置页显示默认/全不选、宫格过滤/全不选、文档+侧栏空态）。
- 边界：知识库/仓库等未来分组卡片、多格式查看与权限选择/门禁未做（按 §2 不做与 §6 顺延）。
- 所有者验收（2026-12-18）：**通过**（"完美通过"）。验收备注：当前只有一个格式时直接勾选可接受，但未来
  格式多了直接铺勾选不好看；多格式落地时应改为弹窗按钮 + 弹窗面板按「文档类 / 图片类 / 代码类」三类列表
  勾选（已记 roadmap §3.1 backlog，见 §6）。
