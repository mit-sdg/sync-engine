use std::{fs, path::Path, process::Command};

use transport_http::{Contract, client_ts};

use super::support::{Fixture, Server, contract, run, settings};

#[test]
fn generated_blog_client() {
    let contract = contract();
    let source = client_ts::<Fixture>(&contract).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/blog");
    let snapshot = fixtures.join("client.ts");
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(&snapshot, source).unwrap();
    } else {
        assert_eq!(source, fs::read_to_string(&snapshot).unwrap());
    }

    check(
        Command::new("npx").current_dir(&fixtures).args([
            "--offline",
            "--yes",
            "--package",
            "typescript@5.9.3",
            "tsc",
            "--strict",
            "--exactOptionalPropertyTypes",
            "--noEmit",
            "--target",
            "ES2022",
            "client.ts",
            "usage.ts",
        ]),
        "Cache TypeScript 5.9.3 with `npx --yes --package typescript@5.9.3 tsc --version`.",
    );

    let server = Server::start(settings(), Default::default());
    run(server.ready());
    check(
        Command::new("bun").current_dir(fixtures).args([
            "run",
            "live.ts",
            &format!("http://{}/", server.addr),
        ]),
        "The live client test requires Bun on PATH.",
    );
    server.finish().unwrap();
}

#[test]
fn client_refuses_an_invalid_contract() {
    let contract = Contract::new("api?x");
    assert_eq!(
        client_ts::<Fixture>(&contract).unwrap_err(),
        contract.check::<Fixture>().unwrap_err(),
    );
}

fn check(command: &mut Command, help: &str) {
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("Could not start {command:?}: {error}\n{help}"));
    assert!(
        output.status.success(),
        "{command:?} exited with {}\n{}{}\n{help}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}
