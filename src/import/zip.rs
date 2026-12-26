//! The files in a zip archive: a `.reqifz`, which DOORS Next and Polarion export, a
//! ReqIF file and the pictures it shows, or an Excel workbook, `.xlsx`, its sheets in
//! XML. Only what those need is read: files stored or deflated, with no encryption and
//! no ZIP64.

/// Each file the archive holds whose name `wanted` keeps, with its bytes, in the order
/// the archive lists them.
pub fn files(archive: &[u8], wanted: impl Fn(&str) -> bool) -> Result<Vec<(String, Vec<u8>)>, String> {
    let end = end_of_directory(archive).ok_or("not a zip archive")?;
    let entries = u16_at(archive, end + 10)? as usize;
    let mut at = u32_at(archive, end + 16)? as usize;
    let mut files = Vec::new();
    for _ in 0..entries {
        if u32_at(archive, at)? != CENTRAL_ENTRY {
            return Err("its list of files is damaged".to_string());
        }
        let flags = u16_at(archive, at + 8)?;
        let method = u16_at(archive, at + 10)?;
        let compressed = u32_at(archive, at + 20)? as usize;
        let name_length = u16_at(archive, at + 28)? as usize;
        let extra_length = u16_at(archive, at + 30)? as usize;
        let comment_length = u16_at(archive, at + 32)? as usize;
        let local = u32_at(archive, at + 42)? as usize;
        let name = String::from_utf8_lossy(bytes(archive, at + 46, name_length)?).into_owned();
        at += 46 + name_length + extra_length + comment_length;
        if !wanted(&name) {
            continue;
        }
        if flags & 1 != 0 {
            return Err(format!("{name} is encrypted"));
        }
        if compressed == u32::MAX as usize {
            return Err(format!("{name} is too large to read"));
        }
        if u32_at(archive, local)? != LOCAL_ENTRY {
            return Err(format!("{name} is damaged"));
        }
        let start = local + 30 + u16_at(archive, local + 26)? as usize + u16_at(archive, local + 28)? as usize;
        let data = bytes(archive, start, compressed)?;
        let content = match method {
            0 => data.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_SIZE)
                .map_err(|_| format!("{name} is damaged, or larger than {} MiB", MAX_SIZE >> 20))?,
            _ => return Err(format!("{name} is compressed in a way ortho does not read (method {method})")),
        };
        files.push((name, content));
    }
    Ok(files)
}

/// The most a file in the archive may hold once inflated, so that a damaged or hostile
/// archive cannot fill the memory.
const MAX_SIZE: usize = 1 << 30;

const END_OF_DIRECTORY: u32 = 0x0605_4b50;
const CENTRAL_ENTRY: u32 = 0x0201_4b50;
const LOCAL_ENTRY: u32 = 0x0403_4b50;

/// Where the record that ends the archive begins: in its last 22 bytes, or before a
/// comment of up to 64 KiB.
fn end_of_directory(archive: &[u8]) -> Option<usize> {
    let last = archive.len().checked_sub(22)?;
    let first = last.saturating_sub(u16::MAX as usize);
    (first..=last).rev().find(|&at| u32_at(archive, at).ok() == Some(END_OF_DIRECTORY))
}

fn bytes(archive: &[u8], at: usize, length: usize) -> Result<&[u8], String> {
    archive.get(at..at.saturating_add(length)).ok_or_else(|| "it ends early".to_string())
}

fn u16_at(archive: &[u8], at: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(bytes(archive, at, 2)?.try_into().expect("two bytes")))
}

fn u32_at(archive: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(bytes(archive, at, 4)?.try_into().expect("four bytes")))
}
