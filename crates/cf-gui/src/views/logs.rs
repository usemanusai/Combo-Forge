use crate::app::ComboForgeApp;
use crate::widgets::{card, muted, pal, section_title};
use eframe::egui::{self, RichText, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LevelFilter {
    All,
    Info,
    Warn,
    Error,
    Debug,
}

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    let state_id = egui::Id::unique("cf_logs_state");
    let mut level_filter = ui.data_mut(|d| d.get_temp::<LevelFilter>(state_id.with("level")).unwrap_or(LevelFilter::All));
    let mut auto_scroll = ui.data_mut(|d| d.get_temp::<bool>(state_id.with("follow")).unwrap_or(true));
    let mut filter = ui.data_mut(|d| d.get_temp::<String>(state_id.with("filter")).unwrap_or_default());

    card(ui, |ui| {
        section_title(ui, "Log stream");
        ui.horizontal_wrapped(|ui| {
            ui.label("Filter");
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text("text or target").desired_width(220.0));
            ui.label("Level");
            egui::ComboBox::from_id_salt("cf_log_level_filter")
                .selected_text(match level_filter {
                    LevelFilter::All => "all",
                    LevelFilter::Info => "info",
                    LevelFilter::Warn => "warn",
                    LevelFilter::Error => "error",
                    LevelFilter::Debug => "debug",
                })
                .width(90.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut level_filter, LevelFilter::All, "all");
                    ui.selectable_value(&mut level_filter, LevelFilter::Info, "info");
                    ui.selectable_value(&mut level_filter, LevelFilter::Warn, "warn");
                    ui.selectable_value(&mut level_filter, LevelFilter::Error, "error");
                    ui.selectable_value(&mut level_filter, LevelFilter::Debug, "debug");
                });
            ui.checkbox(&mut auto_scroll, "Follow");
            if ui.button("Clear").clicked() {
                app.logs.clear();
            }
            if ui.button("Copy all").clicked() {
                let all = app.logs.snapshot();
                let text: String = all
                    .iter()
                    .map(|l| format!("{} {:<5} {} {}\n", l.time, l.level, l.target, l.message))
                    .collect();
                ui.ctx().copy_text(text);
            }
            ui.label(
                RichText::new(format!("{} line(s)", app.logs.len()))
                    .size(12.0)
                    .color(p.muted),
            );
        });
    });

    ui.data_mut(|d| {
        d.insert_temp(state_id.with("level"), level_filter);
        d.insert_temp(state_id.with("follow"), auto_scroll);
        d.insert_temp(state_id.with("filter"), filter.clone());
    });

    let needle = filter.trim().to_ascii_lowercase();
    let lines: Vec<_> = app
        .logs
        .snapshot()
        .into_iter()
        .filter(|l| match level_filter {
            LevelFilter::All => true,
            LevelFilter::Info => l.level == "INFO",
            LevelFilter::Warn => l.level == "WARN",
            LevelFilter::Error => l.level == "ERROR",
            LevelFilter::Debug => l.level == "DEBUG" || l.level == "TRACE",
        })
        .filter(|l| {
            needle.is_empty()
                || l.message.to_ascii_lowercase().contains(&needle)
                || l.target.to_ascii_lowercase().contains(&needle)
        })
        .collect();

    egui::Frame::new()
        .fill(p.input_bg)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            if lines.is_empty() {
                muted(ui, "No log lines match the current filter.");
                return;
            }
            let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
            if auto_scroll {
                area = area.stick_to_bottom(true);
            }
            area.show(ui, |ui| {
                for l in &lines {
                    let color = match l.level.as_str() {
                        "ERROR" => p.error,
                        "WARN" => p.warn,
                        "INFO" => p.text,
                        _ => p.muted,
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{} {:<5} {:<22} {}",
                                l.time.chars().skip(11).take(8).collect::<String>(),
                                l.level,
                                l.target.chars().take(22).collect::<String>(),
                                l.message
                            ))
                            .monospace()
                            .size(12.0)
                            .color(color),
                        )
                        .selectable(true)
                        .wrap_mode(egui::TextWrapMode::Extend),
                    );
                }
            });
        });
}
