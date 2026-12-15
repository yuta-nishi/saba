use crate::renderer::html::attribute::Attribute;
use alloc::string::String;
use alloc::vec::Vec;

/// A token produced by the HTML tokenizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HtmlToken {
    StartTag {
        tag: String,
        self_closing: bool,
        attributes: Vec<Attribute>,
    },
    EndTag {
        tag: String,
    },
    Char(char),
}

/// https://html.spec.whatwg.org/multipage/parsing.html#tokenization
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Data,
    TagOpen,
    EndTagOpen,
    TagName,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDoubleQuoted,
    AttributeValueSingleQuoted,
    AttributeValueUnquoted,
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
    ScriptData,
    ScriptDataLessThanSign,
    ScriptDataEndTagOpen,
    ScriptDataEndTagName,
    TemporaryBuffer,
}

/// Builds the tag that is currently being tokenized.
struct TagBuilder {
    is_end_tag: bool,
    name: String,
    self_closing: bool,
    attributes: Vec<Attribute>,
}

impl TagBuilder {
    fn new(is_end_tag: bool) -> Self {
        Self {
            is_end_tag,
            name: String::new(),
            self_closing: false,
            attributes: Vec::new(),
        }
    }

    fn into_token(self) -> HtmlToken {
        if self.is_end_tag {
            HtmlToken::EndTag { tag: self.name }
        } else {
            HtmlToken::StartTag {
                tag: self.name,
                self_closing: self.self_closing,
                attributes: self.attributes,
            }
        }
    }

    fn start_attribute(&mut self) {
        self.attributes.push(Attribute::new());
    }

    fn push_name(&mut self, c: char) {
        self.name.push(c);
    }

    fn push_attribute_char(&mut self, c: char, is_name: bool) {
        let Some(attribute) = self.attributes.last_mut() else {
            return;
        };
        if is_name {
            attribute.push_name(c);
        } else {
            attribute.push_value(c);
        }
    }
}

/// Turns an HTML string into tokens.
///
/// Malformed input never panics: an unfinished tag is dropped and iteration
/// ends.
pub struct HtmlTokenizer {
    state: State,
    input: Vec<char>,
    pos: usize,
    reconsume: bool,
    current: Option<TagBuilder>,
    buf: String,
}

impl HtmlTokenizer {
    pub fn new(html: &str) -> Self {
        Self {
            state: State::Data,
            input: html.chars().collect(),
            pos: 0,
            reconsume: false,
            current: None,
            buf: String::new(),
        }
    }

    /// Returns the next character of the input, or `None` at the end.
    fn consume(&mut self) -> Option<char> {
        if self.reconsume {
            self.reconsume = false;
            return self
                .pos
                .checked_sub(1)
                .and_then(|i| self.input.get(i))
                .copied();
        }
        let c = self.input.get(self.pos).copied()?;
        self.pos += 1;
        Some(c)
    }

    fn start_tag(&mut self, is_end_tag: bool) {
        self.current = Some(TagBuilder::new(is_end_tag));
    }

    fn emit_current(&mut self) -> Option<HtmlToken> {
        self.current.take().map(TagBuilder::into_token)
    }

    fn start_attribute(&mut self) {
        if let Some(tag) = self.current.as_mut() {
            tag.start_attribute();
        }
    }

    fn append_tag_name(&mut self, c: char) {
        if let Some(tag) = self.current.as_mut() {
            tag.push_name(c);
        }
    }

    fn append_attribute(&mut self, c: char, is_name: bool) {
        if let Some(tag) = self.current.as_mut() {
            tag.push_attribute_char(c, is_name);
        }
    }

    /// Emits the current start tag and returns to the data state. A `<script>`
    /// start tag switches to script data so that its contents are not parsed as
    /// tags.
    fn emit_start_tag(&mut self) -> Option<HtmlToken> {
        let token = self.emit_current();
        self.state = match &token {
            Some(HtmlToken::StartTag {
                tag,
                self_closing: false,
                ..
            }) if tag == "script" => State::ScriptData,
            _ => State::Data,
        };
        token
    }
}

impl Iterator for HtmlTokenizer {
    type Item = HtmlToken;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.state == State::TemporaryBuffer {
                match self.buf.chars().next() {
                    Some(c) => {
                        self.buf.remove(0);
                        return Some(HtmlToken::Char(c));
                    }
                    None => {
                        self.state = State::ScriptData;
                        continue;
                    }
                }
            }

            let Some(c) = self.consume() else {
                // An unfinished tag at the end of the input is dropped.
                return None;
            };

            match self.state {
                State::Data => {
                    if c == '<' {
                        self.state = State::TagOpen;
                        continue;
                    }
                    return Some(HtmlToken::Char(c));
                }
                State::TagOpen => {
                    if c == '/' {
                        self.state = State::EndTagOpen;
                        continue;
                    }
                    if c.is_ascii_alphabetic() {
                        self.reconsume = true;
                        self.state = State::TagName;
                        self.start_tag(false);
                        continue;
                    }
                    self.reconsume = true;
                    self.state = State::Data;
                    return Some(HtmlToken::Char('<'));
                }
                State::EndTagOpen => {
                    if c.is_ascii_alphabetic() {
                        self.reconsume = true;
                        self.state = State::TagName;
                        self.start_tag(true);
                        continue;
                    }
                    self.reconsume = true;
                    self.state = State::Data;
                    return Some(HtmlToken::Char('<'));
                }
                State::TagName => {
                    if c.is_ascii_whitespace() {
                        self.state = State::BeforeAttributeName;
                        continue;
                    }
                    if c == '/' {
                        self.state = State::SelfClosingStartTag;
                        continue;
                    }
                    if c == '>' {
                        return self.emit_start_tag();
                    }
                    self.append_tag_name(c.to_ascii_lowercase());
                }
                State::BeforeAttributeName => {
                    if c.is_ascii_whitespace() {
                        continue;
                    }
                    if c == '/' || c == '>' {
                        self.reconsume = true;
                        self.state = State::AfterAttributeName;
                        continue;
                    }
                    self.reconsume = true;
                    self.state = State::AttributeName;
                    self.start_attribute();
                }
                State::AttributeName => {
                    if c.is_ascii_whitespace() || c == '/' || c == '>' {
                        self.reconsume = true;
                        self.state = State::AfterAttributeName;
                        continue;
                    }
                    if c == '=' {
                        self.state = State::BeforeAttributeValue;
                        continue;
                    }
                    self.append_attribute(c.to_ascii_lowercase(), true);
                }
                State::AfterAttributeName => {
                    if c.is_ascii_whitespace() {
                        continue;
                    }
                    if c == '/' {
                        self.state = State::SelfClosingStartTag;
                        continue;
                    }
                    if c == '=' {
                        self.state = State::BeforeAttributeValue;
                        continue;
                    }
                    if c == '>' {
                        return self.emit_start_tag();
                    }
                    self.reconsume = true;
                    self.state = State::AttributeName;
                    self.start_attribute();
                }
                State::BeforeAttributeValue => {
                    if c.is_ascii_whitespace() {
                        continue;
                    }
                    if c == '"' {
                        self.state = State::AttributeValueDoubleQuoted;
                        continue;
                    }
                    if c == '\'' {
                        self.state = State::AttributeValueSingleQuoted;
                        continue;
                    }
                    self.reconsume = true;
                    self.state = State::AttributeValueUnquoted;
                }
                State::AttributeValueDoubleQuoted => {
                    if c == '"' {
                        self.state = State::AfterAttributeValueQuoted;
                        continue;
                    }
                    self.append_attribute(c, false);
                }
                State::AttributeValueSingleQuoted => {
                    if c == '\'' {
                        self.state = State::AfterAttributeValueQuoted;
                        continue;
                    }
                    self.append_attribute(c, false);
                }
                State::AttributeValueUnquoted => {
                    if c.is_ascii_whitespace() {
                        self.state = State::BeforeAttributeName;
                        continue;
                    }
                    if c == '>' {
                        return self.emit_start_tag();
                    }
                    self.append_attribute(c, false);
                }
                State::AfterAttributeValueQuoted => {
                    if c.is_ascii_whitespace() {
                        self.state = State::BeforeAttributeName;
                        continue;
                    }
                    if c == '/' {
                        self.state = State::SelfClosingStartTag;
                        continue;
                    }
                    if c == '>' {
                        return self.emit_start_tag();
                    }
                    self.reconsume = true;
                    self.state = State::BeforeAttributeName;
                }
                State::SelfClosingStartTag => {
                    if c == '>' {
                        if let Some(tag) = self.current.as_mut() {
                            tag.self_closing = true;
                        }
                        return self.emit_start_tag();
                    }
                    // Not a self-closing tag: ignore the slash and go on.
                    self.state = State::BeforeAttributeName;
                }
                State::ScriptData => {
                    if c == '<' {
                        self.state = State::ScriptDataLessThanSign;
                        continue;
                    }
                    return Some(HtmlToken::Char(c));
                }
                State::ScriptDataLessThanSign => {
                    if c == '/' {
                        self.buf.clear();
                        self.state = State::ScriptDataEndTagOpen;
                        continue;
                    }
                    self.reconsume = true;
                    self.state = State::ScriptData;
                    return Some(HtmlToken::Char('<'));
                }
                State::ScriptDataEndTagOpen => {
                    if c.is_ascii_alphabetic() {
                        self.reconsume = true;
                        self.state = State::ScriptDataEndTagName;
                        self.start_tag(true);
                        continue;
                    }
                    self.reconsume = true;
                    self.state = State::ScriptData;
                    return Some(HtmlToken::Char('<'));
                }
                State::ScriptDataEndTagName => {
                    if c == '>' && self.buf == "script" {
                        self.state = State::Data;
                        return self.emit_current();
                    }
                    if c.is_ascii_alphabetic() {
                        self.buf.push(c);
                        self.append_tag_name(c.to_ascii_lowercase());
                        continue;
                    }
                    // Not the matching end tag: emit what was read as text.
                    let mut text = String::from("</");
                    text.push_str(&self.buf);
                    text.push(c);
                    self.buf = text;
                    self.current = None;
                    self.state = State::TemporaryBuffer;
                }
                State::TemporaryBuffer => {
                    // Drained at the top of `next`.
                    continue;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    fn tokens(html: &str) -> Vec<HtmlToken> {
        HtmlTokenizer::new(html).collect()
    }

    fn attr(name: &str, value: &str) -> Attribute {
        let mut attribute = Attribute::new();
        for c in name.chars() {
            attribute.push_name(c);
        }
        for c in value.chars() {
            attribute.push_value(c);
        }
        attribute
    }

    #[test]
    fn empty() {
        assert!(tokens("").is_empty());
    }

    #[test]
    fn start_and_end_tag() {
        assert_eq!(
            tokens("<body></body>"),
            vec![
                HtmlToken::StartTag {
                    tag: "body".to_string(),
                    self_closing: false,
                    attributes: vec![],
                },
                HtmlToken::EndTag {
                    tag: "body".to_string(),
                },
            ]
        );
    }

    #[test]
    fn attributes_in_quotes_and_unquoted() {
        assert_eq!(
            tokens("<p class=\"A\" id='B' foo=bar></p>"),
            vec![
                HtmlToken::StartTag {
                    tag: "p".to_string(),
                    self_closing: false,
                    attributes: vec![attr("class", "A"), attr("id", "B"), attr("foo", "bar")],
                },
                HtmlToken::EndTag {
                    tag: "p".to_string(),
                },
            ]
        );
    }

    #[test]
    fn self_closing_tag() {
        assert_eq!(
            tokens("<img />"),
            vec![HtmlToken::StartTag {
                tag: "img".to_string(),
                self_closing: true,
                attributes: vec![],
            }]
        );
    }

    #[test]
    fn tag_and_attribute_names_are_lowercased() {
        assert_eq!(
            tokens("<P CLASS=\"A\">"),
            vec![HtmlToken::StartTag {
                tag: "p".to_string(),
                self_closing: false,
                attributes: vec![attr("class", "A")],
            }]
        );
    }

    #[test]
    fn text_is_returned_per_char() {
        assert_eq!(
            tokens("a< b"),
            vec![
                HtmlToken::Char('a'),
                HtmlToken::Char('<'),
                HtmlToken::Char(' '),
                HtmlToken::Char('b'),
            ]
        );
    }

    #[test]
    fn script_contents_are_script_data() {
        assert_eq!(
            tokens("<script>js code;</script>"),
            vec![
                HtmlToken::StartTag {
                    tag: "script".to_string(),
                    self_closing: false,
                    attributes: vec![],
                },
                HtmlToken::Char('j'),
                HtmlToken::Char('s'),
                HtmlToken::Char(' '),
                HtmlToken::Char('c'),
                HtmlToken::Char('o'),
                HtmlToken::Char('d'),
                HtmlToken::Char('e'),
                HtmlToken::Char(';'),
                HtmlToken::EndTag {
                    tag: "script".to_string(),
                },
            ]
        );
    }

    #[test]
    fn script_data_keeps_less_than_and_other_end_tags() {
        let html = "<script>if (a < b) { }</style></script>";
        let tokens = tokens(html);
        let text: String = tokens
            .iter()
            .filter_map(|t| match t {
                HtmlToken::Char(c) => Some(*c),
                _ => None,
            })
            .collect();
        assert_eq!(text, "if (a < b) { }</style>");
        assert_eq!(
            tokens.last(),
            Some(&HtmlToken::EndTag {
                tag: "script".to_string(),
            })
        );
    }

    #[test]
    fn unfinished_tags_do_not_panic() {
        assert!(tokens("<").is_empty());
        assert!(tokens("<p class=").is_empty());
        assert!(tokens("</p").is_empty());
        assert!(tokens("<p foo").is_empty());
        assert_eq!(tokens("<script>abc").len(), 4);
    }
}
