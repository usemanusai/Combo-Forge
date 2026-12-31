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
