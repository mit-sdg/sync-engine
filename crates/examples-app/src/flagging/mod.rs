pub mod values;

include!(concat!(env!("OUT_DIR"), "/flagging.rs"));

#[cfg(test)]
pub(crate) fn external_reporter(identity: engine::Ref) -> Reporter {
    Reporter(identity)
}

#[cfg(test)]
pub(crate) fn external_target(identity: engine::Ref) -> Target {
    Target(identity)
}
