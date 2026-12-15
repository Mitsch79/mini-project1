//! Die einzelnen Module liefern ihre eigenen Fehlertypen zurück. Erst `run()`
//! fasst sie in einem `Vec<RuntimeError>` zusammen. In `main()` werden die
//! Meldungen ausgegeben und der Exitcode bestimmt.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use crate::cli::cli_error::ParseCliArgumentError;
use crate::crab::parser_error::ParserError;
use crate::inventory::duplication_error::DuplicationError;
use crate::inventory::validation_error::ValidationError;

/// Jede Variante enthält den ursprünglichen Fehler des jeweiligen Verarbeitungsschritts.
#[derive(Debug)]
pub enum RuntimeError {
    Arguments(ParseCliArgumentError),
    Io(io::Error),
    Parser(ParserError),
    Validation(ValidationError),
    Duplication(DuplicationError),
}

// Durch die From-Implementierungen kann run() einzelne Fehler mit error.into()
// und ganze Fehlerlisten mit .map(RuntimeError::from) umwandeln.
// Wir sparen damit am Ende die ganzen IF-Kaskaden, alles wird leserlicher und
// wir haben eine Stelle, die die Konvertierung definiert.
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
        Self::Duplication(error)
    }
}

impl Display for RuntimeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        // Bei der Ausgabe mit eprintln!("{err}") bleibt der Wortlaut des Moduls erhalten.
        Display::fmt(self.inner(), f)
    }
}

impl Error for RuntimeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        // Jede Variante hat eine Ursache. Über source() bleibt der ursprüngliche
        // Fehler mit seinem konkreten Typ für den Aufrufer zugänglich.
        Some(self.inner())
    }
}

impl RuntimeError {
    // Display und source() brauchen denselben Zugriff auf den enthaltenen Fehler.
    // Über &dyn Error können beide mit allen Fehlertypen arbeiten.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Arguments(error) => error,
            Self::Io(error) => error,
            Self::Parser(error) => error,
            Self::Validation(error) => error,
            Self::Duplication(error) => error,
        }
    }

    /// Liefert den Exitcode für diesen Fehler gemäß den Vorgaben für die Kommandozeile.
    pub fn exit_code(&self) -> u8 {
        match self {
            // Bei fehlenden oder überzähligen Argumenten endet run() vor der TSV-Ausgabe.
            Self::Arguments(_) => 2,
            // Bei Verarbeitungsfehlern gibt run() die geretteten Geräte trotzdem aus.
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // E steht für den konkreten Fehlertyp des Moduls. Wir merken uns die Meldung,
    // bevor into() den Fehler in einen RuntimeError konvertiert bzw. wrapped.
    // Deshalb wird auch Into<RuntimeError> gefordert, weil wir nur Fehler wir nur Fehler wrappen können,
    // für die from implementiert wurde (und damit auch into, das wir dann ja geschenkt bekommen).
    // Danach prüfen wir Meldung und Exitcode.
    fn assert_wrapped<E: Error + Into<RuntimeError> + 'static>(error: E, exit_code: u8) {
        let message = error.to_string();
        let runtime_error = error.into();
        assert_eq!(runtime_error.exit_code(), exit_code);
        assert_eq!(runtime_error.to_string(), message);
        // is::<E>() prüft, ob source() den ursprünglichen Fehlertyp zurückgibt.
        // Im Java-StackTrace wäre das der Cause.
        assert!(runtime_error.source().unwrap().is::<E>());
    }

    #[test]
    fn wraps_argument_and_io_errors() {
        // Ein fehlendes Argument ist ein Aufruffehler. Ein angegebener Pfad,
        // den das Dateisystem nicht findet, führt dagegen zu einem IO-Error.
        assert_wrapped(ParseCliArgumentError::MissingArgument, 2);
        assert_wrapped(ParseCliArgumentError::TooManyArguments, 2);
        assert_wrapped(io::Error::from(io::ErrorKind::NotFound), 1);
    }

    #[test]
    fn wraps_duplication_error() {
        //Wir testen das Wrappen eines DuplicationError.
        assert_wrapped(
            DuplicationError {
                kind: crate::inventory::duplication_error::DuplicationKind::FieldMismatch,
                device_id: "dr-001".into(),
                sources: vec![],
            },
            1,
        );
    }

    #[test]
    fn wraps_parser_error() {
        // Zuerst das Format der Parserdiagnose mit Pfad und Zeile prüfen.
        // assert_wrapped prüft anschließend, ob die Umwandlung den Text erhält.
        let parser = ParserError {
            path: "export/a.crab".into(),
            line: 5,
            message: "missing END EXPORT".into(),
        };
        assert_eq!(parser.to_string(), "export/a.crab:5: missing END EXPORT");
        assert_wrapped(parser, 1);
    }

    #[test]
    fn wraps_validation_error() {
        // Bei der Validierung gehört auch die Geräte-ID zur Fehlermeldung.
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
