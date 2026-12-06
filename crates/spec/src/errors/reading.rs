//! Messages for reading the file and its state lines.

use super::{Diagnostic, Hint, Kind, Position, Severity, error};

pub fn indented_first_line(at: Position, text: &str) -> Diagnostic {
    let hint = if text.split_whitespace().next() == Some("concept") {
        format!("Move `{text}` to the left margin.")
    } else {
        "Move this line to the left margin.".into()
    };
    error(
        Kind::IndentedFirstLine,
        at,
        "The first line starts at the left margin.",
        hint,
    )
}

pub fn tab_in_indentation(at: Position) -> Diagnostic {
    error(
        Kind::TabInIndentation,
        at,
        "This line is indented with a tab or a non-standard space.",
        "Indent with two spaces per level.",
    )
}

pub fn odd_indentation(at: Position, spaces: usize) -> Diagnostic {
    error(
        Kind::OddIndentation,
        at,
        format!("This line is indented by {spaces} spaces, which is not a whole number of levels."),
        "Indent with two spaces per level.",
    )
}

pub fn moved_indentation(at: Position, written: usize, chosen: usize) -> Diagnostic {
    let levels = written.abs_diff(chosen);
    let unit = if levels == 1 { "level" } else { "levels" };
    let (kind, extent, direction) = if written > chosen {
        (Kind::IndentedTooFar, "too far", "left")
    } else {
        (Kind::IndentedTooLittle, "too little", "right")
    };
    error(
        kind,
        at,
        format!("This line is indented {levels} {unit} {extent}."),
        format!("Move the indentation {levels} {unit} to the {direction}."),
    )
}

pub fn missing_header(at: Position) -> Diagnostic {
    error(
        Kind::MissingHeader,
        at,
        "The file does not start with a concept header.",
        "Start with `concept Name [Parameter, ...]`, for example `concept Publishing [Item]`.",
    )
}

pub fn malformed_header(at: Position) -> Diagnostic {
    error(
        Kind::MalformedHeader,
        at,
        "This is not a concept header.",
        "Write `concept Name` or `concept Name [Parameter, ...]`; names start with an uppercase letter.",
    )
}

pub fn line_outside_section(at: Position) -> Diagnostic {
    error(
        Kind::LineOutsideSection,
        at,
        "This indented line comes before any section.",
        "Put it under `purpose`, `principle`, `state`, `actions`, or `queries`.",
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
        hint,
    )
}

pub fn duplicate_section(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::DuplicateSection,
        at,
        format!("The `{section}` section appears more than once."),
        "Merge the two into one section.",
    )
}

pub fn section_out_of_order(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::SectionOutOfOrder,
        at,
        format!("The `{section}` section is out of order."),
        "The sections go in this order: `purpose`, `principle`, `state`, `actions`, `queries`.",
    )
}

pub fn missing_section(at: Position, section: &str) -> Diagnostic {
    error(
        Kind::MissingSection,
        at,
        format!("The concept has no `{section}` section."),
        "Every concept has `purpose`, `principle`, `state`, and `actions`; only `queries` may be left out.",
    )
}

pub fn unrecognized_line(at: Position, top_level: bool, hint: Option<Hint>) -> Diagnostic {
    let message = if top_level {
        "This line is not a declaration, a containment sentence, or a `Rule:` line."
    } else {
        "This line is not a field, a classification, a `unique` line, or a `Rule:` line."
    };
    let hint = match hint {
        Some(Hint::Keyword { written, keyword }) => {
            format!("Did you mean `{keyword}` instead of `{written}`?")
        }
        Some(Hint::Capitalize(word)) => format!("Write `{word}` with a capital letter."),
        Some(Hint::Lowercase(word)) => format!("Write `{word}` with a lowercase letter."),
        Some(Hint::RemoveWord(word)) => format!("Remove `{word}`."),
        Some(Hint::AddOr) => "Add `or` before the last value.".into(),
        Some(Hint::AddAnd) => "Add `and` before the last field.".into(),
        Some(Hint::ModifierOrder) => "Write `optional` before `unique`, each at most once.".into(),
        Some(Hint::RuleMarker) => "Prose goes on a line that starts with `Rule:`.".to_string(),
        Some(Hint::EmptyRule) => "Write the rule after `Rule:`.".into(),
        Some(Hint::ClassificationOutsideSet) => {
            "A classification is a field: put it inside a set, under `a set of ... with`."
                .to_string()
        }
        None if top_level => {
            "Start with a declaration such as `a set of Items` or put prose after `Rule:`.".into()
        }
        None => "Write a field such as `a Title`, a `unique` line, or a `Rule:` line.".into(),
    };
    error(Kind::UnrecognizedLine, at, message, hint)
}

pub fn missing_with(at: Position) -> Diagnostic {
    error(
        Kind::MissingWith,
        at,
        "This line has lines indented under it, but does not end in `with`.",
        "Add `with` at the end of the line, or unindent the lines under it.",
    )
}

pub fn empty_with(at: Position) -> Diagnostic {
    error(
        Kind::EmptyWith,
        at,
        "This line ends in `with`, but nothing is indented under it.",
        "Indent at least one field under it, or remove `with`.",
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
        "Fields on a seq field are not available yet. To record facts per position, declare an entry set such as `a seq of Lines with` and put the fields there.",
    )
}
