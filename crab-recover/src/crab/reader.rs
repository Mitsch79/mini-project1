// Liest das übergebene Verzeichnis und traversiert in die Unterverzeichnisse
// sammelt alle .crab-Dateien (laut Anforderungen sollen ausschließlich .crab-Files gelesen werden)
//
// Verarbeitet Datei- und Verzeichnisnamen als OsString oder PathBuf
//
// Wirft Fehler, wenn
//      * Das Verzeichnis nicht gefunden wurde
//      * Auf Dateien oder Verzeichnisse nicht zugegriffen werden konnte
//      * ?? gar keine .crab-Dateien gefunden wurden ??
//
// Schnittstellendefinition:
//

use std::assert_matches;
use std::env::args_os;
use std::ffi::OsStr;
use std::fmt::Display;
use std::fmt::Formatter;
use std::fs;
use std::fs::File;
use std::io;
use std::io::{BufRead, BufReader};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct ReaderResult {
    pub files: Vec<CrabFile>,
    pub errors: Vec<io::Error>,
}
pub struct CrabFile {
    pub path: PathBuf,
    pub lines: Vec<String>,
}

#[derive(Debug)]
pub enum ParseArgumentError {
    MissingArgument,
    TooManyArguments,
    NotADirectory,
    FilesystemError(Error),
}

impl Display for ParseArgumentError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseArgumentError::MissingArgument => {
                write!(f, "Missing directory argument")
            }
            ParseArgumentError::TooManyArguments => {
                write!(f, "Too many arguments; expected exactly one directory path")
            }
            ParseArgumentError::NotADirectory => {
                write!(f, "Path exists but is not a directory")
            }
            ParseArgumentError::FilesystemError(error) => {
                write!(f, "Cannot access path: {}", error)
            }
        }
    }
}

impl From<ParseArgumentError> for Error {
    fn from(err: ParseArgumentError) -> Self {
        match err {
            ParseArgumentError::MissingArgument | ParseArgumentError::TooManyArguments => {
                Error::new(ErrorKind::InvalidInput, err.to_string())
            }
            ParseArgumentError::NotADirectory => {
                Error::new(ErrorKind::InvalidInput, err.to_string())
            }
            ParseArgumentError::FilesystemError(error) => error,
        }
    }
}

pub fn parse_arguments() -> Result<PathBuf, ParseArgumentError> {
    let args: Vec<_> = args_os().skip(1).collect();

    if args.is_empty() {
        return Err(ParseArgumentError::MissingArgument);
    }
    if args.len() > 1 {
        return Err(ParseArgumentError::TooManyArguments);
    }
    let path_os = args.into_iter().next().unwrap();
    let path = PathBuf::from(&path_os);

    match fs::metadata(&path) {
        Ok(metadata) => {
            if !metadata.is_dir() {
                return Err(ParseArgumentError::NotADirectory);
            }
        }
        Err(error) => {
            return Err(ParseArgumentError::FilesystemError(error));
        }
    }
    match fs::read_dir(&path) {
        Ok(_) => Ok(path),
        Err(error) => Err(ParseArgumentError::FilesystemError(error)),
    }
}

pub fn collect_crab_files(path: &Path) -> ReaderResult {
    let mut result = ReaderResult::default();
    collect_recursive(path, &mut result);

    if result.files.is_empty() && result.errors.is_empty() {
        result.errors.push(io::Error::new(
            io::ErrorKind::NotFound,
            format!("No .crab files found in {}", path.display()),
        ))
    }
    result
}

fn collect_recursive(path: &Path, result: &mut ReaderResult) {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) => {
            result.errors.push(error);
            return;
        }
    };
    for entry in entries {
        let dir_entry = match entry {
            Ok(dir_entry) => dir_entry,
            Err(error) => {
                result.errors.push(error);
                continue;
            }
        };

        let path = dir_entry.path();
        let file_type = match dir_entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                result.errors.push(error);
                continue;
            }
        };

        if file_type.is_dir() {
            collect_recursive(&path, result);
        } else if file_type.is_file() && is_crab_file(&path) {
            match read_crab_file(&path) {
                Ok(lines) => {
                    result.files.push(CrabFile { path, lines });
                }
                Err(error) => {
                    result.errors.push(io::Error::new(
                        error.kind(),
                        format!("{}: {}", path.display(), error),
                    ));
                }
            }
        }
    }
}

fn is_crab_file(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("crab"))
}

pub fn read_crab_file(path: &Path) -> io::Result<Vec<String>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    read_lines(reader)
}

fn read_lines(reader: impl BufRead) -> io::Result<Vec<String>> {
    reader.lines().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_crab_extension() {
        let path = Path::new("drone.crab");
        assert_eq!(is_crab_file(path), true);
    }

    #[test]
    fn test_invalid_crab_extension() {
        let path = Path::new("drone.txt");
        assert_eq!(is_crab_file(path), false);
    }

    #[test]
    fn test_uppercase_extension() {
        let path = Path::new("drone.CRAB");

        assert_eq!(is_crab_file(path), false);
    }

    #[test]
    fn test_directory_not_found() {
        let path = Path::new("non_existing_directory");

        let result = collect_crab_files(path);

        assert_eq!(result.files.len(), 0);
        assert_eq!(result.errors.len(), 1);
    }

    #[test]
    fn test_read_crab_files() -> io::Result<()> {
        let test_dir = std::env::temp_dir().join(format!("crab_test_{}", std::process::id()));

        fs::create_dir_all(&test_dir)?;

        let file_path = test_dir.join("drone.crab");
        fs::write(&file_path, "test content")?;

        let result = collect_crab_files(&test_dir);

        assert_eq!(result.errors.len(), 0);
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files.iter().any(|file| file.path == file_path), true);

        fs::remove_dir_all(&test_dir)?;

        Ok(())
    }

    #[test]
    fn test_recursive_read_crab_files() -> io::Result<()> {
        let test_dir =
            std::env::temp_dir().join(format!("crab_recursive_test_{}", std::process::id()));

        let sub_dir = test_dir.join("archive");

        fs::create_dir_all(&sub_dir)?;

        let drone = test_dir.join("drone.crab");
        let rover = sub_dir.join("rover.crab");
        let notes = test_dir.join("notes.txt");

        fs::write(&drone, "test")?;
        fs::write(&rover, "test")?;
        fs::write(&notes, "test")?;

        let result = collect_crab_files(&test_dir);

        assert_eq!(result.errors.len(), 0);
        assert_eq!(result.files.iter().any(|file| file.path == drone), true);
        assert_eq!(result.files.iter().any(|file| file.path == rover), true);
        assert_eq!(result.files.iter().any(|file| file.path == notes), false);

        fs::remove_dir_all(&test_dir)?;

        Ok(())
    }

    #[test]
    fn test_path_is_file() -> io::Result<()> {
        let test_dir = std::env::temp_dir().join(format!("crab_file_test_{}", std::process::id()));

        fs::create_dir_all(&test_dir)?;

        let file = test_dir.join("drone.crab");
        fs::write(&file, "test")?;

        let result = collect_crab_files(&file);

        assert_eq!(result.files.len(), 0);
        assert_eq!(result.errors.len(), 1);

        fs::remove_dir_all(&test_dir)?;
        Ok(())
    }

    #[test]
    fn test_no_crab_files() -> io::Result<()> {
        let test_dir = std::env::temp_dir().join(format!("crab_empty_test_{}", std::process::id()));

        fs::create_dir_all(&test_dir)?;

        let notes = test_dir.join("notes.txt");
        fs::write(&notes, "test")?;

        let result = collect_crab_files(&test_dir);

        assert_eq!(result.files.is_empty(), true);
        assert_eq!(result.errors.len(), 1);
        assert_eq!(result.errors[0].kind(), io::ErrorKind::NotFound);

        fs::remove_dir_all(&test_dir)?;

        Ok(())
    }

    #[test]
    fn test_read_lines() -> io::Result<()> {
        let input = "CRAB 1\nBEGIN DEVICE \"dr-001\"\nEND DEVICE\n";

        let lines = read_lines(input.as_bytes())?;

        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "CRAB 1");
        assert_eq!(lines[1], "BEGIN DEVICE \"dr-001\"");
        assert_eq!(lines[2], "END DEVICE");

        Ok(())
    }
    #[test]
    fn test_invalid_utf8() {
        let input = [0xFF, 0xFE];

        let result = read_lines(input.as_slice());

        assert_matches!(result, Err(_));
    }

    // Tests for parse_arguments()
}
