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

fn read_checked(source: &str, case: &str) -> spec::Reading {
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
    reading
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
    for case in 0..300 {
        let line = random_line(&mut random);
        if seen.insert(line.clone()) {
            let source = with_state(&["a set of Notes with", "  a Title", &line]);
            let reading = read_checked(&source, &format!("random state {case}"));
            assert!(
                reading.schema.is_some(),
                "random state {case} did not reach the checker"
            );
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Mutation {
    Drop,
    Repeat,
    Swap,
}

impl Mutation {
    fn apply(self, parts: &mut Vec<&str>, random: &mut Random) {
        let first = random.next(parts.len());
        match self {
            Self::Drop => {
                parts.remove(first);
            }
            Self::Repeat => parts.insert(first, parts[first]),
            Self::Swap => {
                let second = (first + 1 + random.next(parts.len() - 1)) % parts.len();
                parts.swap(first, second);
            }
        }
    }
}

#[test]
fn mutated_example_lines_and_words_never_panic() {
    let mut random = Random(0x5eed_ea11);
    let mut seen = HashSet::new();
    for path in concept_files("examples") {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        let original: Vec<_> = source.lines().collect();
        let state_start = original.iter().position(|line| *line == "state").unwrap() + 1;
        let word_lines: Vec<_> = original
            .iter()
            .enumerate()
            .skip(state_start)
            .take_while(|(_, line)| line.trim().is_empty() || line.starts_with(' '))
            .filter_map(|(index, line)| {
                (line.split_whitespace().take(2).count() == 2).then_some(index)
            })
            .collect();

        for mutation in [Mutation::Drop, Mutation::Repeat, Mutation::Swap] {
            // Sixteen cases per mutation: eight whole-line and eight word mutations.
            for case in 0..8 {
                let mut lines = original.clone();
                mutation.apply(&mut lines, &mut random);
                let source = lines.join("\n");
                if seen.insert(source.clone()) {
                    read_checked(
                        &source,
                        &format!("{}: {mutation:?} lines, case {case}", path.display()),
                    );
                }

                let mut lines = original.clone();
                let index = word_lines[random.next(word_lines.len())];
                let line = lines[index];
                let leading = &line[..line.len() - line.trim_start().len()];
                let mut words: Vec<_> = line.split_whitespace().collect();
                mutation.apply(&mut words, &mut random);
                let changed = format!("{leading}{}", words.join(" "));
                lines[index] = &changed;
                let source = lines.join("\n");
                if seen.insert(source.clone()) {
                    read_checked(
                        &source,
                        &format!("{}: {mutation:?} words, case {case}", path.display()),
                    );
                }
            }
        }
    }
}
