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

    let last_line = file.lines.len();
    for message in machine.finish() {
        errors.push(format!("{}:{}: {}", file.path.display(), last_line, message));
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
    use crate::inventory::validator::validate;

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

    #[test]
    fn records_feed_the_validator() {
        let rows: Vec<String> = parse(&crab_file(GOOD))
            .records
            .iter()
            .map(|record| validate(record).unwrap().to_string())
            .collect();
        assert_eq!(
            rows,
            [
                "dr-001\tDrone\t Northwind \tFERROS Demo\tD-1001\tavailable\tSurveyor\t6000\t42.5\t\t\t",
                "rv-001\tRover\tPebble\tFERROS Demo\tG-2001\tmaintenance\t\t\t\ttracks\t128\t64",
            ]
        );
    }

    #[test]
    fn diagnostics_locate_the_problem() {
        let result = parse(&crab_file("CRAB 2\n"));
        assert!(result.records.is_empty());
        assert_eq!(result.errors, ["export/a.crab:1: CRAB file is invalid"]);

        let text = "CRAB 1\nBEGIN DEVICE \"x\"\n  name = \"a\"\n  COMMON\nEND DEVICE\nEND EXPORT\n";
        let result = parse(&crab_file(text));
        assert!(result.records.is_empty());
        assert_eq!(
            result.errors,
            ["export/a.crab:3: rejected record \"x\": field name is outside a section"]
        );
    }

    #[test]
    fn keeps_record_type_and_recovers_at_next_begin() {
        let text =
            "CRAB 1\nBEGIN ENTRY \"e-1\"\n  A\nBEGIN ENTRY \"e-2\"\n  B\nEND ENTRY\nEND EXPORT\n";
        let result = parse(&crab_file(text));
        assert_eq!(
            result.errors,
            ["export/a.crab:4: rejected record \"e-1\": record is not closed"]
        );
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.records[0].kind, "ENTRY");
        assert_eq!(result.records[0].id, "e-2");
        assert_eq!(result.records[0].line, 4);
    }

    const RECORD: &str = "BEGIN DEVICE \"x\"\n  COMMON\n    name = \"a\"\nEND DEVICE\n";

    fn ids(result: &ParseResult) -> Vec<&str> {
        result.records.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn missing_end_export_keeps_complete_records() {
        let text = format!("CRAB 1\n{RECORD}");
        let result = parse(&crab_file(&text));
        assert_eq!(ids(&result), ["x"]);
        assert_eq!(result.errors, ["export/a.crab:5: missing END EXPORT"]);
    }

    #[test]
    fn missing_end_export_drops_unfinished_record() {
        let text = format!("CRAB 1\n{RECORD}BEGIN DEVICE \"y\"\n  COMMON\n");
        let result = parse(&crab_file(&text));
        assert_eq!(ids(&result), ["x"]);
        assert_eq!(
            result.errors,
            [
                "export/a.crab:7: rejected record \"y\": record is not closed",
                "export/a.crab:7: missing END EXPORT",
            ]
        );
    }

    #[test]
    fn missing_end_export_while_skipping_reports_once() {
        // "y" is rejected on its END line, then the file ends while skipping
        let text = format!("CRAB 1\n{RECORD}BEGIN DEVICE \"y\"\nEND ENTRY\n  COMMON\n");
        let result = parse(&crab_file(&text));
        assert_eq!(ids(&result), ["x"]);
        assert_eq!(
            result.errors,
            [
                "export/a.crab:7: rejected record \"y\": expected END DEVICE, found END ENTRY",
                "export/a.crab:8: missing END EXPORT",
            ]
        );
    }

    #[test]
    fn only_blanks_and_comments_may_follow_end_export() {
        let text = format!("CRAB 1\n{RECORD}END EXPORT\n\n; done\n{RECORD}");
        let result = parse(&crab_file(&text));
        assert_eq!(ids(&result), ["x"], "nothing is imported after END EXPORT");
        assert_eq!(
            result.errors,
            (9..=12)
                .map(|n| format!("export/a.crab:{n}: content after END EXPORT"))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn end_export_ends_an_unfinished_record() {
        let text = "CRAB 1\nBEGIN DEVICE \"y\"\n  COMMON\nEND EXPORT\n";
        let result = parse(&crab_file(text));
        assert!(result.records.is_empty());
        assert_eq!(
            result.errors,
            ["export/a.crab:4: rejected record \"y\": record is not closed"]
        );
    }
}
