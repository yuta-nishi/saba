use crate::http::HttpResponse;
use crate::renderer::dom::node::Window;
use crate::renderer::html::parser::HtmlParser;
use crate::renderer::html::token::HtmlTokenizer;
use crate::utils::convert_dom_to_string;
use alloc::rc::Rc;
use alloc::string::String;
use core::cell::RefCell;

/// One browser tab: the frame of the page currently loaded.
#[derive(Debug, Clone)]
pub struct Page {
    frame: Option<Rc<RefCell<Window>>>,
}

impl Default for Page {
    fn default() -> Self {
        Self::new()
    }
}

impl Page {
    pub fn new() -> Self {
        Self { frame: None }
    }

    /// Parses the response body as HTML and builds the frame's DOM tree.
    pub fn receive_response(&mut self, response: &HttpResponse) {
        let tokenizer = HtmlTokenizer::new(response.body());
        let window = HtmlParser::new(tokenizer).construct_tree();
        self.frame = Some(window);
    }

    /// The DOM tree as a debug string, `None` before a page is loaded.
    pub fn dom_string(&self) -> Option<String> {
        let frame = self.frame.as_ref()?;
        Some(convert_dom_to_string(&Some(frame.borrow().document())))
    }
}
