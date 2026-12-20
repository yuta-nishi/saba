use crate::constants::CHAR_HEIGHT_WITH_PADDING;
use crate::constants::CHAR_WIDTH;
use crate::constants::CONTENT_AREA_WIDTH;
use crate::constants::WINDOW_PADDING;
use crate::constants::WINDOW_WIDTH;
use crate::display_item::DisplayItem;
use crate::renderer::css::cssom::ComponentValue;
use crate::renderer::css::cssom::Declaration;
use crate::renderer::css::cssom::Selector;
use crate::renderer::css::cssom::StyleSheet;
use crate::renderer::dom::node::Node;
use crate::renderer::dom::node::NodeKind;
use crate::renderer::layout::computed_style::Color;
use crate::renderer::layout::computed_style::ComputedStyle;
use crate::renderer::layout::computed_style::DisplayType;
use alloc::rc::Rc;
use alloc::rc::Weak;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::str::FromStr;

/// Splits `text` into lines that fit the content area, breaking at the last
/// space that fits.
fn split_text(text: &str, char_width: i64) -> Vec<String> {
    let max_chars = ((WINDOW_WIDTH + WINDOW_PADDING) / char_width).max(1) as usize;
    let mut lines = Vec::new();
    let mut rest = text;

    loop {
        let chars: Vec<char> = rest.chars().collect();
        if chars.len() <= max_chars {
            if !rest.is_empty() {
                lines.push(rest.to_string());
            }
            break;
        }

        let break_at = chars[..max_chars]
            .iter()
            .rposition(|&c| c == ' ')
            .filter(|&i| i > 0)
            .unwrap_or(max_chars);
        let split_byte = rest
            .char_indices()
            .nth(break_at)
            .map(|(index, _)| index)
            .unwrap_or(rest.len());
        let (line, remainder) = rest.split_at(split_byte);
        lines.push(line.trim_end().to_string());
        rest = remainder.trim_start();
        if rest.is_empty() {
            break;
        }
    }

    lines
}

fn color_from_value(value: &ComponentValue) -> Option<Color> {
    match value {
        ComponentValue::Ident(name) => Color::from_name(name).ok(),
        ComponentValue::HashToken(code) => Color::from_code(code).ok(),
        _ => None,
    }
}

/// Creates a layout object for a DOM node. Returns `None` when the node has
/// `display: none`.
pub fn create_layout_object(
    node: Rc<RefCell<Node>>,
    parent_obj: &Option<Rc<RefCell<LayoutObject>>>,
    cssom: &StyleSheet,
) -> Option<Rc<RefCell<LayoutObject>>> {
    let layout_object = Rc::new(RefCell::new(LayoutObject::new(node.clone(), parent_obj)));

    for rule in &cssom.rules {
        let selected = layout_object.borrow().is_node_selected(&rule.selector);
        if selected {
            layout_object
                .borrow_mut()
                .cascading_style(&rule.declarations);
        }
    }

    let parent_style = parent_obj.as_ref().map(|parent| parent.borrow().style());
    layout_object
        .borrow_mut()
        .defaulting_style(&node, parent_style.as_ref());

    if layout_object.borrow().style().display() == DisplayType::DisplayNone {
        return None;
    }

    layout_object.borrow_mut().update_kind();
    Some(layout_object)
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum LayoutObjectKind {
    Block,
    Inline,
    Text,
}

#[derive(Debug, Clone)]
pub struct LayoutObject {
    kind: LayoutObjectKind,
    node: Rc<RefCell<Node>>,
    first_child: Option<Rc<RefCell<LayoutObject>>>,
    next_sibling: Option<Rc<RefCell<LayoutObject>>>,
    parent: Weak<RefCell<LayoutObject>>,
    style: ComputedStyle,
    point: LayoutPoint,
    size: LayoutSize,
}

impl PartialEq for LayoutObject {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

impl LayoutObject {
    pub fn new(node: Rc<RefCell<Node>>, parent_obj: &Option<Rc<RefCell<LayoutObject>>>) -> Self {
        Self {
            kind: LayoutObjectKind::Block,
            node,
            first_child: None,
            next_sibling: None,
            parent: parent_obj.as_ref().map(Rc::downgrade).unwrap_or_default(),
            style: ComputedStyle::new(),
            point: LayoutPoint::new(0, 0),
            size: LayoutSize::new(0, 0),
        }
    }

    /// Turns this object into the drawing operations for it.
    pub fn paint(&self) -> Vec<DisplayItem> {
        if self.style.display() == DisplayType::DisplayNone {
            return vec![];
        }

        match self.kind {
            LayoutObjectKind::Block => match self.node_kind() {
                NodeKind::Element(_) => vec![DisplayItem::Rect {
                    style: self.style(),
                    layout_point: self.point,
                    layout_size: self.size,
                }],
                _ => vec![],
            },
            // Inline elements are not drawn yet; <img> would be handled here.
            LayoutObjectKind::Inline => vec![],
            LayoutObjectKind::Text => match self.node_kind() {
                NodeKind::Text(text) => {
                    let ratio = self.style.font_size().scale();
                    let plain_text = text
                        .replace('\n', " ")
                        .split(' ')
                        .filter(|word| !word.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let mut items = Vec::new();
                    for (i, line) in split_text(&plain_text, CHAR_WIDTH * ratio)
                        .into_iter()
                        .enumerate()
                    {
                        items.push(DisplayItem::Text {
                            text: line,
                            style: self.style(),
                            layout_point: LayoutPoint::new(
                                self.point.x(),
                                self.point.y() + CHAR_HEIGHT_WITH_PADDING * i as i64,
                            ),
                        });
                    }
                    items
                }
                _ => vec![],
            },
        }
    }

    pub fn compute_size(&mut self, parent_size: LayoutSize) {
        let mut size = LayoutSize::new(0, 0);

        match self.kind {
            LayoutObjectKind::Block => {
                // A block takes the width of its parent; its height is the sum
                // of its children's heights.
                size.set_width(parent_size.width());
                let mut height = 0;
                let mut previous_kind = LayoutObjectKind::Block;
                let mut child = self.first_child();
                while let Some(c) = child {
                    let child_kind = c.borrow().kind();
                    if previous_kind == LayoutObjectKind::Block
                        || child_kind == LayoutObjectKind::Block
                    {
                        height += c.borrow().size().height();
                    }
                    previous_kind = child_kind;
                    child = c.borrow().next_sibling();
                }
                size.set_height(height);
            }
            LayoutObjectKind::Inline => {
                let mut width = 0;
                let mut height = 0;
                let mut child = self.first_child();
                while let Some(c) = child {
                    width += c.borrow().size().width();
                    height += c.borrow().size().height();
                    child = c.borrow().next_sibling();
                }
                size.set_width(width);
                size.set_height(height);
            }
            LayoutObjectKind::Text => {
                if let NodeKind::Text(text) = self.node_kind() {
                    let ratio = self.style.font_size().scale();
                    let width = CHAR_WIDTH * ratio * text.chars().count() as i64;
                    size.set_width(width.min(CONTENT_AREA_WIDTH));
                    let line_count = ((width + CONTENT_AREA_WIDTH - 1) / CONTENT_AREA_WIDTH).max(1);
                    size.set_height(CHAR_HEIGHT_WITH_PADDING * ratio * line_count);
                }
            }
        }

        self.size = size;
    }

    pub fn compute_position(
        &mut self,
        parent_point: LayoutPoint,
        previous_sibling_kind: LayoutObjectKind,
        previous_sibling_point: Option<LayoutPoint>,
        previous_sibling_size: Option<LayoutSize>,
    ) {
        let mut point = parent_point;

        match (self.kind, previous_sibling_kind) {
            // A block starts on a new line below its previous sibling.
            (LayoutObjectKind::Block, _) | (_, LayoutObjectKind::Block) => {
                if let (Some(size), Some(pos)) = (previous_sibling_size, previous_sibling_point) {
                    point = LayoutPoint::new(parent_point.x(), pos.y() + size.height());
                }
            }
            // Inline elements flow left to right.
            (LayoutObjectKind::Inline, LayoutObjectKind::Inline) => {
                if let (Some(size), Some(pos)) = (previous_sibling_size, previous_sibling_point) {
                    point = LayoutPoint::new(pos.x() + size.width(), pos.y());
                }
            }
            _ => {}
        }

        self.point = point;
    }

    pub fn is_node_selected(&self, selector: &Selector) -> bool {
        let NodeKind::Element(element) = self.node_kind() else {
            return false;
        };

        match selector {
            Selector::TypeSelector(type_name) => element.kind().name() == type_name,
            Selector::ClassSelector(class_name) => element
                .attributes()
                .iter()
                .any(|attr| attr.name() == "class" && attr.value() == *class_name),
            Selector::IdSelector(id_name) => element
                .attributes()
                .iter()
                .any(|attr| attr.name() == "id" && attr.value() == *id_name),
            Selector::UnknownSelector => false,
        }
    }

    pub fn cascading_style(&mut self, declarations: &[Declaration]) {
        for declaration in declarations {
            match declaration.property.as_str() {
                "background-color" => {
                    if let Some(color) = color_from_value(&declaration.value) {
                        self.style.set_background_color(color);
                    }
                }
                "color" => {
                    if let Some(color) = color_from_value(&declaration.value) {
                        self.style.set_color(color);
                    }
                }
                "display" => {
                    if let ComponentValue::Ident(value) = &declaration.value
                        && let Ok(display) = DisplayType::from_str(value)
                    {
                        self.style.set_display(display);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn defaulting_style(
        &mut self,
        node: &Rc<RefCell<Node>>,
        parent_style: Option<&ComputedStyle>,
    ) {
        self.style.defaulting(node, parent_style);
    }

    pub fn update_kind(&mut self) {
        match self.node_kind() {
            NodeKind::Document => panic!("a Document node has no layout object"),
            NodeKind::Element(_) => {
                self.kind = match self.style.display() {
                    DisplayType::Block => LayoutObjectKind::Block,
                    DisplayType::Inline => LayoutObjectKind::Inline,
                    DisplayType::DisplayNone => {
                        panic!("a display:none node has no layout object")
                    }
                };
            }
            NodeKind::Text(_) => self.kind = LayoutObjectKind::Text,
        }
    }

    pub fn kind(&self) -> LayoutObjectKind {
        self.kind
    }

    pub fn node_kind(&self) -> NodeKind {
        self.node.borrow().kind().clone()
    }

    pub fn set_first_child(&mut self, first_child: Option<Rc<RefCell<LayoutObject>>>) {
        self.first_child = first_child;
    }

    pub fn first_child(&self) -> Option<Rc<RefCell<LayoutObject>>> {
        self.first_child.as_ref().cloned()
    }

    pub fn set_next_sibling(&mut self, next_sibling: Option<Rc<RefCell<LayoutObject>>>) {
        self.next_sibling = next_sibling;
    }

    pub fn next_sibling(&self) -> Option<Rc<RefCell<LayoutObject>>> {
        self.next_sibling.as_ref().cloned()
    }

    pub fn parent(&self) -> Weak<RefCell<Self>> {
        self.parent.clone()
    }

    pub fn style(&self) -> ComputedStyle {
        self.style.clone()
    }

    pub fn point(&self) -> LayoutPoint {
        self.point
    }

    pub fn size(&self) -> LayoutSize {
        self.size
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutPoint {
    x: i64,
    y: i64,
}

impl LayoutPoint {
    pub fn new(x: i64, y: i64) -> Self {
        Self { x, y }
    }

    pub fn x(&self) -> i64 {
        self.x
    }

    pub fn y(&self) -> i64 {
        self.y
    }

    pub fn set_x(&mut self, x: i64) {
        self.x = x;
    }

    pub fn set_y(&mut self, y: i64) {
        self.y = y;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutSize {
    width: i64,
    height: i64,
}

impl LayoutSize {
    pub fn new(width: i64, height: i64) -> Self {
        Self { width, height }
    }

    pub fn width(&self) -> i64 {
        self.width
    }

    pub fn height(&self) -> i64 {
        self.height
    }

    pub fn set_width(&mut self, width: i64) {
        self.width = width;
    }

    pub fn set_height(&mut self, height: i64) {
        self.height = height;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::dom::node::Element;
    use crate::renderer::html::attribute::Attribute;
    use crate::renderer::layout::computed_style::FontSize;

    fn node(kind: NodeKind) -> Rc<RefCell<Node>> {
        Rc::new(RefCell::new(Node::new(kind)))
    }

    fn element_node(tag: &str, attributes: Vec<Attribute>) -> Rc<RefCell<Node>> {
        node(NodeKind::Element(
            Element::new(tag, attributes).expect("unknown element"),
        ))
    }

    fn attribute(name: &str, value: &str) -> Attribute {
        let mut attribute = Attribute::new();
        for c in name.chars() {
            attribute.push_name(c);
        }
        for c in value.chars() {
            attribute.push_value(c);
        }
        attribute
    }

    fn declaration(property: &str, value: ComponentValue) -> Declaration {
        Declaration {
            property: property.to_string(),
            value,
        }
    }

    #[test]
    fn type_selector_matches_element_kind() {
        let object = LayoutObject::new(element_node("h1", vec![]), &None);
        assert!(object.is_node_selected(&Selector::TypeSelector("h1".to_string())));
        assert!(!object.is_node_selected(&Selector::TypeSelector("p".to_string())));
    }

    #[test]
    fn class_and_id_selectors_match_attributes() {
        let object = LayoutObject::new(
            element_node("p", vec![attribute("class", "a"), attribute("id", "b")]),
            &None,
        );
        assert!(object.is_node_selected(&Selector::ClassSelector("a".to_string())));
        assert!(!object.is_node_selected(&Selector::ClassSelector("c".to_string())));
        assert!(object.is_node_selected(&Selector::IdSelector("b".to_string())));
        assert!(!object.is_node_selected(&Selector::UnknownSelector));
    }

    #[test]
    fn selectors_do_not_match_text_nodes() {
        let object = LayoutObject::new(node(NodeKind::Text("x".to_string())), &None);
        assert!(!object.is_node_selected(&Selector::TypeSelector("p".to_string())));
    }

    #[test]
    fn cascading_style_sets_colors_and_display() {
        let mut object = LayoutObject::new(element_node("p", vec![]), &None);
        object.cascading_style(&[
            declaration("color", ComponentValue::Ident("red".to_string())),
            declaration(
                "background-color",
                ComponentValue::HashToken("00ff00".to_string()),
            ),
            declaration("display", ComponentValue::Ident("inline".to_string())),
            declaration("color", ComponentValue::Number(1.0)),
        ]);
        object.defaulting_style(&object.node.clone(), None);
        let style = object.style();
        assert_eq!(style.color(), Color::from_name("red").expect("red"));
        assert_eq!(
            style.background_color(),
            Color::from_code("00ff00").expect("hex")
        );
        assert_eq!(style.display(), DisplayType::Inline);
    }

    #[test]
    fn invalid_color_is_ignored() {
        let mut object = LayoutObject::new(element_node("p", vec![]), &None);
        object.cascading_style(&[declaration(
            "color",
            ComponentValue::Ident("not-a-color".to_string()),
        )]);
        object.defaulting_style(&object.node.clone(), None);
        assert_eq!(object.style().color(), Color::black());
    }

    #[test]
    fn defaulting_inherits_color_and_font_size_from_the_parent() {
        let parent_node = element_node("body", vec![]);
        let mut parent_style = ComputedStyle::new();
        parent_style.defaulting(&parent_node, None);
        assert_eq!(parent_style.font_size(), FontSize::Medium);

        let child_node = element_node("h1", vec![]);
        let mut child_style = ComputedStyle::new();
        child_style.set_color(Color::from_name("blue").expect("blue"));
        child_style.defaulting(&child_node, Some(&parent_style));
        assert_eq!(child_style.color(), Color::from_name("blue").expect("blue"));
        assert_eq!(child_style.font_size(), FontSize::XXLarge);
    }

    #[test]
    fn defaulting_does_not_inherit_background_color() {
        let parent_node = element_node("body", vec![]);
        let mut parent_style = ComputedStyle::new();
        parent_style.set_background_color(Color::from_name("red").expect("red"));
        parent_style.defaulting(&parent_node, None);

        let child_node = element_node("p", vec![]);
        let mut child_style = ComputedStyle::new();
        child_style.defaulting(&child_node, Some(&parent_style));
        assert_eq!(child_style.background_color(), Color::white());
    }

    #[test]
    fn split_text_wraps_at_spaces_and_falls_back_to_hard_breaks() {
        assert_eq!(
            split_text("hello world", 8),
            vec!["hello world".to_string()]
        );

        // 100 chars of "word " wrap at the last space that fits in 75 chars.
        let lines = split_text(&"word ".repeat(20), 8);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "word ".repeat(15).trim_end());
        assert_eq!(lines[1].trim_end(), "word word word word word");

        // A word longer than a line is split at the width limit.
        let lines = split_text(&"a".repeat(100), 8);
        assert_eq!(lines, vec!["a".repeat(75), "a".repeat(25)]);
    }
}
