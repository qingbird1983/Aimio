# 架构总览

- 状态:定稿(随实现修订)
- 日期:2026-12-12
- 何时读:读源码、动 crate 边界或分层红线前

Aimio-MD 把外文 Markdown 翻译成中文阅读:逐段对照,译文不覆盖原文。
分层与逻辑行为完全沿用原 Aimio;唯一的大变更是 **UI 栈:gpui-kit 0.13 → cpui 0.4**。

## Crate 分层

```
aimio (exe 薄壳,产物 aimio-md.exe)
 └─ aimio-app ──┬─ cpui + cpui-icons (UI 框架,唯一接触面)
                ├─ aimio-markdown    Markdown 总后端(Phase-12/ADR-0015;零 UI):
                │    parse (AST/偏移/大纲) · document (富文档/往返/编辑事务)
                │    · semantic (L1 语义归一/HTML 唯一解析与缓存/投影) · render (L2 规格/调色板/高亮)
                │    · typeset (L3 唯一行内/块流排版、统一图片流/表格与缓存) · edit (顶层：编辑显示态
                │      排版/几何/绘制项/场景/显示标记) · scene/query (L4 场景/媒体请求/查询) · ports
                ├─ aimio-md          迁移期门面 → 重导出 aimio-markdown::parse
                ├─ aimio-richtext    迁移期门面 → 重导出 aimio-markdown::document
                ├─ aimio-translate   切分/哈希键/失效计划/缓存/provider/免费源/视图导出(网络)
                ├─ aimio-config      配置 v6/读写/原子写/代理
                ├─ aimio-i18n        界面文案(Fluent catalog + t!)，语言选择
                ├─ aimio-update      GitHub Releases 更新 + 本机代理检测/连通测试(网络)
xtask ── aimio-md(门面) / aimio-translate(纯逻辑,无 UI)
```

红线:cpui 只在 `aimio-app`;网络只在 `aimio-translate` / `aimio-update`;禁 tokio;
`xtask`/`scripts` 不碰 UI;`aimio-markdown` 零 cpui/零 app,`semantic`~`scene`/`query`/`render`/`typeset` 不直接读 `parse` AST,
顶层 `edit` 也禁读 `parse` 且下层不得反向依赖 `edit`(Phase-12 起有核心 `dependency_guard` 7 条与 app `structure_guard` 5 条测试)。

## GPUI → cpui 关键映射

| 原实现(gpui-kit) | 复刻实现(cpui 0.4) |
|---|---|
| `Entity<T>` 状态体 + Render | immediate-mode:`App` struct `&mut self`,每帧重声明 |
| `cx.spawn` / `Task` 后台 | `std::thread` + `mpsc` + `ui.waker()` 唤醒 |
| gpui-kit `Editor`(rope+tree-sitter+行号) | M2 先 `textarea`(mono,内置 undo/IME);自定义编辑器为后续阶段 |
| gpui-kit `TextView`(Markdown 渲染) | 核心 `aimio-markdown`（唯一排版/场景/查询；编辑页显示共用基座，公式/图表保留源码+渲染同显）+ app `md_base` 薄端口/绘制适配 + 阅读/译文/编辑/缩略覆盖层（Phase-12 M0~M4 已收口） |
| 树 / 虚拟列表 / 分段 / 菜单 / 对话框 / Toast | 自研树 canvas / `list(KeyedList)` / 自研 `ui/segmented` / 自研 `ui/menu_system` / `alert_dialog` / `toast` |
| actions + `KeyBinding` | `actions!` + `Keymap`(`with_overrides` → 快捷键录制与持久化) |
| 通知层 notice.rs | `ui.toast`(tone/duration/key 同类替换) |
| DWM Acrylic 毛玻璃 + 侧栏动效 | 降级纯色(配置项保留);动效 `ui.animate` + `Motion` |
| 离屏缩略快照 `render_to_image` | 降级文本微缩卡(原版回退路径);离屏渲染待研究 |
| gpui-fps 性能 HUD | 自做简版:帧耗时 + 16.7ms 预算刻度 |
| 窗口化翻译 400ms 滚动轮询 | `scroll_metrics` 每帧可读:offset 对比 + 400ms 兜底 |

## 翻译数据流(不变量)

编辑器内容(200ms 防抖)→ `Document::parse` → `split_units`(带 range+key)
→ `plan()` 对照缓存 → 目标段 → N 路并发 provider 调用(`std::thread` 共享游标领段)
→ `OrderedCommitter` 按块序回填 → 缓存 + 视图 + 进度。

- 已回填译文恒为文档前缀(乱序结果等前缀解锁);取消段不计进度。
- 原文一变(`units_generation`+)全部在途解析/翻译结论作废(会话代次)。
- 译文键 = `{scope}\u{1}{SHA-256(归一化块)}`;scope = 模型/免费源 + 提示词版本。
- 一切写盘原子化;原文仅由「保存」写回。

## 与原版的已知差异

1. **渲染降级项**:侧栏毛玻璃(cpui 无模糊)→ 纯色;宫格缩略快照(无离屏渲染 API)→
   文本微缩卡;编辑器 tree-sitter 高亮(textarea 无富文本)→ 后续自定义编辑器阶段。
2. **环境变量/目录**:前缀 `AIMIO_MD_*`;配置目录 `Aimio-MD`。
3. **Phase-3 渲染能力增强(不跟随原版)**:自研词法高亮与代码块标题栏/行号/复制/折行切换、
   TeX 子集公式(KaTeX OFL 字体)、Mermaid 子集/SVG 子集/GIF 首帧/远程图片(aimio-update)、
   HTML 白名单/脚注与引用解析/`==高亮==`、表格自研布局(内容量权重列宽、≤5 列铺满、>5 列横滚、
   列竖线)与图片 lightbox;子集边界与回退见 [phase-3 合同](../design/plans/phase-3-markdown-upgrade.md),
   环节落位见 [02-app-modules](02-app-modules.md)。
4. 其余功能面(翻译/缓存/导出/文件操作/配置 schema/i18n 文案)与原版一致。
