# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-20 · 会话主题：**Phase-11 验收通过 + 安装版构建** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~11、Q-154~Q-164 已闭环；当前版本 0.1.0 未升版。
- **Phase-11 已由所有者验收通过（2026-12-20）**，W0~W5 全部完成并提交于本地 `main`（未推送）：
  - W0 `fff2029`（模型规则/事务）、W1 `69ad6c3`（结构编辑/转换/pending/链接面板/右键分组）、
    W2 `3b5a8f6`（编辑页查找/替换/共享查找条）、W3 `d65b17d`（浮条/斜杠/宽表横滚/同列方向键/`<br>` 探针）、
    W4 `de1ccad`（剪贴板/公式浮层/图片·引用图面板/代码 chrome/callout/frontmatter 展开编辑）、
    W5 `03fcd5c`（selfcheck、亮暗截图、chrome 可访问按钮 overlay、阶段报告）。
- 验收后已构建安装版：`cargo build --release -p aimio --locked`（2m00s）→
  `ISCC.exe installer\aimio-md.iss`（3.97s）→ `dist/aimio-md-0.1.0-setup.exe`（**7,213,816 B**，
  exe 版本资源 0.1.0，未升版）。roadmap 已将 Phase-11 移入「已完成 / 已验收」，报告 §6 记录验收与安装版。
- 下一步待所有者指定范围（roadmap 的 backlog / Phase-8 剩余项）；除非被要求，不推送、不升版本号。

## 关键交付与证据（Phase-11）

- 阶段报告：`docs/design/specs/phase-11/report.md`（W0~W5 交付、门禁、性能、A1~A10 逐条、亮暗截图、
  无障碍复核、已知边界、验收与安装版记录）。
- 全量门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`
  （先清 `RUSTC_WRAPPER`）、`cargo test --workspace --locked`（`aimio-app` lib **421 passed**）、
  `cargo xtask selfcheck --perf --shots` 全 PASS、`scripts/check-size`（仅 briefs/tmp 软提醒）、
  `scripts/check-secrets`（230 文件）通过。
- 性能（release，200KB）：`wysiwyg_200k` open 150.8ms / steady p95 1.56ms / scroll p95 3.90ms /
  type p95 9.98ms（≤16.7ms 预算 PASS；略高于 Phase-10 基线 1.41/2.55/9.23，报告已如实登记）；
  `wysiwyg_code` 25.9/0.47/2.38/9.19ms PASS；1MB heavy open 2260.1ms（≤4s）、scroll p95 21.23ms（≤50ms）
  PASS、type p95 53.56ms 为已知边界；`gallery` p95 1.9ms。
- 亮暗截图：`tmp/shots/selfcheck/`（9 页亮色）；`tmp/shots/w5/{light,dark}/`（9 页暗色 +
  `wysiwyg.png` / `wysiwyg-w5.png` 综合样张），已逐张自查（tmp 不入库）。

## 已知边界与待核对项

- 无障碍：编辑区为单 canvas `MultilineTextInput`（label + value；>256KB 截断 64KB 前缀）；自绘 chrome
  透明按钮（`chrome_ui.rs`）提供 Role::Button/aria label/tooltip，但为非聚焦 canvas，不等同 Tab 焦点控件；
  表格横向滚动条无独立 ScrollBar 节点（键盘方向键/Tab 自动滚入可见列）；完整读屏逐块编辑语义不作硬验收。
- 性能：200KB steady/scroll/type p95 略高于 Phase-10 记录但预算内；1MB 输入 p95 ~54~65ms、打开 ~2.3s
  为 heavy 口径边界（未做块级增量 rebuild/后台导入）。
- 交互边界：单元格 `<br>` 在锁定阅读预览渲染为空格（模型/编辑页正常）；浮动工具栏遮挡选区上方正文
  （Esc 收起）；空 frontmatter raw 删除静默保持原值；非法 YAML 仅原样 raw 保留；转换下拉无键盘循环、
  极矮窗口 12 项无内部滚动；斜杠仅顶层文本块触发；公式浮层外点取消仅遮罩实现（Harness 覆盖 Esc）。
- Phase-11 范围外 backlog 见 roadmap；briefs 68 > 30、tmp 88 > 20 为本地目录软提醒，由所有者自管。

## 工作习惯提醒

1. 开工先读本文件与 roadmap；改代码前读对应区域 AGENTS/README 与官方文档。
2. 闭环节奏：每批改完跑 fmt/clippy/test/check-size/check-secrets；大改重跑 `xtask selfcheck --perf --shots`。
3. 提交授权边界：自测合格后主动 commit；推送/分支/PR/发布须所有者明确要求；安装版经所有者验收合格后
   主动构建（默认不升版本号）。
