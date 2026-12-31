use crate::orchestrator::{Pipeline, ProgressFn, RunReport, RunRequest};
use cf_core::config::Config;
use cf_core::Result;
use cf_store::Store;
use std::sync::Arc;

pub fn run_once(
    cfg: Arc<Config>,
    store: Option<Arc<Store>>,
    req: RunRequest,
    progress: Option<ProgressFn>,
) -> Result<RunReport> {
    let pipeline = Pipeline::new(cfg, store, progress);
    pipeline.execute(req)
}
