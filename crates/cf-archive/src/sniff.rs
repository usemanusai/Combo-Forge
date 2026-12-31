use cf_core::Result;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    Text,
    Zip,
    Gzip,
    Bzip2,
    Xz,
    Zstd,
    SevenZip,
    Rar,
    Tar,
    Other,
}

const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "text", "csv", "tsv", "log", "lst", "list", "combo", "combos", "dat", "json", "jsonl",
    "ndjson", "md", "ini", "cfg", "conf", "yaml", "yml", "xml", "sql", "html", "htm",
];

pub fn sniff_bytes(head: &[u8]) -> ArchiveKind {
    if head.len() >= 4 && head[..4] == [0x50, 0x4b, 0x03, 0x04] {
        return ArchiveKind::Zip;
    }
    if head.len() >= 4 && (head[..4] == [0x50, 0x4b, 0x05, 0x06] || head[..4] == [0x50, 0x4b, 0x07, 0x08]) {
        return ArchiveKind::Zip;
    }
    if head.len() >= 2 && head[0] == 0x1f && head[1] == 0x8b {
        return ArchiveKind::Gzip;
    }
    if head.len() >= 3 && &head[..3] == b"BZh" {
        return ArchiveKind::Bzip2;
    }
    if head.len() >= 6 && head[..6] == [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00] {
        return ArchiveKind::Xz;
    }
    if head.len() >= 4 && head[..4] == [0x28, 0xb5, 0x2f, 0xfd] {
        return ArchiveKind::Zstd;
    }
    if head.len() >= 6 && head[..6] == [0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c] {
        return ArchiveKind::SevenZip;
    }
    if head.len() >= 6 && &head[..6] == b"Rar!\x1a\x07" {
        return ArchiveKind::Rar;
    }
    if head.len() > 262 && &head[257..262] == b"ustar" {
        return ArchiveKind::Tar;
    }
    if cf_parse::engine::looks_textual(head) {
        return ArchiveKind::Text;
    }
    ArchiveKind::Other
}

pub fn sniff_path(path: &Path) -> Result<ArchiveKind> {
    let mut f = std::fs::File::open(path)?;
    let mut head = [0u8; 512];
    let n = f.read(&mut head)?;
    let slice = &head[..n];
    let kind = sniff_bytes(slice);
    if kind != ArchiveKind::Other {
        return Ok(kind);
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "tar" => Ok(ArchiveKind::Tar),
        "zip" | "docx" | "xlsx" | "pptx" | "jar" | "apk" | "epub" => Ok(ArchiveKind::Zip),
        "gz" | "tgz" => Ok(ArchiveKind::Gzip),
        "bz2" | "tbz" | "tbz2" => Ok(ArchiveKind::Bzip2),
        "xz" | "txz" => Ok(ArchiveKind::Xz),
        "zst" | "tzst" => Ok(ArchiveKind::Zstd),
        "7z" => Ok(ArchiveKind::SevenZip),
        "rar" => Ok(ArchiveKind::Rar),
        e if TEXT_EXTENSIONS.contains(&e) => Ok(ArchiveKind::Text),
        _ => Ok(ArchiveKind::Other),
    }
}
