use alloc::string::String;
use alloc::vec::Vec;

/// A token of CSS.
///
/// https://www.w3.org/TR/css-syntax-3/#tokenization
#[derive(Debug, Clone, PartialEq)]
pub enum CssToken {
    /// https://www.w3.org/TR/css-syntax-3/#typedef-hash-token
    ///
    /// The value does not include the `#`.
    HashToken(String),
    /// https://www.w3.org/TR/css-syntax-3/#typedef-delim-token
    Delim(char),
    /// https://www.w3.org/TR/css-syntax-3/#typedef-number-token
    Number(f64),
    /// https://www.w3.org/TR/css-syntax-3/#typedef-colon-token
    Colon,
    /// https://www.w3.org/TR/css-syntax-3/#typedef-semicolon-token
    SemiColon,
    /// https://www.w3.org/TR/css-syntax-3/#typedef-ident-token
    Ident(String),
    /// https://www.w3.org/TR/css-syntax-3/#typedef-string-token
    StringToken(String),
    /// https://www.w3.org/TR/css-syntax-3/#typedef-at-keyword-token
    AtKeyword(String),
    /// https://www.w3.org/TR/css-syntax-3/#tokendef-open-paren
    OpenParenthesis,
    /// https://www.w3.org/TR/css-syntax-3/#tokendef-close-paren
    CloseParenthesis,
    /// https://www.w3.org/TR/css-syntax-3/#tokendef-open-curly
    OpenCurly,
    /// https://www.w3.org/TR/css-syntax-3/#tokendef-close-curly
    CloseCurly,
}

/// Characters that can appear in an identifier or a name.
fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// Turns a CSS string into tokens.
///
/// Only the tokens the browser needs are produced. Characters without a
/// dedicated token become `Delim`, and unterminated strings or comments end at
/// end of input instead of panicking.
pub struct CssTokenizer {
    pos: usize,
    input: Vec<char>,
}

impl CssTokenizer {
    pub fn new(css: &str) -> Self {
        Self {
            pos: 0,
            input: css.chars().collect(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.input.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    /// Skips whitespace and `/* ... */` comments.
    fn skip_trivia(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_ascii_whitespace() => {
                    self.bump();
                }
                Some('/') if self.input.get(self.pos + 1) == Some(&'*') => {
                    self.bump();
                    self.bump();
                    while let Some(c) = self.bump() {
                        if c == '*' && self.peek() == Some('/') {
                            self.bump();
                            break;
                        }
                    }
                }
                _ => return,
            }
        }
    }

    /// https://www.w3.org/TR/css-syntax-3/#consume-name
    fn consume_name(&mut self) -> String {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if !is_name_char(c) {
                break;
            }
            self.bump();
            name.push(c);
        }
        name
    }

    /// https://www.w3.org/TR/css-syntax-3/#consume-string-token
    fn consume_string(&mut self, quote: char) -> String {
        let mut s = String::new();
        while let Some(c) = self.bump() {
            if c == quote {
                break;
            }
            if c == '\\' {
                if let Some(escaped) = self.bump() {
                    s.push(escaped);
                }
                continue;
            }
            s.push(c);
        }
        s
    }

    /// https://www.w3.org/TR/css-syntax-3/#consume-number
    ///
    /// Negative numbers are not supported yet, so `-` starts an identifier.
    fn consume_number(&mut self) -> f64 {
        let mut integer = 0.0_f64;
        let mut fraction = 0.0_f64;
        let mut fraction_place = 1.0_f64;
        let mut in_fraction = false;

        while let Some(c) = self.peek() {
            match c {
                '0'..='9' => {
                    self.bump();
                    let digit = f64::from(c as u8 - b'0');
                    if in_fraction {
                        fraction_place /= 10.0;
                        fraction += digit * fraction_place;
                    } else {
                        integer = integer * 10.0 + digit;
                    }
                }
                '.' if !in_fraction => {
                    self.bump();
                    in_fraction = true;
                }
                _ => break,
            }
        }

        integer + fraction
    }
}

impl Iterator for CssTokenizer {
    type Item = CssToken;

    /// https://www.w3.org/TR/css-syntax-3/#consume-token
    fn next(&mut self) -> Option<Self::Item> {
        self.skip_trivia();
        let c = self.peek()?;

        let token = match c {
            '(' => {
                self.bump();
                CssToken::OpenParenthesis
            }
            ')' => {
                self.bump();
                CssToken::CloseParenthesis
            }
            '{' => {
                self.bump();
                CssToken::OpenCurly
            }
            '}' => {
                self.bump();
                CssToken::CloseCurly
            }
            ':' => {
                self.bump();
                CssToken::Colon
            }
            ';' => {
                self.bump();
                CssToken::SemiColon
            }
            '"' | '\'' => {
                self.bump();
                CssToken::StringToken(self.consume_string(c))
            }
            '0'..='9' => CssToken::Number(self.consume_number()),
            '#' => {
                self.bump();
                match self.peek() {
                    Some(next) if is_name_char(next) => CssToken::HashToken(self.consume_name()),
                    _ => CssToken::Delim('#'),
                }
            }
            '@' => {
                self.bump();
                match self.peek() {
                    Some(next) if is_name_char(next) => CssToken::AtKeyword(self.consume_name()),
                    _ => CssToken::Delim('@'),
                }
            }
            '-' | 'a'..='z' | 'A'..='Z' | '_' => CssToken::Ident(self.consume_name()),
            other => {
                self.bump();
                CssToken::Delim(other)
            }
        };

        Some(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    fn tokens(css: &str) -> Vec<CssToken> {
        CssTokenizer::new(css).collect()
    }

    fn ident(s: &str) -> CssToken {
        CssToken::Ident(s.to_string())
    }

    #[test]
    fn empty() {
        assert!(tokens("").is_empty());
    }

    #[test]
    fn one_rule() {
        assert_eq!(
            tokens("p { color: red; }"),
            vec![
                ident("p"),
                CssToken::OpenCurly,
                ident("color"),
                CssToken::Colon,
                ident("red"),
                CssToken::SemiColon,
                CssToken::CloseCurly,
            ]
        );
    }

    #[test]
    fn id_selector_value_excludes_the_hash() {
        assert_eq!(
            tokens("#id { color: red; }"),
            vec![
                CssToken::HashToken("id".to_string()),
                CssToken::OpenCurly,
                ident("color"),
                CssToken::Colon,
                ident("red"),
                CssToken::SemiColon,
                CssToken::CloseCurly,
            ]
        );
    }

    #[test]
    fn class_selector() {
        assert_eq!(
            tokens(".class { color: red; }"),
            vec![
                CssToken::Delim('.'),
                ident("class"),
                CssToken::OpenCurly,
                ident("color"),
                CssToken::Colon,
                ident("red"),
                CssToken::SemiColon,
                CssToken::CloseCurly,
            ]
        );
    }

    #[test]
    fn multiple_rules_with_string_and_number() {
        assert_eq!(
            tokens("p { content: \"Hey\"; } h1 { font-size: 40; color: blue; }"),
            vec![
                ident("p"),
                CssToken::OpenCurly,
                ident("content"),
                CssToken::Colon,
                CssToken::StringToken("Hey".to_string()),
                CssToken::SemiColon,
                CssToken::CloseCurly,
                ident("h1"),
                CssToken::OpenCurly,
                ident("font-size"),
                CssToken::Colon,
                CssToken::Number(40.0),
                CssToken::SemiColon,
                ident("color"),
                CssToken::Colon,
                ident("blue"),
                CssToken::SemiColon,
                CssToken::CloseCurly,
            ]
        );
    }

    #[test]
    fn decimal_number() {
        assert_eq!(
            tokens("margin: 1.5;"),
            vec![
                ident("margin"),
                CssToken::Colon,
                CssToken::Number(1.5),
                CssToken::SemiColon,
            ]
        );
    }

    #[test]
    fn whitespace_and_comments_are_skipped() {
        assert_eq!(
            tokens("/* comment */\n\tp {\r\n  color:\n red; } /* tail"),
            tokens("p { color: red; }")
        );
    }

    #[test]
    fn at_keyword() {
        assert_eq!(
            tokens("@media {}"),
            vec![
                CssToken::AtKeyword("media".to_string()),
                CssToken::OpenCurly,
                CssToken::CloseCurly,
            ]
        );
    }

    #[test]
    fn stray_hash_and_at_sign_are_delimiters() {
        assert_eq!(
            tokens("# @"),
            vec![CssToken::Delim('#'), CssToken::Delim('@')]
        );
    }

    #[test]
    fn unsupported_characters_become_delimiters() {
        assert_eq!(
            tokens("a > b [x] ~ + * , ."),
            vec![
                ident("a"),
                CssToken::Delim('>'),
                ident("b"),
                CssToken::Delim('['),
                ident("x"),
                CssToken::Delim(']'),
                CssToken::Delim('~'),
                CssToken::Delim('+'),
                CssToken::Delim('*'),
                CssToken::Delim(','),
                CssToken::Delim('.'),
            ]
        );
    }

    #[test]
    fn hyphen_starts_an_identifier() {
        assert_eq!(tokens("-webkit-foo"), vec![ident("-webkit-foo")]);
    }

    #[test]
    fn string_with_escaped_quote_and_unterminated_string() {
        assert_eq!(
            tokens("content: 'a\\'b'"),
            vec![
                ident("content"),
                CssToken::Colon,
                CssToken::StringToken("a'b".to_string()),
            ]
        );
        assert_eq!(
            tokens("content: \"abc"),
            vec![
                ident("content"),
                CssToken::Colon,
                CssToken::StringToken("abc".to_string()),
            ]
        );
    }

    #[test]
    fn parentheses() {
        assert_eq!(
            tokens("rgb(1)"),
            vec![
                ident("rgb"),
                CssToken::OpenParenthesis,
                CssToken::Number(1.0),
                CssToken::CloseParenthesis,
            ]
        );
    }
}
