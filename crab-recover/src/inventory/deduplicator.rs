/// Dedupliziert eine Menge von übergebenen Crab-Items/Devices per Hash und Hashmap
/// liefert die deduplizierte Menge zurück
///
/// Fehlerfälle:
///
/// Schnittstellendefinition:
///
use crate::inventory::device::*;

use std::collections::HashMap;
use std::collections::hash_map::Entry::Vacant;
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
pub struct DuplicationError {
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
    let mut device_map: HashMap<String, Vec<DeviceEntry>> = HashMap::new();
    let mut result_error: Vec<DuplicationError> = vec![];
    let mut result_device: Vec<DeviceEntry> = vec![];

    for device in devices.into_iter() {
        if let Some(id) = device.id.clone() {
            let entry = device_map.entry(id);
            if let Vacant(empty) = entry {
                empty.insert_entry(vec![device]);
            } else {
                entry.and_modify(|vec| vec.push(device));
            }
        } else {
            result_error.push(DuplicationError {
                kind: DuplicationKind::NoId,
                device,
            });
        }
    }
    for mut vec in device_map.into_values() {
        while vec.len() > 1 {
            let dev = vec.pop();
            if let Some(device) = dev {
                if vec[0] == device {
                    result_error.push(DuplicationError {
                        kind: DuplicationKind::Identical,
                        device,
                    });
                } else {
                    result_error.push(DuplicationError {
                        kind: DuplicationKind::FieldMismatch,
                        device,
                    });
                    while !vec.is_empty() {
                        let next = vec.pop();
                        if let Some(device) = next {
                            result_error.push(DuplicationError {
                                kind: DuplicationKind::FieldMismatch,
                                device,
                            });
                        }
                    }
                }
            }
        }
        if let Some(unique) = vec.pop() {
            result_device.push(unique);
        }
    }

    (result_device, result_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(count: u32) -> Vec<DeviceEntry> {
        let mut test: Vec<DeviceEntry> = vec![];
        for _ in 0..count {
            test.push(DeviceEntry {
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
            });
        }
        test
    }

    #[test]
    fn two_different_ids() {
        let mut devices = entries(2);
        devices[0].id = Some("new".to_owned());

        let (devices, result) = deduplicate(devices);
        assert_eq!(devices.len(), 2);
        assert_eq!(result.len(), 0)
    }

    #[test]
    fn two_matching_devices() {
        let devices = entries(2);

        let (devices, result) = deduplicate(devices);
        assert_eq!(devices.len(), 1);
        assert_eq!(result.len(), 1)
    }

    #[test]
    fn two_different_devices() {
        let mut devices = entries(2);
        devices[1].common.name = Some("new".to_owned());

        let (devices, result) = deduplicate(devices);
        assert_eq!(devices.len(), 0);
        assert_eq!(result.len(), 2)
    }

    #[test]
    fn three_different_devices() {
        let mut devices = entries(3);
        devices[1].common.name = Some("new".to_owned());
        devices[2].common.name = Some("old".to_owned());

        let (devices, result) = deduplicate(devices);
        assert_eq!(devices.len(), 0);
        assert_eq!(result.len(), 3)
    }
}
