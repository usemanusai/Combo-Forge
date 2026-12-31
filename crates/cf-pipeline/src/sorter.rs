use cf_core::model::{split_entry, SortMode};
use cf_core::util::fnv1a64;
use cf_core::{CfError, Result};
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use std::fs::{create_dir_all, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

pub fn sort_key(line: &str, mode: SortMode, seed: u64) -> (i64, String) {
    let (login, pw) = split_entry(line);
    match mode {
        SortMode::Keep => (0, String::new()),
        SortMode::LengthAsc => (line.len() as i64, String::new()),
        SortMode::LengthDesc => (-(line.len() as i64), String::new()),
        SortMode::Alpha => (0, login.to_ascii_lowercase()),
        SortMode::Provider => {
            let p = login
                .rsplit_once('@')
                .map(|(_, d)| d.to_ascii_lowercase())
                .unwrap_or_else(|| "~".to_string());
            (0, format!("{}\u{1}{}", p, login.to_ascii_lowercase()))
        }
        SortMode::StrengthAsc => (cf_parse::strength::score(pw) as i64, login.to_ascii_lowercase()),
        SortMode::StrengthDesc => (-(cf_parse::strength::score(pw) as i64), login.to_ascii_lowercase()),
        SortMode::Shuffle => ((fnv1a64(line.as_bytes()) ^ seed.wrapping_mul(0x9E3779B97F4A7C15)) as i64, String::new()),
    }
}

fn sort_chunk(buf: &mut Vec<String>, mode: SortMode, seed: u64) {
    let mut keyed: Vec<(i64, String, usize, String)> = Vec::with_capacity(buf.len());
    for (i, l) in buf.drain(..).enumerate() {
        let (k1, k2) = sort_key(&l, mode, seed);
        keyed.push((k1, k2, i, l));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    *buf = keyed.into_iter().map(|x| x.3).collect();
}

pub struct ExternalSorter {
    mode: SortMode,
    seed: u64,
    chunk_lines: usize,
    tmp: tempfile::TempDir,
    buf: Vec<String>,
    runs: Vec<PathBuf>,
    counter: usize,
    pub pushed: u64,
}

impl ExternalSorter {
    pub fn new(mode: SortMode, seed: u64, chunk_lines: usize, tmp_dir: &Path) -> Result<Self> {
        create_dir_all(tmp_dir)?;
        let tmp = tempfile::Builder::new().prefix("cf-sort-").tempdir_in(tmp_dir)?;
        Ok(Self {
            mode,
            seed,
            chunk_lines: chunk_lines.max(1024),
            tmp,
            buf: Vec::new(),
            runs: Vec::new(),
            counter: 0,
            pushed: 0,
        })
    }

    pub fn push(&mut self, line: String) -> Result<()> {
        self.buf.push(line);
        self.pushed += 1;
        if self.buf.len() >= self.chunk_lines {
            self.write_run()?;
        }
        Ok(())
    }

    fn write_run(&mut self) -> Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let mode = self.mode;
        let seed = self.seed;
        sort_chunk(&mut self.buf, mode, seed);
        let path = self.tmp.path().join(format!("sort-run-{:06}.txt", self.counter));
        self.counter += 1;
        let mut w = BufWriter::with_capacity(1 << 20, File::create(&path)?);
        for l in self.buf.drain(..) {
            w.write_all(l.as_bytes())?;
            w.write_all(b"\n")?;
        }
        w.flush()?;
        self.runs.push(path);
        Ok(())
    }

    pub fn finish(mut self) -> Result<SortedMerge> {
        if self.runs.is_empty() {
            let mode = self.mode;
            let seed = self.seed;
            sort_chunk(&mut self.buf, mode, seed);
            return Ok(SortedMerge::Memory { iter: std::mem::take(&mut self.buf).into_iter() });
        }
        self.write_run()?;
        let mut readers: Vec<BufReader<File>> = Vec::with_capacity(self.runs.len());
        let mut heap: BinaryHeap<Reverse<HeapItem>> = BinaryHeap::new();
        for (idx, p) in self.runs.iter().enumerate() {
            let mut r = BufReader::with_capacity(1 << 20, File::open(p)?);
            let mut line = String::new();
            let n = r.read_line(&mut line)?;
            if n > 0 {
                let l = line.trim_end_matches(|c| c == '\n' || c == '\r').to_string();
                let (k1, k2) = sort_key(&l, self.mode, self.seed);
                heap.push(Reverse(HeapItem { k1, k2, run: idx, seq: 0, line: l }));
            }
            readers.push(r);
        }
        Ok(SortedMerge::Runs { heap, readers, mode: self.mode, seed: self.seed, seq: 0, _tmp: self.tmp })
    }
}

pub struct HeapItem {
    k1: i64,
    k2: String,
    run: usize,
    seq: u64,
    line: String,
}

impl PartialEq for HeapItem {
    fn eq(&self, o: &Self) -> bool {
        self.k1 == o.k1 && self.k2 == o.k2 && self.run == o.run && self.seq == o.seq
    }
}
impl Eq for HeapItem {}
impl PartialOrd for HeapItem {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for HeapItem {
    fn cmp(&self, o: &Self) -> Ordering {
        self.k1
            .cmp(&o.k1)
            .then_with(|| self.k2.cmp(&o.k2))
            .then_with(|| self.run.cmp(&o.run))
            .then_with(|| self.seq.cmp(&o.seq))
    }
}

pub enum SortedMerge {
    Memory { iter: std::vec::IntoIter<String> },
    Runs {
        heap: BinaryHeap<Reverse<HeapItem>>,
        readers: Vec<BufReader<File>>,
        mode: SortMode,
        seed: u64,
        seq: u64,
        _tmp: tempfile::TempDir,
    },
}

impl Iterator for SortedMerge {
    type Item = Result<String>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            SortedMerge::Memory { iter } => iter.next().map(Ok),
            SortedMerge::Runs { heap, readers, mode, seed, seq, .. } => {
                let popped = heap.pop()?;
                let item = popped.0;
                let idx = item.run;
                let mut line = String::new();
                match readers[idx].read_line(&mut line) {
                    Ok(n) => {
                        if n > 0 {
                            let l = line.trim_end_matches(|c| c == '\n' || c == '\r').to_string();
                            let (k1, k2) = sort_key(&l, *mode, *seed);
                            *seq += 1;
                            heap.push(Reverse(HeapItem { k1, k2, run: idx, seq: *seq, line: l }));
                        }
                    }
                    Err(e) => return Some(Err(CfError::Io(e))),
                }
                Some(Ok(item.line))
            }
        }
    }
}
