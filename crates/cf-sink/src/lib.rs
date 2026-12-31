use cf_core::metrics::Stats;
use cf_core::model::{provider_of, split_entry, OutputFormat};
use cf_core::{CfError, Result};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub trait Sink: Send {
    fn write_lines(&mut self, lines: &[String]) -> Result<()>;
    fn finish(&mut self, stats: &Stats) -> Result<()>;
}

#[derive(Debug, Clone)]
pub struct SinkOptions {
    pub append: bool,
    pub html_preview_lines: usize,
    pub sqlite_table: String,
    pub run_label: String,
}

impl Default for SinkOptions {
    fn default() -> Self {
        Self {
            append: false,
            html_preview_lines: 500,
            sqlite_table: "credentials".to_string(),
            run_label: "dataset".to_string(),
        }
    }
}

fn temp_sibling(path: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let mut s = path.as_os_str().to_os_string();
    s.push(format!(".tmp.{}.{}", std::process::id(), n));
    PathBuf::from(s)
}

fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

pub struct TxtSink {
    tmp: PathBuf,
    final_path: PathBuf,
    w: Option<BufWriter<File>>,
    rename: bool,
}

impl TxtSink {
    pub fn new(path: &Path, append: bool) -> Result<Self> {
        ensure_parent(path)?;
        if append {
            let f = OpenOptions::new().create(true).append(true).open(path)?;
            Ok(Self {
                tmp: path.to_path_buf(),
                final_path: path.to_path_buf(),
                w: Some(BufWriter::with_capacity(1 << 20, f)),
                rename: false,
            })
        } else {
            let tmp = temp_sibling(path);
            let f = File::create(&tmp)?;
            Ok(Self {
                tmp,
                final_path: path.to_path_buf(),
                w: Some(BufWriter::with_capacity(1 << 20, f)),
                rename: true,
            })
        }
    }
}

impl Sink for TxtSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.w.as_mut().ok_or_else(|| CfError::Sink("txt sink closed".into()))?;
        for l in lines {
            w.write_all(l.as_bytes())?;
            w.write_all(b"\n")?;
        }
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            w.flush()?;
            drop(w);
        }
        if self.rename {
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub struct CsvSink {
    tmp: PathBuf,
    final_path: PathBuf,
    w: Option<BufWriter<File>>,
    append: bool,
}

impl CsvSink {
    pub fn new(path: &Path, append: bool) -> Result<Self> {
        ensure_parent(path)?;
        let exists_nonempty = path.exists() && fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false);
        let tmp = temp_sibling(path);
        let f = if append {
            OpenOptions::new().create(true).append(true).open(path)?
        } else {
            File::create(&tmp)?
        };
        let mut s = Self {
            tmp,
            final_path: path.to_path_buf(),
            w: Some(BufWriter::with_capacity(1 << 20, f)),
            append,
        };
        if !(append && exists_nonempty) {
            if let Some(w) = s.w.as_mut() {
                w.write_all(b"login,password,provider,strength\n")?;
            }
        }
        Ok(s)
    }
}

impl Sink for CsvSink {
    // FIX: previous version had dead placeholder lines; cleaned.
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.w.as_mut().ok_or_else(|| CfError::Sink("csv sink closed".into()))?;
        for l in lines {
            let (login, pw) = split_entry(l);
            let row = format!(
                "{},{},{},{}\n",
                csv_field(login),
                csv_field(pw),
                csv_field(&provider_of(login)),
                cf_sink_strength(pw)
            );
            w.write_all(row.as_bytes())?;
        }
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            w.flush()?;
            drop(w);
        }
        if !self.append {
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

/// Self-contained strength copy (keeps cf-sink free of cf-parse dependency cycles).
/// Mirrors `cf_parse::strength::score` including common-pattern, repeat-run and sequence penalties.
pub fn cf_sink_strength(pw: &str) -> u32 {
    const COMMON_PATTERNS: [&str; 16] = [
        "password", "123456", "qwerty", "letmein", "admin", "welcome", "iloveyou", "abc123", "111111",
        "dragon", "monkey", "sunshine", "princess", "football", "master", "changeme",
    ];
    fn has_repeat_run(chars: &[char], run: usize) -> bool {
        if chars.len() < run {
            return false;
        }
        let mut streak = 1usize;
        for i in 1..chars.len() {
            if chars[i] == chars[i - 1] {
                streak += 1;
                if streak >= run {
                    return true;
                }
            } else {
                streak = 1;
            }
        }
        false
    }
    if pw.is_empty() {
        return 0;
    }
    let chars: Vec<char> = pw.chars().collect();
    let l = chars.len() as i32;
    let mut sc = l.min(16) * 3;
    let cls = [
        chars.iter().any(|c| c.is_ascii_lowercase()),
        chars.iter().any(|c| c.is_ascii_uppercase()),
        chars.iter().any(|c| c.is_ascii_digit()),
        chars.iter().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .iter()
    .filter(|b| **b)
    .count() as i32;
    sc += cls * 8;
    let mut set = std::collections::HashSet::new();
    for c in &chars {
        set.insert(*c);
    }
    sc += ((set.len() as f32 / l.max(1) as f32) * 20.0) as i32;
    let low = pw.to_ascii_lowercase();
    if COMMON_PATTERNS.iter().any(|p| low.contains(p)) {
        sc -= 25;
    }
    if has_repeat_run(&chars, 4) {
        sc -= 10;
    }
    if low.contains("0123") || low.contains("1234") || low.contains("2345") || low.contains("abcd") || low.contains("qwer") {
        sc -= 10;
    }
    if l < 8 {
        sc -= 20;
    }
    if l >= 20 {
        sc += 6;
    }
    sc.clamp(0, 100) as u32
}

#[derive(serde::Serialize)]
struct JsonRec<'a> {
    login: &'a str,
    password: &'a str,
    provider: String,
    strength: u32,
}

pub struct JsonSink {
    tmp: PathBuf,
    final_path: PathBuf,
    w: Option<BufWriter<File>>,
    first: bool,
    append: bool,
}

impl JsonSink {
    pub fn new(path: &Path, append: bool) -> Result<Self> {
        ensure_parent(path)?;
        let exists_nonempty = path.exists() && fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false);
        let tmp = temp_sibling(path);
        let f = if append && exists_nonempty {
            OpenOptions::new().append(true).open(path)?
        } else {
            File::create(&tmp)?
        };
        let mut w = BufWriter::with_capacity(1 << 20, f);
        let mut first = true;
        if !append || !exists_nonempty {
            w.write_all(b"[\n")?;
        } else {
            first = false;
        }
        Ok(Self { tmp, final_path: path.to_path_buf(), w: Some(w), first, append })
    }
}

impl Sink for JsonSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.w.as_mut().ok_or_else(|| CfError::Sink("json sink closed".into()))?;
        for l in lines {
            let (login, pw) = split_entry(l);
            let rec = JsonRec {
                login,
                password: pw,
                provider: provider_of(login),
                strength: cf_sink_strength(pw),
            };
            let text = serde_json::to_string(&rec)?;
            if !self.first {
                w.write_all(b",\n")?;
            }
            self.first = false;
            w.write_all(text.as_bytes())?;
        }
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            w.write_all(b"\n]\n")?;
            w.flush()?;
            drop(w);
        }
        if !self.append {
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

pub struct JsonlSink {
    tmp: PathBuf,
    final_path: PathBuf,
    w: Option<BufWriter<File>>,
    append: bool,
}

impl JsonlSink {
    pub fn new(path: &Path, append: bool) -> Result<Self> {
        ensure_parent(path)?;
        let tmp = temp_sibling(path);
        let f = if append {
            OpenOptions::new().create(true).append(true).open(path)?
        } else {
            File::create(&tmp)?
        };
        Ok(Self { tmp, final_path: path.to_path_buf(), w: Some(BufWriter::with_capacity(1 << 20, f)), append })
    }
}

impl Sink for JsonlSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.w.as_mut().ok_or_else(|| CfError::Sink("jsonl sink closed".into()))?;
        for l in lines {
            let (login, pw) = split_entry(l);
            let rec = JsonRec {
                login,
                password: pw,
                provider: provider_of(login),
                strength: cf_sink_strength(pw),
            };
            w.write_all(serde_json::to_string(&rec)?.as_bytes())?;
            w.write_all(b"\n")?;
        }
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            w.flush()?;
            drop(w);
        }
        if !self.append {
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

fn safe_table(name: &str) -> String {
    let t: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    if t.is_empty() {
        "credentials".to_string()
    } else {
        t
    }
}

pub struct SqliteSink {
    conn: rusqlite::Connection,
    table: String,
    tmp: PathBuf,
    final_path: PathBuf,
    append: bool,
}

impl SqliteSink {
    pub fn new(path: &Path, append: bool, table: &str) -> Result<Self> {
        ensure_parent(path)?;
        let tmp = temp_sibling(path);
        let real = if append { path.to_path_buf() } else { tmp.clone() };
        let conn = rusqlite::Connection::open(&real).map_err(|e| CfError::Sink(format!("sqlite open: {e}")))?;
        let t = safe_table(table);
        let sql = format!(
            "CREATE TABLE IF NOT EXISTS {t} (login TEXT, password TEXT, provider TEXT, strength INTEGER); \
             CREATE INDEX IF NOT EXISTS idx_{t}_login ON {t}(login);"
        );
        conn.execute_batch(&sql).map_err(|e| CfError::Sink(format!("sqlite schema: {e}")))?;
        Ok(Self { conn, table: t, tmp, final_path: path.to_path_buf(), append })
    }
}

impl Sink for SqliteSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let sql = format!("INSERT INTO {} (login, password, provider, strength) VALUES (?1, ?2, ?3, ?4)", self.table);
        let tx = self.conn.unchecked_transaction().map_err(|e| CfError::Sink(e.to_string()))?;
        {
            let mut stmt = tx.prepare(&sql).map_err(|e| CfError::Sink(e.to_string()))?;
            for l in lines {
                let (login, pw) = split_entry(l);
                stmt.execute(rusqlite::params![login, pw, provider_of(login), cf_sink_strength(pw) as i64])
                    .map_err(|e| CfError::Sink(format!("sqlite insert: {e}")))?;
            }
        }
        tx.commit().map_err(|e| CfError::Sink(e.to_string()))?;
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        if !self.append {
            let placeholder = rusqlite::Connection::open_in_memory().map_err(|e| CfError::Sink(e.to_string()))?;
            drop(std::mem::replace(&mut self.conn, placeholder));
            fs::rename(&self.tmp, &self.final_path)?;
        }
        Ok(())
    }
}

pub fn html_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

pub struct HtmlSink {
    tmp: PathBuf,
    final_path: PathBuf,
    body_path: PathBuf,
    body: Option<BufWriter<File>>,
    label: String,
}

impl HtmlSink {
    pub fn new(path: &Path, label: &str) -> Result<Self> {
        ensure_parent(path)?;
        let tmp = temp_sibling(path);
        let mut bp = tmp.as_os_str().to_os_string();
        bp.push(".body");
        let body_path = PathBuf::from(bp);
        let body = BufWriter::with_capacity(1 << 20, File::create(&body_path)?);
        Ok(Self { tmp, final_path: path.to_path_buf(), body_path, body: Some(body), label: label.to_string() })
    }
}

impl Sink for HtmlSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        let w = self.body.as_mut().ok_or_else(|| CfError::Sink("html sink closed".into()))?;
        for l in lines {
            w.write_all(html_escape(l).as_bytes())?;
            w.write_all(b"\n")?;
        }
        Ok(())
    }
    fn finish(&mut self, stats: &Stats) -> Result<()> {
        if let Some(mut w) = self.body.take() {
            w.flush()?;
            drop(w);
        }
        let mut out = BufWriter::new(File::create(&self.tmp)?);
        let hist = &stats.strength_counts;
        let total: u64 = hist.iter().sum::<u64>().max(1);
        let names = ["weak", "fair", "strong", "elite"];
        let mut bars = String::new();
        for i in 0..4 {
            let pct = (hist[i] as f64 / total as f64 * 100.0) as u32;
            bars.push_str(&format!(
                "<div class='bar'><span>{}</span><i style='width:{}%'></i><b>{}</b></div>\n",
                names[i], pct, hist[i]
            ));
        }
        let head = format!(
            "<!doctype html><html><head><meta charset='utf-8'><title>combo-forge — {label}</title>\
<style>body{{font:14px/1.5 -apple-system,Segoe UI,Roboto,sans-serif;background:#14161c;color:#e6e6e6;margin:28px}}\
h1{{font-size:20px;margin:0 0 6px}} .muted{{color:#9aa4b2}} table{{border-collapse:collapse}}\
td,th{{text-align:left;padding:4px 18px 4px 0;font-weight:400}} th{{color:#9aa4b2}}\
.bar{{display:flex;align-items:center;gap:10px;margin:3px 0}} .bar span{{width:56px;color:#9aa4b2}}\
.bar i{{display:block;height:10px;background:#f2453d;border-radius:5px}} pre{{background:#0d0f13;padding:14px;\
border-radius:8px;overflow:auto;font:12px/1.45 ui-monospace,Consolas,monospace}}</style></head><body>\
<h1>combo-forge report — {label}</h1><p class='muted'>generated {now}</p>\
<table><tr><th>Input lines</th><td>{ti}</td></tr><tr><th>Output lines</th><td>{ol}</td></tr>\
<tr><th>Duplicates removed</th><td>{du}</td></tr><tr><th>Invalid / junk</th><td>{inv}</td></tr>\
<tr><th>Avg strength</th><td>{avg}/100</td></tr><tr><th>Elapsed</th><td>{ms} ms</td></tr></table>\
<h2>Password strength</h2>{bars}<h2>Lines</h2><pre>",
            label = html_escape(&self.label),
            now = cf_core::util::now_iso(),
            ti = stats.total_input,
            ol = stats.output_lines,
            du = stats.duplicates_removed,
            inv = stats.dropped_invalid,
            avg = stats.avg_strength(),
            ms = stats.elapsed_ms,
            bars = bars
        );
        out.write_all(head.as_bytes())?;
        let mut body = File::open(&self.body_path)?;
        std::io::copy(&mut body, &mut out)?;
        out.write_all(b"</pre></body></html>\n")?;
        out.flush()?;
        drop(out);
        let _ = fs::remove_file(&self.body_path);
        fs::rename(&self.tmp, &self.final_path)?;
        Ok(())
    }
}

pub struct StdoutSink {
    w: BufWriter<std::io::Stdout>,
}

impl Default for StdoutSink {
    fn default() -> Self {
        Self { w: BufWriter::new(std::io::stdout()) }
    }
}

impl Sink for StdoutSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        for l in lines {
            self.w.write_all(l.as_bytes())?;
            self.w.write_all(b"\n")?;
        }
        self.w.flush()?;
        Ok(())
    }
    fn finish(&mut self, _stats: &Stats) -> Result<()> {
        self.w.flush()?;
        Ok(())
    }
}

pub struct ShardSink {
    path: PathBuf,
    format: OutputFormat,
    opts: SinkOptions,
    chunk: usize,
    idx: usize,
    cur: Option<Box<dyn Sink>>,
    buf: Vec<String>,
}

impl ShardSink {
    pub fn new(path: &Path, format: OutputFormat, opts: SinkOptions, chunk: usize) -> Self {
        Self { path: path.to_path_buf(), format, opts, chunk: chunk.max(1), idx: 0, cur: None, buf: Vec::new() }
    }
    fn shard_path(&self) -> PathBuf {
        let stem = self.path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
        let ext = self.path.extension().and_then(|s| s.to_str()).unwrap_or(self.format.ext());
        let dir = self.path.parent().unwrap_or_else(|| Path::new("."));
        dir.join(format!("{}_{:04}.{}", stem, self.idx + 1, ext))
    }
    fn roll(&mut self) -> Result<()> {
        if let Some(mut s) = self.cur.take() {
            s.finish(&Stats::default())?;
        }
        let p = self.shard_path();
        self.idx += 1;
        let mut o = self.opts.clone();
        o.append = false;
        self.cur = Some(create_sink(&p, self.format, &o)?);
        if !self.buf.is_empty() {
            let lines = std::mem::take(&mut self.buf);
            if let Some(s) = self.cur.as_mut() {
                s.write_lines(&lines)?;
            }
        }
        Ok(())
    }
}

impl Sink for ShardSink {
    fn write_lines(&mut self, lines: &[String]) -> Result<()> {
        for l in lines {
            self.buf.push(l.clone());
            if self.buf.len() >= self.chunk {
                self.roll()?;
            }
        }
        Ok(())
    }
    fn finish(&mut self, stats: &Stats) -> Result<()> {
        if self.cur.is_none() || !self.buf.is_empty() {
            self.roll()?;
        }
        if let Some(mut s) = self.cur.take() {
            s.finish(stats)?;
        }
        Ok(())
    }
}

pub fn create_sink(path: &Path, format: OutputFormat, opts: &SinkOptions) -> Result<Box<dyn Sink>> {
    let append = opts.append && format.supports_append();
    let sink: Box<dyn Sink> = match format {
        OutputFormat::Txt => Box::new(TxtSink::new(path, append)?),
        OutputFormat::Csv => Box::new(CsvSink::new(path, append)?),
        OutputFormat::Json => Box::new(JsonSink::new(path, append)?),
        OutputFormat::Jsonl => Box::new(JsonlSink::new(path, append)?),
        OutputFormat::Sqlite => Box::new(SqliteSink::new(path, append, &opts.sqlite_table)?),
        OutputFormat::Html => Box::new(HtmlSink::new(path, &opts.run_label)?),
    };
    Ok(sink)
}

pub fn create_sink_with_shards(
    path: &Path,
    format: OutputFormat,
    opts: &SinkOptions,
    chunk_lines: Option<usize>,
) -> Result<Box<dyn Sink>> {
    match chunk_lines {
        Some(n) if n > 0 => {
            if format == OutputFormat::Html {
                return Err(CfError::Sink(
                    "html output does not support sharding (output.chunk_lines)".into(),
                ));
            }
            Ok(Box::new(ShardSink::new(path, format, opts.clone(), n)))
        }
        _ => create_sink(path, format, opts),
    }
}

pub fn read_all_lines_for_resume(path: &Path, mut cb: impl FnMut(&str)) -> Result<u64> {
    let mut f = File::open(path)?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    let text = String::from_utf8_lossy(&buf);
    let mut n = 0u64;
    for line in text.split('\n') {
        let l = line.trim_end_matches('\r');
        if l.is_empty() {
            continue;
        }
        cb(l);
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sink_strength_matches_parser_strength() {
        for pw in ["Password123!", "Zk9!Lm2$", "123456", "aaaaaaaaaaaa", "qwertyuiop", "Tr0ub4dor&3"] {
            assert_eq!(cf_sink_strength(pw), cf_parse::strength::score(pw), "mismatch for {pw}");
        }
    }

    #[test]
    fn html_sharding_is_rejected() {
        let opts = SinkOptions::default();
        let err = create_sink_with_shards(Path::new("out.html"), OutputFormat::Html, &opts, Some(10));
        assert!(err.is_err());
    }
}
