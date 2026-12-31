/// Removes zero-width/bidi/BOM/soft-hyphen and normalises full-width colon.
pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let cp = c as u32;
        if matches!(cp, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF | 0x00AD) {
            continue;
        }
        match c {
            '\u{3000}' => out.push(' '),
            '\u{FF1A}' => out.push(':'),
            '\u{FF1B}' => out.push(';'),
            '\u{FF5C}' => out.push('|'),
            _ => out.push(c),
        }
    }
    out
}
