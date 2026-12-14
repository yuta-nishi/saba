use alloc::string::String;
use core::fmt;

/// Errors that the browser core can produce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Network(String),
    UnexpectedInput(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(message) => write!(f, "network error: {message}"),
            Self::UnexpectedInput(message) => write!(f, "unexpected input: {message}"),
        }
    }
}
