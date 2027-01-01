use crate::actions;
use crate::app::ComboForgeApp;
use crate::state::ToastKind;
use crate::widgets::{card, danger_button, error_banner, muted, pal, primary_button, section_title};
use eframe::egui::{self, RichText, Ui};
use std::path::{Path, PathBuf};

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, |ui| {
            section_title(ui, "Data Processing");
            muted(
                ui,
                "Pick one or more files of any type, folders or globs (txt, csv, json, zip, rar, 7z, tar, gz, bz2, xz, zst, …), choose an output directory and filename, then start processing. Uses the saved configuration; every advanced option is available in the Run pipeline tab.",
            );
            ui.add_space(10.0);

            egui::Grid::new("cf_quick_grid")
                .num_columns(2)
                .spacing([18.0, 12.0])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new("Select Input Files").min_size(egui::vec2(190.0, 30.0)))
                            .clicked()
                        {
                            if let Some(paths) = rfd::FileDialog::new()
                                .add_filter("All files", &["*"])
                                .add_filter("Text files", &["txt", "csv", "json", "jsonl", "log"])
                                .add_filter(
                                    "Archives",
                                    &["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst"],
                                )
                                .pick_files()
                            {
                                for path in paths {
                                    add_quick_input(app, &path.to_string_lossy());
                                }
                                prefill_output_filename(app);
                            }
                        }
                        if ui
                            .add(egui::Button::new("Select Input Folder").min_size(egui::vec2(170.0, 30.0)))
                            .clicked()
                        {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                add_quick_input(app, &dir.to_string_lossy());
                                prefill_output_filename(app);
                            }
                        }
                    });
                    let input_label = match app.quick.inputs.len() {
                        0 => "No input selected".to_string(),
                        1 => app.quick.inputs[0].clone(),
                        n => format!("{n} inputs selected"),
                    };
                    ui.label(RichText::new(input_label).size(13.0).color(p.text));
                    ui.end_row();

                    if ui
                        .add(egui::Button::new("Select Output Directory").min_size(egui::vec2(190.0, 30.0)))
                        .clicked()
                    {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            app.quick.output_dir = dir.to_string_lossy().to_string();
                        }
                    }
                    let dir_label = if app.quick.output_dir.trim().is_empty() {
                        "No directory selected".to_string()
                    } else {
                        app.quick.output_dir.clone()
                    };
                    ui.label(RichText::new(dir_label).size(13.0).color(p.text));
                    ui.end_row();

                    ui.label(RichText::new("Output Filename:").size(13.5).color(p.text));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.quick.output_filename)
                            .hint_text("cleaned.txt")
                            .desired_width(360.0),
                    );
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let entry = ui.add(
                    egui::TextEdit::singleline(&mut app.quick.input_entry)
                        .hint_text("add a path, folder or glob (e.g. dumps/*.zip)")
                        .desired_width(360.0),
                );
                let enter = entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Add").clicked() || enter {
                    let v = app.quick.input_entry.clone();
                    add_quick_input(app, &v);
                    app.quick.input_entry.clear();
                    prefill_output_filename(app);
                }
                if !app.quick.inputs.is_empty() && ui.button("Clear inputs").clicked() {
                    app.quick.inputs.clear();
                }
                muted(ui, "drag and drop files or folders onto the window to add them");
            });

            if !app.quick.inputs.is_empty() {
                ui.add_space(4.0);
                let mut remove: Option<usize> = None;
                egui::ScrollArea::vertical()
                    .id_salt("cf_quick_inputs")
                    .max_height(110.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, inp) in app.quick.inputs.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{}.", i + 1)).size(12.0).color(p.muted));
                                ui.label(RichText::new(inp).size(12.5).color(p.text));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Remove").clicked() {
                                        remove = Some(i);
                                    }
                                });
                            });
                        }
                    });
                if let Some(i) = remove {
                    app.quick.inputs.remove(i);
                }
            }

            ui.add_space(10.0);
            ui.checkbox(
                &mut app.quick.email_variants,
                "Add common email addresses for bare usernames (username:password)",
            );
            ui.checkbox(
                &mut app.quick.email_variants_all,
                "Add common email addresses for ALL lines (expand existing emails too)",
            );
            muted(
                ui,
                "Domains: gmail.com, outlook.com, hotmail.com, yahoo.com, icloud.com, aol.com, proton.me, protonmail.com, live.com, msn.com, gmx.com, mail.com, zoho.com, yandex.com, fastmail.com, hey.com",
            );

            ui.add_space(12.0);
            let pct = if app.quick.running {
                crate::state::lock(&app.quick.progress)
                    .as_ref()
                    .map(|s| {
                        if s.bytes_total > 0 {
                            (s.bytes_done as f32 / s.bytes_total as f32).clamp(0.0, 1.0)
                        } else if s.files_total > 0 {
                            (s.files_done as f32 / s.files_total as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        }
                    })
                    .unwrap_or(0.0)
            } else if app.quick.last_output.is_some() && app.quick.last_error.is_none() {
                1.0
            } else {
                0.0
            };
            ui.add(
                egui::ProgressBar::new(pct)
                    .fill(p.success)
                    .desired_width(f32::INFINITY)
                    .show_percentage(),
            );
            if app.quick.running {
                if let Some(snap) = crate::state::lock(&app.quick.progress).clone() {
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
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if app.quick.running {
                    let _ = ui.add_enabled(
                        false,
                        egui::Button::new(RichText::new("Processing...").strong()).min_size(egui::vec2(190.0, 32.0)),
                    );
                    if danger_button(ui, "Cancel").clicked() {
                        app.quick.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                        app.notify("cancel requested", ToastKind::Info);
                    }
                } else if primary_button(ui, "Start Processing").clicked() {
                    start_processing(app, ui.ctx());
                }
                let log_label = if app.quick.show_log { "Hide Log" } else { "Show Log" };
                if ui
                    .add(egui::Button::new(log_label).min_size(egui::vec2(120.0, 32.0)))
                    .clicked()
                {
                    app.quick.show_log = !app.quick.show_log;
                }
            });

            if let Some(err) = &app.quick.last_error {
                ui.add_space(8.0);
                error_banner(ui, &format!("Error: {err}"));
            }
            if let Some(out) = &app.quick.last_output {
                ui.add_space(8.0);
                let p = pal(ui);
                egui::Frame::new()
                    .fill(p.success.gamma_multiply(0.12))
                    .stroke(egui::Stroke::new(1.0, p.success.gamma_multiply(0.6)))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "All steps completed successfully! Final file: {}",
                                    out.display()
                                ))
                                .size(13.0)
                                .color(p.text),
                            );
                            if ui.small_button("Open folder").clicked() {
                                let dir = out.parent().map(|d| d.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
                                actions::open_path(&dir);
                            }
                            if ui.small_button("Open file").clicked() {
                                actions::open_path(out);
                            }
                        });
                    });
            }

            if app.quick.show_log {
                ui.add_space(10.0);
                let lines = crate::state::lock(&app.quick.log).clone();
                egui::Frame::new()
                    .fill(p.input_bg)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(260.0)
                            .auto_shrink([false, false])
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                if lines.is_empty() {
                                    muted(ui, "No log output yet.");
                                } else {
                                    for l in &lines {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(l).monospace().size(12.5).color(p.text),
                                            )
                                            .selectable(true)
                                            .wrap_mode(egui::TextWrapMode::Extend),
                                        );
                                    }
                                }
                            });
                    });
            }
        });
    });
}

pub fn add_quick_input(app: &mut ComboForgeApp, value: &str) {
    let v = value.trim().to_string();
    if v.is_empty() {
        return;
    }
    if !app.quick.inputs.iter().any(|x| x == &v) {
        app.quick.inputs.push(v);
    }
}

fn prefill_output_filename(app: &mut ComboForgeApp) {
    if !app.quick.output_filename.trim().is_empty() {
        return;
    }
    if app.quick.inputs.len() == 1 {
        let p = Path::new(&app.quick.inputs[0]);
        if p.is_file() {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("cleaned");
            app.quick.output_filename = format!("{stem}-cleaned.txt");
            return;
        }
    }
    app.quick.output_filename = "cleaned.txt".to_string();
}

fn is_glob(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[')
}

pub fn start_processing(app: &mut ComboForgeApp, ctx: &egui::Context) {
    let inputs: Vec<String> = app
        .quick
        .inputs
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let dir = app.quick.output_dir.trim().to_string();
    let filename = app.quick.output_filename.trim().to_string();
    if inputs.is_empty() || dir.is_empty() || filename.is_empty() {
        app.quick.last_error = None;
        app.notify(
            "Please select at least one input file or folder, an output directory, and specify an output filename",
            ToastKind::Error,
        );
        return;
    }
    for input in &inputs {
        if !is_glob(input) && !Path::new(input).exists() {
            app.notify(format!("input not found: {input}"), ToastKind::Error);
            return;
        }
    }
    if let Err(e) = std::fs::create_dir_all(&dir) {
        app.notify(format!("could not create output directory: {e}"), ToastKind::Error);
        return;
    }
    let output_path = actions::quick_output_path(&dir, &filename);
    for input in &inputs {
        if !is_glob(input) && same_file(Path::new(input), &output_path) {
            app.notify("output file must be different from the input file", ToastKind::Error);
            return;
        }
    }
    let mut cfg = app.cfg.clone();
    cfg.pipeline.email_variants = app.quick.email_variants;
    cfg.pipeline.email_variants_all = app.quick.email_variants_all;
    let store = if cfg.store.record_credentials { app.store.clone() } else { None };
    app.quick.last_error = None;
    app.quick.last_output = None;
    actions::spawn_quick(ctx.clone(), cfg, store, inputs, output_path, &mut app.quick);
    app.notify("processing started", ToastKind::Info);
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}
