pub mod actions;
pub mod app;
pub mod config_draft;
pub mod logging;
pub mod state;
pub mod theme;
pub mod views;
pub mod widgets;

use cf_core::config::Config;
use tracing_subscriber::prelude::*;
use logging::{GuiLogLayer, LogBuffer};
use std::path::PathBuf;

/// Installs the tracing subscriber that feeds both stderr and the GUI log view.
pub fn init_logging(cfg: &Config, logs: LogBuffer) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(cfg.logging.level.clone()));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .with(GuiLogLayer::new(logs))
        .try_init();
}

/// Opens the native Combo Forge window with the given configuration.
pub fn run_gui(cfg: Config, config_path: PathBuf) -> anyhow::Result<()> {
    let logs = LogBuffer::new();
    init_logging(&cfg, logs.clone());
    let title = format!("Combo Forge {}", cf_core::VERSION);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 840.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_title(title.clone()),
        ..Default::default()
    };
    let logs_for_app = logs.clone();
    let result = eframe::run_native(
        &title,
        options,
        Box::new(move |cc| Ok(Box::new(app::ComboForgeApp::new(cc, cfg, config_path, logs_for_app)))),
    );
    result.map_err(|e| anyhow::anyhow!("gui error: {e}"))
}

/// Loads the default configuration and opens the GUI.
pub fn run_gui_default() -> anyhow::Result<()> {
    let cfg = Config::load_or_default(None)?;
    let path = Config::default_path();
    run_gui(cfg, path)
}

/// Parses `--config <path>` and `--version` for the standalone GUI binary.
pub fn run_gui_from_args(args: &[String]) -> anyhow::Result<()> {
    let mut config: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--version" | "-V" => {
                use std::io::Write;
                let _ = writeln!(std::io::stdout(), "combo-forge-gui {}", cf_core::VERSION);
                return Ok(());
            }
            "--config" | "-c" => {
                if i + 1 >= args.len() {
                    anyhow::bail!("--config requires a path");
                }
                config = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            other => {
                if let Some(rest) = other.strip_prefix("--config=") {
                    config = Some(PathBuf::from(rest));
                } else {
                    anyhow::bail!("unknown argument '{other}' (supported: --config <path>, --version)");
                }
            }
        }
        i += 1;
    }
    let cfg = Config::load_or_default(config.as_deref())?;
    let path = config.unwrap_or_else(Config::default_path);
    run_gui(cfg, path)
}
