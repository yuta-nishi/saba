use crate::renderer::css::token::CssToken;
use crate::renderer::css::token::CssTokenizer;
use alloc::string::String;
use alloc::vec::Vec;
use core::iter::Peekable;

/// Parses a CSS token stream into a style sheet.
///
/// Only simple selectors (type, class, id) and declarations whose value is a
/// single token are supported. Anything else is skipped or recorded as
/// `Selector::UnknownSelector`, and malformed input never panics.
#[derive(Debug, Clone)]
pub struct CssParser {
    tokens: Peekable<CssTokenizer>,
}

impl CssParser {
    pub fn new(tokenizer: CssTokenizer) -> Self {
        Self {
            tokens: tokenizer.peekable(),
        }
    }

    /// https://www.w3.org/TR/css-syntax-3/#parse-stylesheet
    pub fn parse_stylesheet(&mut self) -> StyleSheet {
        StyleSheet {
            rules: self.consume_list_of_rules(),
        }
    }

    /// https://www.w3.org/TR/css-syntax-3/#consume-a-list-of-rules
    fn consume_list_of_rules(&mut self) -> Vec<QualifiedRule> {
        let mut rules = Vec::new();
        loop {
            match self.tokens.peek() {
                None => return rules,
                Some(CssToken::AtKeyword(_)) => self.skip_at_rule(),
                Some(_) => match self.consume_qualified_rule() {
                    Some(rule) => rules.push(rule),
                    None => return rules,
                },
            }
        }
    }

    /// Consumes an at-rule, which the browser does not support yet.
    fn skip_at_rule(&mut self) {
        // The `@keyword` token.
        self.tokens.next();
        // The prelude ends at `;` or the start of a block.
        loop {
            match self.tokens.next() {
                None => return,
                Some(CssToken::SemiColon) => return,
                Some(CssToken::OpenCurly) => break,
                Some(_) => {}
            }
        }
        // Skip the block, counting nested braces.
        let mut depth = 1_usize;
        loop {
            match self.tokens.next() {
                None => return,
                Some(CssToken::OpenCurly) => depth += 1,
                Some(CssToken::CloseCurly) => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                Some(_) => {}
            }
        }
    }

    /// https://www.w3.org/TR/css-syntax-3/#consume-qualified-rule
    fn consume_qualified_rule(&mut self) -> Option<QualifiedRule> {
        let mut selector = self.consume_selector();

        loop {
            match self.tokens.next() {
                None => return None,
                Some(CssToken::OpenCurly) => break,
                // A selector we cannot represent, such as a descendant
                // combinator or a pseudo-class.
                Some(_) => selector = Selector::UnknownSelector,
            }
        }

        let declarations = self.consume_list_of_declarations();
        Some(QualifiedRule {
            selector,
            declarations,
        })
    }

    fn consume_selector(&mut self) -> Selector {
        match self.tokens.next() {
            Some(CssToken::Ident(name)) => Selector::TypeSelector(name),
            Some(CssToken::HashToken(id)) => Selector::IdSelector(id),
            Some(CssToken::Delim('.')) => match self.tokens.next() {
                Some(CssToken::Ident(name)) => Selector::ClassSelector(name),
                _ => Selector::UnknownSelector,
            },
            _ => Selector::UnknownSelector,
        }
    }

    /// https://www.w3.org/TR/css-syntax-3/#consume-a-list-of-declarations
    fn consume_list_of_declarations(&mut self) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        loop {
            match self.tokens.next() {
                None => return declarations,
                Some(CssToken::CloseCurly) => return declarations,
                Some(CssToken::SemiColon) => {}
                Some(CssToken::AtKeyword(_)) => self.skip_at_rule(),
                Some(CssToken::Ident(property)) => {
                    if let Some(declaration) = self.consume_declaration(property) {
                        declarations.push(declaration);
                    }
                }
                Some(_) => {}
            }
        }
    }

    /// Consumes the rest of a declaration after its property name.
    fn consume_declaration(&mut self, property: String) -> Option<Declaration> {
        if self.tokens.next() != Some(CssToken::Colon) {
            return None;
        }

        let at_end = matches!(
            self.tokens.peek(),
            None | Some(CssToken::SemiColon) | Some(CssToken::CloseCurly)
        );
        if at_end {
            return None;
        }
        let value = self.tokens.next()?;

        // The value is a single token; skip any remaining tokens of the value
        // up to the end of the declaration.
        loop {
            let at_boundary = matches!(
                self.tokens.peek(),
                None | Some(CssToken::SemiColon) | Some(CssToken::CloseCurly)
            );
            if at_boundary {
                break;
            }
            self.tokens.next();
        }

        Some(Declaration { property, value })
    }
}

/// https://www.w3.org/TR/cssom-1/#cssstylesheet
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleSheet {
    /// https://drafts.csswg.org/cssom/#dom-cssstylesheet-cssrules
    pub rules: Vec<QualifiedRule>,
}

impl StyleSheet {
    pub fn new() -> Self {
        Self::default()
    }
}

/// https://www.w3.org/TR/css-syntax-3/#qualified-rule
#[derive(Debug, Clone, PartialEq)]
pub struct QualifiedRule {
    /// https://www.w3.org/TR/selectors-4/#typedef-selector-list
    pub selector: Selector,
    /// https://www.w3.org/TR/css-syntax-3/#parse-a-list-of-declarations
    pub declarations: Vec<Declaration>,
}

/// https://www.w3.org/TR/selectors-4/
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selector {
    /// https://www.w3.org/TR/selectors-4/#type-selectors
    TypeSelector(String),
    /// https://www.w3.org/TR/selectors-4/#class-html
    ClassSelector(String),
    /// https://www.w3.org/TR/selectors-4/#id-selectors
    IdSelector(String),
    /// A selector the parser does not support.
    UnknownSelector,
}

/// https://www.w3.org/TR/css-syntax-3/#declaration
#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub property: String,
    pub value: ComponentValue,
}

/// The value of a declaration. One token is enough for the properties the
/// browser supports so far.
pub type ComponentValue = CssToken;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    fn parse(css: &str) -> StyleSheet {
        CssParser::new(CssTokenizer::new(css)).parse_stylesheet()
    }

    fn declaration(property: &str, value: CssToken) -> Declaration {
        Declaration {
            property: property.to_string(),
            value,
        }
    }

    #[test]
    fn empty() {
        assert!(parse("").rules.is_empty());
    }

    #[test]
    fn one_rule() {
        assert_eq!(
            parse("p { color: red; }").rules,
            vec![QualifiedRule {
                selector: Selector::TypeSelector("p".to_string()),
                declarations: vec![declaration("color", CssToken::Ident("red".to_string()))],
            }]
        );
    }

    #[test]
    fn id_selector() {
        assert_eq!(
            parse("#id { color: red; }").rules,
            vec![QualifiedRule {
                selector: Selector::IdSelector("id".to_string()),
                declarations: vec![declaration("color", CssToken::Ident("red".to_string()))],
            }]
        );
    }

    #[test]
    fn class_selector() {
        assert_eq!(
            parse(".class { color: red; }").rules,
            vec![QualifiedRule {
                selector: Selector::ClassSelector("class".to_string()),
                declarations: vec![declaration("color", CssToken::Ident("red".to_string()))],
            }]
        );
    }

    #[test]
    fn multiple_rules_with_string_and_number() {
        assert_eq!(
            parse("p { content: \"Hey\"; } h1 { font-size: 40; color: blue; }").rules,
            vec![
                QualifiedRule {
                    selector: Selector::TypeSelector("p".to_string()),
                    declarations: vec![declaration(
                        "content",
                        CssToken::StringToken("Hey".to_string())
                    )],
                },
                QualifiedRule {
                    selector: Selector::TypeSelector("h1".to_string()),
                    declarations: vec![
                        declaration("font-size", CssToken::Number(40.0)),
                        declaration("color", CssToken::Ident("blue".to_string())),
                    ],
                },
            ]
        );
    }

    #[test]
    fn unsupported_selectors_are_unknown() {
        for css in [
            "div p { color: red; }",
            "a:hover { color: red; }",
            "p.a { color: red; }",
        ] {
            let rules = parse(css).rules;
            assert_eq!(rules.len(), 1);
            assert_eq!(rules[0].selector, Selector::UnknownSelector);
        }
    }

    #[test]
    fn at_rules_are_skipped() {
        let rules =
            parse("@media screen { p { color: red; } } @import \"x.css\"; h1 { color: blue; }")
                .rules;
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].selector, Selector::TypeSelector("h1".to_string()));
    }

    #[test]
    fn only_the_first_token_of_a_value_is_kept() {
        assert_eq!(
            parse("p { margin: 1px 2px; color: red; }").rules[0].declarations,
            vec![
                declaration("margin", CssToken::Number(1.0)),
                declaration("color", CssToken::Ident("red".to_string())),
            ]
        );
    }

    #[test]
    fn malformed_input_does_not_panic() {
        assert!(parse("p { color red; }").rules[0].declarations.is_empty());
        assert!(parse("p { color: }").rules[0].declarations.is_empty());
        assert!(parse("p {").rules[0].declarations.is_empty());
        assert!(parse("p { color: red").rules[0].declarations.len() == 1);
        assert!(parse("@media {").rules.is_empty());
    }
}
