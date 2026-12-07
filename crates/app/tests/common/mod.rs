use std::collections::HashMap;

use concept::schema::Schema;

pub fn blog_concepts() -> HashMap<String, Schema> {
    schemas([
        include_str!("../../../../fixtures/concepts/examples/Accounting.concept"),
        include_str!("../../../../fixtures/concepts/examples/Posting.concept"),
        include_str!("../../../../fixtures/concepts/examples/Publishing.concept"),
        include_str!("../../../../fixtures/concepts/examples/Flagging.concept"),
        include_str!("../../../../fixtures/concepts/examples/Sessioning.concept"),
        include_str!("../../../../fixtures/concepts/examples/Categorizing.concept"),
    ])
}

pub fn schemas<'a>(sources: impl IntoIterator<Item = &'a str>) -> HashMap<String, Schema> {
    sources
        .into_iter()
        .map(|text| {
            let reading = concept::read(text);
            assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
            let schema = reading.schema.unwrap();
            (schema.concept.clone(), schema)
        })
        .collect()
}
