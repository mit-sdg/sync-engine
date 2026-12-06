pub mod values;

include!(concat!(env!("OUT_DIR"), "/publishing.rs"));

#[cfg(test)]
pub(crate) fn external_item(identity: engine::Ref) -> Item {
    Item(identity)
}
