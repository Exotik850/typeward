use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::io::{IoSliceMut, Read};

use stable_pattern::Pattern;

use super::{Input, shared};
use crate::error::{ParseError, ParseResult};

/// A buffered streaming source that can produce copyable parse cursors.
///
/// This type owns the underlying reader and a fixed-size replay window of `N`
/// bytes. Call [`Self::as_input`] to obtain a lightweight, copyable input
/// cursor suitable for parser execution.
///
/// Matches produced from this input are always owned (`Cow::Owned`) so they do
/// not outlive mutable stream buffering. Use a replay window large enough for
/// any backtracking your grammar performs; exceeding it produces a fatal error.
///
/// # Example
///
/// ```
/// use std::io::Cursor;
/// use typeward::input::ReadInputStream;
/// use typeward::prelude::*;
///
/// let source = ReadInputStream::<_, 8>::new(Cursor::new("hello world"));
/// let (value, rest): (String, _) =
///     Parse::parse(source.as_input()).unwrap();
///
/// assert_eq!(value, "hello");
/// let remaining: String = rest.take_while(|_: char| true)?.0.into_owned();
/// assert_eq!(remaining, " world");
/// # Ok::<(), typeward::error::ParseError>(())
/// ```
#[derive(Debug)]
pub struct ReadInputStream<R, const N: usize> {
    reader: RefCell<R>,
    buf: RefCell<[u8; N]>,
    window_start: Cell<usize>,
    window_len: Cell<usize>,
    eof: Cell<bool>,
}

impl<R, const N: usize> ReadInputStream<R, N>
where
    R: Read,
{
    /// Creates a streaming input with an `N`-byte replay window.
    #[must_use]
    pub fn new(reader: R) -> Self {
        const {
            assert!(N > 0, "ReadInputStream requires a non-zero buffer size");
        }
        Self {
            reader: RefCell::new(reader),
            buf: RefCell::new([0_u8; N]),
            window_start: Cell::new(0),
            window_len: Cell::new(0),
            eof: Cell::new(false),
        }
    }

    /// Returns a copyable parser cursor over this stream.
    #[must_use]
    pub fn as_input(&self) -> ReadInputStreamInput<'_, R, N> {
        ReadInputStreamInput {
            stream: self,
            start: 0,
            end: None,
        }
    }

    fn replay_error() -> ParseError {
        ParseError::fatal(format!(
            "stream backtracking exceeded the {N}-byte replay window"
        ))
    }

    fn loaded_end(&self) -> usize {
        self.window_start
            .get()
            .saturating_add(self.window_len.get())
    }

    fn read_into_window(&self) -> ParseResult<usize> {
        let start = self.window_start.get();
        let len = self.window_len.get();
        let tail = (start + len) % N;
        let writable = if len < N { N - len } else { N };

        let mut reader = self.reader.borrow_mut();
        let mut buf = self.buf.borrow_mut();

        let first_len = writable.min(N - tail);
        let second_len = writable - first_len;

        let bytes_read = loop {
            let result = if second_len == 0 {
                reader.read(&mut buf[tail..tail + first_len])
            } else {
                let (left, right) = buf.split_at_mut(tail);
                let mut slices = [
                    IoSliceMut::new(&mut right[..first_len]),
                    IoSliceMut::new(&mut left[..second_len]),
                ];
                reader.read_vectored(&mut slices)
            };

            match result {
                Ok(read) => break read,
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                Err(err) => {
                    return Err(ParseError::fatal(format!("stream read error: {err}")));
                }
            }
        };

        if bytes_read == 0 {
            self.eof.set(true);
            return Ok(0);
        }

        if len < N {
            self.window_len.set(len + bytes_read);
        } else {
            self.window_start.set(start + bytes_read);
        }

        Ok(bytes_read)
    }

    fn ensure_loaded(&self, absolute: usize) -> ParseResult<bool> {
        if absolute < self.window_start.get() {
            return Err(Self::replay_error());
        }

        while absolute >= self.loaded_end() {
            if self.eof.get() {
                return Ok(false);
            }

            if self.read_into_window()? == 0 {
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn byte_at(&self, absolute: usize) -> ParseResult<Option<u8>> {
        if !self.ensure_loaded(absolute)? {
            return Ok(None);
        }

        let start = self.window_start.get();
        let len = self.window_len.get();
        let rel = absolute.saturating_sub(start);
        if rel >= len {
            return Ok(None);
        }

        Ok(Some(self.buf.borrow()[absolute % N]))
    }

    fn collect_segment_bytes(&self, from: usize) -> ParseResult<Vec<u8>> {
        if from < self.window_start.get() {
            return Err(Self::replay_error());
        }

        let mut out = Vec::new();
        let mut pos = from;
        while let Some(byte) = self.byte_at(pos)? {
            out.push(byte);
            pos = pos.saturating_add(1);
        }

        Ok(out)
    }

    fn collect_bounded(&self, start: usize, end: usize) -> ParseResult<Vec<u8>> {
        if start > end {
            return Err(ParseError::fatal(
                "invalid stream bounds while resolving input segment",
            ));
        }

        if start < self.window_start.get() {
            return Err(Self::replay_error());
        }

        let mut out = Vec::with_capacity(end - start);
        for pos in start..end {
            match self.byte_at(pos)? {
                Some(byte) => out.push(byte),
                None => {
                    return Err(ParseError::fatal(
                        "invalid stream bounds while resolving input segment",
                    ));
                }
            }
        }

        Ok(out)
    }
}

/// Copyable parse cursor over a [`ReadInputStream`].
///
/// The cursor tracks an absolute start offset and an optional exclusive end
/// bound. Bounds are used to represent `slice_to` results without borrowing.
#[derive(Debug)]
pub struct ReadInputStreamInput<'a, R, const N: usize> {
    stream: &'a ReadInputStream<R, N>,
    start: usize,
    end: Option<usize>,
}

impl<R, const N: usize> Clone for ReadInputStreamInput<'_, R, N> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R, const N: usize> Copy for ReadInputStreamInput<'_, R, N> {}

impl<R, const N: usize> ReadInputStreamInput<'_, R, N>
where
    R: Read,
{
    fn with_start(self, start: usize) -> Self {
        Self {
            stream: self.stream,
            start,
            end: self.end,
        }
    }

    fn bounded(self, end: usize) -> Self {
        Self {
            stream: self.stream,
            start: self.start,
            end: Some(end),
        }
    }

    fn utf8_char_width(first: u8) -> usize {
        if first < 0x80 {
            1
        } else if (first & 0b1110_0000) == 0b1100_0000 {
            2
        } else if (first & 0b1111_0000) == 0b1110_0000 {
            3
        } else if (first & 0b1111_1000) == 0b1111_0000 {
            4
        } else {
            0
        }
    }

    fn collect_segment_text(self) -> ParseResult<String> {
        let bytes = match self.end {
            Some(end) => self.stream.collect_bounded(self.start, end)?,
            None => self.stream.collect_segment_bytes(self.start)?,
        };
        std::str::from_utf8(&bytes)
            .map(str::to_owned)
            .map_err(|err| ParseError::fatal(format!("invalid UTF-8 input: {err}")))
    }

    fn collect_loaded_segment_preview(self) -> ParseResult<(Vec<u8>, bool)> {
        let window_start = self.stream.window_start.get();
        if self.start < window_start {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        let loaded_end = self.stream.loaded_end();
        let end = self.end.map_or(loaded_end, |bound| bound.min(loaded_end));
        let mut out = Vec::with_capacity(end.saturating_sub(self.start));

        let buf = self.stream.buf.borrow();
        for pos in self.start..end {
            out.push(buf[pos % N]);
        }

        let truncated = if let Some(bound) = self.end {
            bound > end
        } else {
            !self.stream.eof.get()
        };

        Ok((out, truncated))
    }

    #[inline]
    fn next_char_at(self, position: usize) -> ParseResult<Option<(char, usize)>> {
        if let Some(end) = self.end
            && position >= end
        {
            return Ok(None);
        }

        let Some(first) = self.stream.byte_at(position)? else {
            return Ok(None);
        };

        // The overwhelming majority of parsed input is ASCII; avoid building a
        // UTF-8 buffer and running `from_utf8` for the single-byte case.
        if first < 0x80 {
            return Ok(Some((first as char, 1)));
        }

        let width = Self::utf8_char_width(first);
        if width == 0 {
            return Err(ParseError::fatal(
                "invalid UTF-8 input: invalid leading byte",
            ));
        }

        if let Some(end) = self.end
            && position.saturating_add(width) > end
        {
            return Err(ParseError::fatal(
                "invalid UTF-8 input: unexpected end of bounded stream input",
            ));
        }

        let mut bytes = [0_u8; 4];
        bytes[0] = first;
        for (index, slot) in bytes.iter_mut().enumerate().take(width).skip(1) {
            let absolute = position.saturating_add(index);
            *slot = self.stream.byte_at(absolute)?.ok_or_else(|| {
                ParseError::fatal("invalid UTF-8 input: unexpected end of stream")
            })?;
        }

        let s = std::str::from_utf8(&bytes[..width])
            .map_err(|err| ParseError::fatal(format!("invalid UTF-8 input: {err}")))?;
        let ch = s
            .chars()
            .next()
            .expect("validated UTF-8 character should exist");
        Ok(Some((ch, width)))
    }

    fn starts_with_at(self, position: usize, needle: &str) -> ParseResult<bool> {
        let needle = needle.as_bytes();
        if let Some(end) = self.end
            && position.saturating_add(needle.len()) > end
        {
            return Ok(false);
        }

        for (index, expected) in needle.iter().copied().enumerate() {
            let absolute = position.saturating_add(index);
            match self.stream.byte_at(absolute)? {
                Some(found) if found == expected => {}
                Some(_) | None => return Ok(false),
            }
        }

        Ok(true)
    }
}

impl<'a, R, const N: usize> Input<'a> for ReadInputStreamInput<'a, R, N>
where
    R: Read,
{
    fn input_len(self) -> usize {
        if let Some(end) = self.end {
            return end.saturating_sub(self.start);
        }

        if self.stream.eof.get() {
            return self.stream.loaded_end().saturating_sub(self.start);
        }

        usize::MAX.saturating_sub(self.start)
    }

    fn position(self) -> Option<usize> {
        Some(self.start)
    }

    fn remaining_len(self) -> Option<usize> {
        if let Some(end) = self.end {
            return Some(end.saturating_sub(self.start));
        }

        if self.stream.eof.get() {
            return Some(self.stream.loaded_end().saturating_sub(self.start));
        }

        None
    }

    fn trim_start(self) -> Self {
        self.try_trim_start().unwrap_or(self)
    }

    #[inline]
    fn try_trim_start(self) -> ParseResult<Self> {
        if self.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        let mut cursor = self.start;

        loop {
            if let Some(end) = self.end
                && cursor >= end
            {
                break;
            }

            let Some(byte) = self.stream.byte_at(cursor)? else {
                break;
            };

            if byte.is_ascii_whitespace() {
                cursor = cursor.saturating_add(1);
                continue;
            }

            if byte < 0x80 {
                break;
            }

            match self.next_char_at(cursor)? {
                Some((ch, width)) if ch.is_whitespace() => {
                    cursor = cursor.saturating_add(width);
                }
                Some(_) | None => break,
            }
        }

        Ok(self.with_start(cursor))
    }

    fn is_empty(self) -> bool {
        self.try_is_empty().unwrap_or(false)
    }

    fn try_is_empty(self) -> ParseResult<bool> {
        if let Some(end) = self.end {
            return Ok(self.start >= end);
        }

        Ok(self.stream.byte_at(self.start)?.is_none())
    }

    fn display(self) -> Cow<'a, str> {
        match self.collect_loaded_segment_preview() {
            Ok((bytes, truncated)) => {
                let mut text = String::from_utf8_lossy(&bytes).into_owned();
                if truncated {
                    text.push_str("...");
                }

                Cow::Owned(text)
            }
            Err(err) => Cow::Owned(format!("<stream display unavailable: {err}>")),
        }
    }

    fn strip_prefix(self, prefix: &str) -> ParseResult<Option<Self>> {
        if self.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        let prefix_len = prefix.len();
        let end = self.start.saturating_add(prefix_len);

        if let Some(bound) = self.end
            && end > bound
        {
            return Ok(None);
        }

        for (index, expected) in prefix.as_bytes().iter().copied().enumerate() {
            let absolute = self.start.saturating_add(index);
            match self.stream.byte_at(absolute)? {
                Some(found) if found == expected => {}
                Some(_) | None => return Ok(None),
            }
        }

        Ok(Some(self.with_start(end)))
    }

    fn advance(self, bytes: usize) -> ParseResult<Self> {
        let next = self
            .start
            .checked_add(bytes)
            .ok_or_else(|| ParseError::fatal("invalid stream bounds while advancing input"))?;

        if let Some(bound) = self.end
            && next > bound
        {
            return Err(ParseError::fatal(
                "invalid stream bounds while advancing input",
            ));
        }

        // Advancing must not silently move past the end of the stream.
        if bytes > 0 && !self.stream.ensure_loaded(next - 1)? {
            return Err(ParseError::fatal(
                "invalid stream bounds while advancing input",
            ));
        }

        Ok(self.with_start(next))
    }

    fn find(self, needle: &str) -> ParseResult<Option<Self>> {
        if self.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        if needle.is_empty() {
            return Ok(Some(self));
        }

        let needle = needle.as_bytes();
        let mut pos = self.start;

        loop {
            if let Some(bound) = self.end
                && pos.saturating_add(needle.len()) > bound
            {
                return Ok(None);
            }

            let mut matched = true;
            for (index, expected) in needle.iter().copied().enumerate() {
                let absolute = pos.saturating_add(index);
                match self.stream.byte_at(absolute)? {
                    Some(found) if found == expected => {}
                    Some(_) => {
                        matched = false;
                        break;
                    }
                    None => return Ok(None),
                }
            }

            if matched {
                return Ok(Some(self.with_start(pos)));
            }

            let Some((_, width)) = self.next_char_at(pos)? else {
                return Ok(None);
            };
            pos = pos.saturating_add(width);
        }
    }

    fn slice_to(self, end: Self) -> ParseResult<Self> {
        if !std::ptr::eq(self.stream, end.stream) || self.end != end.end || end.start < self.start {
            return Err(ParseError::fatal(
                "invalid stream bounds while slicing input",
            ));
        }

        if let Some(bound) = self.end
            && end.start > bound
        {
            return Err(ParseError::fatal(
                "invalid stream bounds while slicing input",
            ));
        }

        if self.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        if end.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        Ok(self.bounded(end.start))
    }

    fn take_char(self) -> ParseResult<Option<(char, Self)>> {
        if self.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        let Some((ch, width)) = self.next_char_at(self.start)? else {
            return Ok(None);
        };

        Ok(Some((
            ch,
            self.with_start(self.start.saturating_add(width)),
        )))
    }

    fn take_while<P>(self, predicate: P) -> ParseResult<(Cow<'a, str>, Self)>
    where
        P: for<'b> Pattern<'b> + Copy,
    {
        if self.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        // A pattern that matches the empty string must not consume input one
        // character at a time.
        if predicate.strip_prefix_of("").is_some() {
            return Ok((Cow::Owned(String::new()), self));
        }

        let mut matched = String::new();
        let mut cursor = self.start;

        while let Some((ch, width)) = self.next_char_at(cursor)? {
            let mut encoded = [0_u8; 4];
            let ch_str = ch.encode_utf8(&mut encoded);
            if predicate.strip_prefix_of(ch_str).is_some() {
                matched.push(ch);
                cursor = cursor.saturating_add(width);
            } else {
                break;
            }
        }

        Ok((Cow::Owned(matched), self.with_start(cursor)))
    }

    fn take_till<P>(self, predicate: P) -> ParseResult<(Cow<'a, str>, Self)>
    where
        P: for<'b> Pattern<'b> + Copy,
    {
        if self.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        let text = self.collect_segment_text()?;
        let (matched, rest) = shared::split_take_till(&text, predicate);
        let split = text.len() - rest.len();
        Ok((
            Cow::Owned(matched.to_owned()),
            self.with_start(self.start.saturating_add(split)),
        ))
    }

    fn take_till_str(self, needle: &str) -> ParseResult<(Cow<'a, str>, Self)> {
        if self.start < self.stream.window_start.get() {
            return Err(ReadInputStream::<R, N>::replay_error());
        }

        if needle.is_empty() {
            return Ok((Cow::Owned(String::new()), self));
        }

        let mut matched = String::new();
        let mut cursor = self.start;

        loop {
            if self.starts_with_at(cursor, needle)? {
                return Ok((Cow::Owned(matched), self.with_start(cursor)));
            }

            let Some((ch, width)) = self.next_char_at(cursor)? else {
                break;
            };

            matched.push(ch);
            cursor = cursor.saturating_add(width);
        }

        Ok((Cow::Owned(matched), self.with_start(cursor)))
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::cell::Cell;
    use std::io::{Cursor, Read};
    use std::rc::Rc;

    use super::*;
    use crate::prelude::NullChar;
    use crate::{
        input::Input,
        parse::{Parse, parse_complete_input, parse_complete_input_spanned},
        primitives::prelude::AlphaString,
    };

    crate::define_tokens! {
        macro HelloTokens in (self);
        hello => HelloToken,
        | => PipeToken,
    }

    #[test]
    fn stream_take_while_returns_owned_text() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"abc123"));
        let input = stream.as_input();

        let (matched, rest) = input.take_while(char::is_alphabetic).unwrap();
        assert_eq!(matched, Cow::<str>::Owned("abc".to_string()));

        let preview = rest.display().into_owned();
        assert!(preview.starts_with('1'));
        assert!(preview.ends_with("..."));
    }

    #[test]
    fn stream_take_while_stops_at_zero_width_pattern_matches() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"abc"));
        let input = stream.as_input();

        let (matched, rest) = input.take_while("").unwrap();
        assert!(matched.is_empty());
        assert_eq!(rest.position(), Some(0));
    }

    #[test]
    fn stream_advance_rejects_positions_past_eof() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"abc"));
        let input = stream.as_input();

        let rest = input.advance(3).unwrap();
        assert_eq!(rest.position(), Some(3));
        assert!(rest.is_empty());

        assert!(input.advance(4).is_err());
    }

    #[test]
    fn stream_trim_start_skips_unicode_whitespace() {
        let text = "\u{2003}\t abc";
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(text.as_bytes()));
        let input = stream.as_input();

        let trimmed = input.trim_start();
        let (rest, _) = trimmed.take_while(|_: char| true).unwrap();
        assert_eq!(&rest, "abc");
    }

    #[test]
    fn stream_position_and_remaining_len_track_eof() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"abc"));
        let input = stream.as_input();

        assert_eq!(input.position(), Some(0));
        assert_eq!(input.remaining_len(), None);

        let (matched, rest) = input.take_while(|_: char| true).unwrap();
        assert_eq!(&matched, "abc");
        assert_eq!(rest.position(), Some(3));
        assert_eq!(rest.remaining_len(), Some(0));
    }

    #[test]
    fn stream_slice_to_supports_bounded_segments() {
        let stream = ReadInputStream::<_, 8>::new(Cursor::new(b"123abc"));
        let input = stream.as_input();

        let (_, rest) = input.take_while(|c: char| c.is_ascii_digit()).unwrap();
        let number_segment = input.slice_to(rest).unwrap();
        let (value, empty) = number_segment.take_while(|_: char| true).unwrap();

        assert_eq!(value, Cow::<str>::Owned("123".to_string()));
        assert!(empty.is_empty());
    }

    #[test]
    fn stream_parse_complete_supports_owned_parsers() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"hello"));
        let parsed = parse_complete_input::<_, HelloToken>(stream.as_input()).unwrap();
        let _ = parsed;
    }

    #[test]
    fn stream_or_backtracking_is_not_corrupted_by_error_previews() {
        type BoolKeyword = crate::or!(crate::literals::True, crate::literals::False);

        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"false"));
        let parsed = parse_complete_input::<_, BoolKeyword>(stream.as_input()).unwrap();
        let rendered = crate::or_match!(parsed, _true_kw => "true", _false_kw => "false");

        assert_eq!(rendered, "false");
    }

    #[test]
    fn stream_parse_complete_spanned_uses_byte_offsets() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new("\u{00E9}".as_bytes()));
        let result = parse_complete_input_spanned::<_, char>(stream.as_input()).unwrap();
        assert_eq!(result.inner, '\u{00E9}');
        assert_eq!(result.span.start, 0);
        assert_eq!(result.span.end, 2);
    }

    #[test]
    fn stream_span_uses_offsets_at_eof() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"abc"));
        let spanned =
            parse_complete_input::<_, crate::combinators::Span<String>>(stream.as_input()).unwrap();

        assert_eq!(spanned.inner, "abc");
        assert_eq!(spanned.span, crate::error::SourceSpan::new(0, 3));
    }

    #[test]
    fn stream_trailing_input_reports_point_span() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"hello!"));
        let err = parse_complete_input::<_, HelloToken>(stream.as_input()).unwrap_err();

        assert_eq!(err.span(), Some(crate::error::SourceSpan::point(5)));
    }

    #[test]
    fn stream_works_outside_buffer_capacity() {
        let payload = "a".repeat(10);
        let stream = ReadInputStream::<_, 3>::new(Cursor::new(payload.as_bytes()));
        let input = stream.as_input();

        let (matched, rest) = input.take_while(|_: char| true).unwrap();
        assert_eq!(&matched, &payload);
        assert!(rest.is_empty());
    }

    #[test]
    fn stream_backtracking_beyond_window_fails() {
        let stream = ReadInputStream::<_, 3>::new(Cursor::new(b"123abc"));
        let input = stream.as_input();

        let (_, rest) = input.take_while(|c: char| c.is_ascii_digit()).unwrap();
        let err = input.slice_to(rest).unwrap_err();
        assert!(err.to_string().contains("replay window"));
    }

    #[test]
    fn stream_parses_owned_string_larger_than_buffer() {
        let payload = "abcdefghijklmnopqrstuvwxyz";
        let stream = ReadInputStream::<_, 4>::new(Cursor::new(payload.as_bytes()));
        let parsed = parse_complete_input::<_, String>(stream.as_input()).unwrap();
        assert_eq!(parsed, payload);
    }

    #[test]
    fn stream_parses_owned_alpha_string_larger_than_buffer() {
        let payload = "hellotypewardstreaming";
        let stream = ReadInputStream::<_, 5>::new(Cursor::new(payload.as_bytes()));
        let parsed = parse_complete_input::<_, AlphaString>(stream.as_input()).unwrap();
        assert_eq!(parsed.value, payload);
    }

    #[test]
    fn stream_parses_bool_across_buffer_boundary() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"false"));
        let parsed = parse_complete_input::<_, bool>(stream.as_input()).unwrap();
        assert!(!parsed);
    }

    #[test]
    fn stream_parses_i64_larger_than_buffer() {
        let payload = "1234567890123456789";
        let stream = ReadInputStream::<_, 3>::new(Cursor::new(payload.as_bytes()));
        let parsed = parse_complete_input::<_, i64>(stream.as_input()).unwrap();
        assert_eq!(parsed, 1_234_567_890_123_456_789_i64);
    }

    #[test]
    fn stream_parses_f64_larger_than_buffer() {
        let payload = "-1234567890.12345e10";
        let stream = ReadInputStream::<_, 4>::new(Cursor::new(payload.as_bytes()));
        let parsed = parse_complete_input::<_, f64>(stream.as_input()).unwrap();
        let expected: f64 = payload.parse().unwrap();
        assert_eq!(parsed, expected);
    }

    #[test]
    fn stream_parses_multibyte_char_with_tiny_buffer() {
        let stream = ReadInputStream::<_, 1>::new(Cursor::new("é".as_bytes()));
        let parsed = parse_complete_input::<_, char>(stream.as_input()).unwrap();
        assert_eq!(parsed, 'é');
    }

    #[test]
    fn stream_take_till_owned_value_larger_than_buffer() {
        let payload = "segmentbeforepipe";
        let stream = ReadInputStream::<_, 4>::new(Cursor::new(payload.as_bytes()));
        let parsed = parse_complete_input::<
            _,
            crate::primitives::str::TakeTillToken<NullChar, String>,
        >(stream.as_input())
        .unwrap();

        assert_eq!(parsed.into_inner(), payload);
    }

    #[test]
    fn stream_take_till_supports_char_and_string_patterns() {
        let stream = ReadInputStream::<_, 8>::new(Cursor::new(b"abc123"));
        let (matched, rest) = stream.as_input().take_till(char::is_numeric).unwrap();
        assert_eq!(&matched, "abc");
        assert_eq!(rest.position(), Some(3));

        let stream = ReadInputStream::<_, 8>::new(Cursor::new(b"abcd"));
        let (matched, rest) = stream.as_input().take_till("bc").unwrap();
        assert_eq!(&matched, "a");
        assert_eq!(rest.position(), Some(1));
    }

    #[test]
    fn stream_take_till_stops_at_zero_width_pattern_matches() {
        let stream = ReadInputStream::<_, 2>::new(Cursor::new(b"abc"));
        let input = stream.as_input();

        let (matched, rest) = input.take_till("").unwrap();
        assert!(matched.is_empty());
        assert_eq!(rest.position(), Some(0));
    }

    #[test]
    fn stream_take_till_does_not_drain_past_the_delimiter() {
        let payload = format!("abc|{}", "x".repeat(1024));
        let calls = Rc::new(Cell::new(0));
        let reader = CountingReader::new(payload.into_bytes(), Rc::clone(&calls));
        let stream = ReadInputStream::<_, 8>::new(reader);

        let (parsed, rest) =
            crate::primitives::str::TakeTillToken::<PipeToken, String>::parse(stream.as_input())
                .unwrap();

        assert_eq!(parsed.into_inner(), "abc");
        assert!(rest.display().into_owned().starts_with('|'));
        assert!(
            calls.get() <= 4,
            "expected bounded stream reads, got {} read calls",
            calls.get()
        );
    }

    #[derive(Debug)]
    struct FailingReader;

    impl Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("boom"))
        }
    }

    #[test]
    fn stream_try_is_empty_propagates_read_errors() {
        let stream = ReadInputStream::<_, 4>::new(FailingReader);
        let err = stream.as_input().try_is_empty().unwrap_err();
        assert!(err.is_fatal());
        assert!(err.to_string().contains("stream read error"));
    }

    #[test]
    fn stream_try_trim_start_propagates_read_errors() {
        let stream = ReadInputStream::<_, 4>::new(FailingReader);
        let err = stream.as_input().try_trim_start().unwrap_err();
        assert!(err.is_fatal());
        assert!(err.to_string().contains("stream read error"));
    }

    #[test]
    fn stream_whitespace_parser_propagates_read_errors() {
        let stream = ReadInputStream::<_, 4>::new(FailingReader);
        let err = crate::combinators::Ws::<char>::parse(stream.as_input()).unwrap_err();
        assert!(err.is_fatal());
    }

    struct CountingReader {
        inner: Cursor<Vec<u8>>,
        calls: Rc<Cell<usize>>,
    }

    impl CountingReader {
        fn new(bytes: Vec<u8>, calls: Rc<Cell<usize>>) -> Self {
            Self {
                inner: Cursor::new(bytes),
                calls,
            }
        }
    }

    impl Read for CountingReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.calls.set(self.calls.get() + 1);
            self.inner.read(buf)
        }
    }

    #[test]
    fn stream_reads_in_chunks_instead_of_per_byte() {
        const WINDOW: usize = 8;

        let expected = "x".repeat(257);
        let calls = Rc::new(Cell::new(0));
        let reader = CountingReader::new(expected.as_bytes().to_vec(), Rc::clone(&calls));
        let stream = ReadInputStream::<_, WINDOW>::new(reader);

        let parsed = parse_complete_input::<_, String>(stream.as_input()).unwrap();
        assert_eq!(parsed, expected);

        let expected_max_calls = expected.len().div_ceil(WINDOW) + 1;
        assert!(
            calls.get() <= expected_max_calls,
            "expected <= {expected_max_calls} read calls, got {}",
            calls.get()
        );
    }
}
