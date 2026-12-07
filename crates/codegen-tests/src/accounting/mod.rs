pub mod values;

include!(concat!(env!("OUT_DIR"), "/accounting.rs"));

pub struct Accounting;

impl Actions for Accounting {
    fn register(&self, tx: &mut Tx<'_>, name: values::Name) -> Result<UserId, RegisterRefusal> {
        let mut users = tx.users();
        let duplicate = users.find_by_name(&name).is_some();
        let user = users.add(User { name });
        if duplicate {
            return Err(RegisterRefusal::DuplicateName);
        }
        Ok(user)
    }
}

impl Queries for Accounting {
    fn user(&self, tx: &ReadTx<'_>, name: values::Name) -> Option<UserId> {
        tx.users().find_by_name(&name)
    }
}
