# aimio-md（入口薄壳）

Windows 可执行入口，只调 `aimio_app::run()`，不承载任何逻辑（standards/01 §2）。
应用名 / 产物 = `Aimio` / `aimio.exe`。

## 结构

- `src/main.rs`：`main()` 调 `aimio_app::run()`，只返回退出码，细节由 UI 层自行呈现。
- `build.rs`：把版本信息（ProductName / FileDescription = `Aimio`）嵌进 exe（winresource），
  图标资产 `crates/aimio-app/assets/brand/aimio.ico` 在此 `set_icon` 接入。
- `windows_subsystem = "windows"`：正式版不弹控制台；debug 构建保留控制台方便看日志。

## 构建

```bash
cargo build -p aimio --release   # 产物 target/release/aimio.exe
```

## 依赖边界

唯一依赖 `aimio-app`；不把业务逻辑、外部依赖或其它功能放进薄壳。
[crates/aimio-app](../crates/aimio-app/README.md) 是逻辑编排与 UI 层。
