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

    #[test]
    fn classifies_structure_lines() {
        assert_eq!(classify("  \t"), Ok(Line::Blank));
        assert_eq!(classify("  ; note"), Ok(Line::Comment));
        assert_eq!(classify("CRAB 1  "), Ok(Line::Header));
        assert_eq!(classify("END EXPORT"), Ok(Line::EndExport));
        assert_eq!(
            classify("BEGIN DEVICE \"dr-001\""),
            Ok(Line::Begin {
                kind: "DEVICE".into(),
                id: "dr-001".into()
            })
        );
        assert_eq!(
            classify("END DEVICE"),
            Ok(Line::End {
                kind: "DEVICE".into()
            })
        );
        assert_eq!(classify("  COMMON"), Ok(Line::Section("COMMON".into())));
    }

    #[test]
    fn classifies_fields_with_typed_values() {
        let field = |name: &str, value: Value| {
            Ok(Line::Field {
                name: name.into(),
                value,
            })
        };
        assert_eq!(
            classify("    name = \" Northwind \""),
            field("name", Value::Str(" Northwind ".into()))
        );
        assert_eq!(
            classify("mah=6000"),
            field("mah", Value::Int("6000".into()))
        );
        assert_eq!(
            classify("hours = 42.5"),
            field("hours", Value::Decimal("42.5".into()))
        );
    }

    #[test]
    fn rejects_malformed_lines() {
        assert!(classify("BEGIN DEVICE").is_err());
        assert!(classify("BEGIN DEVICE dr-001").is_err());
        assert!(classify("two words").is_err());
    }

    #[test]
    fn decodes_doubled_quotes() {
        let value = |line: &str| match classify(line) {
            Ok(Line::Field { value, .. }) => value,
            other => panic!("expected a field, got {other:?}"),
        };
        assert_eq!(
            value(r#"title = "The ""Blue"" Edition""#),
            Value::Str(r#"The "Blue" Edition"#.into())
        );
        assert_eq!(
            value(r#"t = """Quoted""""#),
            Value::Str(r#""Quoted""#.into())
        );
        assert_eq!(value(r#"t = """""#), Value::Str(r#"""#.into()));
        assert_eq!(value(r#"t = """#), Value::Str("".into()));

        assert_eq!(
            classify(r#"BEGIN DEVICE "id""1""#),
            Ok(Line::Begin {
                kind: "DEVICE".into(),
                id: r#"id"1"#.into()
            })
        );
    }

    #[test]
    fn rejects_lone_quotes() {
        assert!(classify(r#"t = "bad"quote""#).is_err());
        assert!(classify(r#"t = """"#).is_err());
        assert!(classify(r#"BEGIN DEVICE "a"b""#).is_err());
    }
}
