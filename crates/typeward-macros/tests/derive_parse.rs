use typeward::prelude::*;
use typeward_macros::Parse;

fn ws_into_inner<T>(value: Ws<T>) -> T {
    value.into_inner()
}

fn non_zero(value: i64) -> Result<std::num::NonZeroI64, &'static str> {
    std::num::NonZeroI64::new(value).ok_or("expected non-zero integer")
}

#[derive(Debug, PartialEq, Parse)]
struct NamedPair {
    left: Ws<i64>,
    right: Ws<Null>,
}

#[derive(Debug, PartialEq, Parse)]
struct TuplePair(Ws<True>, Ws<i64>);

#[derive(Debug, PartialEq, Parse)]
enum Value {
    Null(Ws<Null>),
    Number(Ws<i64>),
    Identifier(Ws<IdentifierString>),
}

#[derive(Debug, PartialEq, Parse)]
enum CompositeValue {
    Pair { left: Ws<True>, value: Ws<i64> },
    Word(Ws<IdentifierString>),
}

#[derive(Debug, PartialEq, Parse)]
struct Wrapped<T>
where
    T: Clone,
{
    inner: Ws<T>,
    end: Ws<Null>,
}

#[derive(Debug, PartialEq, Parse)]
#[parse(crate = typeward)]
struct ExplicitCratePath {
    value: Ws<i64>,
}

#[derive(Debug, PartialEq, Parse)]
#[allow(non_snake_case)]
struct DocStringsAndAttributes {
    /// Docstrings are allowed,
    /// as well as attributes like `#[allow(non_snake_case)]`.
    vAlue: Ws<i64>,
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
struct WsAttributeNamed {
    #[parse(ws)]
    left: i64,
    #[parse(ws)]
    right: Null,
}

#[derive(Debug, PartialEq, Parse)]
struct WsAttributeTuple(#[parse(ws)] True, #[parse(ws)] i64);

#[derive(Debug, PartialEq, Parse)]
enum WsAttributeEnum {
    Pair {
        #[parse(ws)]
        left: True,
        #[parse(ws)]
        value: i64,
    },
    Word(#[parse(ws)] IdentifierString),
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
    value: Ws<i64>,
}

#[test]
fn derive_parse_named_struct_uses_and_semantics() {
    let parsed = parse_complete::<NamedPair>("42 null").unwrap();
    assert_eq!(parsed.left, 42);
    assert_eq!(parsed.right, Null);
}

#[test]
fn derive_parse_tuple_struct_uses_and_semantics() {
    let parsed = parse_complete::<TuplePair>("true 7").unwrap();
    assert_eq!(parsed.0, True);
    assert_eq!(parsed.1, 7);
}

#[test]
fn derive_parse_enum_uses_or_semantics() {
    let number = parse_complete::<Value>("99").unwrap();
    assert!(matches!(number, Value::Number(number) if number == 99));

    let ident = parse_complete::<Value>("name_1").unwrap();
    assert!(matches!(ident, Value::Identifier(value) if value.value == "name_1"));

    let null = parse_complete::<Value>("null").unwrap();
    assert!(matches!(null, Value::Null(_)));
}

#[test]
fn derive_parse_enum_combines_and_and_or() {
    let pair = parse_complete::<CompositeValue>("true 7").unwrap();
    assert!(matches!(pair, CompositeValue::Pair { left: _, value } if value == 7));

    let word = parse_complete::<CompositeValue>("alpha_9").unwrap();
    assert!(matches!(word, CompositeValue::Word(value) if value.value == "alpha_9"));
}

#[test]
fn derive_parse_generic_struct_adds_parse_bounds() {
    let parsed = parse_complete::<Wrapped<i64>>("15 null").unwrap();
    assert_eq!(parsed.inner, 15);
}

#[test]
fn derive_parse_accepts_explicit_crate_attribute() {
    let parsed = parse_complete::<ExplicitCratePath>("5").unwrap();
    assert_eq!(parsed.value, 5);
}

#[test]
fn derive_parse_allows_docstrings_and_attributes() {
    let parsed = parse_complete::<DocStringsAndAttributes>("8").unwrap();
    assert_eq!(parsed.vAlue, 8);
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
fn derive_parse_field_ws_attribute_for_named_struct() {
    let parsed = parse_complete::<WsAttributeNamed>("   42   null").unwrap();
    assert_eq!(parsed.left, 42);
    assert_eq!(parsed.right, Null);
}

#[test]
fn derive_parse_field_ws_attribute_for_tuple_struct() {
    let parsed = parse_complete::<WsAttributeTuple>("   true   7").unwrap();
    assert_eq!(parsed.0, True);
    assert_eq!(parsed.1, 7);
}

#[test]
fn derive_parse_field_ws_attribute_for_enum_variants() {
    let pair = parse_complete::<WsAttributeEnum>("   true   7").unwrap();
    assert!(matches!(pair, WsAttributeEnum::Pair { left: _, value } if value == 7));

    let word = parse_complete::<WsAttributeEnum>("   alpha_9").unwrap();
    assert!(matches!(word, WsAttributeEnum::Word(value) if value.value == "alpha_9"));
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
fn derive_parse_field_from_type_only_is_supported() {
    let parsed = parse_complete::<FromTypeOnlyField>("   5").unwrap();
    assert_eq!(parsed.value, 5);
}

#[derive(Debug, PartialEq, Parse)]
struct IgnorePunct {
    #[parse(ws)]
    left: i64,
    #[parse(punct)]
    _colon: Colon,
    #[parse(ws)]
    right: Null,
}

#[derive(Debug, PartialEq, Parse)]
struct IgnoreType {
    #[parse(ignore)]
    _colon: Ignore<Colon>,
    #[parse(ws)]
    value: i64,
}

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

#[derive(Debug, PartialEq, Parse)]
struct FlagField {
    #[parse(ws)]
    value: i64,
    #[parse(flag(Ws<KwNull>))]
    has_null: bool,
}

#[derive(Debug, PartialEq, Parse)]
struct DefaultField {
    #[parse(ws)]
    value: i64,
    #[parse(ws)]
    #[parse(default)]
    end: Null,
}

#[derive(Debug, PartialEq, Parse)]
#[parse(ws_all)]
struct WsAllFields {
    left: i64,
    right: Null,
}

#[test]
fn derive_parse_punct_and_ignore_attributes() {
    let punct = parse_complete::<IgnorePunct>("1 : null").unwrap();
    assert_eq!(punct.left, 1);
    assert_eq!(punct.right, Null);

    let ignored = parse_complete::<IgnoreType>(": 5").unwrap();
    assert_eq!(ignored.value, 5);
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

#[test]
fn derive_parse_flag_attribute() {
    let with_flag = parse_complete::<FlagField>("1 null").unwrap();
    assert_eq!(with_flag.value, 1);
    assert!(with_flag.has_null);

    let without_flag = parse_complete::<FlagField>("1").unwrap();
    assert_eq!(without_flag.value, 1);
    assert!(!without_flag.has_null);
}

#[test]
fn derive_parse_default_attribute() {
    let with_value = parse_complete::<DefaultField>("1 null").unwrap();
    assert_eq!(with_value.value, 1);
    assert_eq!(with_value.end, Null);

    let without_value = parse_complete::<DefaultField>("1").unwrap();
    assert_eq!(without_value.value, 1);
    assert_eq!(without_value.end, Null);
}

#[derive(Debug, PartialEq, Parse)]
struct CustomDefaultField(#[parse(default = 42)] i64);

#[test]
fn derive_parse_default_attribute_accepts_custom_expression() {
    let with_value = parse_complete::<CustomDefaultField>("5").unwrap();
    assert_eq!(with_value.0, 5);

    let without_value = parse_complete::<CustomDefaultField>("").unwrap();
    assert_eq!(without_value.0, 42);
}

#[derive(Debug, PartialEq, Parse)]
struct NamedAttributeForms {
    #[parse(from = Ws::<i64>, map = ws_into_inner)]
    value: i64,
    #[parse(flag = Ws::<KwNull>)]
    has_null: bool,
}

#[test]
fn derive_parse_accepts_name_value_attribute_forms() {
    let with_flag = parse_complete::<NamedAttributeForms>("5 null").unwrap();
    assert_eq!(with_flag.value, 5);
    assert!(with_flag.has_null);

    let without_flag = parse_complete::<NamedAttributeForms>("5").unwrap();
    assert_eq!(without_flag.value, 5);
    assert!(!without_flag.has_null);
}

#[test]
fn derive_parse_ws_all_attribute() {
    let parsed = parse_complete::<WsAllFields>("   1    null").unwrap();
    assert_eq!(parsed.left, 1);
    assert_eq!(parsed.right, Null);
}

#[derive(Parse)]
#[parse(spanned)]
struct SpannedItem {
    #[parse(ws)]
    value: i64,
    span: typeward::error::SourceSpan,
}

#[test]
fn derive_parse_spanned_captures_struct_span() {
    let parsed = parse_complete::<SpannedItem>("42").unwrap();
    assert_eq!(parsed.value, 42);
    assert_eq!(parsed.span, typeward::error::SourceSpan::new(0, 2));
}
