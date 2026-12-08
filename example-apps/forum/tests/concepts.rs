use engine::{Flow, Origin, Ref, Store};

#[path = "./concepts/authenticating.rs"]
mod authenticating;
#[path = "./concepts/bookmarking.rs"]
mod bookmarking;
#[path = "./concepts/categorizing.rs"]
mod categorizing;
#[path = "./concepts/conversing.rs"]
mod conversing;
#[path = "./concepts/flagging.rs"]
mod flagging;
#[path = "./concepts/formatting.rs"]
mod formatting;
#[path = "./concepts/hosting.rs"]
mod hosting;
#[path = "./concepts/linking.rs"]
mod linking;
#[path = "./concepts/locking.rs"]
mod locking;
#[path = "./concepts/mailing.rs"]
mod mailing;
#[path = "./concepts/notifying.rs"]
mod notifying;
#[path = "./concepts/pinning.rs"]
mod pinning;
#[path = "./concepts/posting.rs"]
mod posting;
#[path = "./concepts/profiling.rs"]
mod profiling;
#[path = "./concepts/reacting.rs"]
mod reacting;
#[path = "./concepts/resolving.rs"]
mod resolving;
#[path = "./concepts/revising.rs"]
mod revising;
#[path = "./concepts/roling.rs"]
mod roling;
#[path = "./concepts/sessioning.rs"]
mod sessioning;
#[path = "./concepts/subscribing.rs"]
mod subscribing;
#[path = "./concepts/tagging.rs"]
mod tagging;
#[path = "./concepts/tracking.rs"]
mod tracking;
#[path = "./concepts/trashing.rs"]
mod trashing;

fn run<T>(store: &mut Store, now: u64, f: impl FnOnce(&mut Flow<'static>) -> T) -> T {
    store.flow(now, 0, |flow| Ok::<_, ()>(f(flow))).unwrap()
}

fn store_with_test_entropy() -> Store {
    let mut draw: u8 = 0;
    Store::with_entropy(move |bytes| {
        draw = draw.checked_add(1).unwrap();
        bytes.fill(draw);
        Ok(())
    })
    .unwrap()
}

fn outside<const N: usize>(store: &mut Store) -> [Ref; N] {
    let origin = Origin::new(store).unwrap();
    run(store, 0, |flow| {
        std::array::from_fn(|_| origin.allocate(flow).unwrap())
    })
}
