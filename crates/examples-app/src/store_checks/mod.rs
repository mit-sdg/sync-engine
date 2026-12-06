pub mod values;

#[cfg(test)]
mod tests;

include!(concat!(env!("OUT_DIR"), "/fixtures/store_checks.rs"));
