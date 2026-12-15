use super::cli_error::ParseCliArgumentError;
use std::{env::ArgsOs, path::PathBuf};

pub fn read_args(args: &mut ArgsOs) -> Result<PathBuf, ParseCliArgumentError> {
    let mut args = args.skip(1);
    match (args.next(), args.next()) {
        (Some(dir), None) => Ok(PathBuf::from(dir)),
        (Some(_), Some(_)) => Err(ParseCliArgumentError::TooManyArguments),
        (None, _) => Err(ParseCliArgumentError::MissingArgument),
    }
}
