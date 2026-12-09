# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**Q-067 所有者五项反馈修复：菜单穿透 / 新建文件夹 / 宫格裁边 / 刷新乱跳 / 删除落点**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **最新发布：`v0.1.2`**（2026-12-09，tag `v0.1.2`）；`main` 本地已提交至 `bf3f407`
  （上轮 `207d58a` Q-065/Q-066 + 本轮 Q-067 三个 fix commit），**未推送**——所有者本轮未要求推送。
- **本地安装包**：`dist/aimio-0.1.2-setup.exe` 已用 `bf3f407`（Q-065/066/067 + 删除落宫格）重新构建
  （版本号仍 0.1.2，SHA256 `d761c577dfb8…`，覆盖了 Q-066 时代的旧包）；所有者本轮要求重建，未发布。
- **看板**：Q-067 已建行并结单（roadmap §1.1）；现存 24 条 Backlog、13 条轻量决策、9 条活跃风险。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）；本轮新增一条：所有者顺手目测宫格边距观感（Q-067 状态行有注）。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布仍须明确要求。

## 本轮完成了什么

- **菜单点击穿透（总根因，Q-067①④⑤ 同源）**：自绘菜单浮层（`menu_view.rs`）没有 `occlude()`，
  gpui 里同一位置多层 hitbox 无 `BlockMouse` 时全部 `is_hovered`，点菜单项会连带触发下层行 / 卡的
  `on_click`——「复制路径打开别处」「刷新乱跳」「新建文件夹后视图跳走」都是它。照 gpui-kit Popover
  的做法给浮层根节点 `.occlude()`；机制沉淀 `pitfalls/P-027`。
- **Folder 菜单去「刷新」**：rescan 是全工作区重扫，点了树乱跳；`menu_items` Folder 分支删该项 + 测试断言（工作区根保留）。
- **新建文件夹立刻可见**：`workspace::scan` 之前丢弃「递归无 Markdown」的目录，新建的空文件夹永不显示
  （用户报「无效」的第二根源，磁盘上一直有成功记录）；改为保留空目录——与宫格「0 项文件夹卡」的既有设计对齐；
  新增测试 `empty_directories_stay_visible_for_new_folders`。
- **宫格右侧裁边**：行从「固定宽 + 容器 padding」改为 `w_full` + 行级 `px(24)`（quiet-md 行级模式，
  `gallery_geometry::ROW_PAD`）；宫格让位恒走 Yielding（`rail.rs::rail_motion_for_view`）——行几何按目标
  栏宽算，弹簧中间帧占位更窄会裁掉行右缘。
- **删除当前文档的行为（所有者本轮补充需求）**：删完落到**所在目录的宫格**（`perform_delete` 里
  `open_gallery_for_dir(parent)`），不再落空白页；文档不属于任何工作区时退回空态。
- **「解析中…」常驻**：`clear_document` 把 `units_ready=false` 后没有解析任务来翻回 true，通知永不消失；
  空文档置 ready（无内容可解析）。启动空态本来就 reparse，无此问题。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`
  零警告；`cargo test --workspace --locked` 全绿（含新增 2 项）；`bash scripts/check-size`、
  `bash scripts/check-secrets` 通过（app.rs 借 `rail_motion_for_view` 挪进 rail.rs 保住 600 行红线）。
- **passed（release 构建 + 场景实测，CUA 驱动真实窗口逐项复现与验证）**：
  右键 guide 卡点「复制路径」不再打开下层的「未命名」卡（修复前实测必现）；点「新建文件夹」视图不跳、
  侧栏 guide 展开显示全部空文件夹、宫格计数 4→5；文件夹菜单 8 项无「刷新」；删除当前文档 7 秒后无任何
  通知残留（修复前「解析中…」常驻）；删除当前文档落在 samples 宫格。
- **skipped**：宫格让位 Yielding 的动画中间帧无法用自动化截取（GPUI 窗口对合成按键不响应），
  静态几何已在 3/4 列、侧栏 240–500 宽下验证右边距恒 24；留所有者目测。

## 下一步

1. **待推送**：`6a6c40e` 起共 4 个 commit（上轮 1 + 本轮 3）——所有者未要求，下轮开工先问或直接推。
2. **v0.2.0 立项**（roadmap §1.1 空置）；本地 0.1.2 包已含全部修复，可随时安装自用。
3. **文档债**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 滞后（所有者确认后修订）。
4. **清理债务**：`briefs/`（89>30）与 `tmp/`（168>20）超软上限；`app.rs` 596 行贴红线（下一轮改动优先拆伙伴模块）。
5. 验证轮删除进回收站的样例文档（`未命名.md`、`long.md`、`sample.md`）可用 `cargo xtask samples` 再生。

## 坑与注意

- **deferred 浮层必须 `occlude()`**（P-027 新坑）：否则点击穿透到空间重叠的下层 hitbox；
  「点 A 却触发 B」且 A/B 重叠，先查 hitbox 遮挡，别只查事件传播。
- **`sync_sidebar_to_gallery` 会把 `expanded` 重置成宫格栈**：宫格导航天然收起路径外的目录；
  需要「操作后目录仍展开」的动作（如新建文件夹）要自己 `expanded.insert(parent)`（`create_folder_menu` 已这么做）。
- **CUA 实测 GPUI 窗口**：无 a11y 节点全靠坐标；系统标题栏按钮与部分快捷键合成事件不生效，
  操作前先确认行位置（reveal 展开会移动侧栏行）。
- **ListState 滚动动画**（P-026）、**TextView 小字号须传 TextViewStyle**、**`open_window` 根实体是 `Root`**、
  **`ureq` 代理**、**600 行硬卡**：见上轮 CONTEXT 与 pitfalls 索引，仍然有效。
- **release 构建**：`RUSTC_WRAPPER= cargo build --release -p aimio -j 2`；
  安装包 `ISCC.exe installer/aimio.iss`（`%LOCALAPPDATA%/Programs/Inno Setup 6/`）。
