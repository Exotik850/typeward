use super::{ParseOffsetContext, ParseOffsetInput, with_parse_offset_scope};
use crate::error::{ParseError, ParseResult};
use crate::input::{BorrowInput, Input};
use std::borrow::Cow;

/// A trait for types that can be parsed from an abstract input.
///
/// This is the main trait that structs should implement to become parseable.
/// The lifetime parameter `'a` represents the lifetime of the borrowed input.
///
/// The second generic parameter defaults to `&str`, which keeps string parsing
/// ergonomic while allowing additional input forms such as `&[u8]` and
/// [`crate::input::ReadInput`].
pub trait Parse<'a, I: Input<'a> = &'a str>: Sized {
    /// Parse a value from the input.
    ///
    /// Returns the parsed value and the remaining unconsumed input.
    fn parse(input: I) -> ParseResult<(Self, I)>
    where
        I: ParseOffsetInput<'a>,
    {
        let mut context = ParseOffsetContext::new();
        with_parse_offset_scope(&mut context, input, |context| {
            Self::parse_with_context(input, context)
        })
    }

    /// Parse a value from the input using an explicit offset context.
    fn parse_with_context(input: I, context: &mut ParseOffsetContext) -> ParseResult<(Self, I)>;
}

/// Extension helpers for parsing complete or prefix input.
///
/// This trait is implemented automatically for every [`Parse`] type, so it can
/// be used without writing a manual wrapper for each grammar.
pub trait ParseExt<'a, I: Input<'a> = &'a str>: Parse<'a, I> + Sized {
    /// Parses a value and requires all input to be consumed.
    fn parse_complete(input: I) -> ParseResult<Self>
    where
        I: ParseOffsetInput<'a>,
    {
        super::complete::parse_complete_input(input)
    }

    /// Parses a value and returns the remaining input.
    fn parse_prefix(input: I) -> ParseResult<(Self, I)>
    where
        I: ParseOffsetInput<'a>,
    {
        let mut context = ParseOffsetContext::new();
        with_parse_offset_scope(&mut context, input, |context| {
            Self::parse_with_context(input, context)
        })
    }
}

impl<'a, I, T> ParseExt<'a, I> for T
where
    I: Input<'a>,
    T: Parse<'a, I>,
{
}

impl<'a, I> Parse<'a, I> for ()
where
    I: Input<'a>,
{
    #[inline]
    fn parse_with_context(input: I, _context: &mut ParseOffsetContext) -> ParseResult<(Self, I)> {
        Ok(((), input))
    }
}

impl<'a, I, T> Parse<'a, I> for Option<T>
where
    I: Input<'a>,
    T: Parse<'a, I>,
{
    /// Recovers from recoverable parse failures. Fatal errors (I/O, invalid
    /// UTF-8 in streaming sources, exceeded replay windows, etc.) propagate.
    #[inline]
    fn parse_with_context(input: I, context: &mut ParseOffsetContext) -> ParseResult<(Self, I)> {
        match T::parse_with_context(input, context) {
            Ok((value, remaining)) => Ok((Some(value), remaining)),
            Err(err) if err.is_fatal() => Err(err),
            Err(_) => Ok((None, input)),
        }
    }
}

impl<'a, I, T> Parse<'a, I> for Result<T, ParseError>
where
    I: Input<'a>,
    T: Parse<'a, I>,
{
    /// Captures recoverable parse failures as `Err(_)`. Fatal errors still
    /// propagate as the outer `ParseResult::Err` so that they cannot be
    /// silenced by downstream combinators.
    #[inline]
    fn parse_with_context(input: I, context: &mut ParseOffsetContext) -> ParseResult<(Self, I)> {
        match T::parse_with_context(input, context) {
            Ok((value, remaining)) => Ok((Ok(value), remaining)),
            Err(err) if err.is_fatal() => Err(err),
            Err(err) => Ok((Err(err), input)),
        }
    }
}

/// Generate an impl based on a collection type,
/// and the function to push items into it.
macro_rules! parse_collection {
    ($ty:ty, $push_fn:ident $(; $($bound:path),*)?) => {
        impl<'a, I, T> Parse<'a, I> for $ty
        where
            I: Input<'a>,
            T: Parse<'a, I> $(+ $($bound +)*)?,
        {
            #[inline]
            fn parse_with_context(input: I, context: &mut ParseOffsetContext) -> ParseResult<(Self, I)> {
                let mut items = Self::new();
                let mut input = input;
                loop {
                    match T::parse_with_context(input, context) {
                        Ok((item, remaining)) => {
                            crate::collections::ensure_progress(input, remaining, stringify!($ty))?;
                            items.$push_fn(item);
                            input = remaining;
                        }
                        Err(err) if err.is_fatal() => return Err(err),
                        Err(_) => break,
                    }
                }
                Ok((items, input))
            }
        }
    };
}

parse_collection!(Vec<T>, push);
parse_collection!(std::collections::HashSet<T>, insert; std::hash::Hash, Eq);
parse_collection!(std::collections::BTreeSet<T>, insert; Ord);
parse_collection!(std::collections::VecDeque<T>, push_back);
parse_collection!(std::collections::BinaryHeap<T>, push; Ord);
parse_collection!(std::collections::LinkedList<T>, push_back);

macro_rules! parse_wrapper_ctor {
  ($ty:ty, $ctor:path $(; $($bound:ident),*)?) => {
    impl<'a, T, I> Parse<'a, I> for $ty
    where
        I: Input<'a>,
        T: Parse<'a, I> $($(+ $bound)*)?,
    {
      #[inline]
      fn parse_with_context(
          input: I,
          context: &mut ParseOffsetContext,
      ) -> ParseResult<(Self, I)> {
          let (value, remaining) = T::parse_with_context(input, context)?;
          Ok(($ctor(value), remaining))
      }
    }
  };
}
macro_rules! parse_wrapper {
    ($ty:ty $(; $($bound:ident),*)?) => {
        parse_wrapper_ctor!($ty, Self::from; $($($bound),*)?);
    };
}

parse_wrapper!(std::rc::Rc<T>);
parse_wrapper!(std::sync::Arc<T>);
parse_wrapper!(std::cell::Cell<T>);
parse_wrapper!(std::cell::RefCell<T>);
parse_wrapper!(std::cell::OnceCell<T>);
parse_wrapper!(std::sync::Mutex<T>);
parse_wrapper!(std::sync::RwLock<T>);
parse_wrapper!(std::sync::OnceLock<T>);
parse_wrapper_ctor!(std::num::Wrapping<T>, std::num::Wrapping);
parse_wrapper_ctor!(std::num::Saturating<T>, std::num::Saturating);

macro_rules! parse_tuple {
    ($($ty:ident),+) => {
        impl<'a, I, $($ty),+> Parse<'a, I> for ($($ty),+)
        where
            I: Input<'a>,
            $($ty: Parse<'a, I>),+
        {
            #[inline]
            fn parse_with_context(
                mut input: I,
                context: &mut ParseOffsetContext,
            ) -> ParseResult<(Self, I)> {
                #[allow(non_snake_case)]
                let ($($ty),+) = (
                    $(
                        {
                            let (value, remaining) = $ty::parse_with_context(input, context)?;
                            input = remaining;
                            value
                        }
                    ),+
                );
                Ok((($($ty),+), input))
            }
        }
    };
}

parse_tuple!(A, B);
parse_tuple!(A, B, C);
parse_tuple!(A, B, C, D);
parse_tuple!(A, B, C, D, E);
parse_tuple!(A, B, C, D, E, F);
parse_tuple!(A, B, C, D, E, F, G);
parse_tuple!(A, B, C, D, E, F, G, H);
parse_tuple!(A, B, C, D, E, F, G, H, K);
parse_tuple!(A, B, C, D, E, F, G, H, K, J);

impl<'a, I, T> Parse<'a, I> for Cow<'a, T>
where
    I: BorrowInput<'a>,
    T: ToOwned + ?Sized + 'a,
    &'a T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(input: I, context: &mut ParseOffsetContext) -> ParseResult<(Self, I)> {
        let (value, remaining) = <&'a T>::parse_with_context(input, context)?;
        Ok((Cow::Borrowed(value), remaining))
    }
}

/// A wrapper type for nested parsing results,
///
/// allows for parsers to return nested structures without losing the ability to implement `Parse` for the inner type.
/// This was chosen instead of a blanket impl over `Box<T: Parse>`
/// since downstream users may want to implement `Parse` for `Box<T>` directly for some types, and this allows them to do so without conflicting with the blanket impl.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Nested<T>(pub Box<T>);

/// Unpacks the boxed value while preserving the `Nested` wrapper.
///
/// Use [`Nested::into_inner`] first when the wrapper itself should be removed.
impl<T, U> crate::parse::Unpack<Nested<U>> for Nested<T>
where
    T: crate::parse::Unpack<U>,
{
    #[inline]
    fn unpack(self) -> Nested<U> {
        Nested::new(self.into_inner().unpack())
    }
}

impl<'a, T, I> Parse<'a, I> for Nested<T>
where
    I: Input<'a>,
    T: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(input: I, context: &mut ParseOffsetContext) -> ParseResult<(Self, I)> {
        let (value, remaining) = T::parse_with_context(input, context)?;
        Ok((Nested(Box::new(value)), remaining))
    }
}

impl<T> Nested<T> {
    /// Wraps a value in a nested parser result.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self(Box::new(value))
    }

    /// Returns the wrapped value.
    #[must_use]
    pub fn into_inner(self) -> T {
        *self.0
    }

    /// Returns a reference to the wrapped value.
    #[must_use]
    pub fn as_inner(&self) -> &T {
        &self.0
    }

    /// Returns a mutable reference to the wrapped value.
    #[must_use]
    pub fn as_inner_mut(&mut self) -> &mut T {
        &mut self.0
    }

    /// Consumes the wrapper and returns the boxed value.
    #[must_use]
    pub fn into_boxed(self) -> Box<T> {
        self.0
    }
}

impl<T> From<T> for Nested<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T> std::ops::Deref for Nested<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<T> std::ops::DerefMut for Nested<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl<T> PartialEq<T> for Nested<T>
where
    T: PartialEq,
{
    fn eq(&self, other: &T) -> bool {
        self.0.as_ref() == other
    }
}
impl<T> PartialOrd<T> for Nested<T>
where
    T: PartialOrd,
{
    fn partial_cmp(&self, other: &T) -> Option<std::cmp::Ordering> {
        self.0.as_ref().partial_cmp(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combinators::ws::Ws;
    use crate::error::SourceSpan;
    use crate::lit_token;
    use crate::literals::Null;
    use crate::primitives::filtered::Positive;

    lit_token!(HelloParser, "hello");

    #[test]
    fn test_option_parse_does_not_consume_input_on_failure() {
        let input = "not a number";
        let mut context = ParseOffsetContext::new();
        let (result, remaining) = Option::<i64>::parse_with_context(input, &mut context).unwrap();
        assert!(result.is_none());
        assert_eq!(remaining, input);
    }

    #[test]
    fn test_vec_parse_accumulates_all_successful_items() {
        // Whitespace-separated items require a whitespace-tolerant element
        // parser such as `Ws<i64>`; bare numeric parsers do not trim so that
        // signed / unsigned parsers behave consistently.
        let input = "1 2 three 4";
        let mut context = ParseOffsetContext::new();
        let (result, remaining) = Vec::<Ws<i64>>::parse_with_context(input, &mut context).unwrap();
        let values: Vec<i64> = result.into_iter().map(Ws::into_inner).collect();
        assert_eq!(values, vec![1, 2]);
        assert_eq!(remaining, " three 4");
    }

    #[test]
    fn test_binary_heap_parse() {
        let input = "3 1 4 1 5";
        let mut context = ParseOffsetContext::new();
        let (result, remaining) =
            std::collections::BinaryHeap::<Ws<i64>>::parse_with_context(input, &mut context)
                .unwrap();
        let sorted: Vec<i64> = result
            .into_sorted_vec()
            .into_iter()
            .map(Ws::into_inner)
            .collect();
        assert_eq!(sorted, vec![1, 1, 3, 4, 5]);
        assert!(remaining.trim().is_empty());
    }

    #[test]
    fn test_tuple_parse() {
        let input = "42 hello";
        let mut context = ParseOffsetContext::new();
        let (result, remaining) =
            <(i64, Ws<HelloParser>)>::parse_with_context(input, &mut context).unwrap();
        assert_eq!(result.0, 42);
        assert_eq!(result.1, HelloParser);
        assert_eq!(remaining, "");
    }

    #[test]
    fn test_wrapping_parse() {
        let input = "42 rest";
        let (value, remaining) = std::num::Wrapping::<i64>::parse(input).unwrap();
        assert_eq!(value.0, 42);
        assert_eq!(remaining, " rest");
    }

    #[test]
    fn test_saturating_parse() {
        let input = "255 rest";
        let (value, remaining) = std::num::Saturating::<u8>::parse(input).unwrap();
        assert_eq!(value.0, 255);
        assert_eq!(remaining, " rest");
    }

    #[test]
    fn test_parse_tracks_error_offset() {
        type Parser = crate::and!(Ws<i64>, Ws<Null>);
        let err = Parser::parse("42 nope").unwrap_err();
        assert_eq!(err.span(), Some(SourceSpan::point(3)));
    }

    #[test]
    fn test_nested_parses_recursive() {
        struct Recursive {
            value: Ws<i64>,
            inner: Option<Nested<Recursive>>,
        }

        impl<'a, I> Parse<'a, I> for Recursive
        where
            I: crate::parse::ParseOffsetInput<'a>,
        {
            fn parse_with_context(
                input: I,
                context: &mut ParseOffsetContext,
            ) -> ParseResult<(Self, I)> {
                let (value, remaining) = Ws::<i64>::parse_with_context(input, context)?;
                let (inner, remaining) =
                    Option::<Nested<Recursive>>::parse_with_context(remaining, context)?;
                Ok((Recursive { value, inner }, remaining))
            }
        }

        let input = "1 2 3";
        let (parsed, remaining) = Recursive::parse(input).unwrap();
        assert_eq!(parsed.value, 1);
        let inner1 = parsed.inner.unwrap().0;
        assert_eq!(inner1.value, 2);
        let inner2 = inner1.inner.unwrap().0;
        assert_eq!(inner2.value, 3);
        assert!(inner2.inner.is_none());
        assert!(remaining.trim().is_empty());
    }

    #[test]
    fn parse_ext_supports_complete_and_prefix_parsing() {
        let (value, rest) =
            <crate::combinators::Ws<i64> as ParseExt>::parse_prefix("42 tail").unwrap();
        assert_eq!(value.into_inner(), 42);
        assert_eq!(rest, " tail");

        let value = <crate::combinators::Ws<i64> as ParseExt>::parse_complete(" 42 ").unwrap();
        assert_eq!(value.into_inner(), 42);
    }

    #[test]
    fn test_nested_unpack() {
        use crate::parse::Unpack;

        let nested: Nested<Positive<i32>> = Nested::new(Positive::parse("42").unwrap().0);
        let unpacked: i32 = nested.into_inner().unpack();
        assert_eq!(unpacked, 42);
    }

    #[test]
    fn test_nested_unpack_preserves_wrapper() {
        use crate::parse::Unpack;

        let nested: Nested<Positive<i32>> = Nested::new(Positive::parse("42").unwrap().0);
        let unpacked: Nested<i32> = nested.unpack();
        assert_eq!(unpacked.into_inner(), 42);
    }
}
