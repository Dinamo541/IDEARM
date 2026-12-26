//! How DOS sources are recognized (ADR-019): the syntax TASM, in its MASM mode, and MASM both accept.
//! What only one of them has is declared by its provider.

use idearm_domain::model::SourceMark::{self, Leading, Named};

/// A source that only uses these is built by either assembler. `SEGMENT` counts after the name of the
/// segment, as both write it; NASM puts it first.
pub(crate) const MASM_FAMILY: &[SourceMark] = &[
    Leading(".MODEL"),
    Leading(".STACK"),
    Leading(".DATA"),
    Leading(".CODE"),
    Leading("ASSUME"),
    Leading("DOSSEG"),
    Leading("EXTRN"),
    Named("SEGMENT"),
    Named("ENDS"),
    Named("PROC"),
    Named("ENDP"),
];
