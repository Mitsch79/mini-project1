use crate::inventory::device::SourceLocation;

use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum DuplicationKind {
    FieldMismatch,
}

impl fmt::Display for DuplicationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DuplicationKind::FieldMismatch => write!(f, "Field mismatch between two entries"),
        }
    }
}

#[derive(Debug)]
pub struct DuplicationError {
    pub kind: DuplicationKind,
    pub device_id: String,
    pub sources: Vec<SourceLocation>,
}

impl fmt::Display for DuplicationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Conflict for device {:?}: {}", self.device_id, self.kind)?;

        for source in &self.sources {
            write!(f, "\n  {}:{}", source.path.display(), source.line)?;
        }

        Ok(())
    }
}

impl Error for DuplicationError {}
