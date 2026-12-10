mod after;
mod codec;
mod compatibility;
mod declarations;
mod remap;
pub(super) use after::check_after_payloads;
pub(super) use compatibility::additive_block;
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
    pub blocks: Vec<Block>,
    pub after_payloads: Vec<AfterPayload>,
}

/// The version and field types of a pending reaction payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AfterPayload {
    pub reaction: String,
    pub version: u64,
    pub fields: Vec<(String, crate::wire::Value)>,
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

pub(super) fn stage_row<'a>(field: &'a Field, variant: &str) -> Option<&'a Row> {
    field
        .stages
        .iter()
        .find(|stage| stage.name == variant)
        .map(|stage| &stage.row)
}

impl SchemaDescription {
    /// The identity origins allowed in a stored sequence.
    pub fn sequence_origins(&self, name: &str) -> Option<&[String]> {
        let block = self.block(name)?;
        let parent = match block.kind {
            BlockKind::Owned(Collection::Seq)
            | BlockKind::Parameter {
                collection: Collection::Seq,
                ..
            } => block,
            BlockKind::Subset(Collection::Seq) => self.block(name.rsplit_once('.')?.0)?,
            _ => return None,
        };
        match parent.kind {
            BlockKind::Owned(_) => Some(std::slice::from_ref(&parent.name)),
            _ => self.row_origins(parent),
        }
    }

    pub(super) fn row_origins(&self, block: &Block) -> Option<&[String]> {
        let parent = match block.kind {
            BlockKind::Subset(_) | BlockKind::SingletonSubset { .. } => {
                self.block(block.name.rsplit_once('.')?.0)?
            }
            _ => block,
        };
        let BlockKind::Parameter { parameter, .. } = &parent.kind else {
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
