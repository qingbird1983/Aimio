//! `cpui::App` 运行入口（多窗口派发、关窗拦截与位图层分发；自 `app.rs` 外移控体量）。

use crate::app::App;

impl cpui::App for App {
    /// 窗口最小化时 `ui` 不运行，外部打开请求只在 `update` 里收得到。
    /// 覆盖默认实现必须保留「最后一个窗口关闭即退出」：否则关窗后进程留在后台，
    /// 继续持有单实例互斥锁，之后双击文档/图标只会被转发给无窗口的僵尸进程。
    fn update(&mut self, app: &mut cpui::AppControl<'_>) {
        // 先回收已关闭窗口的文档子会话，再按存活窗口路由外部打开请求。
        self.doc_windows.retain(app.windows());
        crate::single_instance::poll_incoming(self, app);
        if app.windows().is_empty() {
            app.quit();
        }
    }

    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        // 多窗口（十一轮 / 审计 36 Must 2）：根注册表按窗口派发到子会话内部渲染入口，
        // 子会话不再走 trait `ui` 回查表；派发后统一兑现共享队列的新窗口请求。
        let window = ui.window();
        self.paint_window = Some(window);
        let mut handled = false;
        if window != cpui::Window::MAIN
            && let Some(child) = self.doc_windows.session(window)
        {
            child.ui_inner(ui);
            handled = true;
        }
        if !handled {
            self.ui_inner(ui);
        }
        crate::doc_windows::drain(
            &mut self.doc_windows,
            &self.config,
            self.mock,
            &self.provider,
            ui,
        );
        // 子会话发回的最近列表请求（审计 43·30）：合并进根会话并写盘。
        let remembered = self.doc_windows.queue.take_remembers();
        if !remembered.is_empty() {
            for path in remembered {
                aimio_workspace::remember_document(&mut self.config, &path);
            }
            crate::gallery::data::invalidate_recent_cache(self);
            crate::settings::config_store::save_config(self);
        }
    }

    /// 位图层（转场 / 编辑页图片）：`App::paint` 直通渲染器画像素（`custom_area` 的 tag 分发）。
    fn paint(&mut self, tag: u32, frame: &mut cpui::Frame<'_>, rect: cpui::Rect) {
        crate::paint_layer::paint(self, tag, frame, rect);
    }

    /// 关窗拦截:有未保存改动先确认;否则落盘缓存与防抖中的配置后放行。
    /// 文档子窗口按 `window` 分派到自己的会话（确认后 `ui.request_close()` 只关当前窗口）。
    fn close_requested(&mut self, window: cpui::Window) -> bool {
        if window != cpui::Window::MAIN
            && let Some(child) = self.doc_windows.session(window)
        {
            return crate::files::save::handle_close_request(child);
        }
        crate::files::save::handle_close_request(self)
    }
}
