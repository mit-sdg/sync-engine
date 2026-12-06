pub mod values;

include!(concat!(env!("OUT_DIR"), "/sessioning.rs"));

#[cfg(test)]
pub(crate) fn external_subject(identity: engine::Ref) -> Subject {
    Subject(identity)
}
