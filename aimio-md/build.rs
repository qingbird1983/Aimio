//! 把应用版本信息嵌进 exe（Windows 资源）。
//!
//! 图标资产（`crates/aimio-app/assets/brand/aimio-md.ico`）随品牌设计另行产出，
//! 就位后在此 `set_icon` 接入（参照原 Aimio Q-027 的做法）。

fn main() {
    println!("cargo:rerun-if-changed=../crates/aimio-app/assets/brand/aimio-md.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../crates/aimio-app/assets/brand/aimio-md.ico");
        res.set("ProductName", "Aimio-MD");
        res.set("FileDescription", "Aimio-MD");
        res.set("LegalCopyright", "All rights reserved");
        let version = env!("CARGO_PKG_VERSION");
        res.set("ProductVersion", version);
        res.set("FileVersion", version);
        res.compile().expect("嵌入 Windows 资源失败");
    }
}
