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

use std::ffi::OsStr;

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::runtime_error::RuntimeError;

#[derive(Default)]
pub struct ReaderResult {
    pub files: Vec<CrabFile>,
    pub errors: Vec<RuntimeError>,
}
pub struct CrabFile {
    pub path: PathBuf,
    // Wir brauchen hier ggfs. alle Ergebnisse. Die alte Variante hätte beim ersten Fehler
    // abgebrochen und das ganze File verworfen.
    pub lines: Vec<io::Result<String>>,
}

pub fn collect_crab_files(path: &Path) -> ReaderResult {
    let mut result = ReaderResult::default();
    collect_recursive(path, &mut result);

    if result.files.is_empty() && result.errors.is_empty() {
        result.errors.push(RuntimeError::from(io::Error::new(
            io::ErrorKind::NotFound,
            format!("No .crab files found in {}", path.display()),
        )))
    }
    result
}

fn collect_recursive(path: &Path, result: &mut ReaderResult) {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) => {
            result.errors.push(RuntimeError::from(error));
            return;
        }
    };
    for entry in entries {
        let dir_entry = match entry {
            Ok(dir_entry) => dir_entry,
            Err(error) => {
                result.errors.push(RuntimeError::from(error));
                continue;
            }
        };

        let path = dir_entry.path();
        let file_type = match dir_entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                result.errors.push(RuntimeError::from(error));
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
                    result.errors.push(RuntimeError::from(io::Error::new(
                        error.kind(),
                        format!("{}: {}", path.display(), error),
                    )));
                }
            }
        }
    }
}

fn is_crab_file(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("crab"))
}

pub fn read_crab_file(path: &Path) -> io::Result<Vec<io::Result<String>>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    Ok(read_lines(reader))
}

fn read_lines(reader: impl BufRead) -> Vec<io::Result<String>> {
    reader.lines().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_crab_extension() {
        let path = Path::new("drone.crab");
        assert!(is_crab_file(path));
    }

    #[test]
    fn test_invalid_crab_extension() {
        let path = Path::new("drone.txt");
        assert!(!is_crab_file(path));
    }

    #[test]
    fn test_uppercase_extension() {
        let path = Path::new("drone.CRAB");

        assert!(!is_crab_file(path));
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
        assert!(result.files.iter().any(|file| file.path == file_path));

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
        assert!(result.files.iter().any(|file| file.path == drone));
        assert!(result.files.iter().any(|file| file.path == rover));
        assert!(!result.files.iter().any(|file| file.path == notes));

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

        assert!(result.files.is_empty());
        assert_eq!(result.errors.len(), 1);
        assert!(matches!(
            &result.errors[0],
            RuntimeError::Io(err) if err.kind() == io::ErrorKind::NotFound
        ));

        fs::remove_dir_all(&test_dir)?;

        Ok(())
    }

    #[test]
    fn test_read_lines() -> io::Result<()> {
        let input = "CRAB 1\nBEGIN DEVICE \"dr-001\"\nEND DEVICE\n";

        let results: Vec<Result<String, io::Error>> = read_lines(input.as_bytes());

        let mut lines = Vec::new();
        let mut errors = Vec::new();

        for result in results {
            match result {
                Ok(line) => lines.push(line),
                Err(error) => errors.push(error),
            }
        }

        assert_eq!(errors.len(), 0);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "CRAB 1");
        assert_eq!(lines[1], "BEGIN DEVICE \"dr-001\"");
        assert_eq!(lines[2], "END DEVICE");

        Ok(())
    }
    #[test]
    fn test_invalid_utf8() {
        let input = [0xFF, b'\n', 0xFE];

        let results = read_lines(input.as_slice());

        let mut lines = Vec::new();
        let mut errors = Vec::new();

        for result in results {
            match result {
                Ok(line) => lines.push(line),
                Err(error) => errors.push(error),
            }
        }

        assert_eq!(errors.len(), 2);
        assert_eq!(lines.len(), 0);
    }

    #[test]
    fn test_invalid_utf8_preserves_neighboring_lines() {
        // Das einzelne Byte 0xF6 in "Möwe" ist kein gültiges UTF-8.
        let input = b"COMMON\r\nname = \"M\xF6we\"\nmanufacturer = \"FERROS Demo\"";

        let lines = read_lines(input.as_slice());

        let [Ok(before), Err(error), Ok(after)] = lines.as_slice() else {
            panic!("Erwartet: Ok, Err, Ok. Erhalten: {lines:?}");
        };

        assert_eq!(before, "COMMON");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(after, "manufacturer = \"FERROS Demo\"");
    }
}
