/// CRAB Parser
/// Parst eine übergebene .crab-Datei und liefert die Menge der
/// syntaktisch korrekten Crab-Items/Devices zurück.
///
/// Schnittstellendefinition:
/// Input: Liste von Dateien
/// Output: Liste von Devices
use std::fs::{self};
use std::io::{Error, ErrorKind};
use std::path::PathBuf;

use crate::inventory::device::*;
mod fsm;

pub struct Parser {
    pub devices: Vec<DeviceEntry>,
    pub errors: Vec<Error>,
}

/// File parsing function
///
/// # Input
/// path: PathBuf
impl Parser {
    pub fn new() -> Self {
        Self {
            devices: vec![],
            errors: vec![],
        }
    }

    pub fn parse_file(&mut self, path: PathBuf) -> Result<(), Error> {
        let buffer = fs::read_to_string(path)?;
        self.parse_buffer(buffer)
    }

    /// parse buffer
    /// split functionality for testability
    pub fn parse_buffer(&mut self, buffer: String) -> Result<(), Error> {
        let mut statemachine = fsm::StateMachine::new();
        for line in buffer.split('\n') {
            // println!("{}", line);
            match statemachine.feed_me(line) {
                Ok(_) => (),
                Err(e) => self.errors.push(e),
            }
        }

        // push tuples into structures
        // dbg!(&statemachine.valid_results);
        self.create_devices(statemachine.valid_results);

        Ok(())
    }

    pub fn create_devices(&mut self, tokens: Vec<Vec<(String, String)>>) {
        // dbg!(&tokens);
        for dev in tokens {
            let mut device = DeviceEntry::new();
            let mut section = String::from("device");
            for tok in dev {
                let (k, v) = tok;
                if k == "section" {
                    section = v.to_owned();
                    match section.as_str() {
                        "ROVER" => {
                            if let DeviceType::None = &device.device {
                                device.device = DeviceType::Rover(Rover {
                                    drive_type: DriveType::None,
                                    mileage_km: None,
                                    operating_hours: None,
                                })
                            } else {
                                self.errors.push(Error::new(
                                    ErrorKind::InvalidInput,
                                    String::from("Found more than one ROVER"),
                                ))
                            }
                        }
                        "DRONE" => {
                            if let DeviceType::None = &device.device {
                                device.device = DeviceType::Drone(Drone {
                                    model: None,
                                    battery_capacity_mah: None,
                                    flight_hours: None,
                                })
                            } else {
                                self.errors.push(Error::new(
                                    ErrorKind::InvalidInput,
                                    String::from("Found more than one DRONE"),
                                ))
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                match section.as_str() {
                    "device" => {
                        if k == "id" {
                            device.id = Some(v.to_owned());
                        }
                    }
                    "COMMON" => match k.as_str() {
                        "name" => device.common.name = Some(v.to_owned()),
                        "manufacturer" => device.common.manufacturer = Some(v.to_owned()),
                        "serial_number" => device.common.serial_number = Some(v.to_owned()),
                        "status" => match v.as_str() {
                            "available" => {
                                device.common.status = crate::inventory::device::DeviceStatus::Available
                            }
                            "maintenance" => {
                                device.common.status =
                                    crate::inventory::device::DeviceStatus::Maintenance
                            }
                            "retired" => {
                                device.common.status = crate::inventory::device::DeviceStatus::Retired
                            }
                            _ => {}
                        },
                        _ => {}
                    },
                    "ROVER" => {
                        if let DeviceType::Rover(rov) = &mut device.device {
                            match k.as_str() {
                                "drive_type" => rov.drive_type = DriveType::from(v.as_str()),
                                "mileage_km" => {
                                    rov.mileage_km = self.get_float(v.as_str());
                                }
                                "operating_hours" => {
                                    rov.operating_hours = self.get_float(v.as_str());
                                }
                                _ => {}
                            }
                        }
                    }
                    "DRONE" => {
                        if let DeviceType::Drone(dro) = &mut device.device {
                            match k.as_str() {
                                "model" => dro.model = Some(v.to_owned()),
                                "battery_capacity_mah" => {
                                    dro.battery_capacity_mah = self.get_int(v.as_str());
                                }
                                "flight_hours" => {
                                    dro.flight_hours = self.get_float(v.as_str());
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            // println!("{}", &device);
            self.devices.push(device);
        }
    }

    fn get_float(&mut self, input: &str) -> Option<f64> {
        let float = input.parse::<f64>();
        match float {
            Ok(float64) => Some(float64),
            Err(_) => {
                self.errors
                    .push(Error::new(ErrorKind::InvalidData, "Error parsing float"));
                None
            }
        }
    }

    fn get_int(&mut self, input: &str) -> Option<u32> {
        let myint = input.parse::<u32>();
        match myint {
            Ok(myint32) => Some(myint32),
            Err(_) => {
                self.errors
                    .push(Error::new(ErrorKind::InvalidData, "Error parsing integer"));
                None
            }
        }
    }

    pub fn good_case() {
        let good = r#"
CRAB 1

BEGIN DEVICE "dr-001"
  COMMON
    name = "Northwind"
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

        let mut p = Parser::new();
        let _ = p.parse_buffer(good.to_string());
        DeviceEntry::print_header();
        for dev in p.devices {
            println!("{}", dev);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_case() {
        let good = r#"
CRAB 1

BEGIN DEVICE "dr-001"
  COMMON
    name = "Northwind"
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

        let mut p = Parser::new();
        p.parse_buffer(good.to_string()).unwrap();
    }
}
