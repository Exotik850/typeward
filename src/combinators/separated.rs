use crate::{
    combinators::ignore::Trim, error::ParseResult, literals::Comma, parse::Parse, prelude::Or,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeparatedIterState {
    First,
    Item,
    Separator,
    Done,
}

/// Iterator over alternating item and separator matches.
#[derive(Debug)]
pub struct SeparatedIter<'a, I, T, S> {
    input: I,
    context: &'a mut crate::parse::ParseOffsetContext,
    state: SeparatedIterState,
    _marker: std::marker::PhantomData<(T, S)>,
}

impl<'a, I, T, S> SeparatedIter<'a, I, T, S> {
    /// Creates a separated parser iterator.
    pub fn new(input: I, context: &'a mut crate::parse::ParseOffsetContext) -> Self {
        Self {
            input,
            context,
            state: SeparatedIterState::First,
            _marker: std::marker::PhantomData,
        }
    }
}

impl<'input, I, T, S> Iterator for SeparatedIter<'_, I, T, S>
where
    I: crate::input::Input<'input>,
    T: Parse<'input, I>,
    S: Parse<'input, I>,
{
    type Item = ParseResult<Or<Or<T, S>, I>>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.state {
            SeparatedIterState::First | SeparatedIterState::Item => {
                let parsing_first_item = self.state == SeparatedIterState::First;
                match T::parse_with_context(self.input, self.context) {
                    Ok((item, rest)) => {
                        if let Err(e) =
                            crate::collections::ensure_progress(self.input, rest, "SeparatedIter")
                        {
                            return Some(Err(e));
                        }
                        self.input = rest;
                        self.state = SeparatedIterState::Separator;
                        Some(Ok(Or::Left(Or::Left(item))))
                    }
                    Err(err) if err.is_fatal() => Some(Err(err)),
                    Err(_) if parsing_first_item => None,
                    Err(_) => {
                        self.state = SeparatedIterState::Done;
                        Some(Ok(Or::Right(self.input)))
                    }
                }
            }
            SeparatedIterState::Separator => {
                match S::parse_with_context(self.input, self.context) {
                    Ok((sep, rest)) => {
                        if let Err(e) =
                            crate::collections::ensure_progress(self.input, rest, "SeparatedIter")
                        {
                            return Some(Err(e));
                        }
                        self.input = rest;
                        self.state = SeparatedIterState::Item;
                        Some(Ok(Or::Left(Or::Right(sep))))
                    }
                    Err(err) if err.is_fatal() => Some(Err(err)),
                    Err(_) => {
                        self.state = SeparatedIterState::Done;
                        Some(Ok(Or::Right(self.input)))
                    }
                }
            }
            SeparatedIterState::Done => None,
        }
    }
}

macro_rules! separated_type {
    ($(#[$attr:meta])* $name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        /// A parser that matches a sequence of `T` separated by `S`.
        ///
        $(#[$attr])*
        pub struct $name<T, S> {
            /// Parsed items.
            pub items: Vec<T>,
            /// Parsed separators between items.
            pub separators: Vec<S>,
        }

        impl<T, S> $name<T, S> {
            /// Creates a separated result from items and separators.
            #[must_use]
            pub fn new(items: Vec<T>, separators: Vec<S>) -> Self {
                Self { items, separators }
            }
            /// Returns the parsed items.
            #[must_use]
            pub fn items(&self) -> &[T] {
                &self.items
            }
            /// Returns the parsed separators.
            #[must_use]
            pub fn separators(&self) -> &[S] {
                &self.separators
            }
            /// Returns the parsed items and consumes the wrapper.
            #[must_use]
            pub fn into_items(self) -> Vec<T> {
                self.items
            }
            /// Returns the parsed separators and consumes the wrapper.
            #[must_use]
            pub fn into_separators(self) -> Vec<S> {
                self.separators
            }
            /// Splits the result into items and separators.
            #[must_use]
            pub fn into_parts(self) -> (Vec<T>, Vec<S>) {
                (self.items, self.separators)
            }
            /// Zips the items and separators into an iterator of pairs.
            #[must_use]
            pub fn zip(self) -> impl Iterator<Item = (T, Option<S>)> {
                let mut items = self.items.into_iter();
                let mut separators = self.separators.into_iter();
                std::iter::from_fn(move || {
                    let item = items.next()?;
                    let separator = separators.next();
                    Some((item, separator))
                })
            }
        }
    };
}

separated_type!(Separated);

impl<'a, I, T, S> Parse<'a, I> for Separated<T, S>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
    S: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let (Separated0 { items, separators }, input) =
            Separated0::<T, S>::parse_with_context(input, context)?;
        if items.is_empty() {
            return Err(crate::error::ParseError::custom(
                "Separated: expected at least one item",
            ));
        }
        Ok((Separated { items, separators }, input))
    }
}

/// Parses one or more items separated by commas with optional surrounding whitespace.
pub type CommaSeparated<T> = Separated<T, Trim<Comma>>;

separated_type!(
    /// Allows trailing separators, and can match an empty sequence.
    Separated0
);

impl<'a, I, T, S> Parse<'a, I> for Separated0<T, S>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
    S: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let mut items = Vec::new();
        let mut separators = Vec::new();
        for result in SeparatedIter::new(input, context) {
            match result {
                Ok(Or::Left(Or::Left(item))) => items.push(item),
                Ok(Or::Left(Or::Right(sep))) => separators.push(sep),
                Ok(Or::Right(rest)) => {
                    return Ok((Separated0 { items, separators }, rest));
                }
                Err(err) => return Err(err),
            }
        }
        Ok((Separated0 { items, separators }, input))
    }
}

pub type CommaSeparated0<T> = Separated0<T, Trim<Comma>>;

separated_type!(
    /// does not allow trailing separators.
    SeparatedExact
);

impl<'a, I, T, S> Parse<'a, I> for SeparatedExact<T, S>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
    S: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let (Separated0 { items, separators }, input) =
            Separated0::<T, S>::parse_with_context(input, context)?;
        if items.is_empty() {
            return Err(crate::error::ParseError::custom(
                "SeparatedExact: expected at least one item",
            ));
        }
        if items.len() != separators.len() + 1 {
            return Err(crate::error::ParseError::custom(
                "SeparatedExact: expected no trailing separator",
            ));
        }
        Ok((SeparatedExact { items, separators }, input))
    }
}

separated_type!(
    /// Does not allow trailing separators, and can match an empty sequence.
    SeparatedExact0
);

impl<'a, I, T, S> Parse<'a, I> for SeparatedExact0<T, S>
where
    I: crate::input::Input<'a>,
    T: Parse<'a, I>,
    S: Parse<'a, I>,
{
    #[inline]
    fn parse_with_context(
        input: I,
        context: &mut crate::parse::ParseOffsetContext,
    ) -> ParseResult<(Self, I)> {
        let (Separated0 { items, separators }, input) =
            Separated0::<T, S>::parse_with_context(input, context)?;
        if items.len() != separators.len() + 1 && !items.is_empty() {
            return Err(crate::error::ParseError::custom(
                "SeparatedExact0: expected no trailing separator",
            ));
        }
        Ok((SeparatedExact0 { items, separators }, input))
    }
}

macro_rules! impl_unpack_separated {
    ($($ty:ident),+ $(,)?) => {
        $(
            impl<T, S, U> crate::parse::Unpack<Vec<U>> for $ty<T, S>
            where
                T: crate::parse::Unpack<U>,
            {
                #[inline]
                fn unpack(self) -> Vec<U> {
                    self.into_items()
                        .into_iter()
                        .map(|item| crate::parse::Unpack::unpack(item))
                        .collect()
                }
            }
        )+
    };
}

impl_unpack_separated!(Separated, Separated0, SeparatedExact, SeparatedExact0);

#[cfg(test)]
mod tests {
    use crate::{parse::Parse, primitives::filtered::AlphaString};

    use super::*;

    #[test]
    fn separated_parses_items_and_separators() {
        let (result, rest) = CommaSeparated::<AlphaString>::parse("a, b, c;").unwrap();
        assert_eq!(result.items().len(), 3);
        assert_eq!(result.separators().len(), 2);
        assert_eq!(rest, ";");
    }

    #[test]
    fn separated_rejects_non_consuming_item() {
        let result = Separated::<(), char>::parse("abc");
        assert!(result.is_err());
    }

    #[test]
    fn separated_rejects_non_consuming_separator() {
        let result = Separated::<char, ()>::parse("abc");
        assert!(result.is_err());
    }

    #[test]
    fn separated0_parses_empty_sequence() {
        let (result, rest) = Separated0::<AlphaString, Comma>::parse(";").unwrap();
        assert!(result.items().is_empty());
        assert!(result.separators().is_empty());
        assert_eq!(rest, ";");
    }

    #[test]
    fn separated0_parses_non_empty_sequence() {
        let (result, rest) = Separated0::<AlphaString, Comma>::parse("a,b,c;").unwrap();
        assert_eq!(result.items().len(), 3);
        assert_eq!(result.separators().len(), 2);
        assert_eq!(rest, ";");
    }

    #[test]
    fn separated0_parses_trailing_separator() {
        let (result, rest) = Separated0::<AlphaString, Comma>::parse("a,b,c,;").unwrap();
        assert_eq!(result.items().len(), 3);
        assert_eq!(result.separators().len(), 3);
        assert_eq!(rest, ";");
    }

    #[test]
    fn separated_zip_works() {
        let (result, rest) = CommaSeparated::<AlphaString>::parse("a,b,c;").unwrap();
        let zipped: Vec<_> = result.zip().collect();
        assert_eq!(zipped.len(), 3);
        assert!(matches!(&zipped[0], (s, Some(_)) if *s == "a"));
        assert!(matches!(&zipped[1], (s, Some(_)) if *s == "b"));
        assert!(matches!(&zipped[2], (s, None) if *s == "c"));
        assert_eq!(rest, ";");
        assert_eq!(rest, ";");
    }
}
