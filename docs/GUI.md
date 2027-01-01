# Desktop GUI

`combo-forge-gui` is the native desktop front end built with egui 0.38 / eframe
(OpenGL renderer, static MSVC runtime on Windows). It drives the same crates as the
CLI and terminal console: `cf-pipeline`, `cf-store`, `cf-parse`, `cf-archive`,
`cf-telegram` and `cf-server`.

## Launching
- `combo-forge-gui.exe` (or `combo-forge-gui`) opens the window directly.
- `combo-forge gui` opens the same window from the CLI binary.
- Double-clicking `combo-forge.exe` in its own console window launches the GUI and
  hides the console window.
- `combo-forge-gui --config <path>` uses a specific configuration file;
  `--version` prints the version.

## Layout
- **Top bar** — application title and version, active task badges (RUNNING, WATCHING,
  BOT, API), theme selector (dark / light / system), unsaved indicator and config path.
- **Left navigation** — Overview, Run pipeline, Watch folder, Telegram bot, HTTP API
  server, Run history, Credentials, Telegram inbox, Settings, Tools, Logs, plus an
  active-task summary.
- **Bottom status bar** — current activity, log line count and a shortcut to Logs.
- **Toast notifications** — bottom-right confirmations and errors that expire after
  five seconds.

## Views
### Quick clean
The default tab mirrors the classic simple form while accepting the full A–Z input
range: **Select Input Files** (multi-select, any file type), **Select Input Folder**,
a manual path/glob entry with Add, drag-and-drop onto the window, a removable input
list, **Select Output Directory**, **Output Filename**, a green progress bar, **Start
Processing** (with Cancel while running) and a **Show Log / Hide Log** toggle. Inputs
can be txt, csv, json, zip, rar, 7z, tar, gz, bz2, xz, zst, folders or globs such as
`dumps/*.zip`. The log shows live "Processed N lines..." updates, the completion line
with the final output path and a one-line summary (input lines, clean combos, output
lines, duplicates, invalid, elapsed). The output filename is pre-filled as
`<input-stem>-cleaned.txt` for a single file or `cleaned.txt` otherwise.
Two checkboxes control email expansion: **Add common email addresses for bare usernames
(username:password)** and **Add common email addresses for ALL lines (expand existing
emails too)**. The tab uses the saved configuration for everything else; every advanced
option lives in Run pipeline.

### Overview
Stat tiles for runs, stored credentials and inbox counts; quick-action buttons; live
progress for an active run with cancel; watcher, bot and API status; recent runs table
(click a row to open it in History); workspace summary; last ten log lines.

### Run pipeline
- Inputs: add files, folders or globs; remove or clear; drag and drop files onto the
  window to append them.
- Options tabs: Output (path, format, sharding, report path, HTML preview lines,
  checkpoint, SQLite table), Parsing (email expansion for bare usernames and for ALL
  lines, noise filter, keywords, URL stripping, delimiter, space pairs, domain and
  source allow/block lists), Filters
  (length bounds, password policy, strength range, include/exclude/custom regex),
  Dedupe (toggle, mode, backend, first/last policy, bloom sizing), Limits & sampling
  (sort, limit, sample, seed), Archives (auto-extract, depth, entry/byte caps, temp
  dir, keep extracted, external timeout, binary skip, include/exclude globs),
  Performance (workers, queue depth, batch lines, sort chunk lines, checkpoint cadence).
- Resume toggle, record-store toggle, reset-from-saved-config, validation errors.
- While running: progress bar (bytes or files), phase, file counts, line counts and a
  Cancel button wired to the pipeline cancel flag.
- After a run: text report, output file list with Open and Open folder shortcuts.

### Watch folder
Input folder, output folder, interval and max rounds; Start/Stop; processed-files table
with file, output, lines, elapsed and status.

### Telegram bot
Token, mode (live / interval / both), interval, spool dir and allowed chat ids;
Start/Stop; chat command reference (`/status`, `/stats`, `/interval`, `/mode`, `/run`,
`/cancel`, `/ping`).

### HTTP API server
Host, preferred port and optional bearer token; Start/Stop; listening URL with copy and
open-in-browser actions; endpoint reference for `/health`, `/api/status`, `/api/runs`,
`/api/runs/{id}`, `/api/credentials`, `/api/run` and `/api/cancel`.

### Run history
Runs and history-log tables with auto refresh; selecting a run shows its metadata,
stored metadata JSON, per-run credentials with search, a shortcut to the credentials
view filtered by run, and CSV export.

### Credentials
Search by login or password, filter by run id, page size and pagination, password
masking, per-row copy of `login:password`, and CSV export of every matching row.

### Telegram inbox
Pending/done/failed counts, item table (chat, file, size, status, attempts, SHA-256),
requeue of a single item, all failed items or all cancelled items, and a shortcut to
open the item's folder.

### Settings
Full `combo-forge.toml` editor for Pipeline, Output, Archive, Store, Server, Telegram
and Logging; Save, Reload from disk, Reset to defaults, Validate, Apply to run form,
and detection of active `COMBO_FORGE_*` environment overrides.

### Tools
Explain a line (parser trace), extract an archive (with stats), pick a free port
(probe + reserved check + apply to API server), selftest (parser + in-memory store) and
benchmark (parser throughput).

### Logs
Live tracing stream with level filter, text filter, follow mode, clear and copy-all.

## Persistence
The selected theme is stored in the SQLite `kv` table under `gui.theme`. All other
settings live in `combo-forge.toml` and are written with the same atomic writer as the
CLI.
