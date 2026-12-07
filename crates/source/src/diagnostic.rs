use std::fmt;

use crate::Position;

/// The severity of a diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A positioned diagnostic with a reader-defined kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic<Kind> {
    pub kind: Kind,
    pub severity: Severity,
    pub at: Position,
    pub message: String,
    pub hint: Option<String>,
}

impl<Kind> fmt::Display for Diagnostic<Kind> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(
            f,
            "{}:{}: {}: {}",
            self.at.line, self.at.column, severity, self.message
        )?;
        if let Some(hint) = &self.hint {
            write!(f, "\n  {hint}")?;
        }
        Ok(())
    }
}
