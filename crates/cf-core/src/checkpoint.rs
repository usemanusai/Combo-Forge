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
