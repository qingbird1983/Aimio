# 更新日志

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/);
版本语义:阶段交付即版本(M0 = 0.1.0 起步),未经发布不占版本号。

## [Unreleased]

### Added

- M0 骨架:Rust workspace(eight members)、逻辑层五 crate 自 Aimio v0.1.4 迁入
  (aimio-md / aimio-translate / aimio-config / aimio-i18n / aimio-update)、xtask。
- 应用身份隔离:配置目录 `%APPDATA%\Aimio-MD`(XDG:`aimio-md`)、环境变量前缀
  `AIMIO_MD_*`、bin 产物 `aimio-md.exe`;与原 Aimio 可并存。
- UI 层 `crates/aimio-app`:cpui 0.3(CPU 渲染)窗口空壳——1400×900、自绘标题栏。
- 工程规范 `AGENTS.md`(分层红线 / 600 行上限 / 原子写 / 门禁 / 许可证边界)。
- `docs/`:文档地图、架构说明、路线图看板、ADR-0001(cpui 换栈决策)。
