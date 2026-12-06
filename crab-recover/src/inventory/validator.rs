use std::collections::HashMap;

use crate::inventory::device::{Common, DeviceEntry, DeviceStatus, DeviceType, DriveType, Drone, Rover};
use crate::crab::syntax::{Field, Record, Section, Value};

type Failure = (usize, String);

pub fn validate(record: &Record) -> Result<DeviceEntry, String> {
    check(record).map_err(|(line, msg)| {
        format!(
            "{}:{}: rejected device {:?}: {}",
            record.path.display(),
            line,
            record.id,
            msg
        )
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
        id: Some(record.id.clone()),
        common: Common {
            name: Some(c.text("name", &[])?),
            manufacturer: Some(c.text("manufacturer", &[])?),
            serial_number: Some(c.text("serial_number", &[])?),
            status,
        },
        device,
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
