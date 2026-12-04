use typeward::prelude::*;
use typeward_macros::Parse;

fn ws_into_inner<T>(value: Ws<T>) -> T {
    value.into_inner()
}

fn non_zero(value: i64) -> Result<std::num::NonZeroI64, &'static str> {
    std::num::NonZeroI64::new(value).ok_or("expected non-zero integer")
}

#[derive(Debug, PartialEq)]
struct NonParseString(String);

#[derive(Debug, PartialEq, Parse)]
struct MappedFields {
    #[parse(from(Ws<String>, |ws| NonParseString(ws.into_inner())))]
    word: NonParseString,
    #[parse(from(Ws<i64>, ws_into_inner))]
    number: i64,
}

#[derive(Debug, PartialEq, Parse)]
enum MappedValue {
    Number(#[parse(from(Ws<i64>, |ws| ws.into_inner()))] i64),
    Word(#[parse(from(Ws<String>, |ws| NonParseString(ws.into_inner())))] NonParseString),
}

#[derive(Debug, PartialEq, Parse)]
struct WithGeneric<T>
// where
//     T: Parse,
{
    value: Ws<T>,
}

#[derive(Debug, PartialEq, Parse)]
struct MapOnlyField {
    #[parse(map(|value: i64| value + 1))]
    value: i64,
}

#[derive(Debug, PartialEq, Parse)]
struct TryMappedField {
    #[parse(from(i64), try_map(non_zero))]
    value: std::num::NonZeroI64,
}

#[derive(Debug, PartialEq, Parse)]
struct MapperPipelineField {
    #[parse(from(Ws<String>), map(|ws| ws.into_inner()), map(NonParseString))]
    value: NonParseString,
}

#[derive(Debug, PartialEq, Parse)]
struct FromTypeOnlyField {
    #[parse(from(Ws<i64>))]
    value: i64,
}

#[derive(Debug, PartialEq, Parse)]
struct FromTypeWithDefaultField {
    #[parse(from(Ws<i64>), default)]
    value: i64,
}

#[derive(Debug, PartialEq, Parse)]
struct FromTypeWithDefaultExprField {
    #[parse(from(Ws<i64>), default = 99)]
    value: i64,
}

type BracketedNumbers = Ws<BracketedList<Ws<i64>, Ws<Comma>>>;

#[derive(Debug, PartialEq, Parse)]
struct UnpackedListField {
    #[parse(from(BracketedNumbers))]
    values: Vec<i64>,
}

#[derive(Debug, PartialEq, Parse)]
struct UnpackedListWithDefaultField {
    #[parse(from(BracketedNumbers), default)]
    values: Vec<i64>,
}

#[derive(Debug, PartialEq, Parse)]
struct UnpackedIdentifierField {
    #[parse(from(Ws<Identifier>))]
    name: String,
}

#[derive(Debug, PartialEq, Parse)]
struct DerivedIdentity(i64);

#[derive(Debug, PartialEq, Parse)]
struct UsesDerivedIdentity {
    #[parse(from(Ws<DerivedIdentity>))]
    value: DerivedIdentity,
}

#[test]
fn derive_parse_field_from_attribute_supports_closure_and_function_mappers() {
    let parsed = parse_complete::<MappedFields>("   hello  42").unwrap();
    assert_eq!(parsed.word, NonParseString("hello".into()));
    assert_eq!(parsed.number, 42);
}

#[test]
fn derive_parse_field_from_attribute_works_for_enum_variants() {
    let word = parse_complete::<MappedValue>("   alpha").unwrap();
    assert!(matches!(word, MappedValue::Word(value) if value == NonParseString("alpha".into())));

    let number = parse_complete::<MappedValue>("   11").unwrap();
    assert!(matches!(number, MappedValue::Number(value) if value == 11));
}

#[test]
fn derive_parse_with_generic_field_from_attribute() {
    let parsed = parse_complete::<WithGeneric<Ws<String>>>("   hello").unwrap();
    assert_eq!(*parsed.value.into_inner(), "hello");
}

#[test]
fn derive_parse_field_map_attribute_applies_post_parse_transform() {
    let parsed = parse_complete::<MapOnlyField>("41").unwrap();
    assert_eq!(parsed.value, 42);
}

#[test]
fn derive_parse_field_try_map_attribute_supports_fallible_transform() {
    let parsed = parse_complete::<TryMappedField>("7").unwrap();
    assert_eq!(parsed.value.get(), 7);

    let err = parse_complete::<TryMappedField>("0").unwrap_err();
    assert!(err.to_string().contains("expected non-zero integer"));
}

#[test]
fn derive_parse_field_map_pipeline_supports_composition() {
    let parsed = parse_complete::<MapperPipelineField>("  hello").unwrap();
    assert_eq!(parsed.value, NonParseString("hello".into()));
}

#[test]
fn derive_parse_field_from_type_only_unpacks_parser_output() {
    let parsed = parse_complete::<FromTypeOnlyField>("   5").unwrap();
    assert_eq!(parsed.value, 5);
}

#[test]
fn derive_parse_field_from_with_default_unpacks_parser_output() {
    let parsed = parse_complete::<FromTypeWithDefaultField>("").unwrap();
    assert_eq!(parsed.value, 0);

    let parsed = parse_complete::<FromTypeWithDefaultField>("   5").unwrap();
    assert_eq!(parsed.value, 5);
}

#[test]
fn derive_parse_field_from_with_default_expr_unpacks_parser_output() {
    let parsed = parse_complete::<FromTypeWithDefaultExprField>("").unwrap();
    assert_eq!(parsed.value, 99);

    let parsed = parse_complete::<FromTypeWithDefaultExprField>("   5").unwrap();
    assert_eq!(parsed.value, 5);
}

#[test]
fn derive_parse_field_from_type_only_unpacks_collections() {
    let parsed = parse_complete::<UnpackedListField>(" [1, 2, 3]").unwrap();
    assert_eq!(parsed.values, [1, 2, 3]);
}

#[test]
fn derive_parse_field_from_with_default_unpacks_collections() {
    let parsed = parse_complete::<UnpackedListWithDefaultField>("").unwrap();
    assert!(parsed.values.is_empty());

    let parsed = parse_complete::<UnpackedListWithDefaultField>(" [1, 2, 3]").unwrap();
    assert_eq!(parsed.values, [1, 2, 3]);
}

#[test]
fn derive_parse_field_from_type_only_unpacks_filtered_strings() {
    let parsed = parse_complete::<UnpackedIdentifierField>("  name").unwrap();
    assert_eq!(parsed.name, "name");
}

#[test]
fn derive_parse_implements_unpackable_for_derived_types() {
    let parsed = parse_complete::<UsesDerivedIdentity>("  7").unwrap();
    assert_eq!(parsed.value, DerivedIdentity(7));
}
