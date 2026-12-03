//! Token types and utilities for parsing.

use crate::{
    error::ParseError,
    parse::{Parse, ParseOffsetContext, ParseOffsetInput, current_parse_offset},
};

/// A trait for types that represent a specific token string value.
///
/// This is the foundational trait for defining tokens in the type system.
/// Each token type has a constant string value that it matches against input.
pub trait Token: Default {
    /// The literal string value this token represents.
    const VALUE: &'static str;
}

/// Defines a single literal token type with a specific string value.
///
/// Examples:
/// ```rs
/// lit_token!(Bang, "!");
///
/// lit_token!(
///     /// The `&` ampersand token.
///     Amp, "&"
/// );
/// ```
#[cfg(not(feature = "serde"))]
#[macro_export]
macro_rules! lit_token {
    (
      $(#[$attr:meta])*
      $name:ident, $value:literal
    ) => {
        #[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        $(#[$attr])*
        pub struct $name;
        impl $crate::token::Token for $name {
            const VALUE: &'static str = $value;
        }
    };
}

#[cfg(feature = "serde")]
#[macro_export]
macro_rules! lit_token {
    (
      $(#[$attr:meta])*
      $name:ident, $value:literal
    ) => {
        #[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[derive($crate::__private::Serialize, $crate::__private::Deserialize)]
        $(#[$attr])*
        pub struct $name;
        impl $crate::token::Token for $name {
            const VALUE: &'static str = $value;
        }
    };
}

/// Defines many tokens at once using a concise syntax.
///
/// Example:
/// ```rs
/// define_tokens! {
///   /// The `!` exclamation token.
///   Bang, "!";
///   /// The `&` ampersand token.
///   Amp, "&";
/// }
/// ```
#[macro_export]
macro_rules! define_tokens {
    (
      $(#[$attr:meta])*
      $name:ident, $value:literal;
      $($rest:tt)*
    ) => {
        $crate::lit_token!($(#[$attr])* $name, $value);
        $crate::define_tokens!($($rest)*);
    };
    () => {};
}

// Blanket implementation for types that implement Token + Default
impl<'a, I, T> Parse<'a, I> for T
where
    I: ParseOffsetInput<'a>,
    T: Token + Copy,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut ParseOffsetContext,
    ) -> Result<(Self, I), ParseError> {
        if let Some(remaining) = input.strip_prefix(Self::VALUE)? {
            Ok((Self::default(), remaining))
        } else {
            let found = input.display();
            Err(ParseError::unexpected_token(Self::VALUE, found.as_ref())
                .with_span(current_parse_offset(context, input)))
        }
    }
}

// Explicit implementation for char (avoids conflict with blanket impl
// since char does not implement Token)
impl<'a, I> Parse<'a, I> for char
where
    I: ParseOffsetInput<'a>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut ParseOffsetContext,
    ) -> Result<(Self, I), ParseError> {
        match input.take_char()? {
            Some((c, rest)) => Ok((c, rest)),
            None => Err(ParseError::UnexpectedEOF.with_span(current_parse_offset(context, input))),
        }
    }
}

#[cfg(feature = "arrays")]
impl<'a, I, T, const N: usize> Parse<'a, I> for [T; N]
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        mut input: I,
        context: &mut ParseOffsetContext,
    ) -> crate::error::ParseResult<(Self, I)> {
        let arr = array_util::try_from_fn(|_| {
            let (value, rest) = T::parse_with_context(input, context)?;
            input = rest;
            Ok::<T, ParseError>(value)
        })?;
        Ok((arr, input))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lit_token!(TestKw, "test");

    #[test]
    fn test_parse_token_success() {
        let input = "test rest";
        let (_token, remaining) = TestKw::parse(input).unwrap();
        assert_eq!(remaining, " rest");
    }

    #[test]
    fn test_parse_token_failure() {
        let input = "foo bar";
        let result = TestKw::parse(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_char_parse_token() {
        let input = "abc";
        let (c, remaining) = char::parse(input).unwrap();
        assert_eq!(c, 'a');
        assert_eq!(remaining, "bc");
    }

    #[test]
    fn test_char_parse_token_empty() {
        let input = "";
        let result = char::parse(input);
        let err = result.unwrap_err();
        assert_eq!(err.root_cause(), &ParseError::UnexpectedEOF);
        assert_eq!(err.span(), Some(crate::error::SourceSpan::point(0)));
    }

    #[test]
    #[cfg(feature = "arrays")]
    fn test_array_parse() {
        lit_token!(NToken, "n");

        let input = "nn!";
        let (_tokens, remaining) = <[NToken; 2]>::parse(input).unwrap();
        assert_eq!(remaining, "!");
    }
}
