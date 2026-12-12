use crate::{Error, model::MAX_DRAFT_BYTES};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

// A valid destination may already be at the filesystem's filename limit.
// Reserve a short sibling atomically, even for simultaneous saves.
fn create_sibling(parent: &Path, target: &Path) -> io::Result<(PathBuf, File)> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(".smi-{}-{id}.tmp", std::process::id()));
        if temporary.file_name() == target.file_name() {
            continue;
        }
        match File::create_new(&temporary) {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

pub(crate) fn save(path: &Path, source: &str) -> Result<(), Error> {
    if path.file_name().is_none() {
        return Err(Error::new("Draft path must name a file"));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| Error::new(format!("Draft directory: {e}")))?;
    let save_error = |e| Error::new(format!("Draft save: {e}"));
    let (temporary, mut file) = create_sibling(parent, path).map_err(save_error)?;
    let result = (|| -> io::Result<()> {
        file.write_all(source.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(save_error)
}

pub(crate) fn load(path: &Path) -> Result<String, Error> {
    let file = File::open(path).map_err(|e| Error::new(format!("Draft open: {e}")))?;
    if file
        .metadata()
        .map_err(|e| Error::new(e.to_string()))?
        .len()
        > MAX_DRAFT_BYTES as u64
    {
        return Err(Error::new("Draft size limit exceeded"));
    }
    let mut source = String::new();
    file.take(MAX_DRAFT_BYTES as u64 + 1)
        .read_to_string(&mut source)
        .map_err(|e| Error::new(format!("Draft read: {e}")))?;
    if source.len() > MAX_DRAFT_BYTES {
        return Err(Error::new("Draft size limit exceeded"));
    }
    Ok(source)
}
