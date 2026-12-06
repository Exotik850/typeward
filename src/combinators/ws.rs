use crate::{
    error::ParseResult,
    parse::{Parse, ParseOffsetInput},
};

/// A wrapper parser that trims leading whitespace before parsing `T`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Ws<T>(pub T);

impl<T> Ws<T> {
    /// Returns the wrapped value and consumes the whitespace wrapper.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.0
    }

    /// Returns the wrapped value.
    #[must_use]
    pub fn inner(&self) -> &T {
        &self.0
    }

    /// Creates a whitespace wrapper.
    pub fn new(value: T) -> Self {
        Self(value)
    }
}

impl<T> std::ops::Deref for Ws<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: PartialEq<T>> PartialEq<T> for Ws<T> {
    fn eq(&self, other: &T) -> bool {
        &self.0 == other
    }
}

/// A wrapper parser that trims whitespace on both sides of `T`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Spaced<T>(pub T);

impl<T> Spaced<T> {
    /// Creates a spaced wrapper.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// Returns the wrapped value and consumes the wrapper.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.0
    }

    /// Returns the wrapped value.
    #[must_use]
    pub fn inner(&self) -> &T {
        &self.0
    }
}

impl<T> std::ops::Deref for Spaced<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: PartialEq<T>> PartialEq<T> for Spaced<T> {
    fn eq(&self, other: &T) -> bool {
        &self.0 == other
    }
}

pub type PaddedWs<T> = Spaced<T>;

impl<T, U> crate::parse::Unpack<U> for Ws<T>
where
    T: crate::parse::Unpack<U>,
{
    #[inline]
    fn unpack(self) -> U {
        crate::parse::Unpack::unpack(self.into_inner())
    }
}

impl<T, U> crate::parse::Unpack<U> for Spaced<T>
where
    T: crate::parse::Unpack<U>,
{
    #[inline]
    fn unpack(self) -> U {
        crate::parse::Unpack::unpack(self.into_inner())
    }
}

impl<'a, I, T> Parse<'a, I> for Ws<T>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let (value, rest) = T::parse_with_context(input.try_trim_start()?, context)?;
        Ok((Self(value), rest))
    }
}

impl<'a, I, T> Parse<'a, I> for Spaced<T>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let (value, rest) = T::parse_with_context(input.try_trim_start()?, context)?;
        Ok((Self(value), rest.try_trim_start()?))
    }
}

pub trait WsExt: Sized {
    /// Parser output wrapped with leading-whitespace handling.
    type Whitespaced;

    /// Parses `Self` after trimming leading whitespace.
    fn parse_ws<'a, I>(input: I) -> ParseResult<(Self::Whitespaced, I)>
    where
        I: ParseOffsetInput<'a>,
        Self::Whitespaced: Parse<'a, I>,
    {
        Self::Whitespaced::parse(input)
    }
}

impl<T> WsExt for T {
    type Whitespaced = Ws<T>;
}

/// Extension trait for parsing a value with surrounding whitespace.
pub trait SpacedExt: Sized {
    /// Parser output wrapped with leading and trailing whitespace handling.
    type Spaced;

    /// Parses `Self` after trimming leading and trailing whitespace.
    fn parse_spaced<'a, I>(input: I) -> ParseResult<(Self::Spaced, I)>
    where
        I: ParseOffsetInput<'a>,
        Self::Spaced: Parse<'a, I>,
    {
        Self::Spaced::parse(input)
    }
}

impl<T> SpacedExt for T {
    type Spaced = Spaced<T>;
}

#[cfg(test)]
mod tests {
    use crate::{
        combinators::ws::{Spaced, SpacedExt, Ws},
        parse::Parse,
    };

    #[test]
    fn ws_consumes_leading_whitespace() {
        let (parsed, rest) = Ws::<i64>::parse("   42 tail").unwrap();
        assert_eq!(parsed.into_inner(), 42);
        assert_eq!(rest, " tail");
    }

    #[test]
    fn spaced_trims_both_sides() {
        let (parsed, rest) = Spaced::<i64>::parse("   42   tail").unwrap();
        assert_eq!(parsed.into_inner(), 42);
        assert_eq!(rest, "tail");
    }

    #[test]
    fn spaced_extension_trait_is_available() {
        let (parsed, rest) = i64::parse_spaced(" 7 ").unwrap();
        assert_eq!(parsed, 7);
        assert_eq!(rest, "");
    }
}
