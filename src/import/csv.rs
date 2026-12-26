//! A CSV file as Excel and other tools save one: in UTF-8, or else in Windows-1252, as
//! Excel's plain *CSV* is; its fields parted by commas, by semicolons, as Excel does
//! where a comma is the decimal mark, or by tabs; quoted as RFC 4180 has it.
use super::table::{Sheet, columns_found};

/// The file as a sheet named `name`, split by the separator a first line `sep=;` names,
/// as Excel reads one, or else by the one that finds the most columns in its header row.
pub fn sheet(bytes: &[u8], name: &str) -> Sheet {
    let text = decode(bytes);
    let named = text.split_once('\n').and_then(|(first, rest)| {
        let mut chars = first.trim_end_matches('\r').strip_prefix("sep=")?.chars();
        match (chars.next(), chars.next()) {
            (Some(separator), None) => Some((separator, rest)),
            _ => None,
        }
    });
    let sheet_of = |separator: char, text: &str| Sheet { name: name.to_string(), rows: rows(text, separator) };
    if let Some((separator, rest)) = named {
        return sheet_of(separator, rest);
    }
    let sheets = [',', ';', '\t'].map(|separator| sheet_of(separator, &text));
    let best = sheets.iter().map(columns_found).enumerate().max_by_key(|&(at, found)| (found, usize::MAX - at));
    let at = best.map_or(0, |(at, _)| at);
    sheets.into_iter().nth(at).expect("one of three")
}

/// The text: UTF-8, its byte order mark dropped, or else Windows-1252.
fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&byte| windows_1252(byte)).collect(),
    }
}

/// A byte of Windows-1252: Latin-1 but for 0x80 to 0x9F, where it has the euro sign,
/// curly quotes and dashes, and the five it leaves undefined are kept as they are.
fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘',
        '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9f => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// The records of the text, each with its number, counted from 1 as Excel numbers the
/// rows it shows them in, however many lines a quoted field spans.
fn rows(text: &str, separator: char) -> Vec<(usize, Vec<String>)> {
    let mut rows = Vec::new();
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                fields.push(std::mem::take(&mut field));
                rows.push((rows.len() + 1, std::mem::take(&mut fields)));
            }
            _ if c == separator => fields.push(std::mem::take(&mut field)),
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !fields.is_empty() {
        fields.push(field);
        rows.push((rows.len() + 1, fields));
    }
    rows
}
