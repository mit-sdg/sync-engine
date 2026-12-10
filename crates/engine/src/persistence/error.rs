use std::{error::Error, fmt, path::PathBuf};

/// A position in a stored journal file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalLocation {
    pub file: PathBuf,
    pub offset: u64,
    pub sequence: u64,
}

impl fmt::Display for JournalLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at byte {}, sequence {}",
            self.file.display(),
            self.offset,
            self.sequence
        )
    }
}

/// A failure at the journal boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JournalError {
    MissingStore {
        directory: PathBuf,
    },
    Locked {
        file: PathBuf,
    },
    Io {
        file: PathBuf,
        operation: &'static str,
        detail: String,
    },
    Corrupt {
        at: JournalLocation,
        detail: &'static str,
    },
    OtherStore {
        at: JournalLocation,
    },
    MigrationUnsupported,
    Encoding,
    Unavailable,
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingStore { directory } => write!(
                f,
                "No store at {}; explicit creation required",
                directory.display()
            ),
            Self::Locked { file } => write!(f, "{} is locked by another process", file.display()),
            Self::Io {
                file,
                operation,
                detail,
            } => write!(f, "Cannot {operation} {}: {detail}", file.display()),
            Self::Corrupt { at, detail } => write!(f, "{at}: {detail}"),
            Self::OtherStore { at } => write!(f, "{at}: file belongs to another store"),
            Self::MigrationUnsupported => f.write_str("Journal does not support migrations"),
            Self::Encoding => f.write_str("Cannot encode the journal record"),
            Self::Unavailable => f.write_str("Journal is unavailable"),
        }
    }
}

impl Error for JournalError {}
