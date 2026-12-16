//! Die Zustandsmaschine liest eine CRAB-Datei Zeile für Zeile und baut daraus
//! Datensätze auf. Welche Abschnitte, Felder und Werte für ein Gerät zulässig
//! sind, prüft anschließend der Validator.

use std::mem;
use std::path::PathBuf;

use super::line::{Line, classify};
use crate::crab::{
    parser::line::LineError,
    syntax::{Field, Record, Section},
};

#[derive(Debug)]
enum State {
    // Die Kopfzeile CRAB 1 steht noch aus.
    Init,
    // Nach der Kopfzeile oder zwischen zwei Datensätzen.
    File,
    // Der offene Datensatz enthält alle bisher gelesenen Abschnitte und Felder.
    InRecord(Record),
    // Nach einem Fehler den Rest des verworfenen Datensatzes überspringen.
    Skipping,
    // Nach END EXPORT sind nur noch Leerzeilen und Kommentare erlaubt.
    End,
    // Die Datei wurde wegen eines ungültigen Headers verworfen.
    RejectedFile,
}

// Ein Schritt liefert den Folgezustand und das Ergebnis für die aktuelle Zeile.
// So kann ein neues BEGIN zugleich einen Fehler melden und den nächsten Datensatz öffnen.
type Step = (State, Result<(), LineError>);

#[derive(Debug)]
pub struct StateMachine {
    path: PathBuf,
    current: State,
    pub records: Vec<Record>,
}

impl StateMachine {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            current: State::Init,
            records: vec![],
        }
    }

    // Ermöglicht es zur erkennen, ob eine Datei wegen ungültigem Headers abgelehnt wurde.
    // Damit kann die Verarbeitung frühzeitig auf den Zustand reagieren und ggfs. abbrechen.
    pub fn file_rejected(&self) -> bool {
        matches!(self.current, State::RejectedFile)
    }

    /// Verarbeitet eine Zeile und gibt eine mögliche Fehlermeldung an den Parser zurück.
    /// Der Parser ergänzt Dateipfad und Zeilennummer und liest danach weiter.
    pub fn feed_me(
        &mut self,
        line_no: usize,
        raw: Result<&str, &std::io::Error>,
    ) -> Result<(), LineError> {
        // Der aktuelle Zustand bestimmt, wie wir auf Lese- und Syntaxfehler reagieren.
        let line = raw
            .map_err(|error| LineError::Other(error.to_string()))
            .and_then(classify);
        // Leerzeilen und Kommentare ändern in keinem Zustand den weiteren Ablauf.
        if matches!(line, Ok(Line::Blank | Line::Comment)) {
            return Ok(());
        }

        // mem::replace nimmt den bisherigen Zustand samt offenem Datensatz aus self
        // heraus, ohne ihn zu kopieren. Init dient nur bis zur Zuweisung von next als Platzhalter.
        let (next, outcome) = match mem::replace(&mut self.current, State::Init) {
            State::Init => match line {
                // Erst eine gültige Kopfzeile gibt die Verarbeitung von Datensätzen frei. (CRAB 1)
                // Auf den Header folgt entsprechend ein Geräteblock/File
                Ok(Line::Header) => (State::File, Ok(())),
                _ => (
                    State::RejectedFile,
                    Err(LineError::InvalidHeader("CRAB file is invalid".into())),
                ),
            },
            State::File => match line {
                // Wenn wir eine BEGIN-Zeile haben, muss die den Typen und die ID in Anführungszeichen beinhalten.
                // Es werdeb dann Zeilennummer, Typ und ID im Zustand gemerkt.
                Ok(Line::Begin { kind, id }) => (self.start(line_no, kind, id), Ok(())),
                // Wenn wir eine "END EXPORT"-Zeile haben, dann sind wir am Ende der Datei
                Ok(Line::EndExport) => (State::End, Ok(())),
                // In allen anderen Fällen haben wir etwas vorgefunden, das nicht der CRAB-Struktur entspricht.
                Ok(_) => (
                    State::File,
                    Err(LineError::UnexpectedContent(
                        "unexpected content outside a record".into(),
                    )),
                ),
                // Eine fehlerhafte BEGIN-Zeile verwirft den gesamten Datensatz.
                Err(error) if matches!(error, LineError::InvalidBegin(_)) => {
                    (State::Skipping, Err(error))
                }
                Err(error) => (State::File, Err(error)),
            },
            // Wenn wir im Status InRecord sind, wird der Aufbau des Geräteeintrags geprüft.
            State::InRecord(record) => self.in_record(record, line_no, line),
            // Den Fehler haben wir bereits gemeldet. Erst bei BEGIN oder END EXPORT
            // setzen wir die Verarbeitung fort, damit keine Folgefehler entstehen.
            // Wir skippen also so lange, bis wir entweder eine neue BEGIN-Zeile, also vermutlich einen
            // neuen Abschnitt finden oder das Ende der Datei erreicht haben (bzw. des Exports).
            State::Skipping => match line {
                Ok(Line::Begin { kind, id }) => (self.start(line_no, kind, id), Ok(())),
                Ok(Line::EndExport) => (State::End, Ok(())),
                _ => (State::Skipping, Ok(())),
            },
            State::End => (
                State::End,
                Err(LineError::UnexpectedContent(
                    "content after END EXPORT".into(),
                )),
            ),
            // Einmal abgewiesene Dateien, bleiben für jede weitere Zeile abgewiesen.
            State::RejectedFile => (State::RejectedFile, Ok(())),
        };

        self.current = next;
        outcome
    }

    /// Prüft am Dateiende, welche Abschlusszeilen fehlen. Bereits abgeschlossene
    /// Datensätze bleiben auch bei einer abgeschnittenen Datei erhalten.
    pub fn finish(&mut self) -> Vec<LineError> {
        let err_msg = LineError::Other("missing END EXPORT".into());
        match mem::replace(&mut self.current, State::End) {
            // Wenn wir Skipping-State sind, bedeutet das, dass wir nach dem Ende des letzten Geräteblocks
            // oder nach HEADER kein END EXPORT gefunden haben. Wir befinden uns also entweder zwischen zwei
            // Geräteblöcken oder nach dem letzten Geräteblock oder direkt nach dem Header.
            State::File | State::Skipping => vec![err_msg],
            // Hier sind wir noch mitten in einem Geräteblock und die Datei endet.
            State::InRecord(record) => {
                // Hier fehlen also sowohl das passende END für den Datensatz als auch END EXPORT.
                let (_, outcome) =
                    reject(&record, &LineError::Other("record is not closed".into()));
                vec![outcome.unwrap_err(), err_msg]
            }
            // Die Datei enthielt überhaupt keinen Header.
            State::Init => vec![LineError::InvalidHeader("missing CRAB 1 header".into())],
            // Die Datei wurde bereits abgelehnt oder regulär beendet.
            State::RejectedFile | State::End => vec![],
        }
    }

    // Pfad und Zeile des BEGIN helfen später, den Datensatz in der Quelldatei zu finden
    // und ermöglichen die konkrete Angabe einer Fehlerstelle.
    fn start(&self, line_no: usize, kind: String, id: String) -> State {
        State::InRecord(Record {
            kind,
            id,
            path: self.path.clone(),
            line: line_no,
            sections: vec![],
        })
    }

    // Hier wird der Aufbau eines Geräteeintrags geprüft.
    fn in_record(
        &mut self,
        mut record: Record,
        line_no: usize,
        line: Result<Line, LineError>,
    ) -> Step {
        // Schon eine unlesbare oder fehlerhafte Zeile verwirft den gesamten Datensatz.
        let line = match line {
            Ok(line) => line,
            Err(message) => return reject(&record, &message),
        };

        match line {
            // Wird oben schon behandelt, aber die match-Arme müssen vollständig sein.
            Line::Blank | Line::Comment => {}
            // Ein Abschnitt hat einen Namen, die Validierung des Namens übernimmt der Validator.
            Line::Section(name) => record.sections.push(Section {
                name,
                line: line_no,
                fields: vec![],
            }),
            Line::Field { name, value } => {
                // Ein Feld gehört immer zum zuletzt begonnenen Abschnitt und darf nicht ausserhalb existieren.
                let Some(section) = record.sections.last_mut() else {
                    return reject(
                        &record,
                        &LineError::UnexpectedContent(format!("field {name} is outside a section")),
                    );
                };
                section.fields.push(Field {
                    name,
                    value,
                    line: line_no,
                });
            }
            Line::End { kind } if kind == record.kind => {
                // Erst das zum BEGIN passende END übernimmt den Datensatz ins Ergebnis.
                // Bspw. BEGIN ENTRY -> END ENTRY oder BEGIN DEVICE -> END DEVICE
                // Ob kind tatsächlich ein valider Wert ist, prüft der Validator.
                self.records.push(record);
                return (State::File, Ok(()));
            }
            Line::End { kind } => {
                // Da der obige Arm zuerst träfe, landen hier die Fälle, in denen kind nicht übereinstimmt.
                let message = format!("expected END {}, found END {kind}", record.kind);
                return reject(&record, &LineError::UnexpectedContent(message));
            }
            Line::Begin { kind, id } => {
                // Hier wird der offene Datensatz verworfen, da BEGIN immer einen neuen Eintrag markiert.
                // Der noch offene Datensatz wird verworfen.
                let (_, outcome) =
                    reject(&record, &LineError::Other("record is not closed".into()));
                return (self.start(line_no, kind, id), outcome);
            }
            Line::EndExport => {
                // END EXPORT beendet die Datei, auch wenn der letzte Datensatz noch offen ist.
                // Der noch offene Datensatz wird verworfen.
                let (_, outcome) =
                    reject(&record, &LineError::Other("record is not closed".into()));
                return (State::End, outcome);
            }
            // Sollte mittendrin wieder ein Header auftauchen, wird der Datensatz auch verworfen.
            Line::Header => {
                return reject(
                    &record,
                    &LineError::InvalidHeader("unexpected CRAB header".into()),
                );
            }
        }
        (State::InRecord(record), Ok(()))
    }
}

// Bei einer Ablehnung eines Eintrags wird in den Zustand Skipping gewechselt und der zugehörige
// Fehler erstellt, wobei Skipping nicht immer weiterverwendet wird,
// bspw. wenn wegen eines neuen BEGIN eine Ablehnung erfolgt und ein neuer Block begonnen wird.
fn reject(record: &Record, message: &LineError) -> Step {
    (
        State::Skipping,
        Err(LineError::Other(format!(
            "rejected record {:?}: {message}",
            record.id
        ))),
    )
}
