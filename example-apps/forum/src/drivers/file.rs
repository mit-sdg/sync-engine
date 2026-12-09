use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Instant,
};

use engine::wire::{Value, json, object_from};

use super::{Mail, MailKey, MailProvider};

/// A file mail provider with one durable delivery file per key.
pub struct FileProvider {
    directory: PathBuf,
}

impl FileProvider {
    pub fn new(directory: PathBuf) -> io::Result<Self> {
        match DirBuilder::new().mode(0o700).create(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        Self::sync_directory(directory)
    }

    /// Creates a fresh private spool for an app without a store.
    pub fn temporary(directory: Option<PathBuf>) -> io::Result<Self> {
        let create = |directory: &Path| DirBuilder::new().mode(0o700).create(directory);
        if let Some(directory) = directory {
            create(&directory)?;
            return Self::sync_directory(directory);
        }
        for _ in 0..8 {
            let mut random = [0; 16];
            getrandom::fill(&mut random).map_err(io::Error::other)?;
            let directory = std::env::temp_dir()
                .join(format!("forum-mail-{:032x}", u128::from_ne_bytes(random)));
            match create(&directory) {
                Ok(()) => return Self::sync_directory(directory),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }

    fn sync_directory(directory: PathBuf) -> io::Result<Self> {
        let parent = directory
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let spool = File::open(&directory)?;
        if !spool.metadata()?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        spool.sync_all()?;
        File::open(parent)?.sync_all()?;
        Ok(Self { directory })
    }
}

impl MailProvider for FileProvider {
    fn send(&mut self, key: &MailKey, mail: Mail<'_>, deadline: Instant) -> io::Result<()> {
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let options = || {
            let mut options = OpenOptions::new();
            options.mode(0o600).create(true);
            options
        };
        let lock = options()
            .write(true)
            .truncate(false)
            .open(self.directory.join("LOCK"))?;
        lock.try_lock().map_err(io::Error::from)?;
        let directory = File::open(&self.directory)?;
        let mut attempts = options()
            .append(true)
            .open(self.directory.join("attempts"))?;
        let key = key.to_string();
        attempts.write_all(format!("{key}\n").as_bytes())?;
        attempts.sync_data()?;

        let pending = self.directory.join(".pending");
        let path = self.directory.join(format!("{key}.json"));
        // After a crash, the staging name can still link to an accepted file.
        match fs::remove_file(&pending) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        if !path.try_exists()? {
            let value = object_from([
                ("recipient", Value::String(mail.recipient.into())),
                ("subject", Value::String(mail.subject.into())),
                ("text", Value::String(mail.text.into())),
                ("html", Value::String(mail.html.into())),
            ]);
            let bytes = json::encode_exact(&value).ok_or(io::ErrorKind::InvalidData)?;
            let mut file = options().write(true).create_new(true).open(&pending)?;
            file.write_all(&bytes)?;
            file.sync_data()?;
            fs::hard_link(&pending, &path)?;
            fs::remove_file(&pending)?;
        }
        directory.sync_all()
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
        fs::remove_dir(first.directory).unwrap();
        fs::remove_dir(second.directory).unwrap();
    }
}
