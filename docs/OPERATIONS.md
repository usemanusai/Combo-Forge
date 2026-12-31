# Operations

## Capacity hints (100 GB)
- Keep bloom backend for multi-million line dedupe
  (dedupe_backend = "bloom", bloom_expected = expected lines).
- Set archive.temp_dir to a fast disk with >= expansion headroom.
- queue_depth 64–256 keeps RAM flat; each worker handles batch_lines (4096) at a time.
- Sorting spills to sort-run-*.txt under a private per-run temp dir; merge is k-way with one open file per run.
- --limit N stops ingest early only when neither sorting nor sampling is enabled.
  With --sort or --sample, --limit N limits the final output and the full source is still ingested.
- --sample N --seed K reservoir-samples then sorts.

## systemd
Copy binary to /opt/combo-forge, config to /etc/combo-forge/config.toml, unit to
/etc/systemd/system/combo-forge.service, then:
    systemctl daemon-reload
    systemctl enable --now combo-forge

## Desktop GUI
`combo-forge-gui` (or `combo-forge gui`) opens the native egui/eframe window covering
every feature: Quick clean (simple input file / output directory / filename form with
progress bar and Show/Hide Log), run/resume with all pipeline options, watch folder,
Telegram bot, HTTP API server, run history, credentials browser, Telegram inbox,
settings editor, tools (explain, archive, ports, selftest, benchmark) and live logs. Double-clicking the
portable `combo-forge.exe` launches the GUI and hides its console window. See
docs/GUI.md for the full view reference.

## Interactive console
Running `combo-forge` with no subcommand from a terminal opens the interactive console
(menu: run, resume, watch, bot, serve, selftest, bench, history, settings, explain a
line, extract an archive, pick a free port). The process pauses with "Press Enter to
exit..." when launched in its own console window (`COMBO_FORGE_NO_PAUSE=1` disables the
pause). Pass `--interactive` (`-i`) to force the console menu.

## Health
- GET /health (no auth) -> {"status":"ok","version":"4.3.0","port":...}
- GET /api/status -> inbox + totals + last runs
- GET /api/runs?limit=20
- GET /api/runs/{id}
- GET /api/credentials?limit=100&offset=0&q=needle
- POST /api/run {"inputs":[...],"label":"...","output":"..."}
- POST /api/cancel

## Telegram bot commands
/status, /stats, /interval <secs>, /mode <live|interval|both>, /run (also retries
cancelled items), /cancel (stops the active run after the current batch), /ping.

## Resume limits
Resume is rejected when sorting, sampling or duplicate_policy=last is enabled, because
the global output order or earlier entries cannot be restored.

## SQLite tables
runs, credentials, dedupe_keys, telegram_inbox, history, kv, schema_version.
