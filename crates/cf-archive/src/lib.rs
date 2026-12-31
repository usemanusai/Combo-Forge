pub mod external;
pub mod sniff;

use cf_core::config::ArchiveOptions;
use cf_core::metrics::Stats;
use cf_core::{CfError, Result};
use sniff::ArchiveKind;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use walkdir::WalkDir;

#[derive(Debug)]
pub struct Expansion {
    pub leaves: Vec<PathBuf>,
    pub tmp: Option<tempfile::TempDir>,
}

pub struct Expander {
    cfg: ArchiveOptions,
    seq: AtomicU64,
}

pub fn is_archive(kind: ArchiveKind) -> bool {
    !matches!(kind, ArchiveKind::Text | ArchiveKind::Other)
}

fn stem_for_decompressed(src: &Path) -> String {
    let name = src.file_name().and_then(|s| s.to_str()).unwrap_or("blob");
    let low = name.to_ascii_lowercase();
    for ext in [".tgz", ".tbz", ".tbz2", ".txz", ".tzst"] {
        if low.ends_with(ext) {
            let base = &name[..name.len() - ext.len()];
            return format!("{base}.tar");
        }
    }
    match src.file_stem().and_then(|s| s.to_str()) {
        Some(st) if !st.is_empty() => st.to_string(),
        _ => "decompressed.bin".to_string(),
    }
}

impl Expander {
    pub fn new(cfg: ArchiveOptions) -> Self {
        Self { cfg, seq: AtomicU64::new(0) }
    }

    fn next_dir(&self, work: &Path, tag: &str) -> PathBuf {
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        work.join(format!("{tag}-{n:05}"))
    }

    /// Expands a source path; returns text leaves (archives are extracted recursively to disk).
    pub fn expand_source(&self, src: &Path, stats: &mut Stats) -> Result<Expansion> {
        let kind = sniff::sniff_path(src)?;
        match kind {
            ArchiveKind::Text => Ok(Expansion { leaves: vec![src.to_path_buf()], tmp: None }),
            ArchiveKind::Other => {
                if self.cfg.skip_binary || !self.cfg.auto_extract {
                    stats.binary_skipped += 1;
                    Ok(Expansion { leaves: Vec::new(), tmp: None })
                } else {
                    Ok(Expansion { leaves: vec![src.to_path_buf()], tmp: None })
                }
            }
            _ => {
                if !self.cfg.auto_extract {
                    return Err(CfError::Archive(format!(
                        "{} is an archive but archive.auto_extract=false",
                        src.display()
                    )));
                }
                let tmp = match &self.cfg.temp_dir {
                    Some(d) => {
                        fs::create_dir_all(d)?;
                        tempfile::Builder::new().prefix("cf-expand-").tempdir_in(d)?
                    }
                    None => tempfile::Builder::new().prefix("cf-expand-").tempdir()?,
                };
                let mut leaves = Vec::new();
                let mut depth_stats = Stats::default();
                self.expand_into(src, kind, tmp.path(), 0, &mut depth_stats, &mut leaves)?;
                merge_archive_stats(stats, &depth_stats);
                if self.cfg.keep_extracted {
                    let _ = tmp.keep();
                    Ok(Expansion { leaves, tmp: None })
                } else {
                    Ok(Expansion { leaves, tmp: Some(tmp) })
                }
            }
        }
    }

    fn expand_into(
        &self,
        src: &Path,
        kind: ArchiveKind,
        work: &Path,
        depth: usize,
        stats: &mut Stats,
        leaves: &mut Vec<PathBuf>,
    ) -> Result<()> {
        if depth > self.cfg.max_depth {
            return Err(CfError::Archive(format!(
                "archive nesting deeper than {} at {}",
                self.cfg.max_depth,
                src.display()
            )));
        }
        if stats.archive_entries > self.cfg.max_entries {
            return Err(CfError::Archive("archive.max_entries exceeded".into()));
        }
        match kind {
            ArchiveKind::Text => {
                leaves.push(src.to_path_buf());
                Ok(())
            }
            ArchiveKind::Zip => {
                let dest = self.next_dir(work, "zip");
                extract_zip(src, &dest, &self.cfg, stats)?;
                self.walk_extracted(&dest, depth, stats, leaves)
            }
            ArchiveKind::Tar => {
                let dest = self.next_dir(work, "tar");
                extract_tar(src, &dest, &self.cfg, stats)?;
                self.walk_extracted(&dest, depth, stats, leaves)
            }
            ArchiveKind::Gzip | ArchiveKind::Bzip2 | ArchiveKind::Xz | ArchiveKind::Zstd => {
                let dest = self.next_dir(work, "stream");
                fs::create_dir_all(&dest)?;
                let out = dest.join(stem_for_decompressed(src));
                decompress_stream(src, &out, kind)?;
                stats.archives_expanded += 1;
                let out_kind = sniff::sniff_path(&out)?;
                self.expand_into(&out, out_kind, work, depth + 1, stats, leaves)
            }
            ArchiveKind::SevenZip => {
                let dest = self.next_dir(work, "sevenz");
                extract_sevenz(src, &dest, &self.cfg, stats)?;
                self.walk_extracted(&dest, depth, stats, leaves)
            }
            ArchiveKind::Rar => {
                let dest = self.next_dir(work, "rar");
                extract_rar_with_fallback(src, &dest, &self.cfg, stats)?;
                self.walk_extracted(&dest, depth, stats, leaves)
            }
            ArchiveKind::Other => {
                stats.binary_skipped += 1;
                Ok(())
            }
        }
    }

    fn walk_extracted(&self, dir: &Path, depth: usize, stats: &mut Stats, leaves: &mut Vec<PathBuf>) -> Result<()> {
        for entry in WalkDir::new(dir).follow_links(false) {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    stats.errors.push(format!("walk {}: {e}", dir.display()));
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path().to_path_buf();
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    stats.errors.push(format!("stat {}: {e}", p.display()));
                    continue;
                }
            };
            if meta.len() > self.cfg.max_single_file_bytes {
                stats.errors.push(format!(
                    "skipping {} ({} bytes > max_single_file_bytes)",
                    p.display(),
                    meta.len()
                ));
                continue;
            }
            stats.archive_bytes += meta.len();
            if stats.archive_bytes > self.cfg.max_expanded_bytes {
                return Err(CfError::Archive("archive.max_expanded_bytes exceeded".into()));
            }
            let k = sniff::sniff_path(&p)?;
            if k == ArchiveKind::Text {
                leaves.push(p);
            } else if k == ArchiveKind::Other {
                stats.binary_skipped += 1;
            } else {
                self.expand_into(&p, k, dir, depth + 1, stats, leaves)?;
            }
        }
        Ok(())
    }
}

fn merge_archive_stats(dst: &mut Stats, src: &Stats) {
    dst.archives_expanded += src.archives_expanded;
    dst.archive_entries += src.archive_entries;
    dst.archive_bytes += src.archive_bytes;
    dst.binary_skipped += src.binary_skipped;
    for e in &src.errors {
        if dst.errors.len() < 200 {
            dst.errors.push(e.clone());
        }
    }
}

fn check_entry_caps(cfg: &ArchiveOptions, stats: &Stats, extra: u64) -> Result<()> {
    if stats.archive_entries + extra > cfg.max_entries {
        return Err(CfError::Archive("archive.max_entries exceeded".into()));
    }
    if stats.archive_bytes + extra > cfg.max_expanded_bytes {
        return Err(CfError::Archive("archive.max_expanded_bytes exceeded".into()));
    }
    Ok(())
}

fn extract_zip(src: &Path, dest: &Path, cfg: &ArchiveOptions, stats: &mut Stats) -> Result<()> {
    fs::create_dir_all(dest)?;
    let file = File::open(src)?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| CfError::Archive(format!("zip {}: {e}", src.display())))?;
    let n = zip.len();
    let mut total: u64 = 0;
    for i in 0..n {
        let f = zip
            .by_index(i)
            .map_err(|e| CfError::Archive(format!("zip entry {} of {}: {e}", i, src.display())))?;
        total = total.saturating_add(f.size());
        check_entry_caps(cfg, stats, 1)?;
        if total > cfg.max_expanded_bytes {
            return Err(CfError::Archive(format!(
                "zip {} expands to more than max_expanded_bytes",
                src.display()
            )));
        }
    }
    drop(zip);
    let file = File::open(src)?;
    let mut zip = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| CfError::Archive(format!("zip reopen {}: {e}", src.display())))?;
    zip.extract(dest)
        .map_err(|e| CfError::Archive(format!("zip extract {}: {e}", src.display())))?;
    stats.archive_entries += n as u64;
    stats.archives_expanded += 1;
    stats.archive_bytes += total;
    Ok(())
}

fn extract_tar(src: &Path, dest: &Path, cfg: &ArchiveOptions, stats: &mut Stats) -> Result<()> {
    fs::create_dir_all(dest)?;
    let file = File::open(src)?;
    let mut ar = tar::Archive::new(BufReader::new(file));
    let entries = ar
        .entries()
        .map_err(|e| CfError::Archive(format!("tar {}: {e}", src.display())))?;
    for entry in entries {
        let mut e = entry.map_err(|er| CfError::Archive(format!("tar entry {}: {er}", src.display())))?;
        let etype = e.header().entry_type();
        if !etype.is_file() {
            continue;
        }
        let size = e.header().size().unwrap_or(0);
        if size > cfg.max_single_file_bytes {
            continue;
        }
        check_entry_caps(cfg, stats, 1)?;
        stats.archive_entries += 1;
        stats.archive_bytes += size;
        e.unpack_in(dest)
            .map_err(|err| CfError::Archive(format!("tar unpack {}: {err}", src.display())))?;
    }
    stats.archives_expanded += 1;
    Ok(())
}

fn decompress_stream(src: &Path, dest: &Path, kind: ArchiveKind) -> Result<()> {
    let input = BufReader::with_capacity(1 << 20, File::open(src)?);
    let out = File::create(dest)?;
    let mut w = BufWriter::with_capacity(1 << 20, out);
    match kind {
        ArchiveKind::Gzip => {
            let mut r = flate2::read::MultiGzDecoder::new(input);
            std::io::copy(&mut r, &mut w)?;
        }
        ArchiveKind::Bzip2 => {
            let mut r = bzip2::read::BzDecoder::new(input);
            std::io::copy(&mut r, &mut w)?;
        }
        ArchiveKind::Xz => {
            let mut r = xz2::read::XzDecoder::new(input);
            std::io::copy(&mut r, &mut w)?;
        }
        ArchiveKind::Zstd => {
            let mut r = zstd::stream::read::Decoder::new(input)
                .map_err(|e| CfError::Archive(format!("zstd {}: {e}", src.display())))?;
            std::io::copy(&mut r, &mut w)?;
        }
        _ => return Err(CfError::Archive(format!("not a stream format: {:?}", kind))),
    }
    w.flush()?;
    Ok(())
}

fn extract_sevenz(src: &Path, dest: &Path, cfg: &ArchiveOptions, stats: &mut Stats) -> Result<()> {
    fs::create_dir_all(dest)?;
    let root = dest.canonicalize()?;
    let mut entries: u64 = 0;
    let mut bytes: u64 = 0;
    let mut failure: Option<String> = None;
    let res = sevenz_rust::decompress_file_with_extract_fn(src, dest, |entry, reader, _dest_path| {
        let name = entry.name();
        let rel = Path::new(name);
        let unsafe_name = rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)));
        if unsafe_name {
            failure = Some(format!("unsafe entry path: {name}"));
            return Err(sevenz_rust::Error::other("unsafe entry path"));
        }
        let target = dest.join(rel);
        if entry.is_directory() {
            fs::create_dir_all(&target).map_err(sevenz_rust::Error::io)?;
            return Ok(true);
        }
        entries += 1;
        if entries > cfg.max_entries {
            failure = Some("archive.max_entries exceeded".into());
            return Err(sevenz_rust::Error::other("archive.max_entries exceeded"));
        }
        if entry.size() > cfg.max_single_file_bytes {
            failure = Some(format!("entry {name} exceeds max_single_file_bytes"));
            return Err(sevenz_rust::Error::other("entry exceeds max_single_file_bytes"));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(sevenz_rust::Error::io)?;
            let canon_parent = parent.canonicalize().map_err(sevenz_rust::Error::io)?;
            if !canon_parent.starts_with(&root) {
                failure = Some(format!("entry escapes extraction directory: {name}"));
                return Err(sevenz_rust::Error::other("entry escapes extraction directory"));
            }
        }
        let remaining = cfg.max_expanded_bytes.saturating_sub(bytes);
        let mut limited = (&mut *reader).take(remaining.saturating_add(1));
        let mut file = File::create(&target).map_err(sevenz_rust::Error::io)?;
        let written = std::io::copy(&mut limited, &mut file).map_err(sevenz_rust::Error::io)?;
        if written > remaining {
            let _ = fs::remove_file(&target);
            failure = Some("archive.max_expanded_bytes exceeded".into());
            return Err(sevenz_rust::Error::other("archive.max_expanded_bytes exceeded"));
        }
        bytes += written;
        Ok(true)
    });
    if let Some(msg) = failure {
        return Err(CfError::Archive(format!("7z {}: {msg}", src.display())));
    }
    res.map_err(|e| CfError::Archive(format!("7z {}: {e}", src.display())))?;
    stats.archive_entries += entries;
    stats.archives_expanded += 1;
    stats.archive_bytes += bytes;
    Ok(())
}

fn extract_rar_with_fallback(src: &Path, dest: &Path, cfg: &ArchiveOptions, stats: &mut Stats) -> Result<()> {
    fs::create_dir_all(dest)?;
    let before = dir_file_count(dest);
    match external::extract_rar(src, dest, cfg.external_timeout_secs) {
        Ok(()) => {}
        Err(e) => {
            // fallback: 7zip may handle rar5 where unrar is missing
            if let Err(e2) = external::extract_7z_cli(src, dest, cfg.external_timeout_secs) {
                return Err(CfError::Archive(format!(
                    "rar {}: {e}; fallback 7z: {e2}",
                    src.display()
                )));
            }
        }
    }
    let after = dir_file_count(dest);
    stats.archive_entries += after.saturating_sub(before);
    stats.archives_expanded += 1;
    let bytes = dir_size(dest);
    if bytes > cfg.max_expanded_bytes {
        return Err(CfError::Archive("rar extraction exceeded max_expanded_bytes".into()));
    }
    stats.archive_bytes += bytes;
    Ok(())
}

fn dir_size(dir: &Path) -> u64 {
    WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok().map(|m| m.len()))
        .sum()
}

fn dir_file_count(dir: &Path) -> u64 {
    WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .count() as u64
}

/// Utility: explicit archive expansion used by `combo-forge archive`.
pub fn expand_archive_to_dir(src: &Path, out_dir: &Path) -> Result<Stats> {
    let cfg = ArchiveOptions { keep_extracted: true, ..ArchiveOptions::default() };
    let exp = Expander::new(cfg);
    let mut stats = Stats::default();
    let kind = sniff::sniff_path(src)?;
    if !is_archive(kind) {
        return Err(CfError::Archive(format!("{} is not an archive", src.display())));
    }
    fs::create_dir_all(out_dir)?;
    let mut leaves = Vec::new();
    exp.expand_into(src, kind, out_dir, 0, &mut stats, &mut leaves)?;
    stats.output_lines = leaves.len() as u64;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_7z(path: &Path, name: &str, data: &[u8]) {
        let mut entry = sevenz_rust::SevenZArchiveEntry::new();
        entry.name = name.to_string();
        entry.has_stream = true;
        entry.size = data.len() as u64;
        let mut w = sevenz_rust::SevenZWriter::create(path).unwrap();
        w.push_archive_entry(entry, Some(Cursor::new(data.to_vec()))).unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn sevenz_rejects_parent_traversal_entries() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("evil.7z");
        make_7z(&archive, "../escape.txt", b"hello");
        let exp = Expander::new(ArchiveOptions::default());
        let mut stats = Stats::default();
        let err = exp.expand_source(&archive, &mut stats).unwrap_err();
        assert!(err.to_string().contains("unsafe entry path"), "unexpected error: {err}");
        assert!(!dir.path().join("escape.txt").exists());
    }

    #[test]
    fn sevenz_rejects_absolute_entries() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("abs.7z");
        make_7z(&archive, "/tmp/escape-abs.txt", b"hello");
        let exp = Expander::new(ArchiveOptions::default());
        let mut stats = Stats::default();
        let err = exp.expand_source(&archive, &mut stats).unwrap_err();
        assert!(err.to_string().contains("unsafe entry path"), "unexpected error: {err}");
    }

    #[test]
    fn sevenz_extracts_normal_entries() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("ok.7z");
        make_7z(&archive, "nested/creds.txt", b"alice@example.com:pw\n");
        let exp = Expander::new(ArchiveOptions::default());
        let mut stats = Stats::default();
        let expansion = exp.expand_source(&archive, &mut stats).unwrap();
        assert_eq!(expansion.leaves.len(), 1);
        assert!(expansion.leaves[0].ends_with("creds.txt"));
    }
}
