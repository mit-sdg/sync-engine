use engine::{
    Origin, Pairs, Ref, Sequence, Set, Store, Time, TraceId,
    wire::{BadInput, Decimal, Value, Wire, WireCx},
};

fn text(value: &str) -> Value {
    Value::String(value.into())
}

#[test]
fn identities_keep_their_first_name_and_decode_only_the_allowed_origins() {
    let mut store = Store::new().unwrap();
    let cats = Origin::new(&mut store).unwrap();
    let posts = Origin::new(&mut store).unwrap();
    let users = Origin::new(&mut store).unwrap();
    let mut cx = WireCx::default();
    cx.register_origin("Topics.Categories", cats).unwrap();
    cx.register_origin("Renamed.Categories", cats).unwrap();
    cx.register_origin("Posting.Posts", posts).unwrap();
    cx.register_origin("Users.Users", users).unwrap();
    assert!(matches!(
        cx.register_origin("Topics.Categories", users),
        Err(BadInput::OriginNameConflict(_))
    ));

    let id = store.flow(0, 0, |flow| cats.allocate(flow)).unwrap();
    let union = [cats, posts];
    assert_eq!(id.encode(&cx), text("Topics.Categories/1"));
    assert_eq!(
        cx.decode_identity(&text("Renamed.Categories/1"), &union),
        Ok(id)
    );
    assert!(
        cx.decode_identity(&text("Posting.Posts/999"), &union)
            .is_ok()
    );
    assert_eq!(
        cx.decode_identity(&text("Users.Users/1"), &union),
        Err(BadInput::WrongIdentityKind)
    );
    assert_eq!(
        Ref::decode(&id.encode(&cx), &cx),
        Err(BadInput::WrongIdentityKind)
    );
    cx.set_kind::<Ref>(&union);
    assert_eq!(Ref::decode(&id.encode(&cx), &cx), Ok(id));
    for malformed in [
        "Topics.Categories/0",
        "Topics.Categories/01",
        "Topics.Categories/+1",
        "Topics.Categories/1/2",
        "Topics.Categories/",
        "Topics.Categories/-3",
        "Topics.Categories/18446744073709551616",
        "Topics.Categories/ 1",
        "Unknown.Origin/1",
        "Topics.Categories",
        "/1",
    ] {
        assert_eq!(
            Ref::decode(&text(malformed), &cx),
            Err(BadInput::InvalidIdentity),
            "{malformed}"
        );
    }
    assert_eq!(
        Ref::decode(&Value::Integer(1), &cx),
        Err(BadInput::InvalidIdentity)
    );
    let mut other_store = Store::new().unwrap();
    let elsewhere = Origin::new(&mut other_store).unwrap();
    let other = other_store
        .flow(0, 0, |flow| elsewhere.allocate(flow))
        .unwrap();
    assert_eq!(other.encode(&cx), Value::Null);
}

#[test]
fn ordered_objects_distinguish_a_missing_key_from_null() {
    let cx = WireCx::default();
    let value = Value::Object(vec![
        ("size".into(), Value::Integer(20)),
        ("note".into(), Value::Null),
        ("title".into(), text("Bread")),
    ]);
    assert_eq!(value.field("missing"), Ok(None));
    assert_eq!(value.field("note"), Ok(Some(&Value::Null)));
    assert_eq!(
        Option::<String>::decode(value.required_field("note").unwrap(), &cx),
        Ok(None)
    );
    assert!(matches!(
        value.required_field("missing"),
        Err(BadInput::MissingField(_))
    ));
    assert_eq!(Value::decode(&value.encode(&cx), &cx), Ok(value));
    let duplicate = Value::Object(vec![
        ("note".into(), Value::Null),
        ("note".into(), text("x")),
    ]);
    assert!(matches!(
        duplicate.field("note"),
        Err(BadInput::DuplicateField(_))
    ));
}

#[test]
fn decimals_are_exact_and_accept_integers() {
    let cx = WireCx::default();
    for (value, normalized) in [
        (Value::Integer(-17), "-17"),
        (Value::Decimal("-000.0100".into()), "-0.01"),
        (Value::Decimal("-00.000".into()), "0"),
        (
            Value::Decimal("123456789123456789123456789.000000000123456789".into()),
            "123456789123456789123456789.000000000123456789",
        ),
    ] {
        let decimal = Decimal::decode(&value, &cx).unwrap();
        assert_eq!(decimal.as_str(), normalized);
        assert_eq!(decimal.encode(&cx), Value::Decimal(normalized.into()));
    }
    assert!(Decimal::decode(&text("1.0"), &cx).is_err());
    for malformed in ["1.", ".5", "1.2.3", "1e2", "", "NaN", " 3"] {
        assert!(Decimal::parse(malformed).is_err());
    }
}

#[test]
fn engine_collections_and_numbers_round_trip() -> Result<(), BadInput> {
    let cx = WireCx::default();
    let list = Value::List(vec![
        Value::Integer(2),
        Value::Integer(1),
        Value::Integer(2),
    ]);
    assert_eq!(Sequence::<u8>::decode(&list, &cx)?.encode(&cx), list);
    assert!(matches!(
        Set::<u8>::decode(&list, &cx),
        Err(BadInput::DuplicateElement)
    ));
    let mut pairs = Pairs::new();
    pairs.set("z".to_owned(), Time(u64::MAX));
    pairs.set("a".to_owned(), Time(0));
    let encoded = pairs.encode(&cx);
    assert_eq!(
        Pairs::<String, Time>::decode(&encoded, &cx)?.encode(&cx),
        encoded
    );
    assert_eq!(TraceId::decode(&TraceId(23).encode(&cx), &cx)?, TraceId(23));
    Ok(())
}
