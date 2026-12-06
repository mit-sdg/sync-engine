//! The layout reader: lines, indentation, comments, and the tree of indented
//! lines. It owns indentation; the grammar never sees it.

use crate::errors::{self, Diagnostic, Position};

/// One line of a `.concept` file, with its indentation and comment removed.
#[derive(Clone, Debug)]
pub struct Line {
    /// Line number, starting at 1.
    pub number: usize,
    /// Indentation level: two spaces per level.
    pub depth: usize,
    /// How many spaces the line was indented by, for columns in messages.
    pub indent: usize,
    /// The text after the indentation, without its comment or trailing spaces.
    /// Empty for a blank or comment-only line.
    pub text: String,
}

impl Line {
    pub fn is_blank(&self) -> bool {
        self.text.is_empty()
    }

    /// The position of a byte offset within `text`.
    pub fn position(&self, offset: usize) -> Position {
        let before = self.text.get(..offset).unwrap_or(&self.text);
        Position {
            line: self.number,
            column: self.indent + 1 + before.chars().count(),
        }
    }
}

/// Splits `source` into lines and reports indentation problems.
///
/// Blank and comment-only lines keep the depth of the line before them, so they
/// never open or close a block.
pub fn read_lines(source: &str, diagnostics: &mut Vec<Diagnostic>) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut previous_depth = 0;
    for (index, raw) in source.lines().enumerate() {
        let number = index + 1;
        let content = without_comment(raw).trim_end();
        let text = content.trim_start();
        let leading = &content[..content.len() - text.len()];
        if text.is_empty() {
            lines.push(Line {
                number,
                depth: previous_depth,
                indent: 0,
                text: String::new(),
            });
            continue;
        }
        let at = Position {
            line: number,
            column: 1,
        };
        let indent = leading.chars().count();
        if leading.contains('\t') {
            // Guess that each tab meant one level, and report only the tab.
            diagnostics.push(errors::tab_in_indentation(at));
            let width: usize = leading.chars().map(|c| if c == '\t' { 2 } else { 1 }).sum();
            previous_depth = width / 2;
            lines.push(Line {
                number,
                depth: previous_depth,
                indent,
                text: text.to_string(),
            });
            continue;
        }
        if !indent.is_multiple_of(2) {
            // Most likely one space too many or too few for the next level down;
            // read it that way so the odd line does not also break its block.
            diagnostics.push(errors::odd_indentation(at, indent));
            previous_depth = indent.div_ceil(2).min(previous_depth + 1);
            lines.push(Line {
                number,
                depth: previous_depth,
                indent,
                text: text.to_string(),
            });
            continue;
        }
        let depth = indent / 2;
        if depth > previous_depth + 1 {
            diagnostics.push(errors::indentation_jump(at));
        }
        previous_depth = depth;
        lines.push(Line {
            number,
            depth,
            indent,
            text: text.to_string(),
        });
    }
    lines
}

fn without_comment(line: &str) -> &str {
    match line.find("--") {
        Some(start) => &line[..start],
        None => line,
    }
}

/// A line together with the lines indented under it.
#[derive(Clone, Debug)]
pub struct Node {
    pub line: Line,
    pub children: Vec<Node>,
}

/// Builds the tree of non-blank lines from their indentation alone.
pub fn tree(lines: &[Line]) -> Vec<Node> {
    let lines: Vec<&Line> = lines.iter().filter(|line| !line.is_blank()).collect();
    let depth = lines.first().map_or(0, |line| line.depth);
    let mut next = 0;
    nodes_at(&lines, &mut next, depth)
}

/// Reads the lines from `next` on that are at `depth` or deeper.
fn nodes_at(lines: &[&Line], next: &mut usize, depth: usize) -> Vec<Node> {
    let mut nodes = Vec::new();
    while let Some(line) = lines.get(*next) {
        if line.depth < depth {
            break;
        }
        *next += 1;
        let children = nodes_at(lines, next, line.depth + 1);
        nodes.push(Node {
            line: (*line).clone(),
            children,
        });
    }
    nodes
}
