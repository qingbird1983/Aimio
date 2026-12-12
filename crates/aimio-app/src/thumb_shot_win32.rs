//! 快照管线的 Win32 抓屏与置底（ADR-0013 / Q-075）。
//!
//! - **抓帧**：`PrintWindow(PW_RENDERFULLCONTENT)` 从 DWM 表面取整窗内容，
//!   被遮挡、不在屏幕上的窗也能抓；按客户区偏移裁掉窗口边框后转 RGBA；
//! - **定位**：`EnumWindows` 按 pid + 精确标题找本进程窗口（快照窗各路标题
//!   `Aimio Snapshot #N`，主窗标题以 "Aimio" 结尾——快照窗标题刻意避开该后缀）；
//! - **遮挡**：快照窗 `HWND_BOTTOM` 置底并对齐主窗中心，生成期间用户无感。

#[cfg(windows)]
mod imp {
    use std::mem;
    use std::ptr;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, HWND_BOTTOM, IsWindowVisible, PW_RENDERFULLCONTENT,
        SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos,
    };

    /// 按 pid + 精确标题找本进程的顶层窗口（快照窗 / 主窗）。
    fn find_window(target_pid: u32, title: &str) -> Option<HWND> {
        struct Ctx {
            pid: u32,
            title: Vec<u16>,
            found: Option<HWND>,
        }
        unsafe extern "system" fn proc_fn(hwnd: HWND, lparam: LPARAM) -> i32 {
            unsafe {
                let ctx = &mut *(lparam as *mut Ctx);
                let mut win_pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut win_pid);
                if win_pid != ctx.pid || IsWindowVisible(hwnd) == 0 {
                    return 1;
                }
                if GetWindowTextLengthW(hwnd) + 1 == ctx.title.len() as i32 {
                    let mut buf = [0u16; 128];
                    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), 128) as usize;
                    if len + 1 == ctx.title.len() && buf[..len] == ctx.title[..len] {
                        ctx.found = Some(hwnd);
                        return 0;
                    }
                }
                1
            }
        }
        let mut ctx = Ctx {
            pid: target_pid,
            title: {
                let mut t = title.encode_utf16().collect::<Vec<_>>();
                t.push(0);
                t
            },
            found: None,
        };
        let proc: unsafe extern "system" fn(HWND, LPARAM) -> i32 = proc_fn;
        unsafe { EnumWindows(Some(proc), &mut ctx as *mut Ctx as LPARAM) };
        ctx.found
    }

    fn find_main_window(target_pid: u32, exclude: HWND) -> Option<HWND> {
        struct Ctx {
            pid: u32,
            exclude: HWND,
            found: Option<HWND>,
        }
        unsafe extern "system" fn proc_fn(hwnd: HWND, lparam: LPARAM) -> i32 {
            unsafe {
                let ctx = &mut *(lparam as *mut Ctx);
                let mut win_pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut win_pid);
                if win_pid != ctx.pid || IsWindowVisible(hwnd) == 0 || hwnd == ctx.exclude {
                    return 1;
                }
                // 主窗标题以 "Aimio" 结尾（`路径 — Aimio` 或 `Aimio`）；快照窗被 exclude 排除。
                let mut buf = [0u16; 128];
                let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), 128) as usize;
                let tail: Vec<u16> = "Aimio".encode_utf16().collect();
                if len >= tail.len() && buf[len - tail.len()..len] == tail[..] {
                    ctx.found = Some(hwnd);
                    return 0;
                }
                1
            }
        }
        let mut ctx = Ctx {
            pid: target_pid,
            exclude,
            found: None,
        };
        let proc: unsafe extern "system" fn(HWND, LPARAM) -> i32 = proc_fn;
        unsafe { EnumWindows(Some(proc), &mut ctx as *mut Ctx as LPARAM) };
        ctx.found
    }

    /// 把快照窗压到 z 序底部、对齐主窗中心（生成期间被主窗完全遮挡）。
    pub(crate) fn align_below_main(shot: HWND) {
        let Some(main) = find_main_window(std::process::id(), shot) else {
            return;
        };
        let mut main_rect = zeroed_rect();
        unsafe { GetWindowRect(main, &mut main_rect) };
        let mut shot_rect = zeroed_rect();
        unsafe { GetWindowRect(shot, &mut shot_rect) };
        let shot_w = shot_rect.right - shot_rect.left;
        let shot_h = shot_rect.bottom - shot_rect.top;
        let x = (main_rect.left + main_rect.right) / 2 - shot_w / 2;
        let y = (main_rect.top + main_rect.bottom) / 2 - shot_h / 2;
        unsafe {
            SetWindowPos(shot, HWND_BOTTOM, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    fn zeroed_rect() -> RECT {
        unsafe { mem::zeroed() }
    }

    /// 抓窗口客户区为 RGBA 图（PrintWindow 全窗后按客户区偏移裁掉边框）。
    pub(crate) fn capture_client(hwnd: HWND) -> Result<image::RgbaImage, String> {
        unsafe {
            let mut win = zeroed_rect();
            if GetWindowRect(hwnd, &mut win) == 0 {
                return Err("GetWindowRect failed".into());
            }
            let mut cli = zeroed_rect();
            if GetClientRect(hwnd, &mut cli) == 0 {
                return Err("GetClientRect failed".into());
            }
            let win_w = (win.right - win.left).max(1);
            let win_h = (win.bottom - win.top).max(1);
            let cli_w = (cli.right - cli.left).max(1);
            let cli_h = (cli.bottom - cli.top).max(1);

            let hdc_window = GetDC(ptr::null_mut());
            let hdc_mem = CreateCompatibleDC(hdc_window);
            let mut bmi: BITMAPINFO = mem::zeroed();
            let mut header: BITMAPINFOHEADER = mem::zeroed();
            header.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
            header.biWidth = win_w;
            header.biHeight = -win_h; // top-down
            header.biPlanes = 1;
            header.biBitCount = 32;
            header.biCompression = BI_RGB;
            bmi.bmiHeader = header;
            let mut bits: *mut core::ffi::c_void = ptr::null_mut();
            let hbmp =
                CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            if hbmp.is_null() || bits.is_null() {
                ReleaseDC(ptr::null_mut(), hdc_window);
                DeleteDC(hdc_mem);
                return Err("CreateDIBSection failed".into());
            }
            let old = SelectObject(hdc_mem, hbmp);
            let printed = PrintWindow(hwnd, hdc_mem, PW_RENDERFULLCONTENT);
            let stride = (win_w as usize) * 4;
            let full: Vec<u8> =
                std::slice::from_raw_parts(bits as *const u8, stride * win_h as usize).to_vec();
            SelectObject(hdc_mem, old);
            DeleteObject(hbmp);
            DeleteDC(hdc_mem);
            ReleaseDC(ptr::null_mut(), hdc_window);
            if printed == 0 {
                return Err("PrintWindow failed (content not rendered?)".into());
            }

            // 客户区原点相对窗口左上角的偏移（窗口边框宽度）。
            let mut origin = POINT { x: 0, y: 0 };
            ClientToScreen(hwnd, &mut origin);
            let dx = (origin.x - win.left).clamp(0, win_w - cli_w);
            let dy = (origin.y - win.top).clamp(0, win_h - cli_h);

            let mut out = image::RgbaImage::new(cli_w as u32, cli_h as u32);
            for row in 0..cli_h as usize {
                let src = &full[(row + dy as usize) * stride + (dx as usize) * 4..]
                    [..(cli_w as usize) * 4];
                for (col, px) in src.as_chunks::<4>().0.iter().enumerate() {
                    // BGRA → RGBA
                    out.put_pixel(
                        col as u32,
                        row as u32,
                        image::Rgba([px[2], px[1], px[0], px[3]]),
                    );
                }
            }
            Ok(out)
        }
    }

    pub(crate) fn find_hwnd(title: &str) -> Option<HWND> {
        find_window(std::process::id(), title)
    }
}

#[cfg(windows)]
pub(crate) use imp::{align_below_main, capture_client, find_hwnd};

#[cfg(not(windows))]
mod imp {
    /// 非 Windows 平台暂无快照管线：调用一律报错（aimio 只发布 Windows 版）。
    pub(crate) fn find_hwnd(_title: &str) -> Option<core::convert::Infallible> {
        None
    }

    pub(crate) fn align_below_main(_hwnd: core::convert::Infallible) {}

    pub(crate) fn capture_client(
        _hwnd: core::convert::Infallible,
    ) -> Result<image::RgbaImage, String> {
        Err("thumbnails snapshot requires Windows".into())
    }
}

#[cfg(not(windows))]
pub(crate) use imp::{align_below_main, capture_client, find_hwnd};
