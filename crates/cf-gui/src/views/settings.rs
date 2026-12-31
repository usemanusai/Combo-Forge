use crate::app::{ComboForgeApp, SettingsSection};
use crate::config_draft::ConfigDraft;
use crate::views::config_form;
use crate::widgets::{card, error_banner, info_banner, muted, pal, primary_button, section_title};
use cf_core::config::Config;
use eframe::egui::{self, RichText, Ui};

const ENV_VARS: [&str; 12] = [
    "COMBO_FORGE_WORKERS",
    "COMBO_FORGE_OUTPUT",
    "COMBO_FORGE_STORE",
    "COMBO_FORGE_RECORD",
    "COMBO_FORGE_LOG",
    "COMBO_FORGE_PORT",
    "COMBO_FORGE_API_TOKEN",
    "COMBO_FORGE_TG_TOKEN",
    "COMBO_FORGE_TG_CHATS",
    "COMBO_FORGE_TG_INTERVAL",
    "COMBO_FORGE_TG_MODE",
    "COMBO_FORGE_TG_SPOOL",
];

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, |ui| {
            section_title(ui, "Configuration file");
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(app.config_path.to_string_lossy().to_string()).monospace().size(12.5).color(p.text));
                if primary_button(ui, "Save").clicked() {
                    app.save_settings();
                }
                if ui.button("Reload from disk").clicked() {
                    match Config::load(&app.config_path) {
                        Ok(loaded) => {
                            app.cfg = loaded;
                            app.settings.draft = ConfigDraft::from_config(&app.cfg);
                            app.settings.error = None;
                            app.cfg_dirty = false;
                            app.open_store();
                            app.refresh_overview();
                            app.notify("configuration reloaded", crate::state::ToastKind::Info);
                        }
                        Err(e) => {
                            app.settings.error = Some(e.to_string());
                        }
                    }
                }
                if ui.button("Reset to defaults").clicked() {
                    app.settings.draft = ConfigDraft::from_config(&Config::default());
                    app.settings.error = None;
                }
                if ui.button("Validate").clicked() {
                    match app.settings.draft.validate() {
                        Ok(()) => {
                            app.settings.error = None;
                            app.notify("configuration is valid", crate::state::ToastKind::Success);
                        }
                        Err(e) => app.settings.error = Some(e),
                    }
                }
            });
            if let Some(saved) = &app.settings.saved_at {
                muted(ui, &format!("last saved at {saved}"));
            }
            if let Some(err) = &app.settings.error {
                ui.add_space(4.0);
                error_banner(ui, err);
            }
            let set_vars: Vec<&str> = ENV_VARS
                .iter()
                .copied()
                .filter(|v| std::env::var_os(v).is_some())
                .collect();
            if !set_vars.is_empty() {
                ui.add_space(4.0);
                info_banner(
                    ui,
                    &format!("Environment overrides active at startup: {}", set_vars.join(", ")),
                );
            }
        });

        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (sec, label) in [
                    (SettingsSection::Pipeline, "Pipeline"),
                    (SettingsSection::Output, "Output"),
                    (SettingsSection::Archive, "Archive"),
                    (SettingsSection::Store, "Store"),
                    (SettingsSection::Server, "Server"),
                    (SettingsSection::Telegram, "Telegram"),
                    (SettingsSection::Logging, "Logging"),
                ] {
                    ui.selectable_value(&mut app.settings.section, sec, label);
                }
            });
            ui.separator();
            match app.settings.section {
                SettingsSection::Pipeline => {
                    ui.label(RichText::new("Parsing").size(14.0).strong().color(p.text));
                    config_form::pipeline_parsing(ui, &mut app.settings.draft);
                    ui.add_space(8.0);
                    ui.label(RichText::new("Filters").size(14.0).strong().color(p.text));
                    config_form::pipeline_filters(ui, &mut app.settings.draft);
                    ui.add_space(8.0);
                    ui.label(RichText::new("Dedupe").size(14.0).strong().color(p.text));
                    config_form::pipeline_dedupe(ui, &mut app.settings.draft);
                    ui.add_space(8.0);
                    ui.label(RichText::new("Limits and sampling").size(14.0).strong().color(p.text));
                    config_form::pipeline_limits(ui, &mut app.settings.draft);
                    ui.add_space(8.0);
                    ui.label(RichText::new("Performance").size(14.0).strong().color(p.text));
                    config_form::pipeline_performance(ui, &mut app.settings.draft);
                }
                SettingsSection::Output => config_form::output_section(ui, &mut app.settings.draft),
                SettingsSection::Archive => config_form::archive_section(ui, &mut app.settings.draft),
                SettingsSection::Store => config_form::store_section(ui, &mut app.settings.draft),
                SettingsSection::Server => config_form::server_section(ui, &mut app.settings.draft),
                SettingsSection::Telegram => config_form::telegram_section(ui, &mut app.settings.draft),
                SettingsSection::Logging => config_form::logging_section(ui, &mut app.settings.draft),
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "Save configuration").clicked() {
                    app.save_settings();
                }
                if ui.button("Apply to run form").clicked() {
                    match app.settings.draft.validate() {
                        Ok(()) => {
                            app.run_form.draft = app.settings.draft.clone();
                            app.notify("run form updated from settings", crate::state::ToastKind::Info);
                        }
                        Err(e) => app.settings.error = Some(e),
                    }
                }
            });
        });
    });
}
