use engine::Store;
use forum::linking::{Actions, Linking, Queries, Source, State, Target};

use super::{outside, run};

#[test]
fn set_links_replaces_the_ordered_list_and_clear_is_idempotent() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [guide] = outside(&mut store).map(Source::bind);
    let [one, two] = outside(&mut store).map(Target::bind);
    let linking = Linking;
    run(&mut store, 0, |flow| {
        linking.set_links(&mut state.tx(flow).unwrap(), guide, vec![one, two]);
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
            linking.clear_links(&mut state.tx(flow).unwrap(), guide);
            assert!(
                linking
                    .get_links(&state.read_tx(flow).unwrap(), guide)
                    .is_empty()
            );
        }
    });
}

#[test]
fn backlinks_list_each_source_once_and_clear_all_occurrences() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let [guide, first, second] = outside(&mut store).map(Source::bind);
    let [one, two, three, nobody] = outside(&mut store).map(Target::bind);
    let linking = Linking;
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        linking.set_links(&mut tx, guide, Vec::new());
        linking.set_links(&mut tx, second, vec![one, two, two]);
        linking.set_links(&mut tx, first, vec![two, three]);
        linking.set_links(&mut tx, second, vec![one, two, two]);
        let read = state.read_tx(flow).unwrap();
        let mut backlinks = linking.get_backlinks(&read, two);
        backlinks.sort_unstable_by_key(|&id| engine::Ref::from(id));
        assert_eq!(backlinks, [first, second]);
        assert!(linking.get_backlinks(&read, nobody).is_empty());

        let mut tx = state.tx(flow).unwrap();
        linking.clear_links(&mut tx, second);
        let read = state.read_tx(flow).unwrap();
        assert_eq!(linking.get_backlinks(&read, two), [first]);

        linking.set_links(&mut state.tx(flow).unwrap(), second, vec![one, two, two]);
        let read = state.read_tx(flow).unwrap();
        let mut backlinks = linking.get_backlinks(&read, two);
        backlinks.sort_unstable_by_key(|&id| engine::Ref::from(id));
        assert_eq!(backlinks, [first, second]);

        let mut tx = state.tx(flow).unwrap();
        linking.clear_backlinks(&mut tx, two);
        linking.clear_backlinks(&mut tx, two);
        let read = state.read_tx(flow).unwrap();
        assert_eq!(linking.get_links(&read, first), [three]);
        assert_eq!(linking.get_links(&read, second), [one]);
        assert!(linking.get_backlinks(&read, two).is_empty());
    });
}
