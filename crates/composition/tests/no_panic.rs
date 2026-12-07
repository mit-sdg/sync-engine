#[test]
fn random_files_never_panic() {
    let pieces = [
        "reaction",
        "when",
        "request",
        "view",
        "constant",
        "check",
        "answer",
        "on",
        "after",
        "then",
        "else",
        "where",
        "for each",
        "otherwise",
        "at",
        "and",
        "or",
        "is",
        "=",
        "Act",
        "A.go(x)",
        "(",
        ")",
        "[",
        "]",
        ",",
        ":",
        "\"",
        "\\\\",
        "--",
        "Başlıq",
        "ı",
        "\t",
        "💬",
        " ",
        "\r",
        "\0",
    ];
    let mut state = 0x5eed_c0de_u64;
    let mut next = |below| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as usize % below
    };
    for _ in 0..400 {
        let mut source = String::new();
        if next(2) == 0 {
            source.push_str("request example()\n");
        }
        for _ in 0..next(12) {
            source.push_str(&" ".repeat(next(9)));
            for _ in 0..next(12) {
                source.push_str(pieces[next(pieces.len())]);
                if next(2) == 0 {
                    source.push(' ');
                }
            }
            source.push('\n');
        }
        composition::read(&source);
    }
}

#[test]
fn deep_or_long_inputs_never_panic() {
    let nested = |depth| {
        format!(
            "request harmless()\n  answer (x: {}3{})\n",
            "(".repeat(depth),
            ")".repeat(depth)
        )
    };
    assert!(composition::read(&nested(32)).diagnostics.is_empty());
    assert_eq!(
        composition::read(&nested(20_000)).diagnostics[0].kind,
        composition::Kind::Nesting
    );

    let many = format!("view all()\n  {}true\n", "x and ".repeat(20_000));
    assert!(composition::read(&many).diagnostics.is_empty());

    let mut blocks = "request nested()\n".to_owned();
    for depth in 1..=150 {
        blocks.push_str(&format!("{}if true\n", "  ".repeat(depth)));
    }
    assert_eq!(
        composition::read(&blocks).diagnostics[0].kind,
        composition::Kind::Nesting
    );
}
