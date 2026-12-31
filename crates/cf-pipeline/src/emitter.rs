use crate::dedupe::Deduper;
use crate::sorter::ExternalSorter;
use cf_core::config::PipelineOptions;
use cf_core::metrics::Stats;
use cf_core::model::{provider_of, split_entry, DuplicatePolicy};
use cf_core::util::SplitMix64;
use cf_core::{CfError, Result};
use cf_sink::Sink;
use cf_store::Store;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub type SinkFactory = Box<dyn FnMut() -> Result<Box<dyn Sink>> + Send>;

pub struct Emitter {
    pub opts: PipelineOptions,
    pub deduper: Option<Deduper>,
    pub writer: Option<Box<dyn Sink>>,
    pub sorter: Option<ExternalSorter>,
    pub reservoir: Vec<String>,
    pub sample_seen: u64,
    pub rng: SplitMix64,
    pub pending: Vec<String>,
    pub stats: Stats,
    pub store: Option<Arc<Store>>,
    pub run_id: Option<i64>,
    pub record_creds: bool,
    pub creds: Vec<(String, String, i64, String)>,
    pub limit_hit: bool,
    pub cancel: Arc<AtomicBool>,
    last_policy: bool,
    last_slots: Vec<Option<String>>,
    last_index: HashMap<String, usize>,
    factory: Option<SinkFactory>,
}

impl Emitter {
    pub fn new(
        opts: PipelineOptions,
        deduper: Option<Deduper>,
        sorter: Option<ExternalSorter>,
        factory: Option<SinkFactory>,
        store: Option<Arc<Store>>,
        run_id: Option<i64>,
        cancel: Arc<AtomicBool>,
    ) -> Self {
        // FIX: was `opts.email_variants || true` (always true). Real default:
        // record credentials whenever a store + run id exist (caller may override).
        let record_creds = store.is_some() && run_id.is_some();
        let seed = opts.seed;
        let last_policy = opts.deduplicate && opts.duplicate_policy == DuplicatePolicy::Last;
        Self {
            opts,
            deduper,
            writer: None,
            sorter,
            reservoir: Vec::new(),
            sample_seen: 0,
            rng: SplitMix64::new(seed),
            pending: Vec::new(),
            stats: Stats::default(),
            store,
            run_id,
            record_creds,
            creds: Vec::new(),
            limit_hit: false,
            cancel,
            last_policy,
            last_slots: Vec::new(),
            last_index: HashMap::new(),
            factory,
        }
    }

    pub fn set_record_creds(&mut self, v: bool) {
        self.record_creds = v;
    }

    fn ensure_writer(&mut self) -> Result<&mut Box<dyn Sink>> {
        if self.writer.is_none() {
            let f = self
                .factory
                .as_mut()
                .ok_or_else(|| CfError::Pipeline("no output sink configured".into()))?;
            self.writer = Some(f()?);
        }
        Ok(self.writer.as_mut().expect("writer just set"))
    }

    fn flush_creds(&mut self) -> Result<()> {
        if self.creds.is_empty() {
            return Ok(());
        }
        if let (Some(store), Some(run_id)) = (&self.store, self.run_id) {
            let batch = std::mem::take(&mut self.creds);
            store.insert_credentials(run_id, &batch)?;
        } else {
            self.creds.clear();
        }
        Ok(())
    }

    pub fn emit(&mut self, entry: String) -> Result<()> {
        if self.limit_hit {
            return Ok(());
        }
        let n = entry.len();
        if let Some(min) = self.opts.min_len {
            if n < min {
                self.stats.dropped_length += 1;
                return Ok(());
            }
        }
        if let Some(max) = self.opts.max_len {
            if n > max {
                self.stats.dropped_length += 1;
                return Ok(());
            }
        }
        if self.last_policy {
            let key = cf_parse::dedupe_key(self.opts.dedupe_mode, &entry);
            if let Some(&slot) = self.last_index.get(&key) {
                self.last_slots[slot] = None;
                self.stats.duplicates_removed += 1;
            }
            let slot = self.last_slots.len();
            self.last_slots.push(Some(entry));
            self.last_index.insert(key, slot);
            return Ok(());
        }
        if let Some(d) = self.deduper.as_mut() {
            let key = cf_parse::dedupe_key(self.opts.dedupe_mode, &entry);
            if d.check_add(&key) {
                self.stats.duplicates_removed += 1;
                return Ok(());
            }
        }
        self.emit_ready(entry)
    }

    fn emit_ready(&mut self, entry: String) -> Result<()> {
        if self.record_creds && self.store.is_some() && self.run_id.is_some() {
            let (login, pw) = split_entry(&entry);
            self.creds.push((
                login.to_string(),
                pw.to_string(),
                cf_parse::strength::score(pw) as i64,
                provider_of(login),
            ));
            if self.creds.len() >= 4096 {
                self.flush_creds()?;
            }
        }
        if let Some(sample) = self.opts.sample {
            let n_target = sample.max(1) as u64;
            self.sample_seen += 1;
            if (self.reservoir.len() as u64) < n_target {
                self.reservoir.push(entry);
            } else {
                let j = self.rng.next() % self.sample_seen;
                if j < n_target {
                    self.reservoir[j as usize] = entry;
                }
            }
            return Ok(());
        }
        self.pending.push(entry);
        if self.pending.len() >= 2048 {
            self.flush_pending()?;
        }
        Ok(())
    }

    pub fn flush_pending(&mut self) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let mut batch = std::mem::take(&mut self.pending);
        if self.sorter.is_none() && self.opts.sample.is_none() {
            if let Some(lim) = self.opts.limit {
                let already = self.stats.output_lines as usize;
                if already >= lim {
                    self.limit_hit = true;
                    self.cancel.store(true, Ordering::SeqCst);
                    return Ok(());
                }
                if already + batch.len() > lim {
                    batch.truncate(lim - already);
                    self.limit_hit = true;
                    self.cancel.store(true, Ordering::SeqCst);
                }
            }
        }
        if batch.is_empty() {
            return Ok(());
        }
        if let Some(sorter) = self.sorter.as_mut() {
            for l in batch {
                sorter.push(l)?;
            }
            return Ok(());
        }
        let bytes: u64 = batch.iter().map(|l| l.len() as u64 + 1).sum();
        let count = batch.len() as u64;
        let w = self.ensure_writer()?;
        w.write_lines(&batch)?;
        self.stats.output_lines += count;
        self.stats.output_bytes += bytes;
        Ok(())
    }

    pub fn finish(mut self) -> Result<Stats> {
        if self.last_policy {
            let slots = std::mem::take(&mut self.last_slots);
            for slot in slots.into_iter().flatten() {
                self.emit_ready(slot)?;
            }
        }
        self.flush_pending()?;
        // reservoir sample → sorter / writer
        if self.opts.sample.is_some() {
            let mut sample = std::mem::take(&mut self.reservoir);
            if let Some(lim) = self.opts.limit {
                if sample.len() > lim {
                    sample.truncate(lim);
                }
            }
            if let Some(sorter) = self.sorter.as_mut() {
                for l in sample {
                    sorter.push(l)?;
                }
            } else if !sample.is_empty() {
                let bytes: u64 = sample.iter().map(|l| l.len() as u64 + 1).sum();
                let count = sample.len() as u64;
                let w = self.ensure_writer()?;
                w.write_lines(&sample)?;
                self.stats.output_lines += count;
                self.stats.output_bytes += bytes;
            }
        }
        if let Some(sorter) = self.sorter.take() {
            let mut merge = sorter.finish()?;
            let limit = self.opts.limit;
            let mut chunk: Vec<String> = Vec::with_capacity(2048);
            let mut written = 0usize;
            while let Some(res) = merge.next() {
                if let Some(lim) = limit {
                    if written >= lim {
                        break;
                    }
                }
                let line = res?;
                chunk.push(line);
                written += 1;
                if chunk.len() >= 2048 {
                    let bytes: u64 = chunk.iter().map(|l| l.len() as u64 + 1).sum();
                    let count = chunk.len() as u64;
                    let w = self.ensure_writer()?;
                    w.write_lines(&chunk)?;
                    chunk.clear();
                    self.stats.output_lines += count;
                    self.stats.output_bytes += bytes;
                }
            }
            if !chunk.is_empty() {
                let bytes: u64 = chunk.iter().map(|l| l.len() as u64 + 1).sum();
                let count = chunk.len() as u64;
                let w = self.ensure_writer()?;
                w.write_lines(&chunk)?;
                self.stats.output_lines += count;
                self.stats.output_bytes += bytes;
            }
        }
        self.flush_creds()?;
        if let Some(mut w) = self.writer.take() {
            w.finish(&self.stats)?;
        }
        Ok(self.stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cf_core::model::{DedupeMode, OutputFormat};
    use cf_sink::{create_sink, SinkOptions};

    fn run_emitter(policy: DuplicatePolicy, mode: DedupeMode, lines: &[&str]) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.txt");
        let opts = PipelineOptions {
            duplicate_policy: policy,
            dedupe_mode: mode,
            ..PipelineOptions::default()
        };
        let deduper = Deduper::build(&opts, None, None);
        let out2 = out.clone();
        let factory: SinkFactory = Box::new(move || {
            create_sink(&out2, OutputFormat::Txt, &SinkOptions::default())
        });
        let mut em = Emitter::new(
            opts,
            deduper,
            None,
            Some(factory),
            None,
            None,
            Arc::new(AtomicBool::new(false)),
        );
        for l in lines {
            em.emit(l.to_string()).unwrap();
        }
        em.finish().unwrap();
        std::fs::read_to_string(&out)
            .unwrap()
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn duplicate_policy_first_keeps_first() {
        let out = run_emitter(DuplicatePolicy::First, DedupeMode::Exact, &["a:1", "b:2", "a:1"]);
        assert_eq!(out, vec!["a:1", "b:2"]);
    }

    #[test]
    fn duplicate_policy_last_keeps_last() {
        let out = run_emitter(DuplicatePolicy::Last, DedupeMode::Exact, &["a:1", "b:2", "a:1"]);
        assert_eq!(out, vec!["b:2", "a:1"]);
    }

    #[test]
    fn duplicate_policy_last_with_login_dedupe() {
        let out = run_emitter(DuplicatePolicy::Last, DedupeMode::Login, &["a:1", "a:2", "b:3"]);
        assert_eq!(out, vec!["a:2", "b:3"]);
    }
}
