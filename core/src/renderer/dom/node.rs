use crate::renderer::html::attribute::Attribute;
use alloc::rc::Rc;
use alloc::rc::Weak;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

/// https://dom.spec.whatwg.org/#interface-window
#[derive(Debug, Clone)]
pub struct Window {
    document: Rc<RefCell<Node>>,
}

impl Window {
    /// Creates a window with an empty document. The document keeps a weak
    /// reference back to its window.
    pub fn new() -> Rc<RefCell<Self>> {
        let window = Rc::new(RefCell::new(Self {
            document: Rc::new(RefCell::new(Node::new(NodeKind::Document))),
        }));
        window
            .borrow()
            .document
            .borrow_mut()
            .set_window(Rc::downgrade(&window));
        window
    }

    pub fn document(&self) -> Rc<RefCell<Node>> {
        self.document.clone()
    }
}

/// A node of the DOM tree.
///
/// Parent, sibling, and window references are weak so that the tree owns its
/// children only and cannot leak through reference cycles.
#[derive(Debug, Clone)]
pub struct Node {
    kind: NodeKind,
    window: Weak<RefCell<Window>>,
    parent: Weak<RefCell<Node>>,
    first_child: Option<Rc<RefCell<Node>>>,
    last_child: Weak<RefCell<Node>>,
    previous_sibling: Weak<RefCell<Node>>,
    next_sibling: Option<Rc<RefCell<Node>>>,
}

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

impl Node {
    pub fn new(kind: NodeKind) -> Self {
        Self {
            kind,
            window: Weak::new(),
            parent: Weak::new(),
            first_child: None,
            last_child: Weak::new(),
            previous_sibling: Weak::new(),
            next_sibling: None,
        }
    }

    /// Appends `child` as the last child of `parent`.
    pub fn append_child(parent: &Rc<RefCell<Node>>, child: Rc<RefCell<Node>>) {
        let previous = parent.borrow().last_child();
        child.borrow_mut().set_parent(Rc::downgrade(parent));
        child.borrow_mut().set_previous_sibling(previous.clone());
        match previous.upgrade() {
            Some(previous) => previous.borrow_mut().set_next_sibling(Some(child.clone())),
            None => parent.borrow_mut().set_first_child(Some(child.clone())),
        }
        parent.borrow_mut().set_last_child(Rc::downgrade(&child));
    }

    pub fn kind(&self) -> &NodeKind {
        &self.kind
    }

    pub fn set_window(&mut self, window: Weak<RefCell<Window>>) {
        self.window = window;
    }

    pub fn window(&self) -> Weak<RefCell<Window>> {
        self.window.clone()
    }

    pub fn set_parent(&mut self, parent: Weak<RefCell<Node>>) {
        self.parent = parent;
    }

    pub fn parent(&self) -> Weak<RefCell<Node>> {
        self.parent.clone()
    }

    pub fn set_first_child(&mut self, first_child: Option<Rc<RefCell<Node>>>) {
        self.first_child = first_child;
    }

    pub fn first_child(&self) -> Option<Rc<RefCell<Node>>> {
        self.first_child.as_ref().cloned()
    }

    pub fn set_last_child(&mut self, last_child: Weak<RefCell<Node>>) {
        self.last_child = last_child;
    }

    pub fn last_child(&self) -> Weak<RefCell<Node>> {
        self.last_child.clone()
    }

    pub fn set_previous_sibling(&mut self, previous_sibling: Weak<RefCell<Node>>) {
        self.previous_sibling = previous_sibling;
    }

    pub fn previous_sibling(&self) -> Weak<RefCell<Node>> {
        self.previous_sibling.clone()
    }

    pub fn set_next_sibling(&mut self, next_sibling: Option<Rc<RefCell<Node>>>) {
        self.next_sibling = next_sibling;
    }

    pub fn next_sibling(&self) -> Option<Rc<RefCell<Node>>> {
        self.next_sibling.as_ref().cloned()
    }

    pub fn get_element(&self) -> Option<&Element> {
        match &self.kind {
            NodeKind::Element(element) => Some(element),
            NodeKind::Document | NodeKind::Text(_) => None,
        }
    }

    pub fn element_kind(&self) -> Option<ElementKind> {
        self.get_element().map(Element::kind)
    }

    /// Appends `c` to this text node. Returns `false` if this is not a text
    /// node, leaving the node untouched.
    pub fn append_text(&mut self, c: char) -> bool {
        match &mut self.kind {
            NodeKind::Text(text) => {
                text.push(c);
                true
            }
            NodeKind::Document | NodeKind::Element(_) => false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum NodeKind {
    /// https://dom.spec.whatwg.org/#interface-document
    Document,
    /// https://dom.spec.whatwg.org/#interface-element
    Element(Element),
    /// https://dom.spec.whatwg.org/#interface-text
    Text(String),
}

impl PartialEq for NodeKind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Document, Self::Document) => true,
            (Self::Element(a), Self::Element(b)) => a.kind == b.kind,
            (Self::Text(_), Self::Text(_)) => true,
            _ => false,
        }
    }
}

/// https://dom.spec.whatwg.org/#interface-element
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    kind: ElementKind,
    attributes: Vec<Attribute>,
}

impl Element {
    /// Returns `None` when the tag name is not supported yet.
    pub fn new(element_name: &str, attributes: Vec<Attribute>) -> Option<Self> {
        ElementKind::from_name(element_name).map(|kind| Self { kind, attributes })
    }

    pub fn kind(&self) -> ElementKind {
        self.kind
    }

    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|attr| attr.name() == name)
            .map(Attribute::value)
    }

    pub fn is_block_element(&self) -> bool {
        self.kind.is_block()
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ElementKind {
    /// https://html.spec.whatwg.org/multipage/semantics.html#the-html-element
    Html,
    /// https://html.spec.whatwg.org/multipage/semantics.html#the-head-element
    Head,
    /// https://html.spec.whatwg.org/multipage/semantics.html#the-style-element
    Style,
    /// https://html.spec.whatwg.org/multipage/scripting.html#the-script-element
    Script,
    /// https://html.spec.whatwg.org/multipage/sections.html#the-body-element
    Body,
    /// https://html.spec.whatwg.org/multipage/grouping-content.html#the-p-element
    P,
    /// https://html.spec.whatwg.org/multipage/sections.html#the-h1,-h2,-h3,-h4,-h5,-and-h6-elements
    H1,
    H2,
    /// https://html.spec.whatwg.org/multipage/text-level-semantics.html#the-a-element
    A,
}

impl ElementKind {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "html" => Some(Self::Html),
            "head" => Some(Self::Head),
            "style" => Some(Self::Style),
            "script" => Some(Self::Script),
            "body" => Some(Self::Body),
            "p" => Some(Self::P),
            "h1" => Some(Self::H1),
            "h2" => Some(Self::H2),
            "a" => Some(Self::A),
            _ => None,
        }
    }

    /// Elements that start a new line in the layout.
    pub fn is_block(self) -> bool {
        matches!(self, Self::Body | Self::H1 | Self::H2 | Self::P)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Head => "head",
            Self::Style => "style",
            Self::Script => "script",
            Self::Body => "body",
            Self::P => "p",
            Self::H1 => "h1",
            Self::H2 => "h2",
            Self::A => "a",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    fn element(name: &str) -> Rc<RefCell<Node>> {
        Rc::new(RefCell::new(Node::new(NodeKind::Element(
            Element::new(name, Vec::new()).expect("unknown element"),
        ))))
    }

    #[test]
    fn append_child_links_siblings() {
        let parent = element("body");
        let first = element("p");
        let second = element("a");

        Node::append_child(&parent, first.clone());
        Node::append_child(&parent, second.clone());

        assert_eq!(parent.borrow().first_child(), Some(first.clone()));
        assert_eq!(parent.borrow().last_child().upgrade(), Some(second.clone()));
        assert_eq!(first.borrow().next_sibling(), Some(second.clone()));
        assert_eq!(
            second.borrow().previous_sibling().upgrade(),
            Some(first.clone())
        );
        assert_eq!(first.borrow().parent().upgrade(), Some(parent.clone()));
        assert_eq!(second.borrow().parent().upgrade(), Some(parent.clone()));
    }

    #[test]
    fn append_text_appends_to_a_text_node_only() {
        let mut text = Node::new(NodeKind::Text("a".to_string()));
        assert!(text.append_text('b'));
        assert_eq!(text.kind(), &NodeKind::Text("ab".to_string()));

        let mut element_node = Node::new(NodeKind::Element(
            Element::new("p", Vec::new()).expect("unknown element"),
        ));
        assert!(!element_node.append_text('c'));
    }

    #[test]
    fn window_owns_its_document() {
        let window = Window::new();
        let document = window.borrow().document();
        assert_eq!(document.borrow().kind(), &NodeKind::Document);
        let owner = document.borrow().window().upgrade().expect("no window");
        assert!(Rc::ptr_eq(&owner, &window));
    }

    #[test]
    fn unknown_element_is_rejected() {
        assert_eq!(Element::new("unknown", Vec::new()), None);
        assert_eq!(ElementKind::from_name("unknown"), None);
    }

    #[test]
    fn element_keeps_its_attributes() {
        let mut class = Attribute::new();
        for c in "class".chars() {
            class.push_name(c);
        }
        for c in "A".chars() {
            class.push_value(c);
        }
        let element = Element::new("p", vec![class]).expect("unknown element");
        assert_eq!(element.kind(), ElementKind::P);
        assert_eq!(element.attributes()[0].name(), "class");
        assert_eq!(element.attributes()[0].value(), "A");
    }
}
