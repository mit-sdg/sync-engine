//! Messages for reading the file and its state lines.

use super::{Diagnostic, Hint, Kind, Position, Severity, error};

pub fn tab_in_indentation(at: Position) -> Diagnostic {
    error(
        Kind::TabInIndentation,
        at,
        "This line is indented with a tab or a non-standard space.",
        Some("Indent with two spaces per level.".into()),
    )
}

pub fn odd_indentation(at: Position, spaces: usize) -> Diagnostic {
    error(
        Kind::OddIndentation,
        at,
        format!("This line is indented by {spaces} spaces, which is not a whole number of levels."),
        Some("Indent with two spaces per level.".into()),
    )
}

pub fn indentation_jump(at: Position) -> Diagnostic {
    error(
        Kind::IndentationJump,
        at,
        "This line is indented more than one level deeper than the line above it.",
        Some("Indent one level (two spaces) at a time.".into()),
    )
}

pub fn missing_header(at: Position) -> Diagnostic {
    error(
        Kind::MissingHeader,
        at,
        "The file does not start with a concept header.",
        Some(
            "Start with `concept Name [Parameter, ...]`, for example `concept Publishing [Item]`."
                .into(),
        ),
    )
}

pub fn malformed_header(at: Position) -> Diagnostic {
    error(
        Kind::MalformedHeader,
        at,
        "This is not a concept header.",
        Some(
            "Write `concept Name` or `concept Name [Parameter, ...]`; names start with an uppercase letter."
                .into(),
        ),
    )
}

pub fn line_outside_section(at: Position) -> Diagnostic {
    error(
        Kind::LineOutsideSection,
        at,
        "This indented line comes before any section.",
        Some("Put it under `purpose`, `principle`, `state`, `actions`, or `queries`.".into()),
    )
}

pub fn unknown_section(at: Position, written: &str, suggestion: Option<&str>) -> Diagnostic {
    let hint = match suggestion {
        Some(section) => format!("Did you mean `{section}`?"),
        None => "The sections are `purpose`, `principle`, `state`, `actions`, and `queries`; their content is indented.".into(),
    };
    error(
        Kind::UnknownSection,
        at,
        format!("`{written}` is not a section."),
        Some(hint),
    )
}

pub fn duplicate_section(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::DuplicateSection,
        at,
        format!("The `{section}` section appears more than once."),
        Some("Merge the two into one section.".into()),
    )
}

pub fn section_out_of_order(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::SectionOutOfOrder,
        at,
        format!("The `{section}` section is out of order."),
        Some(
            "The sections go in this order: `purpose`, `principle`, `state`, `actions`, `queries`."
                .into(),
        ),
    )
}

pub fn missing_section(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::MissingSection,
        at,
        format!("The concept has no `{section}` section."),
        Some("Every concept has `purpose`, `principle`, `state`, and `actions`; only `queries` may be left out.".into()),
    )
}

pub fn unrecognized_line(at: Position, top_level: bool, hint: Option<Hint>) -> Diagnostic {
    let message = if top_level {
        "This line is not a declaration, a containment sentence, or a `Rule:` line."
    } else {
        "This line is not a field, a classification, a `unique` line, or a `Rule:` line."
    };
    let hint = hint.map(|hint| match hint {
        Hint::Keyword { written, keyword } => {
            format!("Did you mean `{keyword}` instead of `{written}`?")
        }
        Hint::ModifierOrder => "Write `optional` before `unique`, each at most once.".into(),
        Hint::RuleMarker => "Prose goes on a line that starts with `Rule:`.".to_string(),
        Hint::ClassificationOutsideSet => {
            "A classification is a field: put it inside a set, under `a set of ... with`."
                .to_string()
        }
    });
    error(Kind::UnrecognizedLine, at, message, hint)
}

pub fn missing_with(at: Position) -> Diagnostic {
    error(
        Kind::MissingWith,
        at,
        "This line has lines indented under it, but does not end in `with`.",
        Some("Add `with` at the end of the line, or unindent the lines under it.".into()),
    )
}

pub fn empty_with(at: Position) -> Diagnostic {
    error(
        Kind::EmptyWith,
        at,
        "This line ends in `with`, but nothing is indented under it.",
        Some("Indent at least one field under it, or remove `with`.".into()),
    )
}

pub fn unexpected_indent(at: Position) -> Diagnostic {
    error(
        Kind::UnexpectedIndent,
        at,
        "Nothing can be indented under this line.",
        Some("Only a line ending in `with` has lines indented under it.".into()),
    )
}

pub fn internal(at: Position, what: &str) -> Diagnostic {
    Diagnostic {
        kind: Kind::Internal,
        severity: Severity::Error,
        at,
        message: format!(
            "Internal error while reading this line ({what}). This is a bug in the reader, not in the file."
        ),
        hint: None,
    }
}

pub fn seq_field_block(at: Position) -> Diagnostic {
    error(
        Kind::SeqFieldBlock,
        at,
        "Only set fields can have a `with` block.",
        Some("Fields on a seq field are not available yet. To record facts per position, declare an entry set such as `a seq of Lines with` and put the fields there.".into()),
    )
}
