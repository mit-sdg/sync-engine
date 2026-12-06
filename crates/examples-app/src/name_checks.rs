//! Handwritten concept code cannot unwrap or construct a generated identity.
//!
//! ```compile_fail,E0616
//! mod concept {
//!     pub mod values {
//!         #[derive(Clone, Debug, PartialEq, Eq, Hash)]
//!         pub struct Code(pub u64);
//!     }
//!     include!(concat!(env!("OUT_DIR"), "/fixtures/name_checks.rs"));
//!
//!     fn invent(post: PostId) -> User {
//!         User(post.0)
//!     }
//! }
//! ```

pub mod values {
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct Code(pub u64);
}

include!(concat!(env!("OUT_DIR"), "/fixtures/name_checks.rs"));

#[cfg(test)]
mod tests;
