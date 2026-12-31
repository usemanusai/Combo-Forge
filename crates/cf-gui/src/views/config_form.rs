use crate::config_draft::ConfigDraft;
use crate::widgets::{opt_path, opt_string, opt_u32, opt_u64, opt_usize};
use cf_core::model::{DedupeBackend, DedupeMode, DuplicatePolicy, SortMode, TgMode};
use eframe::egui::{self, Ui};

fn grid(id: &str) -> egui::Grid {
    egui::Grid::new(id).num_columns(2).spacing([18.0, 8.0]).striped(true)
}

pub fn pipeline_parsing(ui: &mut Ui, d: &mut ConfigDraft) {
    let p = &mut d.cfg.pipeline;
    grid("cf_parsing").show(ui, |ui| {
        ui.checkbox(
            &mut p.email_variants,
            "Add common email addresses for bare usernames (username:password)",
        );
        ui.end_row();
        ui.checkbox(
            &mut p.email_variants_all,
            "Add common email addresses for ALL lines (expand existing emails too)",
        );
        ui.end_row();
        ui.label("");
        ui.label(
            egui::RichText::new(
                "Domains: gmail.com, outlook.com, hotmail.com, yahoo.com, icloud.com, aol.com, proton.me, protonmail.com, live.com, msn.com, gmx.com, mail.com, zoho.com, yandex.com, fastmail.com, hey.com",
            )
            .size(11.5)
            .color(crate::widgets::pal(ui).muted),
        );
        ui.end_row();
        ui.checkbox(&mut p.filter_noise, "Filter noise keywords");
        ui.end_row();
        ui.label("Noise keywords");
        ui.add(egui::TextEdit::singleline(&mut d.noise_keywords).desired_width(360.0));
        ui.end_row();
        ui.checkbox(&mut p.strip_url_prefix, "Strip URL / www / user:pass@host prefixes");
        ui.end_row();
        ui.label("Delimiter");
        ui.add(egui::TextEdit::singleline(&mut p.delimiter).hint_text("auto").desired_width(120.0));
        ui.end_row();
        ui.checkbox(&mut p.allow_space_pairs, "Allow space-separated pairs");
        ui.end_row();
        ui.label("Block domains");
        ui.add(egui::TextEdit::singleline(&mut d.filter_domains).hint_text("example.com, bad.org").desired_width(360.0));
        ui.end_row();
        ui.label("Allow domains");
        ui.add(egui::TextEdit::singleline(&mut d.allow_domains).hint_text("only these domains").desired_width(360.0));
        ui.end_row();
        ui.label("Allow source hosts");
        ui.add(egui::TextEdit::singleline(&mut d.allow_source).desired_width(360.0));
        ui.end_row();
        ui.label("Block source hosts");
        ui.add(egui::TextEdit::singleline(&mut d.block_source).desired_width(360.0));
        ui.end_row();
    });
}

pub fn pipeline_filters(ui: &mut Ui, d: &mut ConfigDraft) {
    let p = &mut d.cfg.pipeline;
    grid("cf_filters").show(ui, |ui| {
        opt_usize(ui, "Min line length", &mut p.min_len, 1_000_000);
        opt_usize(ui, "Max line length", &mut p.max_len, 1_000_000);
        ui.label("Min password length");
        ui.add(egui::DragValue::new(&mut p.min_pw_len).range(0..=4096));
        ui.end_row();
        opt_usize(ui, "Max password length", &mut p.max_pw_len, 4096);
        ui.checkbox(&mut p.require_digit, "Require digit in password");
        ui.end_row();
        ui.checkbox(&mut p.require_upper, "Require uppercase letter in password");
        ui.end_row();
        ui.checkbox(&mut p.require_symbol, "Require symbol in password");
        ui.end_row();
        opt_u32(ui, "Min strength (0-100)", &mut p.min_strength, 100);
        opt_u32(ui, "Max strength (0-100)", &mut p.max_strength, 100);
        opt_string(ui, "Include regex", &mut p.include_re, "line must match");
        opt_string(ui, "Exclude regex", &mut p.exclude_re, "line must not match");
        opt_string(ui, "Custom regex", &mut p.custom_regex, "capture login/password");
        ui.end_row();
    });
}

pub fn pipeline_dedupe(ui: &mut Ui, d: &mut ConfigDraft) {
    let p = &mut d.cfg.pipeline;
    grid("cf_dedupe").show(ui, |ui| {
        ui.checkbox(&mut p.deduplicate, "Remove duplicates");
        ui.end_row();
        ui.label("Dedupe mode");
        egui::ComboBox::from_id_salt("cf_dedupe_mode")
            .selected_text(p.dedupe_mode.as_str())
            .show_ui(ui, |ui| {
                for m in [DedupeMode::Exact, DedupeMode::Ci, DedupeMode::Login, DedupeMode::LoginCi, DedupeMode::Fold] {
                    ui.selectable_value(&mut p.dedupe_mode, m, m.as_str());
                }
            });
        ui.end_row();
        ui.label("Dedupe backend");
        egui::ComboBox::from_id_salt("cf_dedupe_backend")
            .selected_text(match p.dedupe_backend {
                DedupeBackend::Memory => "memory",
                DedupeBackend::Sqlite => "sqlite",
                DedupeBackend::Bloom => "bloom",
            })
            .show_ui(ui, |ui| {
                for b in [DedupeBackend::Memory, DedupeBackend::Sqlite, DedupeBackend::Bloom] {
                    let label = match b {
                        DedupeBackend::Memory => "memory",
                        DedupeBackend::Sqlite => "sqlite",
                        DedupeBackend::Bloom => "bloom",
                    };
                    ui.selectable_value(&mut p.dedupe_backend, b, label);
                }
            });
        ui.end_row();
        ui.label("Duplicate policy");
        egui::ComboBox::from_id_salt("cf_dup_policy")
            .selected_text(match p.duplicate_policy {
                DuplicatePolicy::First => "first (keep first occurrence)",
                DuplicatePolicy::Last => "last (keep last occurrence)",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut p.duplicate_policy, DuplicatePolicy::First, "first (keep first occurrence)");
                ui.selectable_value(&mut p.duplicate_policy, DuplicatePolicy::Last, "last (keep last occurrence)");
            });
        ui.end_row();
        ui.label("Bloom expected entries");
        ui.add(egui::DragValue::new(&mut p.bloom_expected).range(1..=1_000_000_000u64).speed(1000));
        ui.end_row();
        ui.label("Bloom bits per entry");
        ui.add(egui::DragValue::new(&mut p.bloom_bits_per_entry).range(1..=64));
        ui.end_row();
    });
}

pub fn pipeline_limits(ui: &mut Ui, d: &mut ConfigDraft) {
    let p = &mut d.cfg.pipeline;
    grid("cf_limits").show(ui, |ui| {
        ui.label("Sort");
        egui::ComboBox::from_id_salt("cf_sort")
            .selected_text(p.sort.as_str())
            .show_ui(ui, |ui| {
                for s in [
                    SortMode::Keep,
                    SortMode::LengthAsc,
                    SortMode::LengthDesc,
                    SortMode::Alpha,
                    SortMode::Provider,
                    SortMode::StrengthAsc,
                    SortMode::StrengthDesc,
                    SortMode::Shuffle,
                ] {
                    ui.selectable_value(&mut p.sort, s, s.as_str());
                }
            });
        ui.end_row();
        opt_usize(ui, "Output limit", &mut p.limit, 1_000_000_000);
        opt_usize(ui, "Sample size", &mut p.sample, 1_000_000_000);
        ui.label("Sample seed");
        ui.add(egui::DragValue::new(&mut p.seed).range(0..=u64::MAX).speed(1));
        ui.end_row();
    });
}

pub fn pipeline_performance(ui: &mut Ui, d: &mut ConfigDraft) {
    let p = &mut d.cfg.pipeline;
    grid("cf_perf").show(ui, |ui| {
        ui.label("Workers");
        ui.add(egui::DragValue::new(&mut p.workers).range(1..=32));
        ui.end_row();
        ui.label("Queue depth");
        ui.add(egui::DragValue::new(&mut p.queue_depth).range(1..=4096));
        ui.end_row();
        ui.label("Batch lines");
        ui.add(egui::DragValue::new(&mut p.batch_lines).range(1..=1_000_000));
        ui.end_row();
        ui.label("Sort chunk lines");
        ui.add(egui::DragValue::new(&mut p.sort_chunk_lines).range(1..=100_000_000));
        ui.end_row();
        ui.label("Checkpoint every N files");
        ui.add(egui::DragValue::new(&mut p.checkpoint_every_files).range(1..=1_000_000u64));
        ui.end_row();
    });
}

pub fn output_section(ui: &mut Ui, d: &mut ConfigDraft) {
    let o = &mut d.cfg.output;
    grid("cf_output").show(ui, |ui| {
        ui.label("Output path");
        ui.horizontal(|ui| {
            let mut s = o.path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            if ui.add(egui::TextEdit::singleline(&mut s).hint_text("cleaned.txt (empty = stdout)").desired_width(300.0)).changed() {
                o.path = if s.trim().is_empty() { None } else { Some(std::path::PathBuf::from(s)) };
            }
            if ui.button("Browse").clicked() {
                if let Some(p) = rfd::FileDialog::new().save_file() {
                    o.path = Some(p);
                }
            }
        });
        ui.end_row();
        ui.label("Format");
        egui::ComboBox::from_id_salt("cf_out_format")
            .selected_text(o.format.clone().unwrap_or_else(|| "auto (from extension)".to_string()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut o.format, None, "auto (from extension)");
                for f in ["txt", "csv", "json", "jsonl", "sqlite", "html"] {
                    ui.selectable_value(&mut o.format, Some(f.to_string()), f);
                }
            });
        ui.end_row();
        opt_usize(ui, "Shard every N lines", &mut o.chunk_lines, 100_000_000);
        opt_path(ui, "Report path", &mut o.report_path, false);
        ui.label("HTML preview lines");
        ui.add(egui::DragValue::new(&mut o.html_preview_lines).range(0..=100_000));
        ui.end_row();
        ui.checkbox(&mut o.write_checkpoint, "Write checkpoint file next to output");
        ui.end_row();
        ui.label("SQLite table");
        ui.add(egui::TextEdit::singleline(&mut o.sqlite_table).desired_width(200.0));
        ui.end_row();
    });
}

pub fn archive_section(ui: &mut Ui, d: &mut ConfigDraft) {
    let a = &mut d.cfg.archive;
    grid("cf_archive").show(ui, |ui| {
        ui.checkbox(&mut a.auto_extract, "Auto-extract archives");
        ui.end_row();
        ui.label("Max recursion depth");
        ui.add(egui::DragValue::new(&mut a.max_depth).range(1..=64));
        ui.end_row();
        ui.label("Max entries");
        ui.add(egui::DragValue::new(&mut a.max_entries).range(1..=1_000_000_000u64).speed(1000));
        ui.end_row();
        ui.label("Max expanded bytes");
        ui.add(egui::DragValue::new(&mut a.max_expanded_bytes).range(1..=u64::MAX).speed(1_000_000));
        ui.end_row();
        ui.label("Max single file bytes");
        ui.add(egui::DragValue::new(&mut a.max_single_file_bytes).range(1..=u64::MAX).speed(1_000_000));
        ui.end_row();
        opt_path(ui, "Temp dir", &mut a.temp_dir, true);
        ui.checkbox(&mut a.keep_extracted, "Keep extracted files");
        ui.end_row();
        ui.label("External tool timeout (s)");
        ui.add(egui::DragValue::new(&mut a.external_timeout_secs).range(1..=86_400u64));
        ui.end_row();
        ui.checkbox(&mut a.skip_binary, "Skip binary files");
        ui.end_row();
        ui.label("Include globs");
        ui.add(egui::TextEdit::multiline(&mut d.include_globs).desired_rows(2).desired_width(360.0));
        ui.end_row();
        ui.label("Exclude globs");
        ui.add(egui::TextEdit::multiline(&mut d.exclude_globs).desired_rows(2).desired_width(360.0));
        ui.end_row();
    });
}

pub fn store_section(ui: &mut Ui, d: &mut ConfigDraft) {
    let s = &mut d.cfg.store;
    grid("cf_store").show(ui, |ui| {
        ui.label("Store path");
        ui.horizontal(|ui| {
            let mut text = s.path.to_string_lossy().to_string();
            if ui.add(egui::TextEdit::singleline(&mut text).desired_width(300.0)).changed() {
                s.path = std::path::PathBuf::from(text);
            }
            if ui.button("Browse").clicked() {
                if let Some(p) = rfd::FileDialog::new().save_file() {
                    s.path = p;
                }
            }
        });
        ui.end_row();
        ui.checkbox(&mut s.record_credentials, "Record credentials in SQLite");
        ui.end_row();
        ui.label("History limit");
        ui.add(egui::DragValue::new(&mut s.history_limit).range(1..=100_000));
        ui.end_row();
    });
}

pub fn server_section(ui: &mut Ui, d: &mut ConfigDraft) {
    let s = &mut d.cfg.server;
    grid("cf_server").show(ui, |ui| {
        ui.label("Host");
        ui.add(egui::TextEdit::singleline(&mut s.host).desired_width(180.0));
        ui.end_row();
        ui.label("Preferred port");
        ui.add(egui::DragValue::new(&mut s.preferred_port).range(1024..=65535));
        ui.end_row();
        ui.label("Bearer token");
        ui.horizontal(|ui| {
            let mut on = s.token.is_some();
            if ui.checkbox(&mut on, "require token").changed() {
                s.token = if on { Some(String::new()) } else { None };
            }
            if let Some(t) = s.token.as_mut() {
                ui.add(egui::TextEdit::singleline(t).password(true).desired_width(240.0));
            }
        });
        ui.end_row();
    });
}

pub fn telegram_section(ui: &mut Ui, d: &mut ConfigDraft) {
    let t = &mut d.cfg.telegram;
    grid("cf_telegram").show(ui, |ui| {
        ui.label("Bot token");
        ui.horizontal(|ui| {
            let mut on = t.token.is_some();
            if ui.checkbox(&mut on, "set").changed() {
                t.token = if on { Some(String::new()) } else { None };
            }
            if let Some(tok) = t.token.as_mut() {
                ui.add(egui::TextEdit::singleline(tok).password(true).desired_width(280.0));
            }
        });
        ui.end_row();
        ui.label("Allowed chat ids");
        ui.add(egui::TextEdit::singleline(&mut d.allowed_chats).hint_text("111, -100222 (empty = all)").desired_width(280.0));
        ui.end_row();
        ui.label("Spool dir");
        ui.horizontal(|ui| {
            let mut text = t.spool_dir.to_string_lossy().to_string();
            if ui.add(egui::TextEdit::singleline(&mut text).desired_width(280.0)).changed() {
                t.spool_dir = std::path::PathBuf::from(text);
            }
            if ui.button("Browse").clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    t.spool_dir = p;
                }
            }
        });
        ui.end_row();
        ui.label("Interval (s)");
        ui.add(egui::DragValue::new(&mut t.interval_secs).range(5..=86_400u64));
        ui.end_row();
        ui.label("Mode");
        egui::ComboBox::from_id_salt("cf_tg_mode")
            .selected_text(t.mode.as_str())
            .show_ui(ui, |ui| {
                for m in [TgMode::Live, TgMode::Interval, TgMode::Both] {
                    ui.selectable_value(&mut t.mode, m, m.as_str());
                }
            });
        ui.end_row();
        ui.label("Max file bytes");
        ui.add(egui::DragValue::new(&mut t.max_file_bytes).range(1..=u64::MAX).speed(1_000_000));
        ui.end_row();
        ui.checkbox(&mut t.reply_on_finish, "Reply with stats when a file finishes");
        ui.end_row();
        ui.checkbox(&mut t.process_text_messages, "Process pasted text messages");
        ui.end_row();
    });
}

pub fn logging_section(ui: &mut Ui, d: &mut ConfigDraft) {
    let l = &mut d.cfg.logging;
    grid("cf_logging").show(ui, |ui| {
        ui.label("Level");
        egui::ComboBox::from_id_salt("cf_log_level")
            .selected_text(l.level.clone())
            .show_ui(ui, |ui| {
                for lv in ["trace", "debug", "info", "warn", "error"] {
                    ui.selectable_value(&mut l.level, lv.to_string(), lv);
                }
            });
        ui.end_row();
        ui.checkbox(&mut l.json, "JSON log format");
        ui.end_row();
    });
}

pub fn opt_u64_unused(ui: &mut Ui, label: &str, v: &mut Option<u64>) {
    opt_u64(ui, label, v, u64::MAX);
}
