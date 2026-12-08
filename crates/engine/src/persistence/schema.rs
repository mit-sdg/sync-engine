mod compatibility;
mod declarations;
mod remap;
pub(crate) use compatibility::renamed;
pub(super) use remap::remap_row;

/// A former name for a stored declaration or field.
#[derive(Clone, Copy, Debug)]
pub struct Alias<'a> {
    pub original: &'a str,
    pub current: &'a str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SchemaDescription {
    pub concepts: Vec<(String, String)>,
    pub normalizations: Vec<(String, u64)>,
    pub parameters: Vec<(String, Vec<String>)>,
    pub containments: Vec<(String, String)>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    pub kind: BlockKind,
    pub row: Row,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Owned(Collection),
    Parameter {
        collection: Collection,
        parameter: String,
    },
    Subset(Collection),
    Singleton {
        required: bool,
    },
    SingletonSubset {
        required: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Set,
    Seq,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub fields: Vec<Field>,
    /// Each component is the path of its declaring field.
    pub unique: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub optional: bool,
    pub atom: Atom,
    pub collection: Option<Collection>,
    pub pair: Option<Row>,
    /// Stages whose membership is defined by this field.
    pub stages: Vec<Stage>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Atom {
    Value(String),
    Classification { name: String, values: Vec<String> },
    Identity(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub name: String,
    pub row: Row,
}

fn stage_row<'a>(field: &'a Field, variant: &str) -> Option<&'a Row> {
    field
        .stages
        .iter()
        .find(|stage| stage.name == variant)
        .map(|stage| &stage.row)
}

impl SchemaDescription {
    pub(super) fn parameter_origins(&self, kind: &BlockKind) -> Option<&[String]> {
        let BlockKind::Parameter { parameter, .. } = kind else {
            return None;
        };
        Some(
            self.parameters
                .iter()
                .find(|(name, _)| name == parameter)
                .map_or(&[], |(_, origins)| origins.as_slice()),
        )
    }
}
