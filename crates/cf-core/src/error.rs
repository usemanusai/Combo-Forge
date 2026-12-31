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
