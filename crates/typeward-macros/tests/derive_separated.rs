use typeward::prelude::*;
use typeward_macros::Parse;

#[derive(Debug, PartialEq, Parse)]
struct SeparatedFields {
    #[parse(separated0(Comma))]
    values: Vec<Ws<i64>>,
    #[parse(ws)]
    end: Null,
}

#[derive(Debug, PartialEq, Parse)]
struct SeparatedOneField {
    #[parse(separated1(Comma))]
    values: Vec<Ws<i64>>,
}

#[derive(Debug, PartialEq)]
struct WrappedValues(Vec<Ws<i64>>);

impl From<Vec<Ws<i64>>> for WrappedValues {
    fn from(values: Vec<Ws<i64>>) -> Self {
        Self(values)
    }
}

#[derive(Debug, PartialEq)]
struct WrappedOneValues(Vec<Ws<i64>>);

impl From<Vec<Ws<i64>>> for WrappedOneValues {
    fn from(values: Vec<Ws<i64>>) -> Self {
        Self(values)
    }
}

#[derive(Debug, PartialEq, Parse)]
struct SeparatedIntoField {
    #[parse(separated0(Comma))]
    values: WrappedValues,
    #[parse(ws)]
    end: Null,
}

#[derive(Debug, PartialEq, Parse)]
struct SeparatedOneIntoField {
    #[parse(separated1(Comma))]
    values: WrappedOneValues,
}

#[derive(Debug, PartialEq)]
struct GenericWrappedValues<T>(Vec<T>);

impl<T> From<Vec<T>> for GenericWrappedValues<T> {
    fn from(values: Vec<T>) -> Self {
        Self(values)
    }
}

#[derive(Debug, PartialEq, Parse)]
struct SeparatedGenericIntoField<T> {
    #[parse(separated0(Comma))]
    values: GenericWrappedValues<T>,
}

#[test]
fn derive_parse_separated_attributes() {
    let parsed = parse_complete::<SeparatedFields>("1, 2, 3 null").unwrap();
    assert_eq!(parsed.values, vec![1, 2, 3]);
    assert_eq!(parsed.end, Null);

    let empty = parse_complete::<SeparatedFields>("null").unwrap();
    assert!(empty.values.is_empty());

    let one = parse_complete::<SeparatedOneField>("7").unwrap();
    assert_eq!(one.values, vec![7]);
    assert!(parse_complete::<SeparatedOneField>("").is_err());
}

#[test]
fn derive_parse_separated_attributes_accept_from_vec_fields() {
    let parsed = parse_complete::<SeparatedIntoField>("1, 2, 3 null").unwrap();
    assert_eq!(
        parsed.values,
        WrappedValues(vec![Ws::new(1), Ws::new(2), Ws::new(3)])
    );
    assert_eq!(parsed.end, Null);

    let empty = parse_complete::<SeparatedIntoField>("null").unwrap();
    assert_eq!(empty.values, WrappedValues(Vec::new()));

    let one = parse_complete::<SeparatedOneIntoField>("7").unwrap();
    assert_eq!(one.values, WrappedOneValues(vec![Ws::new(7)]));
    assert!(parse_complete::<SeparatedOneIntoField>("").is_err());

    let generic = parse_complete::<SeparatedGenericIntoField<Ws<i64>>>("1, 2, 3").unwrap();
    assert_eq!(
        generic.values,
        GenericWrappedValues(vec![Ws::new(1), Ws::new(2), Ws::new(3)])
    );
}
