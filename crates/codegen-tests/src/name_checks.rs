//! Handwritten concept code cannot access a generated identity's private field.
//!
//! ```compile_fail,E0616
//! mod concept {
//!     pub mod values {
//!         pub use codegen_tests::name_checks::values::Code;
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

    wire_value!(Code: u64);
}

include!(concat!(env!("OUT_DIR"), "/fixtures/name_checks.rs"));

#[cfg(test)]
mod tests;
