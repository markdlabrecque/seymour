/// `text` for an XML element or quoted attribute.
///
/// Characters XML 1.0 forbids are dropped, as no escape can carry them: one pasted into a title
/// would otherwise make the whole document unreadable.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '\t' | '\n' | '\r' => escaped.push(c),
            '\0'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}' => {}
            _ => escaped.push(c),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn it_escapes_markup_and_drops_characters_xml_forbids() {
        // A word processor's soft line break pastes as U+000B.
        assert_eq!(
            escape("Q&A: <\"Tom's\">\u{b}\u{0}\u{ffff}\tcafé\n"),
            "Q&amp;A: &lt;&quot;Tom&apos;s&quot;&gt;\tcafé\n"
        );
    }
}
