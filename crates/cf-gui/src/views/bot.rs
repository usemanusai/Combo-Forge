use crate::actions;
use crate::app::ComboForgeApp;
use crate::config_draft::parse_chat_ids;
use crate::widgets::{badge, card, danger_button, error_banner, muted, pal, primary_button, section_title};
use cf_core::model::TgMode;
use eframe::egui::{self, RichText, Ui};
use std::sync::atomic::Ordering;

pub fn render(app: &mut ComboForgeApp, ui: &mut Ui) {
    let p = pal(ui);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, |ui| {
            section_title(ui, "Telegram bot");
            muted(ui, "Receives documents and pasted text, spools them, runs the pipeline and replies with stats.");
            ui.add_space(6.0);
            egui::Grid::new("cf_bot_grid").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Bot token");
                ui.add(
                    egui::TextEdit::singleline(&mut app.bot.token)
                        .password(true)
                        .hint_text("123456:ABC… (or set telegram.token in settings)")
                        .desired_width(360.0),
                );
                ui.end_row();
                ui.label("Mode");
                egui::ComboBox::from_id_salt("cf_bot_mode")
                    .selected_text(app.bot.mode.as_str())
                    .show_ui(ui, |ui| {
                        for m in [TgMode::Live, TgMode::Interval, TgMode::Both] {
                            ui.selectable_value(&mut app.bot.mode, m, m.as_str());
                        }
                    });
                ui.end_row();
                ui.label("Interval (seconds)");
                ui.add(egui::TextEdit::singleline(&mut app.bot.interval).desired_width(100.0));
                ui.end_row();
                ui.label("Spool dir");
                ui.add(egui::TextEdit::singleline(&mut app.bot.spool).desired_width(360.0));
                ui.end_row();
                ui.label("Allowed chat ids");
                ui.add(
                    egui::TextEdit::singleline(&mut app.bot.allowed_chats)
                        .hint_text("111, -100222 (empty = all chats)")
                        .desired_width(360.0),
                );
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if app.bot.running {
                    badge(ui, "running", p.accent);
                    if danger_button(ui, "Stop bot").clicked() {
                        app.bot.stop.store(true, Ordering::SeqCst);
                        app.notify("stopping telegram bot…", crate::state::ToastKind::Info);
                    }
                } else if primary_button(ui, "Start bot").clicked() {
                    let mut cfg = app.cfg.clone();
                    let token = app.bot.token.trim().to_string();
                    if !token.is_empty() {
                        cfg.telegram.token = Some(token);
                    }
                    if cfg.telegram.token.as_deref().unwrap_or("").trim().is_empty() {
                        app.notify(
                            "telegram token is required (field above or telegram.token in settings)",
                            crate::state::ToastKind::Error,
                        );
                    } else {
                        match app.bot.interval.trim().parse::<u64>() {
                            Ok(n) if (5..=86_400).contains(&n) => {
                                cfg.telegram.interval_secs = n;
                                match parse_chat_ids(&app.bot.allowed_chats) {
                                    Ok(ids) => {
                                        cfg.telegram.allowed_chat_ids = ids;
                                        cfg.telegram.mode = app.bot.mode;
                                        if !app.bot.spool.trim().is_empty() {
                                            cfg.telegram.spool_dir = std::path::PathBuf::from(app.bot.spool.trim());
                                        }
                                        let ctx = ui.ctx().clone();
                                        actions::spawn_bot(ctx, cfg, &mut app.bot);
                                        app.notify("telegram bot starting", crate::state::ToastKind::Info);
                                    }
                                    Err(e) => app.notify(e, crate::state::ToastKind::Error),
                                }
                            }
                            _ => app.notify(
                                "interval must be between 5 and 86400 seconds",
                                crate::state::ToastKind::Error,
                            ),
                        }
                    }
                }
                ui.label(
                    RichText::new(format!("mode: {}", app.bot.mode.as_str()))
                        .size(12.5)
                        .color(p.muted),
                );
            });
            if let Some(err) = crate::state::lock(&app.bot.last_error).clone() {
                ui.add_space(4.0);
                error_banner(ui, &err);
            }
        });

        card(ui, |ui| {
            section_title(ui, "Chat commands");
            egui::Grid::new("cf_bot_commands").num_columns(2).spacing([18.0, 6.0]).show(ui, |ui| {
                for (cmd, desc) in [
                    ("/status", "inbox counts, stored credentials, run totals and current mode"),
                    ("/stats", "recent runs with input/output line counts and elapsed time"),
                    ("/interval <secs>", "change the polling cadence at runtime (5..86400)"),
                    ("/mode <live|interval|both>", "switch between live processing and interval sweeps"),
                    ("/run", "process pending items now and retry cancelled items"),
                    ("/cancel", "stop the active run after the current batch"),
                    ("/ping", "connectivity check"),
                ] {
                    ui.label(RichText::new(cmd).monospace().size(12.5).color(p.text));
                    ui.label(RichText::new(desc).size(12.5).color(p.muted));
                    ui.end_row();
                }
            });
        });
    });
}
