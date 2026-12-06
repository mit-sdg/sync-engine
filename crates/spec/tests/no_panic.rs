//! Generated mistakes must produce ordinary diagnostics throughout the reader.

mod common;

use common::{concept_files, kinds, with_state};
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

fn assert_no_internal(source: &str, case: &str) -> spec::Reading {
    let reading = spec::read(source);
    assert!(
        !kinds(&reading).contains(&Kind::Internal),
        "{case}:\n{source}\n{:?}",
        reading.diagnostics,
    );
    reading
}

#[test]
fn random_files_never_panic() {
    let mut random = Random(0x5eed_c0de);
    for case in 0..1000 {
        let lines: Vec<_> = (0..random.next(12))
            .map(|_| random_line(&mut random))
            .collect();
        assert_no_internal(&lines.join("\n"), &format!("random file {case}"));
    }
}

#[test]
fn random_state_lines_never_panic() {
    let mut random = Random(0x5eed_57a7e);
    for case in 0..2000 {
        let random_lines: Vec<_> = (0..random.next(12))
            .map(|_| random_line(&mut random))
            .collect();
        let mut lines = vec!["a set of Notes with", "  a Title"];
        lines.extend(random_lines.iter().map(String::as_str));
        let reading = assert_no_internal(&with_state(&lines), &format!("random state {case}"));
        assert!(
            reading.schema.is_some(),
            "random state {case} did not reach the checker"
        );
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
    for path in concept_files("examples") {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        let original: Vec<_> = source.lines().collect();
        let word_lines: Vec<_> = original
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                (line.split_whitespace().take(2).count() == 2).then_some(index)
            })
            .collect();

        for mutation in [Mutation::Drop, Mutation::Repeat, Mutation::Swap] {
            for case in 0..64 {
                let mut lines = original.clone();
                mutation.apply(&mut lines, &mut random);
                assert_no_internal(
                    &lines.join("\n"),
                    &format!("{}: {mutation:?} lines, case {case}", path.display()),
                );

                let mut lines = original.clone();
                let index = word_lines[random.next(word_lines.len())];
                let line = lines[index];
                let leading = &line[..line.len() - line.trim_start().len()];
                let mut words: Vec<_> = line.split_whitespace().collect();
                mutation.apply(&mut words, &mut random);
                let changed = format!("{leading}{}", words.join(" "));
                lines[index] = &changed;
                assert_no_internal(
                    &lines.join("\n"),
                    &format!("{}: {mutation:?} words, case {case}", path.display()),
                );
            }
        }
    }
}
