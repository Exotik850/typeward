//! Parsing utilities and traits.

mod complete;
mod core;
mod offset;
mod unpack;

pub use complete::{
    parse_complete, parse_complete_input, parse_complete_input_spanned, parse_complete_spanned,
};
pub use core::{Nested, Parse, ParseExt};
pub use offset::{
    ParseOffsetAnchor, ParseOffsetContext, ParseOffsetInput, with_parse_recursion_guard,
};
pub use unpack::{Unpack, Unpackable};

pub(crate) use offset::{
    current_parse_offset, with_parse_offset_scope, with_parse_offset_scope_if_missing,
};
