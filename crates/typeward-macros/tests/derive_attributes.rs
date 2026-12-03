use typeward::prelude::*;
use typeward_macros::Parse;

fn ws_into_inner<T>(value: Ws<T>) -> T {
    value.into_inner()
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
