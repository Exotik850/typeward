# zst-tokens

Compile-time token maps built from zero-sized types. This crate is based on the
`Token!` macro found in the `syn` crate: it lets you define a set of tokens and
map their source text back to the corresponding zero-sized type at compile time.

This is useful when a parser wants to refer to grammar tokens by their text
without storing constant strings at runtime.

```rust
use zst_tokens::{Token, define_tokens};

define_tokens! {
    macro Tok in (crate);
    fn => FnKeyword,
    let => LetKeyword,
    + => Plus,
}

// `Tok!` maps the token text to its type.
let _: Tok![fn] = FnKeyword;
let _: Tok![+] = Plus;

assert_eq!(FnKeyword::TEXT, "fn");
assert_eq!(Plus.text(), "+");
```

Keywords and punctuation are written directly. Tokens that cannot be written as
a bare Rust token use a character literal or a string literal:

```rust
use zst_tokens::{Token, define_tokens};

define_tokens! {
    macro Tok in (crate);
    ! => Bang,
    '(' => LParen,
    ')' => RParen,
    "\r\n" => CrLf,
}

assert_eq!(Tok![!], Bang);
assert_eq!(Tok!['('], LParen);
assert_eq!(Tok!["\r\n"], CrLf);

assert_eq!(Bang::TEXT, "!");
assert_eq!(LParen::TEXT, "(");
assert_eq!(CrLf::TEXT, "\r\n");
```

## Fallbacks

Unknown tokens are a compile error by default. Pass `fallback = other_lookup;`
to forward unmatched tokens to another token map, which is useful for building a
base language and extending it in another module.

```rust
use zst_tokens::define_tokens;

define_tokens! {
    macro Base in (crate);
    if => If,
    else => Else,
}

define_tokens! {
    macro Extended in (crate), fallback = Base;
    for => For,
    while => While,
}
```

## Exporting

Add `#[macro_export]` to make the lookup macro available to other crates. Use an
absolute path for the `in` root so the generated type paths resolve in
downstream crates:

```rust
define_tokens! {
    #[macro_export]
    pub macro Tok in (::my_crate::tokens);
    fn => FnKeyword,
}
```

Within the defining crate, `extern crate self as my_crate;` makes the same path
resolve. Without `#[macro_export]`, `in (crate)` is sufficient.
