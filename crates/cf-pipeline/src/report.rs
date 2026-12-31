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
    let label = cf_sink::html_escape(label);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_report_escapes_label() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("r.html");
        let stats = Stats::default();
        write_html_report(&p, &stats, "<script>alert(1)</script>").unwrap();
        let html = std::fs::read_to_string(&p).unwrap();
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
    }
}
