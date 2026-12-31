use crate::actions;
use crate::app::ComboForgeApp;
use crate::state::ToastKind;
use crate::widgets::{badge, card, error_banner, muted, pal, section_title, stat_tile, status_color};
use eframe::egui::{self, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use std::path::Path;

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    if !app.inbox.loaded {
        app.refresh_inbox();
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            stat_tile(ui, "Pending", &app.inbox.pending.to_string(), None, if app.inbox.pending > 0 { Some(p.warn) } else { None });
            stat_tile(ui, "Done", &app.inbox.done.to_string(), None, Some(p.success));
            stat_tile(ui, "Failed", &app.inbox.failed.to_string(), None, if app.inbox.failed > 0 { Some(p.error) } else { None });
        });
        ui.add_space(6.0);

        card(ui, |ui| {
            section_title(ui, "Inbox controls");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Refresh").clicked() {
                    app.refresh_inbox();
                }
                ui.label("Limit");
                if ui.add(egui::DragValue::new(&mut app.inbox.limit).range(10..=5000)).changed() {
                    app.refresh_inbox();
                }
                if ui.button("Requeue cancelled").clicked() {
                    match app.store.as_ref().map(|s| s.inbox_requeue_cancelled()) {
                        Some(Ok(n)) => {
                            app.notify(format!("requeued {n} cancelled item(s)"), ToastKind::Success);
                            app.refresh_inbox();
                        }
                        Some(Err(e)) => app.notify(format!("requeue failed: {e}"), ToastKind::Error),
                        None => app.notify("store is not available", ToastKind::Error),
                    }
                }
                if ui.button("Requeue failed").clicked() {
                    let failed_ids: Vec<i64> = app
                        .inbox
                        .items
                        .iter()
                        .filter(|it| it.status == "failed")
                        .map(|it| it.id)
                        .collect();
                    let mut ok = 0usize;
                    if let Some(store) = app.store.as_ref() {
                        for id in &failed_ids {
                            if store.inbox_requeue_any(*id).is_ok() {
                                ok += 1;
                            }
                        }
                    }
                    app.notify(format!("requeued {ok} failed item(s)"), ToastKind::Success);
                    app.refresh_inbox();
                }
            });
            if let Some(err) = &app.inbox.error {
                ui.add_space(4.0);
                error_banner(ui, err);
            }
        });

        card(ui, |ui| {
            section_title(ui, "Inbox items");
            if app.inbox.items.is_empty() {
                muted(ui, "No Telegram inbox items recorded yet.");
            } else {
                let items = app.inbox.items.clone();
                let mut requeue: Option<i64> = None;
                let mut open_dir: Option<String> = None;
                TableBuilder::new(ui)
                    .striped(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(Column::auto().at_least(40.0))
                    .column(Column::auto().at_least(70.0))
                    .column(Column::auto().at_least(140.0))
                    .column(Column::auto().at_least(70.0))
                    .column(Column::auto().at_least(90.0))
                    .column(Column::auto().at_least(60.0))
                    .column(Column::auto().at_least(90.0))
                    .column(Column::remainder())
                    .header(22.0, |mut header| {
                        for h in ["ID", "Chat", "File", "Size", "Status", "Tries", "SHA-256", "Actions"] {
                            header.col(|ui| {
                                ui.label(RichText::new(h).size(12.0).strong().color(p.muted));
                            });
                        }
                    })
                    .body(|mut body| {
                        for it in &items {
                            body.row(22.0, |mut row| {
                                row.col(|ui| {
                                    ui.label(RichText::new(it.id.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(it.chat_id.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&it.file_name).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(cf_core::util::human_bytes(it.size_bytes.max(0) as u64))
                                            .size(12.5)
                                            .color(p.text),
                                    );
                                });
                                row.col(|ui| {
                                    badge(ui, &it.status, status_color(&it.status));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(it.attempts.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(it.sha256.chars().take(12).collect::<String>())
                                            .monospace()
                                            .size(12.0)
                                            .color(p.muted),
                                    );
                                });
                                row.col(|ui| {
                                    ui.horizontal(|ui| {
                                        if it.status != "pending" && it.status != "processing" {
                                            if ui.small_button("Requeue").clicked() {
                                                requeue = Some(it.id);
                                            }
                                        }
                                        if ui.small_button("Folder").clicked() {
                                            open_dir = Some(it.local_path.clone());
                                        }
                                    });
                                });
                            });
                        }
                    });
                if let Some(id) = requeue {
                    if let Some(store) = app.store.as_ref() {
                        match store.inbox_requeue_any(id) {
                            Ok(()) => {
                                app.notify(format!("requeued inbox item #{id}"), ToastKind::Success);
                                app.refresh_inbox();
                            }
                            Err(e) => app.notify(format!("requeue failed: {e}"), ToastKind::Error),
                        }
                    }
                }
                if let Some(path) = open_dir {
                    let p = Path::new(&path);
                    let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_else(|| p.to_path_buf());
                    actions::open_path(&dir);
                }
            }
        });
    });
}
