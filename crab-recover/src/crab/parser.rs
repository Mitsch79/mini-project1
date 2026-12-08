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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crab::syntax::{Field, Value};

    fn crab_file(text: &str) -> CrabFile {
        CrabFile {
            path: "export/a.crab".into(),
            lines: text.lines().map(String::from).collect(),
        }
    }

    const GOOD: &str = r#"CRAB 1

BEGIN DEVICE "dr-001"
  COMMON
    name = " Northwind "
    manufacturer = "FERROS Demo"
    serial_number = "D-1001"
    status = "available"
  DRONE
    model = "Surveyor"
    battery_capacity_mah = 6000
    flight_hours = 42.5
END DEVICE

BEGIN DEVICE "rv-001"
  COMMON
    name = "Pebble"
    manufacturer = "FERROS Demo"
    serial_number = "G-2001"
    status = "maintenance"
  ROVER
    drive_type = "tracks"
    mileage_km = 128
    operating_hours = 64
END DEVICE

END EXPORT
"#;

    #[test]
    fn builds_records_with_lines_and_typed_values() {
        let result = parse(&crab_file(GOOD));
        assert_eq!(result.errors, Vec::<String>::new());
        assert_eq!(result.records.len(), 2);

        let drone = &result.records[0];
        assert_eq!(drone.kind, "DEVICE");
        assert_eq!(drone.id, "dr-001");
        assert_eq!(drone.path, std::path::PathBuf::from("export/a.crab"));
        assert_eq!(drone.line, 3);

        let names: Vec<_> = drone
            .sections
            .iter()
            .map(|s| (s.name.as_str(), s.line))
            .collect();
        assert_eq!(names, [("COMMON", 4), ("DRONE", 9)]);

        let field = |section: usize, index: usize| &drone.sections[section].fields[index];
        assert_eq!(
            *field(0, 0),
            Field {
                name: "name".into(),
                value: Value::Str(" Northwind ".into()),
                line: 5,
            }
        );
        assert_eq!(field(1, 1).value, Value::Int("6000".into()));
        assert_eq!(field(1, 2).value, Value::Decimal("42.5".into()));
    }
}