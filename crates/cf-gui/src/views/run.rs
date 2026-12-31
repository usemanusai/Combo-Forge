use crate::actions;
use crate::app::{ComboForgeApp, RunTab};
use crate::config_draft::ConfigDraft;
use crate::views::config_form;
use crate::widgets::{card, danger_button, error_banner, info_banner, muted, pal, section_title};
use eframe::egui::{self, RichText, Ui};
use std::path::PathBuf;

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if app.run.running {
            card(ui, |ui| {
                section_title(ui, "Running");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Label: {}", app.run.last_label)).color(p.text));
                    if let Some(started) = app.run.started {
                        ui.label(
                            RichText::new(format!("elapsed {:.1}s", started.elapsed().as_secs_f32()))
                                .size(12.0)
                                .color(p.muted),
                        );
                    }
                });
                let snap = crate::state::lock(&app.run.progress).clone();
                if let Some(snap) = snap {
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
                } else {
                    ui.label(RichText::new("starting…").size(12.0).color(p.muted));
                }
                ui.add_space(4.0);
                if danger_button(ui, "Cancel run").clicked() {
                    app.run.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                    app.notify("cancel requested", crate::state::ToastKind::Info);
                }
            });
        }

        card(ui, |ui| {
            section_title(ui, "Inputs");
            muted(ui, "Files, folders and globs. Drag and drop files onto the window to add them.");
            ui.add_space(4.0);
            if app.run_form.inputs.is_empty() {
                muted(ui, "No inputs yet.");
            } else {
                let mut remove: Option<usize> = None;
                for (i, inp) in app.run_form.inputs.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}.", i + 1)).size(12.0).color(p.muted));
                        ui.label(RichText::new(inp).size(13.0).color(p.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Remove").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                }
                if let Some(i) = remove {
                    app.run_form.inputs.remove(i);
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let entry = ui.add(
                    egui::TextEdit::singleline(&mut app.run_form.input_entry)
                        .hint_text("path, folder or glob (e.g. dumps/*.zip)")
                        .desired_width(360.0),
                );
                let enter = entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Add").clicked() || enter {
                    let v = app.run_form.input_entry.clone();
                    app.run_form.add_input(&v);
                    app.run_form.input_entry.clear();
                }
                if ui.button("Add files").clicked() {
                    if let Some(paths) = rfd::FileDialog::new().pick_files() {
                        for p in paths {
                            app.run_form.add_input(&p.to_string_lossy());
                        }
                    }
                }
                if ui.button("Add folder").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        app.run_form.add_input(&dir.to_string_lossy());
                    }
                }
                if ui.button("Clear").clicked() {
                    app.run_form.inputs.clear();
                }
            });
        });

        card(ui, |ui| {
            section_title(ui, "Options");
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.run_form.resume, "Resume an interrupted run");
                ui.checkbox(
                    &mut app.run_form.draft.cfg.store.record_credentials,
                    "Record credentials in SQLite",
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Reset from saved config").clicked() {
                        app.run_form.draft = ConfigDraft::from_config(&app.cfg);
                        app.run_form.validation_error = None;
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (tab, label) in [
                    (RunTab::Output, "Output"),
                    (RunTab::Parsing, "Parsing"),
                    (RunTab::Filters, "Filters"),
                    (RunTab::Dedupe, "Dedupe"),
                    (RunTab::Limits, "Limits & sampling"),
                    (RunTab::Archives, "Archives"),
                    (RunTab::Performance, "Performance"),
                ] {
                    ui.selectable_value(&mut app.run_form.tab, tab, label);
                }
            });
            ui.separator();
            match app.run_form.tab {
                RunTab::Output => config_form::output_section(ui, &mut app.run_form.draft),
                RunTab::Parsing => config_form::pipeline_parsing(ui, &mut app.run_form.draft),
                RunTab::Filters => config_form::pipeline_filters(ui, &mut app.run_form.draft),
                RunTab::Dedupe => config_form::pipeline_dedupe(ui, &mut app.run_form.draft),
                RunTab::Limits => config_form::pipeline_limits(ui, &mut app.run_form.draft),
                RunTab::Archives => config_form::archive_section(ui, &mut app.run_form.draft),
                RunTab::Performance => config_form::pipeline_performance(ui, &mut app.run_form.draft),
            }
            ui.add_space(8.0);
            if let Some(err) = &app.run_form.validation_error {
                error_banner(ui, err);
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                let run_label = if app.run_form.resume { "Resume run" } else { "Run pipeline" };
                let btn = ui.add_enabled(!app.run.running, egui::Button::new(RichText::new(run_label).strong().color(p.accent_text)).fill(p.accent));
                if btn.clicked() {
                    let ctx = ui.ctx().clone();
                    app.start_run(&ctx);
                }
                if app.run.running {
                    muted(ui, "a run is already in progress");
                }
            });
        });

        if app.run.last_cancelled {
            info_banner(ui, "The last run was cancelled; partial output was kept.");
            ui.add_space(4.0);
        }
        if let Some(err) = &app.run.last_error {
            error_banner(ui, &format!("Last run failed: {err}"));
            ui.add_space(4.0);
        }
        if !app.run.last_report.is_empty() {
            card(ui, |ui| {
                section_title(ui, "Last run report");
                crate::widgets::mono_block(ui, &app.run.last_report, 320.0);
                if !app.run.last_outputs.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Output files").size(13.0).strong().color(p.text));
                    let outputs = app.run.last_outputs.clone();
                    for out in outputs {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(out.to_string_lossy().to_string()).size(12.5).color(p.text));
                            if ui.small_button("Open").clicked() {
                                actions::open_path(&out);
                            }
                            if ui.small_button("Open folder").clicked() {
                                let dir: PathBuf = out.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
                                actions::open_path(&dir);
                            }
                        });
                    }
                }
            });
        }
    });
}
