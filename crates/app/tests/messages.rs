mod common;

use std::{fs, path::Path};

#[test]
fn messages_for_bad_apps_match_snapshots() {
    let bad = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/apps/bad");
    let mut paths: Vec<_> = fs::read_dir(bad)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "app"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    let concepts = common::blog_concepts();
    let update = std::env::var_os("UPDATE_EXPECTED").is_some();
    for path in paths {
        let text = fs::read_to_string(&path).unwrap();
        let reading = app::read(&text, &concepts);
        assert!(reading.app.is_none(), "{}", path.display());
        assert!(!reading.diagnostics.is_empty(), "{}", path.display());
        let messages: Vec<_> = reading
            .diagnostics
            .iter()
            .map(|diagnostic| format!("{:?} {diagnostic}", diagnostic.kind))
            .collect();
        let actual = messages.join("\n") + "\n";
        let expected = path.with_extension("expected");
        if update {
            fs::write(&expected, actual).unwrap();
        } else {
            assert_eq!(
                actual,
                fs::read_to_string(&expected).unwrap(),
                "{}",
                path.display()
            );
        }
    }
}
