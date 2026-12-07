//! Generates table lookups for fields that hold identities.

use concept::schema::Type;

use crate::{
    access::method,
    model::{BlockId, Model, OPTION, bare},
    names::{Names, snake},
};

pub(crate) fn render(
    model: &Model<'_>,
    block: BlockId,
    identity: &str,
    names: &mut Names,
    out: &mut String,
) {
    let mut writer = Writer {
        model,
        identity,
        names,
        out,
    };
    writer.block(block, "");
}

struct Writer<'a, 's> {
    model: &'s Model<'a>,
    identity: &'s str,
    names: &'s mut Names,
    out: &'s mut String,
}

impl Writer<'_, '_> {
    fn block(&mut self, block: BlockId, prefix: &str) {
        let item = &self.model.blocks[block];
        for field in &item.fields {
            let path = format!("{prefix}{}", bare(&field.name));
            let ty = match &field.ssf.ty {
                Type::Collection { element, .. } => element,
                ty => ty,
            };
            if let Some(target) = self.model.identity_target(ty) {
                let name = self.names.claim(&format!("by_{path}"));
                let declaration = item.field_declaration(field);
                let key = target.member_key.or(target.subset_key).map_or_else(
                    || format!("{OPTION}::None"),
                    |key| format!("{OPTION}::Some({key})"),
                );
                let target = &self.model.identities[target.set];
                let identity = self.identity;
                method(
                    self.out,
                    &format!(
                        "{name}(&self, value: {target}) -> impl Iterator<Item = {identity}> + '_"
                    ),
                    &format!("self.0.by_field({key}, {declaration:?}, value.0).map({identity})"),
                );
            }
            if let Some(pair) = field.pair {
                self.block(pair, &format!("{path}_"));
            }
            if let Some(stage) = field.stage {
                for &stage in self.model.stages[stage].blocks.iter().flatten() {
                    let qualifier = snake(self.model.blocks[stage].qualifier.unwrap_or_default());
                    self.block(stage, &format!("{prefix}{qualifier}_"));
                }
            }
        }
    }
}
