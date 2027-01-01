use crate::state::{
    lock, shared, BotState, RunOutcome, RunState, Shared, WatchState,
};
use cf_core::config::Config;
use cf_core::util::now_iso;
use cf_core::Result;
use cf_pipeline::report::render_text_report;
use cf_pipeline::runner::run_once_with_cancel;
use cf_pipeline::watch::{watch_loop_with_stop, WatchEvent};
use cf_pipeline::{ProgressSnapshot, RunRequest};
use cf_store::Store;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

pub fn open_path(path: &Path) {
    let target = path.to_string_lossy().to_string();
    let _ = open_target(&target);
}

pub fn open_url(url: &str) {
    let _ = open_target(url);
}

fn open_target(target: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn()
            .map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(target).spawn().map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(target).spawn().map(|_| ())
    }
}

/// Writes every credential matching the optional run filter and search needle
/// to `path` as RFC 4180 CSV. Returns the number of rows written.
pub fn export_credentials_csv(
    store: &Store,
    run_id: Option<i64>,
    needle: Option<&str>,
    path: &Path,
) -> Result<usize> {
    let mut out = String::from("id,run_id,login,password,provider,strength,source\n");
    let page = 2000usize;
    let mut offset = 0usize;
    let mut total = 0usize;
    loop {
        let rows = match run_id {
            Some(id) => store.query_credentials_by_run(id, page, offset, needle)?,
            None => store.query_credentials(page, offset, needle)?,
        };
        if rows.is_empty() {
            break;
        }
        for r in &rows {
            out.push_str(&format!(
                "{},{},{},{},{},{},{}\n",
                r.id,
                r.run_id,
                csv_field(&r.login),
                csv_field(&r.password),
                csv_field(&r.provider),
                r.strength,
                csv_field(&r.source)
            ));
        }
        total += rows.len();
        offset += rows.len();
        if rows.len() < page {
            break;
        }
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, out)?;
    Ok(total)
}

pub fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Starts a pipeline run on a worker thread. Progress snapshots and the final
/// outcome are published through `state`; the UI polls them each frame.
pub fn spawn_run(
    ctx: egui::Context,
    cfg: Config,
    store: Option<Arc<Store>>,
    req: RunRequest,
    state: &mut RunState,
) {
    state.running = true;
    state.started = Some(Instant::now());
    state.last_error = None;
    state.last_cancelled = false;
    state.cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    *lock(&state.progress) = None;
    *lock(&state.outcome) = None;

    let cancel = state.cancel.clone();
    let progress = state.progress.clone();
    let outcome = state.outcome.clone();
    let label = req.label.clone();
    let ctx_progress = ctx.clone();
    let ctx_done = ctx.clone();

    let progress_fn: cf_pipeline::ProgressFn = Arc::new(move |p: ProgressSnapshot| {
        *lock(&progress) = Some(p);
        ctx_progress.request_repaint();
    });

    let spawned = std::thread::Builder::new()
        .name("cf-gui-run".into())
        .spawn(move || {
            let res = run_once_with_cancel(Arc::new(cfg), store, req, Some(progress_fn), cancel);
            let out = match res {
                Ok(rep) => {
                    let report_text = render_text_report(&rep.stats, &rep.label);
                    tracing::info!(
                        "run finished: {} — {} in, {} out, {} ms{}",
                        rep.label,
                        rep.stats.total_input,
                        rep.stats.output_lines,
                        rep.stats.elapsed_ms,
                        if rep.cancelled { " (cancelled)" } else { "" }
                    );
                    Ok(RunOutcome {
                        label: rep.label.clone(),
                        stats: rep.stats.clone(),
                        output_paths: rep.output_paths.clone(),
                        cancelled: rep.cancelled,
                        report_text,
                        finished_at: now_iso(),
                    })
                }
                Err(e) => {
                    tracing::error!("run failed: {e}");
                    Err(e.to_string())
                }
            };
            *lock(&outcome) = Some(out);
            ctx_done.request_repaint();
        });
    if let Err(e) = spawned {
        state.running = false;
        state.last_error = Some(format!("could not start run thread: {e}"));
        *lock(&state.outcome) = Some(Err(format!("could not start run thread: {e}")));
    } else {
        tracing::info!("run started: {label}");
    }
}

/// Starts the folder watcher on a worker thread.
pub fn spawn_watch(
    ctx: egui::Context,
    cfg: Config,
    store: Option<Arc<Store>>,
    in_dir: PathBuf,
    out_dir: PathBuf,
    interval_secs: u64,
    max_rounds: u64,
    state: &mut WatchState,
) {
    state.running = true;
    state.stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    state.done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    state.handled.store(0, Ordering::SeqCst);
    *lock(&state.events) = Vec::new();
    *lock(&state.last_error) = None;

    let stop = state.stop.clone();
    let done = state.done.clone();
    let events = state.events.clone();
    let handled = state.handled.clone();
    let last_error = state.last_error.clone();
    let ctx_cb = ctx.clone();
    let ctx_done = ctx.clone();

    let cb: cf_pipeline::watch::WatchCallback = Arc::new(move |ev: WatchEvent| {
        if ev.error.is_none() {
            handled.fetch_add(1, Ordering::SeqCst);
        }
        let mut g = lock(&events);
        g.push(ev);
        if g.len() > 500 {
            let drop_n = g.len() - 500;
            g.drain(0..drop_n);
        }
        ctx_cb.request_repaint();
    });

    let spawned = std::thread::Builder::new()
        .name("cf-gui-watch".into())
        .spawn(move || {
            let res = watch_loop_with_stop(
                Arc::new(cfg),
                store,
                &in_dir,
                &out_dir,
                interval_secs,
                max_rounds,
                stop,
                Some(cb),
            );
            if let Err(e) = res {
                tracing::error!("watch failed: {e}");
                *lock(&last_error) = Some(e.to_string());
            } else {
                tracing::info!("watch stopped");
            }
            done.store(true, Ordering::SeqCst);
            ctx_done.request_repaint();
        });
    if let Err(e) = spawned {
        state.running = false;
        *lock(&state.last_error) = Some(format!("could not start watch thread: {e}"));
    }
}

/// Starts the Telegram bot on a worker thread with its own tokio runtime.
pub fn spawn_bot(ctx: egui::Context, cfg: Config, state: &mut BotState) {
    state.running = true;
    state.stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    state.done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    *lock(&state.last_error) = None;

    let stop = state.stop.clone();
    let done = state.done.clone();
    let last_error = state.last_error.clone();
    let ctx_done = ctx.clone();

    let spawned = std::thread::Builder::new()
        .name("cf-gui-bot".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => {
                    *lock(&last_error) = Some(format!("tokio runtime: {e}"));
                    done.store(true, Ordering::SeqCst);
                    ctx_done.request_repaint();
                    return;
                }
            };
            let res = rt.block_on(cf_telegram::run_bot_until(Arc::new(cfg), stop));
            if let Err(e) = res {
                tracing::error!("telegram bot failed: {e}");
                *lock(&last_error) = Some(e.to_string());
            } else {
                tracing::info!("telegram bot stopped");
            }
            done.store(true, Ordering::SeqCst);
            ctx_done.request_repaint();
        });
    if let Err(e) = spawned {
        state.running = false;
        *lock(&state.last_error) = Some(format!("could not start bot thread: {e}"));
    }
}

/// Runs archive extraction on a worker thread.
pub fn spawn_archive(
    ctx: egui::Context,
    file: PathBuf,
    out_dir: PathBuf,
    result: Shared<Option<std::result::Result<String, String>>>,
) {
    *lock(&result) = None;
    let ctx_done = ctx.clone();
    let _ = std::thread::Builder::new().name("cf-gui-archive".into()).spawn(move || {
        let out = match cf_archive::expand_archive_to_dir(&file, &out_dir) {
            Ok(stats) => {
                let text = format!(
                    "expanded {} -> {}\narchives expanded: {}\narchive entries: {}\narchive bytes: {} ({})\nleaf files: {}",
                    file.display(),
                    out_dir.display(),
                    stats.archives_expanded,
                    stats.archive_entries,
                    stats.archive_bytes,
                    cf_core::util::human_bytes(stats.archive_bytes),
                    stats.output_lines
                );
                tracing::info!("archive extracted: {} -> {}", file.display(), out_dir.display());
                Ok(text)
            }
            Err(e) => {
                tracing::error!("archive extraction failed: {e}");
                Err(e.to_string())
            }
        };
        *lock(&result) = Some(out);
        ctx_done.request_repaint();
    });
}

/// Runs parser + store self-tests on a worker thread.
pub fn spawn_selftest(ctx: egui::Context, result: Shared<Option<std::result::Result<String, String>>>) {
    *lock(&result) = None;
    let ctx_done = ctx.clone();
    let _ = std::thread::Builder::new().name("cf-gui-selftest".into()).spawn(move || {
        let out = match cf_pipeline::diagnostics::run_selftest() {
            Ok(lines) => Ok(lines.join("\n")),
            Err(e) => Err(e.to_string()),
        };
        *lock(&result) = Some(out);
        ctx_done.request_repaint();
    });
}

/// Runs the parser benchmark on a worker thread.
pub fn spawn_bench(
    ctx: egui::Context,
    cfg: Config,
    n: usize,
    result: Shared<Option<std::result::Result<String, String>>>,
) {
    *lock(&result) = None;
    let ctx_done = ctx.clone();
    let _ = std::thread::Builder::new().name("cf-gui-bench".into()).spawn(move || {
        let out = match cf_pipeline::diagnostics::run_bench(&cfg, n) {
            Ok(r) => Ok(format!(
                "bench: {} lines in {:.3}s -> {:.0} lines/sec, {} combos",
                r.lines, r.seconds, r.lines_per_sec, r.combos
            )),
            Err(e) => Err(e.to_string()),
        };
        *lock(&result) = Some(out);
        ctx_done.request_repaint();
    });
}

pub fn shared_result() -> Shared<Option<std::result::Result<String, String>>> {
    shared(None)
}

/// Joins the selected output directory and filename into the final output path.
pub fn quick_output_path(dir: &str, filename: &str) -> PathBuf {
    let name = filename.trim();
    let dir = dir.trim();
    if dir.is_empty() {
        PathBuf::from(name)
    } else {
        Path::new(dir).join(name)
    }
}

/// Runs the simple Quick clean workflow on a worker thread: one input file to
/// one output file, with progress snapshots and a line-oriented log.
pub fn spawn_quick(
    ctx: egui::Context,
    cfg: Config,
    store: Option<Arc<Store>>,
    inputs: Vec<String>,
    output_path: PathBuf,
    state: &mut crate::state::QuickState,
) {
    state.running = true;
    state.started = Some(Instant::now());
    state.last_error = None;
    state.last_output = None;
    state.cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    *lock(&state.progress) = None;
    *lock(&state.outcome) = None;
    {
        let mut log = lock(&state.log);
        log.clear();
        log.push(format!("Starting processing: {} input(s)", inputs.len()));
        for i in &inputs {
            log.push(format!("  input: {i}"));
        }
        log.push(format!("  output: {}", output_path.display()));
    }

    let cancel = state.cancel.clone();
    let progress = state.progress.clone();
    let log = state.log.clone();
    let outcome = state.outcome.clone();
    let ctx_progress = ctx.clone();
    let ctx_done = ctx.clone();
    let output_for_req = output_path.clone();
    let label = inputs
        .first()
        .map(|s| {
            Path::new(s)
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_else(|| s.clone())
        })
        .unwrap_or_else(|| "dataset".to_string());

    let log_progress = log.clone();
    let progress_fn: cf_pipeline::ProgressFn = Arc::new(move |p: ProgressSnapshot| {
        let mut log = lock(&log_progress);
        let last_logged = log
            .iter()
            .rev()
            .find_map(|l| l.strip_prefix("Processed ").and_then(|r| r.split(' ').next()).and_then(|n| n.parse::<u64>().ok()))
            .unwrap_or(0);
        if p.lines_in >= last_logged + 1000 {
            log.push(format!("Processed {} lines...", p.lines_in));
        }
        if p.phase == "done" {
            log.push(format!("Processed {} lines...", p.lines_in));
        }
        *lock(&progress) = Some(p);
        ctx_progress.request_repaint();
    });

    let spawned = std::thread::Builder::new()
        .name("cf-gui-quick".into())
        .spawn(move || {
            let req = RunRequest {
                label: label.clone(),
                inputs: inputs.clone(),
                output: Some(output_for_req.clone()),
                format: None,
                resume: false,
                record_store: true,
                cancelled_out: None,
            };
            let res = run_once_with_cancel(Arc::new(cfg), store, req, Some(progress_fn), cancel);
            let out = match res {
                Ok(rep) => {
                    let report_text = render_text_report(&rep.stats, &rep.label);
                    let final_path = rep.output_paths.first().cloned().unwrap_or(output_for_req.clone());
                    {
                        let mut log = lock(&log);
                        if rep.cancelled {
                            log.push(format!("Processing cancelled. Partial output: {}", final_path.display()));
                        } else {
                            log.push(format!("Processing complete. Output written to: {}", final_path.display()));
                        }
                        log.push(format!(
                            "input lines: {} | clean combos: {} | output lines: {} | duplicates: {} | invalid: {} | elapsed: {} ms",
                            rep.stats.total_input,
                            rep.stats.cleaned_combos,
                            rep.stats.output_lines,
                            rep.stats.duplicates_removed,
                            rep.stats.dropped_invalid,
                            rep.stats.elapsed_ms
                        ));
                    }
                    tracing::info!(
                        "quick clean finished: {} -> {} ({} lines)",
                        rep.label,
                        final_path.display(),
                        rep.stats.output_lines
                    );
                    Ok(crate::state::QuickOutcome {
                        output: final_path,
                        report_text,
                        stats: rep.stats.clone(),
                        cancelled: rep.cancelled,
                    })
                }
                Err(e) => {
                    lock(&log).push(format!("Error: {e}"));
                    tracing::error!("quick clean failed: {e}");
                    Err(e.to_string())
                }
            };
            *lock(&outcome) = Some(out);
            ctx_done.request_repaint();
        });
    if let Err(e) = spawned {
        state.running = false;
        state.last_error = Some(format!("could not start processing thread: {e}"));
        *lock(&state.outcome) = Some(Err(format!("could not start processing thread: {e}")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_fields_are_escaped() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field("line\nbreak"), "\"line\nbreak\"");
    }

    #[test]
    fn export_writes_matching_rows() {
        let store = Store::open_in_memory().unwrap();
        let id = store.begin_run("t", "{}").unwrap();
        store
            .insert_credentials(
                id,
                &[
                    ("a@x.com".into(), "pw,1".into(), 40, "x.com".into()),
                    ("b@y.com".into(), "pw2".into(), 50, "y.com".into()),
                ],
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("creds.csv");
        let n = export_credentials_csv(&store, Some(id), None, &path).unwrap();
        assert_eq!(n, 2);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("id,run_id,login,password,provider,strength,source\n"));
        assert!(text.contains("\"pw,1\""));
        assert!(text.contains("b@y.com"));
        let n2 = export_credentials_csv(&store, Some(id), Some("b@y"), &path).unwrap();
        assert_eq!(n2, 1);
    }
}
