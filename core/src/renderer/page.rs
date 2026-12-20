use crate::display_item::DisplayItem;
use crate::http::HttpResponse;
use crate::renderer::css::cssom::CssParser;
use crate::renderer::css::cssom::StyleSheet;
use crate::renderer::css::token::CssTokenizer;
use crate::renderer::dom::api::get_style_content;
use crate::renderer::dom::node::ElementKind;
use crate::renderer::dom::node::NodeKind;
use crate::renderer::dom::node::Window;
use crate::renderer::html::parser::HtmlParser;
use crate::renderer::html::token::HtmlTokenizer;
use crate::renderer::layout::layout_view::LayoutView;
use crate::utils::convert_dom_to_string;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

/// One browser tab: the document, its style sheet, and the layout result.
#[derive(Debug, Clone, Default)]
pub struct Page {
    frame: Option<Rc<RefCell<Window>>>,
    style: Option<StyleSheet>,
    layout_view: Option<LayoutView>,
    display_items: Vec<DisplayItem>,
}

impl Page {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses the response body as HTML, applies its `<style>` rules, and lays
    /// the page out.
    pub fn receive_response(&mut self, response: &HttpResponse) {
        self.create_frame(response.body());
        self.set_layout_view();
        self.paint_tree();
    }

    fn create_frame(&mut self, html: &str) {
        let window = HtmlParser::new(HtmlTokenizer::new(html)).construct_tree();
        let document = window.borrow().document();

        let style = get_style_content(document);
        let style_sheet = CssParser::new(CssTokenizer::new(&style)).parse_stylesheet();

        self.frame = Some(window);
        self.style = Some(style_sheet);
    }

    fn set_layout_view(&mut self) {
        let Some(frame) = &self.frame else {
            return;
        };
        let Some(style) = &self.style else {
            return;
        };
        let document = frame.borrow().document();
        self.layout_view = Some(LayoutView::new(document, style));
    }

    fn paint_tree(&mut self) {
        if let Some(layout_view) = &self.layout_view {
            self.display_items = layout_view.paint();
        }
    }

    /// Returns the `href` of a link at `position`, if the clicked node is
    /// inside an `<a>` element.
    pub fn clicked(&self, position: (i64, i64)) -> Option<String> {
        let view = self.layout_view.as_ref()?;
        let node = view.find_node_by_position(position)?;
        let parent = node.borrow().parent().upgrade()?;
        match parent.borrow().node_kind() {
            NodeKind::Element(element) if element.kind() == ElementKind::A => {
                element.get_attribute("href").map(String::from)
            }
            _ => None,
        }
    }

    pub fn display_items(&self) -> Vec<DisplayItem> {
        self.display_items.clone()
    }

    /// The DOM tree as a debug string, `None` before a page is loaded.
    pub fn dom_string(&self) -> Option<String> {
        let frame = self.frame.as_ref()?;
        Some(convert_dom_to_string(&Some(frame.borrow().document())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::string::ToString;

    fn page_with(html: &str) -> Page {
        let response = HttpResponse::parse(&format!("HTTP/1.1 200 OK\r\n\r\n{html}"))
            .expect("failed to parse response");
        let mut page = Page::new();
        page.receive_response(&response);
        page
    }

    #[test]
    fn clicked_returns_the_href_of_a_link() {
        let page =
            page_with("<html><body><p><a href=\"http://example.com/\">link</a></p></body></html>");
        assert_eq!(
            page.clicked((0, 0)),
            Some("http://example.com/".to_string())
        );
        assert_eq!(page.clicked((1000, 1000)), None);
    }
}
