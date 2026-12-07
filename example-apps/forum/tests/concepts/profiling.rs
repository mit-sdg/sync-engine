use engine::{
    Failure, Store,
    wire::{Wire, WireCx},
};
use forum::profiling::{
    Actions, CreateProfileRefusal, Profiling, Queries, SetAvatarRefusal, SetBioRefusal,
    SetDisplayNameRefusal, State, Tx, User,
    values::{Avatar, Bio, DisplayName, Email, Profile},
};

use super::{outside, run};

const EMAIL: &str = "priya@example.edu";

fn setup() -> (Store, State, [User; 3]) {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let users = outside(&mut store).map(User::bind);
    (store, state, users)
}

fn create(tx: &mut Tx<'_>, user: User, name: &str) -> User {
    Profiling
        .create_profile(tx, user, DisplayName(name.into()), Email(EMAIL.into()))
        .unwrap()
}

#[test]
fn create_records_display_name_and_email_with_empty_bio_and_avatar() {
    let (mut store, state, [priya, absent, _]) = setup();
    run(&mut store, 0, |flow| {
        assert_eq!(create(&mut state.tx(flow).unwrap(), priya, "Priya"), priya)
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let expected = Profile {
            display_name: DisplayName("Priya".into()),
            bio: Bio("".into()),
            avatar: Avatar("".into()),
            email: Email(EMAIL.into()),
        };
        assert_eq!(Profiling.get_profile(&read, priya), Some(expected.clone()));
        let flat = Profiling.get_profile_fields(&read, priya).unwrap();
        assert_eq!(flat.display_name, expected.display_name);
        assert_eq!(flat.bio, expected.bio);
        assert_eq!(flat.avatar, expected.avatar);
        assert_eq!(flat.email, expected.email);
        let wire = WireCx::default();
        assert_eq!(expected.encode(&wire), flat.encode(&wire));
        assert_eq!(
            Profile::decode(&expected.encode(&wire), &wire).unwrap(),
            expected
        );
        assert!(Profiling.get_profile(&read, absent).is_none());
        assert!(Profiling.get_profile_fields(&read, absent).is_none());
    });
}

#[test]
fn second_profile_for_the_same_user_is_refused() {
    let (mut store, state, [priya, ..]) = setup();
    run(&mut store, 0, |flow| {
        create(&mut state.tx(flow).unwrap(), priya, "Priya")
    });
    assert_eq!(
        store.flow(0, 0, |flow| Profiling.create_profile(
            &mut state.tx(flow).unwrap(),
            priya,
            DisplayName("P.".into()),
            Email("p@example.edu".into())
        )),
        Err(Failure::Refused(CreateProfileRefusal::ProfileAlreadyExists)),
    );
}

#[test]
fn setters_return_the_user_and_update_only_the_named_field() {
    let (mut store, state, [priya, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        create(&mut tx, priya, "Priya");
        assert_eq!(
            Profiling.set_display_name(&mut tx, priya, DisplayName("Priya V.".into())),
            Ok(priya)
        );
        assert_eq!(
            Profiling.set_bio(&mut tx, priya, Bio("Ports engines by day.".into())),
            Ok(priya)
        );
        assert_eq!(
            Profiling.set_avatar(&mut tx, priya, Avatar("https://example.com/p.png".into())),
            Ok(priya)
        );
    });
    run(&mut store, 0, |flow| {
        assert_eq!(
            Profiling.get_profile(&state.read_tx(flow).unwrap(), priya),
            Some(Profile {
                display_name: DisplayName("Priya V.".into()),
                bio: Bio("Ports engines by day.".into()),
                avatar: Avatar("https://example.com/p.png".into()),
                email: Email(EMAIL.into()),
            }),
        )
    });
}

#[test]
fn empty_display_name_is_accepted() {
    let (mut store, state, [priya, ..]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        create(&mut tx, priya, "Priya");
        assert_eq!(
            Profiling.set_display_name(&mut tx, priya, DisplayName("".into())),
            Ok(priya)
        );
    });
    run(&mut store, 0, |flow| {
        let row = Profiling
            .get_profile_fields(&state.read_tx(flow).unwrap(), priya)
            .unwrap();
        assert_eq!(
            (row.display_name.0, row.bio.0, row.avatar.0, row.email.0),
            ("".into(), "".into(), "".into(), EMAIL.into())
        );
    });
}

#[test]
fn setters_refuse_when_the_user_has_no_profile() {
    let (mut store, state, [ghost, ..]) = setup();
    assert_eq!(
        store.flow(0, 0, |flow| Profiling.set_display_name(
            &mut state.tx(flow).unwrap(),
            ghost,
            DisplayName("X".into())
        )),
        Err(Failure::Refused(SetDisplayNameRefusal::ProfileNotFound)),
    );
    assert_eq!(
        store.flow(0, 0, |flow| Profiling.set_bio(
            &mut state.tx(flow).unwrap(),
            ghost,
            Bio("X".into())
        )),
        Err(Failure::Refused(SetBioRefusal::ProfileNotFound)),
    );
    assert_eq!(
        store.flow(0, 0, |flow| Profiling.set_avatar(
            &mut state.tx(flow).unwrap(),
            ghost,
            Avatar("X".into())
        )),
        Err(Failure::Refused(SetAvatarRefusal::ProfileNotFound)),
    );
}

#[test]
fn profiles_of_keeps_request_order_and_skips_unknown_or_repeated_users() {
    let (mut store, state, [priya, omar, nobody]) = setup();
    run(&mut store, 0, |flow| {
        let mut tx = state.tx(flow).unwrap();
        create(&mut tx, priya, "PRIYA");
        create(&mut tx, omar, "OMAR");
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        let rows = Profiling
            .get_profiles_of(&read, vec![omar, nobody, priya, omar])
            .into_iter()
            .map(|row| (row.user, row.display_name.0, row.bio.0, row.avatar.0))
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            [
                (omar, "OMAR".into(), "".into(), "".into()),
                (priya, "PRIYA".into(), "".into(), "".into())
            ]
        );
        assert!(Profiling.get_profiles_of(&read, Vec::new()).is_empty());
    });
}
