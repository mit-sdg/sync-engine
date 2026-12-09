use transport_http::ExposureIssue;

use super::*;

#[test]
fn drivers_are_private_and_exposure_is_checked_at_startup() {
    let harness = Harness::open(None, NOW);
    let client = Client::new(harness.addr);
    for route in ["/api/mail%20pending", "/api/timing%20due"] {
        assert_eq!(
            client.send(route, None, Some(&json!({}))).unwrap().status,
            404
        );
    }
    let client_ts = transport_http::client_ts::<App>(&forum::http()).unwrap();
    assert!(forum_drivers::addresses().all(|address| !client_ts.contains(address)));
    harness.finish().unwrap();
    let result = serve(
        |_, _, _| panic!("invalid exposure started the app"),
        forum::http().expose(["timing due"]),
        Settings {
            drivers: vec![forum_drivers::timing()],
            ..Settings::default()
        },
        std::future::pending(),
    );
    assert!(matches!(result, Err(ServeError::Exposure(issues))
        if issues.contains(&ExposureIssue::MultipleTransports("timing due"))));
    let result = serve(
        |_, _, _| panic!("unserved requests started the app"),
        forum::http(),
        Settings::<App>::default(),
        std::future::pending(),
    );
    assert!(matches!(result, Err(ServeError::Exposure(issues))
        if issues.contains(&ExposureIssue::Unserved("mail sent"))));
}
