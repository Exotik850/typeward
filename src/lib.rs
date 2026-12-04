#![allow(clippy::missing_errors_doc)]

#![doc = include_str!("../README.md")]
//! # Module Overview
//!
//! - [`collections`] — Repetition/collection combinators like [`collections::Many0`] and [`collections::Repeat`]
//! - [`combinators`] — Parser combinators like [`combinators::Delimited`]
//! - [`error`] — Parse error types and [`error::ParseResult`]
//! - [`input`] — Input abstraction trait ([`input::Input`])
//! - [`literals`] — Parsers for literal tokens like [`literals::AChar`]
//! - [`parse`] — The [`parse::Parse`] trait and related types
//! - [`primitives`] — [`parse::Parse`] implementations for built-in types and commonly used types
//! - [`token`] — Token trait ([`token::Token`])

extern crate self as typeward;

#[cfg(feature = "macros")]
pub use typeward_macros::Parse;

/// Implementation details used by exported macros.
#[cfg(feature = "serde")]
#[doc(hidden)]
pub mod __private {
    pub use serde::{Deserialize, Serialize};
}

macro_rules! for_all_tuples {
    ($exp:tt) => {
        $exp!(A, B);
        $exp!(A, B, C);
        $exp!(A, B, C, D);
        $exp!(A, B, C, D, E);
        $exp!(A, B, C, D, E, F);
        $exp!(A, B, C, D, E, F, G);
        $exp!(A, B, C, D, E, F, G, H);
        $exp!(A, B, C, D, E, F, G, H, I);
        $exp!(A, B, C, D, E, F, G, H, I, J);
        $exp!(A, B, C, D, E, F, G, H, I, J, K);
    };
}

pub mod collections;
pub mod combinators;
pub mod error;
pub mod input;
pub mod literals;
pub mod parse;
pub mod primitives;
pub mod token;

// ============================================================================
// Prelude
// ============================================================================

/// Commonly used items for building parsers.
///
/// Import this module with `use typeward::prelude::*;` to get access
/// to the core traits, types, and functions.
pub mod prelude {
    pub use crate::collections::*;
    pub use crate::combinators::*;
    pub use crate::error::{ParseError, ParseResult, SourceSpan};
    pub use crate::input::{
        BorrowInput, FromInputStr, Input, ReadInput, ReadInputBuf, ReadInputStream,
        ReadInputStreamInput,
    };
    pub use crate::literals::*;
    pub use crate::parse::{
        Parse, ParseExt, ParseOffsetContext, ParseOffsetInput, Unpack, Unpackable, parse_complete,
        parse_complete_input, parse_complete_input_spanned, parse_complete_spanned,
    };
    pub use crate::primitives::prelude::*;
    pub use crate::token::Token;
    pub use crate::{and, and_is, new_and, or, or_match};

    #[allow(deprecated)]
    pub use crate::unpack_and;

    #[cfg(feature = "macros")]
    pub use typeward_macros::Parse;
}
