mod render;
pub mod values;

include!(concat!(env!("OUT_DIR"), "/formatting.rs"));

use values::{Rendered, Source};

/// Source text and its safe HTML rendering.
pub struct Formatting;

impl Actions for Formatting {
    fn set_source(&self, tx: &mut Tx<'_>, target: Target, source: Source) -> SetSourceOutput {
        let rendered = Rendered(render::html(&source.0));
        tx.targets().set(
            target,
            TargetFields {
                source,
                rendered: rendered.clone(),
            },
        );
        SetSourceOutput { target, rendered }
    }

    fn clear(&self, tx: &mut Tx<'_>, target: Target) -> Target {
        let _ = tx.targets().remove(target);
        target
    }
}

impl Queries for Formatting {
    fn get_rendered(&self, tx: &ReadTx<'_>, target: Target) -> Option<Rendered> {
        Some(tx.targets().get(target)?.rendered().clone())
    }
}
