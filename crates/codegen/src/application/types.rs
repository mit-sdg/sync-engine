use std::{collections::HashMap, fmt::Write};

use composition::checked as c;
use concept::schema;

use super::{App, Instance, stem};
use crate::{
    model::bare,
    names::{Names, identifier, snake},
    wire,
};

#[derive(Default)]
pub(super) struct Types<'a> {
    model: &'a [c::Type],
    rust: Vec<String>,
    identities: Vec<(String, Vec<String>)>,
    rows: Vec<Row>,
    view_rows: HashMap<c::DeclarationId, String>,
    names: Names,
}

struct Row {
    name: String,
    fields: Vec<wire::Field>,
}

fn identity_name(identities: &[c::Identity]) -> String {
    let parts = identities
        .iter()
        .map(|id| format!("{}{}", id.instance, id.member))
        .collect::<Vec<_>>();
    format!("{}Id", parts.join("Or"))
}

pub(super) fn origin(identity: &c::Identity) -> String {
    format!("{}.{}", identity.instance, identity.set)
}

pub(super) fn field_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut rust = Names::default();
    names
        .into_iter()
        .map(|name| rust.claim(&snake(name)))
        .collect()
}

pub(super) fn initialize(field: &str, value: &str) -> String {
    if field == value {
        field.into()
    } else {
        format!("{field}: {value}")
    }
}

pub(super) fn field(fields: &[c::Field], name: &str) -> String {
    fields
        .iter()
        .zip(field_names(fields.iter().map(|f| f.name.as_str())))
        .find_map(|(field, rust)| (field.name == name).then_some(rust))
        .unwrap_or_else(|| super::rust(name))
}

pub(super) fn wrap(value: String, present: c::Presence) -> String {
    match present {
        c::Presence::Present => value,
        c::Presence::MaybeMissing => format!("Option<{value}>"),
    }
}

impl<'a> Types<'a> {
    pub(super) fn new(app: &App<'a>) -> Self {
        let mut types = Self {
            model: &app.program.types,
            ..Self::default()
        };
        for (i, declaration) in app.program.declarations.iter().enumerate() {
            if let c::Body::View(view) = &declaration.body
                && matches!(view.signature.result, c::ResultShape::Row { .. })
            {
                let name = stem(super::fragment(&app.names[i]));
                let alias = types.names.claim(&format!("{name}Row"));
                types.view_rows.insert(c::DeclarationId(i), alias);
            }
        }
        let mut preferred = HashMap::new();
        for (i, d) in app.program.declarations.iter().enumerate() {
            let name = stem(bare(&app.names[i]));
            if let c::Body::Request(request) = &d.body
                && let Some(answer) = request.answer
            {
                let mut ty = answer.ty;
                if let c::Type::List { element, .. } = app.program.types[ty.0] {
                    ty = element.ty;
                }
                preferred
                    .entry(ty)
                    .or_insert_with(|| format!("{name}AnswerRow"));
            }
        }
        for (i, ty) in app.program.types.iter().enumerate() {
            let rust = match ty {
                c::Type::Unit => "()".into(),
                c::Type::Value(name) => app.value_type(name),
                c::Type::Scalar(scalar) => match scalar {
                    c::Scalar::Flag => "bool",
                    c::Scalar::Instant => "::engine::Time",
                    c::Scalar::Number => "usize",
                    c::Scalar::Text => "String",
                }
                .into(),
                c::Type::Classification { concept, name } => app.classification(concept, name).0,
                c::Type::Identity(identities) => {
                    types.add_identity(identities.iter().map(origin), &identity_name(identities))
                }
                c::Type::List { element, .. } => format!("Vec<{}>", types.value(*element)),
                c::Type::Row { fields, .. } => {
                    let name = preferred.get(&c::TypeId(i)).cloned().unwrap_or_else(|| {
                        let parts = fields
                            .iter()
                            .map(|f| stem(&snake(&f.name)))
                            .collect::<Vec<_>>()
                            .join("");
                        format!("{parts}Row")
                    });
                    types.add_row(fields, &name)
                }
            };
            types.rust.push(rust);
        }
        for i in &app.instances {
            for set in &i.schema.sets {
                if set.owner != schema::Owner::Concept {
                    continue;
                }
                let member = crate::model::member(set);
                let name = format!("{}{}Id", i.ssf.name.text, member);
                types.add_identity([format!("{}.{}", i.ssf.name.text, set.name)], &name);
            }
            for binding in &i.ssf.bindings {
                let name = binding
                    .types
                    .iter()
                    .map(|ty| format!("{}{}", ty.instance.text, ty.member.text))
                    .collect::<Vec<_>>()
                    .join("Or");
                types.add_identity(
                    binding
                        .types
                        .iter()
                        .map(|ty| format!("{}.{}", ty.instance.text, ty.set)),
                    &format!("{name}Id"),
                );
            }
        }
        for (i, declaration) in app.program.declarations.iter().enumerate() {
            let name = stem(bare(&app.names[i]));
            match &declaration.body {
                c::Body::View(view) => {
                    types.add_result(&view.signature.result, &format!("{name}Row"));
                    if let c::ViewBody::Facts(rows) = &view.body {
                        types.add_nested(rows, &name);
                    }
                }
                c::Body::Computation(signature) => {
                    if let c::ResultShape::Row { fields, .. } = &signature.result
                        && fields.len() > 1
                    {
                        types.add_row(fields, &format!("{name}Output"));
                    }
                }
                _ => {}
            }
        }
        types
    }

    fn add_identity(
        &mut self,
        origins: impl IntoIterator<Item = String>,
        preferred: &str,
    ) -> String {
        let mut origins = origins.into_iter().collect::<Vec<_>>();
        origins.sort();
        if let Some((name, _)) = self
            .identities
            .iter()
            .find(|(_, existing)| *existing == origins)
        {
            return name.clone();
        }
        let name = self.names.claim(preferred);
        self.identities.push((name.clone(), origins));
        name
    }

    pub(super) fn part_identity(
        &self,
        instance: &Instance<'_>,
        part: &schema::Part,
    ) -> Option<&str> {
        let (_, set, _) = instance.identity_part(part)?;
        let mut origins = if set.owner == schema::Owner::Concept {
            vec![format!("{}.{}", instance.ssf.name.text, set.name)]
        } else {
            let member = crate::model::member(set);
            instance
                .ssf
                .bindings
                .iter()
                .find(|binding| binding.parameter.text == member)?
                .types
                .iter()
                .map(|ty| format!("{}.{}", ty.instance.text, ty.set))
                .collect()
        };
        origins.sort();
        self.identities
            .iter()
            .find(|(_, found)| *found == origins)
            .map(|(name, _)| name.as_str())
    }

    fn add_nested(&mut self, rows: &c::ViewRows, name: &str) {
        for line in &rows.lines {
            if let c::ViewLine::Nested { local, rows } = line {
                let name = format!("{name}{}", stem(&snake(&local.name)));
                self.add_result(&rows.result, &format!("{name}Row"));
                self.add_nested(rows, &name);
            }
        }
    }

    fn add_result(&mut self, result: &c::ResultShape, name: &str) {
        if let c::ResultShape::Row { fields, .. } = result {
            self.add_row(fields, name);
        }
    }

    pub(super) fn wire_field(
        &self,
        key: &str,
        name: String,
        value: c::Value,
        default: Option<String>,
    ) -> wire::Field {
        wire::Field {
            key: key.into(),
            name,
            ty: self.value(value),
            optional: value.presence == c::Presence::MaybeMissing,
            set: self.is_set(value),
            default,
            shape: self.shape(value),
        }
    }

    fn fields(&self, fields: &[c::Field]) -> Vec<wire::Field> {
        fields
            .iter()
            .zip(field_names(fields.iter().map(|f| f.name.as_str())))
            .map(|(field, name)| self.wire_field(&field.name, name, field.value, None))
            .collect()
    }

    fn add_row(&mut self, fields: &[c::Field], preferred: &str) -> String {
        let fields = self.fields(fields);
        if let Some(row) = self.rows.iter().find(|row| row.fields == fields) {
            return row.name.clone();
        }
        let name = self.names.claim(preferred);
        self.rows.push(Row {
            name: name.clone(),
            fields,
        });
        name
    }

    pub(super) fn row(&self, fields: &[c::Field]) -> &str {
        let fields = self.fields(fields);
        self.rows
            .iter()
            .find(|row| row.fields == fields)
            .map_or("()", |row| &row.name)
    }

    pub(super) fn value(&self, value: c::Value) -> String {
        wrap(self.rust[value.ty.0].clone(), value.presence)
    }

    // The Rust representation of a checked set is Vec, just like a sequence.
    pub(super) fn shape(&self, value: c::Value) -> Option<String> {
        let c::Type::List { element, order } = self.model[value.ty.0] else {
            return None;
        };
        let shape = match (order, self.shape(element)) {
            (c::ListOrder::Set, shape) => {
                let element = shape.unwrap_or_else(|| wire::type_shape(&self.value(element)));
                wire::wrap_shape("Set", &element)
            }
            (_, Some(element)) => wire::wrap_shape("List", &element),
            (_, None) => return None,
        };
        Some(match value.presence {
            c::Presence::Present => shape,
            c::Presence::MaybeMissing => wire::wrap_shape("Nullable", &shape),
        })
    }

    pub(super) fn view_row(&self, id: c::DeclarationId) -> Option<&str> {
        self.view_rows.get(&id).map(String::as_str)
    }

    pub(super) fn is_set(&self, value: c::Value) -> bool {
        matches!(
            self.model[value.ty.0],
            c::Type::List {
                order: c::ListOrder::Set,
                ..
            }
        )
    }

    pub(super) fn result(&self, shape: &c::ResultShape) -> String {
        match shape {
            c::ResultShape::Predicate => "bool".into(),
            c::ResultShape::Row { count, fields } => counted(*count, self.row(fields)),
        }
    }

    pub(super) fn kinds(&self, out: &mut String) {
        for (name, origins) in &self.identities {
            let _ = writeln!(
                out,
                "wire.set_named_kind::<{name}>(&{origins:?}).map_err(|_| Fault::execution(\"wire kind\"))?;"
            );
        }
    }

    pub(super) fn render(&self, app: &App<'_>, out: &mut String) {
        for (name, origins) in &self.identities {
            let origins = origins
                .iter()
                .map(|name| format!("{name:?}"))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "::engine::wire_identity!(pub {name}, {origins});
                impl {name} {{ #[allow(dead_code)] pub(crate) fn from_ref(id: Ref) -> Self {{ Self(id) }} }}");
        }
        for row in &self.rows {
            wire::stored_row(
                out,
                &row.name,
                "Clone, Debug, PartialEq, Eq, Hash",
                &row.fields,
            );
        }
        let mut checked = std::collections::HashSet::new();
        for instance in &app.instances {
            for name in &instance.schema.value_types {
                if !checked.insert((&instance.schema.concept, name)) {
                    continue;
                }
                let actual = format!("{}::values::{}", instance.module, identifier(name));
                let expected = app.value_type(name);
                let _ = writeln!(
                    out,
                    "#[doc = {:?}]\nconst _: fn({actual}) -> {expected} = |value| value;",
                    format!("{actual} must be the app's {name} type ({expected}).")
                );
                let _ = writeln!(
                    out,
                    "const _: fn() = || {{ fn value<T: Clone + Eq + ::std::hash::Hash + ::std::fmt::Debug + Wire>() {{}} value::<{actual}>(); }};"
                );
            }
        }
        for order in &app.program.ordering {
            let ty = self.value(c::Value {
                ty: order.ty,
                presence: c::Presence::Present,
            });
            let _ = writeln!(
                out,
                "const _: fn() = || {{ fn ordered<T: Ord>() {{}} ordered::<{ty}>(); }};"
            );
        }
    }
}

pub(super) fn counted(count: c::RowCount, ty: &str) -> String {
    match count {
        c::RowCount::One => ty.into(),
        c::RowCount::Optional => format!("Option<{ty}>"),
        c::RowCount::Many => format!("Vec<{ty}>"),
    }
}

pub(super) fn computation_needs_wire(program: &c::Composition, signature: &c::Signature) -> bool {
    fn holds(program: &c::Composition, value: c::Value) -> bool {
        match &program.types[value.ty.0] {
            c::Type::Identity(_) => true,
            c::Type::List { element, .. } => holds(program, *element),
            c::Type::Row { fields, .. } => fields.iter().any(|field| holds(program, field.value)),
            _ => false,
        }
    }
    signature
        .inputs
        .iter()
        .any(|field| holds(program, field.value))
        || matches!(&signature.result, c::ResultShape::Row { fields, .. } if fields.iter().any(|field| holds(program, field.value)))
}

impl App<'_> {
    pub(super) fn value_type(&self, name: &str) -> String {
        self.instances
            .iter()
            .find(|i| i.schema.value_types.iter().any(|ty| ty == name))
            .map_or_else(
                || identifier(name),
                |i| format!("{}::values::{}", i.module, identifier(name)),
            )
    }

    pub(super) fn classification(
        &self,
        concept: &str,
        name: &str,
    ) -> (String, &[(String, String)]) {
        let i = self.instances.iter().find(|i| i.schema.concept == concept);
        if let Some(i) = i
            && let Some(kind) = i
                .interface
                .kinds
                .iter()
                .find(|kind| kind.ssf.as_str() == name)
        {
            return (format!("{}::{}", i.module, kind.rust), &kind.variants);
        }
        (identifier(name), &[])
    }
}

impl Instance<'_> {
    pub(super) fn set(&self, name: &str) -> Option<(usize, &schema::Set, &str)> {
        let (index, set) = self
            .schema
            .sets
            .iter()
            .enumerate()
            .find(|(_, set)| set.name == name)?;
        Some((
            index,
            set,
            self.interface.sets[index].as_deref().unwrap_or_default(),
        ))
    }

    pub(super) fn part(&self, part: &schema::Part) -> String {
        use concept::written::Count;
        let ty = match &part.ty {
            schema::Type::Member { set } | schema::Type::SubsetMember { set, .. } => {
                self.set(set).map_or_else(
                    || identifier(set),
                    |(index, _, _)| {
                        format!("{}::{}", self.module, self.interface.identities[index])
                    },
                )
            }
            schema::Type::Value(name) => format!("{}::values::{}", self.module, identifier(name)),
            schema::Type::Classification(name) => {
                let ty = self
                    .interface
                    .kinds
                    .iter()
                    .find(|kind| kind.ssf.as_str() == name)
                    .map_or_else(|| identifier(name), |kind| kind.rust.clone());
                format!("{}::{ty}", self.module)
            }
            schema::Type::Collection { .. } => "()".into(),
        };
        match part.count {
            Count::One => ty,
            Count::Optional => format!("Option<{ty}>"),
            Count::Set | Count::Seq => format!("Vec<{ty}>"),
        }
    }

    pub(super) fn raw_result(
        &self,
        names: &crate::signatures::CallNames,
        outputs: &[schema::Part],
    ) -> String {
        match outputs {
            [] => "()".into(),
            [part] => self.part(part),
            _ => format!("{}::{}", self.module, names.result),
        }
    }
}
