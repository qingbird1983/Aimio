# P-073: windows-latest 的 TEMP 是 8.3 短名，canonicalize 返回长名

- 日期: 2026-12-28（v0.1.1 首次 CI）
- 环境: GitHub Actions `windows-latest`；`aimio-workspace` `path::tests::root_matching_uses_the_same_length_key_online_and_offline`

## 现象

main CI run `52209458332` 失败：

```
left:  Some("C:\\Users\\runneradmin\\AppData\\Local\\Temp\\aimio-root-key-8248\\outer\\inner")
right: Some("C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\aimio-root-key-8248\\outer\\inner")
```

## 根因

windows-latest runner 的 `std::env::temp_dir()` 返回 8.3 短名（`RUNNER~1`），而 `std::fs::canonicalize` 返回长名（`runneradmin`）；测试期望直接用了 `temp_dir()` 拼出的短名路径，`workspace_root_for` 按契约返回 canonical 长名。本机（temp 为长名）跑过不代表 CI 同形。

## 修复

期望同样取 `plain(&std::fs::canonicalize(&inner).unwrap())` 再比较（断言不弱化）；提交 `7a67e3d` 后 CI run `52210815813` 全绿。

## 预防

- 路径测试凡断言 `canonicalize` 后拼写，期望必须先 canonicalize/`plain`；不要假设 `temp_dir()` 等于 canonical 形式。
- 8.3 短名、大小写、卷名大小写在本机与 CI 可能不同；新路径测试先在 CI 跑过再算完成。
