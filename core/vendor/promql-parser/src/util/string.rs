// Copyright 2023 Greptime Team
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Internal utilities for strings.

/// Escapes a string value for embedding in a PromQL double-quoted string literal.
/// This is the inverse of `unquote_string` — it re-escapes backslashes and double quotes.
pub fn escape_string(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => result.push_str("\\\\"),
            '"' => result.push_str("\\\""),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            _ => result.push(c),
        }
    }
    result
}

/// This function is modified from original go version
/// https://github.com/prometheus/prometheus/blob/v3.8.0/util/strutil/quote.go
///
/// `\x` and octal escapes decode to single bytes, and the decoded value must be
/// valid UTF-8; Go would keep such bytes in the returned string.
pub fn unquote_string(s: &str) -> Result<String, String> {
    let n = s.len();
    if n < 2 {
        return Err("invalid syntax".to_string());
    }

    let bytes = s.as_bytes();
    let quote = bytes[0];
    if quote != bytes[n - 1] {
        return Err("invalid syntax".to_string());
    }

    let inner = &s[1..n - 1];

    if quote == b'`' {
        if inner.contains('`') {
            return Err("invalid syntax".to_string());
        }
        return Ok(inner.to_string());
    }

    if quote != b'"' && quote != b'\'' {
        return Err("invalid syntax".to_string());
    }

    if inner.contains('\n') {
        return Err("invalid syntax".to_string());
    }

    if !inner.contains('\\') && !inner.contains(quote as char) {
        return Ok(inner.to_string());
    }

    let mut res: Vec<u8> = Vec::with_capacity(inner.len());
    let mut rest = inner;

    while !rest.is_empty() {
        rest = unquote_char(rest, quote, &mut res)?;
    }

    String::from_utf8(res).map_err(|_| "invalid syntax".to_string())
}

fn unquote_char<'a>(s: &'a str, quote: u8, res: &mut Vec<u8>) -> Result<&'a str, String> {
    let bytes = s.as_bytes();
    let c = bytes[0];

    // Easy cases
    if c == quote && (quote == b'\'' || quote == b'"') {
        return Err("invalid syntax".to_string());
    }

    if c < 0x80 {
        if c != b'\\' {
            res.push(c);
            return Ok(&s[1..]);
        }
    } else {
        // Handle multi-byte UTF-8 character
        let r = s.chars().next().unwrap();
        res.extend_from_slice(&bytes[..r.len_utf8()]);
        return Ok(&s[r.len_utf8()..]);
    }

    // Hard case: backslash
    if s.len() <= 1 {
        return Err("invalid syntax".to_string());
    }

    let c = bytes[1];
    let mut tail = &s[2..];

    match c {
        b'a' => res.push(0x07), // Alert/Bell
        b'b' => res.push(0x08), // Backspace
        b'f' => res.push(0x0c), // Form feed
        b'n' => res.push(b'\n'),
        b'r' => res.push(b'\r'),
        b't' => res.push(b'\t'),
        b'v' => res.push(0x0b), // Vertical tab
        b'x' | b'u' | b'U' => {
            let n = match c {
                b'x' => 2,
                b'u' => 4,
                b'U' => 8,
                _ => unreachable!(),
            };

            if tail.len() < n {
                return Err("invalid syntax".to_string());
            }

            let mut v: u32 = 0;
            for i in 0..n {
                let x = unhex(tail.as_bytes()[i])?;
                v = (v << 4) | x;
            }

            tail = &tail[n..];

            if c == b'x' {
                // A single byte, which need not be valid UTF-8 on its own.
                res.push(v as u8);
            } else {
                if v > 0x10FFFF {
                    return Err("invalid syntax".to_string());
                }
                let ch = std::char::from_u32(v).ok_or("invalid syntax")?;
                let mut buf = [0u8; 4];
                res.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            }
        }
        b'0'..=b'7' => {
            let mut v = (c - b'0') as u32;
            if tail.len() < 2 {
                return Err("invalid syntax".to_string());
            }
            for i in 0..2 {
                let x = (tail.as_bytes()[i] as char)
                    .to_digit(8)
                    .ok_or("invalid syntax")?;
                v = (v << 3) | x;
            }
            tail = &tail[2..];
            if v > 255 {
                return Err("invalid syntax".to_string());
            }
            res.push(v as u8);
        }
        b'\\' => res.push(b'\\'),
        b'\'' | b'"' => {
            if c != quote {
                return Err("invalid syntax".to_string());
            }
            res.push(c);
        }
        _ => return Err("invalid syntax".to_string()),
    }

    Ok(tail)
}

fn unhex(b: u8) -> Result<u32, String> {
    let c = b as char;
    c.to_digit(16).ok_or_else(|| "invalid syntax".to_string())
}
