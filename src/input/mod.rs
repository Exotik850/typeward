//! Input types and traits for parsing.

mod bytes_input;
mod read_input_buf;
mod read_input_stream;
mod shared;
mod str_input;

use std::borrow::Cow;

pub use read_input_buf::{ReadInput, ReadInputBuf};
pub use read_input_stream::{ReadInputStream, ReadInputStreamInput};

use crate::error::{ParseError, ParseResult};
use stable_pattern::Pattern;

/// Abstract parser input that supports consuming textual prefixes.
///
/// This trait is implemented for both borrowed and streaming input forms.
///
/// Implementations may return owned text fragments from `take_while` and
/// `take_till` when borrowed slices are not stable (for example, streaming
/// inputs backed by reusable buffers).
///
/// Built-in implementations exist for common borrowed input forms:
/// - `&str`
/// - `&[u8]` (UTF-8)
/// - [`ReadInput`] for read-backed byte buffers
pub trait Input<'a>: Copy + Sized {
    /// Returns the number of remaining units in the input.
    ///
    /// Streaming inputs may return a sentinel lower bound until their end is
    /// known. Prefer [`Self::remaining_len`] when an exact length or `None` is
    /// required.
    fn input_len(self) -> usize;

    /// Returns a stable absolute position for this input when one is available.
    ///
    /// The value only needs to be comparable with positions returned by other
    /// inputs from the same source. Built-in borrowed inputs use the address of
    /// the underlying bytes; streaming inputs use their absolute offset.
    /// Inputs that cannot expose a stable position may return `None`.
    fn position(self) -> Option<usize> {
        None
    }

    /// Returns the number of remaining bytes when it can be known without
    /// buffering additional input.
    ///
    /// The default mirrors [`Self::input_len`]. Streaming inputs return `None`
    /// until their end is known instead of exposing the sentinel length used by
    /// `input_len`.
    fn remaining_len(self) -> Option<usize> {
        Some(self.input_len())
    }

    /// Trims leading whitespace and returns the remaining input.
    #[must_use]
    fn trim_start(self) -> Self;

    /// Fallible variant of [`Self::trim_start`].
    ///
    /// Stream-backed inputs override this so read and decoding failures are not
    /// silently treated as "no whitespace".
    fn try_trim_start(self) -> ParseResult<Self> {
        Ok(self.trim_start())
    }

    /// Returns true when no input remains.
    fn is_empty(self) -> bool;

    /// Fallible variant of [`Self::is_empty`].
    ///
    /// Stream-backed inputs override this so read and decoding failures are not
    /// silently treated as "input remains".
    fn try_is_empty(self) -> ParseResult<bool> {
        Ok(self.is_empty())
    }

    /// Returns the remaining input as a debug-friendly string.
    fn display(self) -> Cow<'a, str>;

    /// Attempts to strip a literal prefix and returns remaining input on success.
    fn strip_prefix(self, prefix: &str) -> ParseResult<Option<Self>>;

    /// Advances the input by `bytes` and returns the remaining input.
    ///
    /// Implementations should return an error if `bytes` exceeds the remaining
    /// input length or violates input encoding boundaries.
    fn advance(self, bytes: usize) -> ParseResult<Self>;

    /// Finds the next occurrence of `needle` and returns input starting at that match.
    fn find(self, needle: &str) -> ParseResult<Option<Self>>;

    /// Returns the input segment from `self` up to (but excluding) `end`.
    ///
    /// Both values must be suffixes of the same original input.
    fn slice_to(self, end: Self) -> ParseResult<Self>;

    /// Takes the first character and returns it with the remaining input.
    fn take_char(self) -> ParseResult<Option<(char, Self)>>;

    /// Takes exactly one character or reports unexpected end of input.
    fn take_char1(self) -> ParseResult<(char, Self)> {
        match self.take_char()? {
            Some(value) => Ok(value),
            None => Err(ParseError::UnexpectedEOF),
        }
    }

    /// Consumes a maximal prefix matching `predicate`.
    ///
    /// Returns the matched prefix and remaining input. The matched prefix may be
    /// borrowed or owned depending on the input implementation.
    ///
    /// Stream-backed inputs can only inspect the pattern one character at a
    /// time, so prefer a `char`, character closure, or single-character string
    /// when the same parser must work across all input types.
    fn take_while<P>(self, predicate: P) -> ParseResult<(Cow<'a, str>, Self)>
    where
        P: for<'b> Pattern<'b> + Copy;

    /// Consumes a non-empty maximal prefix matching `predicate`.
    fn take_while1<P>(self, predicate: P) -> ParseResult<(Cow<'a, str>, Self)>
    where
        P: for<'b> Pattern<'b> + Copy,
    {
        let (value, rest) = self.take_while(predicate)?;
        if value.is_empty() {
            return Err(ParseError::custom(
                "expected at least one matching character",
            ));
        }
        Ok((value, rest))
    }

    /// Consumes a prefix until `predicate` matches.
    ///
    /// Returns the consumed prefix and remaining input. The consumed prefix may be
    /// borrowed or owned depending on the input implementation.
    ///
    /// Streaming inputs may need to buffer the remaining source for arbitrary
    /// patterns. Prefer [`Self::take_till_str`] when the delimiter is a known
    /// literal so the search can stay incremental.
    fn take_till<P>(self, predicate: P) -> ParseResult<(Cow<'a, str>, Self)>
    where
        P: for<'b> Pattern<'b> + Copy;

    /// Consumes a prefix until the literal `needle` matches.
    ///
    /// This is the literal-string counterpart to [`Self::take_till`]. Inputs
    /// that can search incrementally should override it so they do not have to
    /// buffer the entire remaining source.
    fn take_till_str(self, needle: &str) -> ParseResult<(Cow<'a, str>, Self)> {
        self.take_till(needle)
    }

    /// Consumes a non-empty prefix until `predicate` matches.
    fn take_till1<P>(self, predicate: P) -> ParseResult<(Cow<'a, str>, Self)>
    where
        P: for<'b> Pattern<'b> + Copy,
    {
        let (value, rest) = self.take_till(predicate)?;
        if value.is_empty() {
            return Err(ParseError::custom(
                "expected at least one character before the delimiter",
            ));
        }
        Ok((value, rest))
    }
}

/// Marker trait for inputs whose matched text can be borrowed from the source.
///
/// Parsers that yield borrowed values (for example `&'a str`) should require
/// this trait instead of plain [`Input`].
pub trait BorrowInput<'a>: Input<'a> {
    /// Consumes a maximal prefix matching `predicate` and returns a borrowed match.
    fn take_while_borrowed<P>(self, predicate: P) -> ParseResult<(&'a str, Self)>
    where
        P: for<'b> Pattern<'b> + Copy;

    /// Consumes a prefix until `predicate` matches and returns a borrowed match.
    fn take_till_borrowed<P>(self, predicate: P) -> ParseResult<(&'a str, Self)>
    where
        P: for<'b> Pattern<'b> + Copy;
}

/// Converts a textual fragment produced by an [`Input`] into a parser output type.
///
/// This enables a single parser implementation to support both borrowed outputs
/// on [`BorrowInput`] and owned outputs on streaming-friendly [`Input`] types.
pub trait FromInputStr<'a, I>: AsRef<str> + Sized
where
    I: Input<'a>,
{
    /// Converts a textual fragment into the output type.
    fn from_input_str(value: Cow<'a, str>) -> ParseResult<Self>;
}

impl<'a, I> FromInputStr<'a, I> for String
where
    I: Input<'a>,
{
    fn from_input_str(value: Cow<'a, str>) -> ParseResult<Self> {
        Ok(value.into_owned())
    }
}

impl<'a, I> FromInputStr<'a, I> for Cow<'a, str>
where
    I: Input<'a>,
{
    fn from_input_str(value: Cow<'a, str>) -> ParseResult<Self> {
        Ok(value)
    }
}

impl<'a, I> FromInputStr<'a, I> for &'a str
where
    I: BorrowInput<'a>,
{
    fn from_input_str(value: Cow<'a, str>) -> ParseResult<Self> {
        match value {
            Cow::Borrowed(value) => Ok(value),
            Cow::Owned(_) => Err(ParseError::custom(
                "borrowed output requires borrow-capable input",
            )),
        }
    }
}

#[cfg(test)]
mod tests;
