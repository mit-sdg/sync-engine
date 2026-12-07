use engine::{
    Origin, Pairs, Ref, Sequence, Set, Store, Time, TraceId,
    wire::{BadInput, Decimal, Shape, Value, Wire, WireCx},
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

    assert!(matches!(
        cx.register_origin("Invalid~Name", cats),
        Err(BadInput::InvalidOriginName(_))
    ));

    let id = store.flow(0, 0, |flow| cats.allocate(flow)).unwrap();
    let union = [cats, posts];
    assert_eq!(id.encode(&cx), text("Topics.Categories~1"));
    assert_eq!(
        cx.decode_identity(&text("Renamed.Categories~1"), &union),
        Ok(id)
    );
    assert!(
        cx.decode_identity(&text("Posting.Posts~999"), &union)
            .is_ok()
    );
    assert_eq!(
        cx.decode_identity(&text("Users.Users~1"), &union),
        Err(BadInput::WrongIdentityKind)
    );
    assert_eq!(
        Ref::decode(&id.encode(&cx), &cx),
        Err(BadInput::WrongIdentityKind)
    );
    cx.set_kind::<Ref>(&union);
    assert_eq!(Ref::decode(&id.encode(&cx), &cx), Ok(id));
    for malformed in [
        "Topics.Categories~0",
        "Topics.Categories~01",
        "Topics.Categories~+1",
        "Topics.Categories~1~2",
        "Topics.Categories~",
        "Topics.Categories~-3",
        "Topics.Categories~18446744073709551616",
        "Topics.Categories~ 1",
        "Unknown.Origin~1",
        "Topics.Categories",
        "~1",
        "Topics.Categories/1",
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

engine::wire_fields! {
    #[derive(Debug, PartialEq, Eq)]
    struct FieldPolicies {
        ordered: Vec<usize> => required("ordered"),
        maybe: Option<usize> => optional("maybe"),
        size: usize => defaulted("size", |_| Ok::<_, BadInput>(20)),
        unique: Vec<usize> => required_set("unique"),
    }
}

fn number_list(values: &[i128]) -> Value {
    Value::List(values.iter().copied().map(Value::Integer).collect())
}

#[test]
fn field_declarations_preserve_order_and_distinguish_missing_defaults_from_null() {
    let cx = WireCx::default();
    let fields = || {
        vec![
            ("unique", number_list(&[3, 2])),
            ("ordered", number_list(&[1, 1])),
        ]
    };
    let value = engine::wire::object(fields());
    let decoded = FieldPolicies::decode(&value, &cx).unwrap();
    assert_eq!(
        decoded,
        FieldPolicies {
            ordered: vec![1, 1],
            maybe: None,
            size: 20,
            unique: vec![3, 2]
        }
    );
    assert_eq!(
        decoded.encode(&cx),
        engine::wire::object(vec![
            ("ordered", number_list(&[1, 1])),
            ("maybe", Value::Null),
            ("size", Value::Integer(20)),
            ("unique", number_list(&[3, 2])),
        ])
    );
    let explicit_null =
        engine::wire::object_from(fields().into_iter().chain([("size", Value::Null)]));
    assert!(FieldPolicies::decode(&explicit_null, &cx).is_err());
}

#[test]
fn field_declarations_reject_duplicate_keys_and_duplicate_set_elements() {
    let cx = WireCx::default();
    let duplicate_key = engine::wire::object(vec![
        ("ordered", number_list(&[])),
        ("ordered", number_list(&[])),
        ("unique", number_list(&[])),
    ]);
    assert_eq!(
        FieldPolicies::decode(&duplicate_key, &cx),
        Err(BadInput::DuplicateField("ordered".into()))
    );
    let duplicate_element = engine::wire::object(vec![
        ("ordered", number_list(&[])),
        ("unique", number_list(&[2, 2])),
    ]);
    assert_eq!(
        FieldPolicies::decode(&duplicate_element, &cx),
        Err(BadInput::DuplicateElement)
    );
}

#[test]
fn wire_shapes_distinguish_numbers_and_collections() {
    assert_eq!(Time::shape(), Shape::Time);
    assert_eq!(Decimal::shape(), Shape::Decimal);
    assert_eq!(
        Sequence::<u8>::shape(),
        Shape::List(Box::new(Shape::Integer))
    );
    assert_eq!(Set::<u8>::shape(), Shape::Set(Box::new(Shape::Integer)));
    assert_eq!(
        Pairs::<String, Time>::shape(),
        Shape::List(Box::new(Shape::Tuple(vec![Shape::Text, Shape::Time])))
    );
}

#[test]
fn wire_safe_integer_check_includes_values_in_lists_and_objects() {
    let max = (1i128 << 53) - 1;
    let nested = |number| {
        Value::List(vec![Value::Object(vec![(
            "count".into(),
            Value::Integer(number),
        )])])
    };
    assert!(nested(max).has_only_safe_integers());
    assert!(nested(-max).has_only_safe_integers());
    assert!(!nested(max + 1).has_only_safe_integers());
    assert!(!nested(-max - 1).has_only_safe_integers());
}
