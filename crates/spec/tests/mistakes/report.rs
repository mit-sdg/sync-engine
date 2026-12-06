use std::collections::BTreeMap;

use spec::Diagnostic;

use super::{Mistake, PAIR_FAILURE_BASELINE, SCHEMA_FAILURE_BASELINE, SINGLE_FAILURE_BASELINE};

#[derive(Default)]
pub struct SingleCounts {
    pub cases: usize,
    pub valid: usize,
    pub failures: usize,
    pub schema_cases: usize,
    pub schema_failures: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Relation {
    DifferentDeclarations,
    SameBlock,
    SharedWord,
    UnrelatedUnique,
    MissingSetSingular,
}

#[derive(Default)]
pub struct PairCounts {
    pub cases: usize,
    pub failures: usize,
}

#[derive(Default)]
pub struct Report {
    pub singles: BTreeMap<Mistake, SingleCounts>,
    pub pairs: BTreeMap<Relation, PairCounts>,
    shapes: BTreeMap<String, usize>,
}

impl Report {
    pub fn failure(
        &mut self,
        file: &str,
        label: impl std::fmt::Debug,
        edits: &[(usize, String)],
        diagnostics: &[Diagnostic],
        shape: String,
    ) {
        *self.shapes.entry(shape.clone()).or_default() += 1;
        let changes: Vec<_> = edits
            .iter()
            .map(|(index, text)| (index + 1, text))
            .collect();
        let found: Vec<_> = diagnostics
            .iter()
            .map(|d| (d.at.line, d.at.column, d.kind, d.severity))
            .collect();
        println!("{file} {label:?} {changes:?}: {shape}; got {found:?}");
    }

    pub fn check_baseline(self) {
        let mut single_failures = 0;
        let mut schema_failures = 0;
        let mut pair_failures = 0;
        for (kind, counts) in self.singles {
            println!(
                "{kind:?}: {} variants, {} valid, {} single failures, {} schema failures / {} checked",
                counts.cases,
                counts.valid,
                counts.failures,
                counts.schema_failures,
                counts.schema_cases
            );
            single_failures += counts.failures;
            schema_failures += counts.schema_failures;
        }
        for (relation, counts) in self.pairs {
            println!(
                "{relation:?}: {} pair failures / {} checked",
                counts.failures, counts.cases
            );
            pair_failures += counts.failures;
        }
        let mut shapes: Vec<_> = self.shapes.into_iter().collect();
        shapes.sort_by(|(left, n), (right, m)| m.cmp(n).then_with(|| left.cmp(right)));
        for (shape, count) in shapes.into_iter().take(10) {
            println!("{count:>3} {shape}");
        }
        println!(
            "Failures: {single_failures} single, {pair_failures} pair, {schema_failures} schema"
        );
        let counts = [
            (single_failures, SINGLE_FAILURE_BASELINE),
            (pair_failures, PAIR_FAILURE_BASELINE),
            (schema_failures, SCHEMA_FAILURE_BASELINE),
        ];
        assert!(
            counts
                .into_iter()
                .all(|(found, baseline)| found <= baseline),
            "failure counts exceeded the baseline ({SINGLE_FAILURE_BASELINE} single, \
             {PAIR_FAILURE_BASELINE} pair, {SCHEMA_FAILURE_BASELINE} schema)"
        );
    }
}
