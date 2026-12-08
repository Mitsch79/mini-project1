use crate::crab::reader::CrabFile;
use crate::crab::syntax::Record;

mod fsm;
mod line;

#[derive(Debug, Default, PartialEq)]
pub struct ParseResult {
    pub records: Vec<Record>,
    pub errors: Vec<String>,
}

/// File parsing function
pub fn parse(file: &CrabFile) -> ParseResult {
    let mut machine = fsm::StateMachine::new(file.path.clone());
    let mut errors = vec![];

    for (index, line) in file.lines.iter().enumerate() {
        let line_no = index + 1;
        if let Err(message) = machine.feed_me(line_no, line) {
            errors.push(format!("{}:{}: {}", file.path.display(), line_no, message));
        }
    }

    ParseResult {
        records: machine.records,
        errors,
    }
}
