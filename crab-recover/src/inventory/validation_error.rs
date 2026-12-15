use std::fmt;
use std::path::PathBuf;

// Die Feldprüfung kennt nur die Zeile und den Grund der Ablehnung.
pub(super) type Failure = (usize, String);

#[derive(Debug)]
pub struct ValidationError {
    pub path: PathBuf,
    pub line: usize,
    pub device_id: String,
    pub message: String,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: rejected device {:?}: {}",
            self.path.display(),
            self.line,
            self.device_id,
            self.message
        )
    }
}

impl std::error::Error for ValidationError {}
