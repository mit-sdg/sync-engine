pub mod values;

include!(concat!(env!("OUT_DIR"), "/vouching.rs"));

#[cfg(test)]
mod tests;
