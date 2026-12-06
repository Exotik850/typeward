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
/// Unlike iterator-style inputs, an `Input` is a cheap, copyable cursor: it
/// must be `Copy`, so any shared state (buffers, readers, cursors) should live
/// behind references or interior mutability.
///
/// Implementing this trait for a custom source requires only four methods:
///
/// - [`Input::input_len`]
/// - [`Input::display`]
/// - [`Input::take_char`]
/// - [`Input::slice_to`]
///
/// Everything else has a working default. Override [`Input::position`] if you
/// want accurate spans and offsets, and override any other method when you can
/// provide a faster or more precise implementation.
///
/// # Borrowed vs streaming inputs
///
/// Borrowed inputs (`&str`, `&[u8]`, [`ReadInput`]) can return text borrowed
/// directly from the source and therefore also implement [`BorrowInput`].
///
/// Streaming inputs ([`ReadInputStream`]) may need to reuse their internal
/// buffer, so their text results are always owned. They also expose fallible
/// variants such as [`Input::try_trim_start`] because reads can fail; the
/// infallible [`Input::trim_start`] keeps the input unchanged if that happens.
///
/// # Example
///
/// ```
/// use std::borrow::Cow;
/// use typeward::error::ParseResult;
/// use typeward::input::Input;
///
/// #[derive(Clone, Copy)]
/// struct MyInput<'a>(&'a str);
///
/// impl<'a> Input<'a> for MyInput<'a> {
///     fn input_len(self) -> usize {
///         self.0.len()
///     }
///
///     fn display(self) -> Cow<'a, str> {
///         self.0.into()
///     }
///
///     fn take_char(self) -> ParseResult<Option<(char, Self)>> {
///         let mut chars = self.0.chars();
///         Ok(chars.next().map(|ch| (ch, Self(chars.as_str()))))
///     }
///
///     fn slice_to(self, end: Self) -> ParseResult<Self> {
///         let consumed = self.0.len() - end.0.len();
///         Ok(Self(&self.0[..consumed]))
///     }
/// }
///
/// let (value, rest): (String, _) =
///     typeward::parse::Parse::parse(MyInput("hello world")).unwrap();
/// assert_eq!(value, "hello");
/// assert_eq!(rest.0, " world");
/// ```
pub trait Input<'a>: Copy + Sized {
    /// Returns the number of remaining units in the input.
    ///
    /// Borrowed inputs usually report an exact byte length. Streaming inputs
    /// cannot know it before reaching the end, so they report a lower bound and
    /// [`Self::remaining_len`] returns `None` instead. Prefer
    /// [`Self::remaining_len`] when an exact length or `None` is required.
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

    /// Returns the remaining input as a debug-friendly string.
    fn display(self) -> Cow<'a, str>;

    /// Takes the first character and returns it with the remaining input.
    ///
    /// Returns `Ok(None)` at the end of input. Streaming inputs may buffer more
    /// data to decode a multi-byte character.
    fn take_char(self) -> ParseResult<Option<(char, Self)>>;

    /// Trims leading whitespace and returns the remaining input.
    ///
    /// On streaming inputs a read failure leaves the input unchanged; use
    /// [`Self::try_trim_start`] when the failure must be reported.
    #[must_use]
    fn trim_start(self) -> Self {
        self.try_trim_start().unwrap_or(self)
    }

    /// Fallible variant of [`Self::trim_start`].
    ///
    /// Stream-backed inputs override this so read and decoding failures are not
    /// silently treated as "no whitespace".
    fn try_trim_start(self) -> ParseResult<Self> {
        let (_, rest) = self.take_while(|c: char| c.is_whitespace())?;
        Ok(rest)
    }

    /// Returns true when no input remains.
    ///
    /// On streaming inputs a read failure is treated as "input remains"; use
    /// [`Self::try_is_empty`] when the failure must be reported.
    fn is_empty(self) -> bool {
        self.try_is_empty().unwrap_or(false)
    }

    /// Fallible variant of [`Self::is_empty`].
    ///
    /// Stream-backed inputs override this so read and decoding failures are not
    /// silently treated as "input remains".
    fn try_is_empty(self) -> ParseResult<bool> {
        Ok(self.take_char()?.is_none())
    }

    /// Attempts to strip a literal prefix and returns remaining input on success.
    fn strip_prefix(self, prefix: &str) -> ParseResult<Option<Self>> {
        let mut rest = self;
        for expected in prefix.chars() {
            match rest.take_char()? {
                Some((found, next)) if found == expected => rest = next,
                Some(_) | None => return Ok(None),
            }
        }
        Ok(Some(rest))
    }

    /// Advances the input by `bytes` and returns the remaining input.
    ///
    /// Implementations should return an error if `bytes` exceeds the remaining
    /// input length or violates input encoding boundaries.
    fn advance(self, bytes: usize) -> ParseResult<Self> {
        let mut rest = self;
        let mut remaining = bytes;

        while remaining > 0 {
            let Some((ch, next)) = rest.take_char()? else {
                return Err(ParseError::fatal(
                    "invalid input bounds while advancing input",
                ));
            };

            let width = ch.len_utf8();
            if width > remaining {
                return Err(ParseError::fatal(
                    "invalid UTF-8 boundary while advancing input",
                ));
            }

            remaining -= width;
            rest = next;
        }

        Ok(rest)
    }

    /// Finds the next occurrence of `needle` and returns input starting at that match.
    fn find(self, needle: &str) -> ParseResult<Option<Self>> {
        let mut rest = self;

        loop {
            if rest.strip_prefix(needle)?.is_some() {
                return Ok(Some(rest));
            }

            match rest.take_char()? {
                Some((_, next)) => rest = next,
                None => return Ok(None),
            }
        }
    }

    /// Returns the input segment from `self` up to (but excluding) `end`.
    ///
    /// Both values must be suffixes of the same original input.
    fn slice_to(self, end: Self) -> ParseResult<Self>;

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
    /// The default implementation inspects the pattern one character at a time.
    /// Override it when you can support multi-character patterns directly.
    ///
    /// Streaming inputs also evaluate the pattern per character, so use a
    /// `char`, character predicate, or single-character string there.
    fn take_while<P>(self, predicate: P) -> ParseResult<(Cow<'a, str>, Self)>
    where
        P: for<'b> Pattern<'b> + Copy,
    {
        // A pattern that matches the empty string must not consume input.
        if predicate.strip_prefix_of("").is_some() {
            return Ok((Cow::Owned(String::new()), self));
        }

        let mut matched = String::new();
        let mut rest = self;

        while let Some((ch, next)) = rest.take_char()? {
            let mut encoded = [0_u8; 4];
            let ch_str = ch.encode_utf8(&mut encoded);
            if predicate.strip_prefix_of(ch_str).is_some() {
                matched.push(ch);
                rest = next;
            } else {
                break;
            }
        }

        Ok((Cow::Owned(matched), rest))
    }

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
    /// The default implementation inspects the pattern one character at a time.
    /// Override it when you can support multi-character patterns directly, or
    /// prefer [`Self::take_till_str`] for literal delimiters.
    fn take_till<P>(self, predicate: P) -> ParseResult<(Cow<'a, str>, Self)>
    where
        P: for<'b> Pattern<'b> + Copy,
    {
        // A pattern that matches the empty string stops before consuming input.
        if predicate.strip_prefix_of("").is_some() {
            return Ok((Cow::Owned(String::new()), self));
        }

        let mut matched = String::new();
        let mut rest = self;

        while let Some((ch, next)) = rest.take_char()? {
            let mut encoded = [0_u8; 4];
            let ch_str = ch.encode_utf8(&mut encoded);
            if predicate.strip_prefix_of(ch_str).is_some() {
                break;
            }

            matched.push(ch);
            rest = next;
        }

        Ok((Cow::Owned(matched), rest))
    }

    /// Consumes a prefix until the literal `needle` matches.
    ///
    /// This is the literal-string counterpart to [`Self::take_till`]. The
    /// default uses [`Self::find`], so it supports multi-character delimiters
    /// even when the input only provides [`Self::take_char`]. Inputs that can
    /// search incrementally should override it so they do not have to buffer
    /// the entire remaining source.
    fn take_till_str(self, needle: &str) -> ParseResult<(Cow<'a, str>, Self)> {
        if needle.is_empty() {
            return Ok((Cow::Owned(String::new()), self));
        }

        match self.find(needle)? {
            Some(end) => {
                let (matched, _) = self.slice_to(end)?.take_while(|_: char| true)?;
                Ok((matched, end))
            }
            None => self.take_while(|_: char| true),
        }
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
