//! Exercise state recovery through the public reader with repeatable one- and two-line mistakes.

mod common;
#[path = "mistakes/mutations.rs"]
mod mutations;

use common::{FIRST_STATE_LINE, concept_files, located, with_state};
use mutations::{Expectation, Mistake, Mutation, four_spaces, mutations, state_lines};
use spec::{Kind, Reading, Severity, schema::Schema};

const SUBSET_STAGE: &[&str] = &[
    "a set of Items with",
    "  a Title",
    "a set of Active Items with",
    "  a priority Number",
    "  a Stage is",
    "    Ready or Waiting",
    "a set of Ready Items with",
    "  unique priority",
];

const SET_FIELD: &[&str] = &[
    "a set of Baskets with",
    "  a label Text",
    "  unique label",
    "  a set of Tags with",
    "    a label Text",
    "    unique label",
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
    "a Featured Person is Verified",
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
    let reading = spec::read(&source);
    let widths: Vec<_> = source
        .lines()
        .map(|line| line.chars().count() + 1)
        .collect();
    for diagnostic in &reading.diagnostics {
        assert_ne!(diagnostic.kind, Kind::Internal, "{edits:?}");
        assert!(
            (1..=widths[diagnostic.at.line - 1]).contains(&diagnostic.at.column),
            "{edits:?}: {diagnostic:?}"
        );
    }
    assert!(reading.diagnostics.is_sorted_by_key(|d| d.at), "{edits:?}");
    reading
}

fn check_mutation(
    file: &str,
    lines: &[&str],
    mutation: &Mutation,
    schema: &Schema,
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
        || edits.iter().any(|(line, _)| error_at(&reading, line + 1));
    let reported = match expectation {
        Expectation::Clean | Expectation::ValidChange => reading.diagnostics.is_empty(),
        Expectation::Warning => reading
            .diagnostics
            .iter()
            .any(|d| d.at.line == *error_line && d.kind == Kind::KeywordLikeField),
        Expectation::Repair | Expectation::Error => error,
    };
    let schema_changed = expectation.same_schema() && reading.schema.as_ref() != Some(schema);
    if !reported || schema_changed {
        failures.push(format!(
            "{file}:{error_line} {kind:?} {edits:?}: {:?}; schema changed: {schema_changed}",
            located(&reading)
        ));
    }
    reading
}

fn check_pair(file: &str, lines: &[&str], edits: &[(usize, String)]) {
    let reading = read_with_edits(lines, edits);
    for (index, _) in edits {
        assert!(
            error_at(&reading, index + 1),
            "{file}: {edits:?}: {:?}",
            located(&reading)
        );
    }
}

fn check_concept(file: &str, source: &str, failures: &mut Vec<String>) {
    let original = spec::read(source);
    assert!(
        original.diagnostics.is_empty(),
        "{file}: {:?}",
        original.diagnostics
    );
    let lines: Vec<_> = source.lines().collect();
    let state = state_lines(&lines, &original.concept.unwrap().state);
    let schema = original.schema.unwrap();
    check_mutation(file, &lines, &four_spaces(&lines), &schema, 0, failures);
    let mut junk = Vec::new();
    for (index, line) in state.iter().enumerate() {
        let previous = index.checked_sub(1).and_then(|i| state.get(i));
        for mutation in mutations(line, previous, &state[index + 1..]) {
            let reading =
                check_mutation(file, &lines, &mutation, &schema, line.owner + 1, failures);
            if mutation.kind == Mistake::Junk && error_at(&reading, mutation.error_line) {
                junk.extend(mutation.edits);
            }
        }
    }
    for pair in junk.windows(2) {
        check_pair(file, &lines, pair);
    }
}

#[test]
fn ordinary_state_mistakes() {
    let mut failures = Vec::new();
    for path in concept_files("examples") {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        check_concept(
            path.file_name().unwrap().to_str().unwrap(),
            &source,
            &mut failures,
        );
    }
    for (file, fixture) in [
        ("subset-stage.concept", SUBSET_STAGE),
        ("set-field.concept", SET_FIELD),
        ("parameter-set.concept", PARAMETER_SET),
        ("people.concept", PEOPLE),
    ] {
        check_concept(file, &with_state(fixture), &mut failures);
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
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
        check_pair(file, &source.lines().collect::<Vec<_>>(), &edits);
    }
}
