//! Exercise recovery through the public reader with repeatable one- and two-line mistakes.

mod common;
#[path = "mistakes/mutations.rs"]
mod mutations;

use std::collections::BTreeSet;

use common::{FIRST_STATE_LINE, concept_files, located, with_state};
use concept::{
    Kind, Reading, Severity,
    schema::Schema,
    written::{FieldKind, Member, TopLevel},
};
use mutations::{
    Expectation, Mistake, Mutation, four_spaces, indentation_mistakes, mutations,
    signature_mutations, state_lines, whole_file_width,
};

const SUBSET_STAGE: &[&str] = &[
    "a set of Items with",
    "  a Title",
    "  a priority Number",
    "  a Stage that is",
    "    Ready or Waiting",
    "a set of Active Items",
    "a set of Ready Items with",
    "  unique priority",
];

const SET_FIELD: &[&str] = &[
    "a set of Baskets with",
    "  a label Text",
    "  unique label",
    "  a set of Tags with",
    "    a label Text",
    "    a Status",
    "    unique label and status",
    "    unique status",
];

const SINGLETON_SET_FIELD: &[&str] = &[
    "a Settings with",
    "  a labels set of Text with",
    "    a unique Code",
];

const PARAMETER_SET: &[&str] = &[
    "a set of Items with",
    "  a serial Number",
    "a set of Batches with",
    "  a selected set of Item",
    "  a reserve set of Item",
];

const PEOPLE: &[&str] = &[
    "a set of People (Person) with",
    "  a Name",
    "  unique name",
    "a set of Verified People",
    "an optional Featured Person",
    "a set of Teams with",
    "  a Verified Person",
    "  a set of People",
];

fn error_at(reading: &Reading, line: usize) -> bool {
    reading
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error && d.at.line == line)
}

fn read_with_edits(lines: &[&str], edits: &[(usize, String)]) -> Reading {
    let mut edited = lines.to_vec();
    for (index, changed) in edits {
        edited[*index] = changed;
    }
    let source = edited.join("\n");
    let reading = concept::read(&source);
    let widths: Vec<_> = source
        .lines()
        .map(|line| line.chars().count() + 1)
        .collect();
    for diagnostic in &reading.diagnostics {
        assert!(
            (1..=widths[diagnostic.at.line - 1]).contains(&diagnostic.at.column),
            "{edits:?}: {diagnostic:?}"
        );
    }
    assert!(reading.diagnostics.is_sorted_by_key(|d| d.at), "{edits:?}");
    reading
}

// A wrapped classification can retain a line through its names instead of a node.
fn written_lines(reading: &Reading) -> BTreeSet<usize> {
    fn members(lines: &mut BTreeSet<usize>, block: &[Member]) {
        for member in block {
            match member {
                Member::Field(field) => {
                    lines.insert(field.at.line);
                    if let FieldKind::Classification { type_name, values } = &field.kind {
                        lines.insert(type_name.at.line);
                        lines.extend(values.iter().map(|value| value.at.line));
                    }
                    members(lines, &field.members);
                }
                Member::Unrecognized(line) => {
                    lines.insert(line.text.at.line);
                    members(lines, &line.members);
                }
                Member::Unique(line) => {
                    lines.insert(line.at.line);
                }
                Member::Rule(line) => {
                    lines.insert(line.at.line);
                }
            }
        }
    }
    let mut lines = BTreeSet::new();
    for top in &reading.concept.as_ref().unwrap().state {
        match top {
            TopLevel::Declaration(line) => {
                lines.insert(line.at.line);
                members(&mut lines, &line.members);
            }
            TopLevel::Unrecognized(line) => {
                lines.insert(line.text.at.line);
                members(&mut lines, &line.members);
            }
            TopLevel::Rule(line) => {
                lines.insert(line.at.line);
            }
        }
    }
    lines
}

fn check_mutation(
    file: &str,
    lines: &[&str],
    mutation: &Mutation,
    schema: &Schema,
    original_lines: &BTreeSet<usize>,
    opener: usize,
    failures: &mut Vec<String>,
) -> Reading {
    let reading = read_with_edits(lines, &mutation.edits);
    let Mutation {
        expectation,
        error_line,
        kind,
        edits,
    } = mutation;
    let error = error_at(&reading, *error_line)
        || error_at(&reading, opener)
        || edits.iter().any(|(line, _)| error_at(&reading, line + 1))
        // The first line in a recovered indentation run can precede the edit.
        || (*kind == Mistake::ColumnOne
            && reading.diagnostics.iter().any(|d| {
                d.kind == Kind::IndentedTooLittle && d.at.line < *error_line
            }));
    let reported = match expectation {
        Expectation::Clean | Expectation::ValidChange => reading.diagnostics.is_empty(),
        Expectation::Warning => reading
            .diagnostics
            .iter()
            .any(|d| d.at.line == *error_line && d.kind == Kind::KeywordLikeField),
        Expectation::Repair | Expectation::Error => error,
        Expectation::ErrorsOnEdits(kind) => {
            edits.iter().all(|(line, _)| error_at(&reading, line + 1))
                && reading
                    .diagnostics
                    .iter()
                    .any(|d| d.at.line == *error_line && d.kind == *kind)
        }
        Expectation::OneIndentationUnit => reading
            .diagnostics
            .iter()
            .filter(|d| d.kind == Kind::IndentationUnit)
            .map(|d| d.at.line)
            .eq([*error_line]),
    };
    let schema_changed = expectation.same_schema() && reading.schema.as_ref() != Some(schema);
    let lost = if edits.iter().any(|(_, text)| text.contains('\n')) {
        Vec::new()
    } else {
        original_lines
            .difference(&written_lines(&reading))
            .copied()
            .collect()
    };
    if !reported || schema_changed || !lost.is_empty() {
        failures.push(format!(
            "{file}:{error_line} {kind:?} {edits:?}: {:?}; schema changed: {schema_changed}; lost lines: {lost:?}",
            located(&reading)
        ));
    }
    reading
}

fn check_pair(
    file: &str,
    lines: &[&str],
    edits: &[(usize, String)],
    original_lines: &BTreeSet<usize>,
) {
    let reading = read_with_edits(lines, edits);
    let kept = written_lines(&reading);
    assert!(
        original_lines.is_subset(&kept),
        "{file}: {edits:?}: lost lines {:?}",
        original_lines.difference(&kept).collect::<Vec<_>>()
    );
    for (index, _) in edits {
        assert!(
            error_at(&reading, index + 1),
            "{file}: {edits:?}: {:?}",
            located(&reading)
        );
    }
}

fn check_concept(
    file: &str,
    source: &str,
    expected_name: Option<&str>,
    failures: &mut Vec<String>,
) {
    let original = concept::read(source);
    assert!(
        original.diagnostics.is_empty(),
        "{file}: {:?}",
        original.diagnostics
    );
    let concept = original.concept.as_ref().expect("a concept");
    let schema = original.schema.as_ref().expect("a schema");
    assert_eq!(schema.concept, concept.name.text);
    if let Some(name) = expected_name {
        assert_eq!(concept.name.text, name, "the file name matches the concept");
    }

    let mut passes = vec![(2, source, &original)];
    let (wide, wide_control);
    if expected_name.is_some()
        || matches!(
            file,
            "subset-stage.concept" | "set-field.concept" | "singleton-set-field.concept"
        )
    {
        wide = four_spaces(source);
        wide_control = concept::read(&wide);
        assert!(
            wide_control.diagnostics.is_empty(),
            "{file}: {:?}",
            located(&wide_control)
        );
        assert_eq!(
            wide_control.schema.as_ref(),
            Some(schema),
            "{file}: four spaces"
        );
        passes.push((4, wide.as_str(), &wide_control));
    }
    for (unit, source, control) in passes {
        let lines: Vec<_> = source.lines().collect();
        let concept = control.concept.as_ref().unwrap();
        let state = state_lines(&lines, &concept.state);
        let original_lines = written_lines(control);
        if unit == 2 {
            check_mutation(
                file,
                &lines,
                &whole_file_width(&lines, state[0].index),
                schema,
                &original_lines,
                state[0].owner + 1,
                failures,
            );
        }
        let mut junk = Vec::new();
        for (index, line) in state.iter().enumerate() {
            let previous = index.checked_sub(1).and_then(|i| state.get(i));
            let following = &state[index + 1..];
            let cases = if unit == 2 {
                mutations(line, previous, following)
            } else {
                indentation_mistakes(line, previous, following, unit)
            };
            for mutation in cases {
                let reading = check_mutation(
                    file,
                    &lines,
                    &mutation,
                    schema,
                    &original_lines,
                    line.owner + 1,
                    failures,
                );
                if mutation.kind == Mistake::Junk && error_at(&reading, mutation.error_line) {
                    junk.extend(mutation.edits);
                }
            }
        }
        for mutation in signature_mutations(&lines, concept, unit) {
            let reading = check_mutation(
                file,
                &lines,
                &mutation,
                schema,
                &original_lines,
                mutation.error_line,
                failures,
            );
            if mutation.kind == Mistake::Junk && error_at(&reading, mutation.error_line) {
                junk.extend(mutation.edits);
            }
        }
        for pair in junk.windows(2) {
            check_pair(file, &lines, pair, &original_lines);
        }
    }
}

#[test]
fn ordinary_state_and_signature_mistakes() {
    let mut failures = Vec::new();
    let files = concept_files("examples");
    assert!(files.len() >= 11, "the example concepts are missing");
    for path in files {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        check_concept(
            path.file_name().unwrap().to_str().unwrap(),
            &source,
            Some(path.file_stem().unwrap().to_str().unwrap()),
            &mut failures,
        );
    }
    for (file, fixture) in [
        ("subset-stage.concept", SUBSET_STAGE),
        ("set-field.concept", SET_FIELD),
        ("singleton-set-field.concept", SINGLETON_SET_FIELD),
        ("parameter-set.concept", PARAMETER_SET),
        ("people.concept", PEOPLE),
    ] {
        check_concept(file, &with_state(fixture), None, &mut failures);
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn an_unknown_heading_does_not_bind_its_name_or_its_body() {
    let source = with_state(&["a set of Notes"]);
    let clean = concept::read(&source);
    for heading in ["Appendix", "appendix"] {
        let bad = source.replace(
            "\nactions\n",
            &format!("\n{heading}\n  a set of Ghosts\n\t???\n\nactions\n"),
        );
        let reading = concept::read(&bad);
        let concept = reading.concept.as_ref().unwrap();
        assert_eq!(concept.state, clean.concept.as_ref().unwrap().state);
        assert_eq!(concept.actions.len(), 1);
        assert_eq!(concept.actions[0].name.text, "act");
        assert_eq!(reading.schema, clean.schema, "{heading}");
        assert_eq!(located(&reading), ["12:1 UnknownSection"], "{heading}");
    }
}

#[test]
fn conflicting_classification_values_are_reported_on_the_later_definition() {
    let mut state = [
        "a set of Notes with",
        "  a Status that is Open or Closed",
        "a set of Orders with",
        "  a Status that is Draft or Sent",
    ];
    for first in [["Open", "Closed"], ["Draft", "Sent"]] {
        let reading = concept::read(&with_state(&state));
        assert_eq!(
            located(&reading),
            ["13:7 ClassificationValuesDiffer"],
            "{state:?}"
        );
        assert_eq!(reading.schema.unwrap().classifications[0].values, first);
        state.rotate_left(2);
    }
}

#[test]
fn independent_mistakes_are_reported_on_both_edited_lines() {
    let first = FIRST_STATE_LINE - 1;
    for (file, source, edits) in [
        (
            "set-field.concept",
            with_state(SET_FIELD),
            [
                (first + 1, "    a label Text !".into()),
                (first + 2, "    unique text".into()),
            ],
        ),
        (
            "people.concept",
            with_state(PEOPLE),
            [
                (first, "  a set of People with".into()),
                (first + 2, "    unique missing".into()),
            ],
        ),
        (
            "subset-stage.concept",
            with_state(SUBSET_STAGE),
            [
                (first + 3, "    a priority number".into()),
                (first + 7, "    unique priorities".into()),
            ],
        ),
    ] {
        let original_lines = written_lines(&concept::read(&source));
        check_pair(
            file,
            &source.lines().collect::<Vec<_>>(),
            &edits,
            &original_lines,
        );
    }
}
