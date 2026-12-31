use crate::actions;
use crate::app::ComboForgeApp;
use crate::widgets::{badge, card, copy_button, danger_button, error_banner, muted, pal, primary_button, section_title};
use eframe::egui::{self, RichText, Ui};
use std::sync::Arc;

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, |ui| {
            section_title(ui, "HTTP API server");
            muted(ui, "Serves /health, /api/status, /api/runs, /api/credentials, /api/run and /api/cancel. Binds the preferred port or the next free non-reserved port.");
            ui.add_space(6.0);
            egui::Grid::new("cf_server_grid").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Host");
                if ui
                    .add(egui::TextEdit::singleline(&mut app.cfg.server.host).desired_width(180.0))
                    .changed()
                {
                    app.cfg_dirty = true;
                }
                ui.end_row();
                ui.label("Preferred port");
                if ui
                    .add(egui::DragValue::new(&mut app.cfg.server.preferred_port).range(1024..=65535))
                    .changed()
                {
                    app.cfg_dirty = true;
                }
                ui.end_row();
                ui.label("Bearer token");
                ui.horizontal(|ui| {
                    let mut on = app.cfg.server.token.is_some();
                    if ui.checkbox(&mut on, "require token").changed() {
                        app.cfg.server.token = if on { Some(String::new()) } else { None };
                        app.cfg_dirty = true;
                    }
                    if let Some(t) = app.cfg.server.token.as_mut() {
                        if ui
                            .add(egui::TextEdit::singleline(t).password(true).desired_width(260.0))
                            .changed()
                        {
                            app.cfg_dirty = true;
                        }
                    }
                });
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if let Some(handle) = &app.api.handle {
                    badge(ui, "listening", p.success);
                    let url = handle.url();
                    ui.label(RichText::new(&url).monospace().size(13.0).color(p.text));
                    if copy_button(ui, &url).clicked() {
                        app.notify("url copied", crate::state::ToastKind::Info);
                    }
                    if ui.button("Open in browser").clicked() {
                        actions::open_url(&format!("{url}/health"));
                    }
                    if danger_button(ui, "Stop server").clicked() {
                        if let Some(mut h) = app.api.handle.take() {
                            h.stop();
                        }
                        app.api.url.clear();
                        app.notify("api server stopped", crate::state::ToastKind::Info);
                    }
                } else if primary_button(ui, "Start server").clicked() {
                    if app.cfg.server.host.trim().is_empty() {
                        app.api.last_error = Some("host is required".to_string());
                    } else {
                        match cf_server::spawn_server(Arc::new(app.cfg.clone())) {
                            Ok(handle) => {
                                app.api.url = handle.url();
                                app.api.last_error = None;
                                app.api.handle = Some(handle);
                                app.notify(format!("api server listening on {}", app.api.url), crate::state::ToastKind::Success);
                            }
                            Err(e) => {
                                app.api.last_error = Some(e.to_string());
                                app.notify(format!("api server failed: {e}"), crate::state::ToastKind::Error);
                            }
                        }
                    }
                }
            });
            if let Some(err) = &app.api.last_error {
                ui.add_space(4.0);
                error_banner(ui, err);
            }
        });

        card(ui, |ui| {
            section_title(ui, "Endpoints");
            egui::Grid::new("cf_server_endpoints").num_columns(3).spacing([18.0, 6.0]).striped(true).show(ui, |ui| {
                for h in ["Method", "Path", "Description"] {
                    ui.label(RichText::new(h).size(12.0).strong().color(p.muted));
                }
                ui.end_row();
                for (method, path, desc) in [
                    ("GET", "/health", "liveness probe with version and bound port (no auth)"),
                    ("GET", "/api/status", "inbox counts, credential totals, run totals and last runs"),
                    ("GET", "/api/runs?limit=20", "recent runs"),
                    ("GET", "/api/runs/{id}", "single run detail"),
                    ("GET", "/api/credentials?limit=100&offset=0&q=needle", "search stored credentials"),
                    ("POST", "/api/run", "start a run from JSON {\"inputs\":[...],\"label\":\"...\",\"output\":\"...\"}"),
                    ("POST", "/api/cancel", "cancel the active run"),
                ] {
                    ui.label(RichText::new(method).monospace().size(12.5).color(p.accent));
                    ui.label(RichText::new(path).monospace().size(12.5).color(p.text));
                    ui.label(RichText::new(desc).size(12.5).color(p.muted));
                    ui.end_row();
                }
            });
        });
    });
}
