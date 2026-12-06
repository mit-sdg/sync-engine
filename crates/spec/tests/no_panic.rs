//! No input makes the reader panic. The inputs are random files built from
//! pieces of real `.concept` syntax, so they reach deep into the grammar.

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

#[test]
fn random_files_never_panic() {
    let mut random = Random(0x5eed_c0de);
    for _ in 0..3000 {
        let mut file = String::new();
        for _ in 0..random.next(12) {
            file.push_str(&" ".repeat(random.next(7)));
            for _ in 0..random.next(7) {
                file.push_str(PIECES[random.next(PIECES.len())]);
                file.push(' ');
            }
            file.push('\n');
        }
        let reading = spec::read(&file);
        assert!(
            reading
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.kind != spec::Kind::Internal),
            "{file}"
        );
    }
}
