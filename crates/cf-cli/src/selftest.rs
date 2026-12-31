use cf_core::Result;

pub fn run_selftest() -> Result<()> {
    for line in cf_pipeline::diagnostics::run_selftest()? {
        println!("{line}");
    }
    Ok(())
}
