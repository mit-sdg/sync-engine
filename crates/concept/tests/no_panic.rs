//! The reader must handle arbitrary input without panicking.

mod common;

use std::collections::HashSet;

use common::with_state;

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

#[test]
fn random_files_never_panic() {
    let mut random = Random(0x5eed_c0de);
    let mut seen = HashSet::new();
    for _ in 0..50 {
        let lines: Vec<_> = (0..random.next(12))
            .map(|_| random_line(&mut random))
            .collect();
        let source = lines.join("\n");
        if seen.insert(source.clone()) {
            concept::read(&source);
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
    for batch in lines.chunks(20) {
        let mut state = vec!["a set of Notes with", "  a Title"];
        state.extend(batch.iter().map(String::as_str));
        concept::read(&with_state(&state));
    }
}
