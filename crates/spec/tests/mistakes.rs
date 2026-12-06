//! Exercise state recovery through the public reader with repeatable one- and two-line mistakes.

mod common;
#[path = "mistakes/mutations.rs"]
mod mutations;
#[path = "mistakes/report.rs"]
mod report;

use std::collections::BTreeMap;

use common::{concept_files, with_state};
use mutations::{Mistake, Mutation, StateLine, mutations, state_lines};
use report::{Relation, Report};
use spec::written::{Member, TopLevel};
use spec::{Diagnostic, Kind, Position, Severity};

// Lower these as recovery improves.
const SINGLE_FAILURE_BASELINE: usize = 29;
const PAIR_FAILURE_BASELINE: usize = 0;
const SCHEMA_FAILURE_BASELINE: usize = 16;

const PAIRS_PER_RELATION_PER_CONCEPT: usize = 5;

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

type LocatedError = (Position, Kind);

fn errors(diagnostics: &[Diagnostic]) -> Vec<LocatedError> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .map(|diagnostic| (diagnostic.at, diagnostic.kind))
        .collect()
}

fn diagnostic_problem(source: &str, diagnostics: &[Diagnostic]) -> Option<&'static str> {
    let lines: Vec<_> = source.lines().collect();
    for diagnostic in diagnostics {
        if diagnostic.kind == Kind::Internal {
            return Some("internal error");
        }
        let at = diagnostic.at;
        if !at
            .line
            .checked_sub(1)
            .and_then(|index| lines.get(index))
            .is_some_and(|line| (1..=line.chars().count() + 1).contains(&at.column))
        {
            return Some("position outside file");
        }
    }
    if diagnostics.windows(2).any(|pair| pair[0].at > pair[1].at) {
        return Some("diagnostics out of order");
    }
    None
}

fn edited_source(lines: &[&str], edits: &[(usize, String)]) -> String {
    let mut lines = lines.to_vec();
    for (index, changed) in edits {
        lines[*index] = changed;
    }
    lines.join("\n")
}

fn error_shape(found: &[LocatedError], edited_line: usize, owner: usize) -> String {
    let sites: Vec<_> = found
        .iter()
        .map(|(at, kind)| {
            let site = if at.line == edited_line {
                "edit"
            } else if at.line == owner {
                "opener"
            } else {
                "elsewhere"
            };
            format!("{kind:?} at {site}")
        })
        .collect();
    format!("[{}]", sites.join(", "))
}

fn written_owner(source: &str, index: usize, heading: usize) -> usize {
    let leading = |line: &str| line.len() - line.trim_start().len();
    let depth = source.lines().nth(index).map_or(0, leading);
    source
        .lines()
        .enumerate()
        .take(index)
        .skip(heading + 1)
        .filter(|&(_, line)| {
            let text = line.split_once("--").map_or(line, |(code, _)| code);
            !text.trim().is_empty() && leading(text) < depth
        })
        .last()
        .map_or(heading + 1, |(row, _)| row + 1)
}

fn chosen_owner(state: &[TopLevel], number: usize, heading: usize) -> Option<usize> {
    fn in_members(members: &[Member], number: usize, owner: usize) -> Option<usize> {
        members.iter().find_map(|member| {
            let (at, children) = match member {
                Member::Field(field) => (field.at, field.members.as_slice()),
                Member::Unique(line) => (line.at, &[][..]),
                Member::Rule(line) => (line.at, &[][..]),
                Member::Unrecognized(line) => (line.text.at, line.members.as_slice()),
            };
            if at.line == number {
                Some(owner)
            } else {
                in_members(children, number, at.line)
            }
        })
    }
    state.iter().find_map(|line| {
        let (at, children) = match line {
            TopLevel::Declaration(line) => (line.at, line.members.as_slice()),
            TopLevel::Containment(line) => (line.at, &[][..]),
            TopLevel::Rule(line) => (line.at, &[][..]),
            TopLevel::Unrecognized(line) => (line.text.at, line.members.as_slice()),
        };
        if at.line == number {
            Some(heading + 1)
        } else {
            in_members(children, number, at.line)
        }
    })
}

struct Single {
    mutation: Mutation,
    errors: Vec<LocatedError>,
}

fn single_cases(
    file: &str,
    lines: &[&str],
    state: &[StateLine],
    schema: &spec::schema::Schema,
    report: &mut Report,
) -> Vec<Vec<Single>> {
    let mut singles = Vec::new();
    let heading = lines.iter().position(|line| *line == "state").unwrap();
    for (index, line) in state.iter().enumerate() {
        let mut clear = Vec::new();
        for mutation in mutations(line, &state[index + 1..]) {
            let kind = mutation.kind;
            let counts = report.singles.entry(kind).or_default();
            counts.cases += 1;
            let source = edited_source(lines, &mutation.edits);
            let reading = spec::read(&source);
            if reading.diagnostics.is_empty() {
                counts.valid += 1;
                continue;
            }

            let found = errors(&reading.diagnostics);
            let number = line.index + 1;
            let owner = line.owner + 1;
            let clear_location = kind.clear_location();
            let matches_oracle = if clear_location {
                matches!(&reading.diagnostics[..], [message] if message.at.line == number)
            } else {
                let under = written_owner(&source, line.index, heading);
                let chosen = reading
                    .concept
                    .as_ref()
                    .and_then(|concept| chosen_owner(&concept.state, number, heading));
                found.len() <= 1
                    && found.iter().all(|(at, _)| {
                        [number, owner, under].contains(&at.line) || Some(at.line) == chosen
                    })
            };
            let problem = diagnostic_problem(&source, &reading.diagnostics);
            let single_failure = !matches_oracle || problem.is_some();
            let schema_failure = clear_location && reading.schema.as_ref() != Some(schema);
            counts.failures += usize::from(single_failure);
            counts.schema_cases += usize::from(clear_location);
            counts.schema_failures += usize::from(schema_failure);

            if single_failure {
                let shape = error_shape(&found, number, owner);
                let reason = problem.unwrap_or("message count or line differs");
                report.failure(
                    file,
                    kind,
                    &mutation.edits,
                    &reading.diagnostics,
                    format!("single: {reason}; {shape}"),
                );
            }
            if schema_failure {
                let shape = error_shape(&found, number, owner);
                report.failure(
                    file,
                    kind,
                    &mutation.edits,
                    &reading.diagnostics,
                    format!("schema: {shape}"),
                );
            }
            if clear_location {
                clear.push(Single {
                    mutation,
                    errors: found,
                });
            }
        }
        singles.push(clear);
    }
    singles
}

fn relation(left: &StateLine, right: &StateLine) -> Option<Relation> {
    if left.owner != right.owner
        && left
            .names()
            .any(|word| right.names().any(|other| word == other))
    {
        Some(Relation::SharedWord)
    } else if left.declaration != right.declaration
        && left.declaration.is_some()
        && right.declaration.is_some()
    {
        Some(Relation::DifferentDeclarations)
    } else if left.owner == right.owner
        && left.declaration == right.declaration
        && left.declaration.is_some()
    {
        Some(Relation::SameBlock)
    } else {
        None
    }
}

fn pair_cases(
    file: &str,
    lines: &[&str],
    state: &[StateLine],
    singles: &[Vec<Single>],
    report: &mut Report,
) {
    let mut candidates: BTreeMap<Relation, Vec<(usize, usize)>> = BTreeMap::new();
    for (left, _) in singles
        .iter()
        .enumerate()
        .filter(|(_, cases)| !cases.is_empty())
    {
        for (right, right_cases) in singles.iter().enumerate().skip(left + 1) {
            if !right_cases.is_empty()
                && let Some(relation) = relation(&state[left], &state[right])
            {
                candidates.entry(relation).or_default().push((left, right));
            }
        }
    }
    for (relation, candidates) in candidates {
        let count = candidates.len().min(PAIRS_PER_RELATION_PER_CONCEPT);
        // Sample across source order so early lines do not get all the pairs.
        for sample in 0..count {
            let (left, right) = candidates[sample * candidates.len() / count];
            let left = &singles[left][(sample + right) % singles[left].len()];
            let right = &singles[right][(sample + 2) % singles[right].len()];
            let edits = [
                left.mutation.edits[0].clone(),
                right.mutation.edits[0].clone(),
            ];
            let expected = [(left, right), (right, left)]
                .into_iter()
                .flat_map(|(single, other)| {
                    let edited = other.mutation.edits[0].0 + 1;
                    let has_own_error = other.errors.iter().any(|(at, _)| at.line == edited);
                    // The file keeps the edited line's own error, not a second
                    // message caused there by the other mutation.
                    single
                        .errors
                        .iter()
                        .copied()
                        .filter(move |(at, _)| at.line != edited || !has_own_error)
                })
                .collect();
            check_pair(
                file,
                lines,
                (relation, Some((left.mutation.kind, right.mutation.kind))),
                &edits,
                expected,
                report,
            );
        }
    }
}

fn check_pair(
    file: &str,
    lines: &[&str],
    label: (Relation, Option<(Mistake, Mistake)>),
    edits: &[(usize, String)],
    mut expected: Vec<LocatedError>,
    report: &mut Report,
) {
    let source = edited_source(lines, edits);
    let reading = spec::read(&source);
    let mut found = errors(&reading.diagnostics);
    // Compare the full multiset even when several errors point to the very same column.
    let order = |&(at, kind): &LocatedError| (at, kind as usize);
    expected.sort_unstable_by_key(order);
    found.sort_unstable_by_key(order);
    let counts = report.pairs.entry(label.0).or_default();
    counts.cases += 1;
    let hidden_unique = label.0 == Relation::UnrelatedUnique
        && !matches!(&found[..], [(field, Kind::UnrecognizedLine), (unique, Kind::UnknownUniqueField)]
            if field.line == edits[0].0 + 1 && unique.line == edits[1].0 + 1);
    let problem = diagnostic_problem(&source, &reading.diagnostics);
    if found != expected || hidden_unique || problem.is_some() {
        counts.failures += 1;
        let mut missing = expected.clone();
        let mut extra = Vec::new();
        for error in found {
            if let Some(index) = missing.iter().position(|&wanted| wanted == error) {
                missing.remove(index);
            } else {
                extra.push(error.1);
            }
        }
        let missing: Vec<_> = missing.into_iter().map(|(_, kind)| kind).collect();
        let reason =
            problem.unwrap_or(if hidden_unique && missing.is_empty() && extra.is_empty() {
                "the fixture needs an error on both edited lines"
            } else {
                "errors differ from isolated mutations"
            });
        println!("  expected {expected:?}");
        report.failure(
            file,
            label,
            edits,
            &reading.diagnostics,
            format!("pair: {reason}; missing {missing:?}, extra {extra:?}"),
        );
    }
}

fn unrelated_unique(file: &str, lines: &[&str], report: &mut Report) {
    let field = lines
        .iter()
        .position(|line| *line == "    a label Text")
        .unwrap();
    let unique = lines
        .iter()
        .position(|line| *line == "    unique label")
        .unwrap();
    let edits = [
        (field, "    a label Text !".into()),
        (unique, "    unique text".into()),
    ];
    // The field's type and the uniqueness line's field reference are in different namespaces.
    let expected = edits
        .iter()
        .flat_map(|edit| {
            errors(&spec::read(&edited_source(lines, std::slice::from_ref(edit))).diagnostics)
        })
        .collect();
    check_pair(
        file,
        lines,
        (Relation::UnrelatedUnique, None),
        &edits,
        expected,
        report,
    );
}

fn check_concept(file: &str, source: &str, report: &mut Report) {
    let original = spec::read(source);
    assert!(
        original.diagnostics.is_empty(),
        "{file}: {:?}",
        original.diagnostics
    );
    let lines: Vec<_> = source.lines().collect();
    let state = state_lines(&lines, &original.concept.unwrap().state);
    let singles = single_cases(file, &lines, &state, &original.schema.unwrap(), report);
    pair_cases(file, &lines, &state, &singles, report);
}

fn missing_set_singular_with_an_unrelated_unique(report: &mut Report) {
    let source = with_state(PEOPLE);
    assert!(spec::read(&source).diagnostics.is_empty());
    let lines: Vec<_> = source.lines().collect();
    let first = common::FIRST_STATE_LINE;
    // Unlike a spelling repair, removing the singular intentionally changes
    // the schema. Its dependent lookups must not hide a separate field error.
    check_pair(
        "people.concept",
        &lines,
        (Relation::MissingSetSingular, None),
        &[
            (first - 1, "  a set of People with".into()),
            (first + 1, "    unique missing".into()),
        ],
        vec![
            (
                Position {
                    line: first,
                    column: 12,
                },
                Kind::MissingSetSingular,
            ),
            (
                Position {
                    line: first + 2,
                    column: 12,
                },
                Kind::UnknownUniqueField,
            ),
        ],
        report,
    );
}

#[test]
fn ordinary_state_mistakes() {
    let mut report = Report::default();
    for path in concept_files("examples") {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        check_concept(
            path.file_name().unwrap().to_str().unwrap(),
            &source,
            &mut report,
        );
    }
    for (file, fixture) in [
        ("subset-stage.concept", SUBSET_STAGE),
        ("set-field.concept", SET_FIELD),
        ("parameter-set.concept", PARAMETER_SET),
    ] {
        let source = with_state(fixture);
        check_concept(file, &source, &mut report);
        if file == "set-field.concept" {
            unrelated_unique(file, &source.lines().collect::<Vec<_>>(), &mut report);
        }
    }
    missing_set_singular_with_an_unrelated_unique(&mut report);
    report.check_baseline();
}
