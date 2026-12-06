//! Exercise state recovery through the public reader with repeatable one- and two-line mistakes.

mod common;
#[path = "mistakes/mutations.rs"]
mod mutations;
#[path = "mistakes/report.rs"]
mod report;

use std::collections::BTreeMap;

use common::{concept_files, with_state};
use mutations::{Expectation, Mistake, Mutation, StateLine, four_spaces, mutations, state_lines};
use report::{Relation, Report};
use spec::{Diagnostic, Kind, Position, Severity};

// Lower these as recovery improves.
const SINGLE_FAILURE_BASELINE: usize = 20;
const PAIR_FAILURE_BASELINE: usize = 0;
const SCHEMA_FAILURE_BASELINE: usize = 3;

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

struct Single {
    mutation: Mutation,
    errors: Vec<LocatedError>,
}

fn check_mutation(
    file: &str,
    lines: &[&str],
    mutation: &Mutation,
    schema: &spec::schema::Schema,
    structure_sites: &[usize],
    report: &mut Report,
) -> Option<Vec<LocatedError>> {
    let kind = mutation.kind;
    let source = edited_source(lines, &mutation.edits);
    let reading = spec::read(&source);
    let found = errors(&reading.diagnostics);
    let number = mutation.error_line;
    let at_edit = |kind: Kind, severity: Severity| {
        matches!(&reading.diagnostics[..], [d]
            if d.at.line == number && d.kind == kind && d.severity == severity)
    };
    let matches_oracle = match mutation.expectation {
        Expectation::Clean | Expectation::ValidChange => reading.diagnostics.is_empty(),
        Expectation::Warning(kind) => at_edit(kind, Severity::Warning),
        Expectation::Repair(kind) | Expectation::Alternate(kind) => at_edit(kind, Severity::Error),
        Expectation::ExtraWith => {
            matches!(&found[..], [(at, Kind::UnrecognizedLine | Kind::EmptyWith | Kind::SeqFieldBlock)] if at.line == number)
        }
        Expectation::Structure => matches!(&found[..], [(at, kind)]
            if (structure_sites.contains(&at.line)
                || mutation.edits.iter().any(|(index, _)| at.line == index + 1))
            && matches!(kind, Kind::IndentedTooFar | Kind::IndentedTooLittle | Kind::MissingWith | Kind::EmptyWith)),
    };
    let problem = diagnostic_problem(&source, &reading.diagnostics);
    let single_failure = !matches_oracle || problem.is_some();
    let same_schema = mutation.expectation.same_schema();
    let schema_failure = same_schema && reading.schema.as_ref() != Some(schema);
    // A missing diagnostic or a failure of a new exact invariant must
    // not be masked by a recovery improvement elsewhere in the corpus.
    assert!(
        !reading.diagnostics.is_empty()
            || matches!(
                mutation.expectation,
                Expectation::Clean | Expectation::ValidChange
            ),
        "{file} {kind:?} at line {number}: expected a diagnostic"
    );
    if matches!(
        kind,
        Mistake::Tab | Mistake::FourSpaces | Mistake::SplitWrap
    ) {
        assert!(
            !single_failure && !schema_failure,
            "{file} {kind:?} at line {number}: diagnostics {:?}, schema changed: {schema_failure}",
            reading.diagnostics
        );
    }
    let counts = report.singles.entry(kind).or_default();
    counts.cases += 1;
    counts.valid += usize::from(matches_oracle && reading.diagnostics.is_empty());
    counts.failures += usize::from(single_failure);
    counts.schema_cases += usize::from(same_schema);
    counts.schema_failures += usize::from(schema_failure);

    if single_failure || schema_failure {
        let shape = error_shape(
            &found,
            number,
            structure_sites.first().copied().unwrap_or(0),
        );
        let reason = problem.unwrap_or(if single_failure {
            "diagnostics differ from the mutation's expectation"
        } else {
            "schema differs from the original"
        });
        report.failure(
            file,
            kind,
            &mutation.edits,
            &reading.diagnostics,
            format!("{reason}; {shape}"),
        );
    }
    (!single_failure
        && matches!(mutation.expectation, Expectation::Repair(_))
        && mutation.edits.len() == 1
        && !mutation.edits[0].1.contains('\n'))
    .then_some(found)
}

fn single_cases(
    file: &str,
    lines: &[&str],
    state: &[StateLine],
    schema: &spec::schema::Schema,
    report: &mut Report,
) -> Vec<Vec<Single>> {
    check_mutation(file, lines, &four_spaces(lines), schema, &[], report);
    state
        .iter()
        .enumerate()
        .map(|(index, line)| {
            // A block correction can start at its opener, its last sibling, or
            // the next line when repairing the remainder of a displaced block.
            let sites = [
                line.owner + 1,
                state
                    .get(index.wrapping_sub(1))
                    .map_or(0, |line| line.index + 1),
                state.get(index + 1).map_or(0, |line| line.index + 1),
            ];
            mutations(line, &state[index + 1..])
                .into_iter()
                .filter_map(|mut mutation| {
                    mutation.expectation =
                        alternate_reading(file, lines[line.index].trim(), &mutation);
                    let errors = check_mutation(file, lines, &mutation, schema, &sites, report)?;
                    Some(Single { mutation, errors })
                })
                .collect()
        })
        .collect()
}

fn alternate_reading(file: &str, line: &str, mutation: &Mutation) -> Expectation {
    if !matches!(mutation.expectation, Expectation::Structure) {
        return mutation.expectation;
    }
    // These particular edits make other valid SSF. The nested declarations
    // become collection fields of the preceding set, and the rule moves
    // from the concept into the preceding block.
    match (mutation.kind, file, line) {
        (Mistake::BlockShift, "Flagging.concept", "a set of Dismissed Flags with")
        | (Mistake::BlockShift, "Publishing.concept", "a set of Published Items with")
        | (Mistake::BlockShift, "Sessioning.concept", "a set of Sessions with")
        | (
            Mistake::BlockShift,
            "Sharing.concept",
            "a set of Direct Shares with" | "a set of Group Shares with",
        )
        | (Mistake::BlockShift, "parameter-set.concept", "a set of Batches with")
        | (Mistake::TooFar, "Listing.concept", "Rule: a list holds at most 100 items") => {
            Expectation::ValidChange
        }
        (Mistake::TooLittle, "set-field.concept", "unique label")
            if mutation.edits[0].1.starts_with("    unique") =>
        {
            Expectation::Alternate(Kind::RepeatedUnique)
        }
        _ => mutation.expectation,
    }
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
