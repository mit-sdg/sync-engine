use engine::{
    Fault, Origin, Ref, Store, Time,
    wire::{BadInput, Shape, Value, Wire, WireCx},
};

use crate::{
    publishing,
    reviewing::{self, Item, Review, ReviewId, Reviewer, ReviewsRow, values::Rating},
};

#[test]
fn generated_wire_kinds_distinguish_two_instances_of_the_same_concept() {
    let mut store = Store::new().unwrap();
    let main = reviewing::State::new(&mut store).unwrap();
    let secondary = reviewing::State::new(&mut store).unwrap();
    let posts = Origin::new(&mut store).unwrap();
    let articles = Origin::new(&mut store).unwrap();
    let people = Origin::new(&mut store).unwrap();
    let mut cx = WireCx::default();
    let [("Reviews", main_origin)] = main.wire_origins().collect::<Vec<_>>()[..] else {
        panic!("unexpected origins");
    };
    let secondary_origin = secondary.wire_origins().next().unwrap().1;
    for (name, origin) in [
        ("Main.Reviews", main_origin),
        ("Secondary.Reviews", secondary_origin),
        ("Posting.Posts", posts),
        ("News.Articles", articles),
        ("People.Users", people),
    ] {
        cx.register_origin(name, origin).unwrap();
    }
    cx.set_kind::<Item>(&[posts, articles]);
    cx.set_kind::<Reviewer>(&[people]);
    cx.set_kind::<ReviewId>(&[main_origin]);

    let (row, first, second) = store
        .flow(0, 0, |flow| {
            let row = Review {
                item: Item::bind(articles.allocate(flow)?),
                reviewer: Reviewer::bind(people.allocate(flow)?),
                rating: Rating(5),
                note: None,
            };
            let first = main.tx(flow)?.reviews().append(row.clone());
            let second = secondary.tx(flow)?.reviews().append(row.clone());
            Ok::<_, Fault>((row, first, second))
        })
        .unwrap();

    assert_eq!(ReviewId::decode(&first.encode(&cx), &cx), Ok(first));
    assert_eq!(
        ReviewId::decode(&second.encode(&cx), &cx),
        Err(BadInput::WrongIdentityKind)
    );
    let mut secondary_cx = cx.clone();
    secondary_cx.set_kind::<ReviewId>(&[secondary_origin]);
    assert_eq!(
        ReviewId::decode(&second.encode(&cx), &secondary_cx),
        Ok(second)
    );
    assert_eq!(
        Item::decode(&row.reviewer.encode(&cx), &cx),
        Err(BadInput::WrongIdentityKind)
    );
    assert_eq!(
        Ref::from(first).encode(&cx),
        Value::String("Main.Reviews~1".into())
    );

    let encoded = row.encode(&cx);
    assert_eq!(
        encoded,
        Value::Object(vec![
            ("item".into(), Value::String("News.Articles~1".into())),
            ("reviewer".into(), Value::String("People.Users~1".into())),
            ("rating".into(), Value::Integer(5)),
            ("note".into(), Value::Null),
        ])
    );
    assert_eq!(Review::decode(&encoded, &cx).unwrap().encode(&cx), encoded);
    let mut omitted = encoded.as_object().unwrap().to_vec();
    omitted.pop();
    assert!(
        Review::decode(&Value::Object(omitted), &cx)
            .unwrap()
            .note
            .is_none()
    );

    let query_row = ReviewsRow {
        review: first,
        reviewer: row.reviewer,
        rating: row.rating,
    };
    let encoded = query_row.encode(&cx);
    let round_trip = ReviewsRow::decode(&encoded, &cx).unwrap();
    assert_eq!(round_trip.review, first);
    assert_eq!(round_trip.encode(&cx), encoded);
}

#[test]
fn generated_classifications_and_stages_keep_their_ssf_names() {
    let cx = WireCx::default();
    let kind = publishing::Status::Published;
    let wire_kind = Value::String("Published".into());
    assert_eq!(
        publishing::Status::shape(),
        Shape::Classification(&["Draft", "Published", "Archived"])
    );
    assert_eq!(kind.encode(&cx), wire_kind);
    assert_eq!(publishing::Status::decode(&wire_kind, &cx), Ok(kind));

    let row = publishing::ItemFields {
        status: publishing::ItemStatus::Published {
            published_at: Time(42),
        },
    };
    let encoded = row.encode(&cx);
    let status = encoded.required_field("status").unwrap();
    assert_eq!(status.required_field("kind").unwrap(), &wire_kind);
    assert_eq!(
        status
            .required_field("fields")
            .unwrap()
            .required_field("publishedAt")
            .unwrap(),
        &Value::Integer(42),
    );
    let round_trip = publishing::ItemFields::decode(&encoded, &cx).unwrap();
    assert!(matches!(
        round_trip.status,
        publishing::ItemStatus::Published {
            published_at: Time(42)
        }
    ));
    assert_eq!(round_trip.encode(&cx), encoded);
}
