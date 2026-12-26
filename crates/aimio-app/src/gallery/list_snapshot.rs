//! 列表视图转场快照与本地时间换算（Phase-16；自 `list.rs` 拆出守体积）。

use std::time::{SystemTime, UNIX_EPOCH};

use aimio_gallery::{ListRow, LocalTime, SortField, SortOrder, SortSpec};
use aimio_i18n::t;
use cpui::{IconName, Theme, Ui};

use crate::ui::tokens::ICON_SM;

use super::list::{
    CONTENT_LEFT, HEADER_HEIGHT, MORE_COL, ROW_HEIGHT, ROW_PAD, TIME_COL, columns, row_content,
    time_texts,
};

/// 列表转场快照（离屏静态渲染：不接菜单/交互、不碰缩略图；行内容与实时行共用
/// 同一份渲染，审计 28·9）。`scroll_off` = 窗内滚动偏移，行定位随之平移，
/// 滚动到中部导航时旧画面不再跳回列表顶部（审计 28·5）。
pub(crate) fn render_snapshot(
    ui: &mut Ui<'_>,
    rows: &[ListRow],
    width: f32,
    viewport_h: f32,
    sort: SortSpec,
    scroll_off: f32,
) {
    let theme = ui.theme();
    let cols = columns(width);
    let locale = aimio_i18n::locale();
    let current_year = current_year();
    ui.column().w_fill().h_fill().children(|ui| {
        ui.row()
            .w(width)
            .h(HEADER_HEIGHT)
            .pl(CONTENT_LEFT)
            .pr(ROW_PAD)
            .items_center()
            .children(|ui| {
                static_header_cell(
                    ui,
                    cols.title_w,
                    t!("workspace-gallery-sort-title"),
                    sort.field == SortField::Title,
                    sort.order,
                    &theme,
                );
                static_header_cell(
                    ui,
                    TIME_COL,
                    t!("workspace-gallery-col-modified"),
                    sort.field == SortField::Modified,
                    sort.order,
                    &theme,
                );
                if cols.show_created {
                    static_header_cell(
                        ui,
                        TIME_COL,
                        t!("workspace-gallery-col-created"),
                        sort.field == SortField::Created,
                        sort.order,
                        &theme,
                    );
                }
                if cols.show_accessed {
                    static_header_cell(
                        ui,
                        TIME_COL,
                        t!("workspace-gallery-col-accessed"),
                        sort.field == SortField::Accessed,
                        sort.order,
                        &theme,
                    );
                }
                ui.column().w(MORE_COL).h_fill().children(|_| {});
            });
        let border = ui.theme().border.alpha(0.6);
        // 表头分隔线：左右缩进与内容对齐，两头不到头。
        ui.row().w_fill().px(ROW_PAD).children(|ui| {
            ui.column().w_fill().h(1.).bg(border).children(|_| {});
        });
        let line_w = (width - ROW_PAD * 2.).max(1.);
        for (index, row) in rows.iter().enumerate() {
            let top = index as f32 * ROW_HEIGHT - scroll_off;
            if top > viewport_h {
                break;
            }
            ui.column()
                .absolute()
                .left(0.)
                .top(HEADER_HEIGHT + 1. + top)
                .w(width)
                .h(ROW_HEIGHT)
                .children(|ui| {
                    let times = time_texts(row, &cols, current_year, locale);
                    ui.row()
                        .absolute()
                        .left(CONTENT_LEFT)
                        .top(1.)
                        .w((width - CONTENT_LEFT - ROW_PAD).max(1.))
                        .h(ROW_HEIGHT - 2.)
                        .items_center()
                        .children(|ui| {
                            row_content(ui, row, &cols, &times, &theme, false);
                        });
                    ui.column()
                        .absolute()
                        .left(ROW_PAD)
                        .top(ROW_HEIGHT - 1.)
                        .w(line_w)
                        .h(1.)
                        .bg(border)
                        .children(|_| {});
                });
        }
    });
}

pub(super) fn static_header_cell(
    ui: &mut Ui<'_>,
    width: f32,
    label: &str,
    active: bool,
    order: SortOrder,
    theme: &Theme,
) {
    let size = theme.font_size_sm + 1.;
    let color = if active {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    ui.row()
        .w(width)
        .h(HEADER_HEIGHT)
        .items_center()
        .gap(4.)
        .children(|ui| {
            ui.text(label).text_size(size).text_color(color);
            if active {
                let icon = match order {
                    SortOrder::Asc => IconName::ChevronUp,
                    SortOrder::Desc => IconName::ChevronDown,
                };
                crate::ui::icons::icon(ui, icon, ICON_SM, color);
            }
        });
}

// ===== 本地时间换算（平台适配；纯格式化在 aimio-gallery::format_time） =====

pub(super) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(super) fn current_year() -> u16 {
    local_time(Some(now_secs())).map(|t| t.year).unwrap_or(1970)
}

#[cfg(windows)]
pub(super) fn local_time(secs: Option<u64>) -> Option<LocalTime> {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTimeParts {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SystemTimeToTzSpecificLocalTime(
            tz: *const core::ffi::c_void,
            utc: *const SystemTimeParts,
            local: *mut SystemTimeParts,
        ) -> i32;
    }
    let secs = secs?;
    // Unix 秒 → UTC SYSTEMTIME 分解。
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    // 1970-01-01 是周四（day_of_week 0 = 周日）。
    let day_of_week = (days + 4).rem_euclid(7) as u16;
    let utc = SystemTimeParts {
        year: year as u16,
        month: month as u16,
        day_of_week,
        day: day as u16,
        hour: (rem / 3_600) as u16,
        minute: ((rem % 3_600) / 60) as u16,
        second: (rem % 60) as u16,
        milliseconds: 0,
    };
    let mut local = SystemTimeParts::default();
    // SAFETY: 栈上有效指针；tz 传 NULL = 当前时区（按时间点本身的 DST 规则换算，
    // 修复 FileTimeToLocalFileTime 用当前偏移量导致历史时间差 1 小时，审计 28·14）。
    unsafe {
        if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 {
            return None;
        }
    }
    Some(LocalTime {
        year: local.year,
        month: local.month,
        day: local.day,
        hour: local.hour,
        minute: local.minute,
    })
}

#[cfg(not(windows))]
pub(super) fn local_time(secs: Option<u64>) -> Option<LocalTime> {
    let secs = secs?;
    // 非 Windows 桩：UTC 分解（项目目标平台为 Windows）。
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    Some(LocalTime {
        year: year as u16,
        month: month as u16,
        day: day as u16,
        hour: (rem / 3_600) as u16,
        minute: ((rem % 3_600) / 60) as u16,
    })
}

/// 天数（自 1970-01-01）→ (年, 月, 日) 公历逆推（UTC 分解共用）。
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m, d)
}
