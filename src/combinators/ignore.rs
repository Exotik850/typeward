use std::marker::PhantomData;

use crate::{
    combinators::Delimited,
    error::ParseResult,
    parse::Parse,
    prelude::{And, WhitespaceStr},
};

/// A wrapper parser that ignores the output of `T`.
///
/// This is useful for parsing things like delimiters or keywords that don't need to be retained in the output.
pub type Ignore<T> = PhantomData<T>;

/// Type alias for `Ignore<T>`, indicating that the output of `T` is intentionally discarded.
pub type Forget<T> = Ignore<T>;
/// A parser that matches `A` followed by `B`, but only retains the output of `B`.  
pub type Preceded<P, T> = And<Ignore<P>, T>;
/// A parser that matches `A` followed by `B`, but only retains the output of `A`.
pub type Terminated<T, S> = And<T, Ignore<S>>;
/// A parser that matches `A` followed by `B` followed by `C`, but only retains the output of `B`.
pub type Between<S, T, E> = Delimited<Ignore<S>, Ignore<E>, T>;
/// A parser that matches `T` surrounded by optional whitespace, retaining only the output of `T`.
pub type Trim<T> = Between<Option<WhitespaceStr<'static>>, T, Option<WhitespaceStr<'static>>>;

impl<T> Trim<T> {
    /// Returns the retained inner value.
    pub fn value(&self) -> &T {
        self.inner()
    }
}

impl<'a, I, T> Parse<'a, I> for PhantomData<T>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let (_, input) = T::parse_with_context(input, context)?;
        Ok((PhantomData, input))
    }
}

/// A parser that repeatedly matches `T` and ignores all outputs
///
/// Fails if `T` fails with a fatal error, but otherwise succeeds even if `T` never matches at all.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(serialize = "", deserialize = "")))]
pub struct IgnoreMany<T>(PhantomData<T>);

impl<T> IgnoreMany<T> {
    /// Creates an empty repeated-ignore wrapper.
    #[must_use]
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<'a, I, T> Parse<'a, I> for IgnoreMany<T>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        mut input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        for res in super::iter::iter::<I, T>(input, context, "IgnoreMany") {
            let (_, next_input) = match res {
                Ok((item, next_input)) => (item, next_input),
                Err(err) if err.is_fatal() => return Err(err),
                Err(_) => break,
            };
            input = next_input;
        }
        Ok((Self::new(), input))
    }
}

impl<T> crate::parse::Unpackable for IgnoreMany<T> {}

impl<T> crate::parse::Unpack<()> for IgnoreMany<T> {
    #[inline]
    fn unpack(self) {}
}

/// A parser that repeatedly matches `T` and ignores all outputs, but requires at least one match
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(serialize = "", deserialize = "")))]
pub struct IgnoreMany1<T>(PhantomData<T>);

impl<T> IgnoreMany1<T> {
    /// Creates a repeated-ignore wrapper that requires one match.
    #[must_use]
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<'a, I, T> Parse<'a, I> for IgnoreMany1<T>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let (_, mut rest) = T::parse_with_context(input, context)?;
        crate::collections::ensure_progress(input, rest, "IgnoreMany1")?;
        for res in super::iter::iter::<I, T>(rest, context, "IgnoreMany1") {
            let ((), next_input) = match res {
                Ok((_, next_input)) => ((), next_input),
                Err(err) if err.is_fatal() => return Err(err),
                Err(_) => break,
            };
            rest = next_input;
        }
        Ok((Self::new(), rest))
    }
}

impl<T> crate::parse::Unpackable for IgnoreMany1<T> {}

impl<T> crate::parse::Unpack<()> for IgnoreMany1<T> {
    #[inline]
    fn unpack(self) {}
}

/// Counts successful matches of `T` without retaining their values.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(serialize = "", deserialize = "")))]
pub struct Count<T> {
    /// Number of successful matches.
    pub count: usize,
    #[cfg_attr(feature = "serde", serde(skip))]
    _marker: PhantomData<T>,
}

impl<T> Count<T> {
    /// Creates a count value.
    #[must_use]
    pub fn new(count: usize) -> Self {
        Self {
            count,
            _marker: PhantomData,
        }
    }
}

impl<'a, I, T> Parse<'a, I> for Count<T>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let mut count = 0;
        let mut rest = input;
        for res in super::iter::iter::<I, T>(input, context, "Count") {
            match res {
                Ok((_, next_input)) => {
                    count += 1;
                    rest = next_input;
                }
                Err(err) if err.is_fatal() => return Err(err),
                Err(_) => break,
            }
        }
        Ok((Self::new(count), rest))
    }
}

impl<T> crate::parse::Unpackable for Count<T> {}

impl<T> crate::parse::Unpack<usize> for Count<T> {
    #[inline]
    fn unpack(self) -> usize {
        self.count
    }
}

#[cfg(test)]
mod tests {
    use std::marker::PhantomData;

    use crate::prelude::*;

    #[test]
    fn test_ignore() {
        let input = "abc";
        let result = Ignore::<Alpha>::parse(input).unwrap();
        assert_eq!(result.0, PhantomData);
        assert_eq!(result.1, "");
    }

    #[test]
    fn test_ignore_many() {
        let input = "aaab";
        let result = IgnoreMany::<aChar>::parse(input).unwrap();
        assert_eq!(result.0, IgnoreMany::new());
        assert_eq!(result.1, "b");
    }

    #[test]
    fn test_ignore_many1() {
        let input = "aaab";
        let result = IgnoreMany1::<aChar>::parse(input).unwrap();
        assert_eq!(result.0, IgnoreMany1::new());
        assert_eq!(result.1, "b");

        let input = "b";
        let result = IgnoreMany1::<aChar>::parse(input);
        assert!(result.is_err());
    }

    #[test]
    fn ignore_many1_rejects_non_consuming_parser() {
        let result = IgnoreMany1::<()>::parse("abc");
        assert!(result.is_err());
    }

    #[test]
    fn ignore_many1_propagates_fatal_errors() {
        let bytes: &[u8] = &[0xFF];
        let err = IgnoreMany1::<char>::parse(bytes).unwrap_err();
        assert!(err.is_fatal());
    }

    #[test]
    fn count_rejects_non_consuming_parser() {
        let result = Count::<()>::parse("abc");
        assert!(result.is_err());
    }

    #[test]
    fn count_propagates_fatal_errors() {
        let bytes: &[u8] = &[0xFF];
        let err = Count::<char>::parse(bytes).unwrap_err();
        assert!(err.is_fatal());
    }

    #[test]
    fn test_trim() {
        let input = "  abc  ";
        let result = Trim::<Alpha>::parse(input).unwrap();
        assert_eq!(result.0.value(), &"abc");
        assert_eq!(result.1, "");
    }

    #[test]
    fn test_trim_unpack_ignores_whitespace() {
        let (trimmed, rest) = Trim::<Alpha>::parse("  abc  ").unwrap();
        let value = trimmed.unpack();
        assert_eq!(value, "abc");
        assert_eq!(rest, "");
    }

    #[test]
    fn test_ignore_many_unpacks_to_unit() {
        let (ignored, rest) = IgnoreMany::<aChar>::parse("aaab").unwrap();
        let value: () = ignored.unpack();
        assert_eq!(value, ());
        assert_eq!(rest, "b");
    }

    #[test]
    fn test_ignore_many1_unpacks_to_unit() {
        let (ignored, rest) = IgnoreMany1::<aChar>::parse("aaab").unwrap();
        let value: () = ignored.unpack();
        assert_eq!(value, ());
        assert_eq!(rest, "b");
    }

    #[test]
    fn test_count_unpacks_to_usize() {
        let (count, rest) = Count::<aChar>::parse("aaab").unwrap();
        let value: usize = count.unpack();
        assert_eq!(value, 3);
        assert_eq!(rest, "b");
    }
}
