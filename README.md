# combo-forge v4.4.1

Rust workspace that replaces `combo_cleaner.py`: streaming, multi-file/archive ingestion,
SQLite ledger, resumable runs, Telegram live pipeline, HTTP status/control API.

## Build
    cargo build --release
    ./target/release/combo-forge --help
    ./target/release/combo-forge selftest
    ./target/release/combo-forge bench 200000
    ./target/release/combo-forge-gui

## Native desktop GUI (egui/eframe)
`combo-forge-gui.exe` is a standalone native desktop application (egui 0.38 / eframe,
OpenGL backend, static MSVC runtime) that covers every feature of the CLI and console:

- **Quick clean** — the simple workflow as its own tab (opens first): Select Input
  Files (multiple files of any type), Select Input Folder, manual path/glob entry and
  drag-and-drop, Select Output Directory, Output Filename, two email-expansion
  checkboxes (bare usernames only / ALL lines including existing emails), green
  progress bar, Start Processing, Cancel and a Show/Hide Log toggle with live progress
  lines. Accepts txt, csv, json, zip, rar, 7z, tar, gz, bz2, xz, zst, folders and
  globs — the same A–Z input handling as the Run pipeline tab.
- **Overview** — totals (runs, credentials, inbox), active task status, quick actions,
  recent runs, workspace summary and a live log preview.
- **Run pipeline** — inputs (files, folders, globs, drag-and-drop), output path/format,
  report path, resume, record-store toggle and every pipeline option: parsing, filters,
  dedupe (mode/backend/first-last policy), limits/sampling, archives and performance.
  Live progress bar with cancel, final text report and output file shortcuts.
- **Watch folder** — start/stop the interval watcher with a processed-files table.
- **Telegram bot** — token, mode (live/interval/both), interval, spool dir, allowed chat
  ids, start/stop and the chat command reference.
- **HTTP API server** — host, preferred port, optional bearer token, start/stop, copy URL,
  open in browser and the endpoint reference.
- **Run history** — runs and history tables, per-run metadata, per-run credentials with
  search and CSV export.
- **Credentials** — search, run filter, pagination, password masking, copy and CSV export.
- **Telegram inbox** — counts, item table, requeue single/failed/cancelled items.
- **Settings** — full `combo-forge.toml` editor for every section with validation, save,
  reload, reset and environment-override detection.
- **Tools** — explain a line, extract an archive, pick a free port, selftest and benchmark.
- **Logs** — live tracing stream with level/text filters, follow mode, clear and copy.

`combo-forge gui` opens the same window from the CLI binary. Double-clicking
`combo-forge.exe` in its own console window launches the GUI and hides the console;
`combo-forge --interactive` (`-i`) still opens the terminal console menu. The GUI theme
(dark/light/system) is stored in the SQLite `kv` table. See docs/GUI.md for the full
view reference.

## Portable Windows exe / double-click
The release ships two standalone executables (static MSVC runtime, no installer):
`combo-forge-gui.exe` (native GUI window) and `combo-forge.exe` (CLI + terminal console).
Double-clicking `combo-forge.exe` launches the GUI; from a terminal, running it with no
arguments opens the interactive console menu:

    1) Run pipeline (clean files, folders, globs or archives)
    2) Resume an interrupted run
    3) Watch a folder (interval worker)
    4) Start Telegram bot
    5) Start HTTP API server
    6) Run selftest
    7) Run benchmark
    8) Show run history
    9) Settings & configuration
   10) Explain a line
   11) Extract an archive
   12) Pick a free port
    0) Exit

The menu drives the real pipeline, store, bot and API server; settings can be edited
and saved to `combo-forge.toml` from option 9. When the console menu is launched in its
own console window it pauses with "Press Enter to exit..." after a command finishes so
the output stays readable (`COMBO_FORGE_NO_PAUSE=1` disables that pause). Running
`combo-forge.exe` with no arguments from a terminal (stdin is a TTY) opens the
interactive console; with piped stdin it prints the help text. Pass `--interactive`
(`-i`) to force the interactive console in any environment, or `gui` to open the GUI.

## One command, everything
    combo-forge run downloads/ big_dump.zip dump.7z archive.rar \
        --output cleaned.txt \
        --email-variants --filter-noise --sort provider \
        --min-strength 30 --workers 8

Inputs can be: single files, folders (walked recursively), globs ("dumps/*.zip"),
.gz/.bz2/.xz/.zst, .tar, .zip, .7z, .rar (nested too — auto-extracted with depth,
entry and byte caps), or piped stdin.

## What makes it "A–Z"
- Scale: mmap + streaming BufReader fallback >2 GiB, bounded channels, N parser threads,
  external merge sort (sort_chunk_lines) so sorting never OOMs.
- Archives: zip, tar, gz, bz2, xz, zstd, 7z, rar (unrar/7z CLI with timeout), recursion
  depth 6, 2M entries, 400 GiB expansion cap, binary sniff-and-skip. 7z extraction is
  confined: absolute and `..` entry names are rejected and every destination is checked
  against the extraction root.
- Parsing: URL/www./user:pass@host stripping, leading `host:user:pass` prefixes
  (e.g. `app.example.com:user:pass` or `app.example.com:email:pass`, with optional
  port) stripped to `user:pass`, ": | ; TAB ," delimiter auto-detect,
  UTF-16/BOM, unicode ZW/BOM strip, colon passwords, metadata junk rejection
  (Profile:Default), custom regex mode, include/exclude regex. Email expansion:
  `--email-variants` adds common email domains for bare `username:password` lines;
  `--email-variants-all` adds them for every line and expands existing email logins
  (keeping the original when its domain is not one of the common domains).
- Filters: domain block/allow (matched on the email domain), source-host allow/block,
  noise keywords, pw length/digit/upper/symbol, 0–100 strength gate, length bounds.
- Dedupe: exact / case-insensitive / login / login-ci / email-fold (gmail dots, +tags,
  alias domains); memory, SQLite or bloom backend; first/last policy.
- Output: txt, csv, json, jsonl, sqlite, html; atomic temp+rename; sharding
  (--chunk-lines); stdout (report goes to stderr when credentials go to stdout).
- Durable: checkpoint file next to output; `combo-forge resume` replays dedupe state
  and skips fingerprinted sources; SQLite runs/credentials/history. Resume is rejected
  when sorting, sampling or `duplicate_policy=last` is enabled.
- Telegram: documents + pasted text, live or interval mode, dedupe by sha256, retries,
  chat commands /status /stats /interval /mode /run /cancel.
- API: `serve` on a probed non-standard port: /health /api/status /api/runs
  /api/credentials /api/run /api/cancel (optional Bearer token).
- Parallax: `explain` traces any line; `ports` picks a free port; `history` shows runs.
- GUI: native egui/eframe desktop app covering every feature (see docs/GUI.md).

## Telegram live pipeline (X minutes)
1. Create a bot with @BotFather -> token.
2. export COMBO_FORGE_TG_TOKEN=123:abc (or telegram.token in config);
   optional COMBO_FORGE_TG_CHATS=111,-100222 (malformed ids are a startup error).
3. combo-forge bot   (mode "both": files are processed the moment they arrive AND the
   interval worker sweeps pending items every interval_secs; /interval 120 changes it
   at runtime).
4. Each document/text message -> spool dir -> archive auto-extract -> pipeline ->
   spool/processed/<inbox_id>_<name>_cleaned.txt + SQLite credentials rows; bot replies stats.
5. Interrupted jobs are retried (5 attempts), identical files (sha256) are ignored,
   pending/processing/failed counts are in /status. /cancel stops the active run after
   the current batch; cancelled items are retried by /run.

## HTTP API (custom port)
`combo-forge serve` binds server.preferred_port (default 27431) or the next free port
in 18000–31999 that isn't reserved (3000, 8080, 3306, 6379, 27017, 8567 ...).

    curl http://127.0.0.1:27431/health
    curl -H "Authorization: Bearer $TOKEN" -X POST http://127.0.0.1:27431/api/run \
         -H 'content-type: application/json' -d '{"inputs":["telegram/dump.zip"],"label":"api"}'

## Resume
    combo-forge run huge.zip -o out.txt
    combo-forge resume huge.zip -o out.txt

Same options, skips completed sources, reloads dedupe from out.txt.
