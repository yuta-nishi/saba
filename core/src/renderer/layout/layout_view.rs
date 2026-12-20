use crate::constants::CONTENT_AREA_WIDTH;
use crate::display_item::DisplayItem;
use crate::renderer::css::cssom::StyleSheet;
use crate::renderer::dom::api::get_target_element_node;
use crate::renderer::dom::node::ElementKind;
use crate::renderer::dom::node::Node;
use crate::renderer::layout::layout_object::LayoutObject;
use crate::renderer::layout::layout_object::LayoutObjectKind;
use crate::renderer::layout::layout_object::LayoutPoint;
use crate::renderer::layout::layout_object::LayoutSize;
use crate::renderer::layout::layout_object::create_layout_object;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

/// Builds layout objects for `node` and its following siblings. Nodes with
/// `display: none` are skipped together with their subtrees.
fn build_layout_siblings(
    node: Option<Rc<RefCell<Node>>>,
    parent_obj: &Option<Rc<RefCell<LayoutObject>>>,
    cssom: &StyleSheet,
) -> Option<Rc<RefCell<LayoutObject>>> {
    let mut first: Option<Rc<RefCell<LayoutObject>>> = None;
    let mut last: Option<Rc<RefCell<LayoutObject>>> = None;
    let mut current = node;

    while let Some(dom_node) = current {
        current = dom_node.borrow().next_sibling();

        let Some(obj) = create_layout_object(dom_node.clone(), parent_obj, cssom) else {
            continue;
        };

        let first_child = dom_node.borrow().first_child();
        let children = build_layout_siblings(first_child, &Some(obj.clone()), cssom);
        obj.borrow_mut().set_first_child(children);

        match &last {
            Some(last) => last.borrow_mut().set_next_sibling(Some(obj.clone())),
            None => first = Some(obj.clone()),
        }
        last = Some(obj);
    }

    first
}

/// The layout tree of one page and its computed geometry.
#[derive(Debug, Clone)]
pub struct LayoutView {
    root: Option<Rc<RefCell<LayoutObject>>>,
}

impl LayoutView {
    /// Lays out the `<body>` of `root` with the rules in `cssom`.
    pub fn new(root: Rc<RefCell<Node>>, cssom: &StyleSheet) -> Self {
        let body = get_target_element_node(Some(root), ElementKind::Body);
        let mut tree = Self {
            root: build_layout_siblings(body, &None, cssom),
        };
        tree.update_layout();
        tree
    }

    /// Finds the innermost layout object whose box contains `position`.
    pub fn find_node_by_position(&self, position: (i64, i64)) -> Option<Rc<RefCell<LayoutObject>>> {
        Self::find_node_by_position_internal(&self.root, position)
    }

    fn find_node_by_position_internal(
        node: &Option<Rc<RefCell<LayoutObject>>>,
        position: (i64, i64),
    ) -> Option<Rc<RefCell<LayoutObject>>> {
        let n = node.as_ref()?;

        // Children first so that a nested element wins over its parent.
        let first_child = n.borrow().first_child();
        if let Some(found) = Self::find_node_by_position_internal(&first_child, position) {
            return Some(found);
        }

        let next_sibling = n.borrow().next_sibling();
        if let Some(found) = Self::find_node_by_position_internal(&next_sibling, position) {
            return Some(found);
        }

        let point = n.borrow().point();
        let size = n.borrow().size();
        let inside = point.x() <= position.0
            && position.0 < point.x() + size.width()
            && point.y() <= position.1
            && position.1 < point.y() + size.height();
        if inside {
            return Some(n.clone());
        }

        None
    }

    fn calculate_node_size(node: &Option<Rc<RefCell<LayoutObject>>>, parent_size: LayoutSize) {
        let Some(n) = node else {
            return;
        };

        // A block needs its width before its children are laid out.
        if n.borrow().kind() == LayoutObjectKind::Block {
            n.borrow_mut().compute_size(parent_size);
        }

        let first_child = n.borrow().first_child();
        Self::calculate_node_size(&first_child, n.borrow().size());

        let next_sibling = n.borrow().next_sibling();
        Self::calculate_node_size(&next_sibling, parent_size);

        // The height of a block depends on its children.
        n.borrow_mut().compute_size(parent_size);
    }

    fn calculate_node_position(
        node: &Option<Rc<RefCell<LayoutObject>>>,
        parent_point: LayoutPoint,
        previous_sibling_kind: LayoutObjectKind,
        previous_sibling_point: Option<LayoutPoint>,
        previous_sibling_size: Option<LayoutSize>,
    ) {
        let Some(n) = node else {
            return;
        };

        n.borrow_mut().compute_position(
            parent_point,
            previous_sibling_kind,
            previous_sibling_point,
            previous_sibling_size,
        );

        let first_child = n.borrow().first_child();
        let point = n.borrow().point();
        Self::calculate_node_position(&first_child, point, LayoutObjectKind::Block, None, None);

        let next_sibling = n.borrow().next_sibling();
        let kind = n.borrow().kind();
        let point = n.borrow().point();
        let size = n.borrow().size();
        Self::calculate_node_position(&next_sibling, parent_point, kind, Some(point), Some(size));
    }

    fn update_layout(&mut self) {
        Self::calculate_node_size(&self.root, LayoutSize::new(CONTENT_AREA_WIDTH, 0));
        Self::calculate_node_position(
            &self.root,
            LayoutPoint::new(0, 0),
            LayoutObjectKind::Block,
            None,
            None,
        );
    }

    fn paint_node(node: &Option<Rc<RefCell<LayoutObject>>>, display_items: &mut Vec<DisplayItem>) {
        let Some(n) = node else {
            return;
        };

        display_items.extend(n.borrow().paint());

        let first_child = n.borrow().first_child();
        Self::paint_node(&first_child, display_items);

        let next_sibling = n.borrow().next_sibling();
        Self::paint_node(&next_sibling, display_items);
    }

    pub fn paint(&self) -> Vec<DisplayItem> {
        let mut display_items = Vec::new();
        Self::paint_node(&self.root, &mut display_items);
        display_items
    }

    pub fn root(&self) -> Option<Rc<RefCell<LayoutObject>>> {
        self.root.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display_item::DisplayItem;
    use crate::renderer::css::cssom::CssParser;
    use crate::renderer::css::token::CssTokenizer;
    use crate::renderer::dom::api::get_style_content;
    use crate::renderer::dom::node::Element;
    use crate::renderer::dom::node::NodeKind;
    use crate::renderer::html::parser::HtmlParser;
    use crate::renderer::html::token::HtmlTokenizer;
    use alloc::string::ToString;
    use alloc::vec;

    fn create_layout_view(html: &str) -> LayoutView {
        let window = HtmlParser::new(HtmlTokenizer::new(html)).construct_tree();
        let dom = window.borrow().document();
        let style = get_style_content(dom.clone());
        let cssom = CssParser::new(CssTokenizer::new(&style)).parse_stylesheet();
        LayoutView::new(dom, &cssom)
    }

    fn root_kind(layout_view: &LayoutView) -> LayoutObjectKind {
        layout_view.root().expect("no layout root").borrow().kind()
    }

    #[test]
    fn empty() {
        let layout_view = create_layout_view("");
        assert!(layout_view.root().is_none());
    }

    #[test]
    fn body_becomes_a_block_root() {
        let layout_view = create_layout_view("<html><head></head><body></body></html>");
        assert_eq!(root_kind(&layout_view), LayoutObjectKind::Block);
        assert_eq!(
            layout_view.root().expect("no root").borrow().node_kind(),
            NodeKind::Element(Element::new("body", vec![]).expect("body"))
        );
    }

    #[test]
    fn text_becomes_a_text_child() {
        let layout_view = create_layout_view("<html><head></head><body>text</body></html>");
        let root = layout_view.root().expect("no root");
        let text = root.borrow().first_child().expect("no text layout object");
        assert_eq!(text.borrow().kind(), LayoutObjectKind::Text);
        assert_eq!(
            text.borrow().node_kind(),
            NodeKind::Text("text".to_string())
        );
    }

    #[test]
    fn display_none_on_body_removes_the_root() {
        let layout_view = create_layout_view(
            "<html><head><style>body{display:none;}</style></head><body>text</body></html>",
        );
        assert!(layout_view.root().is_none());
    }

    #[test]
    fn hidden_elements_are_skipped() {
        let html = r#"<html>
<head>
<style>
  .hidden {
    display: none;
  }
</style>
</head>
<body>
  <a class="hidden">link1</a>
  <p></p>
  <p class="hidden"><a>link2</a></p>
</body>
</html>"#;
        let layout_view = create_layout_view(html);
        let root = layout_view.root().expect("no root");
        let p = root.borrow().first_child().expect("no p layout object");
        assert_eq!(p.borrow().kind(), LayoutObjectKind::Block);
        assert_eq!(
            p.borrow().node_kind(),
            NodeKind::Element(Element::new("p", vec![]).expect("p"))
        );
        assert!(p.borrow().first_child().is_none());
        assert!(p.borrow().next_sibling().is_none());
    }

    #[test]
    fn paint_emits_rects_for_blocks_and_text_for_text_nodes() {
        let html =
            "<html><head><style>p { color: red; }</style></head><body><p>hi</p></body></html>";
        let layout_view = create_layout_view(html);
        let items = layout_view.paint();

        let rects = items
            .iter()
            .filter(|item| matches!(item, DisplayItem::Rect { .. }))
            .count();
        let texts: Vec<&str> = items
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        // body and p
        assert_eq!(rects, 2);
        assert_eq!(texts, vec!["hi"]);
    }

    #[test]
    fn positions_stack_blocks_vertically() {
        let html = "<html><head></head><body><p>a</p><p>b</p></body></html>";
        let layout_view = create_layout_view(html);
        let root = layout_view.root().expect("no root");
        let first_p = root.borrow().first_child().expect("no first p");
        let second_p = first_p.borrow().next_sibling().expect("no second p");
        assert_eq!(first_p.borrow().point().y(), 0);
        let first_height = first_p.borrow().size().height();
        assert!(first_height > 0);
        assert_eq!(second_p.borrow().point().y(), first_height);
    }

    #[test]
    fn find_node_by_position_returns_the_innermost_node() {
        let html =
            "<html><head></head><body><p><a href=\"x\">link</a></p><p>other</p></body></html>";
        let layout_view = create_layout_view(html);
        // Inside the link's text.
        let found = layout_view
            .find_node_by_position((0, 0))
            .expect("no node at the link");
        assert_eq!(
            found.borrow().node_kind(),
            NodeKind::Text("link".to_string())
        );

        // Right of the link's text (0..32) is outside it, but inside the first p.
        let found = layout_view
            .find_node_by_position((100, 0))
            .expect("no node at the paragraph");
        assert_eq!(
            found.borrow().node_kind(),
            NodeKind::Element(Element::new("p", vec![]).expect("p"))
        );

        // Outside everything.
        assert!(layout_view.find_node_by_position((1000, 1000)).is_none());
    }
}
