use crate::app::ComboForgeApp;
use crate::state::View;
use crate::widgets::{badge, card, error_banner, muted, pal, primary_button, section_title, stat_tile, status_color};
use eframe::egui::{self, RichText, Ui};
use egui_extras::{Column, TableBuilder};

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    if let Some(err) = &app.overview.error {
        error_banner(ui, err);
        ui.add_space(6.0);
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            stat_tile(ui, "Runs recorded", &app.overview.runs_total.to_string(), None, None);
            stat_tile(ui, "Stored credentials", &app.overview.creds_total.to_string(), None, None);
            stat_tile(
                ui,
                "Inbox pending",
                &app.overview.inbox_pending.to_string(),
                None,
                if app.overview.inbox_pending > 0 { Some(p.warn) } else { None },
            );
            stat_tile(ui, "Inbox done", &app.overview.inbox_done.to_string(), None, Some(p.success));
            stat_tile(
                ui,
                "Inbox failed",
                &app.overview.inbox_failed.to_string(),
                None,
                if app.overview.inbox_failed > 0 { Some(p.error) } else { None },
            );
        });
        ui.add_space(8.0);

        card(ui, |ui| {
            section_title(ui, "Quick actions");
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Run pipeline").clicked() {
                    app.view = View::Run;
                    app.on_view_changed();
                }
                if ui.button("Watch folder").clicked() {
                    app.view = View::Watch;
                    app.on_view_changed();
                }
                if ui.button("Telegram bot").clicked() {
                    app.view = View::Bot;
                    app.on_view_changed();
                }
                if ui.button("API server").clicked() {
                    app.view = View::Server;
                    app.on_view_changed();
                }
                if ui.button("Tools").clicked() {
                    app.view = View::Tools;
                    app.on_view_changed();
                }
                if ui.button("Settings").clicked() {
                    app.view = View::Settings;
                    app.on_view_changed();
                }
            });
        });

        card(ui, |ui| {
            section_title(ui, "Active tasks");
            if app.run.running {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Pipeline: {}", app.run.last_label)).color(p.text));
                    badge(ui, "running", p.accent);
                });
                if let Some(snap) = crate::state::lock(&app.run.progress).clone() {
                    let pct = if snap.bytes_total > 0 {
                        snap.bytes_done as f32 / snap.bytes_total as f32
                    } else if snap.files_total > 0 {
                        snap.files_done as f32 / snap.files_total as f32
                    } else {
                        0.0
                    };
                    ui.add(egui::ProgressBar::new(pct.clamp(0.0, 1.0)).show_percentage());
                    ui.label(
                        RichText::new(format!(
                            "phase {} — files {}/{} — {} / {} — lines in {} out {}",
                            snap.phase,
                            snap.files_done,
                            snap.files_total,
                            cf_core::util::human_bytes(snap.bytes_done),
                            cf_core::util::human_bytes(snap.bytes_total),
                            snap.lines_in,
                            snap.lines_out
                        ))
                        .size(12.0)
                        .color(p.muted),
                    );
                }
                if crate::widgets::danger_button(ui, "Cancel run").clicked() {
                    app.run.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                    app.notify("cancel requested", crate::state::ToastKind::Info);
                }
            } else {
                muted(ui, "Pipeline: idle");
            }
            ui.add_space(4.0);
            let watch_text = if app.watch.running {
                format!(
                    "Watcher: running — {} file(s) processed",
                    app.watch.handled.load(std::sync::atomic::Ordering::SeqCst)
                )
            } else {
                "Watcher: idle".to_string()
            };
            ui.label(RichText::new(watch_text).size(13.0).color(p.text));
            let bot_text = if app.bot.running {
                "Telegram bot: running".to_string()
            } else {
                "Telegram bot: idle".to_string()
            };
            ui.label(RichText::new(bot_text).size(13.0).color(p.text));
            let api_text = match &app.api.handle {
                Some(h) => format!("API server: listening on {}", h.url()),
                None => "API server: idle".to_string(),
            };
            ui.label(RichText::new(api_text).size(13.0).color(p.text));
        });

        card(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, "Recent runs");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("View all").clicked() {
                        app.view = View::History;
                        app.on_view_changed();
                    }
                });
            });
            if app.overview.recent_runs.is_empty() {
                muted(ui, "No runs recorded yet.");
            } else {
                let rows = app.overview.recent_runs.clone();
                let mut open_run: Option<i64> = None;
                TableBuilder::new(ui)
                    .striped(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(Column::auto().at_least(40.0))
                    .column(Column::auto().at_least(140.0))
                    .column(Column::remainder())
                    .column(Column::auto().at_least(70.0))
                    .column(Column::auto().at_least(70.0))
                    .column(Column::auto().at_least(70.0))
                    .column(Column::auto().at_least(80.0))
                    .header(22.0, |mut header| {
                        for h in ["ID", "Started", "Label", "Status", "Input", "Output", "Elapsed"] {
                            header.col(|ui| {
                                ui.label(RichText::new(h).size(12.0).strong().color(p.muted));
                            });
                        }
                    })
                    .body(|mut body| {
                        for r in &rows {
                            body.row(22.0, |mut row| {
                                row.col(|ui| {
                                    ui.label(RichText::new(r.id.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(r.started_at.chars().take(19).collect::<String>())
                                            .size(12.5)
                                            .color(p.text),
                                    );
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&r.label).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    badge(ui, &r.status, status_color(&r.status));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(r.input_lines.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(r.output_lines.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(format!("{} ms", r.elapsed_ms)).size(12.5).color(p.text));
                                });
                                if row.response().clicked() {
                                    open_run = Some(r.id);
                                }
                            });
                        }
                    });
                if let Some(id) = open_run {
                    app.view = View::History;
                    app.on_view_changed();
                    app.load_run_detail(id);
                }
            }
        });

        card(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, "Workspace");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Edit settings").clicked() {
                        app.view = View::Settings;
                        app.on_view_changed();
                    }
                });
            });
            egui::Grid::new("cf_overview_workspace").num_columns(2).spacing([18.0, 6.0]).show(ui, |ui| {
                crate::widgets::kv(ui, "Config file", &app.config_path.to_string_lossy());
                crate::widgets::kv(ui, "Store", &app.store_path.to_string_lossy());
                crate::widgets::kv(ui, "Telegram spool", &app.cfg.telegram.spool_dir.to_string_lossy());
                crate::widgets::kv(ui, "Workers", &app.cfg.pipeline.workers.to_string());
                crate::widgets::kv(ui, "Dedupe", &format!("{} / {}", app.cfg.pipeline.dedupe_mode.as_str(), match app.cfg.pipeline.duplicate_policy {
                    cf_core::model::DuplicatePolicy::First => "first",
                    cf_core::model::DuplicatePolicy::Last => "last",
                }));
                crate::widgets::kv(ui, "Sort", app.cfg.pipeline.sort.as_str());
                crate::widgets::kv(
                    ui,
                    "Default output",
                    &app.cfg
                        .output
                        .path
                        .as_ref()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|| "stdout".to_string()),
                );
                crate::widgets::kv(
                    ui,
                    "API port",
                    &app.cfg.server.preferred_port.to_string(),
                );
            });
        });

        card(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, "Recent log");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Open logs").clicked() {
                        app.view = View::Logs;
                        app.on_view_changed();
                    }
                });
            });
            let lines = app.logs.snapshot();
            if lines.is_empty() {
                muted(ui, "No log output yet.");
            } else {
                let start = lines.len().saturating_sub(10);
                let mut text = String::new();
                for l in &lines[start..] {
                    text.push_str(&format!("{} {:<5} {} {}\n", l.time, l.level, l.target, l.message));
                }
                crate::widgets::mono_block(ui, &text, 180.0);
            }
        });
    });
}
