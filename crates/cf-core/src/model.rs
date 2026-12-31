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
