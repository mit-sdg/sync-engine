use std::{hint::black_box, time::Instant};

use codegen_tests::reviewing::{Item, Review, Reviewer, State, values::Rating};
use engine::{Fault, Origin, Store};

fn main() {
    const ITEMS: usize = 1_000;
    const ROWS: usize = 50_000;
    const LOOKUPS: usize = 2_000;
    const FLOWS: usize = 10_000;

    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let items = Origin::new(&mut store).unwrap();
    let reviewers = Origin::new(&mut store).unwrap();
    let (items, reviewers) = store
        .flow(0, 0, |flow| {
            let items = (0..ITEMS)
                .map(|_| items.allocate(flow).map(Item::bind))
                .collect::<Result<Vec<_>, _>>()?;
            let reviewers = (0..ROWS)
                .map(|_| reviewers.allocate(flow).map(Reviewer::bind))
                .collect::<Result<Vec<_>, _>>()?;
            Ok::<_, Fault>((items, reviewers))
        })
        .unwrap();

    let start = Instant::now();
    let ids = store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            let mut reviews = tx.reviews();
            Ok::<_, Fault>(
                reviewers
                    .into_iter()
                    .enumerate()
                    .map(|(i, reviewer)| {
                        reviews.append(Review {
                            item: items[i % ITEMS],
                            reviewer,
                            rating: Rating(5),
                            note: None,
                        })
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .unwrap();
    println!("append {ROWS} reviews and commit: {:?}", start.elapsed());

    let start = Instant::now();
    let matches = store
        .flow(0, 0, |flow| {
            let tx = state.read_tx(flow)?;
            let reviews = tx.reviews();
            let matches: usize = (0..LOOKUPS)
                .map(|i| {
                    let item = black_box(items[i % ITEMS]);
                    reviews.by_item(item).count()
                })
                .sum();
            Ok::<_, Fault>(matches)
        })
        .unwrap();
    assert_eq!(matches, LOOKUPS * (ROWS / ITEMS));
    println!(
        "{LOOKUPS} item lookups ({matches} matches): {:?}",
        start.elapsed()
    );

    let start = Instant::now();
    for i in 0..FLOWS {
        let id = ids[i * 7 % ROWS];
        store
            .flow(i as u64, 0, |flow| {
                let mut tx = state.tx(flow)?;
                let mut reviews = tx.reviews();
                let rating = reviews.get(id).unwrap().rating().0;
                reviews.set_rating(id, Rating(rating + 1));
                Ok::<_, Fault>(())
            })
            .unwrap();
    }
    println!("{FLOWS} read/edit/commit flows: {:?}", start.elapsed());
}
