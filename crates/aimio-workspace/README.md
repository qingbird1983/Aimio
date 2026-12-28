# aimio-workspace

工作区/文件/文档域后端（Phase-14 / ADR-0016 P1）：零 UI、零 cpui、零 `aimio-app`。
内部模块私有，对外只经 `lib.rs` 重导出的公开入口调用。

## 模块

| 模块 | 职责 |
|---|---|
| `scan` | 工作区扫描与条目树（Phase-28 起收 `aimio-config::ContentFormat` 全部已开放格式：md/文本类/代码类/图片类；空目录保留、忽略点目录与 `node_modules`/`target`、不跟随符号链接、目录前文件后排序、条目/深度截断）、格式判断与根显示名 |
| `path` | 路径原生分隔符/绝对化/`\\?\` 去除、前缀比较与同路径判定、路径前缀映射（`map_path`）、配置路径规范化去重、工作区根最长前缀匹配 |
| `sidebar` | 侧栏可见行扁平化（分组行/工作区行/条目行/空态/格式空态、折叠与展开动画 share/guides）与 `SectionId` 纯数据枚举 |
| `trail` | 文档面包屑链（工作区根 → 各级目录 → 文件名）与缓存类型 |
| `filter` | 内容显示过滤（Q-156/Phase-28）：`format_of` 转发 `ContentFormat::of_path`、树剪枝、`WorkspaceFilter` 可见树缓存（格式/例外/定位目录/扫描代次键控） |
| `document` | 文档载入状态（含 `Document::Viewer` 只读查看器态）、译文缓存目录/载入/作用域与旧作用域回退、保存目标、外部修改检测、最近打开规则 |
| `viewer` | 只读查看器纯逻辑（Phase-28）：`DocumentKind`/`document_kind`（Md/Txt|Code/Image/未开放 None）、`ViewerError`、`TEXT_VIEW_MAX_BYTES`/`IMAGE_VIEW_MAX_BYTES`、`load_text_view`（5 MiB 上限、严格 UTF-8、去 BOM）、`load_image_view_bytes`（256 MiB 上限，解码在核心图片引擎） |
| `files` | 命名校验、空闲名、大小写安全重命名回滚、Markdown 目标枚举、译文缓存迁移/删除、跨设备判定；新建文档/文件夹、副本、重命名、移动、删除到回收站、目录计数与移动目标 |
| `save` | 原子写盘（`write_document`）、另存目标规整与冲突拒绝（`plan_save_as`） |
| `links` | 链接目标解析（`#slug` 锚点/相对 `.md`/百分号解码/同文件判定）、GitHub 标题 slug、锚点归一 |
| `outline` | 大纲提取、标题纯文本提取、译文标题纯文本映射 |
| `recent` | 最近条目装配（Phase-17）：文档 + 工作区混排、过滤失效/未添加工作区、时间倒序取前 N；记工作区最近访问；新建文档落点（活动工作区 → 最近工作区 → None） |
| `quick_open` | 快速打开（Phase-17 / Phase-28）：从已添加工作区与扫描树收集已开放格式条目（md/文本类/代码类/图片类，零 IO、按路径去重、不受显示勾选影响）、分词 AND 匹配排序（文件名连续优先 > 路径、ASCII 快路径）、名称命中字节区间、最近分组适配 |

## 依赖

`aimio-config`（配置/缓存目录/原子写）、`aimio-markdown`（parse 公开入口：大纲/标题）、
`aimio-translate`（缓存路径/载入/标题单元，不使用网络）、`trash`（系统回收站，既有依赖）；
不依赖 `cpui`/`aimio-app`（`tests/dependency_guard.rs` 守卫）。

## 测试

```bash
cargo test -p aimio-workspace
```

模块单测随源码（扫描/路径/侧栏行模型/面包屑/过滤/文档规则/文件动作/保存/链接/大纲）；
`tests/dependency_guard.rs` 守卫零 UI 边界。

详见 `docs/design/specs/phase-14/00-workspace-backend.md`、`docs/design/plans/phase-14-workspace-backend.md`、ADR-0016。
