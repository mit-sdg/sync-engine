include!(concat!(env!("OUT_DIR"), "/hosting.rs"));

/// The forum established by startup.
pub struct Hosting;

impl Actions for Hosting {
    fn ensure_forum(&self, tx: &mut Tx<'_>) {
        if !tx.hosted_forum().is_set() {
            let forum = tx.forums().add();
            tx.hosted_forum().set(forum);
        }
    }
}

impl Queries for Hosting {
    fn forum(&self, tx: &ReadTx<'_>) -> ForumId {
        tx.hosted_forum().get()
    }
}
