use cf_core::config::Config;
use cf_core::model::{OutputFormat, TgMode};
use cf_core::util::{now_iso, sanitize_filename, sha256_file};
use cf_core::{CfError, Result};
use cf_pipeline::runner::run_once_with_cancel;
use cf_pipeline::RunRequest;
use cf_store::Store;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use teloxide::net::Download;
use teloxide::prelude::*;
use teloxide::types::ChatId;
use tokio::sync::Mutex as AsyncMutex;

pub struct BotState {
    pub cfg: Arc<Config>,
    pub store: Arc<Store>,
    pub run_lock: AsyncMutex<()>,
    pub spool: PathBuf,
    pub out_dir: PathBuf,
    pub cancel: Arc<AtomicBool>,
}

fn effective_interval(state: &BotState) -> u64 {
    state
        .store
        .kv_get("tg.interval_secs")
        .ok()
        .flatten()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(state.cfg.telegram.interval_secs)
        .max(5)
}

fn effective_mode(state: &BotState) -> TgMode {
    state
        .store
        .kv_get("tg.mode")
        .ok()
        .flatten()
        .map(|v| TgMode::parse(&v))
        .unwrap_or(state.cfg.telegram.mode)
}

pub async fn run_bot(cfg: Arc<Config>) -> Result<()> {
    let never = Arc::new(AtomicBool::new(false));
    run_bot_until(cfg, never).await
}

/// Run the Telegram bot until `stop` becomes true (or Ctrl-C is received).
pub async fn run_bot_until(cfg: Arc<Config>, stop: Arc<AtomicBool>) -> Result<()> {
    let token = cfg
        .telegram
        .token
        .clone()
        .ok_or_else(|| CfError::Telegram("telegram token missing (config telegram.token / COMBO_FORGE_TG_TOKEN)".into()))?;
    let store = Store::open(&cfg.store.path)?;
    let spool = cfg.telegram.spool_dir.clone();
    std::fs::create_dir_all(&spool).map_err(CfError::Io)?;
    let out_dir = spool.join("processed");
    std::fs::create_dir_all(&out_dir).map_err(CfError::Io)?;

    let bot = Bot::new(token.clone());
    match bot.get_me().await {
        Ok(me) => tracing::info!("telegram bot connected: @{}", me.username()),
        Err(e) => return Err(CfError::Telegram(format!("get_me failed: {e}"))),
    }

    let state = Arc::new(BotState {
        cfg: cfg.clone(),
        store: store.clone(),
        run_lock: AsyncMutex::new(()),
        spool: spool.clone(),
        out_dir: out_dir.clone(),
        cancel: Arc::new(AtomicBool::new(false)),
    });

    let worker_state = state.clone();
    let worker_token = token.clone();
    let worker = tokio::spawn(async move {
        inbox_worker_loop(worker_state, worker_token).await;
    });

    let handler = Update::filter_message().endpoint(on_message);
    let mut dispatcher = Dispatcher::builder(bot, handler)
        .dependencies(teloxide::dptree::deps![state])
        .enable_ctrlc_handler()
        .build();
    let dispatch = dispatcher.dispatch();
    let stop_watch = async move {
        while !stop.load(Ordering::SeqCst) {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
    };
    tokio::select! {
        _ = dispatch => {}
        _ = stop_watch => {
            tracing::info!("telegram bot stop requested");
        }
    }
    worker.abort();
    Ok(())
}

async fn on_message(bot: Bot, msg: Message, state: Arc<BotState>) -> ResponseResult<()> {
    let chat_id = msg.chat.id.0;
    if !state.cfg.telegram.allowed_chat_ids.is_empty() && !state.cfg.telegram.allowed_chat_ids.contains(&chat_id) {
        let _ = bot
            .send_message(msg.chat.id, format!("chat {chat_id} is not authorised for this combo-forge bot"))
            .await;
        return Ok(());
    }

    if let Some(doc) = msg.document() {
        let file_id = doc.file.id.clone().to_string();
        let name = doc
            .file_name
            .clone()
            .unwrap_or_else(|| format!("telegram_msg{}.bin", msg.id.0));
        let safe = sanitize_filename(&name);
        let local = state
            .spool
            .join(format!("{}_{}_{}", chat_id, msg.id.0, safe));
        match download_document(&bot, &file_id, &local).await {
            Ok(size) => {
                if size > state.cfg.telegram.max_file_bytes {
                    let _ = std::fs::remove_file(&local);
                    let _ = bot.send_message(msg.chat.id, format!("file too big: {size} bytes")).await;
                    return Ok(());
                }
                let sha = tokio::task::spawn_blocking({
                    let p = local.clone();
                    move || sha256_file(&p).map(|(h, _)| h)
                })
                .await
                .unwrap_or_else(|e| Err(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())));
                let sha = match sha {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = bot.send_message(msg.chat.id, format!("hash failed: {e}")).await;
                        return Ok(());
                    }
                };
                if state.store.inbox_seen_sha256(&sha).unwrap_or(false) {
                    let _ = std::fs::remove_file(&local);
                    let _ = bot
                        .send_message(msg.chat.id, format!("duplicate ignored: {name} (sha256 {sha})"))
                        .await;
                    return Ok(());
                }
                let (inbox_id, inserted) = state
                    .store
                    .inbox_upsert(chat_id, msg.id.0 as i64, &file_id, &name, &sha, size as i64, &local.to_string_lossy())
                    .unwrap_or((0, false));
                if !inserted {
                    let _ = bot.send_message(msg.chat.id, "message already recorded").await;
                    return Ok(());
                }
                let _ = bot
                    .send_message(
                        msg.chat.id,
                        format!("queued: {name} ({size} bytes) inbox #{inbox_id} — processing…"),
                    )
                    .await;
                let mode = effective_mode(&state);
                if matches!(mode, TgMode::Live | TgMode::Both) {
                    let st = state.clone();
                    let b = bot.clone();
                    let local2 = local.clone();
                    let name2 = name.clone();
                    tokio::spawn(async move {
                        if st.store.inbox_claim_id(inbox_id).unwrap_or(false) {
                            st.cancel.store(false, Ordering::SeqCst);
                            let _ = process_inbox_item(&st, &b, Some(chat_id), inbox_id, &local2, &name2).await;
                        }
                    });
                }
            }
            Err(e) => {
                tracing::error!("telegram download failed: {e}");
                let _ = bot.send_message(msg.chat.id, format!("download failed: {e}")).await;
            }
        }
        return Ok(());
    }

    if let Some(text) = msg.text() {
        let t = text.trim();
        if t.starts_with('/') {
            handle_command(&bot, &msg, t, &state).await;
            return Ok(());
        }
        if state.cfg.telegram.process_text_messages && !t.is_empty() {
            // raw credential batch sent as a plain message -> spool file
            let local = state.spool.join(format!("txt_{}_{}.txt", chat_id, msg.id.0));
            if let Err(e) = std::fs::write(&local, text.as_bytes()) {
                let _ = bot.send_message(msg.chat.id, format!("could not spool text: {e}")).await;
                return Ok(());
            }
            let sha = cf_core::util::sha256_hex(text.as_bytes());
            let size = text.len() as i64;
            let fake_id = format!("text:{}", msg.id.0);
            let (inbox_id, inserted) = state
                .store
                .inbox_upsert(chat_id, msg.id.0 as i64, &fake_id, "message.txt", &sha, size, &local.to_string_lossy())
                .unwrap_or((0, false));
            if inserted {
                let mode = effective_mode(&state);
                if matches!(mode, TgMode::Live | TgMode::Both) {
                    let st = state.clone();
                    let b = bot.clone();
                    let local2 = local.clone();
                    tokio::spawn(async move {
                        if st.store.inbox_claim_id(inbox_id).unwrap_or(false) {
                            st.cancel.store(false, Ordering::SeqCst);
                            let _ = process_inbox_item(&st, &b, Some(chat_id), inbox_id, &local2, "message.txt").await;
                        }
                    });
                } else {
                    let _ = bot
                        .send_message(msg.chat.id, format!("spooled text message (inbox #{inbox_id})"))
                        .await;
                }
            }
        }
    }
    Ok(())
}

async fn download_document(bot: &Bot, file_id: &str, dest: &std::path::Path) -> std::result::Result<u64, String> {
    let file = bot
        .get_file(teloxide::types::FileId(file_id.to_string()))
        .await
        .map_err(|e| format!("get_file: {e}"))?;
    let tmp = dest.with_extension("part");
    {
        let mut f = tokio::fs::File::create(&tmp).await.map_err(|e| format!("create: {e}"))?;
        bot.download_file(&file.path, &mut f)
            .await
            .map_err(|e| format!("download: {e}"))?;
        use tokio::io::AsyncWriteExt;
        f.flush().await.map_err(|e| format!("flush: {e}"))?;
    }
    std::fs::rename(&tmp, dest).map_err(|e| format!("rename: {e}"))?;
    let size = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    Ok(size)
}

fn fmt_report(label: &str, stats: &cf_core::metrics::Stats) -> String {
    format!(
        "done: {label}\ninput lines: {}\nclean combos: {}\noutput lines: {}\nduplicates: {}\ninvalid: {}\nelapsed: {} ms",
        stats.total_input,
        stats.cleaned_combos,
        stats.output_lines,
        stats.duplicates_removed,
        stats.dropped_invalid,
        stats.elapsed_ms
    )
}

async fn process_inbox_item(
    state: &Arc<BotState>,
    bot: &Bot,
    reply_chat: Option<i64>,
    inbox_id: i64,
    local: &std::path::Path,
    name: &str,
) -> Result<()> {
    let _guard = state.run_lock.lock().await;
    if state.store.inbox_status(inbox_id).ok().flatten().as_deref() != Some("processing") {
        return Ok(());
    }
    let cfg = state.cfg.clone();
    let store = state.store.clone();
    let safe_name = sanitize_filename(name);
    let out_path = state.out_dir.join(format!("{}_{}_cleaned.txt", inbox_id, safe_name));
    let req = RunRequest {
        label: name.to_string(),
        inputs: vec![local.to_string_lossy().to_string()],
        output: Some(out_path.clone()),
        format: Some(OutputFormat::Txt),
        resume: false,
        record_store: true,
        cancelled_out: None,
    };
    let store_for_run = store.clone();
    let cancel = state.cancel.clone();
    let res = tokio::task::spawn_blocking(move || run_once_with_cancel(cfg, Some(store_for_run), req, None, cancel))
        .await
        .map_err(|e| CfError::Other(format!("join error: {e}")))?;
    match res {
        Ok(rep) if rep.cancelled => {
            store.inbox_mark(inbox_id, "cancelled", rep.run_id, Some("cancelled by /cancel")).ok();
            tracing::info!("cancelled {}", name);
            if state.cfg.telegram.reply_on_finish {
                if let Some(chat) = reply_chat {
                    let _ = bot.send_message(ChatId(chat), format!("cancelled: {name}")).await;
                }
            }
            Ok(())
        }
        Ok(rep) => {
            if rep.stats.failed_files > 0 {
                let msg = rep
                    .stats
                    .errors
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("{} file(s) failed", rep.stats.failed_files));
                store.inbox_mark(inbox_id, "failed", rep.run_id, Some(&msg)).ok();
                if state.cfg.telegram.reply_on_finish {
                    if let Some(chat) = reply_chat {
                        let _ = bot.send_message(ChatId(chat), format!("failed: {name}: {msg}")).await;
                    }
                }
                return Err(CfError::Pipeline(msg));
            }
            let src_copy = state.out_dir.join(format!("{}_{}.src", inbox_id, safe_name));
            if let Err(e) = std::fs::copy(local, &src_copy) {
                let msg = format!("source copy failed: {e}");
                store.inbox_mark(inbox_id, "failed", rep.run_id, Some(&msg)).ok();
                if state.cfg.telegram.reply_on_finish {
                    if let Some(chat) = reply_chat {
                        let _ = bot.send_message(ChatId(chat), format!("failed: {name}: {msg}")).await;
                    }
                }
                return Err(CfError::Io(e));
            }
            store.inbox_mark(inbox_id, "done", rep.run_id, None).ok();
            tracing::info!("processed {} -> {} lines", name, rep.stats.output_lines);
            if state.cfg.telegram.reply_on_finish {
                if let Some(chat) = reply_chat {
                    let _ = bot.send_message(ChatId(chat), fmt_report(name, &rep.stats)).await;
                }
            }
            let _ = std::fs::remove_file(local);
            Ok(())
        }
        Err(e) => {
            store.inbox_mark(inbox_id, "failed", None, Some(&e.to_string())).ok();
            if state.cfg.telegram.reply_on_finish {
                if let Some(chat) = reply_chat {
                    let _ = bot.send_message(ChatId(chat), format!("failed: {name}: {e}")).await;
                }
            }
            Err(e)
        }
    }
}

async fn inbox_worker_loop(state: Arc<BotState>, token: String) {
    let bot = Bot::new(token);
    loop {
        let interval = effective_interval(&state);
        tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
        let mode = effective_mode(&state);
        if mode == TgMode::Live {
            continue;
        }
        let items = match state.store.inbox_claim(25) {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("inbox_claim: {e}");
                continue;
            }
        };
        if items.is_empty() {
            continue;
        }
        tracing::info!("interval worker: {} pending item(s)", items.len());
        state.cancel.store(false, Ordering::SeqCst);
        let mut iter = items.into_iter();
        while let Some(it) = iter.next() {
            if state.cancel.load(Ordering::SeqCst) {
                state.store.inbox_requeue(it.id).ok();
                for rest in iter.by_ref() {
                    state.store.inbox_requeue(rest.id).ok();
                }
                break;
            }
            let path = PathBuf::from(&it.local_path);
            if !path.exists() {
                state.store.inbox_mark(it.id, "failed", None, Some("spool file missing")).ok();
                continue;
            }
            let _ = process_inbox_item(&state, &bot, Some(it.chat_id), it.id, &path, &it.file_name).await;
        }
    }
}

async fn handle_command(bot: &Bot, msg: &Message, text: &str, state: &Arc<BotState>) {
    let chat = msg.chat.id;
    let mut parts = text.split_whitespace();
    let cmd = parts.next().unwrap_or("").split('@').next().unwrap_or("").to_ascii_lowercase();
    let reply = match cmd.as_str() {
        "/start" | "/help" => "combo-forge bot\nsend files (.txt .zip .rar .7z .gz .tar …) or paste credential lines.\ncommands:\n/status — inbox + totals\n/stats — last runs\n/interval <secs> — set the polling cadence\n/mode <live|interval|both>\n/run — process pending now (also retries cancelled items)\n/cancel — stop the active run\n/ping".to_string(),
        "/ping" => "pong".to_string(),
        "/status" => {
            let (pending, done, failed) = state.store.inbox_counts().unwrap_or((0, 0, 0));
            let creds = state.store.total_credentials().unwrap_or(0);
            let runs = state.store.total_runs().unwrap_or(0);
            format!(
                "chat {}\nmode: {}\ninterval: {}s\ninbox: {} pending / {} done / {} failed\nstored credentials: {}\nruns: {}",
                chat.0,
                effective_mode(state).as_str(),
                effective_interval(state),
                pending,
                done,
                failed,
                creds,
                runs
            )
        }
        "/interval" => match parts.next().and_then(|v| v.parse::<u64>().ok()) {
            Some(secs) if (5..=86400).contains(&secs) => {
                match state.store.kv_set("tg.interval_secs", &secs.to_string()) {
                    Ok(_) => format!("interval set to {secs}s"),
                    Err(e) => format!("could not set interval: {e}"),
                }
            }
            _ => "usage: /interval <seconds 5..86400>".to_string(),
        },
        "/mode" => match parts.next().map(TgMode::parse) {
            Some(m) => match state.store.kv_set("tg.mode", m.as_str()) {
                Ok(_) => format!("mode set to {}", m.as_str()),
                Err(e) => format!("could not set mode: {e}"),
            },
            None => "usage: /mode live|interval|both".to_string(),
        },
        "/cancel" => {
            if state.run_lock.try_lock().is_ok() {
                state.cancel.store(false, Ordering::SeqCst);
                "nothing is running".to_string()
            } else {
                state.cancel.store(true, Ordering::SeqCst);
                "cancel requested — the active run stops after the current batch".to_string()
            }
        }
        "/run" => {
            state.store.inbox_requeue_cancelled().ok();
            let items = state.store.inbox_claim(25).unwrap_or_default();
            let n = items.len();
            let st = state.clone();
            let b = bot.clone();
            tokio::spawn(async move {
                st.cancel.store(false, Ordering::SeqCst);
                let mut iter = items.into_iter();
                while let Some(it) = iter.next() {
                    if st.cancel.load(Ordering::SeqCst) {
                        st.store.inbox_requeue(it.id).ok();
                        for rest in iter.by_ref() {
                            st.store.inbox_requeue(rest.id).ok();
                        }
                        break;
                    }
                    let p = PathBuf::from(&it.local_path);
                    if !p.exists() {
                        st.store.inbox_mark(it.id, "failed", None, Some("spool file missing")).ok();
                        continue;
                    }
                    let _ = process_inbox_item(&st, &b, Some(it.chat_id), it.id, &p, &it.file_name).await;
                }
            });
            format!("processing {n} pending item(s) now ({})", now_iso())
        }
        "/stats" => {
            let runs = state.store.runs(8).unwrap_or_default();
            if runs.is_empty() {
                "no runs recorded yet".to_string()
            } else {
                let mut out = String::from("recent runs:\n");
                for r in runs {
                    out.push_str(&format!(
                        "#{} {} [{}] in={} out={} {}ms\n",
                        r.id, r.started_at, r.status, r.input_lines, r.output_lines, r.elapsed_ms
                    ));
                }
                out
            }
        }
        _ => "unknown command — try /help".to_string(),
    };
    let _ = bot.send_message(chat, reply).await;
}
