# ============================================================================
# combo-forge v4.0.0 — SINGLE-FILE SOURCE BUNDLE
# Split rule: every block between "@@@ FILE: <path> @@@ <path>" and
# "@@@ END FILE @@@" is one file. Create parent dirs, write bytes verbatim.
# 53 files. Build: cargo build --release
# ============================================================================
#
# MANIFEST
#   Cargo.toml
#   rust-toolchain.toml
#   crates/cf-core/Cargo.toml
#   crates/cf-core/src/lib.rs
#   crates/cf-core/src/error.rs
#   crates/cf-core/src/model.rs
#   crates/cf-core/src/util.rs
#   crates/cf-core/src/metrics.rs
#   crates/cf-core/src/checkpoint.rs
#   crates/cf-core/src/ports.rs
#   crates/cf-core/src/config.rs
#   crates/cf-parse/Cargo.toml
#   crates/cf-parse/src/lib.rs
#   crates/cf-parse/src/unicode.rs
#   crates/cf-parse/src/fold.rs
#   crates/cf-parse/src/strength.rs
#   crates/cf-parse/src/engine.rs
#   crates/cf-parse/src/selftest.rs
#   crates/cf-archive/Cargo.toml
#   crates/cf-archive/src/lib.rs
#   crates/cf-archive/src/sniff.rs
#   crates/cf-archive/src/external.rs
#   crates/cf-sink/Cargo.toml
#   crates/cf-sink/src/lib.rs
#   crates/cf-store/Cargo.toml
#   crates/cf-store/src/lib.rs
#   crates/cf-pipeline/Cargo.toml
#   crates/cf-pipeline/src/lib.rs
#   crates/cf-pipeline/src/dedupe.rs
#   crates/cf-pipeline/src/reader.rs
#   crates/cf-pipeline/src/sorter.rs
#   crates/cf-pipeline/src/source.rs
#   crates/cf-pipeline/src/emitter.rs
#   crates/cf-pipeline/src/orchestrator.rs
#   crates/cf-pipeline/src/report.rs
#   crates/cf-pipeline/src/runner.rs
#   crates/cf-pipeline/src/watch.rs
#   crates/cf-telegram/Cargo.toml
#   crates/cf-telegram/src/lib.rs
#   crates/cf-server/Cargo.toml
#   crates/cf-server/src/lib.rs
#   crates/cf-cli/Cargo.toml
#   crates/cf-cli/src/main.rs
#   deploy/config.example.toml
#   deploy/combo-forge.service
#   deploy/Dockerfile
#   README.md
#   docs/ARCHITECTURE.md
#   docs/TELEGRAM.md
#   docs/ARCHIVES.md
#   docs/CONFIGURATION.md
#   docs/OPERATIONS.md
# ============================================================================


@@@ FILE: Cargo.toml @@@
[workspace]
resolver = "2"
members = [
  "crates/cf-core", "crates/cf-parse", "crates/cf-archive", "crates/cf-sink",
  "crates/cf-store", "crates/cf-pipeline", "crates/cf-telegram", "crates/cf-server", "crates/cf-cli",
]

[workspace.package]
version = "4.0.0"
edition = "2021"
rust-version = "1.80"
license = "MIT"

[workspace.dependencies]
anyhow = "1.0"
thiserror = "2.0"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
toml = "1.2"
chrono = { version = "0.4", features = ["serde"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }
sha2 = "0.10"
regex = "1.12"
crossbeam-channel = "0.5"
walkdir = "3.1"
globset = "0.4"
memmap2 = "0.9"
tempfile = "3.27"
tokio = { version = "1.55", features = ["rt-multi-thread", "macros", "fs", "io-util", "sync", "time", "signal", "net"] }
axum = "0.8"
rusqlite = { version = "0.44", features = ["bundled"] }
teloxide = "0.17"
clap = { version = "4.6", features = ["derive", "env"] }
zip = "9.10"
flate2 = "1.2"
bzip2 = "0.6"
xz2 = "0.1"
zstd = "0.14"
tar = "0.4"
sevenz-rust = "0.6"
@@@ END FILE @@@


@@@ FILE: rust-toolchain.toml @@@
[toolchain]
channel = "stable"
components = ["rustfmt", "clippy"]
@@@ END FILE @@@


@@@ FILE: crates/cf-core/Cargo.toml @@@
[package]
name = "cf-core"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
serde.workspace = true
serde_json.workspace = true
toml.workspace = true
chrono.workspace = true
thiserror.workspace = true
sha2.workspace = true
tracing.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-core/src/lib.rs @@@
pub mod checkpoint;
pub mod config;
pub mod error;
pub mod metrics;
pub mod model;
pub mod ports;
pub mod util;

pub const APP_NAME: &str = "combo-forge";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use error::{CfError, Result};
@@@ END FILE @@@


@@@ FILE: crates/cf-core/src/error.rs @@@
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CfError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("config error: {0}")]
    Config(String),
    #[error("parse error: {0}")]
    Parse(String),
    #[error("archive error: {0}")]
    Archive(String),
    #[error("sink error: {0}")]
    Sink(String),
    #[error("store error: {0}")]
    Store(String),
    #[error("pipeline error: {0}")]
    Pipeline(String),
    #[error("telegram error: {0}")]
    Telegram(String),
    #[error("server error: {0}")]
    Server(String),
    #[error("{0}")]
    Other(String), // FIX: variant referenced by cf-telegram / cf-pipeline
    #[error("cancelled")]
    Cancelled,
}

impl From<serde_json::Error> for CfError {
    fn from(e: serde_json::Error) -> Self {
        CfError::Config(format!("json: {e}"))
    }
}

impl From<toml::de::Error> for CfError {
    fn from(e: toml::de::Error) -> Self {
        CfError::Config(format!("toml: {e}"))
    }
}

pub type Result<T> = std::result::Result<T, CfError>;
@@@ END FILE @@@


@@@ FILE: crates/cf-core/src/model.rs @@@
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Credential {
    pub login: String,
    pub password: String,
}

impl Credential {
    pub fn line(&self) -> String {
        format!("{}:{}", self.login, self.password)
    }
    pub fn provider(&self) -> String {
        match self.login.rsplit_once('@') {
            Some((_, d)) => d.to_ascii_lowercase(),
            None => "(no-email)".to_string(),
        }
    }
}

/// "login:password" -> ("login", "password"); no colon -> (entry, "").
pub fn split_entry(entry: &str) -> (&str, &str) {
    match entry.split_once(':') {
        Some((l, p)) => (l, p),
        None => (entry, ""),
    }
}

pub fn provider_of(login: &str) -> String {
    match login.rsplit_once('@') {
        Some((_, d)) => d.to_ascii_lowercase(),
        None => "(no-email)".to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortMode {
    Keep,
    LengthAsc,
    LengthDesc,
    Alpha,
    Provider,
    StrengthAsc,
    StrengthDesc,
    Shuffle,
}

impl SortMode {
    pub fn parse(s: &str) -> SortMode {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "" | "keep" | "keep_order" => SortMode::Keep,
            "asc" | "length_asc" | "shortest" | "shortest-first" => SortMode::LengthAsc,
            "desc" | "length_desc" | "longest" | "longest-first" => SortMode::LengthDesc,
            "alpha" | "az" | "a-z" => SortMode::Alpha,
            "provider" | "domain" | "host" | "group" => SortMode::Provider,
            "weak" | "weakest" | "strength" | "strength_asc" => SortMode::StrengthAsc,
            "strong" | "strongest" | "strength_desc" => SortMode::StrengthDesc,
            "shuffle" | "random" => SortMode::Shuffle,
            _ => SortMode::Keep,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            SortMode::Keep => "keep",
            SortMode::LengthAsc => "length_asc",
            SortMode::LengthDesc => "length_desc",
            SortMode::Alpha => "alpha",
            SortMode::Provider => "provider",
            SortMode::StrengthAsc => "strength_asc",
            SortMode::StrengthDesc => "strength_desc",
            SortMode::Shuffle => "shuffle",
        }
    }
    pub fn is_buffered(&self) -> bool {
        !matches!(self, SortMode::Keep)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DedupeMode {
    Exact,
    Ci,
    Login,
    LoginCi,
    Fold,
}

impl DedupeMode {
    pub fn parse(s: &str) -> DedupeMode {
        match s.trim().to_ascii_lowercase().as_str() {
            "exact" => DedupeMode::Exact,
            "ci" | "case-insensitive" | "case_insensitive" => DedupeMode::Ci,
            "login" => DedupeMode::Login,
            "login-ci" | "login_ci" => DedupeMode::LoginCi,
            "fold" | "fold-email" | "fold_email" => DedupeMode::Fold,
            _ => DedupeMode::Exact,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            DedupeMode::Exact => "exact",
            DedupeMode::Ci => "ci",
            DedupeMode::Login => "login",
            DedupeMode::LoginCi => "login-ci",
            DedupeMode::Fold => "fold",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DedupeBackend {
    Memory,
    Sqlite,
    Bloom,
}

impl DedupeBackend {
    pub fn parse(s: &str) -> DedupeBackend {
        match s.trim().to_ascii_lowercase().as_str() {
            "memory" | "ram" => DedupeBackend::Memory,
            "sqlite" | "store" | "disk" => DedupeBackend::Sqlite,
            "bloom" => DedupeBackend::Bloom,
            _ => DedupeBackend::Memory,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicatePolicy {
    First,
    Last,
}

impl DuplicatePolicy {
    pub fn parse(s: &str) -> DuplicatePolicy {
        match s.trim().to_ascii_lowercase().as_str() {
            "last" | "keep-last" => DuplicatePolicy::Last,
            _ => DuplicatePolicy::First,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    Txt,
    Csv,
    Json,
    Jsonl,
    Sqlite,
    Html,
}

impl OutputFormat {
    pub fn parse(s: &str) -> Option<OutputFormat> {
        match s.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "txt" | "text" | "list" => Some(OutputFormat::Txt),
            "csv" => Some(OutputFormat::Csv),
            "json" => Some(OutputFormat::Json),
            "jsonl" | "ndjson" => Some(OutputFormat::Jsonl),
            "db" | "sqlite" | "sqlite3" => Some(OutputFormat::Sqlite),
            "html" | "htm" => Some(OutputFormat::Html),
            _ => None,
        }
    }
    pub fn from_path(path: &std::path::Path) -> OutputFormat {
        path.extension()
            .and_then(|e| e.to_str())
            .and_then(OutputFormat::parse)
            .unwrap_or(OutputFormat::Txt)
    }
    pub fn ext(&self) -> &'static str {
        match self {
            OutputFormat::Txt => "txt",
            OutputFormat::Csv => "csv",
            OutputFormat::Json => "json",
            OutputFormat::Jsonl => "jsonl",
            OutputFormat::Sqlite => "db",
            OutputFormat::Html => "html",
        }
    }
    pub fn supports_append(&self) -> bool {
        matches!(self, OutputFormat::Txt | OutputFormat::Jsonl)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TgMode {
    Live,
    Interval,
    Both,
}

impl TgMode {
    pub fn parse(s: &str) -> TgMode {
        match s.trim().to_ascii_lowercase().as_str() {
            "live" => TgMode::Live,
            "interval" | "timer" | "cron" => TgMode::Interval,
            _ => TgMode::Both,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            TgMode::Live => "live",
            TgMode::Interval => "interval",
            TgMode::Both => "both",
        }
    }
}
@@@ END FILE @@@


@@@ FILE: crates/cf-core/src/util.rs @@@
use crate::error::{CfError, Result};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn now_iso() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn stamp_compact() -> String {
    chrono::Utc::now().format("%Y%m%d_%H%M%S").to_string()
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex_encode(&h.finalize())
}

pub fn sha256_file(path: &Path) -> std::io::Result<(String, u64)> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        total += n as u64;
    }
    Ok((hex_encode(&h.finalize()), total))
}

/// FNV-1a 64-bit — deterministic, dependency-free.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Deterministic splitmix64 PRNG (reservoir sampling, seeded shuffle).
#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed.wrapping_add(0x9E3779B97F4A7C15) }
    }
    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
}

pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = n as f64;
    let mut i = 0usize;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} {}", n, UNITS[0])
    } else {
        format!("{:.2} {}", v, UNITS[i])
    }
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(format!(".tmp.{}", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path).map_err(CfError::Io)?;
    Ok(())
}

/// strips path separators and control chars; keeps A-Za-z0-9 . _ - and space
pub fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("file");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(['.', ' ']).to_string();
    if trimmed.is_empty() {
        "file".to_string()
    } else if trimmed.len() > 180 {
        trimmed[..180].to_string()
    } else {
        trimmed
    }
}

pub fn parse_yes(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}
@@@ END FILE @@@


@@@ FILE: crates/cf-core/src/metrics.rs @@@
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub input_files: u64,
    pub processed_files: u64,
    pub failed_files: u64,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub archives_expanded: u64,
    pub archive_entries: u64,
    pub archive_bytes: u64,
    pub binary_skipped: u64,
    pub total_input: u64,
    pub cleaned_combos: u64,
    pub urls_stripped: u64,
    pub variants_generated: u64,
    pub dropped_domain: u64,
    pub dropped_allow: u64,
    pub dropped_source: u64,
    pub dropped_noise: u64,
    pub dropped_regex: u64,
    pub dropped_pw_policy: u64,
    pub dropped_strength: u64,
    pub dropped_length: u64,
    pub dropped_invalid: u64,
    pub prefix_stripped: u64,
    pub duplicates_removed: u64,
    pub output_lines: u64,
    pub elapsed_ms: u64,
    pub strength_sum: u64,
    pub strength_counts: [u64; 4],
    pub providers: BTreeMap<String, u64>,
    pub sources: BTreeMap<String, u64>,
    pub errors: Vec<String>,
}

impl Stats {
    pub fn merge(&mut self, o: &Stats) {
        self.input_files += o.input_files;
        self.processed_files += o.processed_files;
        self.failed_files += o.failed_files;
        self.input_bytes += o.input_bytes;
        self.output_bytes += o.output_bytes;
        self.archives_expanded += o.archives_expanded;
        self.archive_entries += o.archive_entries;
        self.archive_bytes += o.archive_bytes;
        self.binary_skipped += o.binary_skipped;
        self.total_input += o.total_input;
        self.cleaned_combos += o.cleaned_combos;
        self.urls_stripped += o.urls_stripped;
        self.variants_generated += o.variants_generated;
        self.dropped_domain += o.dropped_domain;
        self.dropped_allow += o.dropped_allow;
        self.dropped_source += o.dropped_source;
        self.dropped_noise += o.dropped_noise;
        self.dropped_regex += o.dropped_regex;
        self.dropped_pw_policy += o.dropped_pw_policy;
        self.dropped_strength += o.dropped_strength;
        self.dropped_length += o.dropped_length;
        self.dropped_invalid += o.dropped_invalid;
        self.prefix_stripped += o.prefix_stripped;
        self.duplicates_removed += o.duplicates_removed;
        self.output_lines += o.output_lines;
        for i in 0..4 {
            self.strength_counts[i] += o.strength_counts[i];
        }
        self.strength_sum += o.strength_sum;
        for (k, v) in &o.providers {
            *self.providers.entry(k.clone()).or_insert(0) += *v;
        }
        for (k, v) in &o.sources {
            *self.sources.entry(k.clone()).or_insert(0) += *v;
        }
        for e in &o.errors {
            if self.errors.len() < 200 {
                self.errors.push(e.clone());
            }
        }
    }

    pub fn avg_strength(&self) -> f64 {
        let n: u64 = self.strength_counts.iter().sum();
        if n == 0 {
            0.0
        } else {
            (self.strength_sum as f64 / n as f64 * 10.0).round() / 10.0
        }
    }

    pub fn top_providers(&self, n: usize) -> Vec<(String, u64)> {
        let mut v: Vec<(String, u64)> = self.providers.iter().map(|(k, c)| (k.clone(), *c)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }

    pub fn top_sources(&self, n: usize) -> Vec<(String, u64)> {
        let mut v: Vec<(String, u64)> = self.sources.iter().map(|(k, c)| (k.clone(), *c)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
}
@@@ END FILE @@@


@@@ FILE: crates/cf-core/src/checkpoint.rs @@@
use crate::error::{CfError, Result};
use crate::util::atomic_write;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const CHECKPOINT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub version: u32,
    pub created_at: String,
    pub updated_at: String,
    pub options_hash: String,
    pub output_path: String,
    pub completed_sources: Vec<String>,
}

impl Checkpoint {
    pub fn new(options_hash: &str, output_path: &str) -> Self {
        let now = crate::util::now_iso();
        Self {
            version: CHECKPOINT_VERSION,
            created_at: now.clone(),
            updated_at: now,
            options_hash: options_hash.to_string(),
            output_path: output_path.to_string(),
            completed_sources: Vec::new(),
        }
    }

    pub fn path_for(output: &Path) -> PathBuf {
        let mut s = output.as_os_str().to_os_string();
        s.push(".ckpt.json");
        PathBuf::from(s)
    }

    pub fn load(path: &Path) -> Result<Checkpoint> {
        let text = std::fs::read_to_string(path).map_err(CfError::Io)?;
        let ck: Checkpoint = serde_json::from_str(&text)
            .map_err(|e| CfError::Pipeline(format!("checkpoint {}: {e}", path.display())))?;
        if ck.version != CHECKPOINT_VERSION {
            return Err(CfError::Pipeline(format!(
                "checkpoint {} has version {} (expected {})",
                path.display(),
                ck.version,
                CHECKPOINT_VERSION
            )));
        }
        Ok(ck)
    }

    pub fn save(&mut self, path: &Path) -> Result<()> {
        self.updated_at = crate::util::now_iso();
        let text = serde_json::to_string_pretty(self)?;
        atomic_write(path, text.as_bytes())
    }
}
@@@ END FILE @@@


@@@ FILE: crates/cf-core/src/ports.rs @@@
use crate::error::{CfError, Result};

/// Ports that are always taken on dev/ops machines — never auto-assigned.
pub const RESERVED_PORTS: &[u16] = &[
    80, 443, 1080, 1433, 1521, 2181, 2375, 2376, 3000, 3001, 3030, 3128, 3306, 3389, 4000, 4200, 4505,
    4506, 5000, 5001, 5432, 5555, 5672, 5900, 5984, 6379, 6443, 7000, 7001, 7199, 7474, 8000, 8001,
    8008, 8009, 8010, 8080, 8081, 8088, 8090, 8161, 8280, 8443, 8500, 8567, 8686, 8761, 8888, 8983,
    9000, 9001, 9042, 9090, 9091, 9092, 9200, 9300, 9418, 10000, 11211, 15672, 16379, 18080, 27017,
    28017, 50000, 50051,
];

pub fn is_reserved(port: u16) -> bool {
    RESERVED_PORTS.contains(&port)
}

pub fn port_is_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// Picks a free, non-reserved TCP port.
///   1. `preferred` if it is allowed and free
///   2. scan preferred+1..preferred+500 inside the 18000..=31999 custom range
///   3. scan 18000..=31999 skipping reserved
///   4. OS-assigned ephemeral port
pub fn pick_free_port(preferred: u16) -> Result<u16> {
    if preferred != 0 && !is_reserved(preferred) && port_is_free(preferred) {
        return Ok(preferred);
    }
    let mut candidate = if preferred >= 18000 && preferred <= 31999 { preferred } else { 18000 };
    for _ in 0..500 {
        candidate = if candidate >= 31999 { 18000 } else { candidate + 1 };
        if !is_reserved(candidate) && port_is_free(candidate) {
            return Ok(candidate);
        }
    }
    for p in 18000u16..=31999 {
        if !is_reserved(p) && port_is_free(p) {
            return Ok(p);
        }
    }
    let l = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| CfError::Server(format!("no free port: {e}")))?;
    let p = l.local_addr().map_err(|e| CfError::Server(e.to_string()))?.port();
    Ok(p)
}
@@@ END FILE @@@


@@@ FILE: crates/cf-core/src/config.rs @@@
use crate::error::{CfError, Result};
use crate::model::{DedupeBackend, DedupeMode, DuplicatePolicy, OutputFormat, SortMode, TgMode};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn split_list(s: &str) -> Vec<String> {
    s.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(|x| x.trim().trim_start_matches('@').trim_end_matches('.').to_ascii_lowercase())
        .filter(|x| !x.is_empty())
        .collect()
}

/// FIX: public alias used by cf-cli `apply_args`.
pub fn split_list_pub(s: &str) -> Vec<String> {
    split_list(s)
}

fn de_list<'de, D>(d: D) -> std::result::Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    let v = Option::<OneOrMany>::deserialize(d)?;
    Ok(match v {
        None => Vec::new(),
        Some(OneOrMany::One(s)) => split_list(&s),
        Some(OneOrMany::Many(items)) => items.iter().flat_map(|x| split_list(x)).collect(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PipelineOptions {
    pub email_variants: bool,
    #[serde(deserialize_with = "de_list")]
    pub filter_domains: Vec<String>,
    #[serde(deserialize_with = "de_list")]
    pub allow_domains: Vec<String>,
    #[serde(deserialize_with = "de_list")]
    pub allow_source: Vec<String>,
    #[serde(deserialize_with = "de_list")]
    pub block_source: Vec<String>,
    pub deduplicate: bool,
    pub dedupe_mode: DedupeMode,
    pub dedupe_backend: DedupeBackend,
    pub duplicate_policy: DuplicatePolicy,
    pub filter_noise: bool,
    #[serde(deserialize_with = "de_list")]
    pub noise_keywords: Vec<String>,
    pub strip_url_prefix: bool,
    pub min_len: Option<usize>,
    pub max_len: Option<usize>,
    pub min_pw_len: usize,
    pub max_pw_len: Option<usize>,
    pub require_digit: bool,
    pub require_upper: bool,
    pub require_symbol: bool,
    pub min_strength: Option<u32>,
    pub max_strength: Option<u32>,
    pub include_re: Option<String>,
    pub exclude_re: Option<String>,
    pub custom_regex: Option<String>,
    pub delimiter: String,
    pub allow_space_pairs: bool,
    pub sort: SortMode,
    pub limit: Option<usize>,
    pub sample: Option<usize>,
    pub seed: u64,
    pub workers: usize,
    pub queue_depth: usize,
    pub batch_lines: usize,
    pub sort_chunk_lines: usize,
    pub bloom_expected: u64,
    pub bloom_bits_per_entry: u32,
    pub checkpoint_every_files: u64,
}

impl Default for PipelineOptions {
    fn default() -> Self {
        Self {
            email_variants: false,
            filter_domains: Vec::new(),
            allow_domains: Vec::new(),
            allow_source: Vec::new(),
            block_source: Vec::new(),
            deduplicate: true,
            dedupe_mode: DedupeMode::Exact,
            dedupe_backend: DedupeBackend::Memory,
            duplicate_policy: DuplicatePolicy::First,
            filter_noise: false,
            noise_keywords: [
                "chrome", "edge", "firefox", ":?", "[]", "t.me/", "application", "browser", "cloud",
                "none", "fail",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            strip_url_prefix: false,
            min_len: None,
            max_len: None,
            min_pw_len: 1,
            max_pw_len: None,
            require_digit: false,
            require_upper: false,
            require_symbol: false,
            min_strength: None,
            max_strength: None,
            include_re: None,
            exclude_re: None,
            custom_regex: None,
            delimiter: "auto".to_string(),
            allow_space_pairs: true,
            sort: SortMode::Keep,
            limit: None,
            sample: None,
            seed: 0,
            workers: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 32),
            queue_depth: 64,
            batch_lines: 4096,
            sort_chunk_lines: 1_000_000,
            bloom_expected: 20_000_000,
            bloom_bits_per_entry: 12,
            checkpoint_every_files: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ArchiveOptions {
    pub auto_extract: bool,
    pub max_depth: usize,
    pub max_entries: u64,
    pub max_expanded_bytes: u64,
    pub max_single_file_bytes: u64,
    pub temp_dir: Option<PathBuf>,
    pub keep_extracted: bool,
    pub external_timeout_secs: u64,
    pub skip_binary: bool,
    #[serde(deserialize_with = "de_list")]
    pub include_globs: Vec<String>,
    #[serde(deserialize_with = "de_list")]
    pub exclude_globs: Vec<String>,
}

impl Default for ArchiveOptions {
    fn default() -> Self {
        Self {
            auto_extract: true,
            max_depth: 6,
            max_entries: 2_000_000,
            max_expanded_bytes: 400 * 1024 * 1024 * 1024,
            max_single_file_bytes: 64 * 1024 * 1024 * 1024,
            temp_dir: None,
            keep_extracted: false,
            external_timeout_secs: 7200,
            skip_binary: true,
            include_globs: Vec::new(),
            exclude_globs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputOptions {
    pub path: Option<PathBuf>,
    pub format: Option<String>,
    pub chunk_lines: Option<usize>,
    pub report_path: Option<PathBuf>,
    pub html_preview_lines: usize,
    pub write_checkpoint: bool,
    pub sqlite_table: String,
}

impl Default for OutputOptions {
    fn default() -> Self {
        Self {
            path: None,
            format: None,
            chunk_lines: None,
            report_path: None,
            html_preview_lines: 500,
            write_checkpoint: true,
            sqlite_table: "credentials".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreOptions {
    pub path: PathBuf,
    pub record_credentials: bool,
    pub history_limit: usize,
}

impl Default for StoreOptions {
    fn default() -> Self {
        Self {
            path: PathBuf::from("combo_forge.sqlite3"),
            record_credentials: true,
            history_limit: 500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TelegramOptions {
    pub token: Option<String>,
    pub allowed_chat_ids: Vec<i64>,
    pub spool_dir: PathBuf,
    pub interval_secs: u64,
    pub mode: TgMode,
    pub max_file_bytes: u64,
    pub reply_on_finish: bool,
    pub process_text_messages: bool,
}

impl Default for TelegramOptions {
    fn default() -> Self {
        Self {
            token: None,
            allowed_chat_ids: Vec::new(),
            spool_dir: PathBuf::from("combo_forge_spool"),
            interval_secs: 300,
            mode: TgMode::Both,
            max_file_bytes: 4 * 1024 * 1024 * 1024,
            reply_on_finish: true,
            process_text_messages: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerOptions {
    pub host: String,
    pub preferred_port: u16,
    pub token: Option<String>,
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            preferred_port: 27431,
            token: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LoggingOptions {
    pub level: String,
    pub json: bool,
}

impl Default for LoggingOptions {
    fn default() -> Self {
        Self { level: "info".to_string(), json: false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub pipeline: PipelineOptions,
    pub archive: ArchiveOptions,
    pub output: OutputOptions,
    pub store: StoreOptions,
    pub telegram: TelegramOptions,
    pub server: ServerOptions,
    pub logging: LoggingOptions,
}

impl Config {
    pub fn default_path() -> PathBuf {
        if let Ok(p) = std::env::var("COMBO_FORGE_CONFIG") {
            return PathBuf::from(p);
        }
        PathBuf::from("combo-forge.toml")
    }

    pub fn load(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| CfError::Config(format!("cannot read {}: {e}", path.display())))?;
        let mut cfg: Config = toml::from_str(&text)?;
        cfg.apply_env();
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn load_or_default(explicit: Option<&Path>) -> Result<Config> {
        match explicit {
            Some(p) => Config::load(p),
            None => {
                let p = Config::default_path();
                if p.exists() {
                    Config::load(&p)
                } else {
                    let mut c = Config::default();
                    c.apply_env();
                    c.validate()?;
                    Ok(c)
                }
            }
        }
    }

    pub fn validate(&self) -> Result<()> {
        let p = &self.pipeline;
        if p.workers == 0 {
            return Err(CfError::Config("pipeline.workers must be >= 1".into()));
        }
        if p.batch_lines == 0 {
            return Err(CfError::Config("pipeline.batch_lines must be >= 1".into()));
        }
        if p.queue_depth == 0 {
            return Err(CfError::Config("pipeline.queue_depth must be >= 1".into()));
        }
        if let (Some(lo), Some(hi)) = (p.min_len, p.max_len) {
            if lo > hi {
                return Err(CfError::Config("pipeline.min_len > pipeline.max_len".into()));
            }
        }
        if let (Some(lo), Some(hi)) = (p.min_strength, p.max_strength) {
            if lo > hi {
                return Err(CfError::Config("pipeline.min_strength > pipeline.max_strength".into()));
            }
        }
        if let Some(mx) = p.max_pw_len {
            if mx < p.min_pw_len {
                return Err(CfError::Config("pipeline.max_pw_len < min_pw_len".into()));
            }
        }
        if !(5..=86400).contains(&self.telegram.interval_secs) {
            return Err(CfError::Config("telegram.interval_secs must be 5..=86400".into()));
        }
        if self.archive.max_depth == 0 {
            return Err(CfError::Config("archive.max_depth must be >= 1".into()));
        }
        if let Some(f) = &self.output.format {
            if OutputFormat::parse(f).is_none() {
                return Err(CfError::Config(format!("unknown output.format '{f}'")));
            }
        }
        Ok(())
    }

    pub fn apply_env(&mut self) {
        use crate::util::parse_yes;
        if let Ok(v) = std::env::var("COMBO_FORGE_WORKERS") {
            if let Ok(n) = v.parse::<usize>() {
                if n > 0 {
                    self.pipeline.workers = n;
                }
            }
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_OUTPUT") {
            self.output.path = Some(PathBuf::from(v));
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_STORE") {
            self.store.path = PathBuf::from(v);
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_RECORD") {
            self.store.record_credentials = parse_yes(&v);
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_LOG") {
            self.logging.level = v;
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_PORT") {
            if let Ok(n) = v.parse::<u16>() {
                self.server.preferred_port = n;
            }
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_API_TOKEN") {
            self.server.token = Some(v);
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_TG_TOKEN") {
            self.telegram.token = Some(v);
        } else if self.telegram.token.is_none() {
            if let Ok(v) = std::env::var("TELOXIDE_TOKEN") {
                self.telegram.token = Some(v);
            }
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_TG_CHATS") {
            self.telegram.allowed_chat_ids = v
                .split(',')
                .filter_map(|x| x.trim().parse::<i64>().ok())
                .collect();
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_TG_INTERVAL") {
            if let Ok(n) = v.parse::<u64>() {
                self.telegram.interval_secs = n;
            }
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_TG_MODE") {
            self.telegram.mode = TgMode::parse(&v);
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_TG_SPOOL") {
            self.telegram.spool_dir = PathBuf::from(v);
        }
    }
}
@@@ END FILE @@@


@@@ FILE: crates/cf-parse/Cargo.toml @@@
[package]
name = "cf-parse"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
cf-core = { path = "../cf-core" }
regex.workspace = true
serde.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-parse/src/lib.rs @@@
pub mod engine;
pub mod fold;
pub mod selftest;
pub mod strength;
pub mod unicode;

pub use engine::{detect_delimiter, parse_delim, LineOutcome, Parser, RejectReason};
pub use fold::{fold_login, EMAIL_VARIANT_DOMAINS};

/// Dedupe key for an emitted "login:password" line.
pub fn dedupe_key(mode: cf_core::model::DedupeMode, entry: &str) -> String {
    use cf_core::model::{split_entry, DedupeMode};
    match mode {
        DedupeMode::Exact => entry.to_string(),
        DedupeMode::Ci => entry.to_ascii_lowercase(),
        DedupeMode::Login => split_entry(entry).0.to_string(),
        DedupeMode::LoginCi => split_entry(entry).0.to_ascii_lowercase(),
        DedupeMode::Fold => fold_login(split_entry(entry).0),
    }
}
@@@ END FILE @@@


@@@ FILE: crates/cf-parse/src/unicode.rs @@@
/// Removes zero-width/bidi/BOM/soft-hyphen and normalises full-width colon.
pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let cp = c as u32;
        if matches!(cp, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF | 0x00AD) {
            continue;
        }
        match c {
            '\u{3000}' => out.push(' '),
            '\u{FF1A}' => out.push(':'),
            '\u{FF1B}' => out.push(';'),
            '\u{FF5C}' => out.push('|'),
            _ => out.push(c),
        }
    }
    out
}
@@@ END FILE @@@


@@@ FILE: crates/cf-parse/src/fold.rs @@@
pub const EMAIL_VARIANT_DOMAINS: [&str; 16] = [
    "gmail.com",
    "outlook.com",
    "hotmail.com",
    "yahoo.com",
    "icloud.com",
    "aol.com",
    "proton.me",
    "protonmail.com",
    "live.com",
    "msn.com",
    "gmx.com",
    "mail.com",
    "zoho.com",
    "yandex.com",
    "fastmail.com",
    "hey.com",
];

pub const FREEMAIL_ALIASES: [(&str, &str); 4] = [
    ("googlemail.com", "gmail.com"),
    ("pm.me", "proton.me"),
    ("ymail.com", "yahoo.com"),
    ("hotmail.co.uk", "hotmail.com"),
];

/// gmail dots, +tags, provider aliases -> canonical login.
pub fn fold_login(login: &str) -> String {
    let u = login.trim().to_ascii_lowercase();
    let (local, dom) = match u.rsplit_once('@') {
        Some((l, d)) => (l.to_string(), d.to_string()),
        None => return u,
    };
    let dom = FREEMAIL_ALIASES
        .iter()
        .find(|(a, _)| *a == dom)
        .map(|(_, b)| b.to_string())
        .unwrap_or(dom);
    let local = local.split('+').next().unwrap_or("").to_string();
    let local = if dom == "gmail.com" { local.replace('.', "") } else { local };
    format!("{local}@{dom}")
}
@@@ END FILE @@@


@@@ FILE: crates/cf-parse/src/strength.rs @@@
pub const STRENGTH_ORDER: [&str; 4] = ["weak", "fair", "strong", "elite"];

pub const COMMON_PATTERNS: [&str; 16] = [
    "password", "123456", "qwerty", "letmein", "admin", "welcome", "iloveyou", "abc123", "111111",
    "dragon", "monkey", "sunshine", "princess", "football", "master", "changeme",
];

fn has_repeat_run(chars: &[char], run: usize) -> bool {
    if chars.len() < run {
        return false;
    }
    let mut streak = 1usize;
    for i in 1..chars.len() {
        if chars[i] == chars[i - 1] {
            streak += 1;
            if streak >= run {
                return true;
            }
        } else {
            streak = 1;
        }
    }
    false
}

pub fn score(pw: &str) -> u32 {
    if pw.is_empty() {
        return 0;
    }
    let chars: Vec<char> = pw.chars().collect();
    let l = chars.len() as i32;
    let mut sc: i32 = l.min(16) * 3;
    let has_lower = chars.iter().any(|c| c.is_ascii_lowercase());
    let has_upper = chars.iter().any(|c| c.is_ascii_uppercase());
    let has_digit = chars.iter().any(|c| c.is_ascii_digit());
    let has_symbol = chars.iter().any(|c| !c.is_ascii_alphanumeric());
    let classes = [has_lower, has_upper, has_digit, has_symbol].iter().filter(|b| **b).count() as i32;
    sc += classes * 8;
    let mut set = std::collections::HashSet::new();
    for c in &chars {
        set.insert(*c);
    }
    let uniq = set.len() as f32 / l.max(1) as f32;
    sc += (uniq * 20.0) as i32;
    let low = pw.to_ascii_lowercase();
    if COMMON_PATTERNS.iter().any(|p| low.contains(p)) {
        sc -= 25;
    }
    if has_repeat_run(&chars, 4) {
        sc -= 10;
    }
    if low.contains("0123") || low.contains("1234") || low.contains("2345") || low.contains("abcd") || low.contains("qwer") {
        sc -= 10;
    }
    if l < 8 {
        sc -= 20;
    }
    if l >= 20 {
        sc += 6;
    }
    sc.clamp(0, 100) as u32
}

pub fn bucket_index(score: u32) -> usize {
    if score < 30 {
        0
    } else if score < 55 {
        1
    } else if score < 78 {
        2
    } else {
        3
    }
}

pub fn bucket_name(score: u32) -> &'static str {
    STRENGTH_ORDER[bucket_index(score)]
}
@@@ END FILE @@@


@@@ FILE: crates/cf-parse/src/engine.rs @@@
use crate::fold::EMAIL_VARIANT_DOMAINS;
use crate::strength;
use crate::unicode::clean;
use cf_core::config::PipelineOptions;
use cf_core::model::Credential;
use cf_core::{CfError, Result};
use regex::Regex;

pub const JUNK_USERS: [&str; 34] = [
    "profile", "profiles", "browser", "application", "app", "name", "value", "url", "uri", "login",
    "username", "user", "password", "pass", "passwd", "pwd", "email", "mail", "host", "port", "type",
    "version", "status", "note", "comment", "path", "file", "software", "client", "os", "platform",
    "account", "domain", "server",
];

pub const JUNK_VALUES: [&str; 20] = [
    "default", "chrome", "edge", "firefox", "safari", "opera", "none", "null", "true", "false",
    "yes", "no", "unknown", "n/a", "na", "windows", "android", "linux", "mac", "ios",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    Empty,
    Noise,
    RegexExcluded,
    RegexNotIncluded,
    NoCredential,
    DomainBlocked,
    DomainNotAllowed,
    SourceBlocked,
    SourceNotAllowed,
    PasswordPolicy,
    TooWeak,
    TooStrong,
}

#[derive(Debug, Clone)]
pub struct LineOutcome {
    pub credential: Option<Credential>,
    pub strength: u32,
    pub source_host: Option<String>,
    pub urls_stripped: u32,
    pub prefix_stripped: bool,
    pub reject: Option<RejectReason>,
}

impl LineOutcome {
    fn rejected(reason: RejectReason) -> Self {
        Self {
            credential: None,
            strength: 0,
            source_host: None,
            urls_stripped: 0,
            prefix_stripped: false,
            reject: Some(reason),
        }
    }
}

const RE_EMAIL: &str = r"^[^@\s]+@(?:[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?\.)+[A-Za-z]{2,63}$";
const RE_BARE: &str = r"^[^\s@:]+$";
const RE_SCHEME: &str = r"^[A-Za-z][A-Za-z0-9+.\-]*://";
const RE_OS_NOISE: &str = r"(?i)^(?:windows|android|linux|mac|macos|ios|unix|ubuntu|chrome|edge|firefox|file|about|javascript|data|mailto|blob)\s*://";
const RE_HOST_SEG: &str = r"^(?:localhost|(?:\d{1,3}\.){3}\d{1,3}|(?:[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?\.)+[A-Za-z]{2,63})$";
const RE_HOST_TAIL: &str = r"(?i)^(?:localhost|(?:\d{1,3}\.){3}\d{1,3}|(?:[A-Za-z0-9-]+\.)+[A-Za-z]{2,63})(?::\d{1,5})?(?:/\S*)?$";
const RE_HOST_PICK: &str = r"(?i)([A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?)*\.[A-Za-z]{2,63})";

/// "auto" | "colon" | "pipe" | "tab" | "semicolon" | "comma" | single char
pub fn parse_delim(s: &str) -> Option<char> {
    match s.trim().to_ascii_lowercase().as_str() {
        "auto" | "" => None,
        "colon" | ":" => Some(':'),
        "pipe" | "|" => Some('|'),
        "tab" | "\\t" | "\t" => Some('\t'),
        "semicolon" | ";" => Some(';'),
        "comma" | "," => Some(','),
        other => other.chars().next().filter(|c| !c.is_ascii_alphanumeric() && !c.is_whitespace()),
    }
}

pub fn detect_delimiter(sample: &[String]) -> char {
    let mut tab = 0i32;
    let mut pipe = 0i32;
    let mut semi = 0i32;
    let mut comma = 0i32;
    let mut colon = 0i32;
    for ln in sample {
        if ln.trim().is_empty() {
            continue;
        }
        if ln.contains('\t') {
            tab += 2;
        }
        if ln.contains('|') {
            pipe += 2;
        }
        if ln.contains(';') {
            semi += 1;
        }
        if ln.contains(',') {
            comma += 1;
        }
        if ln.contains(':') {
            colon += 1;
        }
    }
    if pipe > colon && pipe >= tab && pipe >= semi && pipe >= comma {
        return '|';
    }
    if tab > colon {
        return '\t';
    }
    if semi > colon && semi >= comma {
        return ';';
    }
    if comma > colon {
        return ',';
    }
    ':'
}

fn strip_ws_around_colon(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == ':' {
            while out.ends_with(' ') || out.ends_with('\t') {
                out.pop();
            }
            out.push(':');
            let mut j = i + 1;
            while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t') {
                j += 1;
            }
            i = j;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn normalize_line(s: &str, delim: char) -> String {
    let mut out = s.replace('\u{0000}', "");
    if delim != ':' {
        out = out.replacen(delim, ":", 4);
    }
    out = out.replace('\t', ":").replace('|', ":").replace(';', ":");
    strip_ws_around_colon(&out)
}

pub fn host_allowed(host: &str, tokens: &[String]) -> bool {
    let h = host.to_ascii_lowercase();
    if h.is_empty() {
        return false;
    }
    tokens.iter().any(|t| h == *t || h.ends_with(&format!(".{t}")) || h.contains(t.as_str()))
}

fn has_alnum(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_alphanumeric())
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 {
        let b = t.as_bytes();
        if (b[0] == b'"' && b[b.len() - 1] == b'"') || (b[0] == b'\'' && b[b.len() - 1] == b'\'') {
            return t[1..t.len() - 1].to_string();
        }
    }
    t.to_string()
}

fn validate(user: &str, pw: &str) -> Option<(String, String)> {
    let u = unquote(user);
    let p = unquote(pw);
    if u.is_empty() || p.is_empty() {
        return None;
    }
    if u.len() > 254 || p.len() > 512 {
        return None;
    }
    if u.contains(' ') || u.contains('\t') {
        return None;
    }
    if u.contains("://") {
        return None;
    }
    if !has_alnum(&u) {
        return None;
    }
    let ul = u.to_ascii_lowercase();
    let pl = p.to_ascii_lowercase();
    if JUNK_USERS.contains(&ul.as_str()) && JUNK_VALUES.contains(&pl.as_str()) {
        return None;
    }
    Some((u, p))
}

pub fn strip_website_prefix(line: &str) -> String {
    let s = line.trim();
    let re = Regex::new(
        r"(?i)^(?:https?://|ftp://)?(?:www\.)?(?:[A-Za-z0-9\-]+\.)+[A-Za-z]{2,63}(?::\d+)?(?:/[^\s:]*)?\s*[:|;]\s*(\S.*)$",
    );
    if let Ok(re) = re {
        if let Some(c) = re.captures(s) {
            if let Some(rest) = c.get(1) {
                let rest = rest.as_str();
                if rest.contains(':') || rest.contains('|') || rest.contains(';') {
                    return rest.to_string();
                }
            }
        }
    }
    line.to_string()
}

pub struct Parser {
    pub opts: PipelineOptions,
    email_re: Regex,
    bare_re: Regex,
    scheme_re: Regex,
    os_noise_re: Regex,
    host_seg_re: Regex,
    host_tail_re: Regex,
    host_pick_re: Regex,
    include_re: Option<Regex>,
    exclude_re: Option<Regex>,
    custom_re: Option<Regex>,
    pub delimiter: char,
    pub email_variants: bool,
}

impl Parser {
    pub fn new(opts: PipelineOptions) -> Result<Parser> {
        let comp = |pat: &str, label: &str| -> Result<Regex> {
            Regex::new(pat).map_err(|e| CfError::Parse(format!("{label}: {e}")))
        };
        let include_re = match &opts.include_re {
            Some(p) if !p.trim().is_empty() => Some(comp(p, "pipeline.include_re")?),
            _ => None,
        };
        let exclude_re = match &opts.exclude_re {
            Some(p) if !p.trim().is_empty() => Some(comp(p, "pipeline.exclude_re")?),
            _ => None,
        };
        let custom_re = match &opts.custom_regex {
            Some(p) if !p.trim().is_empty() => Some(comp(p, "pipeline.custom_regex")?),
            _ => None,
        };
        Ok(Parser {
            email_re: comp(RE_EMAIL, "email")?,
            bare_re: comp(RE_BARE, "bare")?,
            scheme_re: comp(RE_SCHEME, "scheme")?,
            os_noise_re: comp(RE_OS_NOISE, "os-noise")?,
            host_seg_re: comp(RE_HOST_SEG, "host-seg")?,
            host_tail_re: comp(RE_HOST_TAIL, "host-tail")?,
            host_pick_re: comp(RE_HOST_PICK, "host-pick")?,
            include_re,
            exclude_re,
            custom_re,
            delimiter: parse_delim(&opts.delimiter).unwrap_or(':'),
            email_variants: opts.email_variants,
            opts,
        })
    }

    pub fn parse_line(&self, raw: &str) -> LineOutcome {
        self.parse_line_with_delim(raw, self.delimiter)
    }

    pub fn parse_line_with_delim(&self, raw: &str, delim: char) -> LineOutcome {
        let cleaned = clean(raw);
        let s0 = cleaned.trim();
        if s0.is_empty() {
            return LineOutcome::rejected(RejectReason::Empty);
        }
        if let Some(re) = &self.exclude_re {
            if re.is_match(s0) {
                return LineOutcome::rejected(RejectReason::RegexExcluded);
            }
        }
        if let Some(re) = &self.include_re {
            if !re.is_match(s0) {
                return LineOutcome::rejected(RejectReason::RegexNotIncluded);
            }
        }
        if self.opts.filter_noise && !self.opts.noise_keywords.is_empty() {
            let low = s0.to_ascii_lowercase();
            if self.opts.noise_keywords.iter().any(|k| !k.is_empty() && low.contains(k.as_str())) {
                return LineOutcome::rejected(RejectReason::Noise);
            }
        }
        let host = self.source_host(s0);
        if let Some(h) = &host {
            if !self.opts.allow_source.is_empty() && !host_allowed(h, &self.opts.allow_source) {
                return LineOutcome::rejected(RejectReason::SourceNotAllowed);
            }
            if !self.opts.block_source.is_empty() && host_allowed(h, &self.opts.block_source) {
                return LineOutcome::rejected(RejectReason::SourceBlocked);
            }
        } else if !self.opts.allow_source.is_empty() {
            return LineOutcome::rejected(RejectReason::SourceNotAllowed);
        }

        let mut out = LineOutcome {
            credential: None,
            strength: 0,
            source_host: host,
            urls_stripped: 0,
            prefix_stripped: false,
            reject: None,
        };

        let mut s = s0.to_string();
        if self.opts.strip_url_prefix {
            let s2 = strip_website_prefix(&s);
            if s2 != s {
                out.prefix_stripped = true;
                s = s2;
            }
        }

        let pair: Option<(String, String)> = if let Some(re) = &self.custom_re {
            match apply_custom_regex(re, &s) {
                Some(p) => Some(p),
                None => return with_reject(out, RejectReason::NoCredential),
            }
        } else {
            let norm = normalize_line(&s, delim);
            let (pair, urls) = self.extract_tokens(&norm);
            out.urls_stripped = urls;
            pair
        };

        let (user, pw) = match pair {
            Some(p) => p,
            None => return with_reject(out, RejectReason::NoCredential),
        };
        let (user, pw) = match validate(&user, &pw) {
            Some(p) => p,
            None => return with_reject(out, RejectReason::NoCredential),
        };

        let low_login = user.to_ascii_lowercase();
        if !self.opts.filter_domains.is_empty()
            && self.opts.filter_domains.iter().any(|d| low_login.contains(d.as_str()))
        {
            return with_reject(out, RejectReason::DomainBlocked);
        }
        if !self.opts.allow_domains.is_empty()
            && !self.opts.allow_domains.iter().any(|d| low_login.contains(d.as_str()))
        {
            return with_reject(out, RejectReason::DomainNotAllowed);
        }

        let pw_len = pw.chars().count();
        if pw_len < self.opts.min_pw_len {
            return with_reject(out, RejectReason::PasswordPolicy);
        }
        if let Some(mx) = self.opts.max_pw_len {
            if pw_len > mx {
                return with_reject(out, RejectReason::PasswordPolicy);
            }
        }
        if self.opts.require_digit && !pw.chars().any(|c| c.is_ascii_digit()) {
            return with_reject(out, RejectReason::PasswordPolicy);
        }
        if self.opts.require_upper && !pw.chars().any(|c| c.is_ascii_uppercase()) {
            return with_reject(out, RejectReason::PasswordPolicy);
        }
        if self.opts.require_symbol && !pw.chars().any(|c| !c.is_ascii_alphanumeric()) {
            return with_reject(out, RejectReason::PasswordPolicy);
        }
        let sc = strength::score(&pw);
        if let Some(min) = self.opts.min_strength {
            if sc < min {
                return with_reject(out, RejectReason::TooWeak);
            }
        }
        if let Some(max) = self.opts.max_strength {
            if sc > max {
                return with_reject(out, RejectReason::TooStrong);
            }
        }
        out.strength = sc;
        out.credential = Some(Credential { login: user, password: pw });
        out
    }

    fn looks_like_host(&self, seg: &str) -> bool {
        !seg.is_empty() && !seg.contains('@') && self.host_seg_re.is_match(seg)
    }

    fn clean_scheme_token(&self, tok: &str) -> String {
        let body = self.scheme_re.replace(tok, "").to_string();
        // A) scheme://user:pass@host[:port][/path]
        if let Some(at) = body.rfind('@') {
            if at > 0 {
                let head = &body[..at];
                let host_part = &body[at + 1..];
                if self.host_tail_re.is_match(host_part) && head.contains(':') {
                    if let Some((u, p)) = head.split_once(':') {
                        return format!("{u}:{p}");
                    }
                }
            }
        }
        // B) scheme://host[:port][/path][:|;]user:pass
        let had_slash = body.contains('/');
        let tail = if had_slash {
            body.rsplit('/').next().unwrap_or("").to_string()
        } else {
            body.clone()
        };
        if tail.is_empty() {
            return String::new();
        }
        let segs: Vec<&str> = tail.split(':').collect();
        let mut drop = 0usize;
        if !segs.is_empty() && self.looks_like_host(segs[0]) {
            drop = 1;
            if !had_slash && segs.len() >= 4 && !segs[1].is_empty() && segs[1].chars().all(|c| c.is_ascii_digit()) {
                drop = 2;
            }
        } else if had_slash && segs.len() >= 3 && !segs[0].contains('@') {
            drop = 1;
        }
        if segs.len() <= drop + 1 {
            return String::new();
        }
        segs[drop..].join(":")
    }

    /// returns (usable_token, was_url)
    fn clean_token(&self, tok: &str) -> (String, bool) {
        if tok.is_empty() {
            return (String::new(), false);
        }
        if self.scheme_re.is_match(tok) {
            if self.os_noise_re.is_match(tok) {
                return (String::new(), true);
            }
            return (self.clean_scheme_token(tok), true);
        }
        let low = tok.to_ascii_lowercase();
        if low.starts_with("www.") {
            // www.host/path...:cred  |  www.host:cred
            if let Some((_, rest)) = tok.split_once('/') {
                let last = rest.rsplit('/').next().unwrap_or("");
                if !last.contains(':') {
                    return (String::new(), true);
                }
                let segs: Vec<&str> = last.split(':').collect();
                if segs.len() >= 3 && !segs[0].contains('@') {
                    return (segs[1..].join(":"), true);
                }
                return (last.to_string(), true);
            }
            let parts: Vec<&str> = tok.split(':').collect();
            if parts.len() >= 3 {
                return (parts[1..].join(":"), true);
            }
            return (String::new(), true);
        }
        (tok.to_string(), false)
    }

    fn extract_tokens(&self, line: &str) -> (Option<(String, String)>, u32) {
        let mut urls = 0u32;
        let mut kept: Vec<String> = Vec::new();
        for tok in line.split_whitespace() {
            let (nt, hit) = self.clean_token(tok);
            if hit {
                urls += 1;
            }
            if !nt.is_empty() {
                kept.push(nt);
            }
        }
        let mut cand: Option<&String> = None;
        for t in &kept {
            if t.contains(':') {
                cand = Some(t);
            }
        }
        if let Some(c) = cand {
            if let Some((u, p)) = c.split_once(':') {
                return (Some((u.to_string(), p.to_string())), urls);
            }
        }
        if self.opts.allow_space_pairs
            && kept.len() == 2
            && !kept[0].contains(':')
            && (kept[0].contains('@') || kept[0].contains('.'))
            && !kept[1].contains('@')
        {
            return (Some((kept[0].clone(), kept[1].clone())), urls);
        }
        (None, urls)
    }

    pub fn source_host(&self, line: &str) -> Option<String> {
        for tok in line.split_whitespace() {
            if self.os_noise_re.is_match(tok) {
                continue;
            }
            if tok.contains('@') && !tok.contains("://") {
                continue;
            }
            if let Some(c) = self.host_pick_re.captures(tok) {
                if let Some(m) = c.get(1) {
                    let h = m.as_str().to_ascii_lowercase();
                    if h.contains('.') {
                        return Some(h);
                    }
                }
            }
        }
        None
    }

    pub fn is_email(&self, s: &str) -> bool {
        self.email_re.is_match(s)
    }

    pub fn is_bare(&self, s: &str) -> bool {
        self.bare_re.is_match(s)
    }

    /// email-variant expansion for one credential
    pub fn expand_entries(&self, cred: &Credential) -> Vec<String> {
        if self.email_variants && self.bare_re.is_match(&cred.login) && !cred.login.contains('@') {
            EMAIL_VARIANT_DOMAINS
                .iter()
                .map(|d| format!("{}@{}:{}", cred.login, d, cred.password))
                .collect()
        } else {
            vec![cred.line()]
        }
    }

    pub fn explain(&self, line: &str) -> String {
        let mut out = String::new();
        out.push_str(&format!("RAW          : {line:?}\n"));
        let s = clean(line);
        out.push_str(&format!("CLEANED      : {:?}\n", s.trim()));
        let delim = self.delimiter;
        out.push_str(&format!("DELIMITER    : {:?}\n", delim));
        let normalized = normalize_line(s.trim(), delim);
        out.push_str(&format!("NORMALIZED   : {normalized:?}\n"));
        out.push_str(&format!(
            "SOURCE HOST  : {}\n",
            self.source_host(s.trim()).unwrap_or_else(|| "(none)".into())
        ));
        let (pair, urls) = self.extract_tokens(&normalized);
        out.push_str(&format!("TOKENS       : {pair:?}   (urls removed: {urls})\n"));
        let outcome = self.parse_line_with_delim(line, delim);
        match outcome.credential {
            None => {
                out.push_str(&format!("RESULT       : REJECTED ({:?})\n", outcome.reject));
            }
            Some(c) => {
                out.push_str(&format!("LOGIN        : {}\n", c.login));
                out.push_str(&format!("PASSWORD     : {}\n", c.password));
                out.push_str(&format!(
                    "PASSWORD LEN : {}   STRENGTH: {}/100 ({})\n",
                    c.password.chars().count(),
                    outcome.strength,
                    strength::bucket_name(outcome.strength)
                ));
                out.push_str(&format!("FOLDED KEY   : {}\n", crate::fold::fold_login(&c.login)));
                out.push_str(&format!("FINAL LINE   : {}\n", c.line()));
                if self.is_bare(&c.login) {
                    out.push_str(&format!(
                        "NOTE         : bare username -> email expansion gives {} lines\n",
                        EMAIL_VARIANT_DOMAINS.len()
                    ));
                }
            }
        }
        out
    }
}

fn with_reject(mut o: LineOutcome, r: RejectReason) -> LineOutcome {
    o.reject = Some(r);
    o.credential = None;
    o
}

fn apply_custom_regex(re: &Regex, line: &str) -> Option<(String, String)> {
    let caps = re.captures(line)?;
    let names = re.capture_names().flatten().collect::<Vec<_>>();
    let mut user: Option<&str> = None;
    let mut pass: Option<&str> = None;
    for n in names {
        match n.to_ascii_lowercase().as_str() {
            "user" | "login" | "email" | "u" => user = caps.name(n).map(|m| m.as_str()),
            "pass" | "password" | "pwd" | "pw" | "p" => pass = caps.name(n).map(|m| m.as_str()),
            _ => {}
        }
    }
    if user.is_none() || pass.is_none() {
        if caps.len() >= 3 {
            user = caps.get(1).map(|m| m.as_str());
            pass = caps.get(2).map(|m| m.as_str());
        }
    }
    Some((user?.to_string(), pass?.to_string()))
}

pub fn looks_textual(head: &[u8]) -> bool {
    if head.is_empty() {
        return true;
    }
    if head.contains(&0) {
        return false;
    }
    let printable = head
        .iter()
        .filter(|b| **b >= 9 && **b <= 13 || **b >= 32)
        .count();
    let ratio = printable as f64 / head.len() as f64;
    ratio >= 0.85
}
@@@ END FILE @@@


@@@ FILE: crates/cf-parse/src/selftest.rs @@@
use crate::engine::{detect_delimiter, Parser};
use crate::fold::fold_login;
use crate::strength;
use cf_core::config::PipelineOptions;
use cf_core::model::Credential;
use cf_core::Result;

pub fn run() -> Result<()> {
    let parser = Parser::new(PipelineOptions::default())?;
    let cases: Vec<(&str, Option<(&str, &str)>)> = vec![
        ("https://www.example.com:alice@example.com:Summer2024", Some(("alice@example.com", "Summer2024"))),
        ("bob:qwerty123", Some(("bob", "qwerty123"))),
        ("https://site.com/path:dave:pa:ss:word", Some(("dave", "pa:ss:word"))),
        ("https://site.com:kev:1nsecure", Some(("kev", "1nsecure"))),
        ("http://user:pass@site.com:8080/x", Some(("user", "pass"))),
        ("eve | letmein", Some(("eve", "letmein"))),
        ("eve;letmein", Some(("eve", "letmein"))),
        ("eve\tletmein", Some(("eve", "letmein"))),
        ("eve@mail.com letmein", Some(("eve@mail.com", "letmein"))),
        ("www.site.com:frank:pa55", Some(("frank", "pa55"))),
        ("www.site.com/a/b/hank:a:b", Some(("hank", "a:b"))),
        ("chrome://extensions", None),
        ("t.me/channel", None),
        ("Profile:Default", None),
        ("android://com.app", None),
        ("https://example.com/", None),
        ("", None),
        ("bo\u{200b}b:pa\u{feff}ss", Some(("bob", "pass"))),
    ];
    let mut failures: Vec<String> = Vec::new();
    for (line, want) in &cases {
        let got = parser.parse_line(line).credential;
        let got_pair = got.as_ref().map(|c| (c.login.as_str(), c.password.as_str()));
        if got_pair != *want {
            failures.push(format!("extract({line:?}) got {got_pair:?} want {want:?}"));
        }
    }
    // delimiter
    if detect_delimiter(&["a,b".into(), "c,d".into()]) != ',' {
        failures.push("detect_delimiter comma".into());
    }
    if detect_delimiter(&["a:b".into(), "c:d".into()]) != ':' {
        failures.push("detect_delimiter colon".into());
    }
    // strength
    if strength::score("P@ssw0rd!2024") <= strength::score("123456") {
        failures.push("strength order".into());
    }
    if strength::bucket_name(0) != "weak" || strength::bucket_name(95) != "elite" {
        failures.push("strength buckets".into());
    }
    // fold
    if fold_login("J.Doe+promo@googlemail.com") != "jdoe@gmail.com" {
        failures.push("fold gmail".into());
    }
    if fold_login("Bob") != "bob" {
        failures.push("fold bare".into());
    }
    // variants
    let opts = PipelineOptions { email_variants: true, ..PipelineOptions::default() };
    let p2 = Parser::new(opts)?;
    let v = p2.expand_entries(&Credential { login: "bob".into(), password: "pw".into() });
    if v.len() != 16 {
        failures.push(format!("email variants: {}", v.len()));
    }
    // filters
    let opts = PipelineOptions { filter_domains: vec!["gmail.com".into()], ..PipelineOptions::default() };
    let p3 = Parser::new(opts)?;
    if p3.parse_line("a@gmail.com:p").credential.is_some() {
        failures.push("domain filter".into());
    }
    let opts = PipelineOptions { min_strength: Some(40), ..PipelineOptions::default() };
    let p4 = Parser::new(opts)?;
    if p4.parse_line("a:123456").credential.is_some() {
        failures.push("min strength".into());
    }
    // custom regex
    let opts = PipelineOptions {
        custom_regex: Some(r"LOGIN=(?P<user>\S+)\s+PASS=(?P<pass>\S+)".into()),
        ..PipelineOptions::default()
    };
    let p5 = Parser::new(opts)?;
    let c = p5.parse_line("LOGIN=zed PASS=hunter2").credential;
    if c.map(|c| c.line()) != Some("zed:hunter2".to_string()) {
        failures.push("custom regex".into());
    }
    if failures.is_empty() {
        println!("CF-PARSE SELFTEST OK — all assertions passed.");
        Ok(())
    } else {
        for f in &failures {
            eprintln!("FAIL: {f}");
        }
        Err(cf_core::CfError::Parse(format!("{} assertion(s) failed", failures.len())))
    }
}
@@@ END FILE @@@


@@@ FILE: crates/cf-archive/Cargo.toml @@@
[package]
name = "cf-archive"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
cf-core = { path = "../cf-core" }
cf-parse = { path = "../cf-parse" }
zip.workspace = true
flate2.workspace = true
bzip2.workspace = true
xz2.workspace = true
zstd.workspace = true
tar.workspace = true
sevenz-rust.workspace = true
tempfile.workspace = true
walkdir.workspace = true
tracing.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-archive/src/lib.rs @@@
pub mod external;
pub mod sniff;

use cf_core::config::ArchiveOptions;
use cf_core::metrics::Stats;
use cf_core::{CfError, Result};
use sniff::ArchiveKind;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use walkdir::WalkDir;

pub struct Expansion {
    pub leaves: Vec<PathBuf>,
    pub tmp: Option<tempfile::TempDir>,
}

pub struct Expander {
    cfg: ArchiveOptions,
    seq: AtomicU64,
}

pub fn is_archive(kind: ArchiveKind) -> bool {
    !matches!(kind, ArchiveKind::Text | ArchiveKind::Other)
}

fn stem_for_decompressed(src: &Path) -> String {
    let name = src.file_name().and_then(|s| s.to_str()).unwrap_or("blob");
    let low = name.to_ascii_lowercase();
    for ext in [".tgz", ".tbz", ".tbz2", ".txz", ".tzst"] {
        if low.ends_with(ext) {
            let base = &name[..name.len() - ext.len()];
            return format!("{base}.tar");
        }
    }
    match src.file_stem().and_then(|s| s.to_str()) {
        Some(st) if !st.is_empty() => st.to_string(),
        _ => "decompressed.bin".to_string(),
    }
}

impl Expander {
    pub fn new(cfg: ArchiveOptions) -> Self {
        Self { cfg, seq: AtomicU64::new(0) }
    }

    fn next_dir(&self, work: &Path, tag: &str) -> PathBuf {
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        work.join(format!("{tag}-{n:05}"))
    }

    /// Expands a source path; returns text leaves (archives are extracted recursively to disk).
    pub fn expand_source(&self, src: &Path, stats: &mut Stats) -> Result<Expansion> {
        let kind = sniff::sniff_path(src)?;
        match kind {
            ArchiveKind::Text => Ok(Expansion { leaves: vec![src.to_path_buf()], tmp: None }),
            ArchiveKind::Other => {
                if self.cfg.skip_binary || !self.cfg.auto_extract {
                    stats.binary_skipped += 1;
                    Ok(Expansion { leaves: Vec::new(), tmp: None })
                } else {
                    Ok(Expansion { leaves: vec![src.to_path_buf()], tmp: None })
                }
            }
            _ => {
                if !self.cfg.auto_extract {
                    return Err(CfError::Archive(format!(
                        "{} is an archive but archive.auto_extract=false",
                        src.display()
                    )));
                }
                let tmp = match &self.cfg.temp_dir {
                    Some(d) => {
                        fs::create_dir_all(d)?;
                        tempfile::Builder::new().prefix("cf-expand-").tempdir_in(d)?
                    }
                    None => tempfile::Builder::new().prefix("cf-expand-").tempdir()?,
                };
                let mut leaves = Vec::new();
                let mut depth_stats = Stats::default();
                self.expand_into(src, kind, tmp.path(), 0, &mut depth_stats, &mut leaves)?;
                merge_archive_stats(stats, &depth_stats);
                Ok(Expansion { leaves, tmp: Some(tmp) })
            }
        }
    }

    fn expand_into(
        &self,
        src: &Path,
        kind: ArchiveKind,
        work: &Path,
        depth: usize,
        stats: &mut Stats,
        leaves: &mut Vec<PathBuf>,
    ) -> Result<()> {
        if depth > self.cfg.max_depth {
            return Err(CfError::Archive(format!(
                "archive nesting deeper than {} at {}",
                self.cfg.max_depth,
                src.display()
            )));
        }
        if stats.archive_entries > self.cfg.max_entries {
            return Err(CfError::Archive("archive.max_entries exceeded".into()));
        }
        match kind {
            ArchiveKind::Text => {
                leaves.push(src.to_path_buf());
                Ok(())
            }
            ArchiveKind::Zip => {
                let dest = self.next_dir(work, "zip");
                extract_zip(src, &dest, &self.cfg, stats)?;
                self.walk_extracted(&dest, depth, stats, leaves)
            }
            ArchiveKind::Tar => {
                let dest = self.next_dir(work, "tar");
                extract_tar(src, &dest, &self.cfg, stats)?;
                self.walk_extracted(&dest, depth, stats, leaves)
            }
            ArchiveKind::Gzip | ArchiveKind::Bzip2 | ArchiveKind::Xz | ArchiveKind::Zstd => {
                let dest = self.next_dir(work, "stream");
                fs::create_dir_all(&dest)?;
                let out = dest.join(stem_for_decompressed(src));
                decompress_stream(src, &out, kind)?;
                stats.archives_expanded += 1;
                let out_kind = sniff::sniff_path(&out)?;
                self.expand_into(&out, out_kind, work, depth + 1, stats, leaves)
            }
            ArchiveKind::SevenZip => {
                let dest = self.next_dir(work, "sevenz");
                extract_sevenz(src, &dest, &self.cfg, stats)?;
                self.walk_extracted(&dest, depth, stats, leaves)
            }
            ArchiveKind::Rar => {
                let dest = self.next_dir(work, "rar");
                extract_rar_with_fallback(src, &dest, &self.cfg, stats)?;
                self.walk_extracted(&dest, depth, stats, leaves)
            }
            ArchiveKind::Other => {
                stats.binary_skipped += 1;
                Ok(())
            }
        }
    }

    fn walk_extracted(&self, dir: &Path, depth: usize, stats: &mut Stats, leaves: &mut Vec<PathBuf>) -> Result<()> {
        for entry in WalkDir::new(dir).follow_links(false) {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    stats.errors.push(format!("walk {}: {e}", dir.display()));
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path().to_path_buf();
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    stats.errors.push(format!("stat {}: {e}", p.display()));
                    continue;
                }
            };
            if meta.len() > self.cfg.max_single_file_bytes {
                stats.errors.push(format!(
                    "skipping {} ({} bytes > max_single_file_bytes)",
                    p.display(),
                    meta.len()
                ));
                continue;
            }
            stats.archive_bytes += meta.len();
            if stats.archive_bytes > self.cfg.max_expanded_bytes {
                return Err(CfError::Archive("archive.max_expanded_bytes exceeded".into()));
            }
            let k = sniff::sniff_path(&p)?;
            if k == ArchiveKind::Text {
                leaves.push(p);
            } else if k == ArchiveKind::Other {
                stats.binary_skipped += 1;
            } else {
                self.expand_into(&p, k, dir, depth + 1, stats, leaves)?;
            }
        }
        Ok(())
    }
}

fn merge_archive_stats(dst: &mut Stats, src: &Stats) {
    dst.archives_expanded += src.archives_expanded;
    dst.archive_entries += src.archive_entries;
    dst.archive_bytes += src.archive_bytes;
    dst.binary_skipped += src.binary_skipped;
    for e in &src.errors {
        if dst.errors.len() < 200 {
            dst.errors.push(e.clone());
        }
    }
}

fn check_entry_caps(cfg: &ArchiveOptions, stats: &Stats, extra: u64) -> Result<()> {
    if stats.archive_entries + extra > cfg.max_entries {
        return Err(CfError::Archive("archive.max_entries exceeded".into()));
    }
    if stats.archive_bytes + extra > cfg.max_expanded_bytes {
        return Err(CfError::Archive("archive.max_expanded_bytes exceeded".into()));
    }
    Ok(())
}

fn extract_zip(src: &Path, dest: &Path, cfg: &ArchiveOptions, stats: &mut Stats) -> Result<()> {
    fs::create_dir_all(dest)?;
    let file = File::open(src)?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| CfError::Archive(format!("zip {}: {e}", src.display())))?;
    let n = zip.len();
    let mut total: u64 = 0;
    for i in 0..n {
        let f = zip
            .by_index(i)
            .map_err(|e| CfError::Archive(format!("zip entry {} of {}: {e}", i, src.display())))?;
        total = total.saturating_add(f.size());
        check_entry_caps(cfg, stats, 1)?;
        if total > cfg.max_expanded_bytes {
            return Err(CfError::Archive(format!(
                "zip {} expands to more than max_expanded_bytes",
                src.display()
            )));
        }
    }
    drop(zip);
    let file = File::open(src)?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| CfError::Archive(format!("zip reopen {}: {e}", src.display())))?;
    zip.extract(dest)
        .map_err(|e| CfError::Archive(format!("zip extract {}: {e}", src.display())))?;
    stats.archive_entries += n as u64;
    stats.archives_expanded += 1;
    stats.archive_bytes += total;
    Ok(())
}

fn extract_tar(src: &Path, dest: &Path, cfg: &ArchiveOptions, stats: &mut Stats) -> Result<()> {
    fs::create_dir_all(dest)?;
    let file = File::open(src)?;
    let mut ar = tar::Archive::new(BufReader::new(file));
    let entries = ar
        .entries()
        .map_err(|e| CfError::Archive(format!("tar {}: {e}", src.display())))?;
    for entry in entries {
        let mut e = entry.map_err(|er| CfError::Archive(format!("tar entry {}: {er}", src.display())))?;
        let etype = e.header().entry_type();
        if !etype.is_file() {
            continue;
        }
        let size = e.header().size().unwrap_or(0);
        if size > cfg.max_single_file_bytes {
            continue;
        }
        check_entry_caps(cfg, stats, 1)?;
        stats.archive_entries += 1;
        stats.archive_bytes += size;
        e.unpack_in(dest)
            .map_err(|err| CfError::Archive(format!("tar unpack {}: {err}", src.display())))?;
    }
    stats.archives_expanded += 1;
    Ok(())
}

fn decompress_stream(src: &Path, dest: &Path, kind: ArchiveKind) -> Result<()> {
    let input = BufReader::with_capacity(1 << 20, File::open(src)?);
    let out = File::create(dest)?;
    let mut w = BufWriter::with_capacity(1 << 20, out);
    match kind {
        ArchiveKind::Gzip => {
            let mut r = flate2::read::MultiGzDecoder::new(input);
            std::io::copy(&mut r, &mut w)?;
        }
        ArchiveKind::Bzip2 => {
            let mut r = bzip2::read::BzDecoder::new(input);
            std::io::copy(&mut r, &mut w)?;
        }
        ArchiveKind::Xz => {
            let mut r = xz2::read::XzDecoder::new(input);
            std::io::copy(&mut r, &mut w)?;
        }
        ArchiveKind::Zstd => {
            let mut r = zstd::stream::read::Decoder::new(input)
                .map_err(|e| CfError::Archive(format!("zstd {}: {e}", src.display())))?;
            std::io::copy(&mut r, &mut w)?;
        }
        _ => return Err(CfError::Archive(format!("not a stream format: {:?}", kind))),
    }
    w.flush()?;
    Ok(())
}

fn extract_sevenz(src: &Path, dest: &Path, cfg: &ArchiveOptions, stats: &mut Stats) -> Result<()> {
    fs::create_dir_all(dest)?;
    let before = dir_file_count(dest);
    sevenz_rust::decompress_file(src, dest)
        .map_err(|e| CfError::Archive(format!("7z {}: {e}", src.display())))?;
    let after = dir_file_count(dest);
    stats.archive_entries += after.saturating_sub(before);
    stats.archives_expanded += 1;
    let bytes = dir_size(dest);
    if bytes > cfg.max_expanded_bytes {
        return Err(CfError::Archive("7z extraction exceeded max_expanded_bytes".into()));
    }
    stats.archive_bytes += bytes;
    Ok(())
}

fn extract_rar_with_fallback(src: &Path, dest: &Path, cfg: &ArchiveOptions, stats: &mut Stats) -> Result<()> {
    fs::create_dir_all(dest)?;
    let before = dir_file_count(dest);
    match external::extract_rar(src, dest, cfg.external_timeout_secs) {
        Ok(()) => {}
        Err(e) => {
            // fallback: 7zip may handle rar5 where unrar is missing
            if let Err(e2) = external::extract_7z_cli(src, dest, cfg.external_timeout_secs) {
                return Err(CfError::Archive(format!(
                    "rar {}: {e}; fallback 7z: {e2}",
                    src.display()
                )));
            }
        }
    }
    let after = dir_file_count(dest);
    stats.archive_entries += after.saturating_sub(before);
    stats.archives_expanded += 1;
    let bytes = dir_size(dest);
    if bytes > cfg.max_expanded_bytes {
        return Err(CfError::Archive("rar extraction exceeded max_expanded_bytes".into()));
    }
    stats.archive_bytes += bytes;
    Ok(())
}

fn dir_size(dir: &Path) -> u64 {
    WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok().map(|m| m.len()))
        .sum()
}

fn dir_file_count(dir: &Path) -> u64 {
    WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .count() as u64
}

/// Utility: explicit archive expansion used by `combo-forge archive`.
pub fn expand_archive_to_dir(src: &Path, out_dir: &Path) -> Result<Stats> {
    let cfg = ArchiveOptions { keep_extracted: true, ..ArchiveOptions::default() };
    let exp = Expander::new(cfg);
    let mut stats = Stats::default();
    let kind = sniff::sniff_path(src)?;
    if !is_archive(kind) {
        return Err(CfError::Archive(format!("{} is not an archive", src.display())));
    }
    fs::create_dir_all(out_dir)?;
    let mut leaves = Vec::new();
    exp.expand_into(src, kind, out_dir, 0, &mut stats, &mut leaves)?;
    stats.output_lines = leaves.len() as u64;
    Ok(stats)
}
@@@ END FILE @@@


@@@ FILE: crates/cf-archive/src/sniff.rs @@@
use cf_core::Result;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    Text,
    Zip,
    Gzip,
    Bzip2,
    Xz,
    Zstd,
    SevenZip,
    Rar,
    Tar,
    Other,
}

const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "text", "csv", "tsv", "log", "lst", "list", "combo", "combos", "dat", "json", "jsonl",
    "ndjson", "md", "ini", "cfg", "conf", "yaml", "yml", "xml", "sql", "html", "htm",
];

pub fn sniff_bytes(head: &[u8]) -> ArchiveKind {
    if head.len() >= 4 && head[..4] == [0x50, 0x4b, 0x03, 0x04] {
        return ArchiveKind::Zip;
    }
    if head.len() >= 4 && (head[..4] == [0x50, 0x4b, 0x05, 0x06] || head[..4] == [0x50, 0x4b, 0x07, 0x08]) {
        return ArchiveKind::Zip;
    }
    if head.len() >= 2 && head[0] == 0x1f && head[1] == 0x8b {
        return ArchiveKind::Gzip;
    }
    if head.len() >= 3 && &head[..3] == b"BZh" {
        return ArchiveKind::Bzip2;
    }
    if head.len() >= 6 && head[..6] == [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00] {
        return ArchiveKind::Xz;
    }
    if head.len() >= 4 && head[..4] == [0x28, 0xb5, 0x2f, 0xfd] {
        return ArchiveKind::Zstd;
    }
    if head.len() >= 6 && head[..6] == [0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c] {
        return ArchiveKind::SevenZip;
    }
    if head.len() >= 6 && &head[..6] == b"Rar!\x1a\x07" {
        return ArchiveKind::Rar;
    }
    if head.len() > 262 && &head[257..262] == b"ustar" {
        return ArchiveKind::Tar;
    }
    if cf_parse::engine::looks_textual(head) {
        return ArchiveKind::Text;
    }
    ArchiveKind::Other
}

pub fn sniff_path(path: &Path) -> Result<ArchiveKind> {
    let mut f = std::fs::File::open(path)?;
    let mut head = [0u8; 512];
    let n = f.read(&mut head)?;
    let slice = &head[..n];
    let kind = sniff_bytes(slice);
    if kind != ArchiveKind::Other {
        return Ok(kind);
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "tar" => Ok(ArchiveKind::Tar),
        "zip" | "docx" | "xlsx" | "pptx" | "jar" | "apk" | "epub" => Ok(ArchiveKind::Zip),
        "gz" | "tgz" => Ok(ArchiveKind::Gzip),
        "bz2" | "tbz" | "tbz2" => Ok(ArchiveKind::Bzip2),
        "xz" | "txz" => Ok(ArchiveKind::Xz),
        "zst" | "tzst" => Ok(ArchiveKind::Zstd),
        "7z" => Ok(ArchiveKind::SevenZip),
        "rar" => Ok(ArchiveKind::Rar),
        e if TEXT_EXTENSIONS.contains(&e) => Ok(ArchiveKind::Text),
        _ => Ok(ArchiveKind::Other),
    }
}
@@@ END FILE @@@


@@@ FILE: crates/cf-archive/src/external.rs @@@
use cf_core::{CfError, Result};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub fn find_tool(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<OsString> = if cfg!(windows) {
        vec![OsString::from(".exe"), OsString::from("")]
    } else {
        vec![OsString::from("")]
    };
    for dir in std::env::split_paths(&path) {
        for name in names {
            for ext in &exts {
                let mut cand = dir.join(name);
                let mut s = cand.as_os_str().to_os_string();
                s.push(ext);
                cand = PathBuf::from(s);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn run_with_timeout(mut cmd: Command, timeout_secs: u64) -> Result<bool> {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| CfError::Archive(format!("spawn external tool: {e}")))?;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.max(1));
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.success()),
            Ok(None) => {
                if Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CfError::Archive(format!(
                        "external extractor timed out after {timeout_secs}s"
                    )));
                }
                std::thread::sleep(Duration::from_millis(75));
            }
            Err(e) => return Err(CfError::Archive(format!("wait external tool: {e}"))),
        }
    }
}

pub fn extract_rar(src: &Path, dest: &Path, timeout_secs: u64) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    if let Some(unrar) = find_tool(&["unrar", "rar"]) {
        let mut cmd = Command::new(&unrar);
        cmd.arg("x").arg("-o+").arg("-p-").arg("-idq").arg("--").arg(src).arg(format!("{}/", dest.display()));
        if run_with_timeout(cmd, timeout_secs)? {
            return Ok(());
        }
    }
    Err(CfError::Archive("unrar not found or failed".into()))
}

pub fn extract_7z_cli(src: &Path, dest: &Path, timeout_secs: u64) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    for name in ["7zz", "7z", "7za"] {
        if let Some(bin) = find_tool(&[name]) {
            let mut cmd = Command::new(&bin);
            cmd.arg("x").arg("-y").arg("-bd").arg("-p-").arg(format!("-o{}", dest.display())).arg(src);
            if run_with_timeout(cmd, timeout_secs)? {
                return Ok(());
            }
        }
    }
    Err(CfError::Archive("no 7zip-compatible CLI found (install unrar)".into()))
}
@@@ END FILE @@@


@@@ FILE: crates/cf-sink/Cargo.toml @@@
[package]
name = "cf-sink"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
cf-core = { path = "../cf-core" }
serde.workspace = true
serde_json.workspace = true
rusqlite.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-sink/src/lib.rs @@@
use cf_core::metrics::Stats;
use cf_core::model::{provider_of, split_entry, OutputFormat};
use cf_core::{CfError, Result};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

pub trait Sink: Send {
    fn write_lines(&mut self, lines: &[String]) -> Result<()>;
    fn finish(&mut self, stats: &Stats) -> Result<()>;
}

#[derive(Debug, Clone)]
pub struct SinkOptions {
    pub append: bool,
    pub html_preview_lines: usize,
    pub sqlite_table: String,
    pub run_label: String,
}

impl Default for SinkOptions {
    fn default() -> Self {
        Self {
            append: false,
            html_preview_lines: 500,
            sqlite_table: "credentials".to_string(),
            run_label: "dataset".to_string(),
        }
    }
}

fn temp_sibling(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(format!(".tmp.{}", std::process::id()));
    PathBuf::from(s)
}

fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

pub struct TxtSink {
    tmp: PathBuf,
    final_path: PathBuf,
    w: Option<BufWriter<File>>,
    rename: bool,
}

impl TxtSink {
    pub fn new(path: &Path, append: bool) -> Result<Self> {
        ensure_parent(path)?;
        if append {
            let f = OpenOptions::new().create(true).append(true).open(path)?;
            Ok(Self {
                tmp: path.to_path_buf(),
                final_path: path.to_path_buf(),
                w: Some(BufWriter::with_capacity(1 << 20, f)),
                rename: false,
            })
        } else {
            let tmp = temp_sibling(path);
            let f = File::create(&tmp)?;
            Ok(Self {
                tmp,
                final_path: path.to_path_buf(),
                w: Some(BufWriter::with_capacity(1 << 20, f)),
                rename: true,
            })
        }
    }
}

impl Sink for TxtSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.w.as_mut().ok_or_else(|| CfError::Sink("txt sink closed".into()))?;
        for l in lines {
            w.write_all(l.as_bytes())?;
            w.write_all(b"\n")?;
        }
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            w.flush()?;
            drop(w);
        }
        if self.rename {
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub struct CsvSink {
    tmp: PathBuf,
    final_path: PathBuf,
    w: Option<BufWriter<File>>,
    append: bool,
}

impl CsvSink {
    pub fn new(path: &Path, append: bool) -> Result<Self> {
        ensure_parent(path)?;
        let exists_nonempty = path.exists() && fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false);
        let tmp = temp_sibling(path);
        let f = if append {
            OpenOptions::new().create(true).append(true).open(path)?
        } else {
            File::create(&tmp)?
        };
        let mut s = Self {
            tmp,
            final_path: path.to_path_buf(),
            w: Some(BufWriter::with_capacity(1 << 20, f)),
            append,
        };
        if !(append && exists_nonempty) {
            if let Some(w) = s.w.as_mut() {
                w.write_all(b"login,password,provider,strength\n")?;
            }
        }
        Ok(s)
    }
}

impl Sink for CsvSink {
    // FIX: previous version had dead placeholder lines; cleaned.
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.w.as_mut().ok_or_else(|| CfError::Sink("csv sink closed".into()))?;
        for l in lines {
            let (login, pw) = split_entry(l);
            let row = format!(
                "{},{},{},{}\n",
                csv_field(login),
                csv_field(pw),
                csv_field(&provider_of(login)),
                cf_sink_strength(pw)
            );
            w.write_all(row.as_bytes())?;
        }
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            w.flush()?;
            drop(w);
        }
        if !self.append {
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

/// Self-contained strength copy (keeps cf-sink free of cf-parse dependency cycles).
pub fn cf_sink_strength(pw: &str) -> u32 {
    if pw.is_empty() {
        return 0;
    }
    let l = pw.chars().count() as i32;
    let mut sc = l.min(16) * 3;
    let cls = [
        pw.chars().any(|c| c.is_ascii_lowercase()),
        pw.chars().any(|c| c.is_ascii_uppercase()),
        pw.chars().any(|c| c.is_ascii_digit()),
        pw.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .iter()
    .filter(|b| **b)
    .count() as i32;
    sc += cls * 8;
    let mut set = std::collections::HashSet::new();
    for c in pw.chars() {
        set.insert(c);
    }
    sc += ((set.len() as f32 / l.max(1) as f32) * 20.0) as i32;
    if l < 8 {
        sc -= 20;
    }
    if l >= 20 {
        sc += 6;
    }
    sc.clamp(0, 100) as u32
}

#[derive(serde::Serialize)]
struct JsonRec<'a> {
    login: &'a str,
    password: &'a str,
    provider: String,
    strength: u32,
}

pub struct JsonSink {
    tmp: PathBuf,
    final_path: PathBuf,
    w: Option<BufWriter<File>>,
    first: bool,
    append: bool,
}

impl JsonSink {
    pub fn new(path: &Path, append: bool) -> Result<Self> {
        ensure_parent(path)?;
        let exists_nonempty = path.exists() && fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false);
        let tmp = temp_sibling(path);
        let f = if append && exists_nonempty {
            OpenOptions::new().append(true).open(path)?
        } else {
            File::create(&tmp)?
        };
        let mut w = BufWriter::with_capacity(1 << 20, f);
        let mut first = true;
        if !append || !exists_nonempty {
            w.write_all(b"[\n")?;
        } else {
            first = false;
        }
        Ok(Self { tmp, final_path: path.to_path_buf(), w: Some(w), first, append })
    }
}

impl Sink for JsonSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.w.as_mut().ok_or_else(|| CfError::Sink("json sink closed".into()))?;
        for l in lines {
            let (login, pw) = split_entry(l);
            let rec = JsonRec {
                login,
                password: pw,
                provider: provider_of(login),
                strength: cf_sink_strength(pw),
            };
            let text = serde_json::to_string(&rec)?;
            if !self.first {
                w.write_all(b",\n")?;
            }
            self.first = false;
            w.write_all(text.as_bytes())?;
        }
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            w.write_all(b"\n]\n")?;
            w.flush()?;
            drop(w);
        }
        if !self.append {
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

pub struct JsonlSink {
    tmp: PathBuf,
    final_path: PathBuf,
    w: Option<BufWriter<File>>,
    append: bool,
}

impl JsonlSink {
    pub fn new(path: &Path, append: bool) -> Result<Self> {
        ensure_parent(path)?;
        let tmp = temp_sibling(path);
        let f = if append {
            OpenOptions::new().create(true).append(true).open(path)?
        } else {
            File::create(&tmp)?
        };
        Ok(Self { tmp, final_path: path.to_path_buf(), w: Some(BufWriter::with_capacity(1 << 20, f)), append })
    }
}

impl Sink for JsonlSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.w.as_mut().ok_or_else(|| CfError::Sink("jsonl sink closed".into()))?;
        for l in lines {
            let (login, pw) = split_entry(l);
            let rec = JsonRec {
                login,
                password: pw,
                provider: provider_of(login),
                strength: cf_sink_strength(pw),
            };
            w.write_all(serde_json::to_string(&rec)?.as_bytes())?;
            w.write_all(b"\n")?;
        }
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            w.flush()?;
            drop(w);
        }
        if !self.append {
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

fn safe_table(name: &str) -> String {
    let t: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    if t.is_empty() {
        "credentials".to_string()
    } else {
        t
    }
}

pub struct SqliteSink {
    conn: rusqlite::Connection,
    table: String,
    tmp: PathBuf,
    final_path: PathBuf,
    append: bool,
}

impl SqliteSink {
    pub fn new(path: &Path, append: bool, table: &str) -> Result<Self> {
        ensure_parent(path)?;
        let tmp = temp_sibling(path);
        let real = if append { path.to_path_buf() } else { tmp.clone() };
        let conn = rusqlite::Connection::open(&real).map_err(|e| CfError::Sink(format!("sqlite open: {e}")))?;
        let t = safe_table(table);
        let sql = format!(
            "CREATE TABLE IF NOT EXISTS {t} (login TEXT, password TEXT, provider TEXT, strength INTEGER); \
             CREATE INDEX IF NOT EXISTS idx_{t}_login ON {t}(login);"
        );
        conn.execute_batch(&sql).map_err(|e| CfError::Sink(format!("sqlite schema: {e}")))?;
        Ok(Self { conn, table: t, tmp, final_path: path.to_path_buf(), append })
    }
}

impl Sink for SqliteSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let sql = format!("INSERT INTO {} (login, password, provider, strength) VALUES (?1, ?2, ?3, ?4)", self.table);
        let tx = self.conn.unchecked_transaction().map_err(|e| CfError::Sink(e.to_string()))?;
        {
            let mut stmt = tx.prepare(&sql).map_err(|e| CfError::Sink(e.to_string()))?;
            for l in lines {
                let (login, pw) = split_entry(l);
                stmt.execute(rusqlite::params![login, pw, provider_of(login), cf_sink_strength(pw) as i64])
                    .map_err(|e| CfError::Sink(format!("sqlite insert: {e}")))?;
            }
        }
        tx.commit().map_err(|e| CfError::Sink(e.to_string()))?;
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        if !self.append {
            let placeholder = rusqlite::Connection::open_in_memory().map_err(|e| CfError::Sink(e.to_string()))?;
            drop(std::mem::replace(&mut self.conn, placeholder));
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

fn html_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

pub struct HtmlSink {
    tmp: PathBuf,
    final_path: PathBuf,
    body_path: PathBuf,
    body: Option<BufWriter<File>>,
    label: String,
}

impl HtmlSink {
    pub fn new(path: &Path, label: &str) -> Result<Self> {
        ensure_parent(path)?;
        let tmp = temp_sibling(path);
        let mut bp = tmp.as_os_str().to_os_string();
        bp.push(".body");
        let body_path = PathBuf::from(bp);
        let body = BufWriter::with_capacity(1 << 20, File::create(&body_path)?);
        Ok(Self { tmp, final_path: path.to_path_buf(), body_path, body: Some(body), label: label.to_string() })
    }
}

impl Sink for HtmlSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.body.as_mut().ok_or_else(|| CfError::Sink("html sink closed".into()))?;
        for l in lines {
            w.write_all(html_escape(l).as_bytes())?;
            w.write_all(b"\n")?;
        }
        Ok(())
    }
    fn finish(&mut self, stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.body.take() {
            w.flush()?;
            drop(w);
        }
        let mut out = BufWriter::new(File::create(&self.tmp)?);
        let hist = &stats.strength_counts;
        let total: u64 = hist.iter().sum::<u64>().max(1);
        let names = ["weak", "fair", "strong", "elite"];
        let mut bars = String::new();
        for i in 0..4 {
            let pct = (hist[i] as f64 / total as f64 * 100.0) as u32;
            bars.push_str(&format!(
                "<div class='bar'><span>{}</span><i style='width:{}%'></i><b>{}</b></div>\n",
                names[i], pct, hist[i]
            ));
        }
        let head = format!(
            "<!doctype html><html><head><meta charset='utf-8'><title>combo-forge — {label}</title>\
<style>body{{font:14px/1.5 -apple-system,Segoe UI,Roboto,sans-serif;background:#14161c;color:#e6e6e6;margin:28px}}\
h1{{font-size:20px;margin:0 0 6px}} .muted{{color:#9aa4b2}} table{{border-collapse:collapse}}\
td,th{{text-align:left;padding:4px 18px 4px 0;font-weight:400}} th{{color:#9aa4b2}}\
.bar{{display:flex;align-items:center;gap:10px;margin:3px 0}} .bar span{{width:56px;color:#9aa4b2}}\
.bar i{{display:block;height:10px;background:#f2453d;border-radius:5px}} pre{{background:#0d0f13;padding:14px;\
border-radius:8px;overflow:auto;font:12px/1.45 ui-monospace,Consolas,monospace}}</style></head><body>\
<h1>combo-forge report — {label}</h1><p class='muted'>generated {now}</p>\
<table><tr><th>Input lines</th><td>{ti}</td></tr><tr><th>Output lines</th><td>{ol}</td></tr>\
<tr><th>Duplicates removed</th><td>{du}</td></tr><tr><th>Invalid / junk</th><td>{inv}</td></tr>\
<tr><th>Avg strength</th><td>{avg}/100</td></tr><tr><th>Elapsed</th><td>{ms} ms</td></tr></table>\
<h2>Password strength</h2>{bars}<h2>Lines</h2><pre>",
            label = html_escape(&self.label),
            now = cf_core::util::now_iso(),
            ti = stats.total_input,
            ol = stats.output_lines,
            du = stats.duplicates_removed,
            inv = stats.dropped_invalid,
            avg = stats.avg_strength(),
            ms = stats.elapsed_ms,
            bars = bars
        );
        out.write_all(head.as_bytes())?;
        let mut body = File::open(&self.body_path)?;
        std::io::copy(&mut body, &mut out)?;
        out.write_all(b"</pre></body></html>\n")?;
        out.flush()?;
        drop(out);
        let _ = fs::remove_file(&self.body_path);
        fs::rename(&self.tmp, &self.final_path)?;
        Ok(())
    }
}

pub struct StdoutSink {
    w: BufWriter<std::io::Stdout>,
}

impl Default for StdoutSink {
    fn default() -> Self {
        Self { w: BufWriter::new(std::io::stdout()) }
    }
}

impl Sink for StdoutSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        for l in lines {
            self.w.write_all(l.as_bytes())?;
            self.w.write_all(b"\n")?;
        }
        self.w.flush()?;
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        self.w.flush()?;
        Ok(())
    }
}

pub struct ShardSink {
    path: PathBuf,
    format: OutputFormat,
    opts: SinkOptions,
    chunk: usize,
    idx: usize,
    cur: Option<Box<dyn Sink>>,
    buf: Vec<String>,
}

impl ShardSink {
    pub fn new(path: &Path, format: OutputFormat, opts: SinkOptions, chunk: usize) -> Self {
        Self { path: path.to_path_buf(), format, opts, chunk: chunk.max(1), idx: 0, cur: None, buf: Vec::new() }
    }
    fn shard_path(&self) -> PathBuf {
        let stem = self.path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
        let ext = self.path.extension().and_then(|s| s.to_str()).unwrap_or(self.format.ext());
        let dir = self.path.parent().unwrap_or_else(|| Path::new("."));
        dir.join(format!("{}_{:04}.{}", stem, self.idx + 1, ext))
    }
    fn roll(&mut self) -> Result<()> {
        if let Some(mut s) = self.cur.take() {
            s.finish(&Stats::default())?;
        }
        let p = self.shard_path();
        self.idx += 1;
        let mut o = self.opts.clone();
        o.append = false;
        self.cur = Some(create_sink(&p, self.format, &o)?);
        if !self.buf.is_empty() {
            let lines = std::mem::take(&mut self.buf);
            if let Some(s) = self.cur.as_mut() {
                s.write_lines(&lines)?;
            }
        }
        Ok(())
    }
}

impl Sink for ShardSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        for l in lines {
            self.buf.push(l.clone());
            if self.buf.len() >= self.chunk {
                self.roll()?;
            }
        }
        Ok(())
    }
    fn finish(&mut self, stats: &Stats) -> Result<()> {
        if self.cur.is_none() || !self.buf.is_empty() {
            self.roll()?;
        }
        if let Some(mut s) = self.cur.take() {
            s.finish(stats)?;
        }
        Ok(())
    }
}

pub fn create_sink(path: &Path, format: OutputFormat, opts: &SinkOptions) -> Result<Box<dyn Sink>> {
    let append = opts.append && format.supports_append();
    let sink: Box<dyn Sink> = match format {
        OutputFormat::Txt => Box::new(TxtSink::new(path, append)?),
        OutputFormat::Csv => Box::new(CsvSink::new(path, append)?),
        OutputFormat::Json => Box::new(JsonSink::new(path, append)?),
        OutputFormat::Jsonl => Box::new(JsonlSink::new(path, append)?),
        OutputFormat::Sqlite => Box::new(SqliteSink::new(path, append, &opts.sqlite_table)?),
        OutputFormat::Html => Box::new(HtmlSink::new(path, &opts.run_label)?),
    };
    Ok(sink)
}

pub fn create_sink_with_shards(
    path: &Path,
    format: OutputFormat,
    opts: &SinkOptions,
    chunk_lines: Option<usize>,
) -> Result<Box<dyn Sink>> {
    match chunk_lines {
        Some(n) if n > 0 => Ok(Box::new(ShardSink::new(path, format, opts.clone(), n))),
        _ => create_sink(path, format, opts),
    }
}

pub fn read_all_lines_for_resume(path: &Path, mut cb: impl FnMut(&str)) -> Result<u64> {
    let mut f = File::open(path)?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    let text = String::from_utf8_lossy(&buf);
    let mut n = 0u64;
    for line in text.split('\n') {
        let l = line.trim_end_matches('\r');
        if l.is_empty() {
            continue;
        }
        cb(l);
        n += 1;
    }
    Ok(n)
}
@@@ END FILE @@@


@@@ FILE: crates/cf-store/Cargo.toml @@@
[package]
name = "cf-store"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
cf-core = { path = "../cf-core" }
rusqlite.workspace = true
serde.workspace = true
serde_json.workspace = true
chrono.workspace = true
tracing.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-store/src/lib.rs @@@
use cf_core::error::{CfError, Result};
use cf_core::metrics::Stats;
use cf_core::util::now_iso;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const SCHEMA_VERSION: i64 = 1;

pub struct Store {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRow {
    pub id: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub label: String,
    pub status: String,
    pub input_lines: i64,
    pub output_lines: i64,
    pub elapsed_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredRow {
    pub id: i64,
    pub run_id: i64,
    pub login: String,
    pub password: String,
    pub provider: String,
    pub strength: i64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InboxItem {
    pub id: i64,
    pub chat_id: i64,
    pub message_id: i64,
    pub file_id: String,
    pub file_name: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub local_path: String,
    pub status: String,
    pub attempts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRow {
    pub id: i64,
    pub at: String,
    pub label: String,
    pub input_lines: i64,
    pub output_lines: i64,
    pub elapsed_ms: i64,
}

impl Store {
    pub fn open(path: &Path) -> Result<Arc<Store>> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path).map_err(|e| CfError::Store(format!("open {}: {e}", path.display())))?;
        let _: String = conn
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
            .unwrap_or_default();
        conn.execute_batch(
            "PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=8000; PRAGMA foreign_keys=ON;",
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Self::migrate(&conn)?;
        Ok(Arc::new(Store { conn: Mutex::new(conn) }))
    }

    pub fn open_in_memory() -> Result<Arc<Store>> {
        let conn = Connection::open_in_memory().map_err(|e| CfError::Store(e.to_string()))?;
        Self::migrate(&conn)?;
        Ok(Arc::new(Store { conn: Mutex::new(conn) }))
    }

    fn migrate(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                started_at TEXT NOT NULL,
                finished_at TEXT,
                label TEXT NOT NULL,
                status TEXT NOT NULL,
                input_lines INTEGER NOT NULL DEFAULT 0,
                output_lines INTEGER NOT NULL DEFAULT 0,
                elapsed_ms INTEGER NOT NULL DEFAULT 0,
                meta_json TEXT NOT NULL DEFAULT '{}'
             );
             CREATE TABLE IF NOT EXISTS credentials (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                run_id INTEGER NOT NULL,
                login TEXT NOT NULL,
                password TEXT NOT NULL,
                provider TEXT NOT NULL,
                strength INTEGER NOT NULL,
                source TEXT NOT NULL DEFAULT ''
             );
             CREATE INDEX IF NOT EXISTS idx_credentials_login ON credentials(login);
             CREATE INDEX IF NOT EXISTS idx_credentials_run ON credentials(run_id);
             CREATE TABLE IF NOT EXISTS dedupe_keys (
                run_id INTEGER NOT NULL,
                key TEXT NOT NULL,
                PRIMARY KEY (run_id, key)
             );
             CREATE TABLE IF NOT EXISTS telegram_inbox (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                chat_id INTEGER NOT NULL,
                message_id INTEGER NOT NULL,
                file_id TEXT NOT NULL,
                file_name TEXT NOT NULL,
                sha256 TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                local_path TEXT NOT NULL,
                received_at TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                attempts INTEGER NOT NULL DEFAULT 0,
                error TEXT,
                run_id INTEGER,
                UNIQUE (chat_id, message_id)
             );
             CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                at TEXT NOT NULL,
                label TEXT NOT NULL,
                input_lines INTEGER NOT NULL,
                output_lines INTEGER NOT NULL,
                elapsed_ms INTEGER NOT NULL,
                meta_json TEXT NOT NULL DEFAULT '{}'
             );",
        )
        .map_err(|e| CfError::Store(format!("migrate: {e}")))?;
        let cur: i64 = conn
            .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_version", [], |r| r.get(0))
            .unwrap_or(0);
        if cur < SCHEMA_VERSION {
            conn.execute("DELETE FROM schema_version", []).map_err(|e| CfError::Store(e.to_string()))?;
            conn.execute("INSERT INTO schema_version (version) VALUES (?1)", params![SCHEMA_VERSION])
                .map_err(|e| CfError::Store(e.to_string()))?;
        }
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        match self.conn.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        }
    }

    pub fn begin_run(&self, label: &str, meta_json: &str) -> Result<i64> {
        let c = self.lock();
        c.execute(
            "INSERT INTO runs (started_at, label, status, meta_json) VALUES (?1, ?2, 'running', ?3)",
            params![now_iso(), label, meta_json],
        )
        .map_err(|e| CfError::Store(format!("begin_run: {e}")))?;
        Ok(c.last_insert_rowid())
    }

    pub fn finish_run(&self, run_id: i64, status: &str, stats: &Stats) -> Result<()> {
        let c = self.lock();
        c.execute(
            "UPDATE runs SET finished_at=?1, status=?2, input_lines=?3, output_lines=?4, elapsed_ms=?5 WHERE id=?6",
            params![
                now_iso(),
                status,
                stats.total_input as i64,
                stats.output_lines as i64,
                stats.elapsed_ms as i64,
                run_id
            ],
        )
        .map_err(|e| CfError::Store(format!("finish_run: {e}")))?;
        Ok(())
    }

    pub fn insert_credentials(&self, run_id: i64, rows: &[(String, String, i64, String)]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let mut c = self.lock();
        let tx = c.transaction().map_err(|e| CfError::Store(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare("INSERT INTO credentials (run_id, login, password, provider, strength, source) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
                .map_err(|e| CfError::Store(e.to_string()))?;
            for (login, password, strength, provider) in rows {
                stmt.execute(params![run_id, login, password, provider, strength, ""])
                    .map_err(|e| CfError::Store(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn dedupe_insert(&self, run_id: i64, keys: &[String]) -> Result<()> {
        if keys.is_empty() {
            return Ok(());
        }
        let mut c = self.lock();
        let tx = c.transaction().map_err(|e| CfError::Store(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare("INSERT OR IGNORE INTO dedupe_keys (run_id, key) VALUES (?1, ?2)")
                .map_err(|e| CfError::Store(e.to_string()))?;
            for k in keys {
                stmt.execute(params![run_id, k]).map_err(|e| CfError::Store(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn dedupe_contains(&self, run_id: i64, key: &str) -> Result<bool> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT 1 FROM dedupe_keys WHERE run_id=?1 AND key=?2 LIMIT 1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut rows = stmt.query(params![run_id, key]).map_err(|e| CfError::Store(e.to_string()))?;
        Ok(rows.next().map_err(|e| CfError::Store(e.to_string()))?.is_some())
    }

    pub fn record_history(&self, label: &str, stats: &Stats, meta_json: &str, limit: usize) -> Result<()> {
        let c = self.lock();
        c.execute(
            "INSERT INTO history (at, label, input_lines, output_lines, elapsed_ms, meta_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                now_iso(),
                label,
                stats.total_input as i64,
                stats.output_lines as i64,
                stats.elapsed_ms as i64,
                meta_json
            ],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        let limit = limit.max(1) as i64;
        c.execute(
            "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
            params![limit],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn history(&self, limit: usize) -> Result<Vec<HistoryRow>> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT id, at, label, input_lines, output_lines, elapsed_ms FROM history ORDER BY id DESC LIMIT ?1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                Ok(HistoryRow {
                    id: r.get(0)?,
                    at: r.get(1)?,
                    label: r.get(2)?,
                    input_lines: r.get(3)?,
                    output_lines: r.get(4)?,
                    elapsed_ms: r.get(5)?,
                })
            })
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn runs(&self, limit: usize) -> Result<Vec<RunRow>> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT id, started_at, finished_at, label, status, input_lines, output_lines, elapsed_ms FROM runs ORDER BY id DESC LIMIT ?1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                Ok(RunRow {
                    id: r.get(0)?,
                    started_at: r.get(1)?,
                    finished_at: r.get(2)?,
                    label: r.get(3)?,
                    status: r.get(4)?,
                    input_lines: r.get(5)?,
                    output_lines: r.get(6)?,
                    elapsed_ms: r.get(7)?,
                })
            })
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn query_credentials(&self, limit: usize, offset: usize, needle: Option<&str>) -> Result<Vec<CredRow>> {
        let c = self.lock();
        let mut out = Vec::new();
        match needle {
            Some(q) if !q.is_empty() => {
                let pat = format!("%{}%", q.replace('%', "").replace('_', ""));
                let mut stmt = c
                    .prepare("SELECT id, run_id, login, password, provider, strength, source FROM credentials WHERE login LIKE ?1 OR password LIKE ?1 ORDER BY id DESC LIMIT ?2 OFFSET ?3")
                    .map_err(|e| CfError::Store(e.to_string()))?;
                let rows = stmt
                    .query_map(params![pat, limit.max(1) as i64, offset as i64], |r| {
                        Ok(CredRow {
                            id: r.get(0)?,
                            run_id: r.get(1)?,
                            login: r.get(2)?,
                            password: r.get(3)?,
                            provider: r.get(4)?,
                            strength: r.get(5)?,
                            source: r.get(6)?,
                        })
                    })
                    .map_err(|e| CfError::Store(e.to_string()))?;
                for r in rows {
                    out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
                }
            }
            _ => {
                let mut stmt = c
                    .prepare("SELECT id, run_id, login, password, provider, strength, source FROM credentials ORDER BY id DESC LIMIT ?1 OFFSET ?2")
                    .map_err(|e| CfError::Store(e.to_string()))?;
                let rows = stmt
                    .query_map(params![limit.max(1) as i64, offset as i64], |r| {
                        Ok(CredRow {
                            id: r.get(0)?,
                            run_id: r.get(1)?,
                            login: r.get(2)?,
                            password: r.get(3)?,
                            provider: r.get(4)?,
                            strength: r.get(5)?,
                            source: r.get(6)?,
                        })
                    })
                    .map_err(|e| CfError::Store(e.to_string()))?;
                for r in rows {
                    out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
                }
            }
        }
        Ok(out)
    }

    pub fn total_credentials(&self) -> Result<i64> {
        let c = self.lock();
        c.query_row("SELECT COUNT(*) FROM credentials", [], |r| r.get(0))
            .map_err(|e| CfError::Store(e.to_string()))
    }

    pub fn total_runs(&self) -> Result<i64> {
        let c = self.lock();
        c.query_row("SELECT COUNT(*) FROM runs", [], |r| r.get(0))
            .map_err(|e| CfError::Store(e.to_string()))
    }

    // ── Telegram inbox ───────────────────────────────────────────────
    pub fn inbox_upsert(
        &self,
        chat_id: i64,
        message_id: i64,
        file_id: &str,
        file_name: &str,
        sha256: &str,
        size_bytes: i64,
        local_path: &str,
    ) -> Result<(i64, bool)> {
        let c = self.lock();
        let existed: Option<i64> = c
            .query_row(
                "SELECT id FROM telegram_inbox WHERE chat_id=?1 AND message_id=?2",
                params![chat_id, message_id],
                |r| r.get(0),
            )
            .ok();
        if let Some(id) = existed {
            return Ok((id, false));
        }
        c.execute(
            "INSERT INTO telegram_inbox (chat_id, message_id, file_id, file_name, sha256, size_bytes, local_path, received_at, status) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending')",
            params![chat_id, message_id, file_id, file_name, sha256, size_bytes, local_path, now_iso()],
        )
        .map_err(|e| CfError::Store(format!("inbox insert: {e}")))?;
        Ok((c.last_insert_rowid(), true))
    }

    pub fn inbox_claim(&self, limit: usize) -> Result<Vec<InboxItem>> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT id, chat_id, message_id, file_id, file_name, sha256, size_bytes, local_path, status, attempts FROM telegram_inbox WHERE status IN ('pending','failed') AND attempts < 5 ORDER BY id ASC LIMIT ?1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                Ok(InboxItem {
                    id: r.get(0)?,
                    chat_id: r.get(1)?,
                    message_id: r.get(2)?,
                    file_id: r.get(3)?,
                    file_name: r.get(4)?,
                    sha256: r.get(5)?,
                    size_bytes: r.get(6)?,
                    local_path: r.get(7)?,
                    status: r.get(8)?,
                    attempts: r.get(9)?,
                })
            })
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
        }
        drop(stmt);
        for it in &out {
            c.execute("UPDATE telegram_inbox SET status='processing', attempts=attempts+1 WHERE id=?1", params![it.id])
                .map_err(|e| CfError::Store(e.to_string()))?;
        }
        Ok(out)
    }

    pub fn inbox_mark(&self, id: i64, status: &str, run_id: Option<i64>, error: Option<&str>) -> Result<()> {
        let c = self.lock();
        c.execute(
            "UPDATE telegram_inbox SET status=?1, run_id=COALESCE(?2, run_id), error=?3 WHERE id=?4",
            params![status, run_id, error, id],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn inbox_counts(&self) -> Result<(i64, i64, i64)> {
        let c = self.lock();
        let pending: i64 = c
            .query_row("SELECT COUNT(*) FROM telegram_inbox WHERE status IN ('pending','processing')", [], |r| r.get(0))
            .unwrap_or(0);
        let done: i64 = c
            .query_row("SELECT COUNT(*) FROM telegram_inbox WHERE status IN ('done','duplicate')", [], |r| r.get(0))
            .unwrap_or(0);
        let failed: i64 = c
            .query_row("SELECT COUNT(*) FROM telegram_inbox WHERE status='failed'", [], |r| r.get(0))
            .unwrap_or(0);
        Ok((pending, done, failed))
    }

    pub fn inbox_seen_sha256(&self, sha256: &str) -> Result<bool> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT 1 FROM telegram_inbox WHERE sha256=?1 AND status='done' LIMIT 1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut rows = stmt.query(params![sha256]).map_err(|e| CfError::Store(e.to_string()))?;
        Ok(rows.next().map_err(|e| CfError::Store(e.to_string()))?.is_some())
    }

    // ── kv ───────────────────────────────────────────────────────────
    pub fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        let c = self.lock();
        c.execute(
            "INSERT INTO kv (k, v) VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v",
            params![key, value],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn kv_get(&self, key: &str) -> Result<Option<String>> {
        let c = self.lock();
        let r: std::result::Result<String, rusqlite::Error> =
            c.query_row("SELECT v FROM kv WHERE k=?1", params![key], |r| r.get(0));
        Ok(r.ok())
    }
}
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/Cargo.toml @@@
[package]
name = "cf-pipeline"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
cf-core = { path = "../cf-core" }
cf-parse = { path = "../cf-parse" }
cf-archive = { path = "../cf-archive" }
cf-sink = { path = "../cf-sink" }
cf-store = { path = "../cf-store" }
crossbeam-channel.workspace = true
walkdir.workspace = true
globset.workspace = true
memmap2.workspace = true
tempfile.workspace = true
serde.workspace = true
serde_json.workspace = true
sha2.workspace = true
tracing.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/lib.rs @@@
pub mod dedupe;
pub mod emitter;
pub mod orchestrator;
pub mod reader;
pub mod report;
pub mod runner;
pub mod sorter;
pub mod source;
pub mod watch;

pub use orchestrator::{Pipeline, ProgressSnapshot, RunReport, RunRequest};
pub use runner::{run_once, ProgressFn};
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/dedupe.rs @@@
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
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/reader.rs @@@
use cf_core::{CfError, Result};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

pub fn decode_utf16(data: &[u8]) -> String {
    let (le, body) = if data.starts_with(&[0xFF, 0xFE]) {
        (true, &data[2..])
    } else if data.starts_with(&[0xFE, 0xFF]) {
        (false, &data[2..])
    } else {
        (true, data)
    };
    let mut units = Vec::with_capacity(body.len() / 2);
    let mut i = 0usize;
    while i + 1 < body.len() {
        let u = if le {
            u16::from_le_bytes([body[i], body[i + 1]])
        } else {
            u16::from_be_bytes([body[i], body[i + 1]])
        };
        units.push(u);
        i += 2;
    }
    String::from_utf16_lossy(&units)
}

fn is_utf16_bom(head: &[u8]) -> bool {
    head.len() >= 2 && ((head[0] == 0xFF && head[1] == 0xFE) || (head[0] == 0xFE && head[1] == 0xFF))
}

/// Streams every line of a text file through `cb` (UTF-8/16/ANSI, mmap for <= 2 GiB).
pub fn for_each_line<F: FnMut(&str)>(path: &Path, mut cb: F) -> Result<u64> {
    let size = std::fs::metadata(path)?.len();
    if size == 0 {
        return Ok(0);
    }
    let mut f = File::open(path)?;
    let mut head = [0u8; 3];
    let n = f.read(&mut head)?;
    if is_utf16_bom(&head[..n]) {
        drop(f);
        let data = std::fs::read(path)?;
        let text = decode_utf16(&data);
        let mut count = 0u64;
        for line in text.split('\n') {
            let l = line.trim_end_matches('\r');
            cb(l);
            count += 1;
        }
        return Ok(count);
    }
    drop(f);
    if size <= 2 * 1024 * 1024 * 1024 {
        let file = File::open(path)?;
        if let Ok(map) = unsafe { memmap2::Mmap::map(&file) } {
            let data: &[u8] = &map;
            let len = data.len();
            let mut start = 0usize;
            let mut count = 0u64;
            let mut i = 0usize;
            while i < len {
                if data[i] == b'\n' {
                    let mut end = i;
                    if end > start && data[end - 1] == b'\r' {
                        end -= 1;
                    }
                    let line = String::from_utf8_lossy(&data[start..end]);
                    cb(line.as_ref());
                    count += 1;
                    start = i + 1;
                }
                i += 1;
            }
            if start < len {
                let mut end = len;
                if end > start && data[end - 1] == b'\r' {
                    end -= 1;
                }
                let line = String::from_utf8_lossy(&data[start..end]);
                cb(line.as_ref());
                count += 1;
            }
            return Ok(count);
        }
    }
    let mut reader = BufReader::with_capacity(1 << 20, File::open(path)?);
    let mut buf: Vec<u8> = Vec::with_capacity(4096);
    let mut count = 0u64;
    loop {
        buf.clear();
        let read = reader.read_until(b'\n', &mut buf)?;
        if read == 0 {
            break;
        }
        while matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
            buf.pop();
        }
        let line = String::from_utf8_lossy(&buf);
        cb(line.as_ref());
        count += 1;
    }
    Ok(count)
}

pub fn collect_head(path: &Path, max_lines: usize) -> Result<Vec<String>> {
    let mut f = File::open(path)?;
    let mut head = [0u8; 3];
    let n = f.read(&mut head)?;
    if is_utf16_bom(&head[..n]) {
        let data = std::fs::read(path)?;
        let text = decode_utf16(&data);
        return Ok(text.lines().take(max_lines).map(|s| s.to_string()).collect());
    }
    drop(f);
    let mut out = Vec::new();
    let mut reader = BufReader::new(File::open(path)?);
    let mut line = String::new();
    while out.len() < max_lines {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        out.push(line.trim_end_matches(['\n', '\r']).to_string());
    }
    if out.is_empty() {
        return Err(CfError::Parse("empty file".into()));
    }
    Ok(out)
}
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/sorter.rs @@@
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
    tmp_dir: PathBuf,
    buf: Vec<String>,
    runs: Vec<PathBuf>,
    counter: usize,
    pub pushed: u64,
}

impl ExternalSorter {
    pub fn new(mode: SortMode, seed: u64, chunk_lines: usize, tmp_dir: &Path) -> Result<Self> {
        create_dir_all(tmp_dir)?;
        Ok(Self {
            mode,
            seed,
            chunk_lines: chunk_lines.max(1024),
            tmp_dir: tmp_dir.to_path_buf(),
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
        let path = self.tmp_dir.join(format!("sort-run-{:06}.txt", self.counter));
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
        Ok(SortedMerge::Runs { heap, readers, mode: self.mode, seed: self.seed, seq: 0 })
    }
}

struct HeapItem {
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
    },
}

impl Iterator for SortedMerge {
    type Item = Result<String>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            SortedMerge::Memory { iter } => iter.next().map(Ok),
            SortedMerge::Runs { heap, readers, mode, seed, seq } => {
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
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/source.rs @@@
use cf_core::config::ArchiveOptions;
use cf_core::{CfError, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: PathBuf,
    pub display: String,
    pub size: u64,
}

fn build_globs(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        let g = Glob::new(p).map_err(|e| CfError::Config(format!("bad glob '{p}': {e}")))?;
        b.add(g);
    }
    Ok(Some(b.build().map_err(|e| CfError::Config(e.to_string()))?))
}

fn has_wildcard(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[')
}

fn glob_root(pattern: &str) -> PathBuf {
    let mut p = PathBuf::new();
    for comp in Path::new(pattern).components() {
        let s = comp.as_os_str().to_string_lossy();
        if has_wildcard(&s) {
            break;
        }
        p.push(comp.as_os_str());
    }
    if p.as_os_str().is_empty() {
        PathBuf::from(".")
    } else if p.is_file() {
        p.parent().map(|x| x.to_path_buf()).unwrap_or_else(|| PathBuf::from("."))
    } else {
        p
    }
}

pub fn resolve_sources(inputs: &[String], cfg: &ArchiveOptions) -> Result<Vec<SourceFile>> {
    let include = build_globs(&cfg.include_globs)?;
    let exclude = build_globs(&cfg.exclude_globs)?;
    let mut out: Vec<SourceFile> = Vec::new();
    let mut seen: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();

    let mut push_file = |p: &Path, out: &mut Vec<SourceFile>| {
        let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if !seen.insert(canon.clone()) {
            return;
        }
        let rel = canon.to_string_lossy().to_string();
        let name = canon.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if let Some(ex) = &exclude {
            if ex.is_match(&rel) || ex.is_match(&name) {
                return;
            }
        }
        if let Some(inc) = &include {
            if !(inc.is_match(&rel) || inc.is_match(&name)) {
                return;
            }
        }
        let size = std::fs::metadata(&canon).map(|m| m.len()).unwrap_or(0);
        out.push(SourceFile { path: canon, display: rel, size });
    };

    for raw in inputs {
        if raw == "-" {
            return Err(CfError::Config("stdin '-' must be spooled to a temp file by the caller".into()));
        }
        if has_wildcard(raw) {
            let glob = Glob::new(raw).map_err(|e| CfError::Config(format!("bad glob '{raw}': {e}")))?;
            let root = glob_root(raw);
            let matcher = glob.compile_matcher();
            for e in WalkDir::new(&root).follow_links(false).into_iter().filter_map(|e| e.ok()) {
                if !e.file_type().is_file() {
                    continue;
                }
                if matcher.is_match(e.path()) {
                    push_file(e.path(), &mut out);
                }
            }
            continue;
        }
        let p = Path::new(raw);
        if p.is_dir() {
            for e in WalkDir::new(p).follow_links(false).into_iter().filter_map(|e| e.ok()) {
                if e.file_type().is_file() {
                    push_file(e.path(), &mut out);
                }
            }
        } else if p.is_file() {
            push_file(p, &mut out);
        } else {
            return Err(CfError::Config(format!("input not found: {raw}")));
        }
    }
    out.sort_by(|a, b| a.display.cmp(&b.display));
    Ok(out)
}
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/emitter.rs @@@
use crate::dedupe::Deduper;
use crate::sorter::ExternalSorter;
use cf_core::config::PipelineOptions;
use cf_core::metrics::Stats;
use cf_core::model::{provider_of, split_entry};
use cf_core::util::SplitMix64;
use cf_core::{CfError, Result};
use cf_sink::Sink;
use cf_store::Store;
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
        if let Some(d) = self.deduper.as_mut() {
            let key = cf_parse::dedupe_key(self.opts.dedupe_mode, &entry);
            if d.check_add(&key) {
                self.stats.duplicates_removed += 1;
                return Ok(());
            }
        }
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
                if let Some(lim) = limit {
                    if written >= lim {
                        break;
                    }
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
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/orchestrator.rs @@@
use crate::dedupe::Deduper;
use crate::emitter::{Emitter, SinkFactory};
use crate::reader;
use crate::sorter::ExternalSorter;
use crate::source;
use cf_archive::Expander;
use cf_core::checkpoint::Checkpoint;
use cf_core::config::Config;
use cf_core::metrics::Stats;
use cf_core::model::{OutputFormat, SortMode};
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
        Self { cfg, store, progress, cancel: Arc::new(AtomicBool::new(false)) }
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
        cancel.store(false, Ordering::SeqCst);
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
        let mut deduper = Deduper::build(&opts, self.store.clone(), run_id);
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
            Some(ExternalSorter::new(
                opts.sort,
                opts.seed,
                opts.sort_chunk_lines,
                &tmp_root.join(format!("cf-sort-{}", std::process::id())),
            )?)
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
        let sink_handle = std::thread::Builder::new()
            .name("cf-sink".to_string())
            .spawn(move || -> Result<Stats> {
                let mut em = Emitter::new(opts, deduper, sorter, sink_factory, store_for_sink, run_id, cancel_sink.clone());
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
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/report.rs @@@
use cf_core::metrics::Stats;
use cf_core::util::human_bytes;
use cf_core::{CfError, Result};
use std::fmt::Write as _;
use std::path::Path;

fn bar(n: u64, total: u64, width: usize) -> String {
    if total == 0 || n == 0 {
        return String::new();
    }
    let filled = ((n as f64 / total as f64) * width as f64).round() as usize;
    "#".repeat(filled.min(width))
}

pub fn render_text_report(stats: &Stats, label: &str) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "COMBO-FORGE REPORT");
    let _ = writeln!(s, "============================================================");
    let _ = writeln!(s, "{:<30}: {}", "Label", label);
    let _ = writeln!(s, "{:<30}: {}", "Input files", stats.input_files);
    let _ = writeln!(s, "{:<30}: {}", "Processed files", stats.processed_files);
    let _ = writeln!(s, "{:<30}: {}", "Failed files", stats.failed_files);
    let _ = writeln!(s, "{:<30}: {}", "Input bytes", human_bytes(stats.input_bytes));
    let _ = writeln!(s, "{:<30}: {}", "Archives expanded", stats.archives_expanded);
    let _ = writeln!(s, "{:<30}: {}", "Archive entries", stats.archive_entries);
    let _ = writeln!(s, "{:<30}: {}", "Archive bytes", human_bytes(stats.archive_bytes));
    let _ = writeln!(s, "{:<30}: {}", "Binary skipped", stats.binary_skipped);
    let _ = writeln!(s, "{:<30}: {}", "Input lines", stats.total_input);
    let _ = writeln!(s, "{:<30}: {}", "Clean combos", stats.cleaned_combos);
    let _ = writeln!(s, "{:<30}: {}", "URLs stripped", stats.urls_stripped);
    let _ = writeln!(s, "{:<30}: {}", "Email variants", stats.variants_generated);
    let _ = writeln!(s, "{:<30}: {}", "Dropped (domain)", stats.dropped_domain);
    let _ = writeln!(s, "{:<30}: {}", "Dropped (allowlist)", stats.dropped_allow);
    let _ = writeln!(s, "{:<30}: {}", "Dropped (source)", stats.dropped_source);
    let _ = writeln!(s, "{:<30}: {}", "Dropped (noise)", stats.dropped_noise);
    let _ = writeln!(s, "{:<30}: {}", "Dropped (regex)", stats.dropped_regex);
    let _ = writeln!(s, "{:<30}: {}", "Dropped (password policy)", stats.dropped_pw_policy);
    let _ = writeln!(s, "{:<30}: {}", "Dropped (strength)", stats.dropped_strength);
    let _ = writeln!(s, "{:<30}: {}", "Dropped (length)", stats.dropped_length);
    let _ = writeln!(s, "{:<30}: {}", "Invalid / junk", stats.dropped_invalid);
    let _ = writeln!(s, "{:<30}: {}", "Duplicates removed", stats.duplicates_removed);
    let _ = writeln!(s, "{:<30}: {}", "Output lines", stats.output_lines);
    let _ = writeln!(s, "{:<30}: {} ({})", "Output bytes", stats.output_bytes, human_bytes(stats.output_bytes));
    let _ = writeln!(s, "{:<30}: {}/100", "Avg password strength", stats.avg_strength());
    let _ = writeln!(s, "{:<30}: {} ms", "Elapsed", stats.elapsed_ms);
    let total: u64 = stats.strength_counts.iter().sum();
    if total > 0 {
        let _ = writeln!(s, "\nPASSWORD STRENGTH DISTRIBUTION");
        let _ = writeln!(s, "------------------------------------------------------------");
        for (i, name) in cf_parse::strength::STRENGTH_ORDER.iter().enumerate() {
            let n = stats.strength_counts[i];
            let _ = writeln!(s, "{:<6} {:>12}  {}", name, n, bar(n, total, 28));
        }
    }
    let prov = stats.top_providers(15);
    if !prov.is_empty() {
        let _ = writeln!(s, "\nTOP EMAIL PROVIDERS");
        let _ = writeln!(s, "------------------------------------------------------------");
        for (name, cnt) in &prov {
            let _ = writeln!(s, "{:<26} {:>12}", name, cnt);
        }
    }
    let src = stats.top_sources(15);
    if !src.is_empty() {
        let _ = writeln!(s, "\nTOP SOURCE HOSTS");
        let _ = writeln!(s, "------------------------------------------------------------");
        for (name, cnt) in &src {
            let _ = writeln!(s, "{:<30} {:>12}", name, cnt);
        }
    }
    if !stats.errors.is_empty() {
        let _ = writeln!(s, "\nERRORS (first {}):", stats.errors.len());
        for e in &stats.errors {
            let _ = writeln!(s, "  - {e}");
        }
    }
    s
}

pub fn write_html_report(path: &Path, stats: &Stats, label: &str) -> Result<()> {
    let rows = [
        ("Input files", stats.input_files.to_string()),
        ("Input lines", stats.total_input.to_string()),
        ("Output lines", stats.output_lines.to_string()),
        ("Archives expanded", stats.archives_expanded.to_string()),
        ("Duplicates removed", stats.duplicates_removed.to_string()),
        ("Avg strength", format!("{}/100", stats.avg_strength())),
        ("Elapsed", format!("{} ms", stats.elapsed_ms)),
    ];
    let mut table = String::new();
    for (k, v) in rows {
        let _ = write!(table, "<tr><th>{k}</th><td>{v}</td></tr>");
    }
    let total: u64 = stats.strength_counts.iter().sum::<u64>().max(1);
    let mut bars = String::new();
    for (i, name) in cf_parse::strength::STRENGTH_ORDER.iter().enumerate() {
        let n = stats.strength_counts[i];
        let pct = (n as f64 / total as f64 * 100.0) as u32;
        let _ = write!(bars, "<div class='bar'><span>{name}</span><i style='width:{pct}%'></i><b>{n}</b></div>");
    }
    let doc = format!(
        "<!doctype html><html><head><meta charset='utf-8'><title>combo-forge — {label}</title>\
<style>body{{font:14px/1.5 system-ui,sans-serif;background:#14161c;color:#e6e6e6;margin:28px}}\
table{{border-collapse:collapse}} th{{text-align:left;color:#9aa4b2;font-weight:400;padding:4px 18px 4px 0}}\
.bar{{display:flex;align-items:center;gap:10px;margin:3px 0}} .bar span{{width:56px;color:#9aa4b2}}\
.bar i{{display:block;height:10px;background:#f2453d;border-radius:5px}}</style></head><body>\
<h1>combo-forge report — {label}</h1><table>{table}</table><h2>Password strength</h2>{bars}</body></html>"
    );
    cf_core::util::atomic_write(path, doc.as_bytes()).map_err(|e| CfError::Sink(e.to_string()))
}
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/runner.rs @@@
use crate::orchestrator::{Pipeline, ProgressFn, RunReport, RunRequest};
use cf_core::config::Config;
use cf_core::Result;
use cf_store::Store;
use std::sync::Arc;

pub fn run_once(
    cfg: Arc<Config>,
    store: Option<Arc<Store>>,
    req: RunRequest,
    progress: Option<ProgressFn>,
) -> Result<RunReport> {
    let pipeline = Pipeline::new(cfg, store, progress);
    pipeline.execute(req)
}
@@@ END FILE @@@


@@@ FILE: crates/cf-pipeline/src/watch.rs @@@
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
                        "[{}] {} -> {} ({:,} lines in {:.2}s)",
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
@@@ END FILE @@@


@@@ FILE: crates/cf-telegram/Cargo.toml @@@
[package]
name = "cf-telegram"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
cf-core = { path = "../cf-core" }
cf-pipeline = { path = "../cf-pipeline" }
cf-store = { path = "../cf-store" }
teloxide.workspace = true
tokio.workspace = true
tracing.workspace = true
sha2.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-telegram/src/lib.rs @@@
use cf_core::config::{Config, TgMode};
use cf_core::model::OutputFormat;
use cf_core::util::{now_iso, sanitize_filename, sha256_file, stamp_compact};
use cf_core::{CfError, Result};
use cf_pipeline::runner::run_once;
use cf_pipeline::RunRequest;
use cf_store::Store;
use std::path::PathBuf;
use std::sync::Arc;
use teloxide::prelude::*;
use teloxide::types::ChatId;
use tokio::sync::Mutex as AsyncMutex;

pub struct BotState {
    pub cfg: Arc<Config>,
    pub store: Arc<Store>,
    pub run_lock: AsyncMutex<()>,
    pub spool: PathBuf,
    pub out_dir: PathBuf,
}

fn effective_interval(state: &BotState) -> u64 {
    state
        .store
        .kv_get("tg.interval_secs")
        .ok()
        .flatten()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(state.cfg.telegram.interval_secs)
        .max(5)
}

fn effective_mode(state: &BotState) -> TgMode {
    state
        .store
        .kv_get("tg.mode")
        .ok()
        .flatten()
        .map(|v| TgMode::parse(&v))
        .unwrap_or(state.cfg.telegram.mode)
}

pub async fn run_bot(cfg: Arc<Config>) -> Result<()> {
    let token = cfg
        .telegram
        .token
        .clone()
        .ok_or_else(|| CfError::Telegram("telegram token missing (config telegram.token / COMBO_FORGE_TG_TOKEN)".into()))?;
    let store = Store::open(&cfg.store.path)?;
    let spool = cfg.telegram.spool_dir.clone();
    std::fs::create_dir_all(&spool).map_err(CfError::Io)?;
    let out_dir = spool.join("processed");
    std::fs::create_dir_all(&out_dir).map_err(CfError::Io)?;

    let bot = Bot::new(token.clone());
    match bot.get_me().await {
        Ok(me) => tracing::info!("telegram bot connected: @{}", me.username()),
        Err(e) => return Err(CfError::Telegram(format!("get_me failed: {e}"))),
    }

    let state = Arc::new(BotState {
        cfg: cfg.clone(),
        store: store.clone(),
        run_lock: AsyncMutex::new(()),
        spool: spool.clone(),
        out_dir: out_dir.clone(),
    });

    let worker_state = state.clone();
    let worker_token = token.clone();
    let worker = tokio::spawn(async move {
        inbox_worker_loop(worker_state, worker_token).await;
    });

    let handler = Update::filter_message().endpoint(on_message);
    Dispatcher::builder(bot, handler)
        .dependencies(teloxide::dptree::deps![state])
        .enable_ctrlc_handler()
        .build()
        .dispatch()
        .await;
    worker.abort();
    Ok(())
}

async fn on_message(bot: Bot, msg: Message, state: Arc<BotState>) -> ResponseResult<()> {
    let chat_id = msg.chat.id.0;
    if !state.cfg.telegram.allowed_chat_ids.is_empty() && !state.cfg.telegram.allowed_chat_ids.contains(&chat_id) {
        let _ = bot
            .send_message(msg.chat.id, format!("chat {chat_id} is not authorised for this combo-forge bot"))
            .await;
        return Ok(());
    }

    if let Some(doc) = msg.document() {
        let file_id = doc.file.id.clone().to_string();
        let name = doc
            .file_name
            .clone()
            .unwrap_or_else(|| format!("telegram_msg{}.bin", msg.id.0));
        let safe = sanitize_filename(&name);
        let local = state
            .spool
            .join(format!("{}_{}_{}", chat_id, msg.id.0, safe));
        match download_document(&bot, &file_id, &local).await {
            Ok(size) => {
                if size > state.cfg.telegram.max_file_bytes {
                    let _ = std::fs::remove_file(&local);
                    let _ = bot.send_message(msg.chat.id, format!("file too big: {size} bytes")).await;
                    return Ok(());
                }
                let sha = tokio::task::spawn_blocking({
                    let p = local.clone();
                    move || sha256_file(&p).map(|(h, _)| h)
                })
                .await
                .unwrap_or_else(|e| Err(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())));
                let sha = match sha {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = bot.send_message(msg.chat.id, format!("hash failed: {e}")).await;
                        return Ok(());
                    }
                };
                if state.store.inbox_seen_sha256(&sha).unwrap_or(false) {
                    let _ = std::fs::remove_file(&local);
                    let _ = bot
                        .send_message(msg.chat.id, format!("duplicate ignored: {name} (sha256 {sha})"))
                        .await;
                    return Ok(());
                }
                let (inbox_id, inserted) = state
                    .store
                    .inbox_upsert(chat_id, msg.id.0, &file_id, &name, &sha, size as i64, &local.to_string_lossy())
                    .unwrap_or((0, false));
                if !inserted {
                    let _ = bot.send_message(msg.chat.id, "message already recorded").await;
                    return Ok(());
                }
                let _ = bot
                    .send_message(
                        msg.chat.id,
                        format!("queued: {name} ({size} bytes) inbox #{inbox_id} — processing…"),
                    )
                    .await;
                let mode = effective_mode(&state);
                if matches!(mode, TgMode::Live | TgMode::Both) {
                    let st = state.clone();
                    let b = bot.clone();
                    let local2 = local.clone();
                    let name2 = name.clone();
                    tokio::spawn(async move {
                        let _ = process_inbox_item(&st, &b, Some(chat_id), inbox_id, &local2, &name2).await;
                    });
                }
            }
            Err(e) => {
                tracing::error!("telegram download failed: {e}");
                let _ = bot.send_message(msg.chat.id, format!("download failed: {e}")).await;
            }
        }
        return Ok(());
    }

    if let Some(text) = msg.text() {
        let t = text.trim();
        if t.starts_with('/') {
            handle_command(&bot, &msg, t, &state).await;
            return Ok(());
        }
        if state.cfg.telegram.process_text_messages && !t.is_empty() {
            // raw credential batch sent as a plain message -> spool file
            let local = state.spool.join(format!("txt_{}_{}.txt", chat_id, msg.id.0));
            if let Err(e) = std::fs::write(&local, text.as_bytes()) {
                let _ = bot.send_message(msg.chat.id, format!("could not spool text: {e}")).await;
                return Ok(());
            }
            let sha = cf_core::util::sha256_hex(text.as_bytes());
            let size = text.len() as i64;
            let fake_id = format!("text:{}", msg.id.0);
            let (inbox_id, inserted) = state
                .store
                .inbox_upsert(chat_id, msg.id.0, &fake_id, "message.txt", &sha, size, &local.to_string_lossy())
                .unwrap_or((0, false));
            if inserted {
                let mode = effective_mode(&state);
                if matches!(mode, TgMode::Live | TgMode::Both) {
                    let st = state.clone();
                    let b = bot.clone();
                    let local2 = local.clone();
                    tokio::spawn(async move {
                        let _ = process_inbox_item(&st, &b, Some(chat_id), inbox_id, &local2, "message.txt").await;
                    });
                } else {
                    let _ = bot
                        .send_message(msg.chat.id, format!("spooled text message (inbox #{inbox_id})"))
                        .await;
                }
            }
        }
    }
    Ok(())
}

async fn download_document(bot: &Bot, file_id: &str, dest: &std::path::Path) -> std::result::Result<u64, String> {
    let file = bot
        .get_file(file_id.to_string())
        .await
        .map_err(|e| format!("get_file: {e}"))?;
    let tmp = dest.with_extension("part");
    {
        let mut f = tokio::fs::File::create(&tmp).await.map_err(|e| format!("create: {e}"))?;
        bot.download_file(&file.path, &mut f)
            .await
            .map_err(|e| format!("download: {e}"))?;
        use tokio::io::AsyncWriteExt;
        f.flush().await.map_err(|e| format!("flush: {e}"))?;
    }
    std::fs::rename(&tmp, dest).map_err(|e| format!("rename: {e}"))?;
    let size = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    Ok(size)
}

fn fmt_report(label: &str, stats: &cf_core::metrics::Stats) -> String {
    format!(
        "done: {label}\ninput lines: {}\nclean combos: {}\noutput lines: {}\nduplicates: {}\ninvalid: {}\nelapsed: {} ms",
        stats.total_input,
        stats.cleaned_combos,
        stats.output_lines,
        stats.duplicates_removed,
        stats.dropped_invalid,
        stats.elapsed_ms
    )
}

async fn process_inbox_item(
    state: &Arc<BotState>,
    bot: &Bot,
    reply_chat: Option<i64>,
    inbox_id: i64,
    local: &std::path::Path,
    name: &str,
) -> Result<()> {
    let _guard = state.run_lock.lock().await;
    let cfg = state.cfg.clone();
    let store = state.store.clone();
    let out_path = state
        .out_dir
        .join(format!("{}_{}_cleaned.txt", stamp_compact(), sanitize_filename(name)));
    let req = RunRequest {
        label: name.to_string(),
        inputs: vec![local.to_string_lossy().to_string()],
        output: Some(out_path.clone()),
        format: Some(OutputFormat::Txt),
        resume: false,
        record_store: true,
        cancelled_out: None,
    };
    let store_for_run = store.clone();
    let res = tokio::task::spawn_blocking(move || run_once(cfg, Some(store_for_run), req, None))
        .await
        .map_err(|e| CfError::Other(format!("join error: {e}")))?;
    match res {
        Ok(rep) => {
            store.inbox_mark(inbox_id, "done", rep.run_id, None).ok();
            tracing::info!("processed {} -> {:,} lines", name, rep.stats.output_lines);
            if state.cfg.telegram.reply_on_finish {
                if let Some(chat) = reply_chat {
                    let _ = bot.send_message(ChatId(chat), fmt_report(name, &rep.stats)).await;
                }
            }
            let _ = std::fs::copy(local, state.out_dir.join(format!("{}.src", sanitize_filename(name))));
            let _ = std::fs::remove_file(local);
            Ok(())
        }
        Err(e) => {
            store.inbox_mark(inbox_id, "failed", None, Some(&e.to_string())).ok();
            if state.cfg.telegram.reply_on_finish {
                if let Some(chat) = reply_chat {
                    let _ = bot.send_message(ChatId(chat), format!("failed: {name}: {e}")).await;
                }
            }
            Err(e)
        }
    }
}

async fn inbox_worker_loop(state: Arc<BotState>, token: String) {
    let bot = Bot::new(token);
    loop {
        let interval = effective_interval(&state);
        tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
        let mode = effective_mode(&state);
        if mode == TgMode::Live {
            continue;
        }
        let items = match state.store.inbox_claim(25) {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("inbox_claim: {e}");
                continue;
            }
        };
        if items.is_empty() {
            continue;
        }
        tracing::info!("interval worker: {} pending item(s)", items.len());
        for it in items {
            let path = PathBuf::from(&it.local_path);
            if !path.exists() {
                state.store.inbox_mark(it.id, "failed", None, Some("spool file missing")).ok();
                continue;
            }
            let _ = process_inbox_item(&state, &bot, Some(it.chat_id), it.id, &path, &it.file_name).await;
        }
    }
}

async fn handle_command(bot: &Bot, msg: &Message, text: &str, state: &Arc<BotState>) {
    let chat = msg.chat.id;
    let mut parts = text.split_whitespace();
    let cmd = parts.next().unwrap_or("").split('@').next().unwrap_or("").to_ascii_lowercase();
    let reply = match cmd.as_str() {
        "/start" | "/help" => "combo-forge bot\nsend files (.txt .zip .rar .7z .gz .tar …) or paste credential lines.\ncommands:\n/status — inbox + totals\n/stats — last runs\n/interval <secs> — set the polling cadence\n/mode <live|interval|both>\n/run — process pending now\n/ping".to_string(),
        "/ping" => "pong".to_string(),
        "/status" => {
            let (pending, done, failed) = state.store.inbox_counts().unwrap_or((0, 0, 0));
            let creds = state.store.total_credentials().unwrap_or(0);
            let runs = state.store.total_runs().unwrap_or(0);
            format!(
                "chat {}\nmode: {}\ninterval: {}s\ninbox: {} pending / {} done / {} failed\nstored credentials: {}\nruns: {}",
                chat.0,
                effective_mode(state).as_str(),
                effective_interval(state),
                pending,
                done,
                failed,
                creds,
                runs
            )
        }
        "/interval" => match parts.next().and_then(|v| v.parse::<u64>().ok()) {
            Some(secs) if (5..=86400).contains(&secs) => {
                match state.store.kv_set("tg.interval_secs", &secs.to_string()) {
                    Ok(_) => format!("interval set to {secs}s"),
                    Err(e) => format!("could not set interval: {e}"),
                }
            }
            _ => "usage: /interval <seconds 5..86400>".to_string(),
        },
        "/mode" => match parts.next().map(TgMode::parse) {
            Some(m) => match state.store.kv_set("tg.mode", m.as_str()) {
                Ok(_) => format!("mode set to {}", m.as_str()),
                Err(e) => format!("could not set mode: {e}"),
            },
            None => "usage: /mode live|interval|both".to_string(),
        },
        "/run" => {
            let items = state.store.inbox_claim(25).unwrap_or_default();
            let n = items.len();
            let st = state.clone();
            let b = bot.clone();
            tokio::spawn(async move {
                for it in items {
                    let p = PathBuf::from(&it.local_path);
                    if p.exists() {
                        let _ = process_inbox_item(&st, &b, Some(it.chat_id), it.id, &p, &it.file_name).await;
                    }
                }
            });
            format!("processing {n} pending item(s) now ({now_iso})")
        }
        "/stats" => {
            let runs = state.store.runs(8).unwrap_or_default();
            if runs.is_empty() {
                "no runs recorded yet".to_string()
            } else {
                let mut out = String::from("recent runs:\n");
                for r in runs {
                    out.push_str(&format!(
                        "#{} {} [{}] in={} out={} {}ms\n",
                        r.id, r.started_at, r.status, r.input_lines, r.output_lines, r.elapsed_ms
                    ));
                }
                out
            }
        }
        _ => "unknown command — try /help".to_string(),
    };
    let _ = bot.send_message(chat, reply).await;
}
@@@ END FILE @@@


@@@ FILE: crates/cf-server/Cargo.toml @@@
[package]
name = "cf-server"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
cf-core = { path = "../cf-core" }
cf-pipeline = { path = "../cf-pipeline" }
cf-store = { path = "../cf-store" }
axum.workspace = true
tokio.workspace = true
serde.workspace = true
serde_json.workspace = true
tracing.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-server/src/lib.rs @@@
use axum::extract::{Path as AxPath, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use cf_core::config::Config;
use cf_core::ports::pick_free_port;
use cf_core::{CfError, Result};
use cf_pipeline::runner::run_once;
use cf_pipeline::RunRequest;
use cf_store::Store;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub struct ServerState {
    pub cfg: Arc<Config>,
    pub store: Arc<Store>,
    pub cancel: Arc<AtomicBool>,
    pub port: u16,
}

fn check_auth(st: &ServerState, headers: &HeaderMap) -> std::result::Result<(), StatusCode> {
    match &st.cfg.server.token {
        None => Ok(()),
        Some(tok) => {
            let got = headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .map(|v| v.strip_prefix("Bearer ").unwrap_or(v).to_string());
            match got {
                Some(g) if g == *tok => Ok(()),
                _ => Err(StatusCode::UNAUTHORIZED),
            }
        }
    }
}

async fn health(State(st): State<Arc<ServerState>>) -> Json<Value> {
    Json(json!({"status": "ok", "version": cf_core::VERSION, "port": st.port}))
}

async fn api_status(State(st): State<Arc<ServerState>>, headers: HeaderMap) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let (pending, done, failed) = st.store.inbox_counts().unwrap_or((0, 0, 0));
    let creds = st.store.total_credentials().unwrap_or(0);
    let runs = st.store.total_runs().unwrap_or(0);
    let last = st.store.runs(5).unwrap_or_default();
    Ok(Json(json!({
        "pending_inbox": pending,
        "inbox_done": done,
        "inbox_failed": failed,
        "credentials": creds,
        "runs": runs,
        "last_runs": last,
    })))
}

async fn api_runs(
    State(st): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let limit = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(20);
    let runs = st.store.runs(limit).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({"runs": runs})))
}

async fn api_run_detail(
    State(st): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let runs = st.store.runs(1000).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let run = runs.into_iter().find(|r| r.id == id).ok_or(StatusCode::NOT_FOUND)?;
    let creds = st
        .store
        .query_credentials(10_000, 0, None)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let rows: Vec<Value> = creds
        .into_iter()
        .filter(|c| c.run_id == id)
        .map(|c| json!({"login": c.login, "password": c.password, "strength": c.strength}))
        .collect();
    Ok(Json(json!({"run": run, "credentials": rows})))
}

async fn api_credentials(
    State(st): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let limit = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(100);
    let offset = q.get("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
    let needle = q.get("q").map(|s| s.as_str());
    let rows = st
        .store
        .query_credentials(limit, offset, needle)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({"count": rows.len(), "credentials": rows})))
}

#[derive(Deserialize)]
struct RunBody {
    inputs: Vec<String>,
    label: Option<String>,
    output: Option<String>,
}

async fn api_run(
    State(st): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<RunBody>,
) -> std::result::Result<Json<Value>, (StatusCode, Json<Value>)> {
    check_auth(&st, &headers).map_err(|c| (c, Json(json!({"error": "unauthorized"}))))?;
    if body.inputs.is_empty() {
        return Err((StatusCode::BAD_REQUEST, Json(json!({"error": "inputs is required"}))));
    }
    st.cancel.store(false, std::sync::atomic::Ordering::SeqCst);
    let label = body.label.unwrap_or_else(|| "api-run".to_string());
    let req = RunRequest {
        label: label.clone(),
        inputs: body.inputs,
        output: body.output.map(std::path::PathBuf::from),
        format: None,
        resume: false,
        record_store: true,
        cancelled_out: None,
    };
    let cfg = st.cfg.clone();
    let store = st.store.clone();
    let joined = tokio::task::spawn_blocking(move || run_once(cfg, Some(store), req, None)).await;
    match joined {
        Ok(Ok(rep)) => Ok(Json(json!({
            "ok": true,
            "run_id": rep.run_id,
            "label": rep.label,
            "output_lines": rep.stats.output_lines,
            "input_lines": rep.stats.total_input,
            "duplicates_removed": rep.stats.duplicates_removed,
            "elapsed_ms": rep.stats.elapsed_ms,
        }))),
        Ok(Err(e)) => Err((StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e.to_string()})))),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e.to_string()})))),
    }
}

async fn api_cancel(State(st): State<Arc<ServerState>>, headers: HeaderMap) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    st.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(Json(json!({"ok": true, "cancel": true})))
}

pub async fn serve(cfg: Arc<Config>) -> Result<u16> {
    let store = Store::open(&cfg.store.path)?;
    let port = pick_free_port(cfg.server.preferred_port)?;
    let state = Arc::new(ServerState {
        cfg: cfg.clone(),
        store,
        cancel: Arc::new(AtomicBool::new(false)),
        port,
    });
    let app = Router::new()
        .route("/health", get(health))
        .route("/api/status", get(api_status))
        .route("/api/runs", get(api_runs))
        .route("/api/runs/{id}", get(api_run_detail))
        .route("/api/credentials", get(api_credentials))
        .route("/api/run", post(api_run))
        .route("/api/cancel", post(api_cancel))
        .with_state(state);
    let addr = format!("{}:{}", cfg.server.host, port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| CfError::Server(format!("bind {addr}: {e}")))?;
    let actual = listener.local_addr().map_err(|e| CfError::Server(e.to_string()))?.port();
    tracing::info!("combo-forge api listening on http://{}:{}", cfg.server.host, actual);
    axum::serve(listener, app).await.map_err(|e| CfError::Server(e.to_string()))?;
    Ok(actual)
}
@@@ END FILE @@@


@@@ FILE: crates/cf-cli/Cargo.toml @@@
[package]
name = "cf-cli"
version.workspace = true
edition.workspace = true
license.workspace = true

[[bin]]
name = "combo-forge"
path = "src/main.rs"

[dependencies]
cf-core = { path = "../cf-core" }
cf-parse = { path = "../cf-parse" }
cf-archive = { path = "../cf-archive" }
cf-sink = { path = "../cf-sink" }
cf-store = { path = "../cf-store" }
cf-pipeline = { path = "../cf-pipeline" }
cf-telegram = { path = "../cf-telegram" }
cf-server = { path = "../cf-server" }
clap.workspace = true
tokio.workspace = true
tracing.workspace = true
tracing-subscriber.workspace = true
serde_json.workspace = true
anyhow.workspace = true
@@@ END FILE @@@


@@@ FILE: crates/cf-cli/src/main.rs @@@
use cf_core::config::Config;
use cf_core::model::{DedupeBackend, DedupeMode, DuplicatePolicy, OutputFormat, SortMode};
use cf_core::ports::pick_free_port;
use cf_core::util::human_bytes;
use cf_core::Result;
use cf_pipeline::report::render_text_report;
use cf_pipeline::runner::run_once;
use cf_pipeline::{ProgressSnapshot, RunRequest};
use cf_store::Store;
use clap::{Args, Parser, Subcommand};
use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser, Debug)]
#[command(name = "combo-forge", version, about = "High-throughput combo cleaner: archives, 100GB streams, SQLite ledger, Telegram live pipeline, HTTP API")]
struct Cli {
    #[arg(long, global = true)] config: Option<PathBuf>,
    #[arg(long, global = true)] log_level: Option<String>,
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
    if inputs.is_empty() {
        if std::io::stdin().is_terminal() {
            return Err(cf_core::CfError::Config(
                "no inputs: pass files/dirs/globs or pipe data on stdin".into(),
            ));
        }
        let mut buf = Vec::new();
        std::io::stdin().read_to_end(&mut buf)?;
        let tmp_dir = cfg
            .archive
            .temp_dir
            .clone()
            .unwrap_or_else(std::env::temp_dir);
        std::fs::create_dir_all(&tmp_dir)?;
        let p = tmp_dir.join(format!("combo-forge-stdin-{}.txt", std::process::id()));
        std::fs::write(&p, &buf)?;
        inputs.push(p.to_string_lossy().to_string());
    }
    let store = if a.no_store { None } else { Some(Store::open(&cfg.store.path)?) };
    let label = inputs
        .first()
        .map(|s| std::path::Path::new(s).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| s.clone()))
        .unwrap_or_else(|| "dataset".to_string());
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
        if a.json {
            println!("{}", serde_json::to_string_pretty(&report.stats)?);
        } else {
            println!("{}", render_text_report(&report.stats, &report.label));
        }
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut cfg = Config::load_or_default(cli.config.as_deref())?;
    if let Some(l) = &cli.log_level {
        cfg.logging.level = l.clone();
    }
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(cfg.logging.level.clone()));
    let _ = tracing_subscriber::fmt().with_env_filter(env_filter).try_init();

    let cmd = match cli.cmd {
        Some(c) => c,
        None => {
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
            cf_parse::selftest::run()?;
            let store = Store::open_in_memory()?;
            let id = store.begin_run("selftest", "{}")?;
            store.insert_credentials(id, &[("a@b.com".into(), "pw".into(), 44, "b.com".into())])?;
            store.dedupe_insert(id, &["k1".into(), "k2".into()])?;
            assert!(store.dedupe_contains(id, "k1")?);
            assert_eq!(store.total_credentials()?, 1);
            let (iid, ins) = store.inbox_upsert(1, 2, "fid", "x.txt", &cf_core::util::sha256_hex(b"x"), 1, "/tmp/x")?;
            assert!(ins);
            store.inbox_mark(iid, "done", Some(id), None)?;
            println!("CF-STORE SELFTEST OK — schema, credentials, dedupe, inbox verified.");
        }
        Cmd::Bench { n } => {
            use cf_core::metrics::Stats;
            use std::time::Instant;
            let t0 = Instant::now();
            let parser = cf_parse::Parser::new(cfg.pipeline.clone())?;
            let mut stats = Stats::default();
            let mut entries: Vec<String> = Vec::new();
            let mut rng = cf_core::util::SplitMix64::new(7);
            for i in 0..n {
                let k = rng.next() % 4;
                let user = format!("user{}", i % 97);
                let pw = format!("Pw{}!x{}", i, rng.next() % 1000);
                let line = match k {
                    0 => format!("https://www.site{}.com/{}/{}@gmail.com:{}", i % 50, user, user, pw),
                    1 => format!("{}@yahoo.com:{}", user, pw),
                    2 => format!("https://site{}.com {}:{}", i % 20, user, pw),
                    _ => format!("{} | {}", user, pw),
                };
                let oc = parser.parse_line(&line);
                stats.total_input += 1;
                if let Some(c) = oc.credential {
                    stats.cleaned_combos += 1;
                    entries.push(c.line());
                }
            }
            let dt = t0.elapsed().as_secs_f64();
            println!(
                "bench: {n} lines in {dt:.3}s -> {:.0} lines/sec, {} combos",
                n as f64 / dt.max(1e-9),
                stats.cleaned_combos
            );
            let _ = entries;
        }
        Cmd::Ports { preferred } => {
            let p = preferred.unwrap_or(cfg.server.preferred_port);
            let chosen = pick_free_port(p)?;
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
@@@ END FILE @@@


@@@ FILE: deploy/config.example.toml @@@
# combo-forge configuration (all keys optional — defaults shown)

[pipeline]
workers = 8
queue_depth = 64
batch_lines = 4096
sort_chunk_lines = 1000000
checkpoint_every_files = 1
deduplicate = true
dedupe_mode = "exact"            # exact | ci | login | login-ci | fold
dedupe_backend = "memory"        # memory | sqlite | bloom
duplicate_policy = "first"       # first | last
email_variants = false
filter_noise = false
noise_keywords = "chrome, edge, firefox, :?, [], t.me/, application, browser, cloud, none, fail"
strip_url_prefix = false
delimiter = "auto"               # auto | colon | pipe | tab | semicolon | comma
allow_space_pairs = true
filter_domains = ""
allow_domains = ""
allow_source = ""
block_source = ""
min_len = 0
max_len = 0
min_pw_len = 1
max_pw_len = 0
require_digit = false
require_upper = false
require_symbol = false
min_strength = 0
max_strength = 100
sort = "keep"                    # keep | length_asc | length_desc | alpha | provider | strength_asc | strength_desc | shuffle
limit = 0
sample = 0
seed = 0
bloom_expected = 20000000
bloom_bits_per_entry = 12

[archive]
auto_extract = true
max_depth = 6
max_entries = 2000000
max_expanded_bytes = 429496729600
max_single_file_bytes = 68719476736
temp_dir = ""
keep_extracted = false
external_timeout_secs = 7200
skip_binary = true
include_globs = ""
exclude_globs = ""

[output]
path = ""
format = ""                      # txt | csv | json | jsonl | sqlite | html
chunk_lines = 0
report_path = ""
html_preview_lines = 500
write_checkpoint = true
sqlite_table = "credentials"

[store]
path = "combo_forge.sqlite3"
record_credentials = true
history_limit = 500

[telegram]
token = ""
allowed_chat_ids = ""
spool_dir = "combo_forge_spool"
interval_secs = 300
mode = "both"                    # live | interval | both
max_file_bytes = 4294967296
reply_on_finish = true
process_text_messages = true

[server]
host = "127.0.0.1"
preferred_port = 27431
token = ""

[logging]
level = "info"
json = false
@@@ END FILE @@@


@@@ FILE: deploy/combo-forge.service @@@
[Unit]
Description=combo-forge Telegram live pipeline
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=/opt/combo-forge
ExecStart=/opt/combo-forge/combo-forge --config /etc/combo-forge/config.toml bot
Restart=always
RestartSec=5
Environment=COMBO_FORGE_LOG=info
LimitNOFILE=1048576
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/var/lib/combo-forge /etc/combo-forge
PrivateTmp=false

[Install]
WantedBy=multi-user.target
@@@ END FILE @@@


@@@ FILE: deploy/Dockerfile @@@
FROM rust:1-slim AS build
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev unrar-free p7zip-full \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
RUN cargo build --release -p cf-cli

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates unrar-free p7zip-full \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/combo-forge /usr/local/bin/combo-forge
RUN useradd -r -m -d /var/lib/combo-forge cf
USER cf
WORKDIR /var/lib/combo-forge
ENV COMBO_FORGE_STORE=/var/lib/combo-forge/combo_forge.sqlite3
ENV COMBO_FORGE_TG_SPOOL=/var/lib/combo-forge/spool
ENTRYPOINT ["combo-forge"]
CMD ["--config", "/etc/combo-forge/config.toml", "bot"]
@@@ END FILE @@@


@@@ FILE: README.md @@@
# combo-forge v4.0.0

Rust workspace that replaces `combo_cleaner.py`: streaming, multi-file/archive ingestion,
SQLite ledger, resumable runs, Telegram live pipeline, HTTP status/control API.

## Build
    cargo build --release
    ./target/release/combo-forge --help
    ./target/release/combo-forge selftest
    ./target/release/combo-forge bench 200000

## One command, everything
    combo-forge run downloads/ big_dump.zip dump.7z archive.rar \
        --output cleaned.txt \
        --email-variants --filter-noise --sort provider \
        --min-strength 30 --workers 8

Inputs can be: single files, folders (walked recursively), globs ("dumps/*.zip"),
.gz/.bz2/.xz/.zst, .tar, .zip, .7z, .rar (nested too — auto-extracted with depth,
entry and byte caps), or piped stdin.

## What makes it "A–Z"
- Scale: mmap + streaming BufReader fallback >2 GiB, bounded channels, N parser threads,
  external merge sort (sort_chunk_lines) so sorting never OOMs.
- Archives: zip, tar, gz, bz2, xz, zstd, 7z, rar (unrar/7z CLI with timeout), recursion
  depth 6, 2M entries, 400 GiB expansion cap, binary sniff-and-skip.
- Parsing: URL/www./user:pass@host stripping, ": | ; TAB ," delimiter auto-detect,
  UTF-16/BOM, unicode ZW/BOM strip, colon passwords, metadata junk rejection
  (Profile:Default), custom regex mode, include/exclude regex.
- Filters: domain block/allow, source-host allow/block, noise keywords, pw
  length/digit/upper/symbol, 0–100 strength gate, length bounds.
- Dedupe: exact / case-insensitive / login / login-ci / email-fold (gmail dots, +tags,
  alias domains); memory, SQLite or bloom backend; first/last policy.
- Output: txt, csv, json, jsonl, sqlite, html; atomic temp+rename; sharding
  (--chunk-lines); stdout.
- Durable: checkpoint file next to output; `combo-forge resume` replays dedupe state
  and skips fingerprinted sources; SQLite runs/credentials/history.
- Telegram: documents + pasted text, live or interval mode, dedupe by sha256, retries,
  chat commands /status /stats /interval /mode /run.
- API: `serve` on a probed non-standard port: /health /api/status /api/runs
  /api/credentials /api/run /api/cancel (optional Bearer token).
- Parallax: `explain` traces any line; `ports` picks a free port; `history` shows runs.

## Telegram live pipeline (X minutes)
1. Create a bot with @BotFather -> token.
2. export COMBO_FORGE_TG_TOKEN=123:abc (or telegram.token in config);
   optional COMBO_FORGE_TG_CHATS=111,-100222.
3. combo-forge bot   (mode "both": files are processed the moment they arrive AND the
   interval worker sweeps pending items every interval_secs; /interval 120 changes it
   at runtime).
4. Each document/text message -> spool dir -> archive auto-extract -> pipeline ->
   spool/processed/<ts>_<name>_cleaned.txt + SQLite credentials rows; bot replies stats.
5. Interrupted jobs are retried (5 attempts), identical files (sha256) are ignored,
   pending/processing/failed counts are in /status.

## HTTP API (custom port)
`combo-forge serve` binds server.preferred_port (default 27431) or the next free port
in 18000–31999 that isn't reserved (3000, 8080, 3306, 6379, 27017, 8567 ...).

    curl http://127.0.0.1:27431/health
    curl -H "Authorization: Bearer $TOKEN" -X POST http://127.0.0.1:27431/api/run \
         -H 'content-type: application/json' -d '{"inputs":["telegram/dump.zip"],"label":"api"}'

## Resume
    combo-forge run huge.zip -o out.txt
    combo-forge resume huge.zip -o out.txt

Same options, skips completed sources, reloads dedupe from out.txt.
@@@ END FILE @@@


@@@ FILE: docs/ARCHITECTURE.md @@@
# Architecture

| crate | responsibility |
|---|---|
| cf-core | config structs (TOML/env), errors, Stats, checkpoint, port probing, util (sha256, FNV, SplitMix64) |
| cf-parse | Parser (compiled regex set), unicode cleaner, delimiter sniff/normalizer, token/URL cleaner, validation, strength scorer, email-variant fold, selftest |
| cf-archive | magic-byte sniffing, recursive extractor (zip/tar/gz/bz2/xz/zst/7z/rar), limits & temp workspace |
| cf-sink | Sink trait: Txt (atomic rename/append), Csv, Json, Jsonl, Sqlite, Html, Stdout, ShardSink |
| cf-store | SQLite (WAL): runs, credentials, dedupe_keys, telegram_inbox, kv, history; migrations |
| cf-pipeline | source resolver (dirs/globs), reader (mmap/UTF-16), dedupe backends, external merge sorter, Emitter (filters + dedupe + store + writer), orchestrator (threads + channels + checkpoint), report, watch loop, runner |
| cf-telegram | teloxide dispatcher, document/text download + sha256, inbox worker (interval), commands |
| cf-server | axum JSON API, auth header check, port picker |
| cf-cli | clap subcommands |

## Data flow
    sources -> Expander (disk temp dir) -> reader batches --(bounded)-->
      N Parser workers -> Parsed batches --(bounded)-->
      Emitter thread -> dedupe -> [sorter -> merge] -> Sink
      -> Stats -> SQLite run/history; checkpoint after each source.

## Backpressure
Two bounded crossbeam channels (depth = pipeline.queue_depth). If the sink stalls
(disk slow, SQLite busy), readers block instead of growing RAM. Emitter flushes
every 2048 lines / 4096 credential rows.

## Resume protocol
- Fingerprint per source = sha256(canonical path | size | mtime).
- Checkpoint JSON lives at <output>.ckpt.json with options hash.
- Resume refuses if the options hash changed or the output format can't append.
- Resume preloads the dedupe set from the existing .txt output.
- On success the checkpoint is deleted; on cancel it is rewritten.
@@@ END FILE @@@


@@@ FILE: docs/TELEGRAM.md @@@
# Telegram pipeline

## Modes
- live     — document/text processed as soon as it arrives.
- interval — nothing happens until the worker ticks every interval_secs (default 300 = 5 min).
- both     — instant processing + periodic sweep for failures/backlog (default).

Runtime override via chat: /interval 600, /mode interval, /run.
Stored in SQLite kv (tg.interval_secs, tg.mode) so it survives restarts.

## What is accepted
- documents of any type (txt, zip, rar, 7z, tar.gz, ...) — archive auto-extract applies.
- plain text messages containing credential lines (written as message.txt and enqueued).
- slash commands: /start /help /ping /status /stats /interval /mode /run.

## Reliability
- one pipeline run at a time (async mutex) => no competing writers.
- sha256 of every upload: identical file again => "duplicate ignored".
- inbox row status: pending -> processing -> done|failed (max 5 attempts).
- files are moved to <spool>/processed/<name>.src after success; outputs are
  <spool>/processed/<timestamp>_<name>_cleaned.txt.
- bot replies with line counts and elapsed time.

## Access control
telegram.allowed_chat_ids (or COMBO_FORGE_TG_CHATS) — empty means any chat.
Non-listed chats get a denial reply and are ignored.

## Setup
1. @BotFather -> /newbot -> copy the token.
2. export COMBO_FORGE_TG_TOKEN=<token>
3. optional: export COMBO_FORGE_TG_CHATS=111,-100222
4. combo-forge bot
@@@ END FILE @@@


@@@ FILE: docs/ARCHIVES.md @@@
# Archive support

Sniffed by magic bytes first, extension fallback second:
- zip (PK..)
- gzip (1f 8b)
- bzip2 (BZh)
- xz (fd 37 7a 58 5a 00)
- zstd (28 b5 2f fd)
- 7z (37 7a bc af 27 1c)
- rar (Rar! 1a 07)
- tar (ustar at offset 257)
- text heuristic (cf-parse looks_textual)
- otherwise Other (binary skipped)

## Nested archives
Extracted files are sniffed again (dump.tar.gz -> tar -> files, zip-in-zip, rar-in-zip ...)
up to archive.max_depth.

## Limits (all enforced before/while extracting)
- max_depth
- max_entries
- max_expanded_bytes
- max_single_file_bytes

## Safety
- Zip: ZipArchive::extract (enclosed paths => no zip-slip); entry sizes pre-summed
  and compared against max_expanded_bytes before extracting.
- Tar: entry.unpack_in(dir) (no path traversal); only regular files are unpacked;
  size checked against max_single_file_bytes.
- 7z: sevenz-rust decompress_file.
- Rar: unrar x -o+ -p- -- with timeout; fallback 7zz/7z/7za.
- External tools run with stdin/stdout/stderr detached and a hard timeout.
- Binary files are skipped (binary_skipped) and never parsed as text.

## CLI
    combo-forge archive dump.rar --out expanded/
@@@ END FILE @@@


@@@ FILE: docs/CONFIGURATION.md @@@
# Configuration

Lookup order: --config path -> ./combo-forge.toml -> COMBO_FORGE_CONFIG -> defaults.
Every key is optional; see deploy/config.example.toml.

## Environment overrides
- COMBO_FORGE_WORKERS
- COMBO_FORGE_OUTPUT
- COMBO_FORGE_STORE
- COMBO_FORGE_RECORD
- COMBO_FORGE_LOG
- COMBO_FORGE_PORT
- COMBO_FORGE_API_TOKEN
- COMBO_FORGE_TG_TOKEN (or TELOXIDE_TOKEN)
- COMBO_FORGE_TG_CHATS
- COMBO_FORGE_TG_INTERVAL
- COMBO_FORGE_TG_MODE
- COMBO_FORGE_TG_SPOOL

Domain/keyword/glob lists accept a comma/space string or a TOML array.
Regex fields (include_re, exclude_re, custom_regex) are validated when the Parser
is built; bad patterns fail fast with a named error.

## Notes
- min_len / max_len / min_strength / max_strength use Option semantics in Rust;
  in TOML 0 means "unset" only for sample/limit (see emitter).
- min_pw_len default 1, max_pw_len unset.
- worker count clamped to 1..=32, default = CPU cores.
@@@ END FILE @@@


@@@ FILE: docs/OPERATIONS.md @@@
# Operations

## Capacity hints (100 GB)
- Keep bloom backend for multi-million line dedupe
  (dedupe_backend = "bloom", bloom_expected = expected lines).
- Set archive.temp_dir to a fast disk with >= expansion headroom.
- queue_depth 64–256 keeps RAM flat; each worker handles batch_lines (4096) at a time.
- Sorting spills to sort-run-*.txt under temp dir; merge is k-way with one open file per run.
- --limit N stops ingest early; --sample N --seed K reservoir-samples then sorts.

## systemd
Copy binary to /opt/combo-forge, config to /etc/combo-forge/config.toml, unit to
/etc/systemd/system/combo-forge.service, then:
    systemctl daemon-reload
    systemctl enable --now combo-forge

## Health
- GET /health (no auth) -> {"status":"ok","version":"4.0.0","port":...}
- GET /api/status -> inbox + totals + last runs
- GET /api/runs?limit=20
- GET /api/runs/{id}
- GET /api/credentials?limit=100&offset=0&q=needle
- POST /api/run {"inputs":[...],"label":"...","output":"..."}
- POST /api/cancel

## SQLite tables
runs, credentials, dedupe_keys, telegram_inbox, history, kv, schema_version.
@@@ END FILE @@@

# ============================ END OF BUNDLE ============================