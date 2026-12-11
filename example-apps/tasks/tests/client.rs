use std::{fs, path::Path};

#[test]
fn http_contract_matches_the_registry() {
    tasks::http().check::<tasks::generated::App>().unwrap();
}

#[test]
fn client_matches_the_snapshot() {
    let client = transport_http::client_ts::<tasks::generated::App>(&tasks::http()).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("client.ts");
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(path, client).unwrap();
    } else {
        assert_eq!(client, fs::read_to_string(path).unwrap());
    }
}
