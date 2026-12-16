use crate::crab::parser::line::LineError;
use crate::crab::parser_error::ParserError;
use crate::crab::reader::CrabFile;
use crate::crab::syntax::Record;

mod fsm;
mod line;
mod line_error;

#[derive(Debug, Default)]
pub struct ParseResult {
    pub records: Vec<Record>,
    pub errors: Vec<ParserError>,
}

// Parst einen Vector von Files und gibt die Results als Vector zurück
pub fn parse_files(files: &Vec<CrabFile>) -> Vec<ParseResult> {
    let mut result: Vec<ParseResult> = vec![];

    for file in files {
        let parsed: ParseResult = parse(file);
        result.push(parsed);
    }
    result
}

/// File parsing function
pub fn parse(file: &CrabFile) -> ParseResult {
    let mut machine = fsm::StateMachine::new(file.path.clone());
    let mut errors = Vec::new();

    // Closure zur Erstellung der ParserError
    let parser_error = |line, error: LineError| ParserError {
        path: file.path.clone(),
        line,
        message: error.to_string(),
    };

    for (index, line) in file.lines.iter().enumerate() {
        let line_no = index + 1;

        // Parsen der Struktur per Statemachine
        if let Err(message) = machine.feed_me(line_no, line.as_deref()) {
            errors.push(parser_error(line_no, message));

            if machine.file_rejected() {
                break;
            }
        }
    }

    for message in machine.finish() {
        errors.push(parser_error(file.lines.len().max(1), message));
    }

    ParseResult {
        records: machine.records,
        errors,
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::crab::syntax::{Field, Value};
    use crate::inventory::validator::validate;

    fn crab_file(text: &str) -> CrabFile {
        CrabFile {
            path: "export/a.crab".into(),
            lines: text.lines().map(|s| Ok(String::from(s))).collect(),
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
    fn invalid_id_reports_one_reason_and_keeps_next_device() {
        for (id, reason) in [
            ("dr\t001", "tab in quoted string"),
            ("dr\r001", "bare CR"),
            ("dr\"001", "unpaired double quote"),
        ] {
            let input = GOOD.replace("dr-001", id);
            let result = parse(&crab_file(&input));

            // Das zweite Gerät muss erhalten bleiben.
            assert_eq!(ids(&result), ["rv-001"]);

            // Keine Folgefehler.
            assert_eq!(result.errors.len(), 1);

            // Korrekte Fehlerposition.
            assert_eq!(result.errors[0].line, 3);

            // Verständlicher Fehlergrund.
            assert!(result.errors[0].message.contains(reason));
        }
    }

    #[test]
    fn builds_records_with_lines_and_typed_values() {
        let result = parse(&crab_file(GOOD));
        assert!(result.errors.is_empty());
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
    fn fail_on_invalid_first_line() {
        let invalid_file = format!("CRAB 0\n{GOOD}");
        let result = parse(&crab_file(&invalid_file));
        assert_eq!(result.errors.len(), 1);
        assert_eq!(result.errors[0].line, 1);
        assert_eq!(result.errors[0].message, "CRAB file is invalid");

        assert!(result.records.is_empty());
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
        // cases: Dateiinhalt, erwartete Zeile mit Fehler, erwartete Fehlermeldung
        let cases = [
            ("CRAB 2\n", 1, "CRAB file is invalid"),
            (
                "CRAB 1\nBEGIN DEVICE \"x\"\n  name = \"a\"\n  COMMON\nEND DEVICE\nEND EXPORT\n",
                3,
                r#"rejected record "x": field name is outside a section"#,
            ),
        ];

        for (input, expected_line, expected_message) in cases {
            let file = crab_file(input);
            let result = parse(&file);

            assert!(result.records.is_empty());

            let [error] = result.errors.as_slice() else {
                panic!("Expected exactly one parser error, got {:?}", result.errors);
            };

            assert_eq!(error.path, file.path);
            assert_eq!(error.line, expected_line);
            assert_eq!(error.message, expected_message);
        }
    }

    #[test]
    fn keeps_record_type_and_recovers_at_next_begin() {
        let text =
            "CRAB 1\nBEGIN ENTRY \"e-1\"\n  A\nBEGIN ENTRY \"e-2\"\n  B\nEND ENTRY\nEND EXPORT\n";
        let result = parse(&crab_file(text));
        assert_matches!(
            result.errors.as_slice(),
            [ParserError { path, line: 4, message }]
                if path == std::path::Path::new("export/a.crab")
                && message == "rejected record \"e-1\": record is not closed"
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
        assert_matches!(
            result.errors.as_slice(),
            [ParserError { path, line: 5, message }]
                if path == std::path::Path::new("export/a.crab")
                && message == "missing END EXPORT"
        );
    }

    #[test]
    fn missing_end_export_drops_unfinished_record() {
        let text = format!("CRAB 1\n{RECORD}BEGIN DEVICE \"y\"\n  COMMON\n");
        let file = crab_file(&text);
        let result = parse(&file);

        assert_matches!(ids(&result).as_slice(), ["x"]);

        assert_matches!(
            result.errors.as_slice(),
            [
                ParserError { path: p1, line: 7, message: m1 },
                ParserError { path: p2, line: 7, message: m2 },
            ] if p1 == &file.path
                && p2 == &file.path
                && m1 == r#"rejected record "y": record is not closed"#
                && m2 == "missing END EXPORT"
        );
    }

    #[test]
    fn missing_end_export_while_skipping_reports_once() {
        // "y" is rejected on its END line, then the file ends while skipping
        let text = format!("CRAB 1\n{RECORD}BEGIN DEVICE \"y\"\nEND ENTRY\n  COMMON\n");
        let file = crab_file(&text);
        let result = parse(&file);

        assert_matches!(ids(&result).as_slice(), ["x"]);

        assert_matches!(
            result.errors.as_slice(),
            [
                ParserError { path: p1, line: 7, message: m1 },
                ParserError { path: p2, line: 8, message: m2 },
            ] if p1 == &file.path
                && p2 == &file.path
                && m1 == r#"rejected record "y": expected END DEVICE, found END ENTRY"#
                && m2 == "missing END EXPORT"
        );
    }

    #[test]
    fn only_blanks_and_comments_may_follow_end_export() {
        let text = format!("CRAB 1\n{RECORD}END EXPORT\n\n; done\n{RECORD}");
        let file = crab_file(&text);
        let result = parse(&file);

        assert_matches!(
            ids(&result).as_slice(),
            ["x"],
            "nothing is imported after END EXPORT"
        );

        assert_matches!(result.errors.as_slice(), [_, _, _, _]);

        for (error, expected_line) in result.errors.iter().zip(9..=12) {
            assert_matches!(
                error,
                ParserError { path, line, message }
                    if path == &file.path
                        && *line == expected_line
                        && message == "content after END EXPORT"
            );
        }
    }

    #[test]
    fn end_export_ends_an_unfinished_record() {
        let text = "CRAB 1\nBEGIN DEVICE \"y\"\n  COMMON\nEND EXPORT\n";
        let file = crab_file(text);
        let result = parse(&file);

        assert_matches!(result.records.as_slice(), []);

        assert_matches!(
            result.errors.as_slice(),
            [ParserError { path, line: 4, message }]
                if path == &file.path
                    && message == r#"rejected record "y": record is not closed"#
        );
    }

    // Wir stellen mit dem Test sicher, dass die Prüfung auf ein einzelnes CR nicht bei \r\n anschlägt.
    // BufRead::lines sollte die entfernt haben.
    #[test]
    fn accepts_mixed_line_endings() {
        let input = "CRAB 1\r\n; Kommentar\nEND EXPORT\r\n";

        let result = parse(&crab_file(input));

        assert!(result.errors.is_empty());
        assert!(result.records.is_empty());
    }
}
