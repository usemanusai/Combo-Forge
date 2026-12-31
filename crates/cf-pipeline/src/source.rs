use cf_core::config::ArchiveOptions;
use cf_core::{CfError, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: PathBuf,
    pub display: String,
    pub size: u64,
}

fn build_globs(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        let g = Glob::new(p).map_err(|e| CfError::Config(format!("bad glob '{p}': {e}")))?;
        b.add(g);
    }
    Ok(Some(b.build().map_err(|e| CfError::Config(e.to_string()))?))
}

fn has_wildcard(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[')
}

fn glob_root(pattern: &str) -> PathBuf {
    let mut p = PathBuf::new();
    for comp in Path::new(pattern).components() {
        let s = comp.as_os_str().to_string_lossy();
        if has_wildcard(&s) {
            break;
        }
        p.push(comp.as_os_str());
    }
    if p.as_os_str().is_empty() {
        PathBuf::from(".")
    } else if p.is_file() {
        p.parent().map(|x| x.to_path_buf()).unwrap_or_else(|| PathBuf::from("."))
    } else {
        p
    }
}

pub fn resolve_sources(inputs: &[String], cfg: &ArchiveOptions) -> Result<Vec<SourceFile>> {
    let include = build_globs(&cfg.include_globs)?;
    let exclude = build_globs(&cfg.exclude_globs)?;
    let mut out: Vec<SourceFile> = Vec::new();
    let mut seen: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();

    let mut push_file = |p: &Path, out: &mut Vec<SourceFile>| {
        let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if !seen.insert(canon.clone()) {
            return;
        }
        let rel = canon.to_string_lossy().to_string();
        let name = canon.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if let Some(ex) = &exclude {
            if ex.is_match(&rel) || ex.is_match(&name) {
                return;
            }
        }
        if let Some(inc) = &include {
            if !(inc.is_match(&rel) || inc.is_match(&name)) {
                return;
            }
        }
        let size = std::fs::metadata(&canon).map(|m| m.len()).unwrap_or(0);
        out.push(SourceFile { path: canon, display: rel, size });
    };

    for raw in inputs {
        if raw == "-" {
            return Err(CfError::Config("stdin '-' must be spooled to a temp file by the caller".into()));
        }
        if has_wildcard(raw) {
            let pat_norm = raw.strip_prefix("./").unwrap_or(raw);
            let glob = Glob::new(pat_norm).map_err(|e| CfError::Config(format!("bad glob '{raw}': {e}")))?;
            let root = glob_root(pat_norm);
            let matcher = glob.compile_matcher();
            for entry in WalkDir::new(&root).follow_links(false) {
                let e = entry.map_err(|e| CfError::Config(format!("walk {}: {e}", root.display())))?;
                if !e.file_type().is_file() {
                    continue;
                }
                let path = e.path();
                let rel = path.strip_prefix(".").unwrap_or(path);
                if matcher.is_match(rel) || matcher.is_match(path) {
                    push_file(path, &mut out);
                }
            }
            continue;
        }
        let p = Path::new(raw);
        if p.is_dir() {
            for entry in WalkDir::new(p).follow_links(false) {
                let e = entry.map_err(|e| CfError::Config(format!("walk {}: {e}", p.display())))?;
                if e.file_type().is_file() {
                    push_file(e.path(), &mut out);
                }
            }
        } else if p.is_file() {
            push_file(p, &mut out);
        } else {
            return Err(CfError::Config(format!("input not found: {raw}")));
        }
    }
    out.sort_by(|a, b| a.display.cmp(&b.display));
    Ok(out)
}
