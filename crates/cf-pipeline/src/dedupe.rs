use cf_core::config::PipelineOptions;
use cf_core::model::DedupeBackend;
use cf_core::util::sha256_hex;
use cf_store::Store;
use std::collections::HashSet;
use std::sync::Arc;

pub struct BloomFilter {
    bits: Vec<u64>,
    k: u32,
    n: u64,
    mask_bits: u64,
}

impl BloomFilter {
    pub fn new(expected: u64, bits_per_entry: u32) -> Self {
        let expected = expected.max(1024);
        let bpe = bits_per_entry.max(4) as u64;
        let total_bits = (expected.saturating_mul(bpe)).next_power_of_two().max(1024);
        let words = (total_bits / 64) as usize;
        Self { bits: vec![0u64; words], k: 3, n: 0, mask_bits: total_bits }
    }
    fn positions(&self, key: &str) -> [usize; 3] {
        let d = sha256_hex(key.as_bytes());
        let h1 = u64::from_str_radix(&d[0..16], 16).unwrap_or(1);
        let h2 = u64::from_str_radix(&d[16..32], 16).unwrap_or(3) | 1;
        let m = self.mask_bits;
        let p0 = (h1 % m) as usize;
        let p1 = (h1.wrapping_add(h2) % m) as usize;
        let p2 = (h1.wrapping_add(h2.wrapping_mul(2)) % m) as usize;
        [p0, p1, p2]
    }
    pub fn contains(&self, key: &str) -> bool {
        let _ = self.k;
        for p in self.positions(key) {
            let w = self.bits[p / 64];
            if w & (1u64 << (p % 64)) == 0 {
                return false;
            }
        }
        true
    }
    pub fn add(&mut self, key: &str) {
        for p in self.positions(key) {
            self.bits[p / 64] |= 1u64 << (p % 64);
        }
        self.n += 1;
    }
    /// true when the key was already present (probabilistic)
    pub fn check_add(&mut self, key: &str) -> bool {
        if self.contains(key) {
            return true;
        }
        self.add(key);
        false
    }
}

pub struct StoreDeduper {
    pub mem: HashSet<String>,
    pending: Vec<String>,
    store: Arc<Store>,
    run_id: i64,
    flushed: u64,
}

impl StoreDeduper {
    pub fn new(store: Arc<Store>, run_id: i64) -> Self {
        Self { mem: HashSet::new(), pending: Vec::new(), store, run_id, flushed: 0 }
    }
    pub fn check_add(&mut self, key: &str) -> bool {
        if !self.mem.insert(key.to_string()) {
            return true;
        }
        self.pending.push(key.to_string());
        if self.pending.len() >= 1024 {
            self.flush();
        }
        false
    }
    pub fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let batch = std::mem::take(&mut self.pending);
        if self.store.dedupe_insert(self.run_id, &batch).is_ok() {
            self.flushed += batch.len() as u64;
        }
    }
}

impl Drop for StoreDeduper {
    fn drop(&mut self) {
        self.flush();
    }
}

pub enum Deduper {
    Memory(HashSet<String>),
    Bloom(BloomFilter),
    Store(StoreDeduper),
}

impl Deduper {
    pub fn build(opts: &PipelineOptions, store: Option<Arc<Store>>, run_id: Option<i64>) -> Option<Deduper> {
        if !opts.deduplicate {
            return None;
        }
        match opts.dedupe_backend {
            DedupeBackend::Bloom => Some(Deduper::Bloom(BloomFilter::new(opts.bloom_expected, opts.bloom_bits_per_entry))),
            DedupeBackend::Sqlite => match (store, run_id) {
                (Some(s), Some(id)) => Some(Deduper::Store(StoreDeduper::new(s, id))),
                _ => Some(Deduper::Memory(HashSet::new())),
            },
            DedupeBackend::Memory => Some(Deduper::Memory(HashSet::new())),
        }
    }

    /// true = duplicate
    pub fn check_add(&mut self, key: &str) -> bool {
        match self {
            Deduper::Memory(s) => !s.insert(key.to_string()),
            Deduper::Bloom(b) => b.check_add(key),
            Deduper::Store(s) => s.check_add(key),
        }
    }

    pub fn approx_len(&self) -> usize {
        match self {
            Deduper::Memory(s) => s.len(),
            Deduper::Bloom(b) => b.n as usize,
            Deduper::Store(s) => s.mem.len(),
        }
    }
}
