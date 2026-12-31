use crate::actions;
use crate::app::ComboForgeApp;
use crate::state::{HistoryTab, ToastKind};
use crate::widgets::{badge, card, error_banner, muted, pal, section_title, status_color};
use eframe::egui::{self, RichText, Ui};
use egui_extras::{Column, TableBuilder};

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Refresh").clicked() {
                app.refresh_history();
            }
            ui.checkbox(&mut app.history.auto_refresh, "Auto refresh");
            ui.label("Limit");
            if ui
                .add(egui::DragValue::new(&mut app.history.limit).range(10..=5000))
                .changed()
            {
                app.refresh_history();
            }
            ui.separator();
            ui.selectable_value(&mut app.history.tab, HistoryTab::Runs, "Runs");
            ui.selectable_value(&mut app.history.tab, HistoryTab::History, "History log");
        });
        if let Some(err) = &app.history.error {
            ui.add_space(4.0);
            error_banner(ui, err);
        }
        ui.add_space(6.0);

        match app.history.tab {
            HistoryTab::Runs => {
                card(ui, |ui| {
                    section_title(ui, "Runs");
                    if app.history.runs.is_empty() {
                        muted(ui, "No runs recorded yet.");
                    } else {
                        let rows = app.history.runs.clone();
                        let selected = app.history.selected_run;
                        let mut clicked: Option<i64> = None;
                        TableBuilder::new(ui)
                            .striped(true)
                            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                            .column(Column::auto().at_least(40.0))
                            .column(Column::auto().at_least(150.0))
                            .column(Column::remainder())
                            .column(Column::auto().at_least(80.0))
                            .column(Column::auto().at_least(80.0))
                            .column(Column::auto().at_least(80.0))
                            .column(Column::auto().at_least(90.0))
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
                                        row.set_selected(selected == Some(r.id));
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
                                            clicked = Some(r.id);
                                        }
                                    });
                                }
                            });
                        if let Some(id) = clicked {
                            app.load_run_detail(id);
                        }
                    }
                });

                if let Some(id) = app.history.selected_run {
                    card(ui, |ui| {
                        section_title(ui, &format!("Run #{id}"));
                        if let Some(run) = app.history.runs.iter().find(|r| r.id == id).cloned() {
                            egui::Grid::new("cf_run_detail").num_columns(2).spacing([18.0, 6.0]).show(ui, |ui| {
                                crate::widgets::kv(ui, "Label", &run.label);
                                crate::widgets::kv(ui, "Status", &run.status);
                                crate::widgets::kv(ui, "Started", &run.started_at);
                                crate::widgets::kv(ui, "Finished", run.finished_at.as_deref().unwrap_or("—"));
                                crate::widgets::kv(ui, "Input lines", &run.input_lines.to_string());
                                crate::widgets::kv(ui, "Output lines", &run.output_lines.to_string());
                                crate::widgets::kv(ui, "Elapsed", &format!("{} ms", run.elapsed_ms));
                            });
                        }
                        if let Some(meta) = &app.history.run_meta {
                            if !meta.trim().is_empty() && meta.trim() != "{}" {
                                ui.add_space(4.0);
                                ui.label(RichText::new("Metadata").size(12.5).strong().color(p.text));
                                crate::widgets::mono_block(ui, meta, 120.0);
                            }
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Credentials for this run: {} (showing {})",
                                    app.history.run_creds_total,
                                    app.history.run_creds.len()
                                ))
                                .size(13.0)
                                .strong()
                                .color(p.text),
                            );
                            if ui.button("Open in credentials view").clicked() {
                                app.creds.run_filter = id.to_string();
                                app.creds.page = 0;
                                app.creds.loaded = false;
                                app.view = crate::state::View::Credentials;
                                app.on_view_changed();
                            }
                            if ui.button("Export CSV").clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name(format!("run_{id}_credentials.csv"))
                                    .save_file()
                                {
                                    match app.store.as_ref() {
                                        Some(store) => match actions::export_credentials_csv(store, Some(id), None, &path) {
                                            Ok(n) => app.notify(
                                                format!("exported {n} row(s) to {}", path.display()),
                                                ToastKind::Success,
                                            ),
                                            Err(e) => app.notify(format!("export failed: {e}"), ToastKind::Error),
                                        },
                                        None => app.notify("store is not available", ToastKind::Error),
                                    }
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Search");
                            let changed = ui
                                .add(
                                    egui::TextEdit::singleline(&mut app.history.run_creds_needle)
                                        .hint_text("login or password")
                                        .desired_width(240.0),
                                )
                                .changed();
                            if changed || ui.button("Apply").clicked() {
                                app.load_run_detail(id);
                            }
                        });
                        ui.add_space(4.0);
                        if app.history.run_creds.is_empty() {
                            muted(ui, "No credentials recorded for this run.");
                        } else {
                            let rows = app.history.run_creds.clone();
                            TableBuilder::new(ui)
                                .striped(true)
                                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                                .column(Column::auto().at_least(50.0))
                                .column(Column::remainder())
                                .column(Column::auto().at_least(120.0))
                                .column(Column::auto().at_least(80.0))
                                .column(Column::auto().at_least(60.0))
                                .header(22.0, |mut header| {
                                    for h in ["ID", "Login", "Password", "Provider", "Strength"] {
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
                                                ui.label(RichText::new(&r.login).size(12.5).color(p.text));
                                            });
                                            row.col(|ui| {
                                                ui.label(RichText::new(&r.password).monospace().size(12.5).color(p.text));
                                            });
                                            row.col(|ui| {
                                                ui.label(RichText::new(&r.provider).size(12.5).color(p.text));
                                            });
                                            row.col(|ui| {
                                                ui.label(RichText::new(r.strength.to_string()).size(12.5).color(p.text));
                                            });
                                        });
                                    }
                                });
                        }
                    });
                }
            }
            HistoryTab::History => {
                card(ui, |ui| {
                    section_title(ui, "History log");
                    if app.history.history.is_empty() {
                        muted(ui, "No history entries yet.");
                    } else {
                        let rows = app.history.history.clone();
                        TableBuilder::new(ui)
                            .striped(true)
                            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                            .column(Column::auto().at_least(50.0))
                            .column(Column::auto().at_least(160.0))
                            .column(Column::remainder())
                            .column(Column::auto().at_least(80.0))
                            .column(Column::auto().at_least(80.0))
                            .column(Column::auto().at_least(90.0))
                            .header(22.0, |mut header| {
                                for h in ["ID", "When", "Label", "Input", "Output", "Elapsed"] {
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
                                                RichText::new(r.at.chars().take(19).collect::<String>())
                                                    .size(12.5)
                                                    .color(p.text),
                                            );
                                        });
                                        row.col(|ui| {
                                            ui.label(RichText::new(&r.label).size(12.5).color(p.text));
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
                                    });
                                }
                            });
                    }
                });
            }
        }
    });
}
