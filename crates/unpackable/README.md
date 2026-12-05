# unpackable

Target-directed recursive unpacking for transparent wrapper types.

`Unpack<T>` converts a value into a caller-chosen output type by recursively
removing transparent wrappers. It is useful when an API returns structural
wrapper types but callers usually want the wrapped value.

```rust
use unpackable::Unpack;

struct Wrapper<T>(T);

impl<T, U> Unpack<U> for Wrapper<T>
where
    T: Unpack<U>,
{
    fn unpack(self) -> U {
        self.0.unpack()
    }
}

let value: i64 = Wrapper(Wrapper(42)).unpack();
assert_eq!(value, 42);
```

## Conversion rules

- Types that implement `Unpackable` unpack to themselves. This includes `()`,
  `bool`, integers, floats, `char`, `&str`, `String`, and `Cow<'_, str>`.
- `Vec<T>` becomes `Vec<U>` and `Option<T>` becomes `Option<U>` when
  `T: Unpack<U>`.
- Tuples up to 11 elements unpack each element.
- `Box<T>` is transparent through Rust's auto-deref, so `Box<T>` can unpack to
  any `U` where `T: Unpack<U>`. A boxed target such as `Box<U>` is not
  supported; use `Box::new(value.unpack())`.
- `PhantomData<T>` unpacks to `()` and to itself.

## `no_std`

This crate is `#![no_std]` and only requires `alloc`.

## Why not `Into`?

The natural conversion `impl<T> From<Wrapper<T>> for T` is rejected by the
orphan rule, and elementwise impls for foreign containers such as `Vec` are
impossible because both the trait and the type are foreign. `Unpack` is local
and target-directed, which makes recursive container impls possible while
keeping a controlled identity case through `Unpackable`.

## License

MIT
