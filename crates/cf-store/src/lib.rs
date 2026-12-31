use cf_core::error::{CfError, Result};
use cf_core::metrics::Stats;
use cf_core::util::now_iso;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const SCHEMA_VERSION: i64 = 1;

pub struct Store {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRow {
    pub id: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub label: String,
    pub status: String,
    pub input_lines: i64,
    pub output_lines: i64,
    pub elapsed_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredRow {
    pub id: i64,
    pub run_id: i64,
    pub login: String,
    pub password: String,
    pub provider: String,
    pub strength: i64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InboxItem {
    pub id: i64,
    pub chat_id: i64,
    pub message_id: i64,
    pub file_id: String,
    pub file_name: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub local_path: String,
    pub status: String,
    pub attempts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRow {
    pub id: i64,
    pub at: String,
    pub label: String,
    pub input_lines: i64,
    pub output_lines: i64,
    pub elapsed_ms: i64,
}

impl Store {
    pub fn open(path: &Path) -> Result<Arc<Store>> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path).map_err(|e| CfError::Store(format!("open {}: {e}", path.display())))?;
        let _: String = conn
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
            .unwrap_or_default();
        conn.execute_batch(
            "PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=8000; PRAGMA foreign_keys=ON;",
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Self::migrate(&conn)?;
        Ok(Arc::new(Store { conn: Mutex::new(conn) }))
    }

    pub fn open_in_memory() -> Result<Arc<Store>> {
        let conn = Connection::open_in_memory().map_err(|e| CfError::Store(e.to_string()))?;
        Self::migrate(&conn)?;
        Ok(Arc::new(Store { conn: Mutex::new(conn) }))
    }

    fn migrate(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                started_at TEXT NOT NULL,
                finished_at TEXT,
                label TEXT NOT NULL,
                status TEXT NOT NULL,
                input_lines INTEGER NOT NULL DEFAULT 0,
                output_lines INTEGER NOT NULL DEFAULT 0,
                elapsed_ms INTEGER NOT NULL DEFAULT 0,
                meta_json TEXT NOT NULL DEFAULT '{}'
             );
             CREATE TABLE IF NOT EXISTS credentials (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                run_id INTEGER NOT NULL,
                login TEXT NOT NULL,
                password TEXT NOT NULL,
                provider TEXT NOT NULL,
                strength INTEGER NOT NULL,
                source TEXT NOT NULL DEFAULT ''
             );
             CREATE INDEX IF NOT EXISTS idx_credentials_login ON credentials(login);
             CREATE INDEX IF NOT EXISTS idx_credentials_run ON credentials(run_id);
             CREATE TABLE IF NOT EXISTS dedupe_keys (
                run_id INTEGER NOT NULL,
                key TEXT NOT NULL,
                PRIMARY KEY (run_id, key)
             );
             CREATE TABLE IF NOT EXISTS telegram_inbox (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                chat_id INTEGER NOT NULL,
                message_id INTEGER NOT NULL,
                file_id TEXT NOT NULL,
                file_name TEXT NOT NULL,
                sha256 TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                local_path TEXT NOT NULL,
                received_at TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                attempts INTEGER NOT NULL DEFAULT 0,
                error TEXT,
                run_id INTEGER,
                UNIQUE (chat_id, message_id)
             );
             CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                at TEXT NOT NULL,
                label TEXT NOT NULL,
                input_lines INTEGER NOT NULL,
                output_lines INTEGER NOT NULL,
                elapsed_ms INTEGER NOT NULL,
                meta_json TEXT NOT NULL DEFAULT '{}'
             );",
        )
        .map_err(|e| CfError::Store(format!("migrate: {e}")))?;
        let cur: i64 = conn
            .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_version", [], |r| r.get(0))
            .unwrap_or(0);
        if cur < SCHEMA_VERSION {
            conn.execute("DELETE FROM schema_version", []).map_err(|e| CfError::Store(e.to_string()))?;
            conn.execute("INSERT INTO schema_version (version) VALUES (?1)", params![SCHEMA_VERSION])
                .map_err(|e| CfError::Store(e.to_string()))?;
        }
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        match self.conn.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        }
    }

    pub fn begin_run(&self, label: &str, meta_json: &str) -> Result<i64> {
        let c = self.lock();
        c.execute(
            "INSERT INTO runs (started_at, label, status, meta_json) VALUES (?1, ?2, 'running', ?3)",
            params![now_iso(), label, meta_json],
        )
        .map_err(|e| CfError::Store(format!("begin_run: {e}")))?;
        Ok(c.last_insert_rowid())
    }

    pub fn finish_run(&self, run_id: i64, status: &str, stats: &Stats) -> Result<()> {
        let c = self.lock();
        c.execute(
            "UPDATE runs SET finished_at=?1, status=?2, input_lines=?3, output_lines=?4, elapsed_ms=?5 WHERE id=?6",
            params![
                now_iso(),
                status,
                stats.total_input as i64,
                stats.output_lines as i64,
                stats.elapsed_ms as i64,
                run_id
            ],
        )
        .map_err(|e| CfError::Store(format!("finish_run: {e}")))?;
        Ok(())
    }

    pub fn insert_credentials(&self, run_id: i64, rows: &[(String, String, i64, String)]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let mut c = self.lock();
        let tx = c.transaction().map_err(|e| CfError::Store(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare("INSERT INTO credentials (run_id, login, password, provider, strength, source) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
                .map_err(|e| CfError::Store(e.to_string()))?;
            for (login, password, strength, provider) in rows {
                stmt.execute(params![run_id, login, password, provider, strength, ""])
                    .map_err(|e| CfError::Store(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn dedupe_insert(&self, run_id: i64, keys: &[String]) -> Result<()> {
        if keys.is_empty() {
            return Ok(());
        }
        let mut c = self.lock();
        let tx = c.transaction().map_err(|e| CfError::Store(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare("INSERT OR IGNORE INTO dedupe_keys (run_id, key) VALUES (?1, ?2)")
                .map_err(|e| CfError::Store(e.to_string()))?;
            for k in keys {
                stmt.execute(params![run_id, k]).map_err(|e| CfError::Store(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn dedupe_contains(&self, run_id: i64, key: &str) -> Result<bool> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT 1 FROM dedupe_keys WHERE run_id=?1 AND key=?2 LIMIT 1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut rows = stmt.query(params![run_id, key]).map_err(|e| CfError::Store(e.to_string()))?;
        Ok(rows.next().map_err(|e| CfError::Store(e.to_string()))?.is_some())
    }

    pub fn record_history(&self, label: &str, stats: &Stats, meta_json: &str, limit: usize) -> Result<()> {
        let c = self.lock();
        c.execute(
            "INSERT INTO history (at, label, input_lines, output_lines, elapsed_ms, meta_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                now_iso(),
                label,
                stats.total_input as i64,
                stats.output_lines as i64,
                stats.elapsed_ms as i64,
                meta_json
            ],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        let limit = limit.max(1) as i64;
        c.execute(
            "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
            params![limit],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn history(&self, limit: usize) -> Result<Vec<HistoryRow>> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT id, at, label, input_lines, output_lines, elapsed_ms FROM history ORDER BY id DESC LIMIT ?1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                Ok(HistoryRow {
                    id: r.get(0)?,
                    at: r.get(1)?,
                    label: r.get(2)?,
                    input_lines: r.get(3)?,
                    output_lines: r.get(4)?,
                    elapsed_ms: r.get(5)?,
                })
            })
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn runs(&self, limit: usize) -> Result<Vec<RunRow>> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT id, started_at, finished_at, label, status, input_lines, output_lines, elapsed_ms FROM runs ORDER BY id DESC LIMIT ?1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                Ok(RunRow {
                    id: r.get(0)?,
                    started_at: r.get(1)?,
                    finished_at: r.get(2)?,
                    label: r.get(3)?,
                    status: r.get(4)?,
                    input_lines: r.get(5)?,
                    output_lines: r.get(6)?,
                    elapsed_ms: r.get(7)?,
                })
            })
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn query_credentials(&self, limit: usize, offset: usize, needle: Option<&str>) -> Result<Vec<CredRow>> {
        self.query_credentials_scoped(None, limit, offset, needle)
    }

    pub fn query_credentials_by_run(
        &self,
        run_id: i64,
        limit: usize,
        offset: usize,
        needle: Option<&str>,
    ) -> Result<Vec<CredRow>> {
        self.query_credentials_scoped(Some(run_id), limit, offset, needle)
    }

    fn query_credentials_scoped(
        &self,
        run_id: Option<i64>,
        limit: usize,
        offset: usize,
        needle: Option<&str>,
    ) -> Result<Vec<CredRow>> {
        let c = self.lock();
        let mut sql = String::from(
            "SELECT id, run_id, login, password, provider, strength, source FROM credentials WHERE 1=1",
        );
        let mut binds: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(id) = run_id {
            sql.push_str(" AND run_id = ?");
            binds.push(Box::new(id));
        }
        if let Some(q) = needle {
            if !q.is_empty() {
                sql.push_str(" AND (login LIKE ? ESCAPE '\\' OR password LIKE ? ESCAPE '\\')");
                let pat = format!(
                    "%{}%",
                    q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
                );
                binds.push(Box::new(pat.clone()));
                binds.push(Box::new(pat));
            }
        }
        sql.push_str(" ORDER BY id DESC LIMIT ? OFFSET ?");
        binds.push(Box::new(limit.max(1) as i64));
        binds.push(Box::new(offset as i64));
        let mut stmt = c.prepare(&sql).map_err(|e| CfError::Store(e.to_string()))?;
        let refs: Vec<&dyn rusqlite::ToSql> = binds.iter().map(|b| b.as_ref()).collect();
        let rows = stmt
            .query_map(refs.as_slice(), |r| {
                Ok(CredRow {
                    id: r.get(0)?,
                    run_id: r.get(1)?,
                    login: r.get(2)?,
                    password: r.get(3)?,
                    provider: r.get(4)?,
                    strength: r.get(5)?,
                    source: r.get(6)?,
                })
            })
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn run_by_id(&self, id: i64) -> Result<Option<RunRow>> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT id, started_at, finished_at, label, status, input_lines, output_lines, elapsed_ms FROM runs WHERE id = ?1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut rows = stmt.query(params![id]).map_err(|e| CfError::Store(e.to_string()))?;
        match rows.next().map_err(|e| CfError::Store(e.to_string()))? {
            Some(r) => Ok(Some(RunRow {
                id: r.get(0).map_err(|e| CfError::Store(e.to_string()))?,
                started_at: r.get(1).map_err(|e| CfError::Store(e.to_string()))?,
                finished_at: r.get(2).map_err(|e| CfError::Store(e.to_string()))?,
                label: r.get(3).map_err(|e| CfError::Store(e.to_string()))?,
                status: r.get(4).map_err(|e| CfError::Store(e.to_string()))?,
                input_lines: r.get(5).map_err(|e| CfError::Store(e.to_string()))?,
                output_lines: r.get(6).map_err(|e| CfError::Store(e.to_string()))?,
                elapsed_ms: r.get(7).map_err(|e| CfError::Store(e.to_string()))?,
            })),
            None => Ok(None),
        }
    }

    pub fn count_credentials(&self, run_id: Option<i64>, needle: Option<&str>) -> Result<i64> {
        let c = self.lock();
        let mut sql = String::from("SELECT COUNT(*) FROM credentials WHERE 1=1");
        let mut binds: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(id) = run_id {
            sql.push_str(" AND run_id = ?");
            binds.push(Box::new(id));
        }
        if let Some(q) = needle {
            if !q.is_empty() {
                sql.push_str(" AND (login LIKE ? ESCAPE '\\' OR password LIKE ? ESCAPE '\\')");
                let pat = format!(
                    "%{}%",
                    q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
                );
                binds.push(Box::new(pat.clone()));
                binds.push(Box::new(pat));
            }
        }
        let refs: Vec<&dyn rusqlite::ToSql> = binds.iter().map(|b| b.as_ref()).collect();
        c.query_row(&sql, refs.as_slice(), |r| r.get(0))
            .map_err(|e| CfError::Store(e.to_string()))
    }

    pub fn run_meta_json(&self, id: i64) -> Result<Option<String>> {
        let c = self.lock();
        let r: std::result::Result<String, rusqlite::Error> =
            c.query_row("SELECT meta_json FROM runs WHERE id = ?1", params![id], |r| r.get(0));
        Ok(r.ok())
    }

    pub fn inbox_list(&self, limit: usize) -> Result<Vec<InboxItem>> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT id, chat_id, message_id, file_id, file_name, sha256, size_bytes, local_path, status, attempts FROM telegram_inbox ORDER BY id DESC LIMIT ?1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                Ok(InboxItem {
                    id: r.get(0)?,
                    chat_id: r.get(1)?,
                    message_id: r.get(2)?,
                    file_id: r.get(3)?,
                    file_name: r.get(4)?,
                    sha256: r.get(5)?,
                    size_bytes: r.get(6)?,
                    local_path: r.get(7)?,
                    status: r.get(8)?,
                    attempts: r.get(9)?,
                })
            })
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn total_credentials(&self) -> Result<i64> {
        let c = self.lock();
        c.query_row("SELECT COUNT(*) FROM credentials", [], |r| r.get(0))
            .map_err(|e| CfError::Store(e.to_string()))
    }

    pub fn total_runs(&self) -> Result<i64> {
        let c = self.lock();
        c.query_row("SELECT COUNT(*) FROM runs", [], |r| r.get(0))
            .map_err(|e| CfError::Store(e.to_string()))
    }

    // ── Telegram inbox ───────────────────────────────────────────────
    pub fn inbox_upsert(
        &self,
        chat_id: i64,
        message_id: i64,
        file_id: &str,
        file_name: &str,
        sha256: &str,
        size_bytes: i64,
        local_path: &str,
    ) -> Result<(i64, bool)> {
        let c = self.lock();
        let existed: Option<i64> = c
            .query_row(
                "SELECT id FROM telegram_inbox WHERE chat_id=?1 AND message_id=?2",
                params![chat_id, message_id],
                |r| r.get(0),
            )
            .ok();
        if let Some(id) = existed {
            return Ok((id, false));
        }
        c.execute(
            "INSERT INTO telegram_inbox (chat_id, message_id, file_id, file_name, sha256, size_bytes, local_path, received_at, status) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending')",
            params![chat_id, message_id, file_id, file_name, sha256, size_bytes, local_path, now_iso()],
        )
        .map_err(|e| CfError::Store(format!("inbox insert: {e}")))?;
        Ok((c.last_insert_rowid(), true))
    }

    pub fn inbox_claim(&self, limit: usize) -> Result<Vec<InboxItem>> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT id, chat_id, message_id, file_id, file_name, sha256, size_bytes, local_path, status, attempts FROM telegram_inbox WHERE status IN ('pending','failed') AND attempts < 5 ORDER BY id ASC LIMIT ?1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                Ok(InboxItem {
                    id: r.get(0)?,
                    chat_id: r.get(1)?,
                    message_id: r.get(2)?,
                    file_id: r.get(3)?,
                    file_name: r.get(4)?,
                    sha256: r.get(5)?,
                    size_bytes: r.get(6)?,
                    local_path: r.get(7)?,
                    status: r.get(8)?,
                    attempts: r.get(9)?,
                })
            })
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| CfError::Store(e.to_string()))?);
        }
        drop(stmt);
        for it in &out {
            c.execute("UPDATE telegram_inbox SET status='processing', attempts=attempts+1 WHERE id=?1", params![it.id])
                .map_err(|e| CfError::Store(e.to_string()))?;
        }
        Ok(out)
    }

    pub fn inbox_claim_id(&self, id: i64) -> Result<bool> {
        let c = self.lock();
        let n = c
            .execute(
                "UPDATE telegram_inbox SET status='processing', attempts=attempts+1 WHERE id=?1 AND status IN ('pending','failed') AND attempts < 5",
                params![id],
            )
            .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(n > 0)
    }

    pub fn inbox_status(&self, id: i64) -> Result<Option<String>> {
        let c = self.lock();
        let r: std::result::Result<String, rusqlite::Error> =
            c.query_row("SELECT status FROM telegram_inbox WHERE id=?1", params![id], |r| r.get(0));
        Ok(r.ok())
    }

    pub fn inbox_mark(&self, id: i64, status: &str, run_id: Option<i64>, error: Option<&str>) -> Result<()> {
        let c = self.lock();
        c.execute(
            "UPDATE telegram_inbox SET status=?1, run_id=COALESCE(?2, run_id), error=?3 WHERE id=?4",
            params![status, run_id, error, id],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn inbox_requeue(&self, id: i64) -> Result<()> {
        let c = self.lock();
        c.execute(
            "UPDATE telegram_inbox SET status='pending', attempts=CASE WHEN attempts>0 THEN attempts-1 ELSE 0 END WHERE id=?1 AND status='processing'",
            params![id],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn inbox_requeue_any(&self, id: i64) -> Result<()> {
        let c = self.lock();
        c.execute(
            "UPDATE telegram_inbox SET status='pending', attempts=0, error=NULL WHERE id=?1",
            params![id],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn inbox_requeue_cancelled(&self) -> Result<usize> {
        let c = self.lock();
        let n = c
            .execute(
                "UPDATE telegram_inbox SET status='pending', attempts=0, error=NULL WHERE status='cancelled'",
                [],
            )
            .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(n)
    }

    pub fn inbox_counts(&self) -> Result<(i64, i64, i64)> {
        let c = self.lock();
        let pending: i64 = c
            .query_row("SELECT COUNT(*) FROM telegram_inbox WHERE status IN ('pending','processing')", [], |r| r.get(0))
            .unwrap_or(0);
        let done: i64 = c
            .query_row("SELECT COUNT(*) FROM telegram_inbox WHERE status IN ('done','duplicate')", [], |r| r.get(0))
            .unwrap_or(0);
        let failed: i64 = c
            .query_row("SELECT COUNT(*) FROM telegram_inbox WHERE status='failed'", [], |r| r.get(0))
            .unwrap_or(0);
        Ok((pending, done, failed))
    }

    pub fn inbox_seen_sha256(&self, sha256: &str) -> Result<bool> {
        let c = self.lock();
        let mut stmt = c
            .prepare("SELECT 1 FROM telegram_inbox WHERE sha256=?1 AND status='done' LIMIT 1")
            .map_err(|e| CfError::Store(e.to_string()))?;
        let mut rows = stmt.query(params![sha256]).map_err(|e| CfError::Store(e.to_string()))?;
        Ok(rows.next().map_err(|e| CfError::Store(e.to_string()))?.is_some())
    }

    // ── kv ───────────────────────────────────────────────────────────
    pub fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        let c = self.lock();
        c.execute(
            "INSERT INTO kv (k, v) VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v",
            params![key, value],
        )
        .map_err(|e| CfError::Store(e.to_string()))?;
        Ok(())
    }

    pub fn kv_get(&self, key: &str) -> Result<Option<String>> {
        let c = self.lock();
        let r: std::result::Result<String, rusqlite::Error> =
            c.query_row("SELECT v FROM kv WHERE k=?1", params![key], |r| r.get(0));
        Ok(r.ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_search_escapes_like_wildcards() {
        let s = Store::open_in_memory().unwrap();
        let id = s.begin_run("t", "{}").unwrap();
        s.insert_credentials(
            id,
            &[
                ("a_b@example.com".into(), "pw1".into(), 40, "example.com".into()),
                ("ab@example.com".into(), "pw2".into(), 40, "example.com".into()),
            ],
        )
        .unwrap();
        let rows = s.query_credentials(10, 0, Some("a_b")).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].login, "a_b@example.com");
    }

    #[test]
    fn credentials_are_filtered_by_run_before_limit() {
        let s = Store::open_in_memory().unwrap();
        let r1 = s.begin_run("one", "{}").unwrap();
        s.insert_credentials(r1, &[("old@example.com".into(), "pw".into(), 40, "example.com".into())]).unwrap();
        let r2 = s.begin_run("two", "{}").unwrap();
        let many: Vec<(String, String, i64, String)> = (0..100)
            .map(|i| (format!("u{i}@example.com"), "pw".into(), 40, "example.com".into()))
            .collect();
        s.insert_credentials(r2, &many).unwrap();
        let rows = s.query_credentials_by_run(r1, 10, 0, None).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].login, "old@example.com");
    }

    #[test]
    fn run_lookup_by_id_and_inbox_claim() {
        let s = Store::open_in_memory().unwrap();
        let id = s.begin_run("lookup", "{}").unwrap();
        assert_eq!(s.run_by_id(id).unwrap().unwrap().label, "lookup");
        assert!(s.run_by_id(id + 999).unwrap().is_none());
        let (iid, ins) = s.inbox_upsert(1, 2, "fid", "x.txt", "sha", 1, "/tmp/x").unwrap();
        assert!(ins);
        assert!(s.inbox_claim_id(iid).unwrap());
        assert!(!s.inbox_claim_id(iid).unwrap());
        assert_eq!(s.inbox_status(iid).unwrap().as_deref(), Some("processing"));
    }
}
