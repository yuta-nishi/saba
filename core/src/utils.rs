use crate::renderer::dom::node::Node;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use core::cell::RefCell;

/// Formats a DOM tree for debugging, one node per line.
pub fn convert_dom_to_string(root: &Option<Rc<RefCell<Node>>>) -> String {
    let mut result = String::from("\n");
    convert_dom_to_string_internal(root, 0, &mut result);
    result
}

fn convert_dom_to_string_internal(
    node: &Option<Rc<RefCell<Node>>>,
    depth: usize,
    result: &mut String,
) {
    let Some(node) = node else {
        return;
    };

    result.push_str(&"  ".repeat(depth));
    result.push_str(&format!("{:?}\n", node.borrow().kind()));
    convert_dom_to_string_internal(&node.borrow().first_child(), depth + 1, result);
    convert_dom_to_string_internal(&node.borrow().next_sibling(), depth, result);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::dom::node::Element;
    use crate::renderer::dom::node::NodeKind;
    use alloc::string::ToString;
    use alloc::vec::Vec;

    fn element(name: &str) -> Rc<RefCell<Node>> {
        Rc::new(RefCell::new(Node::new(NodeKind::Element(
            Element::new(name, Vec::new()).expect("unknown element"),
        ))))
    }

    #[test]
    fn formats_nested_nodes() {
        let html = element("html");
        let body = element("body");
        Node::append_child(&html, body.clone());
        Node::append_child(
            &body,
            Rc::new(RefCell::new(Node::new(NodeKind::Text("hello".to_string())))),
        );

        let out = convert_dom_to_string(&Some(html));
        assert_eq!(
            out,
            "\nElement(Element { kind: Html, attributes: [] })\n  Element(Element { kind: Body, attributes: [] })\n    Text(\"hello\")\n"
        );
    }
}
