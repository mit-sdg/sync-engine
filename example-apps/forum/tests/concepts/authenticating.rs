use engine::{
    Failure, FaultKind, Store,
    wire::{Value, Wire, WireCx},
};
use forum::authenticating::{
    Actions, AuthenticateRefusal, Authenticating, ChangePasswordRefusal, Queries, ReadTx,
    RegisterRefusal, State, Tx, User, UserId,
    values::{Password, Username},
};

use super::{run, store_with_test_entropy};

const PASSWORD: &str = "long-enough-secret";

struct Accounts {
    store: Store,
    state: State,
    wire: WireCx,
    auth: Authenticating,
}

impl Accounts {
    fn new() -> Self {
        let mut store = store_with_test_entropy();
        let state = State::new(&mut store).unwrap();
        let mut wire = WireCx::default();
        let (_, origin) = state.wire_origins().next().unwrap();
        wire.register_origin("Authenticating.Users", origin)
            .unwrap();
        wire.set_kind::<UserId>(&[origin]);
        let auth = Authenticating;
        Self {
            store,
            state,
            wire,
            auth,
        }
    }

    fn act<T, E>(
        &mut self,
        action: impl FnOnce(&Authenticating, &mut Tx<'_>) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        self.store.flow(0, 0, |flow| {
            action(&self.auth, &mut self.state.tx(flow).unwrap())
        })
    }

    fn ask<T>(&mut self, query: impl FnOnce(&Authenticating, &ReadTx<'_>) -> T) -> T {
        run(&mut self.store, 0, |flow| {
            query(&self.auth, &self.state.read_tx(flow).unwrap())
        })
    }

    fn register(
        &mut self,
        username: &str,
        password: &str,
    ) -> Result<UserId, Failure<RegisterRefusal>> {
        self.act(|auth, tx| auth.register(tx, Username(username.into()), Password(password.into())))
    }

    fn add(&mut self, username: &str) -> UserId {
        self.register(username, PASSWORD).unwrap()
    }
}

#[test]
fn register_stores_username_and_a_salted_verifier_but_no_password() {
    let mut accounts = Accounts::new();
    let user = accounts.add("nadia");
    let other = accounts.add("other");
    accounts.ask(|auth, read| {
        assert_eq!(
            auth.get_username(read, read.users().get(user).unwrap())
                .unwrap()
                .0,
            "nadia"
        );
        assert_eq!(
            auth.get_by_username(read, Username("nadia".into())),
            Some(user)
        );
        assert_eq!(auth.get_by_username(read, Username("Nadia".into())), None);
        assert_eq!(auth.get_user_count(read).0, 2);
    });
    let wire = accounts.wire.clone();
    accounts.ask(|_, read| {
        let users = read.users();
        let stored = users.get(user).unwrap();
        let other = users.get(other).unwrap();
        let row = User {
            username: stored.username().clone(),
            password_verifier: stored.password_verifier().clone(),
        }
        .encode(&wire);
        assert_eq!(row.field("password").unwrap(), None);
        let secret = row.required_field("passwordVerifier").unwrap();
        let Value::String(phc) = secret else {
            panic!("expected an encoded verifier")
        };
        assert!(phc.starts_with("$scrypt$ln=14,r=8,p=1$"));
        assert!(!format!("{row:?}").contains(PASSWORD));
        assert_ne!(secret, &other.password_verifier().encode(&wire));
        assert_eq!(User::decode(&row, &wire).unwrap().encode(&wire), row);
    });
}

#[test]
fn register_checks_username_and_password() {
    use RegisterRefusal::*;
    let mut accounts = Accounts::new();
    for (name, password, refusal) in [
        ("ab", PASSWORD, UsernameInvalidLength),
        (&"a".repeat(33), PASSWORD, UsernameInvalidLength),
        ("9lives", PASSWORD, UsernameInvalidChars),
        ("na dia", PASSWORD, UsernameInvalidChars),
        ("nadia", "short", PasswordInvalidLength),
        ("nadia", &"p".repeat(129), PasswordInvalidLength),
        ("nadia", "😀😀😀", PasswordInvalidLength),
    ] {
        assert_eq!(
            accounts.register(name, password),
            Err(Failure::Refused(refusal))
        );
    }
    assert_eq!(accounts.ask(|auth, read| auth.get_user_count(read)).0, 0);
    assert!(accounts.register("a-1_", "😀😀😀😀😀😀😀😀").is_ok());
}

#[test]
fn register_refuses_a_taken_username() {
    let mut accounts = Accounts::new();
    accounts.add("nadia");
    assert_eq!(
        accounts.register("nadia", PASSWORD),
        Err(Failure::Refused(RegisterRefusal::UsernameTaken)),
    );
}

#[test]
fn authenticate_recognizes_the_exact_pair_and_refuses_wrong_credentials() {
    let mut accounts = Accounts::new();
    let user = accounts.add("nadia");
    for (username, password, result) in [
        ("nadia", PASSWORD, Ok(user)),
        (
            "nadia",
            "wrong-password",
            Err(Failure::Refused(AuthenticateRefusal::InvalidCredentials)),
        ),
        (
            "nobody",
            PASSWORD,
            Err(Failure::Refused(AuthenticateRefusal::InvalidCredentials)),
        ),
    ] {
        assert_eq!(
            accounts.act(|auth, tx| auth.authenticate(
                tx,
                Username(username.into()),
                Password(password.into())
            )),
            result
        );
    }
}

#[test]
fn change_password_checks_the_current_password_first_and_updates_the_verifier() {
    let mut accounts = Accounts::new();
    let user = accounts.add("nadia");
    let mut change = |old: &str, new: &str| {
        accounts.act(|auth, tx| {
            auth.change_password(tx, user, Password(old.into()), Password(new.into()))
        })
    };
    assert_eq!(
        change("wrong", "x"),
        Err(Failure::Refused(ChangePasswordRefusal::InvalidCredentials))
    );
    assert_eq!(
        change(PASSWORD, "x"),
        Err(Failure::Refused(
            ChangePasswordRefusal::PasswordInvalidLength
        ))
    );
    assert_eq!(change(PASSWORD, "another-secret"), Ok(()));
    let mut authenticate = |secret: &str| {
        accounts.act(|auth, tx| {
            auth.authenticate(tx, Username("nadia".into()), Password(secret.into()))
        })
    };
    assert_eq!(
        authenticate(PASSWORD),
        Err(Failure::Refused(AuthenticateRefusal::InvalidCredentials))
    );
    assert_eq!(authenticate("another-secret"), Ok(user));
}

#[test]
fn password_changes_survive_a_fresh_implementation_using_the_same_state() {
    let mut accounts = Accounts::new();
    let user = accounts.add("restart_user");
    accounts.auth = Authenticating;
    assert_eq!(
        accounts.act(|auth, tx| auth.change_password(
            tx,
            user,
            Password(PASSWORD.into()),
            Password("second-password".into())
        )),
        Ok(())
    );
    accounts.auth = Authenticating;
    assert_eq!(
        accounts.act(|auth, tx| auth.authenticate(
            tx,
            Username("restart_user".into()),
            Password("second-password".into())
        )),
        Ok(user)
    );
}

#[test]
fn unavailable_salt_entropy_faults_registration_and_leaves_no_account() {
    let mut store = Store::new().unwrap();
    let state = State::new(&mut store).unwrap();
    let auth = Authenticating;
    let failure = store.flow(0, 0, |flow| {
        auth.register(
            &mut state.tx(flow).unwrap(),
            Username("nadia".into()),
            Password(PASSWORD.into()),
        )
    });
    assert!(
        matches!(failure, Err(Failure::Fault(fault)) if fault.kind == FaultKind::EntropyUnavailable)
    );
    assert_eq!(
        run(&mut store, 0, |flow| auth
            .get_user_count(&state.read_tx(flow).unwrap())
            .0),
        0
    );
}
