//! Generated mistakes must produce ordinary diagnostics throughout the reader.

mod common;

use std::collections::HashSet;

use common::{concept_files, with_state};
use spec::Kind;

const PIECES: [&str; 32] = [
    "concept",
    "Example",
    "[Item]",
    "[",
    "]",
    ",",
    "purpose",
    "principle",
    "state",
    "actions",
    "queries",
    "a",
    "an",
    "set",
    "seq",
    "of",
    "optional",
    "unique",
    "with",
    "is",
    "or",
    "and",
    "Rule:",
    "Items",
    "Status",
    "Draft,",
    "(Item)",
    "title",
    "--",
    "\t",
    "Başlıq",
    "ı",
];

/// A small deterministic random number generator, so failures can be replayed.
struct Random(u64);

impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }
}

fn random_line(random: &mut Random) -> String {
    let mut line = " ".repeat(random.next(7));
    for _ in 0..random.next(7) {
        line.push_str(PIECES[random.next(PIECES.len())]);
        line.push(' ');
    }
    line
}

fn read_checked(source: &str, case: &str) {
    let reading = spec::read(source);
    let lines: Vec<_> = source.lines().collect();
    for diagnostic in &reading.diagnostics {
        let at = diagnostic.at;
        let line = at.line.checked_sub(1).and_then(|index| lines.get(index));
        // The missing-header diagnostic points to line 1 even in an empty file.
        let line = line.or_else(|| (source.is_empty() && at.line == 1).then_some(&""));
        assert_ne!(
            diagnostic.kind,
            Kind::Internal,
            "{case}:\n{source}\n{diagnostic:?}"
        );
        assert!(
            line.is_some_and(|line| (1..=line.chars().count() + 1).contains(&at.column)),
            "{case}:\n{source}\n{diagnostic:?}"
        );
    }
    assert!(
        reading
            .diagnostics
            .windows(2)
            .all(|pair| pair[0].at <= pair[1].at),
        "{case}:\n{source}\n{:?}",
        reading.diagnostics
    );
}

#[test]
fn random_files_never_panic() {
    let mut random = Random(0x5eed_c0de);
    let mut seen = HashSet::new();
    for case in 0..50 {
        let lines: Vec<_> = (0..random.next(12))
            .map(|_| random_line(&mut random))
            .collect();
        let source = lines.join("\n");
        if seen.insert(source.clone()) {
            read_checked(&source, &format!("random file {case}"));
        }
    }
}

#[test]
fn random_state_lines_never_panic() {
    let mut random = Random(0x5eed_57a7e);
    let mut seen = HashSet::new();
    let lines: Vec<_> = (0..300)
        .map(|_| random_line(&mut random))
        .filter(|line| seen.insert(line.clone()))
        .collect();
    for (case, batch) in lines.chunks(20).enumerate() {
        let mut state = vec!["a set of Notes with", "  a Title"];
        state.extend(batch.iter().map(String::as_str));
        read_checked(&with_state(&state), &format!("random state {case}"));
    }
}

#[derive(Clone, Copy, Debug)]
enum Mutation {
    Drop,
    Repeat,
    Swap,
}

impl Mutation {
    fn apply(
        self,
        parts: &mut Vec<&str>,
        count: usize,
        index: impl Fn(usize) -> usize,
        random: &mut Random,
    ) -> bool {
        if count == 0 || (count == 1 && matches!(self, Self::Swap)) {
            return false;
        }
        let chosen = random.next(count);
        let first = index(chosen);
        match self {
            Self::Drop => {
                parts.remove(first);
            }
            Self::Repeat => parts.insert(first, parts[first]),
            Self::Swap => {
                let second = index((chosen + 1 + random.next(count - 1)) % count);
                parts.swap(first, second);
            }
        }
        true
    }
}

#[test]
fn dropping_example_lines_and_words_never_panics() {
    mutated(Mutation::Drop, 0x5eed_ea11);
}

#[test]
fn repeating_example_lines_and_words_never_panics() {
    mutated(Mutation::Repeat, 0x5eed_ea12);
}

#[test]
fn swapping_example_lines_and_words_never_panics() {
    mutated(Mutation::Swap, 0x5eed_ea13);
}

fn mutated(mutation: Mutation, seed: u64) {
    let mut random = Random(seed);
    let mut seen = HashSet::new();
    for path in concept_files("examples") {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        mutate_example(
            &source,
            &path.display().to_string(),
            mutation,
            &mut random,
            &mut seen,
        );
    }
}

#[test]
fn an_empty_state_can_skip_unavailable_mutations() {
    for mutation in [Mutation::Drop, Mutation::Repeat, Mutation::Swap] {
        let mut seen = HashSet::new();
        let source = with_state(&[]);
        assert!(spec::read(&source).diagnostics.is_empty());
        mutate_example(&source, "empty state", mutation, &mut Random(1), &mut seen);
        assert_eq!(seen.len(), usize::from(!matches!(mutation, Mutation::Swap)));
    }
}

fn mutate_example(
    source: &str,
    label: &str,
    mutation: Mutation,
    random: &mut Random,
    seen: &mut HashSet<String>,
) {
    let original: Vec<_> = source.lines().collect();
    let header = original
        .iter()
        .position(|line| line.starts_with("concept "))
        .unwrap();
    let state_start = original.iter().position(|line| *line == "state").unwrap() + 1;
    let state_end = state_start
        + original[state_start..]
            .iter()
            .take_while(|line| line.trim().is_empty() || line.starts_with(' '))
            .count();
    let line_indices: Vec<_> = std::iter::once(header)
        .chain((state_start..state_end).filter(|&index| !original[index].trim().is_empty()))
        .collect();
    let word_lines: Vec<_> = (state_start..state_end)
        .filter(|&index| original[index].split_whitespace().take(2).count() == 2)
        .collect();

    for case in 0..8 {
        let mut lines = original.clone();
        if mutation.apply(&mut lines, line_indices.len(), |i| line_indices[i], random) {
            let source = lines.join("\n");
            if seen.insert(source.clone()) {
                read_checked(
                    &source,
                    &format!("{label}: {mutation:?} lines, case {case}"),
                );
            }
        }

        if word_lines.is_empty() {
            continue;
        }
        let mut lines = original.clone();
        let index = word_lines[random.next(word_lines.len())];
        let line = lines[index];
        let leading = &line[..line.len() - line.trim_start().len()];
        let mut words: Vec<_> = line.split_whitespace().collect();
        let count = words.len();
        mutation.apply(&mut words, count, |i| i, random);
        let changed = format!("{leading}{}", words.join(" "));
        lines[index] = &changed;
        let source = lines.join("\n");
        if seen.insert(source.clone()) {
            read_checked(
                &source,
                &format!("{label}: {mutation:?} words, case {case}"),
            );
        }
    }
}
