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
    pub fn feed_me(&mut self, line_no: usize, raw: &str) -> Result<(), String> {
        let line = classify(raw);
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
       todo!()
    }
}

fn reject(record: &Record, message: &str) -> Step {
    todo!()
}
