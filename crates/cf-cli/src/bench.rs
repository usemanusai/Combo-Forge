use cf_core::config::Config;
use cf_core::Result;

pub fn run_bench(cfg: &Config, n: usize) -> Result<()> {
    let r = cf_pipeline::diagnostics::run_bench(cfg, n)?;
    println!(
        "bench: {} lines in {:.3}s -> {:.0} lines/sec, {} combos",
        r.lines, r.seconds, r.lines_per_sec, r.combos
    );
    Ok(())
}
