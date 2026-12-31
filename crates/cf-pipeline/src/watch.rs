use crate::runner::run_once;
use crate::RunRequest;
use cf_core::config::Config;
use cf_core::util::now_iso;
use cf_core::Result;
use cf_store::Store;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// One processed file reported by the watch loop.
#[derive(Debug, Clone)]
pub struct WatchEvent {
    pub file: String,
    pub output: String,
    pub lines: u64,
    pub elapsed_ms: u64,
    pub error: Option<String>,
}

pub type WatchCallback = Arc<dyn Fn(WatchEvent) + Send + Sync>;

/// Polls `in_dir` every `interval_secs`, cleans each new/changed file into `out_dir`.
pub fn watch_loop(
    cfg: Arc<Config>,
    store: Option<Arc<Store>>,
    in_dir: &Path,
    out_dir: &Path,
    interval_secs: u64,
    max_rounds: u64,
) -> Result<u64> {
    let never = Arc::new(AtomicBool::new(false));
    watch_loop_with_stop(cfg, store, in_dir, out_dir, interval_secs, max_rounds, never, None)
}

/// Same as [`watch_loop`], but stops when `stop` becomes true and reports every
/// processed file through `on_event`.
pub fn watch_loop_with_stop(
    cfg: Arc<Config>,
    store: Option<Arc<Store>>,
    in_dir: &Path,
    out_dir: &Path,
    interval_secs: u64,
    max_rounds: u64,
    stop: Arc<AtomicBool>,
    on_event: Option<WatchCallback>,
) -> Result<u64> {
    std::fs::create_dir_all(in_dir)?;
    std::fs::create_dir_all(out_dir)?;
    let mut seen: HashMap<PathBuf, (u64, Option<SystemTime>)> = HashMap::new();
    let mut handled = 0u64;
    let mut rounds = 0u64;
    tracing::info!("watching {} -> {} every {}s", in_dir.display(), out_dir.display(), interval_secs.max(1));
    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        for entry in std::fs::read_dir(in_dir)?.filter_map(|e| e.ok()) {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let size = meta.len();
            let mtime = meta.modified().ok();
            if let Some((s, t)) = seen.get(&p) {
                if *s == size && *t == mtime {
                    continue;
                }
            }
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
            let out = out_dir.join(format!("{}_{}_cleaned.txt", stem, cf_core::util::stamp_compact()));
            let file_name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let out_name = out.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let req = RunRequest {
                label: file_name.clone(),
                inputs: vec![p.to_string_lossy().to_string()],
                output: Some(out.clone()),
                format: None,
                resume: false,
                record_store: true,
                cancelled_out: None,
            };
            match run_once(cfg.clone(), store.clone(), req, None) {
                Ok(rep) => {
                    handled += 1;
                    tracing::info!(
                        "[{}] {} -> {} ({} lines in {:.2}s)",
                        now_iso(),
                        file_name,
                        out_name,
                        rep.stats.output_lines,
                        rep.stats.elapsed_ms as f64 / 1000.0
                    );
                    if let Some(cb) = &on_event {
                        cb(WatchEvent {
                            file: file_name,
                            output: out.to_string_lossy().to_string(),
                            lines: rep.stats.output_lines,
                            elapsed_ms: rep.stats.elapsed_ms,
                            error: None,
                        });
                    }
                    seen.insert(p.clone(), (size, mtime));
                }
                Err(e) => {
                    tracing::error!("watch failed on {}: {e}", p.display());
                    if let Some(cb) = &on_event {
                        cb(WatchEvent {
                            file: file_name,
                            output: out.to_string_lossy().to_string(),
                            lines: 0,
                            elapsed_ms: 0,
                            error: Some(e.to_string()),
                        });
                    }
                    seen.insert(p.clone(), (size, mtime));
                }
            }
        }
        rounds += 1;
        if max_rounds > 0 && rounds >= max_rounds {
            break;
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(interval_secs.max(1));
        while std::time::Instant::now() < deadline {
            if stop.load(Ordering::SeqCst) {
                return Ok(handled);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(handled)
}
