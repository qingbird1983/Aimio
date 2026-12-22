# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**Q-186~Q-188 所有者验收通过 + 重建安装版** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- 安装版已按授权重建（0.1.0 未升）：`cargo build --release -p aimio --locked`（3m14s）→
  ISCC（`C:\Users\42527\AppData\Local\Programs\Inno Setup 6\ISCC.exe`；注意在 installer/
  目录内以 `aimio-md.iss` 相对名调用，仓库根传子路径会被 bash 吃掉反斜杠）→
  `dist\aimio-md-0.1.0-setup.exe`（7,259,401 B）。
- **Q-186~Q-188 所有者验收通过**（定位口径按验收时的实现封存：手风琴聚焦展开到目标层，
  目标以下不展开；「目标自身也不展开」的变体所有者暂缓，未实施）：
  - Q-186 联动分档：`sync_to` 与打开文档联动以 `library_expanded` 为前置（收起不联动、展开保持现状）。
  - Q-187 资料库根视图：点「资料库」分组右栏 = 工作区文件夹卡片宫格/列表（完整复用文件夹卡视觉与
    Phase-7 缩略、全局排序、真实时间列），面包屑「资料库」段回根视图；`LibraryOverview`→`LibraryRoots`，
    占位页退役，`shot` 页更名 `library-roots`。
  - Q-188 定位到侧栏：宫格/列表/顶栏菜单「在侧栏中显示」（`MenuOrigin` 区分来源）；开面板 + 展开分组 +
    手风琴聚焦（展开到目标层、目标以下不展开）+ 选中 + 滚动；右栏不跳转。
- 治理文档：ADR-0018 新增（ADR-0010 决策 3 部分修订）、设计稿 `specs/phase-8/01`、合同 A3/A5/W5、
  `pages.md` 根视图行。
- 所有者返工记录（已消化，共两轮）：①初版功能阉割（卡片无前纸缩略/列表无时间/固定名称序/
  定位只展开不收起）→ 返工为完整复用现有管线；②「自造 render_roots 第二套渲染」被否决 →
  **统一方案**：`gallery::render`/`list::render`/`display_menu::button` 按表面参数化数据源与
  点击/菜单目标特化（根视图 = 同一管线的另一个数据源），弹簧布局/表头/缩略任务/排序交互全量继承；
  定位口径最终 = 手风琴聚焦（sync_to 同语义），展开恰好到目标层、目标以下不展开、高亮只落目标行
  （高亮条件 `library_context` 含根视图——根视图触发定位高亮可见，含像素回归测试）。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-186~Q-188**（无阻塞）：根视图（卡片前纸/纸叠/计数/排序/列表时间列）、
   分档联动（收起不动、展开跟随）、定位（面板/分组自动开、聚焦滚动、右栏不跳）。
2. 定位口径的暂缓变体（定位时目标自身也不展开）登记为待办：所有者暂缓，需要时再排期。
3. backlog 候选不变：Phase-8 剩余（布局精修/键盘无障碍/展开动画/50k 实测/阶段报告）、表格/瀑布流、
   roundtrip 长尾、`thumbnail_image_area…` 偶发失败、代码卫生长函数拆分。
4. 开工先清点债务（backlog + 上轮移交），按双轨判定在看板建 Q 行。

## 已确认口径（红线，不重议）

- **ADR-0018**：右栏→侧栏联动按 `library_expanded` 分档；定位 = 显式菜单手风琴聚焦（展开到目标层、
  目标以下不展开，高亮只落目标行）；资料库根视图 = 工作区文件夹卡片（完整文件夹卡视觉），装配归
  `aimio-gallery`。
- **根视图口径**：只显示工作区文件夹卡片、无单文档卡片；卡片/列表/排序/时间/缩略全部原管线复用，
  禁止另造一套（所有者明确批评过自造装配）。
- **ADR-0016**：UI 层零纯逻辑；纯逻辑归各后端 crate 公开入口，`aimio-app` 只留 UI/适配/编排。
- **ADR-0017**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`。
- **Phase-16 口径**：列表与宫格共用数据/点击/菜单/转场；排序与作用域同时生效；视图模式全局记忆。
- **审计 28 补充口径**：recent/folder_accessed 变更必须失效宫格/行缓存（根视图缓存同口径，键含
  recent 失效走 `invalidate_recent_cache`）；导航配置写盘一律走防抖。
- 编辑事务只能产出 Markdown 可表达结构（P-053）；模式切换滚动按内容锚点（P-054）；P-058 回焦滚动
  纪律照旧。
- 不改 `third_party/cpui`、不加新依赖、不升版本号、不推送；Winc(GPL) 只读不抄；文档中文、代码与
  commit message 英文。密钥与个人路径不入仓库（唯一例外 `local/`）。
- 看板强制限制：严禁路线图总览记流水账（roadmap 顶部规则第 6 条）。

## 关键证据 / 注意

- 门禁全绿：fmt / clippy `-D warnings` / 全仓测试 86 target 全绿 / check-size / check-secrets；
  tree.rs 绘制层拆出 paint.rs（单文件上限回归）。
- shot 自查（统一管线后）：`tmp/shots/unified-grid.png`（真实前纸缩略+纸叠+计数）、
  `tmp/shots/unified-list.png`（表头四列+排序箭头+真实时间列）与工作区宫格/列表完全同款。
- 新增测试：`sync_to_is_gated_by_library_expanded`、`sidebar::gate_tests`（2）、`sidebar::reveal_tests`（3）、
  `gallery::roots_tests`（4）、`workspace_entries_carry_front_paper_layers_times_and_sort`；
  `layout.rs` 四处占位页断言改根视图口径。
- `list_tests.rs` 现有联动测试依赖 offscreen 启动即分组展开（`add_workspace` 置 `library_expanded=true`），
  无需 fixture 调整；折叠态对应 `fresh`/`fresh-library` 页。
- 工作区卡计数/排序复用既有缓存失效链：`invalidate_recent_cache` 一并清 `gallery_roots`。
- 上一轮已确认口径全部保留；未新增依赖；`third_party/cpui` 未动。
