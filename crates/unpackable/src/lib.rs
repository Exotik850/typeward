#![doc = include_str!("../README.md")]
#![no_std]

#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(test)]
extern crate std;

#[cfg(feature = "alloc")]
use alloc::{borrow::Cow, string::String, vec::Vec};
use core::marker::PhantomData;

/// Marker for types that are already their own unpacked output.
///
/// The identity [`Unpack`] implementation is limited to types implementing
/// this trait so that it cannot overlap with transparent-wrapper
/// implementations. Implement this trait for leaf types that should unpack to
/// themselves.
///
/// Containers such as `Vec` and `Option` intentionally do not implement this
/// trait: they recursively unpack their contents instead.
pub trait Unpackable {}

/// Converts a value into a requested output type by recursively unwrapping
/// transparent wrappers.
///
/// The target type is chosen by the caller, so nested wrappers can be removed
/// in a single call:
///
/// ```
/// use unpackable::Unpack;
///
/// struct Wrapper<T>(T);
///
/// impl<T, U> Unpack<U> for Wrapper<T>
/// where
///     T: Unpack<U>,
/// {
///     fn unpack(self) -> U {
///         self.0.unpack()
///     }
/// }
///
/// let value: i64 = Wrapper(Wrapper(42)).unpack();
/// assert_eq!(value, 42);
/// ```
///
/// # Conversion rules
///
/// - Types that implement [`Unpackable`] unpack to themselves. This includes
///   `()`, `bool`, integers, floats, `char`, `&str`, `String`, and
///   `Cow<'_, str>`.
/// - `Vec<T>` becomes `Vec<U>` and `Option<T>` becomes `Option<U>` when
///   `T: Unpack<U>`.
/// - Tuples up to 11 elements unpack each element.
/// - `Box<T>` is transparent through Rust's auto-deref, so `Box<T>` can unpack
///   to any `U` where `T: Unpack<U>`. A boxed target such as `Box<U>` is not
///   supported; use `Box::new(value.unpack())`.
/// - `PhantomData<T>` unpacks to `()` and to itself.
///
/// # Relationship to [`Into`]
///
/// `Unpack` is not a replacement for [`Into`]. The natural conversion
/// `impl<T> From<Wrapper<T>> for T` is rejected by the orphan rule, and
/// elementwise impls for foreign containers such as `Vec` are impossible
/// because both the trait and the type are foreign. `Unpack` is local and
/// target-directed, which makes recursive container impls possible while
/// keeping a controlled identity case through [`Unpackable`].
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
    ($(
      $(#[$attr:meta])*
      $ty:ty
    ),+ $(,)?) => {
        $(
            $(#[$attr])*
            impl Unpackable for $ty {}
        )+
    };
}

impl_unpack_identity!(
    (),
    char,
    &str,
    core::cmp::Ordering,
    core::convert::Infallible,
    core::marker::PhantomPinned,
    core::num::NonZeroU8,
    core::num::NonZeroU16,
    core::num::NonZeroU32,
    core::num::NonZeroU64,
    core::num::NonZeroU128,
    core::num::NonZeroUsize,
    core::num::NonZeroI8,
    core::num::NonZeroI16,
    core::num::NonZeroI32,
    core::num::NonZeroI64,
    core::num::NonZeroI128,
    core::num::NonZeroIsize,
    core::time::Duration,
    #[cfg(feature = "alloc")]
    String,
    #[cfg(feature = "alloc")]
    Cow<'_, str>,
    bool,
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

#[cfg(feature = "alloc")]
impl<T, U> Unpack<Vec<U>> for Vec<T>
where
    T: Unpack<U>,
{
    #[inline]
    fn unpack(self) -> Vec<U> {
        self.into_iter().map(Unpack::unpack).collect()
    }
}

impl<T, U> Unpack<Option<U>> for Option<T>
where
    T: Unpack<U>,
{
    #[inline]
    fn unpack(self) -> Option<U> {
        self.map(Unpack::unpack)
    }
}

impl<T, E, U, F> Unpack<Result<U, F>> for Result<T, E>
where
    T: Unpack<U>,
    E: Unpack<F>,
{
    #[inline]
    fn unpack(self) -> Result<U, F> {
        match self {
            Ok(value) => Ok(value.unpack()),
            Err(error) => Err(error.unpack()),
        }
    }
}

impl<T, U, const N: usize> Unpack<[U; N]> for [T; N]
where
    T: Unpack<U>,
{
    #[inline]
    fn unpack(self) -> [U; N] {
        self.map(Unpack::unpack)
    }
}

macro_rules! unpack_tuple {
    ($($ty:ty),*) => {
        pastey::paste! {
            impl<$($ty),* , $([< T $ty >]),*> Unpack<($([< T $ty >]),*)> for ($($ty),*)
            where
                $($ty: Unpack<[< T $ty >]>),*
            {
                #[inline]
                fn unpack(self) -> ($([< T $ty >]),*) {
                    let ($([<$ty:lower>]),*) = self;
                    ($([<$ty:lower>].unpack()),*)
                }
            }
        }
    };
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

for_all_tuples!(unpack_tuple);

impl<T> Unpackable for PhantomData<T> {}

impl<T> Unpack<()> for PhantomData<T> {
    #[inline]
    fn unpack(self) {}
}

#[cfg(test)]
mod tests {
    use super::Unpack;
    #[cfg(feature = "alloc")]
    use alloc::{borrow::Cow, boxed::Box, string::String, vec, vec::Vec};
    use core::marker::PhantomData;

    #[derive(Debug, PartialEq)]
    struct Wrapper<T>(T);

    impl<T, U> Unpack<U> for Wrapper<T>
    where
        T: Unpack<U>,
    {
        #[inline]
        fn unpack(self) -> U {
            self.0.unpack()
        }
    }

    #[test]
    fn identity_unpacks_to_itself() {
        let value: i64 = Unpack::unpack(42);
        assert_eq!(value, 42);
    }

    #[test]
    fn string_like_types_unpack_to_themselves() {
        let value: &str = Unpack::unpack("hello");
        assert_eq!(value, "hello");

        #[cfg(feature = "alloc")]
        {
            let value: String = Unpack::unpack(String::from("hello"));
            assert_eq!(value, "hello");

            let value: Cow<'_, str> = Unpack::unpack(Cow::Borrowed("hello"));
            assert_eq!(value.as_ref(), "hello");
        }
    }

    #[test]
    fn tuple_unpacks_to_tuple() {
        let value: (i64, i64) = Unpack::unpack((42, 43));
        assert_eq!(value, (42, 43));
    }

    #[test]
    fn tuple_unpacks_wrapped_values() {
        let value: (i64, i64) = Unpack::unpack((Wrapper(42), Wrapper(43)));
        assert_eq!(value, (42, 43));
    }

    #[test]
    fn tuple_unpacks_one_wrapped_value() {
        let value: (i64, i64) = Unpack::unpack((42, Wrapper(43)));
        assert_eq!(value, (42, 43));
    }

    #[test]
    #[cfg(feature = "alloc")]
    fn vec_unpacks_wrapped_values() {
        let values: Vec<Wrapper<i64>> = vec![Wrapper(1), Wrapper(2)];
        let values: Vec<i64> = values.unpack();
        assert_eq!(values, [1, 2]);
    }

    #[test]
    fn option_unpacks_wrapped_value() {
        let value: Option<Wrapper<i64>> = Some(Wrapper(7));
        let value: Option<i64> = value.unpack();
        assert_eq!(value, Some(7));
    }

    #[test]
    fn result_unpacks_wrapped_values() {
        let value: Result<Wrapper<i64>, Wrapper<i64>> = Ok(Wrapper(7));
        let value: Result<i64, i64> = value.unpack();
        assert_eq!(value, Ok(7));

        let value: Result<Wrapper<i64>, Wrapper<i64>> = Err(Wrapper(8));
        let value: Result<i64, i64> = value.unpack();
        assert_eq!(value, Err(8));
    }

    #[test]
    fn array_unpacks_wrapped_values() {
        let value = [Wrapper(1), Wrapper(2), Wrapper(3)];
        let value: [i64; 3] = value.unpack();
        assert_eq!(value, [1, 2, 3]);
    }

    #[test]
    #[cfg(feature = "alloc")]
    fn box_unpacks_transparently() {
        let value: Box<Wrapper<i64>> = Box::new(Wrapper(7));
        let value: i64 = value.unpack();
        assert_eq!(value, 7);

        let value: Box<i64> = Box::new(7);
        let value: i64 = value.unpack();
        assert_eq!(value, 7);
    }

    #[test]
    fn phantom_data_unpacks_to_unit_and_itself() {
        let unit: () = PhantomData::<i64>.unpack();
        assert_eq!(unit, ());

        let identity: PhantomData<i64> = PhantomData::<i64>.unpack();
        assert_eq!(identity, PhantomData);
    }
}
