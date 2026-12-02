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
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn collect_crab_files(path: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = vec![];

    for result in fs::read_dir(path)? {
        let dir_entry = result?;
        let path = dir_entry.path();
        let file_type = dir_entry.file_type()?;

        if file_type.is_dir() {
            let sub_files = collect_crab_files(&path)?;
            files.extend(sub_files);
        } else if file_type.is_file() && is_crab_file(&path) {
            files.push(path);
        }
    }
    Ok(files)
}

fn is_crab_file(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("crab"))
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

        assert_matches!(result, Err(_));
    }

    #[test]
    fn test_read_crab_files() -> io::Result<()> {
        let test_dir = std::env::temp_dir().join(format!("crab_test_{}", std::process::id()));

        fs::create_dir_all(&test_dir)?;

        let file_path = test_dir.join("drone.crab");
        fs::write(&file_path, "test content")?;

        let result = collect_crab_files(&test_dir)?;

        assert_eq!(result.len(), 1);
        assert_eq!(result.contains(&file_path), true);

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

        let result = collect_crab_files(&test_dir)?;

        assert_eq!(result.len(), 2);

        assert_eq!(result.contains(&drone), true);
        assert_eq!(result.contains(&rover), true);
        assert_eq!(!result.contains(&notes), true);

        Ok(())
    }

    #[test]
    fn test_path_is_file() -> io::Result<()> {
        let test_dir = std::env::temp_dir().join(format!("crab_file_test_{}", std::process::id()));

        fs::create_dir_all(&test_dir)?;

        let file = test_dir.join("drone.crab");
        fs::write(&file, "test")?;

        let result = collect_crab_files(&file);

        assert_matches!(result, Err(_));

        fs::remove_dir_all(&test_dir)?;

        Ok(())
    }
}
