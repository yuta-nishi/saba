use crate::error::Error;
use crate::renderer::dom::node::ElementKind;
use crate::renderer::dom::node::Node;
use crate::renderer::dom::node::NodeKind;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use core::cell::RefCell;
use core::str::FromStr;

/// The style of an element after cascading, inheritance, and initial values
/// are resolved.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComputedStyle {
    background_color: Option<Color>,
    color: Option<Color>,
    display: Option<DisplayType>,
    font_size: Option<FontSize>,
    text_decoration: Option<TextDecoration>,
}

impl ComputedStyle {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fills in unspecified properties: inheritable ones from the parent
    /// style, the rest with their initial value for `node`.
    pub fn defaulting(&mut self, node: &Rc<RefCell<Node>>, parent_style: Option<&ComputedStyle>) {
        if let Some(parent) = parent_style {
            if self.background_color.is_none() && parent.background_color() != Color::white() {
                self.background_color = Some(parent.background_color());
            }
            if self.color.is_none() && parent.color() != Color::black() {
                self.color = Some(parent.color());
            }
            if self.font_size.is_none() && parent.font_size() != FontSize::Medium {
                self.font_size = Some(parent.font_size());
            }
            if self.text_decoration.is_none() && parent.text_decoration() != TextDecoration::None {
                self.text_decoration = Some(parent.text_decoration());
            }
        }

        let kind = node.borrow().kind().clone();
        if self.background_color.is_none() {
            self.background_color = Some(Color::white());
        }
        if self.color.is_none() {
            self.color = Some(Color::black());
        }
        if self.display.is_none() {
            self.display = Some(DisplayType::default_for(&kind));
        }
        if self.font_size.is_none() {
            self.font_size = Some(FontSize::default_for(&kind));
        }
        if self.text_decoration.is_none() {
            self.text_decoration = Some(TextDecoration::default_for(&kind));
        }
    }

    pub fn set_background_color(&mut self, color: Color) {
        self.background_color = Some(color);
    }

    pub fn background_color(&self) -> Color {
        self.background_color
            .clone()
            .expect("background-color is not resolved")
    }

    pub fn set_color(&mut self, color: Color) {
        self.color = Some(color);
    }

    pub fn color(&self) -> Color {
        self.color.clone().expect("color is not resolved")
    }

    pub fn set_display(&mut self, display: DisplayType) {
        self.display = Some(display);
    }

    pub fn display(&self) -> DisplayType {
        self.display.expect("display is not resolved")
    }

    pub fn font_size(&self) -> FontSize {
        self.font_size.expect("font-size is not resolved")
    }

    pub fn text_decoration(&self) -> TextDecoration {
        self.text_decoration
            .expect("text-decoration is not resolved")
    }
}

/// A color in the subset the browser supports: the named colors and 6-digit
/// hex codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Color {
    /// Normalized as `#rrggbb`.
    code: String,
}

const NAMED_COLORS: &[(&str, &str)] = &[
    ("black", "#000000"),
    ("silver", "#c0c0c0"),
    ("gray", "#808080"),
    ("white", "#ffffff"),
    ("maroon", "#800000"),
    ("red", "#ff0000"),
    ("purple", "#800080"),
    ("fuchsia", "#ff00ff"),
    ("green", "#008000"),
    ("lime", "#00ff00"),
    ("olive", "#808000"),
    ("yellow", "#ffff00"),
    ("navy", "#000080"),
    ("blue", "#0000ff"),
    ("teal", "#008080"),
    ("aqua", "#00ffff"),
    ("orange", "#ffa500"),
    ("lightgray", "#d3d3d3"),
];

impl Color {
    pub fn from_name(name: &str) -> Result<Self, Error> {
        NAMED_COLORS
            .iter()
            .find(|(color_name, _)| *color_name == name)
            .map(|(_, code)| Self {
                code: code.to_string(),
            })
            .ok_or_else(|| {
                Error::UnexpectedInput(format!("color name {name:?} is not supported yet"))
            })
    }

    /// Accepts the value of a `#rrggbb` token, without the `#`.
    pub fn from_code(code: &str) -> Result<Self, Error> {
        if code.len() != 6 || !code.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::UnexpectedInput(format!(
                "invalid color code {code:?}"
            )));
        }
        Ok(Self {
            code: format!("#{}", code.to_ascii_lowercase()),
        })
    }

    pub fn white() -> Self {
        Self {
            code: "#ffffff".to_string(),
        }
    }

    pub fn black() -> Self {
        Self {
            code: "#000000".to_string(),
        }
    }

    pub fn code_u32(&self) -> u32 {
        u32::from_str_radix(self.code.trim_start_matches('#'), 16)
            .expect("color code is validated at construction")
    }
}

/// https://www.w3.org/TR/css-fonts-4/#absolute-size-mapping
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum FontSize {
    Medium,
    XLarge,
    XXLarge,
}

impl FontSize {
    fn default_for(kind: &NodeKind) -> Self {
        match kind {
            NodeKind::Element(element) => match element.kind() {
                ElementKind::H1 => Self::XXLarge,
                ElementKind::H2 => Self::XLarge,
                _ => Self::Medium,
            },
            _ => Self::Medium,
        }
    }

    /// A simple scale factor for the fixed-size bitmap font.
    pub fn scale(self) -> i64 {
        match self {
            Self::Medium => 1,
            Self::XLarge => 2,
            Self::XXLarge => 3,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DisplayType {
    /// https://www.w3.org/TR/css-display-3/#valdef-display-block
    Block,
    /// https://www.w3.org/TR/css-display-3/#valdef-display-inline
    Inline,
    /// https://www.w3.org/TR/css-display-3/#valdef-display-none
    DisplayNone,
}

impl DisplayType {
    fn default_for(kind: &NodeKind) -> Self {
        match kind {
            NodeKind::Document => Self::Block,
            NodeKind::Element(element) => {
                if element.kind().is_block() {
                    Self::Block
                } else {
                    Self::Inline
                }
            }
            NodeKind::Text(_) => Self::Inline,
        }
    }
}

impl FromStr for DisplayType {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "block" => Ok(Self::Block),
            "inline" => Ok(Self::Inline),
            "none" => Ok(Self::DisplayNone),
            _ => Err(Error::UnexpectedInput(format!(
                "display {s:?} is not supported yet"
            ))),
        }
    }
}

/// https://w3c.github.io/csswg-drafts/css-text-decor/#text-decoration-property
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TextDecoration {
    None,
    Underline,
}

impl TextDecoration {
    fn default_for(kind: &NodeKind) -> Self {
        match kind {
            NodeKind::Element(element) if element.kind() == ElementKind::A => Self::Underline,
            _ => Self::None,
        }
    }
}
