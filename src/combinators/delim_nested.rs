use crate::{
    combinators::separated::Separated0,
    error::{ParseError, ParseResult, SourceSpan},
    input::Input,
    literals::{LBrace, LBracket, LParen, RBrace, RBracket, RParen},
    parse::{Parse, ParseOffsetInput, current_parse_offset},
    token::Token,
};

/// A combinator for parsing nested delimiters, like parentheses, brackets, or braces.
///
/// This combinator handles balanced delimiters and allows the inner content to contain
/// nested occurrences of the same delimiters. For example, it can parse `((42))` (with [`Parenthesized`]) as a parenthesized integer,
/// or `[a[b]c]` as a bracketed string (with [`Bracketed`]), correctly handling the nesting structure.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DelimNested<Left, Right, Inner> {
    pub left: Left,
    pub inner: Inner,
    pub right: Right,
}

impl<Left, Right, Inner> DelimNested<Left, Right, Inner> {
    pub fn map_inner<NewInner>(
        self,
        f: impl FnOnce(Inner) -> NewInner,
    ) -> DelimNested<Left, Right, NewInner> {
        DelimNested {
            left: self.left,
            inner: f(self.inner),
            right: self.right,
        }
    }

    pub fn into_inner(self) -> Inner {
        self.inner
    }

    pub fn inner(&self) -> &Inner {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut Inner {
        &mut self.inner
    }
}

/// Parenthesized content, e.g. `(content)`
pub type Parenthesized<I> = DelimNested<LParen, RParen, I>;
/// Bracketed content, e.g. `[content]`
pub type Bracketed<I> = DelimNested<LBracket, RBracket, I>;
/// Braced content, e.g. `{content}`
pub type Braced<I> = DelimNested<LBrace, RBrace, I>;

/// Parenthesized list content, e.g. `(a, b, c)`.
pub type ParenthesizedList<T, S> = Parenthesized<Separated0<T, S>>;
/// Bracketed list content, e.g. `[a, b, c]`.
pub type BracketedList<T, S> = Bracketed<Separated0<T, S>>;
/// Braced list content, e.g. `{a, b, c}`.
pub type BracedList<T, S> = Braced<Separated0<T, S>>;

const fn equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut i = 0;
    while i < left.len() {
        if left[i] != right[i] {
            return false;
        }
        i += 1;
    }
    true
}

fn distance_between<'a, I>(start: I, end: I) -> usize
where
    I: Input<'a>,
{
    match (start.position(), end.position()) {
        (Some(start), Some(end)) => end.saturating_sub(start),
        _ => start.input_len().saturating_sub(end.input_len()),
    }
}

impl<'a, I, Left, Right, Inner> Parse<'a, I> for DelimNested<Left, Right, Inner>
where
    I: ParseOffsetInput<'a>,
    Left: Token + Parse<'a, I>,
    Right: Token + Parse<'a, I>,
    Inner: Parse<'a, I>,
{
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        const {
            assert!(!Left::TEXT.is_empty(), "Left delimiter must be non-empty");
            assert!(!Right::TEXT.is_empty(), "Right delimiter must be non-empty");
            assert!(
                !equal(Left::TEXT.as_bytes(), Right::TEXT.as_bytes()),
                "Left and Right delimiters must not be identical"
            );
        }

        let (left, mut cursor) = Left::parse_with_context(input, context)?;
        let inner_start = cursor;
        let mut depth = 1usize;
        let close_start = loop {
            let next_left = cursor.find(Left::TEXT)?;
            let next_right = cursor.find(Right::TEXT)?;

            if let (Some(left_at), Some(right_at)) = (next_left, next_right) {
                let left_dist = distance_between(cursor, left_at);
                let right_dist = distance_between(cursor, right_at);

                if left_dist < right_dist
                    || (left_dist == right_dist && Left::TEXT.len() > Right::TEXT.len())
                {
                    let (_, rest) = Left::parse_with_context(left_at, context)?;
                    depth += 1;
                    cursor = rest;
                    continue;
                }

                if depth == 1 {
                    break right_at;
                }

                let (_, rest) = Right::parse_with_context(right_at, context)?;
                depth -= 1;
                cursor = rest;
                continue;
            }

            if let Some(left_at) = next_left {
                let (_, rest) = Left::parse_with_context(left_at, context)?;
                depth += 1;
                cursor = rest;
                continue;
            }

            if let Some(right_at) = next_right {
                if depth == 1 {
                    break right_at;
                }

                let (_, rest) = Right::parse_with_context(right_at, context)?;
                depth -= 1;
                cursor = rest;
                continue;
            }

            // Neither delimiter remains; the opening left is unmatched.
            let start = current_parse_offset(context, input);
            return Err(ParseError::custom(format!(
                "unbalanced nested delimiter: missing `{}` to close `{}`",
                Right::TEXT,
                Left::TEXT,
            ))
            .with_span(start));
        };

        let inner_input = inner_start.slice_to(close_start)?;
        let (inner, inner_rest) = Inner::parse_with_context(inner_input, context)?;
        let inner_rest = inner_rest.try_trim_start()?;

        if !inner_rest.try_is_empty()? {
            let start = current_parse_offset(context, inner_rest);
            let end = inner_rest
                .remaining_len()
                .map_or(start, |len| start.saturating_add(len));
            let span = SourceSpan::new(start, end);
            let preview = crate::error::preview_input(
                inner_rest.display().as_ref(),
                crate::error::DEFAULT_INPUT_PREVIEW,
            );
            return Err(ParseError::custom(format!(
                "unexpected trailing input inside nested delimiter: '{preview}'"
            ))
            .with_span(span));
        }

        let (right, remaining) = Right::parse_with_context(close_start, context)?;
        Ok((DelimNested { left, inner, right }, remaining))
    }
}

impl<Left, Right, Inner, U> crate::parse::Unpack<U> for DelimNested<Left, Right, Inner>
where
    Inner: crate::parse::Unpack<U>,
{
    #[inline]
    fn unpack(self) -> U {
        crate::parse::Unpack::unpack(self.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        literals::*,
        parse::{Parse, parse_complete},
    };

    use super::{BracedList, DelimNested};

    #[test]
    fn nested_parses_balanced_parentheses() {
        let (parsed, rest) = DelimNested::<LParen, RParen, i64>::parse("(42)tail").unwrap();
        assert_eq!(parsed.inner, 42);
        assert_eq!(rest, "tail");
    }

    #[test]
    fn nested_parses_inner_with_nested_delimiters() {
        let (parsed, rest) = DelimNested::<LParen, RParen, String>::parse("(a(b)c)tail").unwrap();
        assert_eq!(parsed.inner, "a(b)c");
        assert_eq!(rest, "tail");
    }

    #[test]
    fn nested_rejects_unbalanced_input() {
        let result = DelimNested::<LParen, RParen, String>::parse("(a(b)c");
        assert!(result.is_err());
    }

    #[test]
    fn nested_rejects_partial_inner_match() {
        let err = parse_complete::<DelimNested<LParen, RParen, i64>>("(42abc)").unwrap_err();
        assert_eq!(err.span(), Some(crate::error::SourceSpan::new(3, 6)));
        assert!(
            err.to_string()
                .contains("unexpected trailing input inside nested delimiter")
        );
    }

    #[test]
    fn braced_list_alias_parses_items_and_trailing_comma() {
        let (parsed, rest) =
            BracedList::<i64, crate::combinators::ignore::Trim<Comma>>::parse("{1, 2, 3,}")
                .unwrap();
        assert_eq!(parsed.inner.items(), &[1, 2, 3]);
        assert_eq!(rest, "");
    }
}
