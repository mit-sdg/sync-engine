use engine::{
    Key, Origin, Relations, Single, Store, Table, TableOrder, TableSource,
    persistence::{
        Block, BlockKind, Change, ChangeSet, Collection, Journal, MemoryJournal, SchemaDescription,
    },
    wire::{Shape, Value, Wire, WireCx, json},
};

pub fn round_trip<T: Wire + PartialEq + Send + Sync + 'static>(
    kinds: impl Fn(&mut WireCx, Origin),
) {
    const ROW: Key = Key::new("Row");
    const IDENTITIES: Key = Key::new("Identities");
    let schema = SchemaDescription {
        blocks: vec![
            Block {
                name: "Fixture.Rows".into(),
                kind: BlockKind::Owned(Collection::Set),
                row: Default::default(),
            },
            Block {
                name: "Row".into(),
                kind: BlockKind::Singleton { required: false },
                row: Default::default(),
            },
        ],
        ..Default::default()
    };
    let install = || {
        let mut store = Store::new().unwrap();
        let relations = Relations::new(&mut store, &[ROW, IDENTITIES]);
        let identities = Table::<()>::new(
            &mut store,
            relations,
            IDENTITIES,
            TableOrder::Set,
            TableSource::Owned,
            |_, _, _, _| {},
        )
        .unwrap();
        let origin = identities.origin().unwrap();
        identities.persist(&mut store, "Fixture.Rows");
        let single = Single::<T>::new(&mut store, relations, ROW, |_, _| {});
        let mut wire = WireCx::default();
        wire.register_origin("Fixture.Rows", origin).unwrap();
        kinds(&mut wire, origin);
        single.persist(&mut store, "Row");
        (store, single, wire, origin)
    };
    let shape = T::shape();
    for variant in 0..samples(&shape) {
        let (mut store, single, wire, origin) = install();
        let sample = sample(&shape, variant, "");
        let row = T::decode(&sample, &wire).unwrap_or_else(|error| {
            panic!("{}: {error} for {sample:?}", std::any::type_name::<T>())
        });
        store
            .startup(1, 0, |flow| {
                origin.allocate(flow)?;
                single.tx(flow).set(row);
                Ok::<_, engine::Fault>(())
            })
            .unwrap();
        let snapshot = store.snapshot(&wire).unwrap();
        let mut journal = MemoryJournal::new().unwrap();
        let mut state = snapshot.state.clone();
        let [
            Change::Counter { .. },
            Change::Singleton {
                value: Some(value), ..
            },
        ] = state.as_mut_slice()
        else {
            panic!("{} did not store its row", std::any::type_name::<T>());
        };
        let bytes = json::encode_exact(value).unwrap();
        *value = json::decode_exact(&bytes, bytes.len()).unwrap();
        journal
            .append(
                1,
                &schema,
                &ChangeSet {
                    request: "startup".into(),
                    now: 1,
                    trace: engine::TraceId(0),
                    changes: state,
                },
                None,
            )
            .unwrap();
        journal.sync().unwrap();
        let (restored, _, wire, _) = install();
        let restored = restored
            .open_journal(Box::new(journal), &wire, schema.clone(), &[])
            .unwrap();
        assert_eq!(
            restored.snapshot(&wire).unwrap(),
            snapshot,
            "{}",
            std::any::type_name::<T>()
        );
    }
}

fn samples(shape: &Shape) -> usize {
    match shape {
        Shape::Classification(variants) => variants.len(),
        Shape::OneOf(variants) => variants.iter().map(samples).sum(),
        Shape::List(shape)
        | Shape::Set(shape)
        | Shape::Optional(shape)
        | Shape::Credential(shape) => samples(shape),
        Shape::Nullable(shape) => samples(shape) + 1,
        Shape::Row(fields) => fields
            .iter()
            .map(|(_, shape)| samples(shape))
            .max()
            .unwrap_or(1),
        Shape::Tuple(shapes) => shapes.iter().map(samples).max().unwrap_or(1),
        _ => 1,
    }
}

fn sample(shape: &Shape, index: usize, field: &str) -> Value {
    let index = index % samples(shape);
    match shape {
        Shape::Any | Shape::Decimal => Value::Decimal("1.25".into()),
        Shape::Null => Value::Null,
        Shape::Boolean => Value::Bool(true),
        Shape::Integer | Shape::Time => Value::Integer(1),
        Shape::Text if field == "passwordVerifier" => Value::String(
            "$scrypt$ln=14,r=8,p=1$Zm9ydW0tZHVtbXktc2FsdA$Eja84oAImpyqrT2VolxYPe6yteVhvTDIZ2rWy3S5Xr0".into()
        ),
        Shape::Text => Value::String("fixture@example.test".into()),
        Shape::Identity(_) => Value::String("Fixture.Rows~1".into()),
        Shape::Classification(variants) => Value::String(variants[index].into()),
        Shape::List(shape) | Shape::Set(shape) => Value::List(vec![sample(shape, index, field)]),
        Shape::Optional(shape) | Shape::Credential(shape) => sample(shape, index, field),
        Shape::Nullable(_) if index == 0 => Value::Null,
        Shape::Nullable(shape) => sample(shape, index - 1, field),
        Shape::Row(fields) => Value::Object(fields.iter()
            .map(|(field, shape)| ((*field).to_owned(), sample(shape, index, field))).collect()),
        Shape::Tuple(shapes) => Value::List(shapes.iter().map(|shape| sample(shape, index, field)).collect()),
        Shape::OneOf(variants) => {
            let mut index = index;
            for variant in variants {
                let count = samples(variant);
                if index < count {
                    return sample(variant, index, field);
                }
                index -= count;
            }
            unreachable!("index is bounded by the number of samples")
        }
    }
}
