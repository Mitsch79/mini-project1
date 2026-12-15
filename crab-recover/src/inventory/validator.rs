use std::collections::HashMap;

use crate::crab::syntax::{Field, Record, Section, Value};
use crate::inventory::device::{
    Common, DeviceEntry, DeviceStatus, DeviceType, DriveType, Drone, Rover, SourceLocation,
};
use crate::inventory::validation_error::{Failure, ValidationError};
use crate::runtime_error::RuntimeError;

pub fn validate_records(records: &[Record]) -> Vec<Result<DeviceEntry, RuntimeError>> {
    records.iter().map(validate).collect()
}

pub fn validate(record: &Record) -> Result<DeviceEntry, RuntimeError> {
    check(record).map_err(|(line, message)| {
        ValidationError {
            path: record.path.clone(),
            line,
            device_id: record.id.clone(),
            message,
        }
        .into()
    })
}

fn check(record: &Record) -> Result<DeviceEntry, Failure> {
    if record.kind != "DEVICE" {
        return Err((
            record.line,
            format!("record type {} is not DEVICE", record.kind),
        ));
    }
    if record.id.trim().is_empty() {
        return Err((record.line, "device ID is blank".into()));
    }
    let [common, kind] = record.sections.as_slice() else {
        return Err((
            record.line,
            "expected COMMON followed by exactly one DRONE or ROVER section".into(),
        ));
    };
    if common.name != "COMMON" {
        return Err((
            common.line,
            format!("expected COMMON, found {}", common.name),
        ));
    }

    let c = SectionChecker::new(common, &["name", "manufacturer", "serial_number", "status"])?;
    let status = match c
        .text("status", &["available", "maintenance", "retired"])?
        .as_str()
    {
        "available" => DeviceStatus::Available,
        "maintenance" => DeviceStatus::Maintenance,
        _ => DeviceStatus::Retired,
    };

    let device = match kind.name.as_str() {
        "DRONE" => {
            let d = SectionChecker::new(kind, &["model", "battery_capacity_mah", "flight_hours"])?;
            DeviceType::Drone(Drone {
                model: Some(d.text("model", &[])?),
                battery_capacity_mah: Some(d.capacity("battery_capacity_mah")?),
                flight_hours: Some(d.measurement("flight_hours")?),
            })
        }
        "ROVER" => {
            let r = SectionChecker::new(kind, &["drive_type", "mileage_km", "operating_hours"])?;
            DeviceType::Rover(Rover {
                drive_type: DriveType::from(r.text("drive_type", &["wheels", "tracks"])?.as_str()),
                mileage_km: Some(r.measurement("mileage_km")?),
                operating_hours: Some(r.measurement("operating_hours")?),
            })
        }
        other => return Err((kind.line, format!("expected DRONE or ROVER, found {other}"))),
    };

    Ok(DeviceEntry {
        id: record.id.clone(),
        common: Common {
            name: Some(c.text("name", &[])?),
            manufacturer: Some(c.text("manufacturer", &[])?),
            serial_number: Some(c.text("serial_number", &[])?),
            status,
        },
        device,
        source: SourceLocation {
            path: record.path.clone(),
            line: record.line,
        },
    })
}

struct SectionChecker<'a> {
    section: &'a Section,
    map: HashMap<&'a str, &'a Field>,
}

impl<'a> SectionChecker<'a> {
    fn new(section: &'a Section, allowed: &[&str]) -> Result<Self, Failure> {
        let mut map = HashMap::new();
        for field in &section.fields {
            if !allowed.contains(&field.name.as_str()) {
                return Err((
                    field.line,
                    format!("field {} is not allowed in {}", field.name, section.name),
                ));
            }
            if map.insert(field.name.as_str(), field).is_some() {
                return Err((field.line, format!("field {} is repeated", field.name)));
            }
        }
        Ok(SectionChecker { section, map })
    }

    fn get(&self, name: &str) -> Result<&'a Field, Failure> {
        self.map.get(name).copied().ok_or_else(|| {
            (
                self.section.line,
                format!("field {name} is missing from {}", self.section.name),
            )
        })
    }

    fn text(&self, name: &str, choices: &[&str]) -> Result<String, Failure> {
        let field = self.get(name)?;
        match &field.value {
            Value::Str(s) if s.trim().is_empty() => Err((field.line, format!("{name} is blank"))),
            Value::Str(s) if !choices.is_empty() && !choices.contains(&s.as_str()) => Err((
                field.line,
                format!("{name} is {s:?}, expected one of {choices:?}"),
            )),
            Value::Str(s) => Ok(s.clone()),
            _ => Err((field.line, format!("{name} must be a quoted string"))),
        }
    }

    fn capacity(&self, name: &str) -> Result<u32, Failure> {
        let field = self.get(name)?;
        match &field.value {
            Value::Int(raw) => match raw.parse::<u32>() {
                Ok(v) if v >= 1 => Ok(v),
                _ => Err((
                    field.line,
                    format!("{name} is {raw}, expected 1 to {}", u32::MAX),
                )),
            },
            _ => Err((field.line, format!("{name} must be an integer"))),
        }
    }

    fn measurement(&self, name: &str) -> Result<f64, Failure> {
        let field = self.get(name)?;
        match &field.value {
            Value::Int(raw) | Value::Decimal(raw) => match raw.parse::<f64>() {
                Ok(v) if v.is_finite() && v >= 0.0 => Ok(if v == 0.0 { 0.0 } else { v }),
                _ => Err((
                    field.line,
                    format!("{name} is {raw}, expected a finite number >= 0"),
                )),
            },
            _ => Err((field.line, format!("{name} must be a number"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Value {
        Value::Str(v.into())
    }

    fn int(v: &str) -> Value {
        Value::Int(v.into())
    }

    fn dec(v: &str) -> Value {
        Value::Decimal(v.into())
    }

    fn section(name: &str, line: usize, fields: Vec<(&str, Value)>) -> Section {
        Section {
            name: name.into(),
            line,
            fields: fields
                .into_iter()
                .enumerate()
                .map(|(i, (n, v))| Field {
                    name: n.into(),
                    value: v,
                    line: line + 1 + i,
                })
                .collect(),
        }
    }

    fn common() -> Section {
        section(
            "COMMON",
            2,
            vec![
                ("name", s(" Northwind ")),
                ("manufacturer", s("FERROS Demo")),
                ("serial_number", s("D-1001")),
                ("status", s("available")),
            ],
        )
    }

    fn drone_with(battery: Value, hours: Value) -> Section {
        section(
            "DRONE",
            7,
            vec![
                ("model", s("Surveyor")),
                ("battery_capacity_mah", battery),
                ("flight_hours", hours),
            ],
        )
    }

    fn drone() -> Section {
        drone_with(int("6000"), dec("42.5"))
    }

    fn rover() -> Section {
        section(
            "ROVER",
            7,
            vec![
                ("drive_type", s("tracks")),
                ("mileage_km", int("128")),
                ("operating_hours", int("64")),
            ],
        )
    }

    fn record(sections: Vec<Section>) -> Record {
        Record {
            kind: "DEVICE".into(),
            id: "dr-001".into(),
            path: "export/a.crab".into(),
            line: 1,
            sections,
        }
    }

    fn rejected(record: Record) -> String {
        let error = validate(&record).expect_err("record should be rejected");
        std::assert_matches!(
            &error,
            RuntimeError::Validation(ValidationError { path, device_id, .. })
                if path == &record.path && device_id == &record.id
        );
        error.to_string()
    }

    #[test]
    fn builds_drone_entry() {
        let entry = validate(&record(vec![common(), drone()])).ok().unwrap();
        assert_eq!(
            entry.to_string(),
            "dr-001\tDrone\t Northwind \tFERROS Demo\tD-1001\tavailable\tSurveyor\t6000\t42.5\t\t\t"
        );
    }

    #[test]
    fn builds_rover_entry() {
        let entry = validate(&record(vec![common(), rover()])).ok().unwrap();
        assert_eq!(
            entry.to_string(),
            "dr-001\tRover\t Northwind \tFERROS Demo\tD-1001\tavailable\t\t\t\ttracks\t128\t64"
        );
    }

    #[test]
    fn rejects_bad_record_or_layout() {
        let mut r = record(vec![common(), drone()]);
        r.kind = "ENTRY".into();
        assert!(rejected(r).contains("not DEVICE"));

        let mut r = record(vec![common(), drone()]);
        r.id = "  ".into();
        assert!(rejected(r).contains("ID is blank"));

        assert!(rejected(record(vec![common()])).contains("exactly one"));
        assert!(rejected(record(vec![common(), drone(), rover()])).contains("exactly one"));
        assert!(rejected(record(vec![drone(), common()])).contains("expected COMMON"));
        assert!(rejected(record(vec![common(), section("EXTRA", 7, vec![])])).contains("EXTRA"));
    }

    #[test]
    fn rejects_unknown_repeated_and_missing_fields() {
        let mut c = common();
        c.fields.push(Field {
            name: "model".into(),
            value: s("X"),
            line: 6,
        });
        assert_eq!(
            rejected(record(vec![c, drone()])),
            "export/a.crab:6: rejected device \"dr-001\": field model is not allowed in COMMON"
        );

        let mut c = common();
        c.fields.push(Field {
            name: "name".into(),
            value: s("Other"),
            line: 6,
        });
        assert!(rejected(record(vec![c, drone()])).contains("name is repeated"));

        let mut c = common();
        c.fields.retain(|f| f.name != "status");
        assert!(rejected(record(vec![c, drone()])).contains("status is missing"));
    }

    #[test]
    fn checks_strings_and_choices() {
        let mut c = common();
        c.fields[0].value = s("   ");
        assert!(rejected(record(vec![c, drone()])).contains("name is blank"));

        let mut c = common();
        c.fields[3].value = s("Available");
        assert!(rejected(record(vec![c, drone()])).contains("status is \"Available\""));

        let mut c = common();
        c.fields[1].value = int("42");
        assert!(rejected(record(vec![c, drone()])).contains("must be a quoted string"));
    }

    #[test]
    fn checks_numbers() {
        let bad = |battery: Value, hours: Value| {
            rejected(record(vec![common(), drone_with(battery, hours)]))
        };
        assert!(bad(dec("6000.0"), dec("1")).contains("must be an integer"));
        assert!(bad(int("0"), dec("1")).contains("expected 1 to"));
        assert!(bad(int("4294967296"), dec("1")).contains("expected 1 to"));
        assert!(bad(int("1"), int("-1")).contains(">= 0"));
        assert!(bad(int("1"), int(&"9".repeat(400))).contains(">= 0"));
        assert!(bad(int("1"), s("42")).contains("must be a number"));

        let max = record(vec![common(), drone_with(int("4294967295"), int("-0"))]);
        let entry = validate(&max).ok().unwrap();
        assert!(entry.to_string().ends_with("\t4294967295\t0\t\t\t"));
    }
}
