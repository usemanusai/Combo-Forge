use crate::runner::run_once;
use crate::RunRequest;
use cf_core::config::Config;
use cf_core::util::now_iso;
use cf_core::Result;
use cf_store::Store;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// Polls `in_dir` every `interval_secs`, cleans each new/changed file into `out_dir`.
pub fn watch_loop(
    cfg: Arc<Config>,
    store: Option<Arc<Store>>,
    in_dir: &Path,
    out_dir: &Path,
    interval_secs: u64,
    max_rounds: u64,
) -> Result<u64> {
    std::fs::create_dir_all(in_dir)?;
    std::fs::create_dir_all(out_dir)?;
    let mut seen: HashMap<PathBuf, (u64, Option<SystemTime>)> = HashMap::new();
    let mut handled = 0u64;
    let mut rounds = 0u64;
    tracing::info!("watching {} -> {} every {}s", in_dir.display(), out_dir.display(), interval_secs.max(1));
    loop {
        for entry in std::fs::read_dir(in_dir)?.filter_map(|e| e.ok()) {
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
            let req = RunRequest {
                label: p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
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
                        p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                        out.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                        rep.stats.output_lines,
                        rep.stats.elapsed_ms as f64 / 1000.0
                    );
                    seen.insert(p.clone(), (size, mtime));
                }
                Err(e) => {
                    tracing::error!("watch failed on {}: {e}", p.display());
                    seen.insert(p.clone(), (size, mtime));
                }
            }
        }
        rounds += 1;
        if max_rounds > 0 && rounds >= max_rounds {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(interval_secs.max(1)));
    }
    Ok(handled)
}
