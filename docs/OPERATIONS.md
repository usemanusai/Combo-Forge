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

## Interactive console
Running `combo-forge` with no subcommand from a terminal opens the interactive console
(menu: run, resume, watch, bot, serve, selftest, bench, history, settings). The same
menu opens when the portable `combo-forge.exe` is double-clicked; the process pauses
with "Press Enter to exit..." when launched in its own console window
(`COMBO_FORGE_NO_PAUSE=1` disables the pause).

## Health
- GET /health (no auth) -> {"status":"ok","version":"4.0.1","port":...}
- GET /api/status -> inbox + totals + last runs
- GET /api/runs?limit=20
- GET /api/runs/{id}
- GET /api/credentials?limit=100&offset=0&q=needle
- POST /api/run {"inputs":[...],"label":"...","output":"..."}
- POST /api/cancel

## SQLite tables
runs, credentials, dedupe_keys, telegram_inbox, history, kv, schema_version.
