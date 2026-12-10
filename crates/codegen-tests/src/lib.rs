//! Compile fixture for the repository's example concepts.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

macro_rules! wire_value {
    ($($name:ident: $wire:ty $(=> $shape:expr)?),+ $(,)?) => {$(
        impl ::engine::wire::Wire for $name {
            fn shape() -> ::engine::wire::Shape {
                wire_value!(@shape $wire $(=> $shape)?)
            }

            fn encode(&self, cx: &::engine::wire::WireCx) -> ::engine::wire::Value {
                ::engine::wire::Wire::encode(&self.0, cx)
            }

            fn decode(
                value: &::engine::wire::Value,
                cx: &::engine::wire::WireCx,
            ) -> Result<Self, ::engine::wire::BadInput> {
                ::engine::wire::Wire::decode(value, cx).map(Self)
            }
        }
    )+};
    (@shape $wire:ty => $shape:expr) => { $shape };
    (@shape $wire:ty) => { <$wire as ::engine::wire::Wire>::shape() };
}

pub mod accounting;
pub mod blog;
pub mod categorizing;
pub mod composing;
pub mod featuring;
pub mod flagging;
pub mod listing;
pub mod name_checks;
pub mod posting;
pub mod publishing;
pub mod reviewing;
pub mod sessioning;
pub mod sharing;
pub mod surveying;
pub mod vouching;

#[cfg(test)]
#[cfg(test)]
pub mod post_publishing;
#[cfg(test)]
mod principles;
#[cfg(test)]
pub mod store_checks;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wire_tests;

/// Blog's computations and views written in Rust.
pub struct Computing;

#[cfg(test)]
pub mod envelope {
    include!(concat!(env!("OUT_DIR"), "/fixtures/envelope.rs"));

    #[test]
    fn a_parameter_named_from_keeps_its_name_and_identity_conversion() {
        let mut store = engine::Store::new().unwrap();
        let origin = engine::Origin::new(&mut store).unwrap();
        let result = store.flow(0, 0, |flow| {
            let outside = origin.allocate(flow)?;
            let from = From::bind(outside);
            assert_eq!(engine::Ref::from(from), outside);
            Ok::<_, engine::Fault>(())
        });
        assert!(result.is_ok());
    }
}
