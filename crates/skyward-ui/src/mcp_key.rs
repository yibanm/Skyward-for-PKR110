//! User-facing keys stay independent of an HTTP client's header restrictions.
pub fn valid(raw: &str) -> bool {
    !raw.trim().is_empty() && raw.len() <= 1024 && !raw.chars().any(char::is_control)
}

/// Plain header-safe credentials keep their existing configuration. Reserved or
/// non-ASCII text uses an unambiguous ASCII representation shared by both hosts.
pub fn bearer(raw: &str) -> String {
    if !raw.starts_with("skw~") && raw.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~+/-=".contains(&b)) {
        return raw.to_owned();
    }
    use std::fmt::Write;
    let mut out = String::from("skw~");
    for b in raw.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn short_keys_and_phrases_round_trip_without_header_collisions() {
        for s in ["a", " 键🙂 ", "1!?", "a b", "skw~41"] { assert!(valid(s)); assert!(bearer(s).is_ascii()); }
        assert_eq!(bearer("a"), "a"); assert_eq!(bearer(" 键 "), "skw~20e994ae20");
        assert_ne!(bearer(" 键 "), bearer("skw~20e994ae20"));
        for s in ["", "  ", "a\nb", "q\t"] { assert!(!valid(s)); }
    }
}
