use crate::{error::ParseResult, parse::Parse};

/// Collects zero or more successful matches of `T` into `C`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(bound(
        serialize = "C: serde::Serialize",
        deserialize = "C: serde::Deserialize<'de>"
    ))
)]
pub struct Collect<T, C> {
    items: C,
    #[cfg_attr(feature = "serde", serde(skip))]
    _marker: std::marker::PhantomData<T>,
}

impl<T, C> Collect<T, C> {
    /// Returns the collected items.
    pub fn items(&self) -> &C {
        &self.items
    }

    /// Returns the collected items and consumes the wrapper.
    pub fn into_items(self) -> C {
        self.items
    }
}

impl<'a, I, T, C> Parse<'a, I> for Collect<T, C>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
    C: FromIterator<T>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let mut rest = input;

        let iter = std::iter::from_fn(|| match T::parse_with_context(rest, context) {
            Ok((item, new_rest)) => {
                if let Err(err) = crate::collections::ensure_progress(rest, new_rest, "Collect") {
                    return Some(Err(err));
                }
                rest = new_rest;
                Some(Ok(item))
            }
            Err(err) if err.is_fatal() => Some(Err(err)),
            Err(_) => None,
        });

        let items: C = iter.collect::<ParseResult<C>>()?;

        Ok((
            Collect {
                items,
                _marker: std::marker::PhantomData,
            },
            rest,
        ))
    }
}

impl<T, C, U> crate::parse::Unpack<Vec<U>> for Collect<T, C>
where
    C: IntoIterator<Item = T>,
    T: crate::parse::Unpack<U>,
{
    #[inline]
    fn unpack(self) -> Vec<U> {
        self.into_items()
            .into_iter()
            .map(crate::parse::Unpack::unpack)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combinators::Ws;
    use crate::parse::{Parse, Unpack};
    use crate::primitives::prelude::AlphaString;

    #[test]
    fn test_collect() {
        let input = "hello";
        let (result, rest) = Collect::<AlphaString, Vec<AlphaString>>::parse(input).unwrap();
        assert_eq!(
            result.items(),
            &vec![AlphaString {
                value: "hello".to_string()
            }]
        );
        assert_eq!(rest, "");
    }

    #[test]
    fn test_collect_rejects_non_consuming_parser() {
        let result = Collect::<(), Vec<()>>::parse("hello");
        assert!(result.is_err());
    }

    #[test]
    fn test_collect_unpacks_wrapped_items() {
        let (collected, rest) = Collect::<Ws<i64>, Vec<Ws<i64>>>::parse("1 2 3").unwrap();
        let values: Vec<i64> = collected.unpack();
        assert_eq!(values, [1, 2, 3]);
        assert_eq!(rest, "");
    }
}
