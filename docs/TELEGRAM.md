# Telegram pipeline

## Modes
- live     — document/text processed as soon as it arrives.
- interval — nothing happens until the worker ticks every interval_secs (default 300 = 5 min).
- both     — instant processing + periodic sweep for failures/backlog (default).

Runtime override via chat: /interval 600, /mode interval, /run.
Stored in SQLite kv (tg.interval_secs, tg.mode) so it survives restarts.

## What is accepted
- documents of any type (txt, zip, rar, 7z, tar.gz, ...) — archive auto-extract applies.
- plain text messages containing credential lines (written as message.txt and enqueued).
- slash commands: /start /help /ping /status /stats /interval /mode /run.

## Reliability
- one pipeline run at a time (async mutex) => no competing writers.
- sha256 of every upload: identical file again => "duplicate ignored".
- inbox row status: pending -> processing -> done|failed (max 5 attempts).
- files are moved to <spool>/processed/<name>.src after success; outputs are
  <spool>/processed/<timestamp>_<name>_cleaned.txt.
- bot replies with line counts and elapsed time.

## Access control
telegram.allowed_chat_ids (or COMBO_FORGE_TG_CHATS) — empty means any chat.
Non-listed chats get a denial reply and are ignored.

## Setup
1. @BotFather -> /newbot -> copy the token.
2. export COMBO_FORGE_TG_TOKEN=<token>
3. optional: export COMBO_FORGE_TG_CHATS=111,-100222
4. combo-forge bot
