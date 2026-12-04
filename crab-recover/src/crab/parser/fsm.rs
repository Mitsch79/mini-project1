use std::io::{Error, ErrorKind};

/// Parser state machine
#[derive(Debug)]
enum State {
    Init,
    File,
    Device,
    // Common,
    // Drone,
    // Rover,
    End,
}

#[derive(Debug)]
pub struct StateMachine {
    current: State,
    current_buffer: Vec<(String, String)>,
    pub valid_results: Vec<Vec<(String, String)>>,
}

impl StateMachine {
    pub fn new() -> Self {
        Self {
            current: State::Init,
            current_buffer: vec![],
            valid_results: vec![],
        }
    }

    fn next_state(&mut self, next: State) {
        // dbg!(&next);
        self.current = next;
    }

    pub fn feed_me(&mut self, line: &str) -> Result<(), Error> {
        // println!("{}", line);
        match self.current {
            State::Init => {
                if line.is_empty() || line.starts_with(';') {
                    // these are fine
                } else if line.contains("CRAB 1") {
                    self.next_state(State::File);
                } else {
                    return Err(Error::new(ErrorKind::InvalidInput, "CRAB file is invalid"));
                }
            }
            State::File => {
                // there could be other sections than device as the crab fileformat document shows
                if line.starts_with(";") {
                    // skip comment
                } else if line.contains("BEGIN DEVICE") {
                    self.next_state(State::Device);
                    // find id
                    // could we use trim_matches('"')?
                    if let Some(x) = line.find("\"") {
                        let id_string_raw = &line[x + 1..];
                        if let Some(y) = id_string_raw.find("\"") {
                            // println!("{} {}", y, id_string_raw);
                            self.current_buffer
                                .push(("id".to_owned(), id_string_raw[0..y].to_owned()));
                        } else {
                            return Err(Error::new(
                                ErrorKind::InvalidInput,
                                format!("No closing \" in {}", id_string_raw),
                            ));
                        }
                    } else {
                        return Err(Error::new(
                            ErrorKind::InvalidInput,
                            format!("No id found in {}", line),
                        ));
                    }
                } else if line.contains("END EXPORT") {
                    self.next_state(State::End);
                }
            }
            State::Device => {
                if line.starts_with(";") {
                    // skip comment
                } else if line.contains("END DEVICE") {
                    self.valid_results.push(self.current_buffer.clone());
                    self.current_buffer = vec![];
                    self.next_state(State::File);
                } else if line.contains("=") {
                    // key value
                    let pair = line.split_once("=");
                    if let Some((k, v)) = pair {
                        // println!("Pair {}: {}", k, v);
                        self.current_buffer
                            .push((k.trim().to_owned(), v.trim().trim_matches('"').to_owned()));
                    }
                } else if line.contains("END EXPORT") {
                    self.next_state(State::End);
                } else {
                    // section, e.g. COMMON
                    let word = line.trim();
                    if word.contains(" ") {
                        return Err(Error::new(
                            ErrorKind::Unsupported,
                            format!(
                                "Expected section, but got more than one word: {}",
                                line.trim()
                            ),
                        ));
                    }
                    self.current_buffer
                        .push(("section".to_owned(), word.to_owned()));
                }
            }
            State::End => {
                return Err(Error::new(
                    ErrorKind::Unsupported,
                    "CRAB file already ended".to_owned(),
                ));
            }
        }
        Ok(())
    }
}
