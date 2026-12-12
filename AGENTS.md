# AGENTS.md — Aimio-MD 工程约定

Aimio-MD 是 Aimio(GPUI 版)在 **cpui 0.3(CPU 渲染、immediate-mode)** 上的复刻实现:
功能基线 = 原 Aimio v0.1.4 已实现功能;逻辑层自原工程迁入,UI 层为 cpui 重写。
本文件是协作者(人与 AI)的规范入口;过程文档见 `docs/README.md`。

## 1. 分层红线(standards/01 §2 的延续)

| 边界 | 规则 |
|---|---|
| UI 框架 | **cpui 只允许出现在 `crates/aimio-app`**;其余 crate 零 UI 依赖 |
| 网络 | **只出现在 `crates/aimio-translate`(翻译)与 `crates/aimio-update`(更新)**;HTTP 客户端全仓唯一:ureq |
| 异步 | **禁 tokio 运行时**。后台工作 = `std::thread` + `mpsc` + `ui.waker()` 唤醒(cpui 官方后台模式) |
| 逻辑层 | `aimio-md` / `aimio-translate` / `aimio-config` / `aimio-i18n` / `aimio-update` 零 UI 零框架依赖 |
| xtask / scripts | 不许依赖 UI crate |

## 2. 身份与隔离

- 应用显示名 / 配置目录 / exe 产物名:**Aimio-MD**(`%APPDATA%\Aimio-MD`;XDG 为 `aimio-md`)。
- 环境变量前缀:`AIMIO_MD_API_KEY` / `AIMIO_MD_BASE_URL` / `AIMIO_MD_MODEL`。
- crate 名沿用原工程(aimio / aimio-app / aimio-md / …),仅 bin 名区分(`aimio-md.exe`)。
- 配置与译文缓存目录与原 Aimio 完全隔离,两个应用可并存。

## 3. 代码纪律

- **单源文件 ≤ 600 行**(`scripts/check-size` 硬卡;超限先拆)。
- 公共 API 100% 文档注释(`missing_docs` warn);错误显式分类传播,不用裸 `String`。
- **一切写盘走原子写**(`aimio_config::write_atomic`:同目录唯一临时文件 → fsync → rename)。
- **原文仅由「保存」动作写回**;翻译/导出只产出派生文件(译文缓存 / `.zh.md`)。
- 密钥 / 个人绝对路径不入仓库(`.gitignore` 拦 `local/`;`AIMIO_MD_*` 走环境变量)。
- 单一真源:全局快捷键唯一登记于 `shortcuts.rs` DEFS;右键菜单唯一登记于 `menu.rs`;
  文件改名/移动必须走 `file_ops_fs::rewrite_path_prefix` 同步全部状态与缓存。
- 依赖按 `Cargo.toml` 注释登记:名称、版本、用途;新依赖先写准入理由再引入。

## 4. 参考项目边界(重要)

| 项目 | 许可证 | 使用方式 |
|---|---|---|
| `F:\Warehouse\Aimio` | 保留所有权利 | 自家项目,逻辑层直接迁入 |
| `F:\Warehouse\Github\cpui` | Apache-2.0 | path 依赖;API 参考 |
| `F:\Warehouse\Github\plinth` | Apache-2.0 | **可借鉴、可复制**(须保留版权声明);Markdown 排版/渲染/编辑器参考 |
| `F:\Warehouse\Github\Winc` | **GPL-3.0** | **只读参考思路,禁止复制任何代码**(传染许可) |

## 5. 门禁(每次提交前全绿)

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo check --all-targets
cargo test --locked
cargo xtask size   # 600 行上限
```

- provider / 翻译测试一律用 `EchoProvider`(mock),不发真实网络请求。
- 文件落盘测试用 `temp_dir` 下进程私有子目录。
- UI 交付分四级:L0 骨架 / L1 可用 / L2 精修 / L3 发布(沿用原 standards/10);
  视觉改动对照 `docs/design/ui/visual-baseline.md` 手检。

## 6. 里程碑

M0 骨架与逻辑层移植 → M1 文档与文件 → M2 编辑器 → M3 翻译闭环 →
M4 Markdown 基础渲染与对照视图 → M5 设置 → M6 宫格与收尾。
进度与验收清单:`docs/design/roadmap/00-roadmap.md`;关键决策:`docs/design/adr/`。
