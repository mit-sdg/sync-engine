pub mod values;

include!(concat!(env!("OUT_DIR"), "/profiling.rs"));

use values::Email;

pub struct Profiling;

impl Actions for Profiling {
    fn set_email(&self, tx: &mut Tx<'_>, user: User, email: Option<Email>) {
        let mut users = tx.users();
        if email.is_some() {
            users.set(user, UserFields { email });
        } else {
            let _ = users.remove(user);
        }
    }
}

impl Queries for Profiling {
    fn get_email(&self, tx: &ReadTx<'_>, user: User) -> Option<Email> {
        tx.users().get(user)?.email().clone()
    }
}
