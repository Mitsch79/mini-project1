use crate::crab::syntax::Value;

/// Type of line inside a CRAB file
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Blank,
    Comment,
    Header,
    Begin { kind: String, id: String },
    End { kind: String },
    EndExport,
    Section(String),
    Field { name: String, value: Value },
}

/// Gives the type of the given line
pub fn classify(raw: &str) -> Result<Line, String> {
    let text = raw.trim_matches([' ', '\t']);

    if text.is_empty() {
        return Ok(Line::Blank);
    }
    if text.starts_with(';') {
        return Ok(Line::Comment);
    }
    if text == "CRAB 1" {
        // Hardcoded for now, not ideal?
        return Ok(Line::Header);
    }
    if text == "END EXPORT" {
        return Ok(Line::EndExport);
    }
    if let Some(rest) = text.strip_prefix("BEGIN ") {
        let (kind, id) = rest
            .split_once(' ')
            .ok_or_else(|| format!("expected BEGIN <TYPE> <id>, found {text}"))?;
        let id =
            unquote(id).ok_or_else(|| format!("record ID must be a quoted string, found {id}"))?;
        return Ok(Line::Begin {
            kind: kind.to_owned(),
            id,
        });
    }
    if let Some(kind) = text.strip_prefix("END ") {
        return Ok(Line::End {
            kind: kind.to_owned(),
        });
    }
    if let Some((name, value)) = text.split_once('=') {
        return Ok(Line::Field {
            name: name.trim_matches([' ', '\t']).to_owned(),
            value: to_value(value.trim_matches([' ', '\t']))?,
        });
    }
    if text.contains([' ', '\t']) {
        return Err(format!("expected a section name, found {text}"));
    }
    Ok(Line::Section(text.to_owned()))
}

fn unquote(text: &str) -> Option<String> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    if inner.replace("\"\"", "").contains('"') {
        return None;
    }
    Some(inner.replace("\"\"", "\""))
}

fn to_value(raw: &str) -> Result<Value, String> {
    if raw.starts_with('"') {
        return unquote(raw)
            .map(Value::Str)
            .ok_or_else(|| format!("invalid string {raw}"));
    }
    if raw.contains('.') {
        Ok(Value::Decimal(raw.to_owned()))
    } else {
        Ok(Value::Int(raw.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str, value: Value) -> Line {
        Line::Field {
            name: name.into(),
            value,
        }
    }

    #[test]
    fn classifies_structure_lines() {
        let cases = [
            ("  \t", Line::Blank),
            ("  ; note", Line::Comment),
            ("CRAB 1  ", Line::Header),
            ("END EXPORT", Line::EndExport),
            (
                r#"BEGIN DEVICE "dr-001""#,
                Line::Begin {
                    kind: "DEVICE".into(),
                    id: "dr-001".into(),
                },
            ),
            (
                "END DEVICE",
                Line::End {
                    kind: "DEVICE".into(),
                },
            ),
            ("  COMMON", Line::Section("COMMON".into())),
        ];

        for (input, expected) in cases {
            assert_eq!(classify(input), Ok(expected), "Eingabe: {input:?}");
        }
    }

    #[test]
    // Das sind Values, die nach Spezifikation zulässig sind
    fn classifies_fields_with_typed_values() {
        let cases = [
            (
                r#"    name = " Northwind ""#,
                field("name", Value::Str(" Northwind ".into())),
            ),
            ("mah=6000", field("mah", Value::Int("6000".into()))),
            (
                "hours = 42.5",
                field("hours", Value::Decimal("42.5".into())),
            ),
            (
                "hours = -42.5",
                field("hours", Value::Decimal("-42.5".into())),
            ),
            ("hours = -42", field("hours", Value::Int("-42".into()))),
            (
                "hours = -0.00",
                field("hours", Value::Decimal("-0.00".into())),
            ),
            (r#"hours = "42""#, field("hours", Value::Str("42".into()))),
            ("hours = 0042", field("hours", Value::Int("0042".into()))),
            (
                "hours = 0042.5",
                field("hours", Value::Decimal("0042.5".into())),
            ),
        ];

        for (input, expected) in cases {
            assert_eq!(classify(input), Ok(expected), "Eingabe: {input:?}");
        }
    }

    #[test]
    // Das sind Values, die nach Spezifikation nicht zulässig sind.
    // Der Parser muss die aber erstmal durchreichen, weil der Validator die prüfen muss.
    // Die Testfälle können wir dann im Validator gegenprüfen.
    fn classifies_fields_with_invalid_number_format() {
        let cases = [
            ".5", "+42", "1e3", "42.", "42.5.6", "--42", "-", "NaN", "Infinity", "", " ",
        ];

        for input in cases {
            let input = format!("value = {input}");
            println!("{:?}", classify(&input));
            assert!(!classify(&input).is_err());
        }
    }

    #[test]
    fn rejects_malformed_lines() {
        let cases = ["BEGIN DEVICE", "BEGIN DEVICE dr-001", "two words"];

        for input in cases {
            assert!(classify(input).is_err(), "Eingabe: {input:?}");
        }
    }

    #[test]
    fn decodes_doubled_quotes() {
        let cases = [
            (
                r#"title = "The ""Blue"" Edition""#,
                field("title", Value::Str(r#"The "Blue" Edition"#.into())),
            ),
            (
                r#"t = """Quoted""""#,
                field("t", Value::Str(r#""Quoted""#.into())),
            ),
            (r#"t = """""#, field("t", Value::Str(r#"""#.into()))),
            (r#"t = """#, field("t", Value::Str("".into()))),
            (
                r#"BEGIN DEVICE "id""1""#,
                Line::Begin {
                    kind: "DEVICE".into(),
                    id: r#"id"1"#.into(),
                },
            ),
        ];

        for (input, expected) in cases {
            assert_eq!(classify(input), Ok(expected), "Eingabe: {input:?}");
        }
    }

    #[test]
    fn rejects_lone_quotes() {
        let cases = [r#"t = "bad"quote""#, r#"t = """"#, r#"BEGIN DEVICE "a"b""#];

        for input in cases {
            assert!(classify(input).is_err(), "Eingabe: {input:?}");
        }
    }
}
