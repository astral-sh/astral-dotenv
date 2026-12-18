use std::ops::Range;

use crate::{Env, ParseError, ParseErrorKind as Kind, ParseOptions, UndefinedVariables, Value};

pub(crate) fn parse(data: &[u8], ambient: &Env, options: ParseOptions) -> Result<Env, ParseError> {
    let source = str::from_utf8(data).map_err(|error| {
        let start = error.valid_up_to();
        let end = error.error_len().map_or(data.len(), |len| start + len);
        let prefix = str::from_utf8(&data[..start]).expect("valid UTF-8 prefix");
        ParseError::new(Kind::InvalidUtf8, prefix, start..end)
    })?;

    let mut parser = Parser {
        source,
        pos: 0,
        ambient,
        env: Env::default(),
        remaining_total: options.max_total_bytes,
        options,
    };
    if source.starts_with('\u{feff}') {
        parser.pos = '\u{feff}'.len_utf8();
    }

    while parser.pos < source.len() {
        parser.skip_space();
        match parser.peek() {
            Some(b'#' | b'\r' | b'\n') | None => parser.end_record(true)?,
            _ => parser.definition()?,
        }
    }
    Ok(parser.env)
}

struct Parser<'a> {
    source: &'a str,
    pos: usize,
    ambient: &'a Env,
    env: Env,
    remaining_total: usize,
    options: ParseOptions,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn skip_space(&mut self) -> bool {
        let start = self.pos;
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
        self.pos != start
    }

    fn error(&self, kind: Kind, span: Range<usize>) -> ParseError {
        ParseError::new(kind, self.source, span)
    }

    fn unexpected(&self, kind: Kind) -> ParseError {
        let ch = self.source[self.pos..]
            .chars()
            .next()
            .expect("the cursor points to an unexpected character");
        let kind = if ch.is_ascii_control() {
            Kind::InvalidControl
        } else {
            kind
        };
        self.error(kind, self.pos..self.pos + ch.len_utf8())
    }

    fn end_record(&mut self, allow_comment: bool) -> Result<(), ParseError> {
        if allow_comment && self.eat(b'#') {
            while let Some(byte) = self.peek() {
                if byte.is_ascii_control() && byte != b'\t' {
                    break;
                }
                self.pos += 1;
            }
        }

        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.pos += 1;
                Ok(())
            }
            Some(b'\r') if self.source[self.pos..].starts_with("\r\n") => {
                self.pos += 2;
                Ok(())
            }
            _ => Err(self.unexpected(Kind::ExpectedEndOfRecord)),
        }
    }

    fn variable(&mut self) -> Option<&'a str> {
        let start = self.pos;
        match self.peek()? {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.pos += 1,
            _ => return None,
        }
        while let Some(byte) = self.peek() {
            if !byte.is_ascii_alphanumeric() && byte != b'_' {
                break;
            }
            self.pos += 1;
        }
        Some(&self.source[start..self.pos])
    }

    fn definition(&mut self) -> Result<(), ParseError> {
        let mut name = self
            .variable()
            .ok_or_else(|| self.unexpected(Kind::ExpectedVariable))?;
        let mut after_name = self.skip_space();

        // `export` is a variable name when no other name follows it.
        if after_name
            && name == "export"
            && let Some(variable) = self.variable()
        {
            name = variable;
            after_name = self.skip_space();
        }

        let value = if (!after_name || self.options.lax_assignment) && self.eat(b'=') {
            Value::Assigned(self.assignment()?)
        } else {
            self.end_record(after_name)?;
            Value::Unassigned
        };

        self.env.insert(name, value);
        Ok(())
    }

    fn assignment(&mut self) -> Result<String, ParseError> {
        // In strict mode, only a comment or the end of the record can
        // follow whitespace after '='. A separated '#' always starts a comment.
        if self.skip_space() && (!self.options.lax_assignment || self.peek() == Some(b'#')) {
            self.end_record(true)?;
            return Ok(String::new());
        }

        let text = self.value()?;
        let after_value = self.skip_space();
        self.end_record(after_value)?;
        self.remaining_total -= text.len();
        Ok(text)
    }

    fn value(&mut self) -> Result<String, ParseError> {
        let start = self.pos;
        let style = match self.peek() {
            Some(b'\'') => Style::Single,
            Some(b'"') => Style::Double,
            _ => Style::Bare,
        };
        if style != Style::Bare {
            self.pos += 1;
        }

        let mut output = String::new();
        loop {
            self.literal(style, Some(&mut output), false)?;
            match (style, self.peek()) {
                (Style::Bare, None | Some(b' ' | b'\t' | b'\r' | b'\n')) => break,
                (Style::Single, Some(b'\'')) | (Style::Double, Some(b'"')) => {
                    self.pos += 1;
                    break;
                }
                (_, None) => return Err(self.error(Kind::UnterminatedQuote, start..self.pos)),
                (_, Some(b'$')) => self.reference(style, &mut output)?,
                _ => return Err(self.unexpected(Kind::ExpectedEndOfRecord)),
            }
        }
        Ok(output)
    }

    fn literal(
        &mut self,
        style: Style,
        mut output: Option<&mut String>,
        in_fallback: bool,
    ) -> Result<(), ParseError> {
        loop {
            // Only ASCII bytes can end a literal run, so the endpoints
            // of each run are always UTF-8 character boundaries.
            let literal = self.pos;
            while let Some(byte) = self.peek() {
                if style.is_special(byte) || (in_fallback && byte == b'}') {
                    break;
                }
                self.pos += 1;
            }
            if self.pos != literal
                && let Some(output) = output.as_deref_mut()
            {
                let text = &self.source[literal..self.pos];
                self.append(output, text, |remaining| {
                    // The first excess byte may be inside a multibyte character.
                    let start = text.floor_char_boundary(remaining);
                    let end = text.ceil_char_boundary(remaining + 1);
                    literal + start..literal + end
                })?;
            }

            let at = self.pos;
            let text = match self.peek() {
                Some(b'\\') => self.escape(style)?,
                Some(b'\r') if style != Style::Bare && self.source[at..].starts_with("\r\n") => {
                    self.pos += 2;
                    "\r\n"
                }
                _ => return Ok(()),
            };
            if let Some(output) = output.as_deref_mut() {
                self.append(output, text, |_| at..self.pos)?;
            }
        }
    }

    fn lookup(&self, name: &str) -> Option<&str> {
        // An unassigned name in the file masks its ambient value.
        self.env
            .get(name)
            .or_else(|| self.ambient.get(name))
            .and_then(Value::as_str)
    }

    fn invalid_reference(&self, start: usize) -> ParseError {
        self.error(Kind::InvalidReference, start..self.pos)
    }

    fn reference(&mut self, style: Style, output: &mut String) -> Result<(), ParseError> {
        let start = self.pos;
        self.pos += 1;
        let braced = self.eat(b'{');
        let name = self
            .variable()
            .ok_or_else(|| self.invalid_reference(start))?;

        if braced && !self.eat(b'}') {
            if !self.options.fallbacks {
                return Err(self.invalid_reference(start));
            }
            let or_empty = self.eat(b':');
            if !self.eat(b'-') {
                return Err(self.invalid_reference(start));
            }

            // Check the syntax even when the fallback contributes no bytes.
            let use_fallback = self
                .lookup(name)
                .is_none_or(|value| or_empty && value.is_empty());
            self.literal(style, use_fallback.then_some(&mut *output), true)?;
            if !self.eat(b'}') {
                return Err(self.invalid_reference(start));
            }
            if use_fallback {
                return Ok(());
            }
        }

        let value = match self.lookup(name) {
            Some(value) => value,
            None if self.options.undefined_variables == UndefinedVariables::Empty => "",
            None => return Err(self.error(Kind::UndefinedVariable, start..self.pos)),
        };
        self.append(output, value, |_| start..self.pos)
    }

    fn escape(&mut self, style: Style) -> Result<&'static str, ParseError> {
        let start = self.pos;
        self.pos += 1;
        let text = match (style, self.peek()) {
            (_, Some(b'\\')) => "\\",
            (_, Some(b'\'')) => "'",
            (Style::Double, Some(b'"')) => "\"",
            (Style::Double, Some(b'a')) => "\x07",
            (Style::Double, Some(b'b')) => "\x08",
            (Style::Double, Some(b'f')) => "\x0c",
            (Style::Double, Some(b'n')) => "\n",
            (Style::Double, Some(b'r')) => "\r",
            (Style::Double, Some(b't')) => "\t",
            (Style::Double, Some(b'v')) => "\x0b",
            _ => {
                let len = self.source[self.pos..]
                    .chars()
                    .next()
                    .map_or(0, char::len_utf8);
                return Err(self.error(Kind::InvalidEscape, start..self.pos + len));
            }
        };
        self.pos += 1;
        Ok(text)
    }

    fn append(
        &self,
        output: &mut String,
        text: &str,
        overflow_span: impl FnOnce(usize) -> Range<usize>,
    ) -> Result<(), ParseError> {
        // The output has already fit both limits. Compare against the
        // remaining space before allocating or copying an expansion.
        let limit = self.options.max_value_bytes.min(self.remaining_total);
        let remaining = limit - output.len();
        if text.len() > remaining {
            let kind = if limit == self.options.max_value_bytes {
                Kind::ValueTooLong
            } else {
                Kind::TotalTooLong
            };
            return Err(self.error(kind, overflow_span(remaining)));
        }
        output.push_str(text);
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Bare,
    Single,
    Double,
}

impl Style {
    fn is_special(self, byte: u8) -> bool {
        match self {
            Self::Bare => byte.is_ascii_control() || matches!(byte, b' ' | b'"' | b'\'' | b'$'),
            Self::Single => matches!(byte, b'\'' | b'\\') || forbidden_in_quotes(byte),
            Self::Double => matches!(byte, b'"' | b'\\' | b'$') || forbidden_in_quotes(byte),
        }
    }
}

fn forbidden_in_quotes(byte: u8) -> bool {
    byte.is_ascii_control() && !matches!(byte, b'\t' | b'\n')
}
