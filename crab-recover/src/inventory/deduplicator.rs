/// Dedupliziert eine Menge von übergebenen Crab-Items/Devices per Hash und Hashmap
/// liefert die deduplizierte Menge zurück
///
/// Fehlerfälle:
///
/// Schnittstellendefinition:
///
use crate::inventory::device::*;
use crate::inventory::duplication_error::{DuplicationError, DuplicationKind};

use std::collections::HashMap;

/// Fasst validierte Geräte mit derselben ID zusammen.
///
/// Der erste Vektor enthält pro ID genau ein Gerät, sofern alle Einträge
/// dieser ID in sämtlichen Feldern übereinstimmen. Eine Abweichung in mind. einem Feld einer Variante
/// schließt die gesamte ID aus. Die Reihenfolge der Geräte ist nicht festgelegt.
///
/// Der zweite Vektor enthält für jeden verworfenen Eintrag eine Meldung.
/// `Identical` kennzeichnet eine überzählige Kopie und gilt in `run()` als Hinweis.
/// `FieldMismatch` meldet einen Konflikt, `NoId` eine fehlende Geräte-ID.
pub fn deduplicate(devices: Vec<DeviceEntry>) -> (Vec<DeviceEntry>, Vec<DuplicationError>) {
    let mut device_map: HashMap<String, Vec<DeviceEntry>> = HashMap::new();
    let mut result_error: Vec<DuplicationError> = vec![];
    let mut result_device: Vec<DeviceEntry> = vec![];

    // Zuerst alle Einträge je ID sammeln.
    for device in devices {
        device_map
            .entry(device.id.clone())
            .or_default()
            .push(device);
    }

    // Jede Gruppe auf widersprüchliche Einträge prüfen. windows(2) erzeugt überlappende Fenster
    // wodurch deduktiv geschlossen werden kann, dass es keine Konflikte gibt, wenn die any()-Prüfung false ergab.
    // Da identische Geräte keine Fehler darstellen, wird hier auch keiner mehr generiert.
    for (device_id, mut group) in device_map {
        let conflict = group.windows(2).any(|pair| pair[0] != pair[1]);

        if conflict {
            result_error.push(DuplicationError {
                kind: DuplicationKind::FieldMismatch,
                device_id,
                sources: group.into_iter().map(|device| device.source).collect(),
            });
        } else if let Some(device) = group.pop() {
            result_device.push(device);
        }
    }

    (result_device, result_error)
}

#[cfg(test)]
mod tests {
    use std::{
        assert_matches,
        path::{Path, PathBuf},
    };

    use super::*;

    fn entries(count: usize) -> Vec<DeviceEntry> {
        let mut test: Vec<DeviceEntry> = vec![];
        for i in 0..count {
            test.push(DeviceEntry {
                id: String::from("1"),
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
                source: SourceLocation {
                    path: PathBuf::from(format!("/test/file{i}.crab")),
                    line: 10 + i,
                },
            });
        }
        test
    }

    #[test]
    fn two_different_ids() {
        let mut devices = entries(2);
        devices[0].id = String::from("2");
        let (devices, result) = deduplicate(devices);
        assert_eq!(devices.len(), 2);
        assert_eq!(result.len(), 0)
    }

    #[test]
    fn two_matching_devices() {
        let devices = entries(2);

        let (devices, result) = deduplicate(devices);
        assert_eq!(devices.len(), 1);
        assert_eq!(result.len(), 0);
    }

    #[test]
    fn two_different_devices() {
        let mut devices = entries(2);
        devices[1].common.name = Some("new".to_owned());

        let (devices, errors) = deduplicate(devices);
        assert!(devices.is_empty());
        assert_eq!(errors.len(), 1);
        for duplicate in errors {
            assert_matches!(duplicate.kind, DuplicationKind::FieldMismatch);
            assert_eq!(duplicate.device_id, "1");

            // Alle Fundstellen unabhängig von ihrer Reihenfolge prüfen.
            let mut locations: Vec<_> = duplicate
                .sources
                .iter()
                .map(|s| (s.path.as_path(), s.line))
                .collect();

            locations.sort_unstable();

            assert_eq!(
                locations,
                [
                    (Path::new("/test/file0.crab"), 10),
                    (Path::new("/test/file1.crab"), 11),
                ]
            );

            let error = crate::runtime_error::RuntimeError::from(duplicate);
            assert_eq!(error.exit_code(), 1);
            let source = std::error::Error::source(&error).unwrap();
            assert!(source.is::<DuplicationError>());
        }
    }

    #[test]
    fn three_different_devices() {
        let mut devices = entries(3);
        devices[1].common.name = Some("new".to_owned());
        devices[2].common.name = Some("old".to_owned());

        let (devices, errors) = deduplicate(devices);
        assert!(devices.is_empty());
        assert_eq!(errors.len(), 1);
        assert_matches!(
            errors.as_slice(),
            [error] if error.sources.len() == 3
        );
    }
}
