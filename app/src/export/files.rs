//! Ways to write files so that a crash or a pulled drive leaves the old file or the new one.

use anyhow::Result;
use std::path::{Path, PathBuf};

pub(crate) fn journal_dir(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("journal")
}

pub(crate) fn sha256_file(p: &Path) -> Result<[u8; 32]> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().into())
}

pub(crate) fn sync_dir(dir: &Path) {
    if let Ok(f) = std::fs::File::open(dir) {
        let _ = f.sync_all();
    }
}

/// Write via a temporary file that is flushed to the device before it replaces `path`.
pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    write_tmp(path, data)?;
    publish_tmp(path)
}

pub(crate) fn tmp_for(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}.tmp_write", path.file_name().unwrap_or_default().to_string_lossy()))
}

pub(crate) fn write_tmp(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    // A new file: one left from before may be a link to somewhere else.
    let tmp = tmp_for(path);
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::File::create_new(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    Ok(())
}

pub(crate) fn publish_tmp(path: &Path) -> Result<()> {
    std::fs::rename(tmp_for(path), path)?;
    if let Some(p) = path.parent() {
        sync_dir(p);
    }
    Ok(())
}

pub(crate) fn hex(b: [u8; 32]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
