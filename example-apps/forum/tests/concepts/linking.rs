use engine::{
    Origin, Store,
    wire::{Value, Wire, WireCx},
};
use forum::linking::{Actions, Linking, Queries, Source, State, Target, values::Content};

use super::{outside, run};

#[test]
fn set_links_replaces_the_ordered_list_and_clear_is_idempotent() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [guide] = outside(&mut store).map(Source::bind);
    let [one, two] = outside(&mut store).map(Target::bind);
    let linking = Linking::new(WireCx::default());
    run(&mut store, 0, |flow| {
        assert_eq!(
            linking.set_links(&mut state.tx(flow).unwrap(), guide, vec![one, two]),
            guide
        );
        assert_eq!(
            linking.get_links(&state.read_tx(flow).unwrap(), guide),
            [one, two]
        );
        linking.set_links(&mut state.tx(flow).unwrap(), guide, vec![two]);
        assert_eq!(
            linking.get_links(&state.read_tx(flow).unwrap(), guide),
            [two]
        );
        for _ in 0..2 {
            assert_eq!(
                linking.clear_links(&mut state.tx(flow).unwrap(), guide),
                guide
            );
            assert!(
                linking
                    .get_links(&state.read_tx(flow).unwrap(), guide)
                    .is_empty()
            );
        }
    });
}

#[test]
fn set_links_from_reads_nonempty_typed_references_in_order_with_repeats() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [guide] = outside(&mut store).map(Source::bind);
    let targets = Origin::new(&mut store).unwrap();
    let other_kind = Origin::new(&mut store).unwrap();
    let mut wire = WireCx::default();
    wire.register_origin("posts", targets).unwrap();
    wire.register_origin("old-posts", targets).unwrap();
    wire.register_origin("users", other_kind).unwrap();
    wire.set_kind::<Target>(&[targets]);
    run(&mut store, 0, |flow| {
        let one = Target::bind(targets.allocate(flow).unwrap());
        let two = Target::bind(targets.allocate(flow).unwrap());
        let Value::String(one_ref) = one.encode(&wire) else {
            panic!("named target")
        };
        let Value::String(two_ref) = two.encode(&wire) else {
            panic!("named target")
        };
        let old_two = two_ref.replacen("posts/", "old-posts/", 1);
        let linking = Linking::new(wire);
        let content = Content(format!(
            "See [[{one_ref}]], then [[{old_two}]], then [[{one_ref}]]. \
             Ignore [[]], [[unknown]], [[users/1]], and [[{two_ref}] with no close."
        ));
        assert_eq!(
            linking.set_links_from(&mut state.tx(flow).unwrap(), guide, content),
            guide
        );
        let read = state.read_tx(flow).unwrap();
        assert_eq!(linking.get_links(&read, guide), [one, two, one]);
        assert_eq!(linking.get_backlinks(&read, one), [guide]);
    });
}

#[test]
fn backlinks_list_each_source_in_record_order_and_clear_all_occurrences() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [guide, first, second] = outside(&mut store).map(Source::bind);
    let [one, two, three, nobody] = outside(&mut store).map(Target::bind);
    let linking = Linking::new(WireCx::default());
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        linking.set_links(&mut tx, guide, Vec::new());
        linking.set_links(&mut tx, second, vec![one, two, two]);
        linking.set_links(&mut tx, first, vec![two, three]);
        linking.set_links(&mut tx, second, vec![one, two, two]);
        let read = state.read_tx(flow).unwrap();
        assert_eq!(linking.get_backlinks(&read, two), [second, first]);
        assert!(linking.get_backlinks(&read, nobody).is_empty());

        let mut tx = state.tx(flow).unwrap();
        linking.clear_links(&mut tx, second);
        let read = state.read_tx(flow).unwrap();
        assert_eq!(linking.get_backlinks(&read, two), [first]);

        linking.set_links(&mut state.tx(flow).unwrap(), second, vec![one, two, two]);
        let read = state.read_tx(flow).unwrap();
        assert_eq!(linking.get_backlinks(&read, two), [first, second]);

        let mut tx = state.tx(flow).unwrap();
        assert_eq!(linking.clear_backlinks(&mut tx, two), two);
        assert_eq!(linking.clear_backlinks(&mut tx, two), two);
        let read = state.read_tx(flow).unwrap();
        assert_eq!(linking.get_links(&read, first), [three]);
        assert_eq!(linking.get_links(&read, second), [one]);
        assert!(linking.get_backlinks(&read, two).is_empty());
    });
}
