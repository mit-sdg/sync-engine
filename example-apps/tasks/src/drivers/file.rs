use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use engine::wire::{Value, json, object_from};

use super::{Mail, MailKey, MailProvider};

/// A file mail provider with one durable delivery file per key.
pub struct FileProvider {
    directory: PathBuf,
    spool: File,
    _lock: File,
    append: Mutex<()>,
    staging: AtomicU64,
}

impl FileProvider {
    pub fn new(directory: PathBuf) -> io::Result<Self> {
        match DirBuilder::new().mode(0o700).create(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        Self::open(directory)
    }

    /// Creates a fresh private spool for an app without a store.
    pub fn temporary(directory: Option<PathBuf>) -> io::Result<Self> {
        let create = |directory: &Path| DirBuilder::new().mode(0o700).create(directory);
        if let Some(directory) = directory {
            create(&directory)?;
            return Self::open(directory);
        }
        for _ in 0..8 {
            let mut random = [0; 16];
            getrandom::fill(&mut random).map_err(io::Error::other)?;
            let directory = std::env::temp_dir()
                .join(format!("tasks-mail-{:032x}", u128::from_ne_bytes(random)));
            match create(&directory) {
                Ok(()) => return Self::open(directory),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }

    fn open(directory: PathBuf) -> io::Result<Self> {
        let directory = directory.canonicalize()?;
        let parent = directory.parent().unwrap_or(&directory);
        let spool = File::open(&directory)?;
        if !spool.metadata()?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        let lock = private_file()
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("LOCK"))?;
        lock.try_lock().map_err(io::Error::from)?;
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            let name = entry.file_name();
            if let Some(suffix) = name
                .to_str()
                .and_then(|name| name.strip_prefix(".pending-"))
                && let Ok(number) = suffix.parse::<u64>()
                && suffix == number.to_string()
                && entry.file_type()?.is_file()
            {
                fs::remove_file(entry.path())?;
            }
        }
        spool.sync_all()?;
        File::open(parent)?.sync_all()?;
        Ok(Self {
            directory,
            spool,
            _lock: lock,
            append: Mutex::default(),
            staging: AtomicU64::default(),
        })
    }
}

fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.mode(0o600);
    options
}

impl MailProvider for FileProvider {
    fn send(&self, key: &MailKey, mail: Mail<'_>, deadline: Instant) -> io::Result<()> {
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let key = key.to_string();
        let mut attempts = private_file()
            .create(true)
            .append(true)
            .open(self.directory.join("attempts"))?;
        {
            let _append = self
                .append
                .lock()
                .map_err(|error| io::Error::other(error.to_string()))?;
            writeln!(attempts, "{key}")?;
        }
        attempts.sync_data()?;

        let path = self.directory.join(format!("{key}.json"));
        if !path.try_exists()? {
            let value = object_from([
                ("recipient", Value::String(mail.recipient.into())),
                ("subject", Value::String(mail.subject.into())),
                ("text", Value::String(mail.text.into())),
                ("html", Value::String(mail.html.into())),
            ]);
            let bytes = json::encode_exact(&value).ok_or(io::ErrorKind::InvalidData)?;
            let number = self.staging.fetch_add(1, Ordering::Relaxed);
            let pending = self.directory.join(format!(".pending-{number}"));
            let mut file = private_file().write(true).create_new(true).open(&pending)?;
            let publish = (|| {
                file.write_all(&bytes)?;
                file.sync_data()?;
                match fs::hard_link(&pending, &path) {
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
                    result => result,
                }
            })();
            let cleanup = fs::remove_file(&pending);
            publish.and(cleanup)?;
        }
        self.spool.sync_all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_spools_are_private_and_cannot_be_reused() {
        use std::os::unix::fs::PermissionsExt;

        let first = FileProvider::temporary(None).unwrap();
        let second = FileProvider::temporary(None).unwrap();
        assert_eq!(
            FileProvider::new(first.directory.clone())
                .err()
                .unwrap()
                .kind(),
            io::ErrorKind::WouldBlock
        );
        assert_ne!(first.directory, second.directory);
        assert_eq!(
            fs::metadata(&first.directory).unwrap().permissions().mode() & 0o077,
            0
        );
        assert_eq!(
            FileProvider::temporary(Some(first.directory.clone()))
                .err()
                .unwrap()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        fs::remove_dir_all(first.directory).unwrap();
        fs::remove_dir_all(second.directory).unwrap();
    }
}
