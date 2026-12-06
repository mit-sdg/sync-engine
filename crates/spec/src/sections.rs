//! The header and the five sections of a `.concept` file.

use crate::errors::{self, Diagnostic, Position};
use crate::hints;
use crate::lines::Line;

/// The sections, in the order they must appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionName {
    Purpose,
    Principle,
    State,
    Actions,
    Queries,
}

const SECTIONS: [(SectionName, &str); 5] = [
    (SectionName::Purpose, "purpose"),
    (SectionName::Principle, "principle"),
    (SectionName::State, "state"),
    (SectionName::Actions, "actions"),
    (SectionName::Queries, "queries"),
];

impl SectionName {
    pub fn keyword(self) -> &'static str {
        SECTIONS
            .iter()
            .find(|(name, _)| *name == self)
            .map_or("", |(_, keyword)| keyword)
    }
}

/// A section keyword and the lines indented under it.
pub struct Section {
    pub name: SectionName,
    pub at: Position,
    pub lines: Vec<Line>,
}

/// The header line, and the sections in the order they were written.
pub struct Layout {
    pub header: Option<Line>,
    pub sections: Vec<Section>,
}

/// Splits the lines into the header and the sections.
///
/// The first line at the left margin is the header. Every later line at the
/// left margin must be a section keyword; indented lines belong to the section
/// above them.
pub fn split(lines: Vec<Line>, diagnostics: &mut Vec<Diagnostic>) -> Layout {
    let mut header: Option<Line> = None;
    let mut sections: Vec<Section> = Vec::new();
    for line in lines {
        if line.is_blank() || line.depth > 0 {
            match sections.last_mut() {
                Some(section) => section.lines.push(line),
                None if !line.is_blank() => {
                    diagnostics.push(errors::line_outside_section(line.position(0)))
                }
                None => {}
            }
            continue;
        }
        // A file that starts with a section keyword has no header.
        if header.is_none() && sections.is_empty() && section_named(&line.text).is_none() {
            header = Some(line);
            continue;
        }
        let at = line.position(0);
        match section_named(&line.text) {
            Some(name) => sections.push(Section {
                name,
                at,
                lines: Vec::new(),
            }),
            None => {
                let keywords = SECTIONS.map(|(_, keyword)| keyword);
                let near = hints::near_section(&line.text, &keywords);
                diagnostics.push(errors::unknown_section(at, &line.text, near));
                // Read a near miss as the section it was meant to be, so the
                // lines under it do not cause further errors.
                if let Some(name) = near.and_then(section_named) {
                    sections.push(Section {
                        name,
                        at,
                        lines: Vec::new(),
                    });
                }
            }
        }
    }
    let header_at = header
        .as_ref()
        .map_or(Position { line: 1, column: 1 }, |line| line.position(0));
    if header.is_none() {
        diagnostics.push(errors::missing_header(header_at));
    }
    check_order(&sections, header_at, diagnostics);
    Layout { header, sections }
}

fn section_named(text: &str) -> Option<SectionName> {
    SECTIONS
        .iter()
        .find(|(_, keyword)| *keyword == text)
        .map(|(name, _)| *name)
}

/// Sections appear once each, in order, and all but `queries` are present.
fn check_order(sections: &[Section], header_at: Position, diagnostics: &mut Vec<Diagnostic>) {
    for (index, section) in sections.iter().enumerate() {
        let earlier = &sections[..index];
        if earlier.iter().any(|other| other.name == section.name) {
            diagnostics.push(errors::duplicate_section(
                section.at,
                section.name.keyword(),
            ));
        } else if earlier.iter().any(|other| other.name > section.name) {
            diagnostics.push(errors::section_out_of_order(
                section.at,
                section.name.keyword(),
            ));
        }
    }
    for (name, keyword) in SECTIONS {
        if name != SectionName::Queries && !sections.iter().any(|section| section.name == name) {
            diagnostics.push(errors::missing_section(header_at, keyword));
        }
    }
}

/// Prose: lines joined into paragraphs, with blank lines between paragraphs.
pub fn prose(lines: &[Line]) -> String {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in lines {
        if line.is_blank() {
            if !current.is_empty() {
                paragraphs.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(&line.text);
        }
    }
    if !current.is_empty() {
        paragraphs.push(current.join(" "));
    }
    paragraphs.join("\n\n")
}

/// Raw text: the lines as written, with indentation relative to the section.
pub fn raw(lines: &[Line]) -> String {
    let kept: Vec<String> = lines
        .iter()
        .map(|line| {
            if line.is_blank() {
                String::new()
            } else {
                format!("{}{}", "  ".repeat(line.depth.saturating_sub(1)), line.text)
            }
        })
        .collect();
    kept.join("\n").trim_matches('\n').to_string()
}
