use engine::{Failure, Fault, FaultKind, Origin, Promise, Store};

use super::{values::Reputation, *};

#[test]
fn vouching_for_a_user_without_reputation_breaks_promise_one() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let people = Origin::new(&mut store).unwrap();
    let (ari, bo) = store
        .startup(0, 0, |flow| {
            let ari = User::bind(people.allocate(flow)?);
            let bo = User::bind(people.allocate(flow)?);
            let mut tx = state.tx(flow)?;
            tx.users().set(
                ari,
                UserFields {
                    reputation: Reputation(10),
                },
            );
            tx.verified_users().add(
                ari,
                VerifiedUser {
                    verified_on: values::Time(1),
                },
            );
            Ok::<_, Fault>((ari, bo))
        })
        .unwrap();
    let Err(Failure::Fault(fault)) = store.flow(0, 0, |flow| {
        state.tx(flow)?.vouches().add(Vouch {
            sponsor: ari,
            candidate: bo,
        });
        Ok::<_, Fault>(())
    }) else {
        panic!("vouched for a user without reputation");
    };
    assert_eq!(fault.kind, FaultKind::Promise(Promise::SetMember));
    assert_eq!(fault.declaration, "Vouches.candidate");
    assert_eq!(
        fault.to_string(),
        "Referenced member is not in its set (Vouches.candidate): Vouches#1: Users#2"
    );
}

#[test]
fn removing_a_parameter_set_member_removes_its_subset_memberships() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let people = Origin::new(&mut store).unwrap();
    let ari = store
        .startup(0, 0, |flow| {
            let ari = User::bind(people.allocate(flow)?);
            let mut tx = state.tx(flow)?;
            tx.users().set(
                ari,
                UserFields {
                    reputation: Reputation(10),
                },
            );
            tx.verified_users().add(
                ari,
                VerifiedUser {
                    verified_on: values::Time(1),
                },
            );
            tx.trusted_users().add(ari);
            Ok::<_, Fault>(ari)
        })
        .unwrap();
    store
        .flow(0, 0, |flow| {
            assert!(state.tx(flow)?.users().remove(ari));
            Ok::<_, Fault>(())
        })
        .unwrap();
    store
        .flow(0, 0, |flow| {
            let mut tx = state.tx(flow)?;
            assert!(!tx.users().contains(ari));
            assert!(!tx.verified_users().contains(ari));
            assert!(!tx.trusted_users().contains(ari));
            Ok::<_, Fault>(())
        })
        .unwrap();
}
