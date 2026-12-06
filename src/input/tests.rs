use std::borrow::Cow;

use crate::input::BorrowInput;

use super::{Input, ReadInput};

#[test]
fn bytes_take_while() {
    let input: &[u8] = b"abc123";
    let (alpha, rest) = input.take_while(char::is_alphabetic).unwrap();
    assert_eq!(alpha, Cow::Borrowed("abc"));
    assert_eq!(rest, b"123");
}

#[test]
fn str_take_while() {
    let input = "abc123";
    let (alpha, rest) = input.take_while(char::is_alphabetic).unwrap();
    assert_eq!(alpha, Cow::Borrowed("abc"));
    assert_eq!(rest, "123");
}

#[test]
fn read_input_take_while() {
    let input = ReadInput::new(b"abc123");
    let (alpha, rest) = input.take_while(char::is_alphabetic).unwrap();
    assert_eq!(alpha, Cow::Borrowed("abc"));
    assert_eq!(rest.as_bytes(), b"123");
}

#[test]
fn string_deref_supports_borrowed_take_while() {
    let input = String::from("abc123");
    let (matched, rest) = input.take_while_borrowed(char::is_alphabetic).unwrap();
    assert_eq!(matched, "abc");
    assert_eq!(rest, "123");
}

#[test]
fn take_while_stops_at_zero_width_pattern_matches() {
    let input = "abc123";
    let (matched, rest) = input.take_while("").unwrap();
    assert!(matched.is_empty());
    assert_eq!(rest, input);
}

#[test]
fn take_while1_requires_a_non_empty_match() {
    let input = "abc123";
    let (alpha, rest) = input.take_while1(char::is_alphabetic).unwrap();
    assert_eq!(alpha, Cow::Borrowed("abc"));
    assert_eq!(rest, "123");

    assert!(input.take_while1(char::is_numeric).is_err());
}

#[test]
fn take_till1_requires_a_non_empty_prefix() {
    let input = "abc123";
    let (alpha, rest) = input.take_till1(char::is_numeric).unwrap();
    assert_eq!(alpha, Cow::Borrowed("abc"));
    assert_eq!(rest, "123");

    assert!(input.take_till1(char::is_alphabetic).is_err());
}

#[test]
fn slice_to_accepts_suffixes_and_rejects_unrelated_input() {
    let input = "abcdef";
    let end = &input[3..];
    assert_eq!(input.slice_to(end).unwrap(), "abc");
    assert!(input.slice_to("xyz").is_err());

    let bytes: &[u8] = b"abcdef";
    let end = &bytes[3..];
    assert_eq!(bytes.slice_to(end).unwrap(), b"abc");
    assert!(bytes.slice_to(b"xyz").is_err());

    let input = ReadInput::new(b"abcdef");
    let end = ReadInput::new(&input.as_bytes()[3..]);
    assert_eq!(input.slice_to(end).unwrap().as_bytes(), b"abc");
    assert!(input.slice_to(ReadInput::new(b"xyz")).is_err());
}

#[test]
fn take_char1_reports_end_of_input() {
    let (ch, rest) = "abc".take_char1().unwrap();
    assert_eq!(ch, 'a');
    assert_eq!(rest, "bc");
    assert_eq!(
        "".take_char1().unwrap_err(),
        crate::error::ParseError::UnexpectedEOF
    );
}

#[test]
fn trim_start_uses_unicode_whitespace_for_all_text_inputs() {
    let text = "\u{2003}\t abc";
    assert_eq!(text.trim_start(), "abc");

    let bytes = text.as_bytes();
    assert_eq!(bytes.trim_start(), b"abc");

    let input = ReadInput::new(bytes);
    assert_eq!(input.trim_start().as_bytes(), b"abc");
}

#[test]
fn trim_start_leaves_invalid_byte_prefix_untouched() {
    let bytes: &[u8] = &[0xFF, b' '];
    assert_eq!(bytes.trim_start(), bytes);

    let input = ReadInput::new(bytes);
    assert_eq!(input.trim_start().as_bytes(), bytes);
}

#[test]
fn trim_start_stops_at_invalid_byte_after_whitespace() {
    let bytes: &[u8] = &[b' ', 0xFF, b'a'];
    assert_eq!(bytes.trim_start(), &bytes[1..]);

    let input = ReadInput::new(bytes);
    assert_eq!(input.trim_start().as_bytes(), &bytes[1..]);
}

#[test]
fn byte_input_take_char_ignores_invalid_trailing_bytes() {
    let bytes: &[u8] = b"a\xFF";
    let (ch, rest) = bytes.take_char().unwrap().unwrap();
    assert_eq!(ch, 'a');
    assert_eq!(rest, b"\xFF");

    let input = ReadInput::new(bytes);
    let (ch, rest) = input.take_char().unwrap().unwrap();
    assert_eq!(ch, 'a');
    assert_eq!(rest.as_bytes(), b"\xFF");
}

#[test]
fn byte_input_take_while_stops_at_invalid_bytes() {
    let bytes: &[u8] = b"abc\xFF";
    let (matched, rest) = bytes.take_while(char::is_alphabetic).unwrap();
    assert_eq!(matched, "abc");
    assert_eq!(rest, b"\xFF");

    let input = ReadInput::new(bytes);
    let (matched, rest) = input.take_while(char::is_alphabetic).unwrap();
    assert_eq!(matched, "abc");
    assert_eq!(rest.as_bytes(), b"\xFF");
}

#[test]
fn byte_input_find_searches_the_valid_prefix_only() {
    let bytes: &[u8] = b"abc\xFFdef";
    assert_eq!(bytes.find("bc").unwrap(), Some(&bytes[1..]));
    assert_eq!(bytes.find("def").unwrap(), None);
}

#[test]
fn byte_input_rejects_invalid_or_truncated_leading_char() {
    let invalid: &[u8] = &[0xFF];
    assert!(invalid.take_char().unwrap_err().is_fatal());

    let truncated: &[u8] = &[0xC3];
    assert!(truncated.take_char().unwrap_err().is_fatal());
}

#[test]
fn position_tracks_suffixes() {
    let input = "abcdef";
    let rest = &input[3..];
    assert_eq!(input.position(), Some(input.as_ptr() as usize));
    assert_eq!(rest.position(), Some(rest.as_ptr() as usize));
    assert_eq!(input.remaining_len(), Some(6));
    assert_eq!(rest.remaining_len(), Some(3));
}
