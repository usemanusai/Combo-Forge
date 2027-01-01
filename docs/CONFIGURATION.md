# Configuration

Lookup order: `--config path` -> `COMBO_FORGE_CONFIG` -> `./combo-forge.toml` -> defaults.
`COMBO_FORGE_CONFIG` takes precedence over the local file; if it points at a missing
file, startup uses defaults rather than falling back to `./combo-forge.toml`.
Every key is optional; see deploy/config.example.toml.

## Environment overrides
- COMBO_FORGE_WORKERS (integer >= 1; invalid or zero is a startup error)
- COMBO_FORGE_OUTPUT
- COMBO_FORGE_STORE
- COMBO_FORGE_RECORD
- COMBO_FORGE_LOG
- COMBO_FORGE_PORT (u16; invalid is a startup error)
- COMBO_FORGE_API_TOKEN
- COMBO_FORGE_TG_TOKEN (or TELOXIDE_TOKEN)
- COMBO_FORGE_TG_CHATS (comma-separated chat ids; any malformed entry is a startup error)
- COMBO_FORGE_TG_INTERVAL (seconds; invalid is a startup error)
- COMBO_FORGE_TG_MODE
- COMBO_FORGE_TG_SPOOL

Domain/keyword lists accept a comma/space string or a TOML array. Glob lists
(`archive.include_globs`, `archive.exclude_globs`) preserve each array element
verbatim, including spaces and letter case.
Regex fields (include_re, exclude_re, custom_regex) are validated when the Parser
is built; bad patterns fail fast with a named error.

## Notes
- `sample` and `limit` are optional: omit them to disable sampling/limiting.
  Zero does not mean unset — `sample = 0` samples one item and `limit = 0`
  suppresses output.
- `min_len` / `max_len` / `min_strength` / `max_strength` are optional; omit them
  to disable the bound.
- `min_pw_len` default 1, `max_pw_len` unset.
- Domain filters (`filter_domains`, `allow_domains`) match the domain part after
  `@` of the original login. Generated email variants (`email_variants = true` or
  `email_variants_all = true`) are not re-filtered against these lists.
- Leading host prefixes are stripped before parsing: `host:user:pass` and
  `host:email:pass` lines (including `host:port:user:pass`) become `user:pass`, while
  dotted usernames such as `john.smith:pa:ss:word` keep their colon password. Logins
  that still look like hostnames are never expanded with email domains.
- `email_variants = true` expands bare `username:password` logins into one line per
  common email domain (gmail.com, outlook.com, hotmail.com, yahoo.com, icloud.com,
  aol.com, proton.me, protonmail.com, live.com, msn.com, gmx.com, mail.com, zoho.com,
  yandex.com, fastmail.com, hey.com).
- `email_variants_all = true` expands every credential to those domains using the
  local part of the login. Existing email logins are expanded by replacing their
  domain; the original line is kept when its domain is not one of the common domains.
  When both flags are set, `email_variants_all` wins.
- worker count clamped to 1..=32, default = CPU cores.
- `duplicate_policy` is `first` (default: keep the first occurrence) or `last` (keep the
  last occurrence; earlier entries are replaced at finish). `last` requires buffering
  the deduplicated output and is rejected together with `resume`.
- Empty environment values are ignored; non-empty invalid values fail startup with a
  named error.
- The desktop GUI edits the same `combo-forge.toml` (Settings view) and stores its
  theme preference in the SQLite `kv` table under `gui.theme`.
