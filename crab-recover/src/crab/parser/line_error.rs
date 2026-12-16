use std::fmt;

#[derive(Debug, PartialEq)]
pub enum LineError {
    InvalidHeader(String),
    InvalidBegin(String),
    UnexpectedContent(String),
    Other(String),
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHeader(msg)
            | Self::InvalidBegin(msg)
            | Self::UnexpectedContent(msg)
            | Self::Other(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for LineError {}
