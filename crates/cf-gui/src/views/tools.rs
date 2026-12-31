use crate::actions;
use crate::app::ComboForgeApp;
use crate::state::{lock, ToastKind, ToolsTab};
use crate::widgets::{card, muted, pal, path_edit, primary_button, section_title, PathKind};
use cf_core::ports::{is_reserved, pick_free_port_on, port_is_free_on};
use eframe::egui::{self, RichText, Ui};
use std::path::PathBuf;

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    poll_tool_results(app);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (ToolsTab::Explain, "Explain a line"),
                (ToolsTab::Archive, "Extract archive"),
                (ToolsTab::Ports, "Pick a free port"),
                (ToolsTab::Selftest, "Selftest"),
                (ToolsTab::Bench, "Benchmark"),
            ] {
                ui.selectable_value(&mut app.tools.tab, tab, label);
            }
        });
        ui.add_space(6.0);

        match app.tools.tab {
            ToolsTab::Explain => {
                card(ui, |ui| {
                    section_title(ui, "Explain a line");
                    muted(ui, "Traces one raw line through the parser using the saved pipeline options.");
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut app.tools.explain_line)
                            .hint_text("raw line, e.g. https://site.com/user@mail.com:password")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);
                    if primary_button(ui, "Explain").clicked() {
                        let line = app.tools.explain_line.clone();
                        if line.trim().is_empty() {
                            app.tools.explain_output = "enter a line to trace".to_string();
                        } else {
                            match cf_parse::Parser::new(app.cfg.pipeline.clone()) {
                                Ok(parser) => {
                                    app.tools.explain_output = parser.explain(&line);
                                }
                                Err(e) => {
                                    app.tools.explain_output = format!("parser error: {e}");
                                }
                            }
                        }
                    }
                    if !app.tools.explain_output.is_empty() {
                        ui.add_space(6.0);
                        crate::widgets::mono_block(ui, &app.tools.explain_output, 360.0);
                    }
                });
            }
            ToolsTab::Archive => {
                card(ui, |ui| {
                    section_title(ui, "Extract archive");
                    muted(ui, "Expands zip, tar, gz, bz2, xz, zstd, 7z and rar archives into a folder with the configured depth, entry and byte caps.");
                    ui.add_space(4.0);
                    egui::Grid::new("cf_archive_tool").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                        ui.label("Archive file");
                        path_edit(ui, &mut app.tools.archive_file, PathKind::FileOpen, "dump.zip");
                        ui.end_row();
                        ui.label("Output folder");
                        path_edit(ui, &mut app.tools.archive_out, PathKind::Folder, "expanded");
                        ui.end_row();
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let enabled = !app.tools.archive_running && !app.tools.archive_file.trim().is_empty();
                        if ui.add_enabled(enabled, egui::Button::new("Extract")).clicked() {
                            let file = PathBuf::from(app.tools.archive_file.trim());
                            let out = PathBuf::from(app.tools.archive_out.trim());
                            app.tools.archive_running = true;
                            app.tools.archive_output.clear();
                            let ctx = ui.ctx().clone();
                            actions::spawn_archive(ctx, file, out, app.tools.archive_result.clone());
                        }
                        if app.tools.archive_running {
                            ui.spinner();
                            ui.label(RichText::new("extracting…").size(12.5).color(p.muted));
                        }
                    });
                    if !app.tools.archive_output.is_empty() {
                        ui.add_space(6.0);
                        crate::widgets::mono_block(ui, &app.tools.archive_output, 260.0);
                    }
                });
            }
            ToolsTab::Ports => {
                card(ui, |ui| {
                    section_title(ui, "Pick a free port");
                    muted(ui, "Probes the preferred port and returns the next free non-reserved port in 18000-31999.");
                    ui.add_space(4.0);
                    egui::Grid::new("cf_ports_tool").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                        ui.label("Host");
                        ui.add(egui::TextEdit::singleline(&mut app.tools.port_host).desired_width(180.0));
                        ui.end_row();
                        ui.label("Preferred port");
                        ui.add(egui::TextEdit::singleline(&mut app.tools.port_preferred).desired_width(100.0));
                        ui.end_row();
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Check").clicked() {
                            let host = app.tools.port_host.trim().to_string();
                            match app.tools.port_preferred.trim().parse::<u16>() {
                                Ok(preferred) => match pick_free_port_on(&host, preferred) {
                                    Ok(chosen) => {
                                        app.tools.port_output = format!(
                                            "host: {host}\npreferred: {preferred} (free: {}, reserved: {})\nchosen: {chosen} (free: {}, reserved: {})",
                                            port_is_free_on(&host, preferred),
                                            is_reserved(preferred),
                                            port_is_free_on(&host, chosen),
                                            is_reserved(chosen)
                                        );
                                    }
                                    Err(e) => app.tools.port_output = format!("port probe failed: {e}"),
                                },
                                Err(_) => app.tools.port_output = "preferred port must be a number 0-65535".to_string(),
                            }
                        }
                        if ui.button("Use for API server").clicked() {
                            let host = app.tools.port_host.trim().to_string();
                            if let Ok(preferred) = app.tools.port_preferred.trim().parse::<u16>() {
                                match pick_free_port_on(&host, preferred) {
                                    Ok(chosen) => {
                                        app.cfg.server.host = host;
                                        app.cfg.server.preferred_port = chosen;
                                        app.cfg_dirty = true;
                                        app.notify(
                                            format!("API server will use port {chosen}"),
                                            ToastKind::Info,
                                        );
                                    }
                                    Err(e) => app.notify(format!("port probe failed: {e}"), ToastKind::Error),
                                }
                            }
                        }
                    });
                    if !app.tools.port_output.is_empty() {
                        ui.add_space(6.0);
                        crate::widgets::mono_block(ui, &app.tools.port_output, 160.0);
                    }
                });
            }
            ToolsTab::Selftest => {
                card(ui, |ui| {
                    section_title(ui, "Selftest");
                    muted(ui, "Runs the parser assertions and an in-memory store check (schema, credentials, dedupe, inbox).");
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let enabled = !app.tools.selftest_running;
                        if ui.add_enabled(enabled, egui::Button::new("Run selftest")).clicked() {
                            app.tools.selftest_running = true;
                            app.tools.selftest_output.clear();
                            let ctx = ui.ctx().clone();
                            actions::spawn_selftest(ctx, app.tools.selftest_result.clone());
                        }
                        if app.tools.selftest_running {
                            ui.spinner();
                            ui.label(RichText::new("running…").size(12.5).color(p.muted));
                        }
                    });
                    if !app.tools.selftest_output.is_empty() {
                        ui.add_space(6.0);
                        crate::widgets::mono_block(ui, &app.tools.selftest_output, 260.0);
                    }
                });
            }
            ToolsTab::Bench => {
                card(ui, |ui| {
                    section_title(ui, "Benchmark");
                    muted(ui, "Measures parser throughput over synthetic credential lines using the saved pipeline options.");
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Lines");
                        ui.add(egui::TextEdit::singleline(&mut app.tools.bench_n).desired_width(100.0));
                        let enabled = !app.tools.bench_running;
                        if ui.add_enabled(enabled, egui::Button::new("Run benchmark")).clicked() {
                            match app.tools.bench_n.trim().parse::<usize>() {
                                Ok(n) if n > 0 => {
                                    app.tools.bench_running = true;
                                    app.tools.bench_output.clear();
                                    let ctx = ui.ctx().clone();
                                    actions::spawn_bench(ctx, app.cfg.clone(), n, app.tools.bench_result.clone());
                                }
                                _ => {
                                    app.tools.bench_output = "line count must be a positive integer".to_string();
                                }
                            }
                        }
                        if app.tools.bench_running {
                            ui.spinner();
                            ui.label(RichText::new("running…").size(12.5).color(p.muted));
                        }
                    });
                    if !app.tools.bench_output.is_empty() {
                        ui.add_space(6.0);
                        crate::widgets::mono_block(ui, &app.tools.bench_output, 160.0);
                    }
                });
            }
        }
    });
}

fn poll_tool_results(app: &mut ComboForgeApp) {
    if app.tools.archive_running {
        let taken = lock(&app.tools.archive_result).take();
        if let Some(res) = taken {
            app.tools.archive_running = false;
            match res {
                Ok(text) => {
                    app.tools.archive_output = text;
                    app.notify("archive extracted", ToastKind::Success);
                }
                Err(e) => {
                    app.tools.archive_output = format!("extraction failed: {e}");
                    app.notify(format!("archive failed: {e}"), ToastKind::Error);
                }
            }
        }
    }
    if app.tools.selftest_running {
        let taken = lock(&app.tools.selftest_result).take();
        if let Some(res) = taken {
            app.tools.selftest_running = false;
            match res {
                Ok(text) => {
                    app.tools.selftest_output = text;
                    app.notify("selftest passed", ToastKind::Success);
                }
                Err(e) => {
                    app.tools.selftest_output = format!("selftest failed: {e}");
                    app.notify(format!("selftest failed: {e}"), ToastKind::Error);
                }
            }
        }
    }
    if app.tools.bench_running {
        let taken = lock(&app.tools.bench_result).take();
        if let Some(res) = taken {
            app.tools.bench_running = false;
            match res {
                Ok(text) => {
                    app.tools.bench_output = text;
                }
                Err(e) => {
                    app.tools.bench_output = format!("benchmark failed: {e}");
                    app.notify(format!("benchmark failed: {e}"), ToastKind::Error);
                }
            }
        }
    }
}
