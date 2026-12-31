use crate::bench::run_bench;
use crate::selftest::run_selftest;
use cf_core::config::Config;
use cf_core::model::{OutputFormat, SortMode, TgMode};
use cf_core::ports::pick_free_port_on;
use cf_core::util::human_bytes;
use cf_core::{CfError, Result};
use cf_pipeline::report::render_text_report;
use cf_pipeline::runner::run_once;
use cf_pipeline::{ProgressSnapshot, RunRequest};
use cf_store::Store;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MENU_WIDTH: usize = 64;

pub fn run_interactive(mut cfg: Config, config_path: PathBuf) -> Result<()> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    loop {
        print_banner(&cfg, &config_path);
        print_menu();
        let choice = prompt(&mut input, "Select an option: ")?;
        let outcome = match choice.as_str() {
            "1" => action_run(&mut cfg, &mut input, false),
            "2" => action_run(&mut cfg, &mut input, true),
            "3" => action_watch(&cfg, &mut input),
            "4" => action_bot(&mut cfg, &mut input),
            "5" => action_serve(&cfg),
            "6" => run_selftest(),
            "7" => action_bench(&cfg, &mut input),
            "8" => action_history(&cfg),
            "9" => action_config(&mut cfg, &config_path, &mut input),
            "10" => action_explain(&cfg, &mut input),
            "11" => action_archive(&mut input),
            "12" => action_ports(&cfg, &mut input),
            "0" | "q" | "quit" | "exit" => {
                println!("\nbye.");
                return Ok(());
            }
            "" => continue,
            other => {
                println!("\nUnknown option '{other}'. Enter a number from the menu.");
                Ok(())
            }
        };
        if let Err(e) = outcome {
            println!("\n[error] {e}");
        }
        pause(&mut input)?;
    }
}

fn print_banner(cfg: &Config, config_path: &Path) {
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_string());
    let cfg_label = if config_path.exists() {
        config_path.display().to_string()
    } else {
        format!("{} (not found — using defaults)", config_path.display())
    };
    println!();
    println!("{}", "=".repeat(MENU_WIDTH));
    println!(" combo-forge {} — interactive console", cf_core::VERSION);
    println!("{}", "=".repeat(MENU_WIDTH));
    println!(" config : {cfg_label}");
    println!(" store  : {}", cfg.store.path.display());
    println!(" spool  : {}", cfg.telegram.spool_dir.display());
    println!(" cwd    : {cwd}");
    println!("{}", "-".repeat(MENU_WIDTH));
}

fn print_menu() {
    println!("  1) Run pipeline (clean files, folders, globs or archives)");
    println!("  2) Resume an interrupted run");
    println!("  3) Watch a folder (interval worker)");
    println!("  4) Start Telegram bot");
    println!("  5) Start HTTP API server");
    println!("  6) Run selftest");
    println!("  7) Run benchmark");
    println!("  8) Show run history");
    println!("  9) Settings & configuration");
    println!(" 10) Explain a line");
    println!(" 11) Extract an archive");
    println!(" 12) Pick a free port");
    println!("  0) Exit");
    println!();
}

fn prompt(input: &mut impl BufRead, label: &str) -> Result<String> {
    print!("{label}");
    io::stdout().flush()?;
    let mut line = String::new();
    let n = input.read_line(&mut line)?;
    if n == 0 {
        return Ok("0".to_string());
    }
    Ok(line.trim().to_string())
}

fn prompt_default(input: &mut impl BufRead, label: &str, default: &str) -> Result<String> {
    let shown = if default.is_empty() {
        format!("{label}: ")
    } else {
        format!("{label} [{default}]: ")
    };
    let v = prompt(input, &shown)?;
    if v.is_empty() {
        Ok(default.to_string())
    } else {
        Ok(v)
    }
}

fn prompt_yes_no(input: &mut impl BufRead, label: &str, default: bool) -> Result<bool> {
    let hint = if default { "Y/n" } else { "y/N" };
    let v = prompt(input, &format!("{label} [{hint}]: "))?;
    match v.to_ascii_lowercase().as_str() {
        "" => Ok(default),
        "y" | "yes" | "1" | "true" => Ok(true),
        "n" | "no" | "0" | "false" => Ok(false),
        _ => Ok(default),
    }
}

fn pause(input: &mut impl BufRead) -> Result<()> {
    print!("\nPress Enter to continue...");
    io::stdout().flush()?;
    let mut line = String::new();
    input.read_line(&mut line)?;
    Ok(())
}

fn progress_cb() -> cf_pipeline::ProgressFn {
    Arc::new(|p: ProgressSnapshot| {
        if p.phase == "ingest" {
            let pct = if p.bytes_total > 0 {
                (p.bytes_done as f64 / p.bytes_total as f64 * 100.0) as u32
            } else {
                0
            };
            eprint!(
                "\r[ingest] {}/{} files ({} / {}, {}%)   ",
                p.files_done,
                p.files_total,
                human_bytes(p.bytes_done),
                human_bytes(p.bytes_total),
                pct
            );
            let _ = io::stderr().flush();
        } else if p.phase == "done" {
            eprintln!();
        }
    })
}

fn parse_opt_usize(input: &str, label: &str) -> Result<Option<usize>> {
    if input.is_empty() {
        return Ok(None);
    }
    input
        .parse::<usize>()
        .map(Some)
        .map_err(|_| CfError::Config(format!("invalid {label} '{input}'")))
}

fn action_run(cfg: &mut Config, input: &mut impl BufRead, resume: bool) -> Result<()> {
    println!();
    println!("{}", if resume { "Resume an interrupted run" } else { "Run pipeline" });
    println!("{}", "-".repeat(MENU_WIDTH));
    let mut inputs: Vec<String> = Vec::new();
    loop {
        let entry = prompt(input, "Input file, folder, glob or archive (empty to finish): ")?;
        if entry.is_empty() {
            break;
        }
        inputs.push(entry);
    }
    if inputs.is_empty() {
        return Err(CfError::Config("no inputs given".into()));
    }
    let default_out = cfg
        .output
        .path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "cleaned.txt".to_string());
    let out = prompt_default(input, "Output file", &default_out)?;
    let out_path = PathBuf::from(&out);
    let default_fmt = cfg
        .output
        .format
        .clone()
        .unwrap_or_else(|| OutputFormat::from_path(&out_path).ext().to_string());
    let fmt_str = prompt_default(input, "Output format (txt/csv/json/jsonl/sqlite/html)", &default_fmt)?;
    let fmt = OutputFormat::parse(&fmt_str)
        .ok_or_else(|| CfError::Config(format!("unknown output format '{fmt_str}'")))?;
    let default_sort = cfg.pipeline.sort.as_str().to_string();
    let sort_str = prompt_default(
        input,
        "Sort (keep/alpha/provider/strength_asc/strength_desc/length_asc/length_desc/shuffle)",
        &default_sort,
    )?;
    let sort = SortMode::parse(&sort_str);
    let dedupe = prompt_yes_no(input, "Remove duplicates", cfg.pipeline.deduplicate)?;
    let variants = prompt_yes_no(input, "Generate email variants for bare logins", cfg.pipeline.email_variants)?;
    let noise = prompt_yes_no(input, "Filter noise keywords", cfg.pipeline.filter_noise)?;
    let min_strength_default = cfg.pipeline.min_strength.map(|v| v.to_string()).unwrap_or_default();
    let min_strength_str = prompt_default(input, "Minimum password strength 0-100 (empty = off)", &min_strength_default)?;
    let min_strength = if min_strength_str.is_empty() {
        None
    } else {
        Some(
            min_strength_str
                .parse::<u32>()
                .map_err(|_| CfError::Config(format!("invalid strength '{min_strength_str}'")))?,
        )
    };
    let workers_str = prompt_default(input, "Parser workers", &cfg.pipeline.workers.to_string())?;
    let workers = workers_str
        .parse::<usize>()
        .map_err(|_| CfError::Config(format!("invalid workers '{workers_str}'")))?;
    let limit_default = cfg.pipeline.limit.map(|v| v.to_string()).unwrap_or_default();
    let limit_str = prompt_default(input, "Output limit (empty = unlimited)", &limit_default)?;
    let limit = parse_opt_usize(&limit_str, "limit")?;
    let sample_default = cfg.pipeline.sample.map(|v| v.to_string()).unwrap_or_default();
    let sample_str = prompt_default(input, "Sample size (empty = off)", &sample_default)?;
    let sample = parse_opt_usize(&sample_str, "sample")?;

    cfg.pipeline.sort = sort;
    cfg.pipeline.deduplicate = dedupe;
    cfg.pipeline.email_variants = variants;
    cfg.pipeline.filter_noise = noise;
    cfg.pipeline.min_strength = min_strength;
    cfg.pipeline.workers = workers.max(1);
    cfg.pipeline.limit = limit;
    cfg.pipeline.sample = sample;
    cfg.output.path = Some(out_path.clone());
    cfg.output.format = Some(fmt.ext().to_string());
    cfg.validate()?;

    let label = inputs[0]
        .split(['/', '\\'])
        .next_back()
        .filter(|s| !s.is_empty())
        .unwrap_or("dataset")
        .to_string();
    let store = Some(Store::open(&cfg.store.path)?);
    let req = RunRequest {
        label: label.clone(),
        inputs,
        output: Some(out_path.clone()),
        format: Some(fmt),
        resume,
        record_store: true,
        cancelled_out: None,
    };
    println!("\nrunning…");
    let report = run_once(Arc::new(cfg.clone()), store, req, Some(progress_cb()))?;
    println!();
    print!("{}", render_text_report(&report.stats, &report.label));
    println!();
    println!("output written to: {}", out_path.display());
    if report.cancelled {
        println!("run was cancelled");
    }
    Ok(())
}

fn action_watch(cfg: &Config, input: &mut impl BufRead) -> Result<()> {
    println!();
    println!("Watch a folder");
    println!("{}", "-".repeat(MENU_WIDTH));
    let in_dir = prompt(input, "Input folder: ")?;
    if in_dir.is_empty() {
        return Err(CfError::Config("no input folder given".into()));
    }
    let out_dir = prompt(input, "Output folder: ")?;
    if out_dir.is_empty() {
        return Err(CfError::Config("no output folder given".into()));
    }
    let interval_str = prompt_default(input, "Interval seconds", "10")?;
    let interval = interval_str
        .parse::<u64>()
        .map_err(|_| CfError::Config(format!("invalid interval '{interval_str}'")))?;
    let rounds_str = prompt_default(input, "Max rounds (0 = until Ctrl+C)", "0")?;
    let rounds = rounds_str
        .parse::<u64>()
        .map_err(|_| CfError::Config(format!("invalid rounds '{rounds_str}'")))?;
    let store = Some(Store::open(&cfg.store.path)?);
    println!("\nwatching {} -> {} every {}s (Ctrl+C to stop)…", in_dir, out_dir, interval.max(1));
    let n = cf_pipeline::watch::watch_loop(
        Arc::new(cfg.clone()),
        store,
        Path::new(&in_dir),
        Path::new(&out_dir),
        interval,
        rounds,
    )?;
    println!("watch finished: {n} file(s) processed");
    Ok(())
}

fn action_bot(cfg: &mut Config, input: &mut impl BufRead) -> Result<()> {
    println!();
    println!("Start Telegram bot");
    println!("{}", "-".repeat(MENU_WIDTH));
    if cfg.telegram.token.is_none() {
        let token = prompt(input, "Telegram bot token (from @BotFather): ")?;
        if token.is_empty() {
            return Err(CfError::Config(
                "telegram token missing (set COMBO_FORGE_TG_TOKEN or telegram.token)".into(),
            ));
        }
        cfg.telegram.token = Some(token);
    }
    let chats = if cfg.telegram.allowed_chat_ids.is_empty() {
        "any chat".to_string()
    } else {
        format!("{} allowed chat(s)", cfg.telegram.allowed_chat_ids.len())
    };
    println!(
        "starting bot (mode {}, interval {}s, {}) — Ctrl+C to stop…",
        cfg.telegram.mode.as_str(),
        cfg.telegram.interval_secs,
        chats
    );
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(cf_telegram::run_bot(Arc::new(cfg.clone())))?;
    Ok(())
}

fn action_serve(cfg: &Config) -> Result<()> {
    println!();
    println!("Start HTTP API server");
    println!("{}", "-".repeat(MENU_WIDTH));
    let port = pick_free_port_on(&cfg.server.host, cfg.server.preferred_port)?;
    println!("listening on http://{}:{} (Ctrl+C to stop)…", cfg.server.host, port);
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(cf_server::serve(Arc::new(cfg.clone())))?;
    Ok(())
}

fn action_bench(cfg: &Config, input: &mut impl BufRead) -> Result<()> {
    println!();
    println!("Benchmark");
    println!("{}", "-".repeat(MENU_WIDTH));
    let n_str = prompt_default(input, "Lines to parse", "50000")?;
    let n = n_str
        .parse::<usize>()
        .map_err(|_| CfError::Config(format!("invalid line count '{n_str}'")))?;
    run_bench(cfg, n)
}

fn action_history(cfg: &Config) -> Result<()> {
    println!();
    println!("Run history");
    println!("{}", "-".repeat(MENU_WIDTH));
    let store = Store::open(&cfg.store.path)?;
    let rows = store.history(15)?;
    if rows.is_empty() {
        println!("no history yet");
    } else {
        println!("{:<20} {:<30} {:>12} {:>12} {:>10}", "when", "label", "input", "output", "ms");
        for r in rows {
            println!(
                "{:<20} {:<30} {:>12} {:>12} {:>10}",
                r.at.chars().take(19).collect::<String>(),
                r.label.chars().take(30).collect::<String>(),
                r.input_lines,
                r.output_lines,
                r.elapsed_ms
            );
        }
    }
    Ok(())
}

fn action_config(cfg: &mut Config, config_path: &Path, input: &mut impl BufRead) -> Result<()> {
    loop {
        println!();
        println!("Settings & configuration");
        println!("{}", "-".repeat(MENU_WIDTH));
        println!(" config file      : {}", config_path.display());
        println!(" store path       : {}", cfg.store.path.display());
        println!(" spool dir        : {}", cfg.telegram.spool_dir.display());
        println!(" server           : {}:{}", cfg.server.host, cfg.server.preferred_port);
        println!(
            " telegram         : token {}, mode {}, interval {}s, {} allowed chat(s)",
            if cfg.telegram.token.is_some() { "set" } else { "unset" },
            cfg.telegram.mode.as_str(),
            cfg.telegram.interval_secs,
            cfg.telegram.allowed_chat_ids.len()
        );
        println!(
            " pipeline         : workers {}, sort {}, dedupe {} ({}), email_variants {}, filter_noise {}, min_strength {}, limit {}, sample {}",
            cfg.pipeline.workers,
            cfg.pipeline.sort.as_str(),
            cfg.pipeline.deduplicate,
            cfg.pipeline.dedupe_mode.as_str(),
            cfg.pipeline.email_variants,
            cfg.pipeline.filter_noise,
            cfg.pipeline.min_strength.map(|v| v.to_string()).unwrap_or_else(|| "off".into()),
            cfg.pipeline.limit.map(|v| v.to_string()).unwrap_or_else(|| "off".into()),
            cfg.pipeline.sample.map(|v| v.to_string()).unwrap_or_else(|| "off".into()),
        );
        println!(
            " archive          : auto_extract {}, max_depth {}, max_entries {}, max_expanded {}, keep_extracted {}",
            cfg.archive.auto_extract,
            cfg.archive.max_depth,
            cfg.archive.max_entries,
            human_bytes(cfg.archive.max_expanded_bytes),
            cfg.archive.keep_extracted
        );
        println!(
            " output           : path {}, format {}, chunk_lines {}",
            cfg.output.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "stdout".into()),
            cfg.output.format.clone().unwrap_or_else(|| "auto".into()),
            cfg.output.chunk_lines.map(|v| v.to_string()).unwrap_or_else(|| "off".into()),
        );
        println!("{}", "-".repeat(MENU_WIDTH));
        println!("  1) Edit workers");
        println!("  2) Edit store path");
        println!("  3) Edit spool dir");
        println!("  4) Edit server host");
        println!("  5) Edit server preferred port");
        println!("  6) Edit Telegram token");
        println!("  7) Edit Telegram interval");
        println!("  8) Edit Telegram mode");
        println!("  9) Edit pipeline defaults");
        println!(" 10) Save settings to config file");
        println!(" 11) Reset to defaults");
        println!("  0) Back");
        let choice = prompt(input, "Select an option: ")?;
        match choice.as_str() {
            "1" => {
                let v = prompt_default(input, "Workers", &cfg.pipeline.workers.to_string())?;
                cfg.pipeline.workers = v
                    .parse::<usize>()
                    .map_err(|_| CfError::Config(format!("invalid workers '{v}'")))?
                    .max(1);
            }
            "2" => {
                let v = prompt_default(input, "Store path", &cfg.store.path.to_string_lossy())?;
                if !v.is_empty() {
                    cfg.store.path = PathBuf::from(v);
                }
            }
            "3" => {
                let v = prompt_default(input, "Spool dir", &cfg.telegram.spool_dir.to_string_lossy())?;
                if !v.is_empty() {
                    cfg.telegram.spool_dir = PathBuf::from(v);
                }
            }
            "4" => {
                let v = prompt_default(input, "Server host", &cfg.server.host)?;
                if !v.is_empty() {
                    cfg.server.host = v;
                }
            }
            "5" => {
                let v = prompt_default(input, "Preferred port", &cfg.server.preferred_port.to_string())?;
                cfg.server.preferred_port = v
                    .parse::<u16>()
                    .map_err(|_| CfError::Config(format!("invalid port '{v}'")))?;
            }
            "6" => {
                let v = prompt(input, "Telegram token (empty to clear): ")?;
                cfg.telegram.token = if v.is_empty() { None } else { Some(v) };
            }
            "7" => {
                let v = prompt_default(input, "Telegram interval seconds", &cfg.telegram.interval_secs.to_string())?;
                cfg.telegram.interval_secs = v
                    .parse::<u64>()
                    .map_err(|_| CfError::Config(format!("invalid interval '{v}'")))?;
            }
            "8" => {
                let v = prompt_default(input, "Telegram mode (live/interval/both)", cfg.telegram.mode.as_str())?;
                cfg.telegram.mode = TgMode::parse(&v);
            }
            "9" => edit_pipeline_defaults(cfg, input)?,
            "10" => {
                cfg.validate()?;
                cfg.save(config_path)?;
                println!("saved settings to {}", config_path.display());
            }
            "11" => {
                *cfg = Config::default();
                println!("reset to defaults (not saved yet)");
            }
            "0" | "q" | "quit" | "exit" => return Ok(()),
            "" => continue,
            other => println!("Unknown option '{other}'."),
        }
    }
}

fn edit_pipeline_defaults(cfg: &mut Config, input: &mut impl BufRead) -> Result<()> {
    let sort = prompt_default(input, "Sort", cfg.pipeline.sort.as_str())?;
    cfg.pipeline.sort = SortMode::parse(&sort);
    cfg.pipeline.deduplicate = prompt_yes_no(input, "Remove duplicates", cfg.pipeline.deduplicate)?;
    cfg.pipeline.email_variants =
        prompt_yes_no(input, "Generate email variants for bare logins", cfg.pipeline.email_variants)?;
    cfg.pipeline.filter_noise = prompt_yes_no(input, "Filter noise keywords", cfg.pipeline.filter_noise)?;
    let ms_default = cfg.pipeline.min_strength.map(|v| v.to_string()).unwrap_or_default();
    let ms = prompt_default(input, "Minimum password strength 0-100 (empty = off)", &ms_default)?;
    cfg.pipeline.min_strength = if ms.is_empty() {
        None
    } else {
        Some(ms.parse::<u32>().map_err(|_| CfError::Config(format!("invalid strength '{ms}'")))?)
    };
    let limit_default = cfg.pipeline.limit.map(|v| v.to_string()).unwrap_or_default();
    let limit = prompt_default(input, "Output limit (empty = unlimited)", &limit_default)?;
    cfg.pipeline.limit = parse_opt_usize(&limit, "limit")?;
    let sample_default = cfg.pipeline.sample.map(|v| v.to_string()).unwrap_or_default();
    let sample = prompt_default(input, "Sample size (empty = off)", &sample_default)?;
    cfg.pipeline.sample = parse_opt_usize(&sample, "sample")?;
    cfg.validate()?;
    Ok(())
}

fn action_explain(cfg: &Config, input: &mut impl BufRead) -> Result<()> {
    println!();
    println!("Explain a line");
    println!("{}", "-".repeat(MENU_WIDTH));
    let line = prompt(input, "Line to trace: ")?;
    if line.is_empty() {
        return Err(CfError::Config("no line given".into()));
    }
    let parser = cf_parse::Parser::new(cfg.pipeline.clone())?;
    print!("{}", parser.explain(&line));
    Ok(())
}

fn action_archive(input: &mut impl BufRead) -> Result<()> {
    println!();
    println!("Extract an archive");
    println!("{}", "-".repeat(MENU_WIDTH));
    let file = prompt(input, "Archive path: ")?;
    if file.is_empty() {
        return Err(CfError::Config("no archive given".into()));
    }
    let out = prompt_default(input, "Output folder", "expanded")?;
    let out_dir = PathBuf::from(&out);
    let stats = cf_archive::expand_archive_to_dir(Path::new(&file), &out_dir)?;
    println!(
        "expanded {} -> {} ({} archive(s), {} entries, {}, {} leaf file(s))",
        file,
        out_dir.display(),
        stats.archives_expanded,
        stats.archive_entries,
        human_bytes(stats.archive_bytes),
        stats.output_lines
    );
    Ok(())
}

fn action_ports(cfg: &Config, input: &mut impl BufRead) -> Result<()> {
    println!();
    println!("Pick a free port");
    println!("{}", "-".repeat(MENU_WIDTH));
    let preferred_str = prompt_default(input, "Preferred port", &cfg.server.preferred_port.to_string())?;
    let preferred = preferred_str
        .parse::<u16>()
        .map_err(|_| CfError::Config(format!("invalid port '{preferred_str}'")))?;
    let chosen = pick_free_port_on(&cfg.server.host, preferred)?;
    println!(
        "host={} preferred={} chosen={} reserved={}",
        cfg.server.host,
        preferred,
        chosen,
        cf_core::ports::is_reserved(chosen)
    );
    Ok(())
}
