//! The ranked block readings, exercised through the public reader.

mod common;

use std::time::{Duration, Instant};

use common::{FIRST_STATE_LINE, located, with_state};
use spec::written::{Member, TopLevel};

#[test]
fn many_misplaced_lines_read_quickly() {
    let mut lines = Vec::new();
    for index in 0..200 {
        lines.extend([
            format!("a set of Items{index} (Item{index}) with"),
            "  a Title".into(),
            "    a Body".into(),
            "  a Summary".into(),
            "  unique title".into(),
        ]);
    }
    let lines: Vec<_> = lines.iter().map(String::as_str).collect();
    let source = with_state(&lines);
    let start = Instant::now();
    let reading = spec::read(&source);
    let elapsed = start.elapsed();
    println!("1,000 state lines, 200 misplaced, with uniqueness: {elapsed:?}");
    assert!(elapsed < Duration::from_millis(750), "{elapsed:?}");
    assert_eq!(reading.diagnostics.len(), 200);
    assert!(
        reading
            .diagnostics
            .iter()
            .all(|d| d.kind == spec::Kind::IndentedTooFar)
    );
    assert!(
        reading
            .schema
            .unwrap()
            .sets
            .iter()
            .take(200)
            .all(|set| set.fields.len() == 3 && set.uniques.len() == 1)
    );
}

fn tree_depths(state: &[TopLevel], count: usize) -> Vec<usize> {
    fn record(depths: &mut [usize], line: usize, depth: usize, children: &[Member]) {
        depths[line - FIRST_STATE_LINE] = depth;
        for child in children {
            let (at, children) = match child {
                Member::Field(field) => (field.at, field.members.as_slice()),
                Member::Unique(line) => (line.at, &[][..]),
                Member::Rule(line) => (line.at, &[][..]),
                Member::Unrecognized(line) => (line.text.at, line.members.as_slice()),
            };
            record(depths, at.line, depth + 1, children);
        }
    }
    let mut depths = vec![0; count];
    for top in state {
        let (at, children) = match top {
            TopLevel::Declaration(line) => (line.at, line.members.as_slice()),
            TopLevel::Containment(line) => (line.at, &[][..]),
            TopLevel::Rule(line) => (line.at, &[][..]),
            TopLevel::Unrecognized(line) => (line.text.at, line.members.as_slice()),
        };
        record(&mut depths, at.line, 1, children);
    }
    depths
}

#[test]
fn the_ranked_reading_chooses_the_block_tree() {
    for (name, written, chosen, message) in [
        (
            "first field pulled out",
            &["a set of Notes with", "a title Text", "  a Body"][..],
            &[1, 2, 2][..],
            "11:1 IndentedTooLittle",
        ),
        (
            "middle field pulled out before unique",
            &[
                "a set of Notes with",
                "  a Title",
                "a Body",
                "  unique title and body",
            ],
            &[1, 2, 2, 2],
            "12:1 IndentedTooLittle",
        ),
        (
            "Sessions pushed under a singleton",
            &[
                "a Limits with",
                "  a sessionLifetime Duration",
                "  a set of Sessions with",
                "  a Subject",
                "  a unique Token",
                "  a startedAt Time",
                "  an expiresAt Time",
            ],
            &[1, 2, 1, 2, 2, 2, 2],
            "12:1 IndentedTooFar",
        ),
        (
            "only a declaration pushed in",
            &[
                "Rule: notes have titles",
                "  a set of Notes with",
                "  a Title",
                "  a Body",
            ],
            &[1, 1, 2, 2],
            "11:1 IndentedTooFar",
        ),
        (
            "whole block pushed in; the later field can stay as written",
            &[
                "Rule: notes have titles",
                "  a set of Notes with",
                "    a Title",
                "  a Body",
                "a set of Tags",
            ],
            &[1, 1, 2, 2, 1],
            "11:1 IndentedTooFar",
        ),
        (
            "unique pushed under a leaf",
            &[
                "a set of Notes with",
                "  a A",
                "  a B",
                "    unique a and b",
            ],
            &[1, 2, 2, 2],
            "13:1 IndentedTooFar",
        ),
        (
            "declaration missing with",
            &["a set of Notes", "  a Title", "  a Body"],
            &[1, 2, 2],
            "10:3 MissingWith",
        ),
        (
            "empty with before an intact block",
            &["a set of Tags with", "a set of Notes with", "  a Title"],
            &[1, 1, 2],
            "10:3 EmptyWith",
        ),
        (
            "member after with at the same depth",
            &["a set of Tags with", "a unique Name"],
            &[1, 2],
            "11:1 IndentedTooLittle",
        ),
        (
            "field pulled to column one",
            &[
                "a set of Notes with",
                "  a Title",
                "|a Body",
                "  unique title and body",
            ],
            &[1, 2, 2, 2],
            "12:1 IndentedTooLittle",
        ),
    ] {
        // `with_state` supplies the two-space section indent; `|` marks column one.
        let source = with_state(written).replace("\n  |", "\n");
        let reading = spec::read(&source);
        assert_eq!(located(&reading), [message], "{name}");
        let state = &reading.concept.unwrap().state;
        assert_eq!(tree_depths(state, written.len()), chosen, "{name}");
        if name == "field pulled to column one" {
            assert_eq!(
                reading.diagnostics[0].message,
                "This line is indented 2 levels too little."
            );
        }
    }
}
