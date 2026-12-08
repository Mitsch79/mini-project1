/// Dedupliziert eine Menge von übergebenen Crab-Items/Devices per Hash und Hashmap
/// liefert die deduplizierte Menge zurück
///
/// Fehlerfälle:
///
/// Schnittstellendefinition:
///
use crate::crab::device::*;

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum DuplicationKind {
    Identical,
    FieldMismatch,
    NoId,
}

impl fmt::Display for DuplicationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DuplicationKind::Identical => write!(f, "Two identical entries"),
            DuplicationKind::FieldMismatch => write!(f, "Field mismatch between two entries"),
            DuplicationKind::NoId => write!(f, "Device without an ID"),
        }
    }
}

#[derive(Debug)]
struct DuplicationError {
    kind: DuplicationKind,
    device: DeviceEntry,
}

impl fmt::Display for DuplicationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Duplicate detected for id '{}': {}",
            self.device.id.clone().unwrap_or("None".to_owned()),
            self.kind
        )
    }
}

impl Error for DuplicationError {}

pub fn deduplicate(devices: Vec<DeviceEntry>) -> (Vec<DeviceEntry>, Vec<DuplicationError>) {
    let mut device_map: HashMap<String, DeviceEntry> = HashMap::new();
    let mut result: Vec<DuplicationError> = vec![];

    for device in devices.into_iter() {
        if let Some(id) = device.id.clone() {
            if let Some(existing) = device_map.insert(id.clone(), device) {
                if existing == *device_map.get(&id).unwrap() {
                    result.push(DuplicationError {
                        kind: DuplicationKind::Identical,
                        device: existing,
                    });
                } else {
                    result.push(DuplicationError {
                        kind: DuplicationKind::FieldMismatch,
                        device: existing,
                    });
                }
            }
        } else {
            result.push(DuplicationError {
                kind: DuplicationKind::NoId,
                device,
            });
        }
    }

    (
        device_map.into_iter().map(|(_id, device)| device).collect(),
        result,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<DeviceEntry> {
        let test: Vec<DeviceEntry> = vec![
            DeviceEntry {
                id: Some("1".into()),
                common: Common {
                    name: Some("test".into()),
                    manufacturer: Some("test".into()),
                    serial_number: Some("123".into()),
                    status: DeviceStatus::Retired,
                },
                device: DeviceType::Rover(Rover {
                    drive_type: DriveType::Tracks,
                    mileage_km: Some(12.3),
                    operating_hours: Some(12.3),
                }),
            },
            DeviceEntry {
                id: Some("1".into()),
                common: Common {
                    name: Some("test".into()),
                    manufacturer: Some("test".into()),
                    serial_number: Some("123".into()),
                    status: DeviceStatus::Retired,
                },
                device: DeviceType::Rover(Rover {
                    drive_type: DriveType::Tracks,
                    mileage_km: Some(12.3),
                    operating_hours: Some(12.3),
                }),
            },
        ];
        test
    }

    #[test]
    fn two_different_ids() {
        let mut devices = entries();
        devices[0].id = Some("new".to_owned());

        let (devices, result) = deduplicate(devices);
        assert_eq!(result.len(), 0)
    }
}
