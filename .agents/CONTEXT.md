# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**Q-068/069/070 三功能交付 → 所有者验收通过 → `v0.1.3` 发布并推送**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **最新发布：`v0.1.3`**（2026-12-09，tag `v0.1.3`，GitHub Release 带安装包；SHA256 `04b61e3f0bf6…`）。
  本地与远端已同步（`main` + tag 已推送）；本次小版本经所有者确认跳过远端 CI。
- **看板**：§1.1（v0.2.0）空置待立项；Q-065~070 已折叠进 §1.2 `v0.1.3` 摘要；
  现存 22 条 Backlog、15 条轻量决策、9 条活跃风险。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）；v0.1.3 新增：翻译并发提速比例（真实模型）、
  查找「替换/全部替换」、滚动同步的译文列表侧与设置开关、翻译选区译文质量（详见 roadmap §1.1 注记）。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布仍须明确要求
  （本轮推送与发布经所有者明确要求）。

## 本轮完成了什么（三个 backlog 大条目一次收掉）

- **Q-068 翻译并发**：`spawn_translation` 改 N 路工作队列（默认 3、设置页「并发翻译段数」串行/2/3/4/8）；
  回填顺序由新 `aimio-translate::OrderedCommitter` 强制块序（乱序完成只放行连续前缀），下游假设不变；
  流式视图只挂「序最小在飞段」（`stream_units` BTreeMap，提交时交接）。provider 接口与缓存零改动。
- **Q-069 分屏滚动同步**：新 `scroll_sync.rs`——Split 布局 150ms 轮询、两侧读数统一为进度比例、
  锚点吸收防回弹（被动侧锚点记**写入目标**）、手动滚动即夺回主导；`Config.scroll_sync`（默认开）+
  外观设置开关。接入点在 `sync_visible_pane`（布局/文档/翻译开关都会经过）。
- **Q-070 查找替换与选区命令**：编辑器 `searchable(true)` 启用 gpui-kit 内置查找替换面板（Ctrl+F/H）；
  新 `editor_commands.rs`——加粗/行内代码（toggle 包裹）、链接（`[选区]()`）、翻译选区（独立后台任务
  直调 provider、译文插选区后、不进块缓存）；四条快捷键入 DEFS（ctrl-b / ctrl-\` / ctrl-k / ctrl-shift-t）
  + 编辑器右键菜单（`Editor::context_menu`，闭包只捕获 locale、动作走根节点分发）。
- **结构**：`Layout/TranslationMode/MainView` 三枚举从 app.rs 挪到 `panes.rs`（app.rs 596→560 行，
  为新字段腾出红线空间）；`spawn_translation/on_unit_done/finish_translation/save_cache` 从 translate.rs
  挪到新 `translate_run.rs`。i18n 新增 11 条文案；pitfalls 新增 P-028/P-029。

## 验收证据（分级，不混用）

- **passed（机器验收）**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`
  零警告；`cargo test --workspace --locked` 全绿（app 104 / translate 27 含 OrderedCommitter 3 项 /
  scroll_sync 7 项 / editor_commands 6 项）；`check-size`、`check-secrets` 通过（app.rs 560 行）。
- **passed（release 构建 + CUA 场景实测）**：分屏滚动同步（10 万字 long.md，滚预览→编辑器跟随到对应
  源码行、滚编辑器→预览跟随到对应组，日志读数收敛小数 9 位恒定无回弹）；右键菜单四项齐全、双击选词
  加粗成 `**Install**`（撤销栈进、标题带 *、预览同步）；Ctrl+F 面板自动带入选区、计数 1/1、导航可用；
  免费源翻译 8/8 段译文从上到下按序回填、代码块/公式原样保留、「翻译完成 8/8」Toast。
- **实测抓出并修复 3 个 bug**（P-029 详录）：编辑器滚动坐标向下为负（进度/写入都要取负）；
  两处死区单位错配（读数归一成比例后死区仍是像素/块位量级——长文档上 5% 死区吞掉全部小滚动）。
- **skipped / 留给所有者**：并发提速比例（需真实模型计时）；查找的「替换/全部替换」按钮；
  滚动同步在译文列表侧与设置开关关闭路径；翻译选区的真实模型翻译质量。

## 下一步

1. **v0.2.0 立项**（roadmap §1.1 空置）；安装内更新通道（GitHub Releases /latest）发布后即会对 0.1.2 用户生效。
2. **文档债**（未动）：`docs/design/ui/pages.md` 滞后（仅记到 Q-032，本轮三个 UI 功能也未登记）；
  `README.md` 滞后。
3. **清理债务**：`briefs/`（89>30）与 `tmp/`（超 20）超软上限；下一轮开工先裁决。
4. 发布轮后 `target/` 与 `dist/` 含 0.1.0~0.1.3 四代安装包；确认 0.1.3 安装无误后旧包可按需清理。

## 坑与注意

- **gpui 编辑器滚动坐标向下为负**：`scroll_y_f64()` 恒 `<= 0`、`set_scroll_y_f64` 正值被钳 0——
  做进度/同步一律取负（P-029）。
- **容差/阈值单位必须跟读数货币一致**：读数归一成比例后，死区也要换算成比例（P-029 两例教训）。
- **gpui 高阶闭包**：`context_menu` 等回调内联在 builder 调用处且参数不写类型注解，否则
  `Fn not general enough`（P-028）。
- **CUA 合成拖选对 GPUI 编辑器不可靠**（拖了没选上），双击选词可靠；合成 `Ctrl+F` 按键这次生效了
  （与 Q-067「部分快捷键不生效」并存——逐个实测别想当然）。
- **CUA 帧缓存坑**：杀进程重建实例后，bound app 对象携带的旧 raster 会让 click 报
  `app_ref for frame_id … does not match`；先 `get_app_state(include_screenshot:true)` 生成新帧再用。
- 旧坑仍有效：deferred 浮层必须 `occlude()`（P-027）、ListState 滚动动画（P-026）、TextView 样式、
  `open_window` 根实体、`ureq` 代理、600 行硬卡。
- **release 构建**：`RUSTC_WRAPPER= cargo build --release -p aimio -j 2`（exe 被占用先 `taskkill //IM aimio.exe //F`）；
  安装包 `ISCC.exe installer/aimio.iss`。
