use crate::actions;
use crate::config_draft::ConfigDraft;
use crate::logging::LogBuffer;
use crate::state::*;
use crate::theme::{self, ThemeMode};
use crate::views;
use cf_core::config::Config;
use cf_core::model::OutputFormat;
use cf_pipeline::RunRequest;
use cf_store::Store;
use eframe::egui::{self, Ui};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunTab {
    Output,
    Parsing,
    Filters,
    Dedupe,
    Limits,
    Archives,
    Performance,
}

pub struct RunForm {
    pub draft: ConfigDraft,
    pub inputs: Vec<String>,
    pub input_entry: String,
    pub resume: bool,
    pub tab: RunTab,
    pub validation_error: Option<String>,
}

impl RunForm {
    pub fn from_config(cfg: &Config) -> Self {
        Self {
            draft: ConfigDraft::from_config(cfg),
            inputs: Vec::new(),
            input_entry: String::new(),
            resume: false,
            tab: RunTab::Output,
            validation_error: None,
        }
    }

    pub fn add_input(&mut self, value: &str) {
        let v = value.trim().to_string();
        if v.is_empty() {
            return;
        }
        if !self.inputs.iter().any(|x| x == &v) {
            self.inputs.push(v);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    Pipeline,
    Output,
    Archive,
    Store,
    Server,
    Telegram,
    Logging,
}

pub struct SettingsState {
    pub draft: ConfigDraft,
    pub error: Option<String>,
    pub saved_at: Option<String>,
    pub section: SettingsSection,
}

impl SettingsState {
    pub fn from_config(cfg: &Config) -> Self {
        Self {
            draft: ConfigDraft::from_config(cfg),
            error: None,
            saved_at: None,
            section: SettingsSection::Pipeline,
        }
    }
}

pub struct ComboForgeApp {
    pub cfg: Config,
    pub config_path: PathBuf,
    pub cfg_dirty: bool,
    pub store: Option<Arc<Store>>,
    pub store_path: PathBuf,
    pub view: View,
    pub theme: ThemeMode,
    pub logs: LogBuffer,
    pub quick: QuickState,
    pub run: RunState,
    pub run_form: RunForm,
    pub watch: WatchState,
    pub bot: BotState,
    pub api: ApiState,
    pub history: HistoryState,
    pub creds: CredsState,
    pub inbox: InboxState,
    pub overview: OverviewState,
    pub settings: SettingsState,
    pub tools: ToolsState,
    pub toast: Option<Toast>,
    pub last_tick: Instant,
}

impl ComboForgeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config, config_path: PathBuf, logs: LogBuffer) -> Self {
        logs.attach_ctx(cc.egui_ctx.clone());
        let mut app = Self::with_parts(cfg, config_path, logs);
        if let Some(store) = &app.store {
            if let Ok(Some(t)) = store.kv_get("gui.theme") {
                app.theme = ThemeMode::parse(&t);
            }
        }
        theme::apply(&cc.egui_ctx, app.theme);
        app
    }

    /// Builds the application state without an egui context (used by tests).
    pub fn with_parts(cfg: Config, config_path: PathBuf, logs: LogBuffer) -> Self {
        let mut app = Self {
            run_form: RunForm::from_config(&cfg),
            settings: SettingsState::from_config(&cfg),
            bot: BotState {
                token: cfg.telegram.token.clone().unwrap_or_default(),
                mode: cfg.telegram.mode,
                interval: cfg.telegram.interval_secs.to_string(),
                spool: cfg.telegram.spool_dir.to_string_lossy().to_string(),
                allowed_chats: cfg
                    .telegram
                    .allowed_chat_ids
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                ..BotState::default()
            },
            tools: ToolsState {
                port_host: cfg.server.host.clone(),
                port_preferred: cfg.server.preferred_port.to_string(),
                ..ToolsState::default()
            },
            store_path: cfg.store.path.clone(),
            cfg,
            config_path,
            cfg_dirty: false,
            store: None,
            view: View::Quick,
            theme: ThemeMode::Dark,
            logs,
            quick: QuickState::default(),
            run: RunState::default(),
            watch: WatchState::default(),
            api: ApiState::default(),
            history: HistoryState::default(),
            creds: CredsState::default(),
            inbox: InboxState::default(),
            overview: OverviewState::default(),
            toast: None,
            last_tick: Instant::now(),
        };
        app.quick.email_variants = app.cfg.pipeline.email_variants;
        app.quick.email_variants_all = app.cfg.pipeline.email_variants_all;
        app.open_store();
        app.refresh_overview();
        app.refresh_history();
        app.refresh_inbox();
        app
    }

    pub fn open_store(&mut self) {
        match Store::open(&self.cfg.store.path) {
            Ok(s) => {
                self.store = Some(s);
                self.store_path = self.cfg.store.path.clone();
            }
            Err(e) => {
                self.store = None;
                self.notify(format!("store error: {e}"), ToastKind::Error);
                tracing::error!("could not open store {}: {e}", self.cfg.store.path.display());
            }
        }
    }

    pub fn notify(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast::new(text, kind));
    }

    pub fn set_theme(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.theme = mode;
        theme::apply(ctx, mode);
        if let Some(store) = &self.store {
            let _ = store.kv_set("gui.theme", mode.as_str());
        }
    }

    pub fn refresh_overview(&mut self) {
        let Some(store) = self.store.clone() else {
            self.overview.error = Some("store is not available".to_string());
            return;
        };
        match (
            store.total_runs(),
            store.total_credentials(),
            store.inbox_counts(),
            store.runs(8),
        ) {
            (Ok(runs), Ok(creds), Ok((p, d, f)), Ok(recent)) => {
                self.overview.runs_total = runs;
                self.overview.creds_total = creds;
                self.overview.inbox_pending = p;
                self.overview.inbox_done = d;
                self.overview.inbox_failed = f;
                self.overview.recent_runs = recent;
                self.overview.error = None;
                self.overview.last_refresh = Some(Instant::now());
            }
            (r, c, i, rr) => {
                let mut errs = Vec::new();
                if let Err(e) = r {
                    errs.push(e.to_string());
                }
                if let Err(e) = c {
                    errs.push(e.to_string());
                }
                if let Err(e) = i {
                    errs.push(e.to_string());
                }
                if let Err(e) = rr {
                    errs.push(e.to_string());
                }
                self.overview.error = Some(errs.join("; "));
            }
        }
    }

    pub fn refresh_history(&mut self) {
        let Some(store) = self.store.clone() else {
            self.history.error = Some("store is not available".to_string());
            return;
        };
        match (store.runs(self.history.limit), store.history(self.history.limit)) {
            (Ok(runs), Ok(history)) => {
                self.history.runs = runs;
                self.history.history = history;
                self.history.error = None;
                self.history.last_refresh = Some(Instant::now());
            }
            (r, h) => {
                let mut errs = Vec::new();
                if let Err(e) = r {
                    errs.push(e.to_string());
                }
                if let Err(e) = h {
                    errs.push(e.to_string());
                }
                self.history.error = Some(errs.join("; "));
            }
        }
        if let Some(id) = self.history.selected_run {
            self.load_run_detail(id);
        }
    }

    pub fn load_run_detail(&mut self, id: i64) {
        let Some(store) = self.store.clone() else { return };
        self.history.selected_run = Some(id);
        self.history.run_meta = store.run_meta_json(id).ok().flatten();
        let needle = self.history.run_creds_needle.clone();
        let needle_opt = if needle.trim().is_empty() { None } else { Some(needle.as_str()) };
        self.history.run_creds_total = store.count_credentials(Some(id), needle_opt).unwrap_or(0);
        self.history.run_creds = store
            .query_credentials_by_run(id, 200, 0, needle_opt)
            .unwrap_or_default();
    }

    pub fn refresh_creds(&mut self) {
        let Some(store) = self.store.clone() else {
            self.creds.error = Some("store is not available".to_string());
            return;
        };
        let run_id = self.creds.run_filter.trim().parse::<i64>().ok();
        let needle = self.creds.needle.trim().to_string();
        let needle_opt = if needle.is_empty() { None } else { Some(needle.as_str()) };
        match store.count_credentials(run_id, needle_opt) {
            Ok(total) => {
                self.creds.total = total;
                let pages = ((total as usize) + self.creds.page_size - 1) / self.creds.page_size.max(1);
                if self.creds.page >= pages && pages > 0 {
                    self.creds.page = pages - 1;
                }
                let offset = self.creds.page * self.creds.page_size;
                let rows = match run_id {
                    Some(id) => store.query_credentials_by_run(id, self.creds.page_size, offset, needle_opt),
                    None => store.query_credentials(self.creds.page_size, offset, needle_opt),
                };
                match rows {
                    Ok(rows) => {
                        self.creds.rows = rows;
                        self.creds.error = None;
                        self.creds.loaded = true;
                    }
                    Err(e) => self.creds.error = Some(e.to_string()),
                }
            }
            Err(e) => self.creds.error = Some(e.to_string()),
        }
    }

    pub fn refresh_inbox(&mut self) {
        let Some(store) = self.store.clone() else {
            self.inbox.error = Some("store is not available".to_string());
            return;
        };
        match (store.inbox_counts(), store.inbox_list(self.inbox.limit)) {
            (Ok((p, d, f)), Ok(items)) => {
                self.inbox.pending = p;
                self.inbox.done = d;
                self.inbox.failed = f;
                self.inbox.items = items;
                self.inbox.error = None;
                self.inbox.loaded = true;
            }
            (c, l) => {
                let mut errs = Vec::new();
                if let Err(e) = c {
                    errs.push(e.to_string());
                }
                if let Err(e) = l {
                    errs.push(e.to_string());
                }
                self.inbox.error = Some(errs.join("; "));
            }
        }
    }

    pub fn on_view_changed(&mut self) {
        match self.view {
            View::Quick => {}
            View::Overview => self.refresh_overview(),
            View::History => self.refresh_history(),
            View::Credentials => self.refresh_creds(),
            View::Inbox => self.refresh_inbox(),
            View::Settings => {
                self.settings.draft = ConfigDraft::from_config(&self.cfg);
                self.settings.error = None;
            }
            View::Tools => {
                self.tools.port_host = self.cfg.server.host.clone();
                self.tools.port_preferred = self.cfg.server.preferred_port.to_string();
            }
            _ => {}
        }
    }

    pub fn save_settings(&mut self) {
        if let Err(e) = self.settings.draft.validate() {
            self.settings.error = Some(e);
            return;
        }
        let new_cfg = self.settings.draft.cfg.clone();
        match new_cfg.save(&self.config_path) {
            Ok(()) => {
                let store_changed = new_cfg.store.path != self.cfg.store.path;
                self.cfg = new_cfg;
                self.quick.email_variants = self.cfg.pipeline.email_variants;
                self.quick.email_variants_all = self.cfg.pipeline.email_variants_all;
                self.cfg_dirty = false;
                self.settings.error = None;
                self.settings.saved_at = Some(cf_core::util::now_iso());
                if store_changed {
                    self.open_store();
                }
                self.refresh_overview();
                self.refresh_history();
                self.notify(format!("saved {}", self.config_path.display()), ToastKind::Success);
                tracing::info!("configuration saved to {}", self.config_path.display());
            }
            Err(e) => {
                self.settings.error = Some(e.to_string());
                tracing::error!("could not save config: {e}");
            }
        }
    }

    pub fn start_run(&mut self, ctx: &egui::Context) {
        if self.run.running {
            return;
        }
        self.run_form.validation_error = None;
        if self.run_form.inputs.is_empty() {
            self.run_form.validation_error = Some("add at least one input file, folder or glob".to_string());
            return;
        }
        if let Err(e) = self.run_form.draft.validate() {
            self.run_form.validation_error = Some(e);
            return;
        }
        let mut cfg = self.run_form.draft.cfg.clone();
        if cfg.output.path.is_none() {
            cfg.output.path = Some(PathBuf::from("cleaned.txt"));
        }
        if let Some(fmt) = &cfg.output.format {
            if OutputFormat::parse(fmt).is_none() {
                self.run_form.validation_error = Some(format!("unknown output format '{fmt}'"));
                return;
            }
        }
        let store = if cfg.store.record_credentials { self.store.clone() } else { None };
        let label = self
            .run_form
            .inputs
            .first()
            .map(|s| {
                std::path::Path::new(s)
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_else(|| s.clone())
            })
            .unwrap_or_else(|| "dataset".to_string());
        let req = RunRequest {
            label: label.clone(),
            inputs: self.run_form.inputs.clone(),
            output: cfg.output.path.clone(),
            format: None,
            resume: self.run_form.resume,
            record_store: cfg.store.record_credentials,
            cancelled_out: None,
        };
        self.run.last_label = label;
        actions::spawn_run(ctx.clone(), cfg, store, req, &mut self.run);
        self.notify("run started", ToastKind::Info);
    }

    pub fn poll_tasks(&mut self, _ctx: &egui::Context) {
        if self.quick.running {
            let outcome = lock(&self.quick.outcome).take();
            if let Some(res) = outcome {
                self.quick.running = false;
                match res {
                    Ok(out) => {
                        self.quick.last_output = Some(out.output.clone());
                        self.quick.last_error = None;
                        if out.cancelled {
                            self.notify("processing cancelled", ToastKind::Info);
                        } else {
                            self.notify(
                                format!("processing complete: {} lines", out.stats.output_lines),
                                ToastKind::Success,
                            );
                        }
                    }
                    Err(e) => {
                        self.quick.last_error = Some(e.clone());
                        self.notify(format!("processing failed: {e}"), ToastKind::Error);
                    }
                }
                self.refresh_overview();
                self.refresh_history();
                if self.creds.loaded {
                    self.refresh_creds();
                }
            }
        }
        if self.run.running {
            let outcome = lock(&self.run.outcome).take();
            if let Some(res) = outcome {
                self.run.running = false;
                match res {
                    Ok(out) => {
                        self.run.last_report = out.report_text.clone();
                        self.run.last_outputs = out.output_paths.clone();
                        self.run.last_cancelled = out.cancelled;
                        self.run.last_error = None;
                        self.run.last_label = out.label.clone();
                        if out.cancelled {
                            self.notify(format!("run cancelled: {}", out.label), ToastKind::Info);
                        } else {
                            self.notify(
                                format!("run finished: {} — {} lines", out.label, out.stats.output_lines),
                                ToastKind::Success,
                            );
                        }
                    }
                    Err(e) => {
                        self.run.last_error = Some(e.clone());
                        self.notify(format!("run failed: {e}"), ToastKind::Error);
                    }
                }
                self.refresh_overview();
                self.refresh_history();
                if self.creds.loaded {
                    self.refresh_creds();
                }
            }
        }
        if self.watch.running && self.watch.done.load(Ordering::SeqCst) {
            self.watch.running = false;
            let handled = self.watch.handled.load(Ordering::SeqCst);
            self.notify(format!("watch stopped — {handled} file(s) processed"), ToastKind::Info);
            self.refresh_overview();
            self.refresh_history();
        }
        if self.bot.running && self.bot.done.load(Ordering::SeqCst) {
            self.bot.running = false;
            let err = lock(&self.bot.last_error).clone();
            match err {
                Some(e) => self.notify(format!("telegram bot stopped: {e}"), ToastKind::Error),
                None => self.notify("telegram bot stopped", ToastKind::Info),
            }
        }
        if let Some(h) = &self.api.handle {
            if !h.is_running() {
                self.api.handle = None;
                self.api.url.clear();
                self.notify("api server stopped", ToastKind::Info);
            }
        }
    }

    fn render_top_bar(&mut self, ui: &mut Ui) {
        let p = crate::widgets::pal(ui);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Combo Forge").size(18.0).strong().color(p.text));
            ui.label(egui::RichText::new(format!("v{}", cf_core::VERSION)).size(12.0).color(p.muted));
            ui.add_space(12.0);
            if self.run.running {
                crate::widgets::badge(ui, "RUNNING", p.accent);
            }
            if self.watch.running {
                crate::widgets::badge(ui, "WATCHING", p.accent);
            }
            if self.bot.running {
                crate::widgets::badge(ui, "BOT", p.accent);
            }
            if self.api.handle.is_some() {
                crate::widgets::badge(ui, "API", p.accent);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = match self.theme {
                    ThemeMode::Dark => "Theme: dark",
                    ThemeMode::Light => "Theme: light",
                    ThemeMode::System => "Theme: system",
                };
                egui::ComboBox::from_id_salt("cf_theme_combo")
                    .selected_text(label)
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for m in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System] {
                            if ui.selectable_label(self.theme == m, m.as_str()).clicked() {
                                let ctx = ui.ctx().clone();
                                self.set_theme(&ctx, m);
                            }
                        }
                    });
                if self.cfg_dirty {
                    crate::widgets::badge(ui, "UNSAVED", p.warn);
                }
                ui.label(
                    egui::RichText::new(self.config_path.to_string_lossy().to_string())
                        .size(11.5)
                        .color(p.muted),
                );
            });
        });
    }

    fn render_nav(&mut self, ui: &mut Ui) {
        let p = crate::widgets::pal(ui);
        ui.add_space(6.0);
        ui.label(egui::RichText::new("WORKSPACE").size(11.0).color(p.muted).strong());
        ui.add_space(4.0);
        let mut new_view = self.view;
        for v in View::ALL {
            let selected = self.view == v;
            let text = egui::RichText::new(v.title()).size(13.5).color(if selected { p.accent_text } else { p.text });
            let btn = egui::Button::new(text)
                .fill(if selected { p.accent } else { p.panel })
                .stroke(if selected { egui::Stroke::new(1.0, p.accent) } else { egui::Stroke::NONE })
                .corner_radius(egui::CornerRadius::same(6))
                .min_size(egui::vec2(ui.available_width(), 30.0));
            if ui.add(btn).clicked() {
                new_view = v;
            }
        }
        if new_view != self.view {
            self.view = new_view;
            self.on_view_changed();
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(egui::RichText::new("ACTIVE TASKS").size(11.0).color(p.muted).strong());
        ui.add_space(4.0);
        let run_state = if self.run.running { "running" } else { "idle" };
        ui.label(egui::RichText::new(format!("Pipeline: {run_state}")).size(12.0).color(p.muted));
        let watch_state = if self.watch.running { "running" } else { "idle" };
        ui.label(egui::RichText::new(format!("Watcher: {watch_state}")).size(12.0).color(p.muted));
        let bot_state = if self.bot.running { "running" } else { "idle" };
        ui.label(egui::RichText::new(format!("Telegram: {bot_state}")).size(12.0).color(p.muted));
        let api_state = if self.api.handle.is_some() { "listening" } else { "idle" };
        ui.label(egui::RichText::new(format!("API: {api_state}")).size(12.0).color(p.muted));
    }

    fn render_status_bar(&mut self, ui: &mut Ui) {
        let p = crate::widgets::pal(ui);
        ui.horizontal(|ui| {
            let status = if self.run.running {
                format!("Running: {}", self.run.last_label)
            } else if self.watch.running {
                "Watcher active".to_string()
            } else if self.bot.running {
                "Telegram bot active".to_string()
            } else if let Some(h) = &self.api.handle {
                format!("API listening on {}", h.url())
            } else {
                "Ready".to_string()
            };
            ui.label(egui::RichText::new(status).size(12.0).color(p.muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Logs").clicked() {
                    self.view = View::Logs;
                }
                ui.label(
                    egui::RichText::new(format!("{} log lines", self.logs.len()))
                        .size(12.0)
                        .color(p.muted),
                );
            });
        });
    }

    pub fn render(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.poll_tasks(&ctx);

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            if self.view == View::Quick {
                for p in dropped {
                    crate::views::quick::add_quick_input(self, &p.to_string_lossy());
                }
                self.notify("files added to quick clean inputs", ToastKind::Info);
            } else {
                for p in dropped {
                    self.run_form.add_input(&p.to_string_lossy());
                }
                self.view = View::Run;
                self.notify("files added to run inputs", ToastKind::Info);
            }
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());

        egui::Panel::top("cf_top")
            .frame(egui::Frame::new().fill(crate::widgets::pal(ui).panel).inner_margin(egui::Margin::symmetric(12, 8)))
            .show(ui, |ui| self.render_top_bar(ui));

        egui::Panel::bottom("cf_bottom")
            .frame(egui::Frame::new().fill(crate::widgets::pal(ui).panel).inner_margin(egui::Margin::symmetric(12, 6)))
            .show(ui, |ui| self.render_status_bar(ui));

        egui::Panel::left("cf_nav")
            .resizable(true)
            .default_size(200.0)
            .size_range(170.0..=280.0)
            .frame(egui::Frame::new().fill(crate::widgets::pal(ui).panel).inner_margin(egui::Margin::symmetric(10, 8)))
            .show(ui, |ui| self.render_nav(ui));

        egui::CentralPanel::default().show(ui, |ui| {
            let p = crate::widgets::pal(ui);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(self.view.title()).size(20.0).strong().color(p.text));
            });
            ui.label(egui::RichText::new(self.view.subtitle()).size(12.5).color(p.muted));
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            match self.view {
                View::Quick => views::quick::render(self, ui),
                View::Overview => views::overview::render(self, ui),
                View::Run => views::run::render(self, ui),
                View::Watch => views::watch::render(self, ui),
                View::Bot => views::bot::render(self, ui),
                View::Server => views::server::render(self, ui),
                View::History => views::history::render(self, ui),
                View::Credentials => views::credentials::render(self, ui),
                View::Inbox => views::inbox::render(self, ui),
                View::Settings => views::settings::render(self, ui),
                View::Tools => views::tools::render(self, ui),
                View::Logs => views::logs::render(self, ui),
            }
        });

        if hovering {
            egui::Area::new(egui::Id::unique("cf_drop_overlay"))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    let p = crate::widgets::pal(ui);
                    egui::Frame::new()
                        .fill(p.card)
                        .stroke(egui::Stroke::new(2.0, p.accent))
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::same(22))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("Drop files or folders to add them to the run inputs")
                                    .size(16.0)
                                    .color(p.text)
                                    .strong(),
                            );
                        });
                });
        }

        crate::widgets::toast_area(&ctx, &mut self.toast);

        if self.last_tick.elapsed() >= Duration::from_secs(2) {
            self.last_tick = Instant::now();
            match self.view {
                View::Overview => self.refresh_overview(),
                View::History if self.history.auto_refresh => self.refresh_history(),
                View::Inbox => self.refresh_inbox(),
                _ => {}
            }
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

impl eframe::App for ComboForgeApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::LogBuffer;
    use crate::state::View;

    fn test_app() -> (ComboForgeApp, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.store.path = dir.path().join("store.sqlite3");
        cfg.output.path = Some(dir.path().join("out.txt"));
        cfg.telegram.spool_dir = dir.path().join("spool");
        let config_path = dir.path().join("combo-forge.toml");
        let app = ComboForgeApp::with_parts(cfg, config_path, LogBuffer::new());
        (app, dir)
    }

    #[test]
    fn every_view_renders_headlessly() {
        let (mut app, _dir) = test_app();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx, ThemeMode::Dark);
        for view in View::ALL {
            app.view = view;
            app.on_view_changed();
            for _ in 0..2 {
                let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                    app.render(ui);
                });
            }
        }
    }

    #[test]
    fn light_theme_renders_headlessly() {
        let (mut app, _dir) = test_app();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx, ThemeMode::Light);
        app.view = View::Run;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.render(ui);
        });
    }

    #[test]
    fn quick_start_requires_input_dir_and_filename() {
        let (mut app, _dir) = test_app();
        let ctx = egui::Context::default();
        app.quick.inputs = vec!["missing.txt".into()];
        app.quick.output_dir = "out".into();
        app.quick.output_filename = "cleaned.txt".into();
        crate::views::quick::start_processing(&mut app, &ctx);
        assert!(!app.quick.running);
        assert!(app.quick.last_error.is_none());
        app.quick.inputs.clear();
        crate::views::quick::start_processing(&mut app, &ctx);
        assert!(!app.quick.running);
    }

    #[test]
    fn quick_output_path_joins_dir_and_name() {
        let joined = crate::actions::quick_output_path("C:/out", "cleaned.txt");
        assert_eq!(joined, PathBuf::from("C:/out").join("cleaned.txt"));
        assert_eq!(crate::actions::quick_output_path("", "cleaned.txt"), PathBuf::from("cleaned.txt"));
    }

    #[test]
    fn run_form_add_input_deduplicates() {
        let mut form = RunForm::from_config(&Config::default());
        form.add_input("  a.txt ");
        form.add_input("a.txt");
        form.add_input("b.zip");
        form.add_input("   ");
        assert_eq!(form.inputs, vec!["a.txt".to_string(), "b.zip".to_string()]);
    }

    #[test]
    fn start_run_without_inputs_sets_validation_error() {
        let (mut app, _dir) = test_app();
        let ctx = egui::Context::default();
        app.start_run(&ctx);
        assert!(!app.run.running);
        assert!(app.run_form.validation_error.is_some());
    }

    #[test]
    fn save_settings_writes_config_file() {
        let (mut app, _dir) = test_app();
        app.settings.draft.cfg.pipeline.workers = 5;
        app.save_settings();
        assert!(app.settings.error.is_none(), "{:?}", app.settings.error);
        let loaded = Config::load(&app.config_path).unwrap();
        assert_eq!(loaded.pipeline.workers, 5);
        assert_eq!(app.cfg.pipeline.workers, 5);
    }

    #[test]
    fn save_settings_reports_invalid_config() {
        let (mut app, _dir) = test_app();
        app.settings.draft.cfg.pipeline.workers = 0;
        app.save_settings();
        assert!(app.settings.error.is_some());
        assert!(!app.config_path.exists());
    }

    fn run_quick(app: &mut ComboForgeApp, ctx: &egui::Context) -> String {
        crate::views::quick::start_processing(app, ctx);
        assert!(app.quick.running);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.quick.running && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
            app.poll_tasks(ctx);
        }
        assert!(!app.quick.running, "quick run did not finish");
        assert!(app.quick.last_error.is_none(), "{:?}", app.quick.last_error);
        let out = app.quick.last_output.clone().expect("output path");
        std::fs::read_to_string(&out).unwrap()
    }

    #[test]
    fn quick_processing_writes_output_and_log() {
        let (mut app, dir) = test_app();
        app.cfg.pipeline.strip_url_prefix = true;
        let input = dir.path().join("in.txt");
        std::fs::write(
            &input,
            "https://site.com:alice@example.com:Summer2024\nbob:qwerty123\n",
        )
        .unwrap();
        app.quick.inputs = vec![input.to_string_lossy().to_string()];
        app.quick.output_dir = dir.path().join("out").to_string_lossy().to_string();
        app.quick.output_filename = "cleaned.txt".into();
        let ctx = egui::Context::default();
        let text = run_quick(&mut app, &ctx);
        assert!(text.contains("alice@example.com:Summer2024"), "{text}");
        assert!(text.contains("bob:qwerty123"), "{text}");
        let log = lock(&app.quick.log).clone();
        assert!(log.iter().any(|l| l.starts_with("Starting processing:")));
        assert!(log.iter().any(|l| l.starts_with("Processing complete.")));
    }

    #[test]
    fn quick_accepts_multiple_files_and_folders() {
        let (mut app, dir) = test_app();
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        std::fs::write(&a, "alice@x.com:pw1\n").unwrap();
        std::fs::write(&b, "bob@y.com:pw2\n").unwrap();
        let folder = dir.path().join("more");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("c.txt"), "carol@z.com:pw3\n").unwrap();
        app.quick.inputs = vec![
            a.to_string_lossy().to_string(),
            b.to_string_lossy().to_string(),
            folder.to_string_lossy().to_string(),
        ];
        app.quick.output_dir = dir.path().join("out").to_string_lossy().to_string();
        app.quick.output_filename = "cleaned.txt".into();
        let ctx = egui::Context::default();
        let text = run_quick(&mut app, &ctx);
        assert!(text.contains("alice@x.com:pw1"), "{text}");
        assert!(text.contains("bob@y.com:pw2"), "{text}");
        assert!(text.contains("carol@z.com:pw3"), "{text}");
    }

    #[test]
    fn quick_accepts_globs() {
        let (mut app, dir) = test_app();
        let dumps = dir.path().join("dumps");
        std::fs::create_dir_all(&dumps).unwrap();
        std::fs::write(dumps.join("one.txt"), "alice@x.com:pw1\n").unwrap();
        std::fs::write(dumps.join("two.txt"), "bob@y.com:pw2\n").unwrap();
        app.quick.inputs = vec![format!("{}/*.txt", dumps.to_string_lossy())];
        app.quick.output_dir = dir.path().join("out").to_string_lossy().to_string();
        app.quick.output_filename = "cleaned.txt".into();
        let ctx = egui::Context::default();
        let text = run_quick(&mut app, &ctx);
        assert!(text.contains("alice@x.com:pw1"), "{text}");
        assert!(text.contains("bob@y.com:pw2"), "{text}");
    }

    #[test]
    fn quick_rejects_output_equal_to_input() {
        let (mut app, dir) = test_app();
        let input = dir.path().join("in.txt");
        std::fs::write(&input, "alice@x.com:pw1\n").unwrap();
        app.quick.inputs = vec![input.to_string_lossy().to_string()];
        app.quick.output_dir = dir.path().to_string_lossy().to_string();
        app.quick.output_filename = "in.txt".into();
        let ctx = egui::Context::default();
        crate::views::quick::start_processing(&mut app, &ctx);
        assert!(!app.quick.running);
    }

    #[test]
    fn quick_email_variants_bare_only() {
        let (mut app, dir) = test_app();
        let input = dir.path().join("in.txt");
        std::fs::write(&input, "bob:qwerty123\nalice@company.com:Summer2024\n").unwrap();
        app.quick.inputs = vec![input.to_string_lossy().to_string()];
        app.quick.output_dir = dir.path().join("out").to_string_lossy().to_string();
        app.quick.output_filename = "cleaned.txt".into();
        app.quick.email_variants = true;
        app.quick.email_variants_all = false;
        let ctx = egui::Context::default();
        let text = run_quick(&mut app, &ctx);
        assert!(text.contains("bob@gmail.com:qwerty123"), "{text}");
        assert!(text.contains("bob@outlook.com:qwerty123"), "{text}");
        assert!(!text.contains("bob:qwerty123\n"), "{text}");
        assert!(text.contains("alice@company.com:Summer2024"), "{text}");
        assert!(!text.contains("alice@gmail.com"), "{text}");
    }

    #[test]
    fn quick_host_prefixed_lines_expand_real_login() {
        let (mut app, dir) = test_app();
        let input = dir.path().join("in.txt");
        std::fs::write(
            &input,
            "app.1pfoxy.com:524226:AaAa123123\napp.1pfoxy.com:cha91lba1@gmail.com:NebunMoss14\napp.1pfoxy.com:dennuita@gmail.com:pRGE8SKtHgW2A.S\n",
        )
        .unwrap();
        app.quick.inputs = vec![input.to_string_lossy().to_string()];
        app.quick.output_dir = dir.path().join("out").to_string_lossy().to_string();
        app.quick.output_filename = "cleaned.txt".into();
        app.quick.email_variants_all = true;
        let ctx = egui::Context::default();
        let text = run_quick(&mut app, &ctx);
        assert!(text.contains("524226@gmail.com:AaAa123123"), "{text}");
        assert!(text.contains("cha91lba1@gmail.com:NebunMoss14"), "{text}");
        assert!(text.contains("cha91lba1@outlook.com:NebunMoss14"), "{text}");
        assert!(text.contains("dennuita@gmail.com:pRGE8SKtHgW2A.S"), "{text}");
        assert!(!text.contains("app.1pfoxy.com@gmail.com"), "{text}");
    }

    #[test]
    fn quick_email_variants_all_expands_existing_emails() {
        let (mut app, dir) = test_app();
        let input = dir.path().join("in.txt");
        std::fs::write(&input, "bob:qwerty123\nalice@company.com:Summer2024\n").unwrap();
        app.quick.inputs = vec![input.to_string_lossy().to_string()];
        app.quick.output_dir = dir.path().join("out").to_string_lossy().to_string();
        app.quick.output_filename = "cleaned.txt".into();
        app.quick.email_variants = false;
        app.quick.email_variants_all = true;
        let ctx = egui::Context::default();
        let text = run_quick(&mut app, &ctx);
        assert!(text.contains("bob@gmail.com:qwerty123"), "{text}");
        assert!(text.contains("bob@outlook.com:qwerty123"), "{text}");
        assert!(text.contains("alice@company.com:Summer2024"), "{text}");
        assert!(text.contains("alice@gmail.com:Summer2024"), "{text}");
        assert!(text.contains("alice@outlook.com:Summer2024"), "{text}");
    }
}
