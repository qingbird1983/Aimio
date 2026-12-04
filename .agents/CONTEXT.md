# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-012 文件夹侧栏 + Q-015 GUI 设置页**；看板 Q-001 ~ Q-012、Q-015 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-011 ✅**（详见 roadmap 看板各行）。
- **Q-012 ✅ 文件夹侧栏 + 多文档切换**：`workspace.rs`（257 行 + 9 单测）/ `sidebar.rs`（332 行）/
  `document.rs`（135 行）/ `title_bar.rs` / `panes.rs`，`app.rs` 671 → 428 行；`loommd-config` 加
  `workspaces` / `recent`（上限 50）/ `startup`；`Ctrl+Shift+O` / `Ctrl+]`。真机实测全过（含 5 万文件目录
  启动 395ms 内可交互、展开 500 子目录 P95 1.9ms）。
- **Q-015 ✅ GUI 设置页六分区**：`settings_view.rs`（344 行：镜像 + 写回 + provider 重建 + 返回顶栏）+
  `settings_pages.rs`（394 行：六分区）+ `boot.rs`（`Ctrl+,`、`set_locale`）+ `sidebar.rs`（底部设置入口）+
  `loommd-i18n` 39 条。真机实测：主题 / 语言即时生效并写回、重启保持；provider 四项可改并写回，
  **改后真实 provider 翻译 16/16 完成**；API key 原生遮罩 + 显示/隐藏；文档库移除后侧栏同步；
  快捷键用 `Kbd` 列真实键位；关于显示版本与许可证。**遗留**：`Ctrl+,` 自动化触发未验证（工具对 GPUI
  窗口的组合键注入失效，绑定本身已生效）；设置内容列最大宽 640 未做（组件自带布局）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（3~5 条）

- 按流程先落文档（phase-2 方案）→ 看板建 Q-012 / Q-015 两行 → 再写码；两轮各自真机验证后收尾。
- **实测暴露并修掉 5 个缺陷**（P-010 / P-011）：① 翻译中切换时上一篇已译段落从未落盘；
  ② gpui 双重租借 panic（listener 里再 `entity.read`）；③ 取消切换后树高亮不回到当前文档；
  ④ 标题与 `recent` 的路径分隔符混排 / 重复；⑤ 设置页字段的 `value` 闭包在渲染期间不能读 `App`
  （改用镜像 + 事件时写回）。
- 设置页顺带收掉 backlog「界面语言无切换按钮」与「移除已添加文件夹无入口」。

## 下一步（按优先级，注明阻塞项）

1. **所有者目测**（非阻塞）：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 的视觉与交互均记 L1；
   顺带确认 Q-002 遗留的外层三栏分割线手感，以及 `Ctrl+,` 在真实键盘上是否可用。
2. **backlog 候选**（无阻塞，按所有者优先级）：编辑后长帧 P95 44~80ms（先做对照实验定位 Editor 高亮
   vs TextView 重排版）、解析性能 138ms、侧栏宽度拖拽、关窗时落盘进行中的翻译、
   设置内容列最大宽 640（需改上游或自绘页面）。
3. **对外文档分区**（无阻塞）：`docs/` 仍只有 `design/`；触发条件见 Q-011 决策日志。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- `Ctrl+,` 的自动化按键验证未做（工具局限）——真实键盘待所有者确认。
- 关窗路径不落盘进行中的翻译（切换路径已修）——backlog。
- 侧栏宽度不可拖拽（固定 280）；设置内容列未收窄到 640——backlog。
- 编辑后长帧归属（Editor 高亮 vs TextView 重排版）未定位——backlog。
- 逐段对照下表格译文套引用前缀后格式退化——backlog。
- 许可证与开源方式未定；远端未建（push 需另行授权）；`markdown` 1.0.0 panic 以 `catch_unwind` 兜底。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-011（本轮新增）**：① **gpui-kit 里签名带 `&App` / `&mut App` 的回调先问是不是在 render 期间被调用**——
  是就不能碰当前实体（双重租借），改用镜像 / 独立 `Entity` / 事件时写回；② 组件自带的文案走组件自己的
  i18n 表（gpui-kit 键名是 `zh-CN` / `en`，不是 `en-US`），语言切换处要显式 `set_locale`；
  ③ 术语类文案两语言相同是正常的，「逐条必须不同」的测试要留白名单；④ `Sizable` / `AppContext`
  需显式引入；启动期参数变多时收成结构体（clippy 上限 7）；⑤ 键位是否生效用
  `Kbd::binding_for_action` 读实际绑定判定，别只靠自动化按键（组合键注入对 GPUI 窗口可能失效，单键与
  `type_text` 正常）。
- **P-010**：① **带 session / generation 的后台任务，作废与落盘要分离**——作废只影响后续写入，
  已产生的成果必须自己先存；② 持有 `&mut App` 的 listener 里不能 `entity.read` / `entity.update`；
  ③ gpui-kit `Tree` 自己管选中样式，取消路径要手动把高亮拉回（`cx.defer` 闭包只接受 1 参，延迟用 `cx.spawn`）；
  ④ 路径一律经 `workspace::native()` 归一；⑤ `EditorState::set_value` 清空撤销栈且不发 Change 事件。
- **P-009**：改 README 前先按代码核实每条说法；README 只写「当前可用能力」；不带参数启动会停在空态窗口；
  Edit 匹配含 `④` / 全角标点的长表格行偶发 0 匹配——换更短唯一锚点。
- **P-008**：① gpui-fps HUD 的 **MAX 是启动期累计值**，空闲时全 0（要先触发渲染才有读数）；
  ② `TextViewState::set_text` 对 >4KB 走后台解析；③ 后台结果必须带序号；④ 隐藏的 TextView 不刷新。
- **P-007**：落盘取编辑器当前值（防抖会让 `source` 落后 200ms）；脏判定按内容比对；
  `on_window_should_close` 返回 `false` 拦关闭，确认后 `window.remove_window()`；
  `AlertDialog` 自定义 footer 后默认按钮与 `on_ok` 都不生效；快捷键三段式；多行 Editor 不归一化 CRLF；
  computer-use 的 a11y `element_index` 每次快照都变、点击后必须重新 `get_window_state`。
- **P-006 / P-005 / P-004 / P-003 / P-002 / P-001**：见各文件（DeepSeek 接口事实 / 主题与体量预算 /
  observe 噪声与进度对账 / 防抖与性能结论写法 / 字节偏移与表格范围 / release 编译与 trait 显式引入）。
- 旧实例占用 `target/release/loommd.exe` 会让 release 链接失败——重编前先关掉运行中的 loommd 进程；
  sccache 报 `failed to spawn Command` 时用 `RUSTC_WRAPPER= cargo build --release` 绕过。
- `cargo xtask` alias 固定 release；gpui-fps HUD 锚右下并设 `frame_budget`（16.7ms）。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖；不引入 tokio；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code。
