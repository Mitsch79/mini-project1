use std::mem;
use std::path::PathBuf;

use super::line::{Line, classify};
use crate::crab::syntax::{Field, Record, Section};

#[derive(Debug)]
enum State {
    Init,
    File,
    InRecord(Record),
    Skipping,
    End,
}

type Step = (State, Result<(), String>);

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

    /// Feeds one line. Returns the error as a string if the line is refused.
    pub fn feed_me(
        &mut self,
        line_no: usize,
        raw: Result<&str, &std::io::Error>,
    ) -> Result<(), String> {
        let line = raw.map_err(|error| error.to_string()).and_then(classify);
        if matches!(line, Ok(Line::Blank | Line::Comment)) {
            return Ok(());
        }

        let (next, outcome) = match mem::replace(&mut self.current, State::Init) {
            State::Init => match line {
                Ok(Line::Header) => (State::File, Ok(())),
                _ => (State::Init, Err("CRAB file is invalid".into())),
            },
            State::File => match line {
                Ok(Line::Begin { kind, id }) => (self.start(line_no, kind, id), Ok(())),
                Ok(Line::EndExport) => (State::End, Ok(())),
                Ok(_) => (
                    State::File,
                    Err("unexpected content outside a record".into()),
                ),
                Err(message) => (State::File, Err(message)),
            },
            State::InRecord(record) => self.in_record(record, line_no, line),
            State::Skipping => match line {
                Ok(Line::Begin { kind, id }) => (self.start(line_no, kind, id), Ok(())),
                Ok(Line::EndExport) => (State::End, Ok(())),
                _ => (State::Skipping, Ok(())),
            },
            State::End => (State::End, Err("content after END EXPORT".into())),
        };

        self.current = next;
        outcome
    }

    pub fn finish(&mut self) -> Vec<String> {
        let err_msg = "missing END EXPORT";
        match mem::replace(&mut self.current, State::End) {
            State::File | State::Skipping => vec![err_msg.to_string()],
            State::InRecord(record) => {
                let (_, outcome) = reject(&record, "record is not closed");
                vec![outcome.unwrap_err(), err_msg.to_string()]
            }
            State::Init | State::End => vec![],
        }
    }

    fn start(&self, line_no: usize, kind: String, id: String) -> State {
        State::InRecord(Record {
            kind,
            id,
            path: self.path.clone(),
            line: line_no,
            sections: vec![],
        })
    }

    fn in_record(
        &mut self,
        mut record: Record,
        line_no: usize,
        line: Result<Line, String>,
    ) -> Step {
        let line = match line {
            Ok(line) => line,
            Err(message) => return reject(&record, &message),
        };

        match line {
            Line::Blank | Line::Comment => {}
            Line::Section(name) => record.sections.push(Section {
                name,
                line: line_no,
                fields: vec![],
            }),
            Line::Field { name, value } => {
                let Some(section) = record.sections.last_mut() else {
                    return reject(&record, &format!("field {name} is outside a section"));
                };
                section.fields.push(Field {
                    name,
                    value,
                    line: line_no,
                });
            }
            Line::End { kind } if kind == record.kind => {
                self.records.push(record);
                return (State::File, Ok(()));
            }
            Line::End { kind } => {
                let message = format!("expected END {}, found END {kind}", record.kind);
                return reject(&record, &message);
            }
            Line::Begin { kind, id } => {
                // A new record start abandons the currentg one
                let (_, outcome) = reject(&record, "record is not closed");
                return (self.start(line_no, kind, id), outcome);
            }
            Line::EndExport => {
                let (_, outcome) = reject(&record, "record is not closed");
                return (State::End, outcome);
            }
            Line::Header => return reject(&record, "unexpected CRAB header"),
        }
        (State::InRecord(record), Ok(()))
    }
}

fn reject(record: &Record, message: &str) -> Step {
    (
        State::Skipping,
        Err(format!("rejected record {:?}: {message}", record.id)),
    )
}
