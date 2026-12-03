use typeward::prelude::*;
use typeward_macros::Parse;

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
