pub mod checkpoint;
pub mod config;
pub mod error;
pub mod metrics;
pub mod model;
pub mod ports;
pub mod util;

pub const APP_NAME: &str = "combo-forge";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use error::{CfError, Result};
