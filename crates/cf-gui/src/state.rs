use cf_core::metrics::Stats;
use cf_core::model::TgMode;
use cf_pipeline::{ProgressSnapshot, WatchEvent};
use cf_server::ServerHandle;
use cf_store::{CredRow, HistoryRow, InboxItem, RunRow};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub type Shared<T> = Arc<Mutex<T>>;

pub fn shared<T>(v: T) -> Shared<T> {
    Arc::new(Mutex::new(v))
}

pub fn lock<T>(m: &Shared<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Quick,
    Overview,
    Run,
    Watch,
    Bot,
    Server,
    History,
    Credentials,
    Inbox,
    Settings,
    Tools,
    Logs,
}

impl View {
    pub const ALL: [View; 12] = [
        View::Quick,
        View::Overview,
        View::Run,
        View::Watch,
        View::Bot,
        View::Server,
        View::History,
        View::Credentials,
        View::Inbox,
        View::Settings,
        View::Tools,
        View::Logs,
    ];

    pub fn title(&self) -> &'static str {
        match self {
            View::Quick => "Quick clean",
            View::Overview => "Overview",
            View::Run => "Run pipeline",
            View::Watch => "Watch folder",
            View::Bot => "Telegram bot",
            View::Server => "HTTP API server",
            View::History => "Run history",
            View::Credentials => "Credentials",
            View::Inbox => "Telegram inbox",
            View::Settings => "Settings",
            View::Tools => "Tools",
            View::Logs => "Logs",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            View::Quick => "Select an input file, an output directory and a filename, then start processing",
            View::Overview => "Workspace status, totals and quick actions",
            View::Run => "Clean files, folders, globs and archives with the full pipeline option set",
            View::Watch => "Poll a folder and clean every new or changed file into an output folder",
            View::Bot => "Run the Telegram bot: documents, pasted text, live or interval processing",
            View::Server => "Serve the HTTP status and control API on a probed free port",
            View::History => "Recorded runs, statistics and per-run credentials",
            View::Credentials => "Browse, search and export stored credentials",
            View::Inbox => "Telegram inbox items, retries and requeue controls",
            View::Settings => "Edit and persist combo-forge.toml",
            View::Tools => "Explain lines, extract archives, pick ports, selftest and benchmark",
            View::Logs => "Live application log stream",
        }
    }
}

#[derive(Debug, Clone)]
pub struct QuickOutcome {
    pub output: PathBuf,
    pub report_text: String,
    pub stats: Stats,
    pub cancelled: bool,
}

pub struct QuickState {
    pub inputs: Vec<String>,
    pub input_entry: String,
    pub output_dir: String,
    pub output_filename: String,
    pub email_variants: bool,
    pub email_variants_all: bool,
    pub running: bool,
    pub cancel: Arc<AtomicBool>,
    pub progress: Shared<Option<ProgressSnapshot>>,
    pub log: Shared<Vec<String>>,
    pub outcome: Shared<Option<Result<QuickOutcome, String>>>,
    pub show_log: bool,
    pub last_output: Option<PathBuf>,
    pub last_error: Option<String>,
    pub started: Option<Instant>,
}

impl Default for QuickState {
    fn default() -> Self {
        Self {
            inputs: Vec::new(),
            input_entry: String::new(),
            output_dir: String::new(),
            output_filename: String::new(),
            email_variants: false,
            email_variants_all: false,
            running: false,
            cancel: Arc::new(AtomicBool::new(false)),
            progress: shared(None),
            log: shared(Vec::new()),
            outcome: shared(None),
            show_log: false,
            last_output: None,
            last_error: None,
            started: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RunOutcome {
    pub label: String,
    pub stats: Stats,
    pub output_paths: Vec<PathBuf>,
    pub cancelled: bool,
    pub report_text: String,
    pub finished_at: String,
}

pub struct RunState {
    pub running: bool,
    pub cancel: Arc<AtomicBool>,
    pub progress: Shared<Option<ProgressSnapshot>>,
    pub outcome: Shared<Option<Result<RunOutcome, String>>>,
    pub started: Option<Instant>,
    pub last_report: String,
    pub last_label: String,
    pub last_error: Option<String>,
    pub last_outputs: Vec<PathBuf>,
    pub last_cancelled: bool,
}

impl Default for RunState {
    fn default() -> Self {
        Self {
            running: false,
            cancel: Arc::new(AtomicBool::new(false)),
            progress: shared(None),
            outcome: shared(None),
            started: None,
            last_report: String::new(),
            last_label: String::new(),
            last_error: None,
            last_outputs: Vec::new(),
            last_cancelled: false,
        }
    }
}

pub struct WatchState {
    pub running: bool,
    pub stop: Arc<AtomicBool>,
    pub done: Arc<AtomicBool>,
    pub events: Shared<Vec<WatchEvent>>,
    pub handled: Arc<AtomicU64>,
    pub last_error: Shared<Option<String>>,
    pub in_dir: String,
    pub out_dir: String,
    pub interval: String,
    pub max_rounds: String,
}

impl Default for WatchState {
    fn default() -> Self {
        Self {
            running: false,
            stop: Arc::new(AtomicBool::new(false)),
            done: Arc::new(AtomicBool::new(false)),
            events: shared(Vec::new()),
            handled: Arc::new(AtomicU64::new(0)),
            last_error: shared(None),
            in_dir: "watch_in".to_string(),
            out_dir: "watch_out".to_string(),
            interval: "10".to_string(),
            max_rounds: "0".to_string(),
        }
    }
}

pub struct BotState {
    pub running: bool,
    pub stop: Arc<AtomicBool>,
    pub done: Arc<AtomicBool>,
    pub last_error: Shared<Option<String>>,
    pub token: String,
    pub mode: TgMode,
    pub interval: String,
    pub spool: String,
    pub allowed_chats: String,
}

impl Default for BotState {
    fn default() -> Self {
        Self {
            running: false,
            stop: Arc::new(AtomicBool::new(false)),
            done: Arc::new(AtomicBool::new(false)),
            last_error: shared(None),
            token: String::new(),
            mode: TgMode::Both,
            interval: "300".to_string(),
            spool: "combo_forge_spool".to_string(),
            allowed_chats: String::new(),
        }
    }
}

pub struct ApiState {
    pub handle: Option<ServerHandle>,
    pub last_error: Option<String>,
    pub url: String,
}

impl Default for ApiState {
    fn default() -> Self {
        Self { handle: None, last_error: None, url: String::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryTab {
    Runs,
    History,
}

pub struct HistoryState {
    pub runs: Vec<RunRow>,
    pub history: Vec<HistoryRow>,
    pub selected_run: Option<i64>,
    pub run_meta: Option<String>,
    pub run_creds: Vec<CredRow>,
    pub run_creds_total: i64,
    pub run_creds_needle: String,
    pub limit: usize,
    pub auto_refresh: bool,
    pub last_refresh: Option<Instant>,
    pub error: Option<String>,
    pub tab: HistoryTab,
}

impl Default for HistoryState {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            history: Vec::new(),
            selected_run: None,
            run_meta: None,
            run_creds: Vec::new(),
            run_creds_total: 0,
            run_creds_needle: String::new(),
            limit: 100,
            auto_refresh: true,
            last_refresh: None,
            error: None,
            tab: HistoryTab::Runs,
        }
    }
}

pub struct CredsState {
    pub rows: Vec<CredRow>,
    pub total: i64,
    pub needle: String,
    pub run_filter: String,
    pub page: usize,
    pub page_size: usize,
    pub mask_passwords: bool,
    pub error: Option<String>,
    pub loaded: bool,
}

impl Default for CredsState {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            total: 0,
            needle: String::new(),
            run_filter: String::new(),
            page: 0,
            page_size: 100,
            mask_passwords: true,
            error: None,
            loaded: false,
        }
    }
}

pub struct InboxState {
    pub items: Vec<InboxItem>,
    pub pending: i64,
    pub done: i64,
    pub failed: i64,
    pub limit: usize,
    pub error: Option<String>,
    pub loaded: bool,
}

impl Default for InboxState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            pending: 0,
            done: 0,
            failed: 0,
            limit: 200,
            error: None,
            loaded: false,
        }
    }
}

pub struct OverviewState {
    pub runs_total: i64,
    pub creds_total: i64,
    pub inbox_pending: i64,
    pub inbox_done: i64,
    pub inbox_failed: i64,
    pub recent_runs: Vec<RunRow>,
    pub last_refresh: Option<Instant>,
    pub error: Option<String>,
}

impl Default for OverviewState {
    fn default() -> Self {
        Self {
            runs_total: 0,
            creds_total: 0,
            inbox_pending: 0,
            inbox_done: 0,
            inbox_failed: 0,
            recent_runs: Vec::new(),
            last_refresh: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolsTab {
    Explain,
    Archive,
    Ports,
    Selftest,
    Bench,
}

pub struct ToolsState {
    pub tab: ToolsTab,
    pub explain_line: String,
    pub explain_output: String,
    pub archive_file: String,
    pub archive_out: String,
    pub archive_running: bool,
    pub archive_output: String,
    pub archive_result: Shared<Option<std::result::Result<String, String>>>,
    pub port_host: String,
    pub port_preferred: String,
    pub port_output: String,
    pub selftest_running: bool,
    pub selftest_output: String,
    pub selftest_result: Shared<Option<std::result::Result<String, String>>>,
    pub bench_n: String,
    pub bench_running: bool,
    pub bench_output: String,
    pub bench_result: Shared<Option<std::result::Result<String, String>>>,
}

impl Default for ToolsState {
    fn default() -> Self {
        Self {
            tab: ToolsTab::Explain,
            explain_line: String::new(),
            explain_output: String::new(),
            archive_file: String::new(),
            archive_out: "expanded".to_string(),
            archive_running: false,
            archive_output: String::new(),
            archive_result: shared(None),
            port_host: "127.0.0.1".to_string(),
            port_preferred: "27431".to_string(),
            port_output: String::new(),
            selftest_running: false,
            selftest_output: String::new(),
            selftest_result: shared(None),
            bench_n: "50000".to_string(),
            bench_running: false,
            bench_output: String::new(),
            bench_result: shared(None),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub at: Instant,
}

impl Toast {
    pub fn new(text: impl Into<String>, kind: ToastKind) -> Self {
        Self { text: text.into(), kind, at: Instant::now() }
    }

    pub fn expired(&self) -> bool {
        self.at.elapsed().as_secs_f32() > 5.0
    }
}
