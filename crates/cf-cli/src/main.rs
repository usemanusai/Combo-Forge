mod bench;
mod interactive;
mod selftest;

use cf_core::config::Config;
use cf_core::model::{DedupeBackend, DedupeMode, DuplicatePolicy, OutputFormat, SortMode};
use cf_core::ports::pick_free_port_on;
use cf_core::util::human_bytes;
use cf_core::Result;
use cf_pipeline::report::render_text_report;
use cf_pipeline::runner::run_once;
use cf_pipeline::{ProgressSnapshot, RunRequest};
use cf_store::Store;
use clap::{Args, Parser, Subcommand};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser, Debug)]
#[command(name = "combo-forge", version, about = "High-throughput combo cleaner: archives, 100GB streams, SQLite ledger, Telegram live pipeline, HTTP API")]
struct Cli {
    #[arg(long, global = true)] config: Option<PathBuf>,
    #[arg(long, global = true)] log_level: Option<String>,
    #[arg(long, short = 'i', global = true)] interactive: bool,
    #[command(subcommand)] cmd: Option<Cmd>,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    Run(RunArgs),
    Resume(RunArgs),
    Watch(WatchArgs),
    Bot,
    Serve,
    Explain { line: String },
    Selftest,
    Bench { #[arg(default_value = "50000")] n: usize },
    Ports { #[arg(long)] preferred: Option<u16> },
    History { #[arg(long, default_value = "15")] limit: usize },
    Archive { file: PathBuf, #[arg(short, long)] out: Option<PathBuf> },
    /// Open the native desktop GUI
    Gui,
}

#[derive(Args, Debug, Clone)]
struct WatchArgs {
    #[arg(long)] r#in: PathBuf,
    #[arg(long)] out: PathBuf,
    #[arg(long, default_value = "10")] interval: u64,
    #[arg(long, default_value = "0")] max_rounds: u64,
    #[command(flatten)] run: RunArgs,
}

#[derive(Args, Debug, Clone)]
struct RunArgs {
    #[arg(value_name = "INPUT")] inputs: Vec<String>,
    #[arg(short, long)] output: Option<PathBuf>,
    #[arg(long)] format: Option<String>,
    #[arg(long)] report: Option<PathBuf>,
    #[arg(long)] no_store: bool,
    #[arg(long)] workers: Option<usize>,
    #[arg(long)] email_variants: bool,
    #[arg(long)] email_variants_all: bool,
    #[arg(long)] domains: Option<String>,
    #[arg(long)] allow_domains: Option<String>,
    #[arg(long)] source: Option<String>,
    #[arg(long)] block_source: Option<String>,
    #[arg(long)] keep_dupes: bool,
    #[arg(long)] dedupe_by: Option<String>,
    #[arg(long)] dup_policy: Option<String>,
    #[arg(long)] dedupe_backend: Option<String>,
    #[arg(long)] filter_noise: bool,
    #[arg(long)] noise_keywords: Option<String>,
    #[arg(long)] strip_prefix: bool,
    #[arg(long)] delimiter: Option<String>,
    #[arg(long)] no_space_pairs: bool,
    #[arg(long)] min_pw_len: Option<usize>,
    #[arg(long)] max_pw_len: Option<usize>,
    #[arg(long)] require_digit: bool,
    #[arg(long)] require_upper: bool,
    #[arg(long)] require_symbol: bool,
    #[arg(long)] min_strength: Option<u32>,
    #[arg(long)] max_strength: Option<u32>,
    #[arg(long)] include_re: Option<String>,
    #[arg(long)] exclude_re: Option<String>,
    #[arg(long)] regex: Option<String>,
    #[arg(long)] sort: Option<String>,
    #[arg(long)] min_len: Option<usize>,
    #[arg(long)] max_len: Option<usize>,
    #[arg(long)] limit: Option<usize>,
    #[arg(long)] sample: Option<usize>,
    #[arg(long)] seed: Option<u64>,
    #[arg(long)] chunk_lines: Option<usize>,
    #[arg(long)] no_extract: bool,
    #[arg(long)] max_depth: Option<usize>,
    #[arg(long)] temp_dir: Option<PathBuf>,
    #[arg(long)] json: bool,
    #[arg(long)] quiet: bool,
    #[arg(long)] table: Option<String>,
}

fn apply_args(cfg: &mut Config, a: &RunArgs) -> Result<()> {
    let p = &mut cfg.pipeline;
    if let Some(w) = a.workers {
        p.workers = w.max(1);
    }
    if a.email_variants {
        p.email_variants = true;
    }
    if a.email_variants_all {
        p.email_variants_all = true;
    }
    if let Some(d) = &a.domains {
        p.filter_domains = cf_core::config::split_list_pub(d);
    }
    if let Some(d) = &a.allow_domains {
        p.allow_domains = cf_core::config::split_list_pub(d);
    }
    if let Some(d) = &a.source {
        p.allow_source = cf_core::config::split_list_pub(d);
    }
    if let Some(d) = &a.block_source {
        p.block_source = cf_core::config::split_list_pub(d);
    }
    if a.keep_dupes {
        p.deduplicate = false;
    }
    if let Some(m) = &a.dedupe_by {
        p.dedupe_mode = DedupeMode::parse(m);
    }
    if let Some(m) = &a.dup_policy {
        p.duplicate_policy = DuplicatePolicy::parse(m);
    }
    if let Some(b) = &a.dedupe_backend {
        p.dedupe_backend = DedupeBackend::parse(b);
    }
    if a.filter_noise {
        p.filter_noise = true;
    }
    if let Some(k) = &a.noise_keywords {
        p.noise_keywords = cf_core::config::split_list_pub(k);
    }
    if a.strip_prefix {
        p.strip_url_prefix = true;
    }
    if let Some(d) = &a.delimiter {
        p.delimiter = d.clone();
    }
    if a.no_space_pairs {
        p.allow_space_pairs = false;
    }
    if let Some(v) = a.min_pw_len {
        p.min_pw_len = v;
    }
    if let Some(v) = a.max_pw_len {
        p.max_pw_len = Some(v);
    }
    if a.require_digit {
        p.require_digit = true;
    }
    if a.require_upper {
        p.require_upper = true;
    }
    if a.require_symbol {
        p.require_symbol = true;
    }
    if let Some(v) = a.min_strength {
        p.min_strength = Some(v);
    }
    if let Some(v) = a.max_strength {
        p.max_strength = Some(v);
    }
    if let Some(v) = &a.include_re {
        p.include_re = Some(v.clone());
    }
    if let Some(v) = &a.exclude_re {
        p.exclude_re = Some(v.clone());
    }
    if let Some(v) = &a.regex {
        p.custom_regex = Some(v.clone());
    }
    if let Some(v) = &a.sort {
        p.sort = SortMode::parse(v);
    }
    if let Some(v) = a.min_len {
        p.min_len = Some(v);
    }
    if let Some(v) = a.max_len {
        p.max_len = Some(v);
    }
    if let Some(v) = a.limit {
        p.limit = Some(v);
    }
    if let Some(v) = a.sample {
        p.sample = Some(v);
    }
    if let Some(v) = a.seed {
        p.seed = v;
    }
    if let Some(v) = &a.format {
        if OutputFormat::parse(v).is_none() {
            return Err(cf_core::CfError::Config(format!("unknown --format {v}")));
        }
        cfg.output.format = Some(v.clone());
    }
    if let Some(v) = a.output.clone() {
        cfg.output.path = Some(v);
    }
    if let Some(v) = a.chunk_lines {
        cfg.output.chunk_lines = Some(v);
    }
    if let Some(v) = a.report.clone() {
        cfg.output.report_path = Some(v);
    }
    if let Some(v) = &a.table {
        cfg.output.sqlite_table = v.clone();
    }
    if a.no_extract {
        cfg.archive.auto_extract = false;
    }
    if let Some(v) = a.max_depth {
        cfg.archive.max_depth = v.max(1);
    }
    if let Some(v) = a.temp_dir.clone() {
        cfg.archive.temp_dir = Some(v);
    }
    cfg.validate()
}

fn make_progress(quiet: bool) -> Option<cf_pipeline::ProgressFn> {
    if quiet {
        return None;
    }
    Some(Arc::new(|p: ProgressSnapshot| {
        if p.phase == "ingest" {
            let pct = if p.bytes_total > 0 {
                (p.bytes_done as f64 / p.bytes_total as f64 * 100.0) as u32
            } else {
                0
            };
            eprint!(
                "\r[ingest] {}/{} files ({} / {}, {}%)   ",
                p.files_done,
                p.files_total,
                human_bytes(p.bytes_done),
                human_bytes(p.bytes_total),
                pct
            );
            let _ = std::io::stderr().flush();
        } else if p.phase == "done" {
            eprintln!();
        }
    }))
}

fn run_cmd(cfg: Config, a: &RunArgs, resume: bool) -> Result<()> {
    let mut cfg = cfg;
    apply_args(&mut cfg, a)?;
    let mut inputs = a.inputs.clone();
    let mut stdin_guard: Option<tempfile::NamedTempFile> = None;
    if inputs.is_empty() {
        if std::io::stdin().is_terminal() {
            return Err(cf_core::CfError::Config(
                "no inputs: pass files/dirs/globs or pipe data on stdin".into(),
            ));
        }
        let tmp_dir = cfg
            .archive
            .temp_dir
            .clone()
            .unwrap_or_else(std::env::temp_dir);
        std::fs::create_dir_all(&tmp_dir)?;
        let mut tmp = tempfile::Builder::new()
            .prefix("combo-forge-stdin-")
            .suffix(".txt")
            .tempfile_in(&tmp_dir)?;
        std::io::copy(&mut std::io::stdin(), &mut tmp)?;
        tmp.flush()?;
        inputs.push(tmp.path().to_string_lossy().to_string());
        stdin_guard = Some(tmp);
    }
    let store = if a.no_store { None } else { Some(Store::open(&cfg.store.path)?) };
    let label = inputs
        .first()
        .map(|s| std::path::Path::new(s).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| s.clone()))
        .unwrap_or_else(|| "dataset".to_string());
    let report_to_stderr = cfg.output.path.is_none();
    let req = RunRequest {
        label: label.clone(),
        inputs,
        output: cfg.output.path.clone(),
        format: None,
        resume,
        record_store: !a.no_store,
        cancelled_out: None,
    };
    let report = run_once(Arc::new(cfg), store, req, make_progress(a.quiet))?;
    if !a.quiet {
        let text = if a.json {
            serde_json::to_string_pretty(&report.stats)?
        } else {
            render_text_report(&report.stats, &report.label)
        };
        if report_to_stderr {
            eprintln!("{text}");
        } else {
            println!("{text}");
        }
    }
    drop(stdin_guard);
    Ok(())
}

#[cfg(windows)]
fn launched_in_own_console() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(lpdwprocesslist: *mut u32, dwprocesscount: u32) -> u32;
    }
    let mut list = [0u32; 8];
    let n = unsafe { GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32) };
    n == 1
}

#[cfg(not(windows))]
fn launched_in_own_console() -> bool {
    false
}

#[cfg(windows)]
fn hide_console_window() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleWindow() -> *mut core::ffi::c_void;
    }
    #[link(name = "user32")]
    extern "system" {
        fn ShowWindow(hwnd: *mut core::ffi::c_void, ncmdshow: i32) -> i32;
    }
    unsafe {
        let hwnd = GetConsoleWindow();
        if !hwnd.is_null() {
            ShowWindow(hwnd, 0);
        }
    }
}

#[cfg(not(windows))]
fn hide_console_window() {}

fn pause_before_exit() {
    if std::env::var_os("COMBO_FORGE_NO_PAUSE").is_some() || !launched_in_own_console() {
        return;
    }
    print!("\nPress Enter to exit...");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut cfg = Config::load_or_default(cli.config.as_deref())?;
    if let Some(l) = &cli.log_level {
        cfg.logging.level = l.clone();
    }
    let config_path = cli.config.clone().unwrap_or_else(Config::default_path);

    let gui_requested = matches!(cli.cmd, Some(Cmd::Gui));
    let double_clicked = cli.cmd.is_none() && !cli.interactive && launched_in_own_console();
    if gui_requested || double_clicked {
        if double_clicked {
            hide_console_window();
        }
        return cf_gui::run_gui(cfg, config_path).map_err(Into::into);
    }

    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(cfg.logging.level.clone()));
    let _ = tracing_subscriber::fmt().with_env_filter(env_filter).try_init();

    let result = run_cli(cfg, cli.cmd, config_path, cli.interactive);
    pause_before_exit();
    result
}

fn run_cli(
    mut cfg: Config,
    cmd: Option<Cmd>,
    config_path: PathBuf,
    force_interactive: bool,
) -> anyhow::Result<()> {
    let cmd = match cmd {
        Some(c) => c,
        None => {
            if force_interactive || std::io::stdin().is_terminal() {
                return interactive::run_interactive(cfg, config_path).map_err(Into::into);
            }
            use clap::CommandFactory;
            let mut c = Cli::command();
            c.print_help()?;
            println!();
            return Ok(());
        }
    };

    match cmd {
        Cmd::Run(a) => run_cmd(cfg, &a, false)?,
        Cmd::Resume(a) => run_cmd(cfg, &a, true)?,
        Cmd::Watch(w) => {
            apply_args(&mut cfg, &w.run)?;
            let store = if w.run.no_store { None } else { Some(Store::open(&cfg.store.path)?) };
            let n = cf_pipeline::watch::watch_loop(
                Arc::new(cfg),
                store,
                &w.r#in,
                &w.out,
                w.interval,
                w.max_rounds,
            )?;
            println!("watch finished: {n} file(s) processed");
        }
        Cmd::Bot => {
            let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
            rt.block_on(cf_telegram::run_bot(Arc::new(cfg)))?;
        }
        Cmd::Serve => {
            let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
            rt.block_on(cf_server::serve(Arc::new(cfg)))?;
        }
        Cmd::Explain { line } => {
            let parser = cf_parse::Parser::new(cfg.pipeline.clone())?;
            print!("{}", parser.explain(&line));
        }
        Cmd::Selftest => {
            selftest::run_selftest()?;
        }
        Cmd::Bench { n } => {
            bench::run_bench(&cfg, n)?;
        }
        Cmd::Ports { preferred } => {
            let p = preferred.unwrap_or(cfg.server.preferred_port);
            let chosen = pick_free_port_on(&cfg.server.host, p)?;
            println!("preferred={p} chosen={chosen} reserved={}", cf_core::ports::is_reserved(chosen));
        }
        Cmd::History { limit } => {
            let store = Store::open(&cfg.store.path)?;
            let rows = store.history(limit)?;
            if rows.is_empty() {
                println!("no history yet");
            } else {
                println!("{:<20} {:<30} {:>12} {:>12} {:>10}", "when", "label", "input", "output", "ms");
                for r in rows {
                    println!(
                        "{:<20} {:<30} {:>12} {:>12} {:>10}",
                        r.at.chars().take(19).collect::<String>(),
                        r.label.chars().take(30).collect::<String>(),
                        r.input_lines,
                        r.output_lines,
                        r.elapsed_ms
                    );
                }
            }
        }
        Cmd::Gui => {
            cf_gui::run_gui(cfg, config_path)?;
        }
        Cmd::Archive { file, out } => {
            let out_dir = out.unwrap_or_else(|| PathBuf::from("expanded"));
            let stats = cf_archive::expand_archive_to_dir(&file, &out_dir)?;
            println!(
                "expanded {} -> {} ({} archive(s), {} entries, {}, {} leaf file(s))",
                file.display(),
                out_dir.display(),
                stats.archives_expanded,
                stats.archive_entries,
                human_bytes(stats.archive_bytes),
                stats.output_lines
            );
        }
    }
    Ok(())
}
