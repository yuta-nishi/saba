use crate::renderer::html::attribute::Attribute;
use alloc::collections::VecDeque;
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
}

/// Builds the tag that is currently being tokenized.
#[derive(Debug, Clone)]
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

    fn push_attribute_name(&mut self, c: char) {
        self.attributes
            .last_mut()
            .expect("no attribute has been started")
            .push_name(c);
    }

    fn push_attribute_value(&mut self, c: char) {
        self.attributes
            .last_mut()
            .expect("no attribute has been started")
            .push_value(c);
    }
}

/// Turns an HTML string into tokens.
///
/// Malformed input never panics: an unfinished tag is dropped and iteration
/// ends.
#[derive(Debug, Clone)]
pub struct HtmlTokenizer {
    state: State,
    input: Vec<char>,
    pos: usize,
    reconsume: bool,
    current: Option<TagBuilder>,
    buf: String,
    /// Characters to emit before reading more input, such as the `<` and `/`
    /// of a failed end tag.
    pending: VecDeque<char>,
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
            pending: VecDeque::new(),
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

    fn tag(&mut self) -> &mut TagBuilder {
        self.current.as_mut().expect("no tag is being tokenized")
    }

    fn finish_tag(&mut self) -> HtmlToken {
        self.current
            .take()
            .expect("no tag is being tokenized")
            .into_token()
    }

    fn start_attribute(&mut self) {
        self.tag().start_attribute();
    }

    fn append_tag_name(&mut self, c: char) {
        self.tag().push_name(c);
    }

    fn append_attribute_name(&mut self, c: char) {
        self.tag().push_attribute_name(c);
    }

    fn append_attribute_value(&mut self, c: char) {
        self.tag().push_attribute_value(c);
    }

    /// Emits the tag in progress and returns to the data state. A `<script>`
    /// start tag switches to script data so that its contents are not parsed as
    /// tags.
    fn emit_tag(&mut self) -> HtmlToken {
        let token = self.finish_tag();
        self.state = match &token {
            HtmlToken::StartTag {
                tag,
                self_closing: false,
                ..
            } if tag == "script" => State::ScriptData,
            _ => State::Data,
        };
        token
    }
}

impl Iterator for HtmlTokenizer {
    type Item = HtmlToken;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(c) = self.pending.pop_front() {
                return Some(HtmlToken::Char(c));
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
                    // Parse error: emit `<` and `/`, then reconsumes in data.
                    self.pending.push_back('<');
                    self.pending.push_back('/');
                    self.reconsume = true;
                    self.state = State::Data;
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
                        return Some(self.emit_tag());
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
                    if c == '=' {
                        // Parse error: `=` starts the attribute's name.
                        self.start_attribute();
                        self.append_attribute_name('=');
                        self.state = State::AttributeName;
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
                    self.append_attribute_name(c.to_ascii_lowercase());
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
                        return Some(self.emit_tag());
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
                    self.append_attribute_value(c);
                }
                State::AttributeValueSingleQuoted => {
                    if c == '\'' {
                        self.state = State::AfterAttributeValueQuoted;
                        continue;
                    }
                    self.append_attribute_value(c);
                }
                State::AttributeValueUnquoted => {
                    if c.is_ascii_whitespace() {
                        self.state = State::BeforeAttributeName;
                        continue;
                    }
                    if c == '>' {
                        return Some(self.emit_tag());
                    }
                    self.append_attribute_value(c);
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
                        return Some(self.emit_tag());
                    }
                    self.reconsume = true;
                    self.state = State::BeforeAttributeName;
                }
                State::SelfClosingStartTag => {
                    if c == '>' {
                        self.tag().self_closing = true;
                        return Some(self.emit_tag());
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
                    // Parse error: emit `<` and `/`, then reconsumes in script
                    // data.
                    self.pending.push_back('<');
                    self.pending.push_back('/');
                    self.reconsume = true;
                    self.state = State::ScriptData;
                }
                State::ScriptDataEndTagName => {
                    if c == '>' && self.buf.eq_ignore_ascii_case("script") {
                        return Some(self.emit_tag());
                    }
                    if c.is_ascii_alphabetic() {
                        self.buf.push(c);
                        self.append_tag_name(c.to_ascii_lowercase());
                        continue;
                    }
                    // Not the matching end tag: emit `</name` and the current
                    // character as text.
                    self.pending.push_back('<');
                    self.pending.push_back('/');
                    self.pending.extend(self.buf.chars());
                    self.pending.push_back(c);
                    self.buf.clear();
                    self.current = None;
                    self.state = State::ScriptData;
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

    fn chars(text: &str) -> Vec<HtmlToken> {
        text.chars().map(HtmlToken::Char).collect()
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
    fn attribute_without_value() {
        assert_eq!(
            tokens("<p disabled>"),
            vec![HtmlToken::StartTag {
                tag: "p".to_string(),
                self_closing: false,
                attributes: vec![attr("disabled", "")],
            }]
        );
    }

    #[test]
    fn unexpected_equals_sign_starts_an_attribute_name() {
        assert_eq!(
            tokens("<p =x>"),
            vec![HtmlToken::StartTag {
                tag: "p".to_string(),
                self_closing: false,
                attributes: vec![attr("=x", "")],
            }]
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
    fn stray_end_tag_open_emits_lt_slash_and_the_character() {
        assert_eq!(
            tokens("</>"),
            vec![
                HtmlToken::Char('<'),
                HtmlToken::Char('/'),
                HtmlToken::Char('>'),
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
    fn script_end_tag_name_is_case_insensitive() {
        let mut expected = vec![HtmlToken::StartTag {
            tag: "script".to_string(),
            self_closing: false,
            attributes: vec![],
        }];
        expected.extend(chars("x"));
        expected.push(HtmlToken::EndTag {
            tag: "script".to_string(),
        });
        expected.extend(chars("y"));
        assert_eq!(tokens("<script>x</SCRIPT>y"), expected);
    }

    #[test]
    fn script_data_keeps_less_than_and_other_end_tags() {
        let mut expected = vec![HtmlToken::StartTag {
            tag: "script".to_string(),
            self_closing: false,
            attributes: vec![],
        }];
        expected.extend(chars("if (a < b) { }</style>"));
        expected.push(HtmlToken::EndTag {
            tag: "script".to_string(),
        });
        assert_eq!(tokens("<script>if (a < b) { }</style></script>"), expected);
    }

    #[test]
    fn script_data_keeps_a_stray_end_tag_open() {
        let mut expected = vec![HtmlToken::StartTag {
            tag: "script".to_string(),
            self_closing: false,
            attributes: vec![],
        }];
        expected.extend(chars("a</>b"));
        expected.push(HtmlToken::EndTag {
            tag: "script".to_string(),
        });
        assert_eq!(tokens("<script>a</>b</script>"), expected);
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
