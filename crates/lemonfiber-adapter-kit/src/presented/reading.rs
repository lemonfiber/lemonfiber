//! Every way an upstream may write what it repeats, read back.

/// How many ways of writing are read one within another.
const DEEP: usize = 2;

/// The shortest run of letters and digits read as base64 or as hexadecimal.
const RUN: usize = 6;

/// The longest name of a character an answer in HTML writes.
const NAME: usize = 8;

/// `text` in lower case as it is, and as each way of writing it reads, one within another.
pub(super) fn each_way(text: &[u8]) -> Vec<Vec<u8>> {
    let mut read = vec![text.to_vec()];
    let mut last = read.clone();
    for _ in 0..DEEP {
        last = last.iter().flat_map(|text| once(text)).collect();
        read.extend(last.iter().cloned());
    }
    for text in &mut read {
        text.make_ascii_lowercase();
    }
    read
}

/// `text` as each way of writing reads it, those that change nothing left out.
fn once(text: &[u8]) -> Vec<Vec<u8>> {
    let mut read = vec![unescaped(text)];
    read.extend((0..4).map(|skipped| from_base64(text, skipped)));
    read.extend((0..2).map(|skipped| from_hexadecimal(text, skipped)));
    read.retain(|one| !one.is_empty() && one != text);
    read
}

/// `text` with every escape of an address, of JSON and of HTML in it undone.
fn unescaped(text: &[u8]) -> Vec<u8> {
    let mut read = Vec::with_capacity(text.len());
    let mut left = text;
    while let Some((first, rest)) = left.split_first() {
        let undone = match first {
            b'%' => byte(rest),
            b'\\' => escaped(rest),
            b'&' => named(rest),
            _ => None,
        };
        left = if let Some((held, after)) = undone {
            read.extend(held);
            after
        } else {
            read.push(*first);
            rest
        };
    }
    read
}

/// `text` with its percent-encoding undone.
pub(super) fn decoded(text: &[u8]) -> Vec<u8> {
    let mut read = Vec::with_capacity(text.len());
    let mut left = text;
    while let Some((first, rest)) = left.split_first() {
        left = match byte(rest).filter(|_| *first == b'%') {
            Some((held, after)) => {
                read.extend(held);
                after
            }
            None => {
                read.push(*first);
                rest
            }
        };
    }
    read
}

/// The byte the two hexadecimal digits `text` begins with write, and what follows them.
fn byte(text: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let (code, after) = text.split_at_checked(2)?;
    let byte = u8::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok()?;
    Some((vec![byte], after))
}

/// The character `code` stands for, as an answer writes it.
fn written(code: u32) -> Option<Vec<u8>> {
    Some(char::from_u32(code)?.to_string().into_bytes())
}

/// The character a backslash before `text` writes, and what follows it.
fn escaped(text: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let (first, after) = text.split_first()?;
    match first {
        b'u' => {
            let (code, after) = after.split_at_checked(4)?;
            let code = u32::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok()?;
            Some((written(code)?, after))
        }
        b'x' => byte(after),
        _ => Some((vec![*first], after)),
    }
}

/// The character an ampersand before `text` writes in HTML, and what follows it.
fn named(text: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let end = text.iter().take(NAME).position(|byte| *byte == b';')?;
    let (name, after) = text.split_at_checked(end)?;
    let name = std::str::from_utf8(name).ok()?;
    let held = match name {
        "amp" => b"&".to_vec(),
        "lt" => b"<".to_vec(),
        "gt" => b">".to_vec(),
        "quot" => b"\"".to_vec(),
        "apos" => b"'".to_vec(),
        _ => {
            let code = name.strip_prefix('#')?;
            let code = code
                .strip_prefix(['x', 'X'])
                .map_or_else(|| code.parse(), |code| u32::from_str_radix(code, 16));
            written(code.ok()?)?
        }
    };
    Some((held, after.split_first()?.1))
}

/// What each run of base64 in `text` holds, read from its character after `skipped`, since an
/// answer may begin in the middle of one.
pub(super) fn from_base64(text: &[u8], skipped: usize) -> Vec<u8> {
    text.split(|byte| sextet(*byte).is_none())
        .filter(|run| run.len() >= RUN)
        .flat_map(|run| {
            let run: Vec<u32> = run
                .iter()
                .skip(skipped)
                .copied()
                .filter_map(sextet)
                .collect();
            run.chunks(4)
                .flat_map(|four| {
                    let held = four
                        .iter()
                        .chain(std::iter::repeat(&0))
                        .take(4)
                        .fold(0_u32, |held, one| (held << 6) | one);
                    held.to_be_bytes().into_iter().skip(1)
                })
                .chain(std::iter::once(0))
                .collect::<Vec<u8>>()
        })
        .collect()
}

/// What one character of base64 stands for, in either of its alphabets.
fn sextet(byte: u8) -> Option<u32> {
    let held = match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' | b'-' => 62,
        b'/' | b'_' => 63,
        _ => return None,
    };
    Some(u32::from(held))
}

/// What each run of hexadecimal in `text` holds, read from its digit after `skipped`.
fn from_hexadecimal(text: &[u8], skipped: usize) -> Vec<u8> {
    text.split(|byte| !byte.is_ascii_hexdigit())
        .filter(|run| run.len() >= RUN)
        .flat_map(|run| {
            let run: Vec<u8> = run.iter().skip(skipped).copied().collect();
            run.chunks_exact(2)
                .filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok())
                .chain(std::iter::once(0))
                .collect::<Vec<u8>>()
        })
        .collect()
}
