use engine::{Failure, Fault, FaultKind, Promise, Store};
use forum::{
    hosting::{Hosting, Queries as _},
    roling::{
        Actions, Context, DefineRoleRefusal, GrantRefusal, Queries, RequireCapabilityRefusal,
        RevokeRefusal, Roling, State, Tx, User,
        values::{Capability, Name},
    },
};

use super::{outside, run};

fn setup() -> (Store, State, [User; 2], [Context; 4]) {
    let mut store = Store::new().unwrap();
    let hosting_state = super::hosting::started(&mut store);
    let hosting = Hosting;
    let forum = run(&mut store, 0, |flow| {
        hosting.forum(&hosting_state.read_tx(flow).unwrap())
    });
    let users = outside(&mut store).map(User::bind);
    let [one, two, other] = outside(&mut store).map(Context::bind);
    let state = State::new(&mut store).unwrap();
    (
        store,
        state,
        users,
        [Context::bind(forum.into()), one, two, other],
    )
}

fn name(value: &str) -> Name {
    Name(value.into())
}

fn capability(value: &str) -> Capability {
    Capability(value.into())
}

fn capabilities<const N: usize>(values: [&str; N]) -> Vec<Capability> {
    values.map(capability).into()
}

fn action_ok<T>(store: &mut Store, state: &State, f: impl FnOnce(&mut Tx<'_>) -> T) -> T {
    run(store, 0, |flow| f(&mut state.tx(flow).unwrap()))
}

#[test]
fn define_and_ensure_keep_existing_capabilities_and_definition_order() {
    let (mut store, state, ..) = setup();
    let first = action_ok(&mut store, &state, |tx| {
        Roling
            .define_role(tx, name("instructor"), capabilities(["grade"]))
            .unwrap()
    });
    assert_eq!(
        store.flow(0, 0, |flow| Roling.define_role(
            &mut state.tx(flow).unwrap(),
            name("instructor"),
            Vec::new()
        )),
        Err(Failure::Refused(DefineRoleRefusal::RoleAlreadyExists)),
    );
    let next = action_ok(&mut store, &state, |tx| {
        assert_eq!(
            Roling.ensure_role(tx, name("instructor"), capabilities(["publish"])),
            first
        );
        Roling.ensure_role(
            tx,
            name("assistant"),
            capabilities(["submit", "grade", "submit"]),
        )
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Roling.get_role_by_name(&read, name("instructor")),
            Some(first)
        );
        assert!(
            Roling
                .get_role_by_name(&read, name("opaque-role"))
                .is_none()
        );
        let detail = Roling
            .get_role_detail(&read, read.roles().get(first).unwrap())
            .unwrap();
        assert_eq!(detail.name, name("instructor"));
        assert_eq!(detail.capabilities, capabilities(["grade"]));
        let detail = Roling
            .get_role_detail(&read, read.roles().get(next).unwrap())
            .unwrap();
        assert_eq!(detail.name, name("assistant"));
        assert_eq!(
            detail.capabilities,
            capabilities(["submit", "grade", "submit"])
        );
        let roles = Roling
            .list_roles(&read)
            .into_iter()
            .map(|r| (r.role, r.name, r.capabilities))
            .collect::<Vec<_>>();
        assert_eq!(
            roles,
            [
                (first, name("instructor"), capabilities(["grade"])),
                (
                    next,
                    name("assistant"),
                    capabilities(["submit", "grade", "submit"])
                ),
            ]
        );
    });
}

#[test]
fn grant_holds_the_role_in_its_context_and_rejects_duplicates() {
    let (mut store, state, [maya, _], [forum, other, ..]) = setup();
    let (role, grant) = action_ok(&mut store, &state, |tx| {
        let role = Roling
            .define_role(tx, name("instructor"), capabilities(["grade"]))
            .unwrap();
        (role, Roling.grant(tx, maya, forum, role).unwrap())
    });
    assert_eq!(
        store.flow(0, 0, |flow| Roling.grant(
            &mut state.tx(flow).unwrap(),
            maya,
            forum,
            role
        )),
        Err(Failure::Refused(GrantRefusal::GrantAlreadyExists)),
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(read.grants().contains(grant));
        assert_eq!(Roling.get_roles(&read, maya, forum), [role]);
        assert!(
            Roling
                .holds_role_named(&read, maya, forum, name("instructor"))
                .0
        );
        assert!(
            !Roling
                .holds_role_named(&read, maya, forum, name("student"))
                .0
        );
        assert!(
            !Roling
                .holds_role_named(&read, maya, other, name("instructor"))
                .0
        );
    });
}

#[test]
fn unknown_role_inputs_cannot_commit_a_grant() {
    let (mut store, state, [maya, _], [forum, ..]) = setup();
    let other = State::new(&mut store).unwrap();
    let unknown = action_ok(&mut store, &other, |tx| {
        Roling.ensure_role(tx, name("ghost"), Vec::new())
    });
    let granted = store.flow(0, 0, |flow| {
        Roling.grant(&mut state.tx(flow).unwrap(), maya, forum, unknown)
    });
    assert!(
        matches!(granted, Err(Failure::Fault(fault)) if fault.kind == FaultKind::Promise(Promise::SetMember))
    );
    let ensured = store.flow(0, 0, |flow| {
        Ok::<_, Fault>(Roling.ensure_grant(&mut state.tx(flow)?, maya, forum, unknown))
    });
    assert!(
        matches!(ensured, Err(Failure::Fault(fault)) if fault.kind == FaultKind::Promise(Promise::SetMember))
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(Roling.get_roles(&read, maya, forum).is_empty());
        assert!(read.roles().get(unknown).is_none());
    });
}

#[test]
fn ensure_grant_returns_the_existing_grant_or_creates_one() {
    let (mut store, state, [mara, noah], [list, ..]) = setup();
    action_ok(&mut store, &state, |tx| {
        let role = Roling
            .define_role(tx, name("member"), capabilities(["tasks:manage"]))
            .unwrap();
        let grant = Roling.grant(tx, mara, list, role).unwrap();
        assert_eq!(Roling.ensure_grant(tx, mara, list, role), grant);
        assert_ne!(Roling.ensure_grant(tx, noah, list, role), grant);
        assert_eq!(tx.grants().iter().count(), 2);
    });
}

#[test]
fn capabilities_follow_grants_and_revoking_removes_the_grant() {
    let (mut store, state, [maya, _], [forum, other, ..]) = setup();
    let (role, grant) = action_ok(&mut store, &state, |tx| {
        let role = Roling
            .define_role(tx, name("instructor"), capabilities(["grade"]))
            .unwrap();
        let grant = Roling.grant(tx, maya, forum, role).unwrap();
        assert_eq!(
            Roling.require_capability(tx, maya, forum, capability("grade")),
            Ok(forum::roling::values::Boolean(true))
        );
        (role, grant)
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(
            Roling
                .has_capability(&read, maya, forum, capability("grade"))
                .0
        );
        assert!(
            !Roling
                .has_capability(&read, maya, other, capability("grade"))
                .0
        );
        assert_eq!(
            Roling.get_grant(&read, maya, forum, read.roles().get(role).unwrap()),
            Some(grant)
        );
        assert!(
            Roling
                .has_capability_holder(&read, forum, capability("grade"))
                .0
        );
        assert!(
            !Roling
                .has_capability_holder(&read, forum, capability("publish"))
                .0
        );
        assert!(
            !Roling
                .has_capability_holder(&read, other, capability("grade"))
                .0
        );
    });
    assert_eq!(
        store.flow(0, 0, |flow| Roling.revoke(
            &mut state.tx(flow).unwrap(),
            maya,
            forum,
            role
        )),
        Ok(())
    );
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert!(
            !Roling
                .has_capability(&read, maya, forum, capability("grade"))
                .0
        );
        assert!(
            Roling
                .get_grant(&read, maya, forum, read.roles().get(role).unwrap())
                .is_none()
        );
        assert!(
            !Roling
                .has_capability_holder(&read, forum, capability("grade"))
                .0
        );
    });
    assert_eq!(
        store.flow(0, 0, |flow| Roling.revoke(
            &mut state.tx(flow).unwrap(),
            maya,
            forum,
            role
        )),
        Err(Failure::Refused(RevokeRefusal::GrantNotFound)),
    );
    assert_eq!(
        store.flow(0, 0, |flow| Roling.require_capability(
            &mut state.tx(flow).unwrap(),
            maya,
            forum,
            capability("grade")
        )),
        Err(Failure::Refused(RequireCapabilityRefusal::Forbidden)),
    );
}

#[test]
fn named_role_reads_answer_holders_contexts_and_roles_in_grant_order() {
    let (mut store, state, [mara, noah], [one, two, three, empty]) = setup();
    let (member, other) = action_ok(&mut store, &state, |tx| {
        let member = Roling.define_role(tx, name("member"), Vec::new()).unwrap();
        let other = Roling.define_role(tx, name("other"), Vec::new()).unwrap();
        for (user, context, role) in [
            (mara, one, other),
            (mara, one, member),
            (noah, one, member),
            (mara, two, member),
            (mara, three, other),
        ] {
            Roling.grant(tx, user, context, role).unwrap();
        }
        (member, other)
    });
    run(&mut store, 0, |flow| {
        let read = state.read_tx(flow).unwrap();
        assert_eq!(
            Roling.get_holders_of_role_named(&read, one, name("member")),
            [mara, noah]
        );
        assert_eq!(
            Roling.get_contexts_of_role_named(&read, mara, name("member")),
            [one, two]
        );
        assert!(
            Roling
                .get_contexts_of_role_named(&read, mara, name("ghost"))
                .is_empty()
        );
        assert!(
            Roling
                .get_holders_of_role_named(&read, empty, name("member"))
                .is_empty()
        );
        assert_eq!(Roling.get_roles(&read, mara, one), [other, member]);
    });
}

#[test]
fn two_instances_keep_roles_and_grants_separate_in_one_store() {
    let (mut store, course, [mara, _], [list, ..]) = setup();
    let lists = State::new(&mut store).unwrap();
    action_ok(&mut store, &lists, |tx| {
        let role = Roling.ensure_role(tx, name("member"), capabilities(["tasks:manage"]));
        Roling.grant(tx, mara, list, role).unwrap();
    });
    run(&mut store, 0, |flow| {
        let course = course.read_tx(flow).unwrap();
        let lists = lists.read_tx(flow).unwrap();
        assert!(Roling.get_role_by_name(&course, name("member")).is_none());
        assert!(
            !Roling
                .has_capability(&course, mara, list, capability("tasks:manage"))
                .0
        );
        assert!(
            Roling
                .has_capability(&lists, mara, list, capability("tasks:manage"))
                .0
        );
    });
}
