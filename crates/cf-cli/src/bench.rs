use cf_core::config::Config;
use cf_core::metrics::Stats;
use cf_core::util::SplitMix64;
use cf_core::Result;
use std::time::Instant;

pub fn run_bench(cfg: &Config, n: usize) -> Result<()> {
    let t0 = Instant::now();
    let parser = cf_parse::Parser::new(cfg.pipeline.clone())?;
    let mut stats = Stats::default();
    let mut entries: Vec<String> = Vec::new();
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
    Ok(())
}
