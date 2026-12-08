//! 把应用图标与版本信息嵌进 exe（Windows 资源）。
//!
//! 图标源与窗口图标同一份 `crates/aimio-app/assets/brand/aimio.ico`（Q-027 的产物）。

fn main() {
    println!("cargo:rerun-if-changed=../crates/aimio-app/assets/brand/aimio.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../crates/aimio-app/assets/brand/aimio.ico");
        res.set("ProductName", "Aimio");
        res.set("FileDescription", "Aimio");
        res.set("LegalCopyright", "All rights reserved");
        let version = env!("CARGO_PKG_VERSION");
        res.set("ProductVersion", version);
        res.set("FileVersion", version);
        res.compile().expect("嵌入 Windows 资源失败");
    }
}
