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

fn de_glob_list<'de, D>(d: D) -> std::result::Result<Vec<String>, D::Error>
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
        Some(OneOrMany::One(s)) => s
            .split([',', '\n'])
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect(),
        Some(OneOrMany::Many(items)) => items
            .into_iter()
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PipelineOptions {
    pub email_variants: bool,
    pub email_variants_all: bool,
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
            email_variants_all: false,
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
    #[serde(deserialize_with = "de_glob_list")]
    pub include_globs: Vec<String>,
    #[serde(deserialize_with = "de_glob_list")]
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
        cfg.apply_env()?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = toml::to_string_pretty(self)
            .map_err(|e| CfError::Config(format!("serialize config: {e}")))?;
        crate::util::atomic_write(path, text.as_bytes())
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
                    c.apply_env()?;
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

    pub fn apply_env(&mut self) -> Result<()> {
        use crate::util::parse_yes;
        if let Ok(v) = std::env::var("COMBO_FORGE_WORKERS") {
            if let Some(n) = parse_env_workers(&v)? {
                self.pipeline.workers = n;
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
            if let Some(n) = parse_env_port(&v)? {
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
            let mut ids = Vec::new();
            for part in v.split(',') {
                let p = part.trim();
                if p.is_empty() {
                    continue;
                }
                let id = p.parse::<i64>().map_err(|_| {
                    CfError::Config(format!("COMBO_FORGE_TG_CHATS: invalid chat id '{p}'"))
                })?;
                ids.push(id);
            }
            self.telegram.allowed_chat_ids = ids;
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_TG_INTERVAL") {
            if let Some(n) = parse_env_interval(&v)? {
                self.telegram.interval_secs = n;
            }
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_TG_MODE") {
            self.telegram.mode = TgMode::parse(&v);
        }
        if let Ok(v) = std::env::var("COMBO_FORGE_TG_SPOOL") {
            self.telegram.spool_dir = PathBuf::from(v);
        }
        Ok(())
    }
}

fn parse_env_workers(v: &str) -> Result<Option<usize>> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let n = t
        .parse::<usize>()
        .map_err(|_| CfError::Config(format!("COMBO_FORGE_WORKERS: invalid value '{t}'")))?;
    if n == 0 {
        return Err(CfError::Config("COMBO_FORGE_WORKERS: must be >= 1".into()));
    }
    Ok(Some(n))
}

fn parse_env_port(v: &str) -> Result<Option<u16>> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let n = t
        .parse::<u16>()
        .map_err(|_| CfError::Config(format!("COMBO_FORGE_PORT: invalid port '{t}'")))?;
    Ok(Some(n))
}

fn parse_env_interval(v: &str) -> Result<Option<u64>> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let n = t
        .parse::<u64>()
        .map_err(|_| CfError::Config(format!("COMBO_FORGE_TG_INTERVAL: invalid seconds '{t}'")))?;
    Ok(Some(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_parsers_reject_invalid_values() {
        assert!(parse_env_workers("abc").is_err());
        assert!(parse_env_workers("0").is_err());
        assert_eq!(parse_env_workers("4").unwrap(), Some(4));
        assert_eq!(parse_env_workers("  ").unwrap(), None);
        assert!(parse_env_port("99999").is_err());
        assert!(parse_env_port("notaport").is_err());
        assert_eq!(parse_env_port("25000").unwrap(), Some(25000));
        assert_eq!(parse_env_port("").unwrap(), None);
        assert!(parse_env_interval("-5").is_err());
        assert!(parse_env_interval("fast").is_err());
        assert_eq!(parse_env_interval("30").unwrap(), Some(30));
        assert_eq!(parse_env_interval(" ").unwrap(), None);
    }

    #[test]
    fn example_config_loads_and_preserves_defaults() {
        let text = include_str!("../../../deploy/config.example.toml");
        let cfg: Config = toml::from_str(text).expect("example config must deserialize");
        cfg.validate().expect("example config must validate");
        let defaults = Config::default();
        assert_eq!(cfg.pipeline.limit, defaults.pipeline.limit);
        assert_eq!(cfg.pipeline.sample, defaults.pipeline.sample);
        assert_eq!(cfg.pipeline.max_len, defaults.pipeline.max_len);
        assert_eq!(cfg.pipeline.max_pw_len, defaults.pipeline.max_pw_len);
        assert_eq!(cfg.output.format, defaults.output.format);
        assert_eq!(cfg.telegram.allowed_chat_ids, defaults.telegram.allowed_chat_ids);
        assert_eq!(cfg.telegram.token, defaults.telegram.token);
        assert_eq!(cfg.archive.temp_dir, defaults.archive.temp_dir);
    }

    #[test]
    fn glob_lists_preserve_spaces_and_case() {
        let cfg: Config = toml::from_str(
            "[archive]\ninclude_globs = [\"Two Words.txt\", \"Data/*.CSV\"]\nexclude_globs = \"skip me.txt, Other.txt\"\n",
        )
        .unwrap();
        assert_eq!(cfg.archive.include_globs, vec!["Two Words.txt", "Data/*.CSV"]);
        assert_eq!(cfg.archive.exclude_globs, vec!["skip me.txt", "Other.txt"]);
    }

    #[test]
    fn config_save_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("combo-forge.toml");
        let mut cfg = Config::default();
        cfg.pipeline.workers = 3;
        cfg.server.preferred_port = 25000;
        cfg.save(&p).unwrap();
        let loaded = Config::load(&p).unwrap();
        assert_eq!(loaded.pipeline.workers, 3);
        assert_eq!(loaded.server.preferred_port, 25000);
    }
}
