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
