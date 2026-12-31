use crate::dedupe::Deduper;
use crate::emitter::{Emitter, SinkFactory};
use crate::reader;
use crate::sorter::ExternalSorter;
use crate::source;
use cf_archive::Expander;
use cf_core::checkpoint::Checkpoint;
use cf_core::config::Config;
use cf_core::metrics::Stats;
use cf_core::model::{DuplicatePolicy, OutputFormat, SortMode};
use cf_core::util::sha256_hex;
use cf_core::{CfError, Result};
use cf_parse::engine::{detect_delimiter, parse_delim, Parser};
use cf_parse::RejectReason;
use cf_sink::{create_sink_with_shards, read_all_lines_for_resume, SinkOptions};
use cf_store::Store;
use crossbeam_channel::bounded;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Default)]
pub struct ProgressSnapshot {
    pub phase: String,
    pub lines_in: u64,
    pub lines_out: u64,
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

pub type ProgressFn = Arc<dyn Fn(ProgressSnapshot) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct RunRequest {
    pub label: String,
    pub inputs: Vec<String>,
    pub output: Option<PathBuf>,
    pub format: Option<OutputFormat>,
    pub resume: bool,
    pub record_store: bool,
    pub cancelled_out: Option<Arc<AtomicBool>>,
}

impl RunRequest {
    pub fn new(label: impl Into<String>, inputs: Vec<String>) -> Self {
        Self {
            label: label.into(),
            inputs,
            output: None,
            format: None,
            resume: false,
            record_store: true,
            cancelled_out: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RunReport {
    pub run_id: Option<i64>,
    pub label: String,
    pub stats: Stats,
    pub output_paths: Vec<PathBuf>,
    pub cancelled: bool,
}

pub struct Pipeline {
    pub cfg: Arc<Config>,
    pub store: Option<Arc<Store>>,
    pub progress: Option<ProgressFn>,
    pub cancel: Arc<AtomicBool>,
    owns_cancel: bool,
}

struct Batch {
    delim: char,
    lines: Vec<String>,
}

struct Parsed {
    entries: Vec<String>,
    stats: Stats,
}

impl Pipeline {
    pub fn new(cfg: Arc<Config>, store: Option<Arc<Store>>, progress: Option<ProgressFn>) -> Self {
        Self { cfg, store, progress, cancel: Arc::new(AtomicBool::new(false)), owns_cancel: true }
    }

    pub fn with_cancel(
        cfg: Arc<Config>,
        store: Option<Arc<Store>>,
        progress: Option<ProgressFn>,
        cancel: Arc<AtomicBool>,
    ) -> Self {
        Self { cfg, store, progress, cancel, owns_cancel: false }
    }

    fn progress_emit(&self, p: ProgressSnapshot) {
        if let Some(cb) = &self.progress {
            cb(p);
        }
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn execute(&self, req: RunRequest) -> Result<RunReport> {
        let t0 = Instant::now();
        let cfg = self.cfg.clone();
        let opts = cfg.pipeline.clone();
        let cancel = self.cancel.clone();
        if self.owns_cancel {
            cancel.store(false, Ordering::SeqCst);
        }
        if let Some(co) = &req.cancelled_out {
            co.store(false, Ordering::SeqCst);
        }

        let parser = Arc::new(Parser::new(opts.clone())?);

        // ── sources ──────────────────────────────────────────────────
        let sources = source::resolve_sources(&req.inputs, &cfg.archive)?;
        if sources.is_empty() {
            return Err(CfError::Pipeline("no input files found".into()));
        }
        let total_bytes: u64 = sources.iter().map(|s| s.size).sum();
        let total_files = sources.len() as u64;

        // ── output / resume ──────────────────────────────────────────
        let output_path = req.output.clone().or_else(|| cfg.output.path.clone());
        let out_fmt = req
            .format
            .or_else(|| cfg.output.format.as_deref().and_then(OutputFormat::parse))
            .unwrap_or_else(|| output_path.as_deref().map(OutputFormat::from_path).unwrap_or(OutputFormat::Txt));
        let options_hash = sha256_hex(serde_json::to_string(&opts)?.as_bytes());
        let ckpt_path = output_path.as_ref().map(|p| Checkpoint::path_for(p));
        let mut completed: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut resumed_from: Vec<String> = Vec::new();
        if req.resume {
            match (&output_path, &ckpt_path) {
                (Some(op), Some(cp)) if cp.exists() => {
                    if !out_fmt.supports_append() {
                        return Err(CfError::Pipeline(format!(
                            "resume requires an appendable output (.txt/.jsonl), got {:?}",
                            out_fmt
                        )));
                    }
                    if opts.sort.is_buffered() || opts.sample.is_some() {
                        return Err(CfError::Pipeline(
                            "resume is not supported with sorting or sampling (global output order cannot be restored)"
                                .into(),
                        ));
                    }
                    if opts.deduplicate && opts.duplicate_policy == DuplicatePolicy::Last {
                        return Err(CfError::Pipeline(
                            "resume is not supported with duplicate_policy=last (earlier output entries cannot be replaced)"
                                .into(),
                        ));
                    }
                    let ck = Checkpoint::load(cp)?;
                    if ck.options_hash != options_hash {
                        return Err(CfError::Pipeline(
                            "options changed since the checkpoint was written; refusing to resume".into(),
                        ));
                    }
                    for f in &ck.completed_sources {
                        completed.insert(f.clone());
                    }
                    resumed_from = ck.completed_sources.clone();
                    tracing::info!("resuming: {} source(s) already done", resumed_from.len());
                    if !op.exists() {
                        tracing::warn!("checkpoint exists but output {} is missing; starting fresh", op.display());
                        completed.clear();
                    }
                }
                _ => {
                    return Err(CfError::Pipeline(
                        "resume requested but no checkpoint file was found next to the output".into(),
                    ));
                }
            }
        }
        let mut ckpt: Option<Checkpoint> = if req.resume && !completed.is_empty() {
            let mut c = Checkpoint::new(
                &options_hash,
                &output_path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            );
            c.completed_sources = resumed_from.clone();
            Some(c)
        } else if output_path.is_some() && cfg.output.write_checkpoint {
            Some(Checkpoint::new(
                &options_hash,
                &output_path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            ))
        } else {
            None
        };

        // ── store run ────────────────────────────────────────────────
        let mut run_id: Option<i64> = None;
        if req.record_store {
            if let Some(st) = &self.store {
                let meta = serde_json::json!({
                    "inputs": req.inputs,
                    "output": output_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                    "workers": opts.workers,
                    "sort": opts.sort.as_str(),
                });
                run_id = Some(st.begin_run(&req.label, &meta.to_string())?);
            }
        }

        // ── delimiter (sampled from the first text-ish source) ───────
        let delim = match parse_delim(&opts.delimiter) {
            Some(d) => d,
            None => {
                let mut sample: Vec<String> = Vec::new();
                if let Some(first) = sources.iter().find(|s| s.size > 0) {
                    if let Ok(head) = reader::collect_head(&first.path, 200) {
                        sample = head;
                    }
                }
                detect_delimiter(&sample)
            }
        };
        tracing::debug!("delimiter = {:?}", delim);

        // ── sink factory ─────────────────────────────────────────────
        let sink_opts = SinkOptions {
            append: req.resume,
            html_preview_lines: cfg.output.html_preview_lines,
            sqlite_table: cfg.output.sqlite_table.clone(),
            run_label: req.label.clone(),
        };
        let factory: Option<SinkFactory> = match &output_path {
            Some(p) => {
                let p = p.clone();
                let so = sink_opts.clone();
                let chunk = cfg.output.chunk_lines;
                Some(Box::new(move || create_sink_with_shards(&p, out_fmt, &so, chunk)))
            }
            None => None,
        };
        let stdout_factory: Option<SinkFactory> = if output_path.is_none() {
            Some(Box::new(|| Ok(Box::new(cf_sink::StdoutSink::default()) as Box<dyn cf_sink::Sink>)))
        } else {
            None
        };

        // ── channels ─────────────────────────────────────────────────
        let (batch_tx, batch_rx) = bounded::<Batch>(opts.queue_depth.max(1));
        let (parsed_tx, parsed_rx) = bounded::<Parsed>(opts.queue_depth.max(1));

        // ── deduper (with resume preload) ────────────────────────────
        let last_policy = opts.deduplicate && opts.duplicate_policy == DuplicatePolicy::Last;
        let mut deduper = if last_policy { None } else { Deduper::build(&opts, self.store.clone(), run_id) };
        if req.resume {
            if let (Some(d), Some(op)) = (deduper.as_mut(), &output_path) {
                if op.exists() && out_fmt == OutputFormat::Txt {
                    let mut n = 0u64;
                    read_all_lines_for_resume(op, |line| {
                        let key = cf_parse::dedupe_key(opts.dedupe_mode, line);
                        let _ = d.check_add(&key);
                        n += 1;
                    })?;
                    tracing::info!("resume preload: {} existing output lines", n);
                }
            }
        }

        // ── sorter (if buffered output) ──────────────────────────────
        let needs_sort = opts.sort.is_buffered() || opts.sample.is_some();
        let tmp_root = match &cfg.archive.temp_dir {
            Some(d) => {
                fs::create_dir_all(d)?;
                d.clone()
            }
            None => std::env::temp_dir(),
        };
        let sorter = if needs_sort {
            Some(ExternalSorter::new(opts.sort, opts.seed, opts.sort_chunk_lines, &tmp_root)?)
        } else {
            None
        };
        let _ = SortMode::Keep;

        // ── workers ──────────────────────────────────────────────────
        let workers = opts.workers.max(1);
        let mut worker_handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let rx = batch_rx.clone();
            let tx = parsed_tx.clone();
            let parser_w = parser.clone();
            let cancel_w = cancel.clone();
            let h = std::thread::Builder::new()
                .name("cf-parse".to_string())
                .spawn(move || {
                    while let Ok(batch) = rx.recv() {
                        if cancel_w.load(Ordering::Relaxed) {
                            break;
                        }
                        let mut st = Stats::default();
                        let mut entries: Vec<String> = Vec::with_capacity(batch.lines.len());
                        for raw in &batch.lines {
                            st.total_input += 1;
                            let oc = parser_w.parse_line_with_delim(raw, batch.delim);
                            st.urls_stripped += oc.urls_stripped as u64;
                            if oc.prefix_stripped {
                                st.prefix_stripped += 1;
                            }
                            match oc.credential {
                                Some(cred) => {
                                    st.cleaned_combos += 1;
                                    st.strength_sum += oc.strength as u64;
                                    st.strength_counts[cf_parse::strength::bucket_index(oc.strength)] += 1;
                                    *st.providers.entry(cred.provider()).or_insert(0) += 1;
                                    if let Some(h) = &oc.source_host {
                                        *st.sources.entry(h.clone()).or_insert(0) += 1;
                                    }
                                    let exp = parser_w.expand_entries(&cred);
                                    if exp.len() > 1 {
                                        st.variants_generated += exp.len() as u64;
                                    }
                                    entries.extend(exp);
                                }
                                None => match oc.reject.unwrap_or(RejectReason::NoCredential) {
                                    RejectReason::Empty | RejectReason::NoCredential => st.dropped_invalid += 1,
                                    RejectReason::Noise => st.dropped_noise += 1,
                                    RejectReason::RegexExcluded | RejectReason::RegexNotIncluded => st.dropped_regex += 1,
                                    RejectReason::DomainBlocked => st.dropped_domain += 1,
                                    RejectReason::DomainNotAllowed => st.dropped_allow += 1,
                                    RejectReason::SourceBlocked | RejectReason::SourceNotAllowed => st.dropped_source += 1,
                                    RejectReason::PasswordPolicy => st.dropped_pw_policy += 1,
                                    RejectReason::TooWeak | RejectReason::TooStrong => st.dropped_strength += 1,
                                },
                            }
                        }
                        if tx.send(Parsed { entries, stats: st }).is_err() {
                            break;
                        }
                    }
                })?;
            worker_handles.push(h);
        }
        drop(parsed_tx);

        // ── sink thread ──────────────────────────────────────────────
        let cancel_sink = cancel.clone();
        let store_for_sink = self.store.clone();
        let record_creds = cfg.store.record_credentials && self.store.is_some() && run_id.is_some();
        let sink_factory = factory.or(stdout_factory);
        let sink_opts = opts.clone();
        let sink_handle = std::thread::Builder::new()
            .name("cf-sink".to_string())
            .spawn(move || -> Result<Stats> {
                let mut em = Emitter::new(sink_opts, deduper, sorter, sink_factory, store_for_sink, run_id, cancel_sink.clone());
                em.set_record_creds(record_creds);
                let mut err: Option<CfError> = None;
                while let Ok(p) = parsed_rx.recv() {
                    em.stats.merge(&p.stats);
                    if err.is_some() {
                        continue;
                    }
                    for e in p.entries {
                        if let Err(x) = em.emit(e) {
                            cancel_sink.store(true, Ordering::SeqCst);
                            err = Some(x);
                            break;
                        }
                    }
                }
                if let Some(e) = err {
                    return Err(e);
                }
                em.finish()
            })?;

        // ── producer (this thread) ───────────────────────────────────
        let expander = Expander::new(cfg.archive.clone());
        let mut orch_stats = Stats::default();
        let mut errors: Vec<String> = Vec::new();
        let mut files_done = 0u64;
        let mut bytes_done = 0u64;
        let mut ckpt_dirty = 0u64;

        for sf in &sources {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let fp = fingerprint(&sf.path);
            if completed.contains(&fp) {
                files_done += 1;
                bytes_done += sf.size;
                continue;
            }
            orch_stats.input_files += 1;
            orch_stats.input_bytes += sf.size;

            let expansion = match expander.expand_source(&sf.path, &mut orch_stats) {
                Ok(e) => e,
                Err(e) => {
                    orch_stats.failed_files += 1;
                    if errors.len() < 200 {
                        errors.push(format!("{}: {e}", sf.display));
                    }
                    continue;
                }
            };

            for leaf in &expansion.leaves {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let mut batch: Vec<String> = Vec::with_capacity(opts.batch_lines.max(1));
                let tx = &batch_tx;
                let cancel_c = &cancel;
                let res = reader::for_each_line(leaf, |line| {
                    if cancel_c.load(Ordering::Relaxed) {
                        return;
                    }
                    batch.push(line.to_string());
                    if batch.len() >= opts.batch_lines.max(1) {
                        let to_send = std::mem::take(&mut batch);
                        let _ = tx.send(Batch { delim, lines: to_send });
                    }
                });
                if let Err(e) = res {
                    orch_stats.failed_files += 1;
                    if errors.len() < 200 {
                        errors.push(format!("{}: {e}", leaf.display()));
                    }
                }
                if !batch.is_empty() && !cancel.load(Ordering::Relaxed) {
                    let to_send = std::mem::take(&mut batch);
                    let _ = batch_tx.send(Batch { delim, lines: to_send });
                }
                orch_stats.processed_files += 1;
            }
            let _keep = expansion.tmp;
            completed.insert(fp.clone());
            if let Some(c) = ckpt.as_mut() {
                c.completed_sources.push(fp);
            }
            files_done += 1;
            bytes_done += sf.size;
            ckpt_dirty += 1;
            if ckpt_dirty >= cfg.pipeline.checkpoint_every_files.max(1) {
                if let Some(c) = ckpt.as_mut() {
                    if let Some(cp) = &ckpt_path {
                        if let Err(e) = c.save(cp) {
                            tracing::warn!("checkpoint save failed: {e}");
                        }
                    }
                }
                ckpt_dirty = 0;
            }
            self.progress_emit(ProgressSnapshot {
                phase: "ingest".to_string(),
                lines_in: 0,
                lines_out: 0,
                files_done,
                files_total: total_files,
                bytes_done,
                bytes_total: total_bytes,
            });
        }

        drop(batch_tx);
        for h in worker_handles {
            let _ = h.join();
        }
        let sink_result = match sink_handle.join() {
            Ok(r) => r,
            Err(_) => Err(CfError::Pipeline("sink thread panicked".into())),
        };
        if let Some(co) = &req.cancelled_out {
            co.store(cancel.load(Ordering::SeqCst), Ordering::SeqCst);
        }
        let was_cancelled = cancel.load(Ordering::SeqCst);
        let sink_stats = match sink_result {
            Ok(s) => s,
            Err(e) => {
                if let Some(st) = &self.store {
                    if let Some(id) = run_id {
                        let mut fail_stats = orch_stats.clone();
                        fail_stats.elapsed_ms = t0.elapsed().as_millis() as u64;
                        let _ = st.finish_run(id, "failed", &fail_stats);
                    }
                }
                return Err(e);
            }
        };
        orch_stats.merge(&sink_stats);
        let mut stats = orch_stats;
        stats.elapsed_ms = t0.elapsed().as_millis() as u64;
        for e in errors {
            if stats.errors.len() < 200 {
                stats.errors.push(e);
            }
        }

        // ── finalize checkpoint ──────────────────────────────────────
        let succeeded = !was_cancelled || opts.limit.is_some();
        if let (Some(c), Some(cp)) = (ckpt.as_mut(), &ckpt_path) {
            if succeeded {
                let _ = fs::remove_file(cp);
            } else {
                let _ = c.save(cp);
            }
        }

        // ── html report sidecar ──────────────────────────────────────
        if let Some(rp) = &cfg.output.report_path {
            if let Err(e) = crate::report::write_html_report(rp, &stats, &req.label) {
                tracing::warn!("report {} failed: {e}", rp.display());
            }
        }

        // ── store finalize ───────────────────────────────────────────
        if let (Some(st), Some(id)) = (&self.store, run_id) {
            let status = if was_cancelled && opts.limit.is_none() { "cancelled" } else { "done" };
            st.finish_run(id, status, &stats)?;
            let meta = serde_json::json!({"output": output_path.as_ref().map(|p| p.to_string_lossy().to_string())});
            st.record_history(&req.label, &stats, &meta.to_string(), cfg.store.history_limit)?;
        }

        let output_paths: Vec<PathBuf> = match &output_path {
            Some(p) => vec![p.clone()],
            None => Vec::new(),
        };
        self.progress_emit(ProgressSnapshot {
            phase: "done".to_string(),
            lines_in: stats.total_input,
            lines_out: stats.output_lines,
            files_done,
            files_total: total_files,
            bytes_done,
            bytes_total: total_bytes,
        });
        Ok(RunReport { run_id, label: req.label.clone(), stats, output_paths, cancelled: was_cancelled })
    }
}

fn fingerprint(path: &std::path::Path) -> String {
    let meta = fs::metadata(path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let p = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    sha256_hex(format!("{}|{}|{}", p.to_string_lossy(), size, mtime).as_bytes())
}
