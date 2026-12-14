use alloc::string::String;

/// An attribute of an element, e.g. `class="A"` in `<p class="A">`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attribute {
    name: String,
    value: String,
}

impl Attribute {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn push_name(&mut self, c: char) {
        self.name.push(c);
    }

    pub fn push_value(&mut self, c: char) {
        self.value.push(c);
    }
}
