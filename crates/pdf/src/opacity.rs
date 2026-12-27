use std::collections::BTreeMap;

use pdf_writer::{Name, Ref};

use crate::objects::ObjectWriter;

/// Graphics states for each alpha value in the file, shared by all pages.
#[derive(Default)]
pub(crate) struct OpacityStates {
    ids: BTreeMap<u8, Ref>,
}

impl OpacityStates {
    pub(crate) fn id_for(&mut self, alpha: u8, next: &mut Ref) -> Ref {
        *self.ids.entry(alpha).or_insert_with(|| next.bump())
    }

    pub(crate) fn write(&self, pdf: &mut ObjectWriter) {
        for (&alpha, &id) in &self.ids {
            pdf.object()
                .ext_graphics(id)
                .non_stroking_alpha(f32::from(alpha) / 255.0)
                .stroking_alpha(f32::from(alpha) / 255.0);
        }
    }
}

pub(crate) fn with_name<T>(alpha: u8, use_name: impl FnOnce(Name) -> T) -> T {
    use_name(Name(format!("Alpha{alpha}").as_bytes()))
}
