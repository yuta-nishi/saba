use crate::renderer::dom::node::Element;
use crate::renderer::dom::node::ElementKind;
use crate::renderer::dom::node::Node;
use crate::renderer::dom::node::NodeKind;
use crate::renderer::dom::node::Window;
use crate::renderer::html::attribute::Attribute;
use crate::renderer::html::token::HtmlToken;
use crate::renderer::html::token::HtmlTokenizer;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

/// https://html.spec.whatwg.org/multipage/parsing.html#the-insertion-mode
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum InsertionMode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    AfterHead,
    InBody,
    Text,
    AfterBody,
    AfterAfterBody,
}

/// Builds a DOM tree from an HTML token stream.
///
/// Only the insertion modes and elements the browser supports are
/// implemented. Unsupported tags are ignored and stray end tags never panic.
#[derive(Debug, Clone)]
pub struct HtmlParser {
    window: Rc<RefCell<Window>>,
    mode: InsertionMode,
    /// https://html.spec.whatwg.org/multipage/parsing.html#original-insertion-mode
    original_mode: InsertionMode,
    /// https://html.spec.whatwg.org/multipage/parsing.html#the-stack-of-open-elements
    stack_of_open_elements: Vec<Rc<RefCell<Node>>>,
    tokenizer: HtmlTokenizer,
}

impl HtmlParser {
    pub fn new(tokenizer: HtmlTokenizer) -> Self {
        Self {
            window: Window::new(),
            mode: InsertionMode::Initial,
            original_mode: InsertionMode::InBody,
            stack_of_open_elements: Vec::new(),
            tokenizer,
        }
    }

    pub fn construct_tree(&mut self) -> Rc<RefCell<Window>> {
        while let Some(token) = self.tokenizer.next() {
            self.process_token(token);
        }
        self.window.clone()
    }

    /// Handles a token, reprocessing it in the new mode when a handler asks
    /// to.
    fn process_token(&mut self, token: HtmlToken) {
        let mut token = Some(token);
        while let Some(current) = token.take() {
            token = match self.mode {
                InsertionMode::Initial => self.initial(current),
                InsertionMode::BeforeHtml => self.before_html(current),
                InsertionMode::BeforeHead => self.before_head(current),
                InsertionMode::InHead => self.in_head(current),
                InsertionMode::AfterHead => self.after_head(current),
                InsertionMode::InBody => self.in_body(current),
                InsertionMode::Text => self.text(current),
                InsertionMode::AfterBody => self.after_body(current),
                InsertionMode::AfterAfterBody => self.after_after_body(current),
            };
        }
    }

    fn initial(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match token {
            // The book does not support DOCTYPE tokens, so `<!doctype html>`
            // arrives as character tokens. They are ignored here.
            HtmlToken::Char(_) => None,
            other => {
                self.mode = InsertionMode::BeforeHtml;
                Some(other)
            }
        }
    }

    fn before_html(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match &token {
            HtmlToken::Char(c) if c.is_ascii_whitespace() => None,
            HtmlToken::StartTag {
                tag, attributes, ..
            } if matches!(ElementKind::from_name(tag), Some(ElementKind::Html)) => {
                let attributes = attributes.clone();
                self.insert_element("html", attributes);
                self.mode = InsertionMode::BeforeHead;
                None
            }
            HtmlToken::EndTag { tag } if !is_head_scope_end_tag(tag) => None,
            _ => {
                self.insert_element("html", Vec::new());
                self.mode = InsertionMode::BeforeHead;
                Some(token)
            }
        }
    }

    fn before_head(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match &token {
            HtmlToken::Char(c) if c.is_ascii_whitespace() => None,
            HtmlToken::StartTag {
                tag, attributes, ..
            } if matches!(ElementKind::from_name(tag), Some(ElementKind::Head)) => {
                let attributes = attributes.clone();
                self.insert_element("head", attributes);
                self.mode = InsertionMode::InHead;
                None
            }
            HtmlToken::EndTag { tag } if !is_head_scope_end_tag(tag) => None,
            _ => {
                self.insert_element("head", Vec::new());
                self.mode = InsertionMode::InHead;
                Some(token)
            }
        }
    }

    fn in_head(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match &token {
            HtmlToken::Char(c) if c.is_ascii_whitespace() => {
                let c = *c;
                self.insert_character(c);
                None
            }
            HtmlToken::StartTag {
                tag, attributes, ..
            } => match ElementKind::from_name(tag) {
                Some(ElementKind::Style | ElementKind::Script) => {
                    let tag = tag.clone();
                    let attributes = attributes.clone();
                    self.insert_element(&tag, attributes);
                    self.original_mode = self.mode;
                    self.mode = InsertionMode::Text;
                    None
                }
                Some(ElementKind::Head) => None,
                Some(_) => {
                    self.pop_until(ElementKind::Head);
                    self.mode = InsertionMode::AfterHead;
                    Some(token)
                }
                // Tags such as <meta> and <title> are not supported yet.
                None => None,
            },
            HtmlToken::EndTag { tag } => match ElementKind::from_name(tag) {
                Some(ElementKind::Head) => {
                    self.pop_until(ElementKind::Head);
                    self.mode = InsertionMode::AfterHead;
                    None
                }
                Some(ElementKind::Body | ElementKind::Html) => {
                    self.pop_until(ElementKind::Head);
                    self.mode = InsertionMode::AfterHead;
                    Some(token)
                }
                Some(_) => None,
                None if tag == "br" => {
                    self.pop_until(ElementKind::Head);
                    self.mode = InsertionMode::AfterHead;
                    Some(token)
                }
                None => None,
            },
            HtmlToken::Char(_) => {
                self.pop_until(ElementKind::Head);
                self.mode = InsertionMode::AfterHead;
                Some(token)
            }
        }
    }

    fn after_head(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match &token {
            HtmlToken::Char(c) if c.is_ascii_whitespace() => {
                let c = *c;
                self.insert_character(c);
                None
            }
            HtmlToken::StartTag {
                tag, attributes, ..
            } => match ElementKind::from_name(tag) {
                Some(ElementKind::Head) => None,
                Some(ElementKind::Body) => {
                    let attributes = attributes.clone();
                    self.insert_element("body", attributes);
                    self.mode = InsertionMode::InBody;
                    None
                }
                _ => {
                    self.insert_element("body", Vec::new());
                    self.mode = InsertionMode::InBody;
                    Some(token)
                }
            },
            HtmlToken::EndTag { tag } if !is_head_scope_end_tag(tag) => None,
            _ => {
                self.insert_element("body", Vec::new());
                self.mode = InsertionMode::InBody;
                Some(token)
            }
        }
    }

    fn in_body(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match &token {
            HtmlToken::Char(c) => {
                let c = *c;
                self.insert_character(c);
                None
            }
            HtmlToken::StartTag {
                tag, attributes, ..
            } => match ElementKind::from_name(tag) {
                Some(ElementKind::Html | ElementKind::Head | ElementKind::Body) | None => None,
                Some(ElementKind::Style | ElementKind::Script) => {
                    let tag = tag.clone();
                    let attributes = attributes.clone();
                    self.insert_element(&tag, attributes);
                    self.original_mode = self.mode;
                    self.mode = InsertionMode::Text;
                    None
                }
                Some(_) => {
                    let tag = tag.clone();
                    let attributes = attributes.clone();
                    self.insert_element(&tag, attributes);
                    None
                }
            },
            HtmlToken::EndTag { tag } => match ElementKind::from_name(tag) {
                Some(ElementKind::Body) => {
                    if self.contains(ElementKind::Body) {
                        self.pop_until(ElementKind::Body);
                        self.mode = InsertionMode::AfterBody;
                    }
                    None
                }
                Some(ElementKind::Html) => {
                    if self.contains(ElementKind::Body) {
                        self.pop_until(ElementKind::Body);
                        self.mode = InsertionMode::AfterBody;
                        Some(token)
                    } else {
                        None
                    }
                }
                Some(kind) => {
                    if self.contains(kind) {
                        self.pop_until(kind);
                    }
                    None
                }
                None => None,
            },
        }
    }

    /// Character data inside `<style>` or `<script>`.
    fn text(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match &token {
            HtmlToken::Char(c) => {
                let c = *c;
                self.insert_character(c);
                None
            }
            HtmlToken::EndTag { tag } => {
                if let Some(kind @ (ElementKind::Style | ElementKind::Script)) =
                    ElementKind::from_name(tag)
                    && self.contains(kind)
                {
                    self.pop_until(kind);
                    self.mode = self.original_mode;
                }
                None
            }
            HtmlToken::StartTag { .. } => None,
        }
    }

    fn after_body(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match &token {
            HtmlToken::Char(_) => None,
            HtmlToken::EndTag { tag }
                if matches!(ElementKind::from_name(tag), Some(ElementKind::Html)) =>
            {
                self.mode = InsertionMode::AfterAfterBody;
                None
            }
            _ => {
                self.mode = InsertionMode::InBody;
                Some(token)
            }
        }
    }

    fn after_after_body(&mut self, token: HtmlToken) -> Option<HtmlToken> {
        match &token {
            HtmlToken::Char(_) => None,
            _ => {
                self.mode = InsertionMode::InBody;
                Some(token)
            }
        }
    }

    fn current_node(&self) -> Option<Rc<RefCell<Node>>> {
        self.stack_of_open_elements.last().cloned()
    }

    fn contains(&self, kind: ElementKind) -> bool {
        self.stack_of_open_elements
            .iter()
            .any(|node| node.borrow().element_kind() == Some(kind))
    }

    fn pop_until(&mut self, kind: ElementKind) {
        while let Some(node) = self.stack_of_open_elements.pop() {
            if node.borrow().element_kind() == Some(kind) {
                return;
            }
        }
    }

    fn insert_element(&mut self, tag: &str, attributes: Vec<Attribute>) {
        let element = Element::new(tag, attributes).expect("unsupported element name");
        let node = Rc::new(RefCell::new(Node::new(NodeKind::Element(element))));
        let parent = self
            .current_node()
            .unwrap_or_else(|| self.window.borrow().document());
        Node::append_child(&parent, node.clone());
        self.stack_of_open_elements.push(node);
    }

    /// Appends a character to the current node. Consecutive characters share
    /// one text node, and whitespace that would start a new text node is
    /// dropped.
    fn insert_character(&mut self, c: char) {
        let Some(current) = self.current_node() else {
            return;
        };
        let last_child = current.borrow().last_child().upgrade();
        if let Some(last_child) = last_child
            && last_child.borrow_mut().append_text(c)
        {
            return;
        }
        if c.is_ascii_whitespace() {
            return;
        }
        let node = Rc::new(RefCell::new(Node::new(NodeKind::Text(String::from(c)))));
        Node::append_child(&current, node);
    }
}

/// End tags that the head-related insertion modes handle as "anything else".
/// https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-beforehtml
fn is_head_scope_end_tag(tag: &str) -> bool {
    matches!(
        ElementKind::from_name(tag),
        Some(ElementKind::Html | ElementKind::Head | ElementKind::Body)
    ) || tag == "br"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::dom::node::NodeKind;
    use alloc::string::ToString;

    fn parse(html: &str) -> Rc<RefCell<Window>> {
        HtmlParser::new(HtmlTokenizer::new(html)).construct_tree()
    }

    fn element_name(node: &Rc<RefCell<Node>>) -> Option<String> {
        node.borrow()
            .element_kind()
            .map(|kind| String::from(kind.name()))
    }

    fn html_body_branch(window: &Rc<RefCell<Window>>) -> (Rc<RefCell<Node>>, Rc<RefCell<Node>>) {
        let document = window.borrow().document();
        let html = document.borrow().first_child().expect("no html element");
        let head = html.borrow().first_child().expect("no head element");
        let body = head.borrow().next_sibling().expect("no body element");
        (head, body)
    }

    #[test]
    fn empty_document() {
        let window = parse("");
        let document = window.borrow().document();
        assert_eq!(document.borrow().kind(), &NodeKind::Document);
        assert!(document.borrow().first_child().is_none());
    }

    #[test]
    fn head_and_body() {
        let window = parse("<html><head></head><body></body></html>");
        let document = window.borrow().document();
        let html = document.borrow().first_child().expect("no html element");
        assert_eq!(element_name(&html), Some("html".to_string()));

        let (head, body) = html_body_branch(&window);
        assert_eq!(element_name(&head), Some("head".to_string()));
        assert_eq!(element_name(&body), Some("body".to_string()));
        assert!(head.borrow().first_child().is_none());
        assert!(body.borrow().first_child().is_none());
    }

    #[test]
    fn text_in_body() {
        let window = parse("<html><head></head><body>text</body></html>");
        let (_, body) = html_body_branch(&window);
        let text = body.borrow().first_child().expect("no text node");
        assert_eq!(text.borrow().kind(), &NodeKind::Text("text".to_string()));
    }

    #[test]
    fn nested_elements_and_attributes() {
        let window = parse("<html><head></head><body><p><a foo=bar>text</a></p></body></html>");
        let (_, body) = html_body_branch(&window);
        let p = body.borrow().first_child().expect("no p element");
        assert_eq!(element_name(&p), Some("p".to_string()));

        let a = p.borrow().first_child().expect("no a element");
        assert_eq!(element_name(&a), Some("a".to_string()));
        let attributes = a
            .borrow()
            .get_element()
            .expect("not an element")
            .attributes()
            .to_vec();
        assert_eq!(attributes.len(), 1);
        assert_eq!(attributes[0].name(), "foo");
        assert_eq!(attributes[0].value(), "bar");

        let text = a.borrow().first_child().expect("no text node");
        assert_eq!(text.borrow().kind(), &NodeKind::Text("text".to_string()));
    }

    #[test]
    fn omitted_head_and_body_are_inserted() {
        let window = parse("<p>hi");
        let (head, body) = html_body_branch(&window);
        assert_eq!(element_name(&head), Some("head".to_string()));
        let p = body.borrow().first_child().expect("no p element");
        assert_eq!(element_name(&p), Some("p".to_string()));
        let text = p.borrow().first_child().expect("no text node");
        assert_eq!(text.borrow().kind(), &NodeKind::Text("hi".to_string()));
    }

    #[test]
    fn style_and_script_text_is_kept() {
        let window = parse(
            "<html><head><style>p { color: red; }</style><script>if (a < b) {}</script></head><body></body></html>",
        );
        let (head, _) = html_body_branch(&window);
        let style = head.borrow().first_child().expect("no style element");
        assert_eq!(element_name(&style), Some("style".to_string()));
        let style_text = style.borrow().first_child().expect("no style text");
        assert_eq!(
            style_text.borrow().kind(),
            &NodeKind::Text("p { color: red; }".to_string())
        );

        let script = style.borrow().next_sibling().expect("no script element");
        assert_eq!(element_name(&script), Some("script".to_string()));
        let script_text = script.borrow().first_child().expect("no script text");
        assert_eq!(
            script_text.borrow().kind(),
            &NodeKind::Text("if (a < b) {}".to_string())
        );
    }

    #[test]
    fn stray_end_tags_and_unknown_tags_are_ignored() {
        let window = parse(
            "<html><head></head><body></p></div><meta x><h1 id='title'>H1</h1></body></html>",
        );
        let (_, body) = html_body_branch(&window);
        let h1 = body.borrow().first_child().expect("no h1 element");
        assert_eq!(element_name(&h1), Some("h1".to_string()));
        let attributes = h1
            .borrow()
            .get_element()
            .expect("not an element")
            .attributes()
            .to_vec();
        assert_eq!(attributes[0].name(), "id");
        assert_eq!(attributes[0].value(), "title");
    }

    #[test]
    fn unclosed_elements_end_at_eof() {
        let window = parse("<html><body><p>text");
        let (_, body) = html_body_branch(&window);
        let p = body.borrow().first_child().expect("no p element");
        let text = p.borrow().first_child().expect("no text node");
        assert_eq!(text.borrow().kind(), &NodeKind::Text("text".to_string()));
    }
}
