use crate::actions;
use crate::app::ComboForgeApp;
use crate::state::ToastKind;
use crate::widgets::{card, error_banner, muted, pal, section_title};
use eframe::egui::{self, RichText, Ui};
use egui_extras::{Column, TableBuilder};

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    if !app.creds.loaded {
        app.refresh_creds();
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, |ui| {
            section_title(ui, "Search and filter");
            ui.horizontal_wrapped(|ui| {
                ui.label("Search");
                let needle_changed = ui
                    .add(
                        egui::TextEdit::singleline(&mut app.creds.needle)
                            .hint_text("login or password")
                            .desired_width(220.0),
                    )
                    .changed();
                ui.label("Run id");
                let run_changed = ui
                    .add(
                        egui::TextEdit::singleline(&mut app.creds.run_filter)
                            .hint_text("all runs")
                            .desired_width(90.0),
                    )
                    .changed();
                if needle_changed || run_changed {
                    app.creds.page = 0;
                    app.refresh_creds();
                }
                if ui.button("Refresh").clicked() {
                    app.refresh_creds();
                }
                ui.checkbox(&mut app.creds.mask_passwords, "Mask passwords");
                ui.label("Page size");
                let mut size = app.creds.page_size;
                egui::ComboBox::from_id_salt("cf_creds_page_size")
                    .selected_text(size.to_string())
                    .width(70.0)
                    .show_ui(ui, |ui| {
                        for s in [50usize, 100, 200, 500] {
                            ui.selectable_value(&mut size, s, s.to_string());
                        }
                    });
                if size != app.creds.page_size {
                    app.creds.page_size = size;
                    app.creds.page = 0;
                    app.refresh_creds();
                }
                if ui.button("Export CSV").clicked() {
                    if let Some(path) = rfd::FileDialog::new().set_file_name("credentials.csv").save_file() {
                        let run_id = app.creds.run_filter.trim().parse::<i64>().ok();
                        let needle = app.creds.needle.trim().to_string();
                        let needle_opt = if needle.is_empty() { None } else { Some(needle.as_str()) };
                        match app.store.as_ref() {
                            Some(store) => match actions::export_credentials_csv(store, run_id, needle_opt, &path) {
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
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let pages = ((app.creds.total as usize) + app.creds.page_size.max(1) - 1) / app.creds.page_size.max(1);
                let page = app.creds.page;
                if ui.add_enabled(page > 0, egui::Button::new("Previous")).clicked() {
                    app.creds.page = page.saturating_sub(1);
                    app.refresh_creds();
                }
                ui.label(
                    RichText::new(format!(
                        "page {} / {} — {} matching credential(s)",
                        page + 1,
                        pages.max(1),
                        app.creds.total
                    ))
                    .size(12.5)
                    .color(p.muted),
                );
                if ui.add_enabled(page + 1 < pages, egui::Button::new("Next")).clicked() {
                    app.creds.page = page + 1;
                    app.refresh_creds();
                }
            });
            if let Some(err) = &app.creds.error {
                ui.add_space(4.0);
                error_banner(ui, err);
            }
        });

        card(ui, |ui| {
            section_title(ui, "Credentials");
            if app.creds.rows.is_empty() {
                muted(ui, "No credentials match the current filter.");
            } else {
                let rows = app.creds.rows.clone();
                let mask = app.creds.mask_passwords;
                let mut copy_value: Option<String> = None;
                TableBuilder::new(ui)
                    .striped(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(Column::auto().at_least(50.0))
                    .column(Column::auto().at_least(50.0))
                    .column(Column::remainder())
                    .column(Column::auto().at_least(140.0))
                    .column(Column::auto().at_least(120.0))
                    .column(Column::auto().at_least(60.0))
                    .column(Column::auto().at_least(60.0))
                    .header(22.0, |mut header| {
                        for h in ["ID", "Run", "Login", "Password", "Provider", "Strength", "Copy"] {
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
                                    ui.label(RichText::new(r.run_id.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&r.login).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    let shown = if mask { "••••••••".to_string() } else { r.password.clone() };
                                    ui.label(RichText::new(shown).monospace().size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&r.provider).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(r.strength.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    if ui.small_button("Copy").clicked() {
                                        copy_value = Some(format!("{}:{}", r.login, r.password));
                                    }
                                });
                            });
                        }
                    });
                if let Some(v) = copy_value {
                    ui.ctx().copy_text(v);
                    app.notify("credential copied", ToastKind::Info);
                }
            }
        });
    });
}
