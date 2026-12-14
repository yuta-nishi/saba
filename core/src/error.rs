use alloc::string::String;

/// Errors that the browser core can produce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Network(String),
    UnexpectedInput(String),
}
