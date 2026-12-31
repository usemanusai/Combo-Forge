use cf_core::{CfError, Result};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub fn find_tool(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<OsString> = if cfg!(windows) {
        vec![OsString::from(".exe"), OsString::from("")]
    } else {
        vec![OsString::from("")]
    };
    for dir in std::env::split_paths(&path) {
        for name in names {
            for ext in &exts {
                let mut cand = dir.join(name);
                let mut s = cand.as_os_str().to_os_string();
                s.push(ext);
                cand = PathBuf::from(s);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn run_with_timeout(mut cmd: Command, timeout_secs: u64) -> Result<bool> {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| CfError::Archive(format!("spawn external tool: {e}")))?;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.max(1));
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.success()),
            Ok(None) => {
                if Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CfError::Archive(format!(
                        "external extractor timed out after {timeout_secs}s"
                    )));
                }
                std::thread::sleep(Duration::from_millis(75));
            }
            Err(e) => return Err(CfError::Archive(format!("wait external tool: {e}"))),
        }
    }
}

pub fn extract_rar(src: &Path, dest: &Path, timeout_secs: u64) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    if let Some(unrar) = find_tool(&["unrar", "rar"]) {
        let mut cmd = Command::new(&unrar);
        cmd.arg("x").arg("-o+").arg("-p-").arg("-idq").arg("--").arg(src).arg(format!("{}/", dest.display()));
        if run_with_timeout(cmd, timeout_secs)? {
            return Ok(());
        }
    }
    Err(CfError::Archive("unrar not found or failed".into()))
}

pub fn extract_7z_cli(src: &Path, dest: &Path, timeout_secs: u64) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    for name in ["7zz", "7z", "7za"] {
        if let Some(bin) = find_tool(&[name]) {
            let mut cmd = Command::new(&bin);
            cmd.arg("x").arg("-y").arg("-bd").arg("-p-").arg(format!("-o{}", dest.display())).arg(src);
            if run_with_timeout(cmd, timeout_secs)? {
                return Ok(());
            }
        }
    }
    Err(CfError::Archive("no 7zip-compatible CLI found (install unrar)".into()))
}
