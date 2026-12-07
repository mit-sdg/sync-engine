//! Names for classification values and their stage enums.

use concept::schema::Schema;

use crate::{model::BlockId, names::Names};

pub(crate) struct Kind<'a> {
    pub ssf_name: &'a str,
    pub name: String,
    pub variants: Vec<(&'a str, String)>,
}

pub(crate) struct Stages<'a> {
    pub kind: &'a Kind<'a>,
    pub name: String,
    pub blocks: Vec<Option<BlockId>>,
}

pub(crate) fn kinds<'a>(schema: &'a Schema, names: &mut Names) -> Vec<Kind<'a>> {
    schema
        .classifications
        .iter()
        .map(|classification| {
            let mut variants = Names::default();
            Kind {
                ssf_name: &classification.name,
                name: names.claim(&classification.name),
                variants: classification
                    .values
                    .iter()
                    .map(|value| (value.as_str(), variants.claim(value)))
                    .collect(),
            }
        })
        .collect()
}
