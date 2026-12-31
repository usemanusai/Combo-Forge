use cf_core::config::Config;
use cf_core::metrics::Stats;
use cf_core::util::SplitMix64;
use cf_core::Result;
use cf_store::Store;
use std::time::Instant;

/// Result of a parser throughput benchmark.
#[derive(Debug, Clone)]
pub struct BenchResult {
    pub lines: usize,
    pub seconds: f64,
    pub lines_per_sec: f64,
    pub combos: u64,
}

/// Runs the parser over `n` synthetic credential lines and reports throughput.
pub fn run_bench(cfg: &Config, n: usize) -> Result<BenchResult> {
    let t0 = Instant::now();
    let parser = cf_parse::Parser::new(cfg.pipeline.clone())?;
    let mut stats = Stats::default();
    let mut rng = SplitMix64::new(7);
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
        if oc.credential.is_some() {
            stats.cleaned_combos += 1;
        }
    }
    let seconds = t0.elapsed().as_secs_f64();
    Ok(BenchResult {
        lines: n,
        seconds,
        lines_per_sec: n as f64 / seconds.max(1e-9),
        combos: stats.cleaned_combos,
    })
}

/// Runs the parser and store self-tests, returning one human-readable line per check.
pub fn run_selftest() -> Result<Vec<String>> {
    let mut lines = Vec::new();
    cf_parse::selftest::run_silent()?;
    lines.push("CF-PARSE SELFTEST OK — all assertions passed.".to_string());
    let store = Store::open_in_memory()?;
    let id = store.begin_run("selftest", "{}")?;
    store.insert_credentials(id, &[("a@b.com".into(), "pw".into(), 44, "b.com".into())])?;
    store.dedupe_insert(id, &["k1".into(), "k2".into()])?;
    if !store.dedupe_contains(id, "k1")? {
        return Err(cf_core::CfError::Store("selftest: dedupe key missing".into()));
    }
    if store.total_credentials()? != 1 {
        return Err(cf_core::CfError::Store("selftest: credential count mismatch".into()));
    }
    let (iid, ins) = store.inbox_upsert(1, 2, "fid", "x.txt", &cf_core::util::sha256_hex(b"x"), 1, "/tmp/x")?;
    if !ins {
        return Err(cf_core::CfError::Store("selftest: inbox insert failed".into()));
    }
    store.inbox_mark(iid, "done", Some(id), None)?;
    let (pending, done, failed) = store.inbox_counts()?;
    if pending != 0 || done != 1 || failed != 0 {
        return Err(cf_core::CfError::Store("selftest: inbox counts mismatch".into()));
    }
    lines.push("CF-STORE SELFTEST OK — schema, credentials, dedupe, inbox verified.".to_string());
    Ok(lines)
}
