# aimio-workspace

工作区/文件/文档域后端（Phase-14 / ADR-0016 P1）：零 UI、零 cpui、零 `aimio-app`。
内部模块私有，对外只经 `lib.rs` 重导出的公开入口调用。

## 模块

| 模块 | 职责 |
|---|---|
| `scan` | 工作区扫描与条目树（仅 `.md`/`.markdown`、空目录保留、忽略点目录与 `node_modules`/`target`、不跟随符号链接、目录前文件后排序、条目/深度截断）、格式判断与根显示名 |
| `path` | 路径原生分隔符/绝对化/`\\?\` 去除、前缀比较与同路径判定、配置路径规范化去重、工作区根最长前缀匹配 |
| `sidebar` | 侧栏可见行扁平化（分组行/工作区行/条目行/空态/格式空态、折叠与展开动画 share/guides）与 `SectionId` 纯数据枚举 |
| `trail` | 文档面包屑链（工作区根 → 各级目录 → 文件名）与缓存类型 |
| `document` | 文档载入状态、译文缓存目录规则（M2 继续下沉缓存作用域/保存目标/外部修改判定） |
| `files` | 命名校验、空闲名、大小写安全重命名回滚、Markdown 目标枚举、译文缓存迁移、跨设备判定（M2 继续下沉文件动作） |

## 依赖

`aimio-config`（配置/缓存目录/原子写）、`aimio-translate`（缓存路径/载入，不使用网络）；
不依赖 `cpui`/`aimio-app`（`tests/dependency_guard.rs` 守卫）。

## 测试

```bash
cargo test -p aimio-workspace
```

模块单测随源码（扫描/路径/侧栏行模型/面包屑/文件辅助）；`tests/dependency_guard.rs` 守卫零 UI 边界。

详见 `docs/design/specs/phase-14/00-workspace-backend.md`、`docs/design/plans/phase-14-workspace-backend.md`、ADR-0016。
