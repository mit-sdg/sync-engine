use super::{Atom, Row, SchemaDescription};

pub(super) struct Declarations {
    names: Vec<String>,
}

impl Declarations {
    pub(super) fn new(schema: &SchemaDescription) -> Self {
        let mut declarations = Self { names: Vec::new() };
        for block in &schema.blocks {
            let name = &block.name;
            declarations.names.push(name.clone());
            declarations.add_row(&block.row, name);
        }
        declarations
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    fn add_row(&mut self, row: &Row, owner: &str) {
        for field in &row.fields {
            let path = format!("{owner}.{}", field.name);
            self.names.push(path.clone());
            if let Atom::Classification { name, .. } = &field.atom {
                self.names.push(name.clone());
            }
            if let Some(pair) = &field.pair {
                self.add_row(pair, &path);
            }
            for stage in &field.stages {
                let name = format!("{path}.{}", stage.name);
                self.names.push(name.clone());
                self.add_row(&stage.row, &name);
            }
        }
    }
}
