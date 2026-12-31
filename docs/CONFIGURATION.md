# Configuration

Lookup order: --config path -> ./combo-forge.toml -> COMBO_FORGE_CONFIG -> defaults.
Every key is optional; see deploy/config.example.toml.

## Environment overrides
- COMBO_FORGE_WORKERS
- COMBO_FORGE_OUTPUT
- COMBO_FORGE_STORE
- COMBO_FORGE_RECORD
- COMBO_FORGE_LOG
- COMBO_FORGE_PORT
- COMBO_FORGE_API_TOKEN
- COMBO_FORGE_TG_TOKEN (or TELOXIDE_TOKEN)
- COMBO_FORGE_TG_CHATS
- COMBO_FORGE_TG_INTERVAL
- COMBO_FORGE_TG_MODE
- COMBO_FORGE_TG_SPOOL

Domain/keyword/glob lists accept a comma/space string or a TOML array.
Regex fields (include_re, exclude_re, custom_regex) are validated when the Parser
is built; bad patterns fail fast with a named error.

## Notes
- min_len / max_len / min_strength / max_strength use Option semantics in Rust;
  in TOML 0 means "unset" only for sample/limit (see emitter).
- min_pw_len default 1, max_pw_len unset.
- worker count clamped to 1..=32, default = CPU cores.
