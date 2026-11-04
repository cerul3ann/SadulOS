//! Small ASCII artwork and the DOS-style BG/FG parameter, independent of VGA.
pub(super) const LOGO: &[&str] = &["  .-------.", "  | S>_   |", "  '---+---'", "    --+--"];

pub(super) fn parse(text: &str) -> Option<u8> {
    if text.is_empty() { return Some(crate::vga_buffer::DEFAULT_TERMINAL_COLOR); }
    let [bg, fg] = *text.as_bytes() else { return None };
    let digit = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    let (bg, fg) = (digit(bg)?, digit(fg)?);
    if bg > 7 || bg == fg { return None; }
    Some(bg << 4 | fg)
}

#[test_case]
fn valid_hex_pairs_and_reset_have_no_blink() {
    assert_eq!(parse(""), Some(crate::vga_buffer::DEFAULT_TERMINAL_COLOR));
    assert_eq!(parse("0A"), Some(0x0a));
    assert_eq!(parse("0a"), Some(0x0a));
    assert_eq!(parse("7F"), Some(0x7f));
    for bad in ["00", "77", "80", "FF", "GG", "A", "000", "0 A"] { assert_eq!(parse(bad), None); }
}
