# Architecture

| crate | responsibility |
|---|---|
| cf-core | config structs (TOML/env), errors, Stats, checkpoint, port probing, util (sha256, FNV, SplitMix64) |
| cf-parse | Parser (compiled regex set), unicode cleaner, delimiter sniff/normalizer, token/URL cleaner, validation, strength scorer, email-variant fold, selftest |
| cf-archive | magic-byte sniffing, recursive extractor (zip/tar/gz/bz2/xz/zst/7z/rar), limits & temp workspace |
| cf-sink | Sink trait: Txt (atomic rename/append), Csv, Json, Jsonl, Sqlite, Html, Stdout, ShardSink |
| cf-store | SQLite (WAL): runs, credentials, dedupe_keys, telegram_inbox, kv, history; migrations |
| cf-pipeline | source resolver (dirs/globs), reader (mmap/UTF-16), dedupe backends, external merge sorter, Emitter (filters + dedupe + store + writer), orchestrator (threads + channels + checkpoint), report, watch loop, runner |
| cf-telegram | teloxide dispatcher, document/text download + sha256, inbox worker (interval), commands |
| cf-server | axum JSON API, auth header check, port picker |
| cf-cli | clap subcommands |

## Data flow
    sources -> Expander (disk temp dir) -> reader batches --(bounded)-->
      N Parser workers -> Parsed batches --(bounded)-->
      Emitter thread -> dedupe -> [sorter -> merge] -> Sink
      -> Stats -> SQLite run/history; checkpoint after each source.

## Backpressure
Two bounded crossbeam channels (depth = pipeline.queue_depth). If the sink stalls
(disk slow, SQLite busy), readers block instead of growing RAM. Emitter flushes
every 2048 lines / 4096 credential rows.

## Resume protocol
- Fingerprint per source = sha256(canonical path | size | mtime).
- Checkpoint JSON lives at <output>.ckpt.json with options hash.
- Resume refuses if the options hash changed or the output format can't append.
- Resume preloads the dedupe set from the existing .txt output.
- On success the checkpoint is deleted; on cancel it is rewritten.
