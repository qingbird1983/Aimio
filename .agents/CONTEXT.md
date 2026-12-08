# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-08（会话主题：**v0.1.0 首次发布 + CI 红修复**）

## 当前状态（对照 roadmap 看板）

- **v0.1.0 已发布**：annotated tag `v0.1.0` → `ac5d44b`（CI 全绿的那次提交），
  GitHub Release https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0
  资产 `aimio-0.1.0-setup.exe`（12,431,654 B，SHA256 `8c5cfebe…b0f2`，与本地 `dist/` 一致）。
- **Q-058 ✅ 2026-12-08**：修 CI 红（`aimio-translate` / `aimio-app` 两处原子写测试扫描整层
  系统临时目录，被并行测试的 `.aimio-tmp` 误判）→ 推送 → CI run 48047595056 全绿（28m19s）
  → 打 tag → Release。
- Q-057 ✅：目录图标（AlignLeft / 双箭头 / Repeat）、悬浮卡收缩、蓝点仅选中、
  未选中悬停加深黑、选中文字 `theme.link` 蓝、点击目录正文用 `scroll_by` 逐像素平滑滚动。
- Q-055 ✅ 通知组件化；Q-056 ✅ 单文档打开不改工作区 + 默认收起侧栏 + 设置开关。
- Q-040~Q-054 ✅（主题、frontmatter、代码高亮、公式、Mermaid、目录浮层、菜单、文件操作、快捷键、安装包）。
- 遗留手验：Q-031（另存为 / 导出到系统落盘）、Q-039（免费源真实翻译）、
  Q-038 余项（模型别名、按模型连通性）。
- git：`main` 与 `origin` 同步；**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置
  仍须所有者明确要求（本轮已获发布授权）。

## 本轮完成了什么（Q-058）

- **CI 红定位**：上一轮 push（`1b37980`）失败在 `test` 步骤，
  `cache::tests::save_leaves_no_temporary_behind` 在 `cache.rs:279` 断言失败。
- **根因**：测试用 `std::env::temp_dir()` 当扫描目录，系统临时目录里其它并行测试 /
  进程的 `.aimio-tmp` 被当成本测试残留。`a979d5c` 已给 `aimio-translate` 改成私有子目录；
  本轮把同款隐患在 `aimio-app/src/save.rs::atomic_write_leaves_no_temporary_behind` 一并修掉
  （`aimio-app-save-tmp-<pid>` → `create_dir_all` → 只扫该目录 → `remove_dir_all`）。
- **验证**：`-p aimio-app -p aimio-translate --lib` 连跑 5 次全绿；`fmt --check`、`clippy -D warnings`、
  `cargo test --workspace --locked`、`check-size`、`check-secrets` 全过。
- **产物**：release exe 重建（`target/release/aimio.exe` 19:42:18）→ Inno Setup 出
  `dist/aimio-0.1.0-setup.exe`；release exe 启动冒烟通过（打开 `tmp/samples/long.md`，窗口标题正确）。
- **GitHub**：远端资产 digest `sha256:8c5cfebe…` 与本地一致；Release 非 draft / 非 prerelease。

## 验收证据（分级，不混用）

- **passed（远端 CI）**：run 48047595056 —— fmt / check / clippy / test / check-size / check-secrets 全绿。
- **passed（发布校验）**：tag 指向 `ac5d44b`；Release 资产大小 + SHA256 与本地一致；
  release exe 真机启动并打开文档。
- **passed（门禁，本地）**：fmt / clippy `-D warnings` / test --workspace / check-size / check-secrets。
- **not run**：安装包在干净机器上的装 / 卸（上一版所有者已验，本轮未重跑）；
  暗色主题下的通知与目录；macOS / Linux；GitHub Release 页人工目视。

## 下一步

1. 手验遗留：Q-031（另存为 / 导出到落盘）、Q-039（免费源真实翻译）。
2. 发布后维护：README 与实际功能对照一遍；Release 页可考虑补校验和文件（`.sha256`）。
3. 清理历史自动加入的工作区（`F:\Warehouse\Aimio\tmp\samples` 等），需所有者确认；
   `briefs/` 89 个文件超软上限，沉淀后清理。
4. 下一里程碑按 roadmap backlog 领任务（升级 T2 治理的触发信号见 standards/00 §4）。

## 坑与注意

- **测试别扫系统临时目录**：断言"没有残留文件"必须先在 `temp_dir()` 下建私有子目录
  （名字带 pid），只扫该目录；否则 Windows 上并行测试的 `.aimio-tmp` 会让 CI 随机红。
- **CI 失败先看 `gh run view <id> --log-failed`**：`--log-failed` 里 `test result: FAILED`
  和 `panicked at` 才是真失败点，别被 `Downloaded static_assertions` 之类干扰。
- **发布顺序**：push main → CI 全绿 → 打 annotated tag → push tag → `gh release create`。
  tag 只打在全绿提交上，避免把红提交标成正式版。
- **目录跳转别用 `reveal_range`**：传源文档偏移返回 `InvalidRange`；用
  `block_ranges.partition_point` 找顶层块，再按 `item_count / blocks` 比例映射到预览 `ListState`。
  `smooth_scroll` 每 16ms `scroll_by` 推进像素（末两段 12px/帧收尾），`stalled` 检测到底；
  期间 `outline_scroll_task` 抑制 scroll-spy 覆盖选中项，目录列表不再自动 `scroll_to`。
- **目录提示色**：未选中 `ink2`，悬停 `ink`（只是加深的黑）；选中 `theme.link` 蓝 + 蓝点，
  选中行不挂 hover 变色。
- **目录图标用完整 lucide 资源**：`text-align-start.svg`（打开）、`chevrons-left/right.svg`（收起）、
  `repeat.svg`（切换），16px，随 `outline_side` 水平镜像；打开 / 收起按钮必须同心
  （内缩 = 面板内缩 + 10，top = 面板 top + 6），改头部高度或按钮尺寸要两处一起改。
- **悬浮卡片高度必须显式给**：虚拟列表父高 auto 会塌；`float_height` 按条目数算；
  行右侧留 16px 给滚动条。
- **通知层必须 absolute**：`NotificationList` 是 `size_full` 的 flex 子项，直接做子节点会被挤成零高；
  包 `div().absolute().inset_0()`。项目用 base `Root`，不要指望 `root.push_notification`。
- **文件参数 ≠ 工作区**：启动参数是文件时只打开，绝不 `add_workspace`。
- **开关默认值与迁移**：`Config` 的 `#[serde(default)]` 兜底，新增字段要同步
  `from_v1` / `LegacyConfig`。
- **行内子按钮收不到点击**（gpui）：用行尾 / 角部区域判定 + `stop_propagation` + 300ms 抑制。
- **改名 / 移动必须走 `rewrite_path_prefix`**：`Document.name` 也是路径字符串。
- **窗口最小 480×480**；**快捷键唯一来源** `shortcuts.rs` 的 `DEFS`。
- **视觉基准**：UI 与文档标题最高 500（MEDIUM）；视觉任务先读
  `docs/design/ui/visual-baseline.md`。
- **构建**：多重 tree-sitter feature 时 `$env:RUSTC_WRAPPER=""`；
  `check-size` / `check-secrets` 在本机用 Git Bash（`C:\Program Files\Git\bin\bash.exe`）。
- **发行包**：停 `aimio.exe` → `cargo build --release -p aimio` → 核对 exe 时间戳 →
  `ISCC.exe installer\aimio.iss` → 核对 `dist/aimio-0.1.0-setup.exe` 大小 / 时间（dist/ 不入库）。
