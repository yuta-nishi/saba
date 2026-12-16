use crate::renderer::dom::node::ElementKind;
use crate::renderer::dom::node::Node;
use crate::renderer::dom::node::NodeKind;
use alloc::rc::Rc;
use alloc::string::String;
use core::cell::RefCell;

/// Finds the first element of `kind` in the subtree at `node`, including the
/// following siblings of `node`.
pub fn get_target_element_node(
    node: Option<Rc<RefCell<Node>>>,
    kind: ElementKind,
) -> Option<Rc<RefCell<Node>>> {
    let node = node?;
    if node.borrow().element_kind() == Some(kind) {
        return Some(node);
    }
    if let Some(found) = get_target_element_node(node.borrow().first_child(), kind) {
        return Some(found);
    }
    get_target_element_node(node.borrow().next_sibling(), kind)
}

/// Returns the text of the first `<style>` element, or an empty string.
pub fn get_style_content(root: Rc<RefCell<Node>>) -> String {
    let Some(style_node) = get_target_element_node(Some(root), ElementKind::Style) else {
        return String::new();
    };
    let Some(text_node) = style_node.borrow().first_child() else {
        return String::new();
    };
    match &text_node.borrow().kind() {
        NodeKind::Text(text) => text.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::html::parser::HtmlParser;
    use crate::renderer::html::token::HtmlTokenizer;
    use alloc::string::ToString;

    fn parse(html: &str) -> Rc<RefCell<Node>> {
        let window = HtmlParser::new(HtmlTokenizer::new(html)).construct_tree();
        window.borrow().document()
    }

    #[test]
    fn finds_a_nested_element() {
        let document = parse("<html><head></head><body><p><a href=x>link</a></p></body></html>");
        let a = get_target_element_node(Some(document), ElementKind::A).expect("no a element");
        assert_eq!(a.borrow().element_kind(), Some(ElementKind::A));
    }

    #[test]
    fn returns_none_when_missing() {
        let document = parse("<html><body></body></html>");
        assert_eq!(
            get_target_element_node(Some(document), ElementKind::Style),
            None
        );
    }

    #[test]
    fn style_content_is_the_text_inside_style() {
        let document =
            parse("<html><head><style>p { color: red; }</style></head><body></body></html>");
        assert_eq!(get_style_content(document), "p { color: red; }".to_string());
    }

    #[test]
    fn style_content_is_empty_without_a_style_element() {
        let document = parse("<html><head></head><body></body></html>");
        assert_eq!(get_style_content(document), "");
    }
}
