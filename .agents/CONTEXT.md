# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-08（会话主题：**Q-055 通知组件化 + Q-056 单文档行为 + Q-057 目录图标/圆点**）

## 当前状态（对照 roadmap 看板）

- **Q-055 ✅ 2026-12-08**：保存等瞬时消息、解析中、翻译失败、配置读取错误，
  以及模型页 / 翻译页的测试连接结果，统一走 gpui-kit 通知组件；位置底部居中，
  滑动进出场与多条层叠由组件自带；测试连接不再在设置页占行。
- **Q-056 ✅ 2026-12-08**：双击 / 命令行单独打开文档时不再把其所在目录加进工作区；
  默认收起侧栏；设置 › 通用新增「单独打开文档时收起侧栏」开关（`opened_file_hides_sidebar`，默认开）。
- **Q-057 ✅ 2026-12-08**：目录面板的打开 / 收起图标换成 AlignLeft（16px、随左右停靠镜像），
  左右切换换成 Repeat；打开按钮与收起按钮同一中心、不再 hover 平移；悬浮卡片按内容收缩、
  加发丝线；长标题省略号 + 滚动条留白；当前段落左侧加蓝色圆点（不挤文字）。
- Q-051 / Q-052 ✅（右键菜单 + 文件操作，所有者验收通过）。
- Q-040~Q-044 ✅（飞书文档主题、frontmatter、代码高亮、公式、Mermaid、目录浮层）。
- Q-039 ✅ 待所有者手验免费源真实翻译；Q-038 🔄 余项（模型别名、按模型连通性）；
  Q-031 ✅ 另存为 / 导出到的系统落盘待手验。
- Q-045~Q-050 ✅；Q-054 ✅（安装包 v0.1.0）。
- git：main 已推送到 `origin`（GitHub `qingbird1983/Aimio`，HTTPS）。
  **提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-055 / Q-056 / Q-057）

- **通知组件化（Q-055）**：`notice.rs` 的 `NoticeState` + `tick` / `layer`；位置由
  `boot.rs` 的 `theme.notification` 设为底部居中；测试连接结果经 `App::notify_success/error`
  待发队列统一推送，删除 `EngineTest` / `ProviderEditor.test_result` 与行内结果。
- **单独打开文档（Q-056）**：`App::new` 的文件参数分支只打开、不 `add_workspace`；
  `launch_file && config.opened_file_hides_sidebar` 时 `sidebar_open=false`；
  `Config` 加 `opened_file_hides_sidebar`（默认 true，旧配置缺字段自动取默认）；
  设置 › 通用加 Switch 行 + 中英文案；`SettingsMirror` 加镜像与 `set_*` 写回。
- **目录图标与圆点（Q-057）**：`outline.rs` 用完整 lucide 资源
  `icons/text-align-start.svg`（打开）、`chevrons-left/right.svg`（收起）、`repeat.svg`（切换）；
  图标 16px，停右时打开图标水平镜像；头部 40px 高（图标上边留白），列表条目 pl 22（整体右移），
  打开按钮固定内缩 10px、top 跟随头部中心，与收起按钮同一中心；`panel_control` hover 色从
  ink2 提到 ink；当前项蓝点在 `left: 14+indent` 的留白里；悬浮卡片高 `float_height(rows, available)`
  （头部 40 + 4 + 行高 28 + 4），卡片 1px 边框，长标题 `.truncate()` + 右侧 16px 给滚动条。

## 验收证据（分级，不混用）

- **passed（门禁）**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；
  `cargo test --workspace --locked`；`check-size`（app.rs 585 ≤ 600）；`check-secrets`。
- **passed（真机截图，2026-12-08）**：Temp 目录单文档启动后 `workspaces` 仍 4 个（未新增 Temp）、
  侧栏收起；设置 › 通用出现开关；关闭开关后重启单文档，侧栏展开；开关写回
  `config.json` 的 `opened_file_hides_sidebar=false`。测试后已还原所有者配置。
- **passed（真机截图，2026-12-08）**：目录面板左停靠显示 AlignLeft + Repeat；右停靠时
  AlignLeft 镜像为 AlignRight；打开与收起图标同一位置；选中首项左侧有 4px 圆点。
- **not run**：暗色主题下的通知与目录；多条通知层叠截图；macOS / Linux。
- **flaky（已知）**：`cargo test --workspace` 偶尔让 `save::tests::atomic_write_*`
  失败，单测 / 重跑即过（并发测试共享临时目录），与本轮无关。

## 下一步

1. 手验遗留：Q-031（另存为 / 导出到落盘）、Q-039（免费源真实翻译）。
2. 可选：清理历史自动加入的工作区（`F:\Warehouse\Aimio\tmp\samples` 等），需所有者确认后再删。
3. 发布线：窗口图标接线、LICENSE、README 与打包（仓库已公开，见 backlog）。

## 坑与注意

- **通知层必须 absolute**：`NotificationList` 自身是 `size_full` 的 flex 子项，
  直接作为根 div 的 child 会被主区挤成零高（列表有内容但不可见）；必须包
  `div().absolute().inset_0()`。
- **项目用的是 base Root**：`gpui_kit::open_window` 包的是 `gpui_base::Root`，
  `gpui-component` 的 `WindowState` 通知 API 不会自动挂载；通知列表由 `App`
  自己持有并渲染，不要指望 `root.push_notification`。
- **常驻通知的关闭**：`NotificationList::close` 是 `pub(crate)`，外部不可用；
  推送后从 `list.notifications()` 取新实体存下来，消失时调实体的 `dismiss`。
- **一次性通知不需要 `Window`**：走 `App::notify_success/notify_error` 队列；
  不要在异步回调里直接构造 `NotificationList::push`。
- **文件参数 ≠ 工作区**：启动参数是文件时只打开，绝不 `add_workspace`；只有目录参数
  与用户点「添加文件夹」才进工作区。
- **目录图标用完整 lucide 资源**：`align-left` 在 lucide 新版叫 `text-align-start`；
  路径 `icons/...` 直接经 `AppAssets`→`AllAssets` 加载，不必新增依赖。
  图标随 `outline_side` 水平镜像；按钮内图标 16px，与 28px 按钮同心。
- **打开 / 收起按钮同心**：触发按钮的内缩 = 面板内缩 + 头部 padding 10 + 半宽 14，
  垂直 top = 面板 top（贴边 8 / 悬浮 16）+ 6（头部 40 高、按钮 28 居中）；改头部高度或
  按钮尺寸时两处必须一起改，否则开关瞬间会跳。
- **悬浮卡片高度必须显式给**：列表是虚拟列表，父高 auto 会塌；`float_height` 按条目数算，
  超过可用高度才交给列表滚动。行右侧留 16px，否则滚动条盖住标题末尾。
- **目录跳转别用 `reveal_range`**：传源文档偏移会返回 `InvalidRange`（长文档实测）；
  用 `block_ranges.partition_point` 找标题所在顶层块，再按 item_count / blocks 比例
  映射到预览 `ListState`；`smooth_scroll` 每 16ms 用 `scroll_by` 推进像素（距离越远步越大，
  末两段 12px/帧收尾），`stalled` 检测到底，完成后对齐目标块；期间 `outline_scroll_task`
  抑制 scroll-spy 覆盖选中项。目录列表不再自动 `scroll_to`，点击时保持原位置。
- **目录提示色**：未选中默认 `ink2`，悬停用 `ink`（只加深一点黑）；选中用 `theme.link`（完整蓝），
  选中行不再挂 hover 变色，蓝点只在 `selected` 显示。
- **开关默认值与迁移**：`Config` 的 `#[serde(default)]` 让旧配置缺新字段时取
  `Config::default()`；新增字段要同步补 `from_v1` / `LegacyConfig` 的构造。
- **右键与「…」只差锚点**：新增入口只写 `menu_ui.menu`，项集合只在 `menu_items`。
- **行内子按钮收不到点击**（gpui）：侧栏「…」用行尾 44px 区域判定、宫格卡用角部
  24px 区域判定（`on_mouse_down` + `stop_propagation`），再以 300ms 抑制同一次 click。
- **gpui `Context` 没有 `stop_propagation`**：元素事件用普通闭包或 `cx.listener`。
- **改名 / 移动必须走 `rewrite_path_prefix`**：`Document.name` 也是路径字符串。
- **目录是页边浮层，不占正文布局**；滚动跟随靠轮询（TextView 无滚动事件）。
- **窗口最小 480×480**：顶栏收缩顺序：面包屑 → 布局组 → 翻译；展开左栏会扩窗。
- **快捷键唯一来源**：`shortcuts.rs` 的 `DEFS`；设置页录制时先空转所有动作 handler。
- **视觉基准**：UI 与文档标题最高 500（MEDIUM），不用 600/700；视觉任务先读
  `docs/design/ui/visual-baseline.md`。
- **构建**：多重 tree-sitter feature 时 `$env:RUSTC_WRAPPER=""`（P-024）；
  `bash scripts/check-size` / `check-secrets` 在本机要用 Git Bash
  （`C:\Program Files\Git\bin\bash.exe`）。
- **发行包**：`cargo build --release -p aimio` 后跑 Inno Setup 6 的 `ISCC.exe installer\aimio.iss`，
  产物 `dist/aimio-<版本>-setup.exe`（dist/ 不入库）。

