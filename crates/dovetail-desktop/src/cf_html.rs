#![cfg_attr(not(windows), allow(dead_code))]
//! Windows' `HTML Format` on the clipboard (M26): an HTML fragment with a
//! header that gives byte offsets to the document and to the fragment.
//! Plain code, so it is built and tested on every system.

/// The header's fields, each ten digits so their length is known before
/// the offsets are.
const HEADER: &str = "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n";

/// Wraps an HTML fragment as `HTML Format`, in UTF-8.
pub(crate) fn wrap(fragment: &str) -> String {
  let before = "<html><body>\r\n<!--StartFragment-->";
  let after = "<!--EndFragment-->\r\n</body></html>";
  let start_html = HEADER.len();
  let start_fragment = start_html + before.len();
  let end_fragment = start_fragment + fragment.len();
  let end_html = end_fragment + after.len();
  format!(
    "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\nStartFragment:{start_fragment:010}\r\nEndFragment:{end_fragment:010}\r\n{before}{fragment}{after}"
  )
}

/// The fragment of `HTML Format` data, as browsers and word processors
/// put it on the clipboard: from its offsets, or else between its
/// comments, or else the whole HTML after the header.
pub(crate) fn unwrap(data: &str) -> Option<String> {
  let field = |name: &str| -> Option<usize> {
    let at = data.find(name)? + name.len();
    let digits: String = data[at..]
      .chars()
      .take_while(|c| c.is_ascii_digit())
      .collect();
    digits.parse().ok()
  };
  if let (Some(a), Some(b)) = (field("StartFragment:"), field("EndFragment:"))
    && a <= b
    && b <= data.len()
    && data.is_char_boundary(a)
    && data.is_char_boundary(b)
  {
    return Some(data[a..b].to_owned());
  }
  if let (Some(a), Some(b)) = (
    data.find("<!--StartFragment-->"),
    data.find("<!--EndFragment-->"),
  ) && a < b
  {
    return Some(data[a + "<!--StartFragment-->".len()..b].to_owned());
  }
  let start = field("StartHTML:")
    .filter(|&s| s <= data.len() && data.is_char_boundary(s))?;
  Some(data[start..].to_owned())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn html_format_goes_out_and_back_with_its_offsets() {
    let fragment = "<p>caf\u{e9} <b>bold</b></p>";
    let data = wrap(fragment);
    assert!(
      data.starts_with("Version:0.9\r\nStartHTML:0000000105\r\n"),
      "{data}"
    );
    let at: usize = data[data.find("StartFragment:").unwrap() + 14..][..10]
      .parse()
      .unwrap();
    assert!(data[at..].starts_with("<p>"));
    assert_eq!(unwrap(&data).as_deref(), Some(fragment));
    // A browser's own, with offsets that are wrong.
    let odd = "Version:0.9\r\nStartFragment:9999\r\nEndFragment:99999\r\n<html><!--StartFragment--><i>x</i><!--EndFragment--></html>";
    assert_eq!(unwrap(odd).as_deref(), Some("<i>x</i>"));
  }
}
