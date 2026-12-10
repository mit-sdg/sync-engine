pub mod values;

include!(concat!(env!("OUT_DIR"), "/authenticating.rs"));

use values::{Count, Password, Username};

/// Accounts and password authentication.
pub struct Authenticating;

impl Actions for Authenticating {
    fn register(
        &self,
        tx: &mut Tx<'_>,
        username: Username,
        password: Password,
    ) -> Result<UserId, RegisterRefusal> {
        if !(3..=32).contains(&username.0.chars().count()) {
            return Err(RegisterRefusal::UsernameInvalidLength);
        }
        if !well_formed(&username) {
            return Err(RegisterRefusal::UsernameInvalidChars);
        }
        if !password.valid_length() {
            return Err(RegisterRefusal::PasswordInvalidLength);
        }
        if tx.users().find_by_username(&username).is_some() {
            return Err(RegisterRefusal::UsernameTaken);
        }
        let Some(password_verifier) = derive_verifier(tx, &password) else {
            return Err(RegisterRefusal::PasswordInvalidLength);
        };
        Ok(tx.users().add(User {
            username,
            password_verifier,
        }))
    }

    fn authenticate(
        &self,
        tx: &mut Tx<'_>,
        username: Username,
        password: Password,
    ) -> Result<UserId, AuthenticateRefusal> {
        let mut users = tx.users();
        let id = users.find_by_username(&username);
        let row = id.and_then(|id| users.get(id));
        if password.matches(row.as_ref().map(UserView::password_verifier)) {
            return id.ok_or(AuthenticateRefusal::InvalidCredentials);
        }
        Err(AuthenticateRefusal::InvalidCredentials)
    }

    fn change_password(
        &self,
        tx: &mut Tx<'_>,
        user: UserId,
        current: Password,
        replacement: Password,
    ) -> Result<(), ChangePasswordRefusal> {
        let users = tx.users();
        let row = users.get(user);
        if !current.matches(row.as_ref().map(UserView::password_verifier)) {
            return Err(ChangePasswordRefusal::InvalidCredentials);
        }
        if !replacement.valid_length() {
            return Err(ChangePasswordRefusal::PasswordInvalidLength);
        }
        let Some(verifier) = derive_verifier(tx, &replacement) else {
            return Err(ChangePasswordRefusal::PasswordInvalidLength);
        };
        tx.users().set_password_verifier(user, verifier);
        Ok(())
    }
}

impl Queries for Authenticating {
    fn get_username(&self, tx: &ReadTx<'_>, user: UserId) -> Option<Username> {
        Some(tx.users().get(user)?.username().clone())
    }

    fn get_by_username(&self, tx: &ReadTx<'_>, username: Username) -> Option<UserId> {
        tx.users().find_by_username(&username)
    }

    fn get_user_count(&self, tx: &ReadTx<'_>) -> Count {
        Count(tx.users().iter().count())
    }
}

fn derive_verifier(tx: &mut Tx<'_>, password: &Password) -> Option<values::PasswordVerifier> {
    let verifier = password.derive_verifier(tx.entropy());
    if verifier.is_none() {
        tx.record_fault(engine::Fault::execution("Authenticating.passwordVerifier"));
    }
    verifier
}

fn well_formed(username: &Username) -> bool {
    let mut bytes = username.0.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
