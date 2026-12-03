//! Recursive output extraction for parser wrappers.
//!
//! Parser combinators often wrap their useful output in structural types such
//! as [`Ws`](crate::combinators::Ws) or
//! [`DelimitedExact`](crate::combinators::DelimitedExact). [`Unpack`] lets a
//! caller request the output type they actually want and recursively removes
//! those transparent wrappers.
//!
//! Most users do not call [`Unpack`] directly. Deriving
//! [`Parse`](crate::parse::Parse) uses it automatically for
//! `#[parse(from(ParserType))]` fields that do not provide an explicit mapper.

use std::borrow::Cow;

/// Marker for types that are already their own unpacked output.
///
/// The identity [`Unpack`] implementation is limited to types implementing
/// this trait so that it cannot overlap with the transparent-wrapper
/// implementations. Types that derive [`Parse`](crate::parse::Parse) implement
/// this trait automatically.
pub trait Unpackable {}

/// Converts a parsed value into a requested output type by recursively
/// unwrapping transparent parser wrappers.
///
/// The target type is chosen by the caller, so nested wrappers can be removed
/// in a single call:
///
/// ```
/// use typeward::prelude::*;
///
/// type Values = Ws<BracketedList<Ws<i64>, Ws<Comma>>>;
///
/// let (values, rest) = Values::parse("[1, 2, 3]").unwrap();
/// assert_eq!(rest, "");
/// let values: Vec<i64> = values.unpack();
/// assert_eq!(values, [1, 2, 3]);
/// ```
pub trait Unpack<T> {
    /// Unpacks `self` into `T`.
    fn unpack(self) -> T;
}

impl<T: Unpackable> Unpack<T> for T {
    #[inline]
    fn unpack(self) -> T {
        self
    }
}

macro_rules! impl_unpack_identity {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl Unpackable for $ty {}
        )+
    };
}

impl_unpack_identity!(
    (),
    bool,
    char,
    String,
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    f32,
    f64,
);

impl<'a> Unpackable for &'a str {}

impl<'a> Unpackable for Cow<'a, str> {}

impl<T> Unpackable for Vec<T> {}

impl<T> Unpackable for Option<T> {}

#[cfg(test)]
mod tests {
    use crate::prelude::*;

    type Quoted = DelimitedExact<Ws<DoubleQuote>, DoubleQuote, TakeTillToken<DoubleQuote>>;
    type Values = Ws<BracketedList<Ws<i64>, Ws<Comma>>>;
    type Member = and!(Quoted, Ws<Colon>, Ws<i64>);

    #[test]
    fn identity_unpacks_to_itself() {
        let value: i64 = Unpack::unpack(42);
        assert_eq!(value, 42);
    }

    #[test]
    fn unpacks_quoted_string() {
        let (value, rest) = Quoted::parse(r#""hello""#).unwrap();
        assert_eq!(rest, "");
        let value: String = value.unpack();
        assert_eq!(value, "hello");
    }

    #[test]
    fn unpacks_nested_list() {
        let (value, rest) = Values::parse("[1, 2, 3]").unwrap();
        assert_eq!(rest, "");
        let value: Vec<i64> = value.unpack();
        assert_eq!(value, [1, 2, 3]);
    }

    #[test]
    fn unpacks_filtered_string() {
        let (value, rest) = Ws::<Identifier>::parse("name").unwrap();
        assert_eq!(rest, "");
        let value: String = value.unpack();
        assert_eq!(value, "name");
    }

    #[test]
    fn unpacks_and_into_tuple() {
        let (value, rest) = Member::parse(r#""x": 1"#).unwrap();
        assert_eq!(rest, "");
        let (key, _colon, value): (String, Colon, i64) = value.unpack();
        assert_eq!(key, "x");
        assert_eq!(value, 1);
    }
}
