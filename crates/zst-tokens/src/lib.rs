//! Compile-time token maps built from zero-sized types.
//!
//! [`define_tokens!`] defines a set of token types and a lookup macro that maps
//! the token text back to the corresponding type. This mirrors the `Token!`
//! macro used by `syn`, but is open to any language or parser.
//!
//! ```rust
//! use zst_tokens::define_tokens;
//!
//! define_tokens! {
//!     macro Tok in (crate);
//!     fn => FnKeyword,
//!     let => LetKeyword,
//!     + => Plus,
//! }
//!
//! fn main() {
//!     let _: Tok![fn] = FnKeyword;
//! }
//! ```

#![no_std]

/// A zero-sized token type that knows its source text.
pub trait Token: Copy + Default + 'static {
    /// The literal text this token matches against input.
    const TEXT: &'static str;
}

/// A dyn-compatible trait for [`Token`] that allows for dynamic dispatch and type erasure.
pub trait DynToken {
    /// Returns the text of this token.
    fn text(&self) -> &'static str;
}
impl<T: Token> DynToken for T {
    fn text(&self) -> &'static str {
        T::TEXT
    }
}

/// Marker used to report duplicate token texts.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "duplicate token definition",
    label = "this token text is already mapped to `{T}`",
    note = "each token text can only be defined once"
)]
pub trait UniqueToken<T> {}

impl<T> UniqueToken<T> for T {}

#[doc(hidden)]
#[macro_export]
macro_rules! __no_such_token {
    ($($t:tt)*) => {
        compile_error!(concat!(
            "no token type registered for `", stringify!($($t)*), "`; ",
            "write keys without quotes (e.g. `fn` instead of `\"fn\"`) ",
            "and define the token in `define_tokens!`"
        ))
    };
}

/// Joins `(path…)` and `Name` into `path…::Name`.
#[doc(hidden)]
#[macro_export]
macro_rules! __join {
    (($($root:tt)*) $name:ident) => { $($root)* :: $name };
}

#[doc(hidden)]
pub use pastey::paste;

/// Resolves the text of a token key.
///
/// Raw tokens (keywords, identifiers, and punctuation) are stringified.
/// Characters that cannot appear as a bare token (delimiters, whitespace,
/// quotes, and escapes) use a character literal, and multi-character text uses
/// a string literal such as `"\r\n"`.
#[doc(hidden)]
#[macro_export]
macro_rules! __text {
    (true) => { "true" };
    (false) => { "false" };
    ('\0') => { "\0" };
    ('\t') => { "\t" };
    ('\n') => { "\n" };
    ('\r') => { "\r" };
    (' ') => { " " };
    ('"') => { "\"" };
    ('\'') => { "'" };
    ('\\') => { "\\" };
    ('(') => { "(" };
    (')') => { ")" };
    ('[') => { "[" };
    (']') => { "]" };
    ('{') => { "{" };
    ('}') => { "}" };
    (-) => { "-" };
    ($lit:literal) => {
        $lit
    };
    ($($t:tt)+) => {
        stringify!($($t)+)
    };
}

/// Emits a single token type along with a basic implementation for handling it with string types.
#[doc(hidden)]
#[macro_export]
macro_rules! __impl_token {
    (
      $(#[$attr:meta])*
      $vis:vis $name:ident, $text:tt
    ) => {
        #[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialOrd, Ord)]
        $(#[$attr])*
        $vis struct $name;

        impl $crate::Token for $name {
            const TEXT: &'static str = $crate::__text!($text);
        }

        impl core::ops::Deref for $name {
            type Target = str;

            fn deref(&self) -> &Self::Target {
                <Self as $crate::Token>::TEXT
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                <Self as $crate::Token>::TEXT
            }
        }

        impl<S: AsRef<str>> PartialEq<S> for $name {
            fn eq(&self, other: &S) -> bool {
                <Self as $crate::Token>::TEXT == other.as_ref()
            }
        }
    };
}

/// Defines token types and a macro that maps their text back to the types.
///
/// Each entry has the form `text => Name`. The key is written as the token
/// itself, so the generated lookup macro is used as `Tok![text]`.
///
/// Keywords and punctuation are written directly. Characters that cannot appear
/// as a bare token (delimiters, whitespace, quotes, and escapes) use a
/// character literal, and multi-character text uses a string literal:
///
/// ```rust
/// use zst_tokens::define_tokens;
///
/// define_tokens! {
///     macro Tok in (crate);
///     fn => FnKeyword,
///     ! => Bang,
///     '(' => LParen,
///     ')' => RParen,
///     "\r\n" => CrLf,
/// }
///
/// fn main() {
///     let _: Tok![fn] = FnKeyword;
///     let _: Tok![!] = Bang;
///     let _: Tok!['('] = LParen;
///     let _: Tok![')'] = RParen;
///     let _: Tok!["\r\n"] = CrLf;
/// }
/// ```
///
/// Use `fallback = some_macro;` to forward unknown tokens to another lookup
/// macro. Without a fallback, an unknown token is a compile error.
///
/// When the lookup macro is exported with `#[macro_export]`, the `in` path must
/// be absolute (for example `in (::my_crate::tokens)`) so that the generated
/// type paths resolve in downstream crates. Within the defining crate,
/// `extern crate self as my_crate;` makes the same path resolve.
#[macro_export]
macro_rules! define_tokens {
    // Internal arm. `$d` is a literal `$`, so we can emit a nested macro_rules!.
    {@emit ($d:tt) [$(#[$attr:meta])*] $mac:ident, $fb:path, $vis:vis, $root:tt,
     [$($text:tt => $name:ident $(#[$tattr:meta])*),*]} => {

        $crate::paste! {
            $(#[$attr])*
            macro_rules! $mac {
                $( [$text] => { $crate::__join!($root $name) }; )*
                [$d($d rest:tt)*] => { $fb!($d($d rest)*) };
            }

            $(
                $crate::__impl_token! {
                    $(#[$tattr])*
                    $vis $name, $text
                }
            )*

            const _: () = {
              // Ensures the lookup maps this text back to `$name` and gives
              // duplicate token texts their own diagnostic.
              const fn assert_unique<A, B>()
              where
                  A: $crate::UniqueToken<B>,
              {
              }
              $(
                assert_unique::<$name, $mac![$text]>();
              )*
            };
        }

    };

    // With a fallback macro.
    {$(#[$attr:meta])* $vis:vis macro $mac:ident in $root:tt, fallback = $fb:path;
     $($text:tt => $name:ident $(#[$tattr:meta])*),* $(,)?} => {
        $crate::define_tokens!(@emit ($) [$(#[$attr])*] $mac, $fb, $vis, $root,
                               [$($text => $name $(#[$tattr])*),*]);
    };

    // Without one: unknown tokens are a compile error.
    {$(#[$attr:meta])* $vis:vis macro $mac:ident in $root:tt;
     $($text:tt => $name:ident $(#[$tattr:meta])*),* $(,)?} => {
        $crate::define_tokens!(@emit ($) [$(#[$attr])*] $mac, $crate::__no_such_token, $vis, $root,
                               [$($text => $name $(#[$tattr])*),*]);
    };

    // Any other input is a syntax error.
    ($($rest:tt)*) => {
        compile_error!(
            "`define_tokens!` expects `macro Name in (path); text => Type, ...` \
             with an optional `, fallback = other_lookup;`"
        );
    };
}

extern crate self as zst_tokens;

#[cfg(test)]
mod tests {
    use super::{Token, DynToken};

    define_tokens! {
      macro tok in (::zst_tokens::tests);
      a => A,
      b => B,
    }

    #[test]
    fn works_at_root() {
        assert_eq!(tok![a].text(), "a");
        assert_eq!(tok![b].text(), "b");
    }

    define_tokens! {
      macro token2 in (::zst_tokens::tests), fallback = tok;
      c => C,
      d => D,
      // d => D2, // Uncommenting this line will cause a compile error due to duplicate token.
    }

    #[test]
    fn works_with_fallback() {
        assert_eq!(token2![a], A);
        assert_eq!(token2![b], B);
        assert_eq!(token2![c], C);
        assert_eq!(token2![d], D);
    }

    define_tokens! {
      macro symbols in (::zst_tokens::tests);
      true => True,
      false => False,
      + => Plus,
      ! => Bang,
      '(' => LParen,
      ')' => RParen,
      "\r\n" => CrLf,
    }

    #[test]
    fn works_with_keywords_and_symbols() {
        assert_eq!(symbols![true], "true");
        assert_eq!(symbols![false], "false");
        assert_eq!(symbols![+], "+");
        assert_eq!(symbols![!], "!");
        assert_eq!(symbols!['('], "(");
        assert_eq!(symbols![')'], ")");
        assert_eq!(symbols!["\r\n"], "\r\n");
        assert_eq!(True::TEXT, "true");
        assert_eq!(Plus::TEXT, "+");
        assert_eq!(Bang::TEXT, "!");
        assert_eq!(LParen::TEXT, "(");
        assert_eq!(RParen::TEXT, ")");
        assert_eq!(CrLf::TEXT, "\r\n");
    }

    mod inner {
        define_tokens! {
           macro token3 in (::zst_tokens::tests::inner), fallback = token2;
           e => E,
           f => F,
           > => Gt,
        }

        #[test]
        fn works_in_submodule() {
            assert_eq!(token3![a], super::A);
            assert_eq!(token3![b], super::B);
            assert_eq!(token3![c], super::C);
            assert_eq!(token3![d], super::D);
            assert_eq!(token3![e], E);
            assert_eq!(token3![f], F);
            assert_eq!(token3![>], Gt);
        }
    }
}
