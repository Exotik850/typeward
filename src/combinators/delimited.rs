use crate::error::ParseResult;
use crate::parse::Parse;

// ============================================================================
// Delimited Parser
// ============================================================================

/// A parser that matches content wrapped between start and end tokens.
///
/// This is a generic combinator that parses a start delimiter, then inner content,
/// then an end delimiter. It's useful for parsing parenthesized expressions,
/// bracketed lists, quoted strings, and similar delimited structures.
///
/// # Type Parameters
/// * `S` - The start delimiter token type
/// * `E` - The end delimiter token type
/// * `I` - The inner content parser type
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Delimited<S, E, I> {
    /// The parsed start delimiter token.
    pub start: S,
    /// The parsed end delimiter token.
    pub end: E,
    /// The parsed inner content.
    pub inner: I,
}

/// Alias for delimited parser where the start and end delimiters are the same type.
pub type Padded<E, I> = Delimited<E, E, I>;

/// A parser that matches content wrapped between start and end tokens without
/// automatic whitespace trimming.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DelimitedExact<S, E, I> {
    /// The parsed start delimiter.
    pub start: S,
    /// The parsed end delimiter.
    pub end: E,
    /// The parsed inner content.
    pub inner: I,
}

/// A whitespace-preserving alias for [`Delimited`].
pub type PaddedExact<E, I> = DelimitedExact<E, E, I>;

impl<S, E, I> DelimitedExact<S, E, I> {
    /// Maps the inner value while retaining both delimiters.
    pub fn map_inner<J>(self, f: impl FnOnce(I) -> J) -> DelimitedExact<S, E, J> {
        DelimitedExact {
            start: self.start,
            end: self.end,
            inner: f(self.inner),
        }
    }

    /// Returns the inner value and consumes the wrapper.
    pub fn into_inner(self) -> I {
        self.inner
    }

    /// Returns a reference to the inner value.
    pub fn inner(&self) -> &I {
        &self.inner
    }

    /// Returns a mutable reference to the inner value.
    pub fn inner_mut(&mut self) -> &mut I {
        &mut self.inner
    }
}

impl<S, E, I> Delimited<S, E, I> {
    /// Maps the inner content of the delimited parser.
    pub fn map_inner<J>(self, f: impl FnOnce(I) -> J) -> Delimited<S, E, J> {
        Delimited {
            start: self.start,
            end: self.end,
            inner: f(self.inner),
        }
    }

    /// Returns the inner value and consumes the wrapper.
    pub fn into_inner(self) -> I {
        self.inner
    }

    /// Returns a reference to the inner value.
    pub fn inner(&self) -> &I {
        &self.inner
    }

    /// Returns a mutable reference to the inner value.
    pub fn inner_mut(&mut self) -> &mut I {
        &mut self.inner
    }
}

impl<S, E, I, U> crate::parse::Unpack<U> for Delimited<S, E, I>
where
    I: crate::parse::Unpack<U>,
{
    #[inline]
    fn unpack(self) -> U {
        crate::parse::Unpack::unpack(self.into_inner())
    }
}

impl<S, E, I, U> crate::parse::Unpack<U> for DelimitedExact<S, E, I>
where
    I: crate::parse::Unpack<U>,
{
    #[inline]
    fn unpack(self) -> U {
        crate::parse::Unpack::unpack(self.into_inner())
    }
}

impl<'a, In, S, E, I> Parse<'a, In> for Delimited<S, E, I>
where
    In: crate::input::Input<'a>,
    S: Parse<'a, In>,
    E: Parse<'a, In>,
    I: Parse<'a, In>,
{
    #[inline]
    fn parse_with_context(
        input: In,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, In)> {
        let (start, remaining) = S::parse_with_context(input.try_trim_start()?, context)?;
        let remaining = remaining.try_trim_start()?;
        let (inner, remaining) = I::parse_with_context(remaining, context)?;
        let remaining = remaining.try_trim_start()?;
        let (end, remaining) = E::parse_with_context(remaining, context)?;

        Ok((Delimited { start, end, inner }, remaining))
    }
}

impl<'a, In, S, E, I> Parse<'a, In> for DelimitedExact<S, E, I>
where
    In: crate::parse::ParseOffsetInput<'a>,
    S: Parse<'a, In>,
    E: Parse<'a, In>,
    I: Parse<'a, In>,
{
    #[inline]
    fn parse_with_context(
        input: In,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, In)> {
        let (start, remaining) = S::parse_with_context(input, context)?;
        let (inner, remaining) = I::parse_with_context(remaining, context)?;
        let (end, remaining) = E::parse_with_context(remaining, context)?;
        Ok((DelimitedExact { start, end, inner }, remaining))
    }
}

#[cfg(test)]
mod tests {
    use crate::literals::*;
    use crate::primitives::prelude::AlphaString;

    use super::*;

    #[test]
    fn test_delimited_parentheses() {
        let input = "(42)";
        let (result, rest) = Delimited::<LParen, RParen, i64>::parse(input).unwrap();
        assert_eq!(result.inner, 42);
        assert_eq!(rest, "");
    }

    #[test]
    fn test_delimited_with_trailing() {
        let input = "(42) rest";
        let (result, rest) = Delimited::<LParen, RParen, i64>::parse(input).unwrap();
        assert_eq!(result.inner, 42);
        assert_eq!(rest, " rest");
    }

    #[test]
    fn test_delimited_brackets() {
        let input = "[hello]";
        let (result, rest) = Delimited::<LBracket, RBracket, AlphaString>::parse(input).unwrap();
        assert_eq!(result.inner, "hello");
        assert_eq!(rest, "");
    }

    #[test]
    fn test_delimited_nested() {
        let input = "((42))";
        let (outer, rest) =
            Delimited::<LParen, RParen, Delimited<LParen, RParen, i64>>::parse(input).unwrap();
        assert_eq!(outer.inner.inner, 42);
        assert_eq!(rest, "");
    }

    #[test]
    fn test_delimited_missing_start() {
        let input = "42)";
        let result = Delimited::<LParen, RParen, i64>::parse(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_delimited_missing_end() {
        let input = "(42";
        let result = Delimited::<LParen, RParen, i64>::parse(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_delimited_exact_preserves_inner_whitespace() {
        let input = "(  42)";
        let (result, rest) =
            DelimitedExact::<LParen, RParen, crate::primitives::str::TakeTillToken<RParen>>::parse(
                input,
            )
            .unwrap();
        assert_eq!(result.inner, "  42");
        assert_eq!(rest, "");
    }
}
