use std::fmt::{self, Display, Formatter};

#[derive(Debug)]
pub enum ParseCliArgumentError {
    MissingArgument,
    TooManyArguments,
}

impl std::error::Error for ParseCliArgumentError {}

impl Display for ParseCliArgumentError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingArgument => {
                write!(f, "Missing directory argument")
            }
            Self::TooManyArguments => {
                write!(f, "Too many arguments")
            }
        }
    }
}
