//! 编辑模型商 · 高级设置字段(名称 / 地址 / 环境变量名 / 协议)。

use aimio_i18n::Text;
use cpui::Ui;

use crate::app::App;
use crate::settings::settings_editor::ProviderEdit;
use crate::ui::tokens::SPACE_3;

/// 高级设置:名称 / 地址 / 环境变量名 / 协议(只读 OpenAI 兼容)。
pub(crate) fn fields(app: &App, ui: &mut Ui<'_>, edit: &mut ProviderEdit) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let label_size = ui.theme().font_size;
    let (name_label, url_label, env_label, protocol_label, protocol_value, protocol_note) = (
        app.tr(Text::SettingsProviderName),
        app.tr(Text::SettingsBaseUrl),
        app.tr(Text::SettingsKeyEnv),
        app.tr(Text::SettingsProtocol),
        app.tr(Text::SettingsProtocolOpenAi),
        app.tr(Text::SettingsProtocolOnly),
    );
    let name_taken = app.config.name_taken(edit.name.trim(), edit.id.as_deref());
    let name_bad = edit.attempted && (edit.name.trim().is_empty() || name_taken);
    let url_bad = edit.attempted
        && !(edit.base_url.trim().starts_with("https://")
            || edit.base_url.trim().starts_with("http://"));

    let field = |ui: &mut Ui<'_>,
                 label: &str,
                 hint: String,
                 bad: bool,
                 control: &mut dyn FnMut(&mut Ui<'_>)| {
        let danger = ui.theme().danger;
        ui.row().w_fill().items_start().gap(SPACE_3).children(|ui| {
            ui.column().w(92.).children(|ui| {
                ui.text(label).text_size(label_size);
            });
            ui.column().w_fill().gap(4.).children(|ui| {
                control(ui);
                ui.text(hint)
                    .text_size(small)
                    .text_color(if bad { danger } else { muted })
                    .truncate();
            });
        });
    };

    let name_hint = if name_bad {
        app.tr(Text::SettingsProviderNameTaken).to_owned()
    } else {
        app.tr(Text::SettingsProviderNameDesc).to_owned()
    };
    field(ui, name_label, name_hint, name_bad, &mut |ui| {
        ui.text_input(&mut edit.name)
            .focus_bordered(false)
            .placeholder(name_label)
            .w_fill();
    });
    let url_hint = if url_bad {
        app.tr(Text::SettingsProviderUrlInvalid).to_owned()
    } else {
        app.tr(Text::SettingsBaseUrlDesc).to_owned()
    };
    field(ui, url_label, url_hint, url_bad, &mut |ui| {
        ui.text_input(&mut edit.base_url)
            .focus_bordered(false)
            .placeholder(url_label)
            .w_fill();
    });
    field(ui, env_label, String::new(), false, &mut |ui| {
        ui.text_input(&mut edit.key_env)
            .focus_bordered(false)
            .placeholder("DEEPSEEK_API_KEY")
            .w_fill();
    });
    ui.row().w_fill().items_start().gap(SPACE_3).children(|ui| {
        ui.column().w(92.).children(|ui| {
            ui.text(protocol_label).text_size(label_size);
        });
        ui.column().gap(2.).children(|ui| {
            ui.text(protocol_value).text_size(label_size);
            ui.text(protocol_note).text_size(small).text_color(muted);
        });
    });
}
