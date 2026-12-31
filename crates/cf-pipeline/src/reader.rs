use cf_core::{CfError, Result};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

pub fn decode_utf16(data: &[u8]) -> String {
    let (le, body) = if data.starts_with(&[0xFF, 0xFE]) {
        (true, &data[2..])
    } else if data.starts_with(&[0xFE, 0xFF]) {
        (false, &data[2..])
    } else {
        (true, data)
    };
    let mut units = Vec::with_capacity(body.len() / 2);
    let mut i = 0usize;
    while i + 1 < body.len() {
        let u = if le {
            u16::from_le_bytes([body[i], body[i + 1]])
        } else {
            u16::from_be_bytes([body[i], body[i + 1]])
        };
        units.push(u);
        i += 2;
    }
    String::from_utf16_lossy(&units)
}

fn is_utf16_bom(head: &[u8]) -> bool {
    head.len() >= 2 && ((head[0] == 0xFF && head[1] == 0xFE) || (head[0] == 0xFE && head[1] == 0xFF))
}

/// Streams every line of a text file through `cb` (UTF-8/16/ANSI, mmap for <= 2 GiB).
pub fn for_each_line<F: FnMut(&str)>(path: &Path, mut cb: F) -> Result<u64> {
    let size = std::fs::metadata(path)?.len();
    if size == 0 {
        return Ok(0);
    }
    let mut f = File::open(path)?;
    let mut head = [0u8; 3];
    let n = f.read(&mut head)?;
    if is_utf16_bom(&head[..n]) {
        drop(f);
        let data = std::fs::read(path)?;
        let text = decode_utf16(&data);
        let mut count = 0u64;
        for line in text.split('\n') {
            let l = line.trim_end_matches('\r');
            cb(l);
            count += 1;
        }
        return Ok(count);
    }
    drop(f);
    if size <= 2 * 1024 * 1024 * 1024 {
        let file = File::open(path)?;
        if let Ok(map) = unsafe { memmap2::Mmap::map(&file) } {
            let data: &[u8] = &map;
            let len = data.len();
            let mut start = 0usize;
            let mut count = 0u64;
            let mut i = 0usize;
            while i < len {
                if data[i] == b'\n' {
                    let mut end = i;
                    if end > start && data[end - 1] == b'\r' {
                        end -= 1;
                    }
                    let line = String::from_utf8_lossy(&data[start..end]);
                    cb(line.as_ref());
                    count += 1;
                    start = i + 1;
                }
                i += 1;
            }
            if start < len {
                let mut end = len;
                if end > start && data[end - 1] == b'\r' {
                    end -= 1;
                }
                let line = String::from_utf8_lossy(&data[start..end]);
                cb(line.as_ref());
                count += 1;
            }
            return Ok(count);
        }
    }
    let mut reader = BufReader::with_capacity(1 << 20, File::open(path)?);
    let mut buf: Vec<u8> = Vec::with_capacity(4096);
    let mut count = 0u64;
    loop {
        buf.clear();
        let read = reader.read_until(b'\n', &mut buf)?;
        if read == 0 {
            break;
        }
        while matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
            buf.pop();
        }
        let line = String::from_utf8_lossy(&buf);
        cb(line.as_ref());
        count += 1;
    }
    Ok(count)
}

pub fn collect_head(path: &Path, max_lines: usize) -> Result<Vec<String>> {
    let mut f = File::open(path)?;
    let mut head = [0u8; 3];
    let n = f.read(&mut head)?;
    if is_utf16_bom(&head[..n]) {
        let data = std::fs::read(path)?;
        let text = decode_utf16(&data);
        return Ok(text.lines().take(max_lines).map(|s| s.to_string()).collect());
    }
    drop(f);
    let mut out = Vec::new();
    let mut reader = BufReader::new(File::open(path)?);
    let mut line = String::new();
    while out.len() < max_lines {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        out.push(line.trim_end_matches(['\n', '\r']).to_string());
    }
    if out.is_empty() {
        return Err(CfError::Parse("empty file".into()));
    }
    Ok(out)
}
