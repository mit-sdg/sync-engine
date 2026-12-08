use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use engine::persistence::{JournalError, JournalLocation};

use crate::codec::Kind;

pub(crate) fn io_error(
    file: &Path,
    operation: &'static str,
    detail: impl ToString,
) -> JournalError {
    JournalError::Io {
        file: file.into(),
        operation,
        detail: detail.to_string(),
    }
}

pub(crate) fn restricted() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.mode(0o600);
    options
}

// The mutation boundaries at which a process or the disk can fail.
pub(crate) trait FileLayer {
    fn write(&self, file: &mut File, bytes: &[u8]) -> io::Result<()>;
    fn sync_data(&self, file: &File) -> io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove(&self, path: &Path) -> io::Result<()>;
    fn sync_directory(&self, directory: &Path) -> io::Result<()>;
}

pub(crate) struct Disk;

impl FileLayer for Disk {
    fn write(&self, file: &mut File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }

    fn sync_data(&self, file: &File) -> io::Result<()> {
        file.sync_data()
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }

    fn sync_directory(&self, directory: &Path) -> io::Result<()> {
        File::open(directory)?.sync_all()
    }
}

pub(crate) fn sync_directory(layer: &dyn FileLayer, directory: &Path) -> Result<(), JournalError> {
    layer
        .sync_directory(directory)
        .map_err(|error| io_error(directory, "sync directory", error))
}

pub(crate) struct Entry {
    pub path: PathBuf,
    pub sequence: u64,
}

impl Entry {
    pub fn at(&self, offset: usize, sequence: u64) -> JournalLocation {
        JournalLocation {
            file: self.path.clone(),
            offset: offset as u64,
            sequence,
        }
    }

    pub fn corrupt(&self, offset: usize, sequence: u64, detail: &'static str) -> JournalError {
        JournalError::Corrupt {
            at: self.at(offset, sequence),
            detail,
        }
    }

    pub fn read(&self) -> Result<Vec<u8>, JournalError> {
        let file = File::open(&self.path).map_err(|error| io_error(&self.path, "open", error))?;
        let size = file
            .metadata()
            .map_err(|error| io_error(&self.path, "stat", error))?
            .len();
        let mut bytes = Vec::new();
        file.take(size)
            .read_to_end(&mut bytes)
            .map_err(|error| io_error(&self.path, "read", error))?;
        Ok(bytes)
    }
}

#[derive(Default)]
pub(crate) struct Catalog {
    pub logs: Vec<Entry>,
    pub snapshots: Vec<Entry>,
}

pub(crate) fn path(directory: &Path, kind: Kind, sequence: u64) -> PathBuf {
    let prefix = match kind {
        Kind::Log => "log",
        Kind::Snapshot => "snap",
    };
    directory.join(format!("{prefix}-{sequence}"))
}

pub(crate) fn catalog(directory: &Path) -> Result<Catalog, JournalError> {
    let mut catalog = Catalog::default();
    let entries = fs::read_dir(directory).map_err(|error| io_error(directory, "list", error))?;
    for entry in entries {
        let entry = entry.map_err(|error| io_error(directory, "list", error))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let (files, number) = if let Some(number) = name.strip_prefix("log-") {
            (&mut catalog.logs, number)
        } else if let Some(number) = name.strip_prefix("snap-") {
            (&mut catalog.snapshots, number)
        } else {
            continue;
        };
        let mut entry = Entry {
            path: entry.path(),
            sequence: 0,
        };
        let sequence = number
            .parse::<u64>()
            .ok()
            .filter(|sequence| *sequence > 0 && sequence.to_string() == number)
            .ok_or_else(|| entry.corrupt(0, 0, "invalid journal file name"))?;
        entry.sequence = sequence;
        let kind = fs::symlink_metadata(&entry.path)
            .map_err(|error| io_error(&entry.path, "stat", error))?
            .file_type();
        if !kind.is_file() {
            return Err(entry.corrupt(0, sequence, "journal file is not a regular file"));
        }
        files.push(entry);
    }
    catalog.logs.sort_by_key(|entry| entry.sequence);
    catalog.snapshots.sort_by_key(|entry| entry.sequence);
    Ok(catalog)
}
