use crate::{error::ParseResult, parse::Parse};

/// Parses `A` followed by `B` and retains both outputs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Copy, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct And<A, B> {
    /// Output parsed by `A`.
    pub left: A,
    /// Output parsed by `B`.
    pub right: B,
}

impl<A, B> And<A, B> {
    /// Creates a pair from two parsed values.
    pub fn new(left: A, right: B) -> Self {
        Self { left, right }
    }
    /// Returns the first parsed value.
    pub fn left(&self) -> &A {
        &self.left
    }
    /// Returns the second parsed value.
    pub fn right(&self) -> &B {
        &self.right
    }
    /// Returns a mutable reference to the first parsed value.
    pub fn left_mut(&mut self) -> &mut A {
        &mut self.left
    }
    /// Returns a mutable reference to the second parsed value.
    pub fn right_mut(&mut self) -> &mut B {
        &mut self.right
    }
    /// Splits the pair into its two parsed values.
    pub fn into_parts(self) -> (A, B) {
        (self.left, self.right)
    }
}

impl<A, B, C> And<A, And<B, C>> {
    /// Flattens a nested pair into a three-element tuple.
    pub fn flatten(self) -> (A, B, C) {
        (self.left, self.right.left, self.right.right)
    }
}

macro_rules! unpack_tuple_and {
    (($($t:ty),+)) => {
        pastey::paste! {
          impl<$($t),+ , $([< T $t  >]),* > $crate::parse::Unpack<($([< T $t >]),+)> for $crate::and!($($t),+)
          where
              $($t: $crate::parse::Unpack<[< T $t >]>,)+
          {
              #[inline]
              fn unpack(self) -> ($([< T $t >]),+) {
                  let ($([< $t:lower >],)*) = $crate::unpack_and!(self, ($($t),+));
                  ($([< $t:lower >].unpack(),)+)
              }
          }
        }
    };
}

unpack_tuple_and!((A, B));
unpack_tuple_and!((A, B, C));
unpack_tuple_and!((A, B, C, D));
unpack_tuple_and!((A, B, C, D, E));
unpack_tuple_and!((A, B, C, D, E, F));
unpack_tuple_and!((A, B, C, D, E, F, G));
unpack_tuple_and!((A, B, C, D, E, F, G, H));
unpack_tuple_and!((A, B, C, D, E, F, G, H, I));
unpack_tuple_and!((A, B, C, D, E, F, G, H, I, J));
unpack_tuple_and!((A, B, C, D, E, F, G, H, I, J, K));

impl<'a, I, A, B> Parse<'a, I> for And<A, B>
where
    I: crate::input::Input<'a>,
    A: Parse<'a, I>,
    B: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let (left, remaining) = A::parse_with_context(input, context)?;
        let (right, remaining) = B::parse_with_context(remaining, context)?;
        Ok((And { left, right }, remaining))
    }
}

#[macro_export]
/// Builds the nested [`And`] type for a sequence of parser types.
macro_rules! and {
    ($a:ty, $b:ty) => {
        $crate::combinators::and::And<$a, $b>
    };
    ($a:ty, $($rest:ty),+ $(,)?) => {
        $crate::combinators::and::And<$a, $crate::and!($($rest),+)>
    };
}

#[macro_export]
/// Builds a nested [`And`] value from parser outputs.
macro_rules! new_and {
    ($a:expr, $b:expr) => {
        $crate::combinators::and::And::new($a, $b)
    };
    ($a:expr, $($rest:expr),+ $(,)?) => {
        $crate::combinators::and::And::new($a, $crate::new_and!($($rest),+))
    };
}

#[macro_export]
/// Unpacks a nested [`And`] value into a tuple.
macro_rules! unpack_and {
    ($val:expr, ($single:ty $(,)?)) => {
        ($val,)
    };
    ($val:expr, ($head:ty, $($tail:ty),+ $(,)?)) => {
        $crate::unpack_and!(@collect $val; ; $head, $($tail),+)
    };
    (@collect $val:expr; $($out:expr,)* ; $head:ty, $($tail:ty),+) => {{
        let $crate::combinators::and::And { left, right } = $val;
        $crate::unpack_and!(@collect right; $($out,)* left, ; $($tail),+)
    }};
    (@collect $val:expr; $($out:expr,)* ; $last:ty) => {
        ($($out,)* $val)
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn unpack_and_two_values() {
        let value = crate::new_and!(1_u8, 2_u16);
        let tuple: (u8, u16) = crate::unpack_and!(value, (u8, u16));
        assert_eq!(tuple, (1, 2));
    }

    #[test]
    fn unpack_and_three_values() {
        let value = crate::new_and!(1_u8, 2_u16, 3_u32);
        let tuple: (u8, u16, u32) = crate::unpack_and!(value, (u8, u16, u32));
        assert_eq!(tuple, (1, 2, 3));
    }

    #[test]
    fn unpack_and_four_values() {
        let value = crate::new_and!(1_u8, 2_u16, 3_u32, 4_u64);
        let tuple: (u8, u16, u32, u64) = crate::unpack_and!(value, (u8, u16, u32, u64));
        assert_eq!(tuple, (1, 2, 3, 4));
    }
}
