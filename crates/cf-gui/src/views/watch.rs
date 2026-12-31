use crate::actions;
use crate::app::ComboForgeApp;
use crate::widgets::{
    badge, card, danger_button, error_banner, muted, pal, path_edit, primary_button, section_title, PathKind,
};
use eframe::egui::{self, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, |ui| {
            section_title(ui, "Watcher");
            muted(ui, "Polls the input folder and cleans every new or changed file into the output folder using the saved configuration.");
            ui.add_space(6.0);
            egui::Grid::new("cf_watch_grid").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Input folder");
                path_edit(ui, &mut app.watch.in_dir, PathKind::Folder, "watch_in");
                ui.end_row();
                ui.label("Output folder");
                path_edit(ui, &mut app.watch.out_dir, PathKind::Folder, "watch_out");
                ui.end_row();
                ui.label("Interval (seconds)");
                ui.add(egui::TextEdit::singleline(&mut app.watch.interval).desired_width(100.0));
                ui.end_row();
                ui.label("Max rounds (0 = run until stopped)");
                ui.add(egui::TextEdit::singleline(&mut app.watch.max_rounds).desired_width(100.0));
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if app.watch.running {
                    badge(ui, "running", p.accent);
                    if danger_button(ui, "Stop watcher").clicked() {
                        app.watch.stop.store(true, Ordering::SeqCst);
                        app.notify("stopping watcher…", crate::state::ToastKind::Info);
                    }
                } else if primary_button(ui, "Start watcher").clicked() {
                    let in_dir = app.watch.in_dir.trim().to_string();
                    let out_dir = app.watch.out_dir.trim().to_string();
                    if in_dir.is_empty() || out_dir.is_empty() {
                        app.notify("input and output folders are required", crate::state::ToastKind::Error);
                    } else {
                        let interval = app.watch.interval.trim().parse::<u64>().unwrap_or(0);
                        let max_rounds = app.watch.max_rounds.trim().parse::<u64>().unwrap_or(0);
                        if interval == 0 {
                            app.notify("interval must be at least 1 second", crate::state::ToastKind::Error);
                        } else {
                            let cfg = app.cfg.clone();
                            let store = if cfg.store.record_credentials { app.store.clone() } else { None };
                            let ctx = ui.ctx().clone();
                            actions::spawn_watch(
                                ctx,
                                cfg,
                                store,
                                PathBuf::from(&in_dir),
                                PathBuf::from(&out_dir),
                                interval,
                                max_rounds,
                                &mut app.watch,
                            );
                            app.notify("watcher started", crate::state::ToastKind::Info);
                        }
                    }
                }
                ui.label(
                    RichText::new(format!(
                        "{} file(s) processed",
                        app.watch.handled.load(Ordering::SeqCst)
                    ))
                    .size(12.5)
                    .color(p.muted),
                );
            });
            if let Some(err) = crate::state::lock(&app.watch.last_error).clone() {
                ui.add_space(4.0);
                error_banner(ui, &err);
            }
        });

        card(ui, |ui| {
            section_title(ui, "Processed files");
            let events = crate::state::lock(&app.watch.events).clone();
            if events.is_empty() {
                muted(ui, "No files processed yet.");
            } else {
                TableBuilder::new(ui)
                    .striped(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(Column::auto().at_least(160.0))
                    .column(Column::remainder())
                    .column(Column::auto().at_least(70.0))
                    .column(Column::auto().at_least(80.0))
                    .column(Column::auto().at_least(120.0))
                    .header(22.0, |mut header| {
                        for h in ["File", "Output", "Lines", "Elapsed", "Status"] {
                            header.col(|ui| {
                                ui.label(RichText::new(h).size(12.0).strong().color(p.muted));
                            });
                        }
                    })
                    .body(|mut body| {
                        for ev in events.iter().rev() {
                            body.row(22.0, |mut row| {
                                row.col(|ui| {
                                    ui.label(RichText::new(&ev.file).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&ev.output).size(12.0).color(p.muted));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(ev.lines.to_string()).size(12.5).color(p.text));
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(format!("{} ms", ev.elapsed_ms)).size(12.5).color(p.text));
                                });
                                row.col(|ui| match &ev.error {
                                    Some(e) => badge(ui, &format!("failed: {e}"), p.error),
                                    None => badge(ui, "done", p.success),
                                });
                            });
                        }
                    });
            }
        });
    });
}
