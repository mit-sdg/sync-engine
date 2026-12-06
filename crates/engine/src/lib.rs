//! Placeholder for the sync-engine runtime.

/// An opaque identity. Storage will decide its final representation.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ref {
    origin: u64,
    number: u64,
}
