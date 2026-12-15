use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use crate::cli::cli_error::ParseCliArgumentError;
use crate::crab::parser_error::ParserError;
use crate::inventory::duplication_error::DuplicationError;
use crate::inventory::validation_error::ValidationError;

#[derive(Debug)]
pub enum RuntimeError {
    Arguments(ParseCliArgumentError),
    Io(io::Error),
    Parser(ParserError),
    Validation(ValidationError),
    Duplication(Box<DuplicationError>),
}

impl From<ParseCliArgumentError> for RuntimeError {
    fn from(error: ParseCliArgumentError) -> Self {
        Self::Arguments(error)
    }
}

impl From<io::Error> for RuntimeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<ParserError> for RuntimeError {
    fn from(error: ParserError) -> Self {
        Self::Parser(error)
    }
}

impl From<ValidationError> for RuntimeError {
    fn from(error: ValidationError) -> Self {
        Self::Validation(error)
    }
}

impl From<DuplicationError> for RuntimeError {
    fn from(error: DuplicationError) -> Self {
        Self::Duplication(Box::new(error))
    }
}

impl Display for RuntimeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(self.inner(), f)
    }
}

impl Error for RuntimeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.inner())
    }
}

impl RuntimeError {
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Arguments(error) => error,
            Self::Io(error) => error,
            Self::Parser(error) => error,
            Self::Validation(error) => error,
            Self::Duplication(error) => error.as_ref(),
        }
    }

    pub fn exit_code(&self) -> u8 {
        match self {
            // Bei Argumentfehlern sollen wir Errorcode 2 zurückgeben
            Self::Arguments(_) => 2,
            // Bei allen anderen ist es Errorcode 1
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_wrapped<E: Error + Into<RuntimeError> + 'static>(error: E, exit_code: u8) {
        let message = error.to_string();
        let runtime_error = error.into();
        assert_eq!(runtime_error.exit_code(), exit_code);
        assert_eq!(runtime_error.to_string(), message);
        assert!(runtime_error.source().unwrap().is::<E>());
    }

    #[test]
    fn wraps_argument_and_io_errors() {
        assert_wrapped(ParseCliArgumentError::MissingArgument, 2);
        assert_wrapped(ParseCliArgumentError::TooManyArguments, 2);
        assert_wrapped(io::Error::from(io::ErrorKind::NotFound), 1);
    }

    #[test]
    fn wraps_parser_and_validation_errors() {
        let parser = ParserError {
            path: "export/a.crab".into(),
            line: 5,
            message: "missing END EXPORT".into(),
        };
        assert_eq!(parser.to_string(), "export/a.crab:5: missing END EXPORT");
        assert_wrapped(parser, 1);

        assert_wrapped(
            ValidationError {
                path: "export/b.crab".into(),
                line: 3,
                device_id: "dr-001".into(),
                message: "name is blank".into(),
            },
            1,
        );
    }
}
