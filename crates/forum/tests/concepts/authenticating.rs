use engine::{
    Failure, FaultKind, Store,
    wire::{Value, Wire, WireCx},
};
use forum::authenticating::{
    Actions, AuthenticateRefusal, Authenticating, ChangePasswordRefusal, Queries, ReadTx,
    RegisterRefusal, State, Tx, User, UserId,
    values::{Email, Password, Ref, Username},
};

use super::{run, store_with_test_entropy};

const PASSWORD: &str = "long-enough-secret";
const EMAIL: &str = "nadia@example.edu";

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
        let auth = Authenticating::new(wire.clone());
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
        email: &str,
    ) -> Result<UserId, Failure<RegisterRefusal>> {
        self.act(|auth, tx| {
            auth.register(
                tx,
                Username(username.into()),
                Password(password.into()),
                Email(email.into()),
            )
        })
    }

    fn add(&mut self, username: &str) -> UserId {
        self.register(username, PASSWORD, EMAIL).unwrap()
    }
}

#[test]
fn register_stores_username_email_and_a_salted_verifier_but_no_password() {
    let mut accounts = Accounts::new();
    let user = accounts.add("nadia");
    let other = accounts.add("other");
    accounts.ask(|auth, read| {
        let row = auth.get_by_id(read, user).unwrap();
        assert_eq!(row.username.0, "nadia");
        assert_eq!(row.email.0, EMAIL);
        assert_eq!(
            auth.get_by_username(read, Username("nadia".into())),
            Some(user)
        );
        assert_eq!(auth.get_by_username(read, Username("Nadia".into())), None);
        assert_eq!(auth.get_user_count(read), 2);
    });
    let wire = accounts.wire.clone();
    accounts.ask(|_, read| {
        let users = read.users();
        let stored = users.get(user).unwrap();
        let other = users.get(other).unwrap();
        let row = User {
            username: stored.username().clone(),
            password_verifier: stored.password_verifier().clone(),
            email: stored.email().clone(),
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
fn register_checks_email_username_and_password_in_commons_order() {
    use RegisterRefusal::*;
    let mut accounts = Accounts::new();
    for (name, password, email, refusal) in [
        ("ab", "short", "not-an-address", InvalidBody),
        ("ab", PASSWORD, EMAIL, UsernameInvalidLength),
        (&"a".repeat(33), PASSWORD, EMAIL, UsernameInvalidLength),
        ("9lives", PASSWORD, EMAIL, UsernameInvalidChars),
        ("na dia", PASSWORD, EMAIL, UsernameInvalidChars),
        ("nadia", "short", EMAIL, PasswordInvalidLength),
        ("nadia", &"p".repeat(129), EMAIL, PasswordInvalidLength),
        ("nadia", "😀😀😀", EMAIL, PasswordInvalidLength),
    ] {
        assert_eq!(
            accounts.register(name, password, email),
            Err(Failure::Refused(refusal))
        );
    }
    assert_eq!(accounts.ask(|auth, read| auth.get_user_count(read)), 0);
    assert!(accounts.register("a-1_", "😀😀😀😀", "@").is_ok());
}

#[test]
fn register_refuses_a_taken_username() {
    let mut accounts = Accounts::new();
    accounts.add("nadia");
    assert_eq!(
        accounts.register("nadia", PASSWORD, "other@example.edu"),
        Err(Failure::Refused(RegisterRefusal::UsernameTaken)),
    );
}

#[test]
fn search_answers_case_blind_prefixes_in_username_order_at_most_ten() {
    let mut accounts = Accounts::new();
    let mara = accounts.add("Mara");
    let mara_v = accounts.add("mara_v");
    for name in ["noah", "nadia", "Nate"] {
        accounts.add(name);
    }
    let mut search = |prefix: &str| {
        accounts.ask(|auth, read| {
            auth.search(read, Username(prefix.into()))
                .into_iter()
                .map(|row| (row.user, row.username.0))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        search("MA"),
        [(mara, "Mara".into()), (mara_v, "mara_v".into())]
    );
    assert_eq!(
        search("n")
            .into_iter()
            .map(|(_, name)| name)
            .collect::<Vec<_>>(),
        ["Nate", "nadia", "noah"]
    );
    assert!(search("zzz").is_empty());
    for i in (0..12).rev() {
        accounts.add(&format!("zed{i:02}"));
    }
    let dozen = accounts.ask(|auth, read| {
        auth.search(read, Username("zed".into()))
            .into_iter()
            .map(|row| row.username.0)
            .collect::<Vec<_>>()
    });
    assert_eq!(
        dozen,
        (0..10).map(|i| format!("zed{i:02}")).collect::<Vec<_>>()
    );
}

#[test]
fn resolution_prefers_existing_id_then_exact_name_then_unique_folded_name() {
    let mut accounts = Accounts::new();
    let title = accounts.add("Elena");
    let Value::String(title_ref) = title.encode(&accounts.wire) else {
        panic!("expected user reference")
    };
    let resolve = |accounts: &mut Accounts, text: &str| {
        accounts.ask(|auth, read| {
            auth.resolve_identity(read, Ref(text.into()))
                .map(|row| (row.user, row.username.0))
        })
    };
    assert_eq!(
        resolve(&mut accounts, &title_ref),
        Some((title, "Elena".into()))
    );
    assert_eq!(
        resolve(&mut accounts, "elena"),
        Some((title, "Elena".into()))
    );
    assert_eq!(resolve(&mut accounts, "nobody"), None);
    assert_eq!(resolve(&mut accounts, "opaque-user"), None);
    assert_eq!(resolve(&mut accounts, "Authenticating.Users/999"), None);

    let lower = accounts.add("elena");
    let Value::String(lower_ref) = lower.encode(&accounts.wire) else {
        panic!("expected user reference")
    };
    assert_eq!(
        resolve(&mut accounts, "Elena"),
        Some((title, "Elena".into()))
    );
    assert_eq!(
        resolve(&mut accounts, "elena"),
        Some((lower, "elena".into()))
    );
    assert_eq!(resolve(&mut accounts, "ELENA"), None);
    assert_eq!(
        resolve(&mut accounts, &lower_ref),
        Some((lower, "elena".into()))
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
    assert_eq!(change(PASSWORD, "another-secret"), Ok(user));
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
    accounts.auth = Authenticating::new(accounts.wire.clone());
    assert_eq!(
        accounts.act(|auth, tx| auth.change_password(
            tx,
            user,
            Password(PASSWORD.into()),
            Password("second-password".into())
        )),
        Ok(user)
    );
    accounts.auth = Authenticating::new(accounts.wire.clone());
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
    let auth = Authenticating::new(WireCx::default());
    let failure = store.flow(0, 0, |flow| {
        auth.register(
            &mut state.tx(flow).unwrap(),
            Username("nadia".into()),
            Password(PASSWORD.into()),
            Email(EMAIL.into()),
        )
    });
    assert!(
        matches!(failure, Err(Failure::Fault(fault)) if fault.kind == FaultKind::EntropyUnavailable)
    );
    assert_eq!(
        run(&mut store, 0, |flow| auth
            .get_user_count(&state.read_tx(flow).unwrap())),
        0
    );
}
