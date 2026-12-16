//! Zerlegt einzelne CRAB-Zeilen in ihre Bestandteile. Die Statemachine
//! prüft anschließend, ob die Zeile an dieser Stelle der Datei zulässig ist.

pub use super::line_error::LineError;
use crate::crab::syntax::Value;

/// Zeilentyp mit den aus der Zeile gelesenen Angaben.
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

// Prüft auf alleinstehendes CR in der aktuellen Zeile und
// gibt ggfs. einen Error zurück.
fn check_cr(text: &str) -> Result<&str, String> {
    if text.contains('\r') {
        return Err("bare CR is not allowed".into());
    }

    Ok(text)
}

// Prüft den BEGIN-Block
fn parse_begin(rest: &str) -> Result<Line, String> {
    let (kind, id) = rest
        .split_once(' ')
        .ok_or_else(|| format!("expected BEGIN <TYPE> <id>, found BEGIN {rest}"))?;

    // Hier prüfen wir auf paarige und umgebende Anführungszeichen und auf
    // nicht zulässige Tabs
    let id = parse_quoted_string(id).map_err(|error| format!("invalid record ID: {error}"))?;

    Ok(Line::Begin {
        kind: kind.to_owned(),
        id,
    })
}

// Hier wird die Syntax der übrigen Zeilen geprüft.
fn parse_other(text: &str) -> Result<Line, String> {
    // Leerzeilen
    if text.is_empty() {
        return Ok(Line::Blank);
    }

    // Kommentare
    if text.starts_with(';') {
        return Ok(Line::Comment);
    }

    // Dateiheader
    if text == "CRAB 1" {
        return Ok(Line::Header);
    }

    // Dateiende
    if text == "END EXPORT" {
        return Ok(Line::EndExport);
    }

    // Datensatzende
    if let Some(kind) = text.strip_prefix("END ") {
        return Ok(Line::End {
            kind: kind.to_owned(),
        });
    }

    // Feld und Wert
    if let Some((name, value)) = text.split_once('=') {
        return Ok(Line::Field {
            name: name.trim_matches([' ', '\t']).to_owned(),
            value: to_value(value.trim_matches([' ', '\t']))?,
        });
    }

    // Abschnittsname
    if text.contains([' ', '\t']) {
        return Err(format!("expected a section name, found {text}"));
    }

    Ok(Line::Section(text.to_owned()))
}

/// Bestimmt den Zeilentyp und meldet Fehler beim Zerlegen der Zeile.
pub fn classify(raw: &str) -> Result<Line, LineError> {
    let text = raw.trim_matches([' ', '\t']);

    // Wir unterscheiden erstmal die Zeilenfehler in Fehler im BEGIN-Teil
    // und den Rest. Perspektivisch könne wir dadurch spezifischer reagieren.
    match text.strip_prefix("BEGIN ") {
        Some(rest) => check_cr(rest)
            .and_then(parse_begin)
            .map_err(LineError::InvalidBegin),

        None => check_cr(text)
            .and_then(parse_other)
            .map_err(LineError::Other),
    }
}

/// Entfernt die äußeren Anführungszeichen und decodiert doppelte
/// Anführungszeichen im Inneren. Für Feldwerte und IDs gelten dieselben Regeln.
fn parse_quoted_string(text: &str) -> Result<String, &'static str> {
    let inner = text
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or("expected a quoted string")?;

    if inner.contains('\t') {
        return Err("tab in quoted string");
    }

    if inner.replace("\"\"", "").contains('"') {
        return Err("unpaired double quote");
    }

    Ok(inner.replace("\"\"", "\""))
}

/// Prüft die CRAB-Zahlensyntax. Der Validator wandelt den Text später in den
/// zum Feld passenden Zahlentyp um und prüft den zulässigen Wertebereich.
fn parse_number_syntax(value: &str) -> Result<Value, String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());

    // Das optionale Minus nur für die Prüfung abtrennen. Im Ergebnis bleibt
    // die ursprüngliche Schreibweise einschließlich führender Nullen erhalten.
    let number = value.strip_prefix('-').unwrap_or(value);

    // Bei Dezimalzahlen müssen auf beiden Seiten des Punktes Ziffern stehen.
    // Ein weiterer Punkt bleibt im Nachkommateil und scheitert an digits().
    match number.split_once('.') {
        None if digits(number) => Ok(Value::Int(value.to_owned())),

        Some((whole, fraction)) if digits(whole) && digits(fraction) => {
            Ok(Value::Decimal(value.to_owned()))
        }

        _ => Err(format!("invalid number {value:?}")),
    }
}

/// Die Anführungszeichen entscheiden, ob etwa `"42"` als Text oder `42`
/// als Ganzzahl in den Datensatz eingeht.
fn to_value(raw: &str) -> Result<Value, String> {
    if raw.starts_with('"') {
        return parse_quoted_string(raw)
            .map(Value::Str)
            .map_err(|error| format!("invalid string: {error}"));
    }

    parse_number_syntax(raw)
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
        // Die Einrückung und Leerzeichen am Zeilenende ändern den Zeilentyp nicht.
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
    fn classifies_fields_with_typed_values() {
        // Für jedes Feld prüfen wir den Namen, den Werttyp und den erhaltenen Inhalt.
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
            // Die Anführungszeichen kennzeichnen einen String und entfallen beim Einlesen.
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
    fn classifies_fields_with_invalid_number_format() {
        // Auch Schreibweisen, die Rust als f64 akzeptiert, können in CRAB ungültig sein.
        let cases = [
            "-.5",      // Fehlender Ganzzahlanteil bei negativer Zahl
            ".5",       // Fehlender Ganzzahlanteil bei positiver Zahl
            "+42",      // Plus-Zeichen bei Ganzzahl
            "+42.5",    // Plus-Zeichen bei Dezimalzahl
            "1e3",      // Exponentialschreibweise
            "42.",      // Dezimalzahl mit fehlendem Nachkommateil
            "42.5.6",   // Mehrfacher Dezimalpunkt
            "--42",     // doppeltes Minusvorzeichen bei Ganzzahl
            "--42.5",   // doppeltes Minusvorzeichen bei Dezimalzahl
            "-",        // Nur Minusvorzeichen ohne jede Zahl
            "NaN",      // nicht zulässig, kann durch f64 geparst werden
            "Infinity", // nicht zulässig, kann durch f64 geparst werden
            "",         // Fehlender Wert nach dem Gleichheitszeichen
            " ",        // Nur Leerzeichen nach dem Gleichheitszeichen
            ".",        // Nur Dezimalpunkt
            "-.",       // Minuszeichen und Dezimalpunkt ohne Ziffern
            "42,5",     // Dezimalkomma
            "1_000",    // Zifferntrennzeichen
            "1 000",    // Leerzeichen innerhalb der Zahl
            "0xFF",     // Hexadezimalschreibweise
            "42a",      // Buchstaben innerhalb der Zahl
            "１２",     // Nicht-ASCII-Ziffern
        ];

        for input in cases {
            let line = format!("value = {input}");
            let message = format!("invalid number \"{}\"", input.trim_start());
            let expected = LineError::Other(message);
            assert_eq!(classify(&line), Err(expected), "Eingabe: {input:?}");
        }
    }

    #[test]
    fn rejects_malformed_lines() {
        // BEGIN erfordert eine ID in Anführungszeichen. Abschnittsnamen dürfen keine Leerzeichen enthalten.
        let cases = ["BEGIN DEVICE", "BEGIN DEVICE dr-001", "two words"];

        for input in cases {
            assert!(classify(input).is_err(), "Eingabe: {input:?}");
        }
    }

    #[test]
    fn decodes_doubled_quotes() {
        // Die Fälle decken Anführungszeichen im Text, an den Rändern und in IDs ab.
        // Vier Anführungszeichen ergeben ein einzelnes Zeichen, zwei einen leeren String.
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
        // Auch in einer ID muss jedes innere Anführungszeichen verdoppelt sein.
        let cases = [
            (
                r#"t = "bad"quote""#,
                LineError::Other("invalid string: unpaired double quote".into()),
            ),
            (
                r#"t = """"#,
                LineError::Other("invalid string: unpaired double quote".into()),
            ),
            (
                r#"BEGIN DEVICE "a"b""#,
                LineError::InvalidBegin("invalid record ID: unpaired double quote".into()),
            ),
        ];

        for (input, expected) in cases {
            assert_eq!(classify(input), Err(expected), "Eingabe: {input:?}");
        }
    }

    #[test]
    fn rejects_tabs_in_strings_and_ids() {
        let cases = [
            (
                "name = \"North\twind\"",
                LineError::Other("invalid string: tab in quoted string".into()),
            ),
            (
                "manufacturer = \"FERROS\tDemo\"",
                LineError::Other("invalid string: tab in quoted string".into()),
            ),
            (
                "BEGIN DEVICE \"dr\t001\"",
                LineError::InvalidBegin("invalid record ID: tab in quoted string".into()),
            ),
        ];

        for (input, expected) in cases {
            assert_eq!(classify(input), Err(expected), "Eingabe: {input:?}");
        }
    }

    #[test]
    fn accepts_tabs_outside_strings() {
        let input = "\tname\t=\t\"Northwind\"\t";

        assert_eq!(
            classify(input),
            Ok(Line::Field {
                name: "name".into(),
                value: Value::Str("Northwind".into()),
            })
        );
    }

    #[test]
    fn rejects_bare_carriage_returns() {
        let cases = [
            (
                "name = \"North\rwind\"",
                LineError::Other("bare CR is not allowed".into()),
            ),
            (
                "BEGIN DEVICE \"dr\r001\"",
                LineError::InvalidBegin("bare CR is not allowed".into()),
            ),
            (
                "; Kommentar\rmit Fehler",
                LineError::Other("bare CR is not allowed".into()),
            ),
            (
                "COMMON\r",
                LineError::Other("bare CR is not allowed".into()),
            ),
            ("\r", LineError::Other("bare CR is not allowed".into())),
        ];

        for (input, expected) in cases {
            assert_eq!(classify(input), Err(expected), "Eingabe: {input:?}");
        }
    }
}
