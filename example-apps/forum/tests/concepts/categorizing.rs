use engine::{
    Failure, FaultKind, Promise, Store,
    wire::{Value, Wire, WireCx},
};
use forum::categorizing::{
    Actions, Categorizing, CategoryId, CreateCategoryRefusal, Item, Queries, RenameCategoryRefusal,
    State, UnassignRefusal,
    values::{Description, Home, Name},
};

use super::{outside, run};

fn setup() -> (Store, State, [Item; 2]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let items = outside(&mut store).map(Item::bind);
    (store, state, items)
}

fn name(text: &str) -> Name {
    Name(text.into())
}

fn description(text: &str) -> Description {
    Description(text.into())
}

fn create(store: &mut Store, state: &State, label: &str, detail: &str) -> CategoryId {
    store
        .flow(0, 0, |flow| {
            Categorizing.create_category(
                &mut state.tx(flow).unwrap(),
                name(label),
                description(detail),
            )
        })
        .unwrap()
}

fn catalog(store: &mut Store, state: &State) -> Vec<(CategoryId, Name, Description)> {
    run(store, 0, |flow| {
        Categorizing
            .get_all_categories(&state.read_tx(flow).unwrap())
            .into_iter()
            .map(|row| (row.category, row.name, row.description))
            .collect()
    })
}

#[test]
fn create_catalogs_the_category_and_refuses_duplicate_names() {
    let (mut store, state, _) = setup();
    let homework = create(&mut store, &state, "Homework", "Weekly practice");
    let exams = create(&mut store, &state, "Exams", "");
    assert_eq!(
        catalog(&mut store, &state),
        [
            (homework, name("Homework"), description("Weekly practice")),
            (exams, name("Exams"), description("")),
        ]
    );
    assert_eq!(
        store.flow(0, 0, |flow| Categorizing.create_category(
            &mut state.tx(flow).unwrap(),
            name("Homework"),
            description("other")
        )),
        Err(Failure::Refused(
            CreateCategoryRefusal::CategoryAlreadyExists
        ))
    );
}

#[test]
fn assignment_replaces_the_only_home_and_preserves_membership_order() {
    let (mut store, state, [quiz, test]) = setup();
    let homework = create(&mut store, &state, "Homework", "");
    let exams = create(&mut store, &state, "Exams", "");
    run(&mut store, 0, |flow| {
        Categorizing.assign(&mut state.tx(flow).unwrap(), quiz, homework);
        let read = state.read_tx(flow).unwrap();
        let row = Categorizing.get_category(&read, quiz).unwrap();
        assert_eq!(
            (row.category, row.name, row.description),
            (homework, name("Homework"), description(""))
        );
    });
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        Categorizing.assign(&mut tx, test, exams);
        Categorizing.assign(&mut tx, quiz, exams);
        Categorizing.assign(&mut tx, quiz, exams);
    });
    let home = run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(
            Categorizing
                .get_items(&read, read.categories().get(homework).unwrap())
                .is_empty()
        );
        assert_eq!(
            Categorizing.get_items(&read, read.categories().get(exams).unwrap()),
            [quiz, test]
        );
        Categorizing.get_home(&read, quiz).unwrap()
    });
    assert_eq!(
        home,
        Home {
            category: exams,
            name: name("Exams"),
            description: description("")
        }
    );
    let (_, origin) = state
        .wire_origins()
        .find(|(set, _)| *set == "Categories")
        .unwrap();
    let mut cx = WireCx::default();
    cx.register_origin("categories", origin).unwrap();
    cx.set_kind::<CategoryId>(&[origin]);
    let encoded = home.encode(&cx);
    assert_eq!(
        encoded.required_field("category").unwrap(),
        &exams.encode(&cx)
    );
    assert_eq!(
        encoded.required_field("name").unwrap(),
        &Value::String("Exams".into())
    );
    assert_eq!(
        encoded.required_field("description").unwrap(),
        &Value::String("".into())
    );
    assert_eq!(Home::decode(&encoded, &cx).unwrap(), home);
}

#[test]
fn a_category_from_another_instance_cannot_be_assigned_or_renamed_here() {
    let (mut store, state, [quiz, _]) = setup();
    let other = State::new(&mut store).unwrap();
    let unknown = create(&mut store, &other, "Ghost", "");
    let result = store.flow(0, 0, |flow| {
        Categorizing.assign(&mut state.tx(flow).unwrap(), quiz, unknown);
        Ok::<_, ()>(())
    });
    assert!(
        matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::Promise(Promise::SetMember))
    );
    let result = store.flow(0, 0, |flow| {
        Categorizing.rename_category(&mut state.tx(flow).unwrap(), unknown, name("Other"))
    });
    assert!(matches!(result, Err(Failure::Fault(fault)) if fault.kind == FaultKind::MissingMember));
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Categorizing.get_category(&read, quiz).is_none());
        assert!(read.categories().get(unknown).is_none());
    });
}

#[test]
fn unassign_removes_the_home_and_refuses_when_there_is_none() {
    let (mut store, state, [quiz, _]) = setup();
    let homework = create(&mut store, &state, "Homework", "");
    run(&mut store, 0, |flow| {
        Categorizing.assign(&mut state.tx(flow).unwrap(), quiz, homework)
    });
    assert_eq!(
        store.flow(0, 0, |flow| Categorizing
            .unassign(&mut state.tx(flow).unwrap(), quiz)),
        Ok(())
    );
    run(&mut store, 0, |flow| {
        assert!(
            Categorizing
                .get_category(&state.read_tx(flow).unwrap(), quiz)
                .is_none()
        )
    });
    assert_eq!(
        store.flow(0, 0, |flow| Categorizing
            .unassign(&mut state.tx(flow).unwrap(), quiz)),
        Err(Failure::Refused(UnassignRefusal::ItemNotCategorized))
    );
}

#[test]
fn ensure_preserves_existing_details_and_creates_only_when_the_name_is_new() {
    let (mut store, state, _) = setup();
    let first = create(&mut store, &state, "Homework", "original");
    let (same, new) = run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        (
            Categorizing.ensure_category(&mut tx, name("Homework"), description("different")),
            Categorizing.ensure_category(&mut tx, name("Exams"), description("new")),
        )
    });
    assert_eq!(same, first);
    assert_ne!(new, first);
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let detail = Categorizing
            .get_category_detail(&read, read.categories().get(first).unwrap())
            .unwrap();
        assert_eq!(
            (detail.name, detail.description),
            (name("Homework"), description("original"))
        );
    });
}

#[test]
fn rename_keeps_items_and_refuses_a_name_another_category_holds() {
    let (mut store, state, [quiz, _]) = setup();
    let homework = create(&mut store, &state, "Homework", "original");
    create(&mut store, &state, "Exams", "");
    run(&mut store, 0, |flow| {
        Categorizing.assign(&mut state.tx(flow).unwrap(), quiz, homework)
    });
    for _ in 0..2 {
        assert_eq!(
            store.flow(0, 0, |flow| Categorizing.rename_category(
                &mut state.tx(flow).unwrap(),
                homework,
                name("Practice")
            )),
            Ok(())
        );
    }
    assert_eq!(
        store.flow(0, 0, |flow| Categorizing.rename_category(
            &mut state.tx(flow).unwrap(),
            homework,
            name("Exams")
        )),
        Err(Failure::Refused(
            RenameCategoryRefusal::CategoryAlreadyExists
        ))
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let detail = Categorizing
            .get_category_detail(&read, read.categories().get(homework).unwrap())
            .unwrap();
        assert_eq!(
            (detail.name, detail.description),
            (name("Practice"), description("original"))
        );
        assert_eq!(
            Categorizing.get_items(&read, read.categories().get(homework).unwrap()),
            [quiz]
        );
    });
}

#[test]
fn instances_keep_separate_category_catalogs_in_one_store() {
    let (mut store, forum, _) = setup();
    let lists = State::new(&mut store).unwrap();
    let forum_id = create(&mut store, &forum, "Homework", "");
    let lists_id = create(&mut store, &lists, "Homework", "");
    assert_ne!(lists_id, forum_id);
    assert_eq!(
        catalog(&mut store, &forum),
        [(forum_id, name("Homework"), description(""))]
    );
    assert_eq!(
        catalog(&mut store, &lists),
        [(lists_id, name("Homework"), description(""))]
    );
}

#[test]
fn deleting_a_category_removes_every_membership_it_holds() {
    let (mut store, state, items) = setup();
    let exams = create(&mut store, &state, "Exams", "");
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        for item in items {
            Categorizing.assign(&mut tx, item, exams);
        }
    });
    run(&mut store, 0, |flow| {
        Categorizing.delete_category(&mut state.tx(flow).unwrap(), exams);
    });
    assert!(catalog(&mut store, &state).is_empty());
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(read.categories().get(exams).is_none());
        for item in items {
            assert!(Categorizing.get_category(&read, item).is_none());
        }
    });
}
