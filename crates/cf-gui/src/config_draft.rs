use cf_core::config::{split_list_pub, Config};

/// Editable copy of a [`Config`] plus text buffers for list-valued fields.
/// The buffers keep user formatting (spaces, case for globs) while editing and
/// are parsed back into the config on every change.
#[derive(Debug, Clone)]
pub struct ConfigDraft {
    pub cfg: Config,
    pub filter_domains: String,
    pub allow_domains: String,
    pub allow_source: String,
    pub block_source: String,
    pub noise_keywords: String,
    pub include_globs: String,
    pub exclude_globs: String,
    pub allowed_chats: String,
}

impl ConfigDraft {
    pub fn from_config(cfg: &Config) -> Self {
        let mut d = Self {
            cfg: cfg.clone(),
            filter_domains: String::new(),
            allow_domains: String::new(),
            allow_source: String::new(),
            block_source: String::new(),
            noise_keywords: String::new(),
            include_globs: String::new(),
            exclude_globs: String::new(),
            allowed_chats: String::new(),
        };
        d.refresh_buffers();
        d
    }

    pub fn refresh_buffers(&mut self) {
        let p = &self.cfg.pipeline;
        self.filter_domains = p.filter_domains.join(", ");
        self.allow_domains = p.allow_domains.join(", ");
        self.allow_source = p.allow_source.join(", ");
        self.block_source = p.block_source.join(", ");
        self.noise_keywords = p.noise_keywords.join(", ");
        self.include_globs = self.cfg.archive.include_globs.join("\n");
        self.exclude_globs = self.cfg.archive.exclude_globs.join("\n");
        self.allowed_chats = self
            .cfg
            .telegram
            .allowed_chat_ids
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(", ");
    }

    pub fn sync_lists(&mut self) {
        let p = &mut self.cfg.pipeline;
        p.filter_domains = split_list_pub(&self.filter_domains);
        p.allow_domains = split_list_pub(&self.allow_domains);
        p.allow_source = split_list_pub(&self.allow_source);
        p.block_source = split_list_pub(&self.block_source);
        p.noise_keywords = split_list_pub(&self.noise_keywords);
        self.cfg.archive.include_globs = split_globs(&self.include_globs);
        self.cfg.archive.exclude_globs = split_globs(&self.exclude_globs);
        self.cfg.telegram.allowed_chat_ids = parse_chat_ids(&self.allowed_chats).unwrap_or_default();
    }

    pub fn validate(&mut self) -> std::result::Result<(), String> {
        self.sync_lists();
        if let Err(e) = parse_chat_ids(&self.allowed_chats) {
            return Err(e);
        }
        self.cfg.validate().map_err(|e| e.to_string())
    }
}

pub fn split_globs(s: &str) -> Vec<String> {
    s.split('\n')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

pub fn parse_chat_ids(s: &str) -> std::result::Result<Vec<i64>, String> {
    let mut ids = Vec::new();
    for part in s.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let id = p
            .parse::<i64>()
            .map_err(|_| format!("invalid chat id '{p}' (expected an integer)"))?;
        ids.push(id);
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_round_trips_lists() {
        let mut cfg = Config::default();
        cfg.pipeline.filter_domains = vec!["bad.com".into(), "worse.org".into()];
        cfg.archive.include_globs = vec!["Two Words.txt".into(), "Data/*.CSV".into()];
        cfg.telegram.allowed_chat_ids = vec![111, -100222];
        let mut d = ConfigDraft::from_config(&cfg);
        assert_eq!(d.filter_domains, "bad.com, worse.org");
        assert_eq!(d.include_globs, "Two Words.txt\nData/*.CSV");
        assert_eq!(d.allowed_chats, "111, -100222");
        d.filter_domains = "one.com, two.com".into();
        d.include_globs = "Keep Case.txt\nOther/*.TXT".into();
        d.allowed_chats = "1, 2, 3".into();
        d.sync_lists();
        assert_eq!(d.cfg.pipeline.filter_domains, vec!["one.com", "two.com"]);
        assert_eq!(d.cfg.archive.include_globs, vec!["Keep Case.txt", "Other/*.TXT"]);
        assert_eq!(d.cfg.telegram.allowed_chat_ids, vec![1, 2, 3]);
    }

    #[test]
    fn chat_ids_reject_malformed_values() {
        assert!(parse_chat_ids("111, abc").is_err());
        assert_eq!(parse_chat_ids("").unwrap(), Vec::<i64>::new());
        assert_eq!(parse_chat_ids(" 5 , -6 ").unwrap(), vec![5, -6]);
    }

    #[test]
    fn validate_rejects_bad_chat_ids() {
        let mut d = ConfigDraft::from_config(&Config::default());
        d.allowed_chats = "nope".into();
        assert!(d.validate().is_err());
    }
}
