use std::{fmt, path::PathBuf};

#[derive(Debug, PartialEq)]
pub enum DeviceStatus {
    Available,
    Maintenance,
    Retired,
}

impl fmt::Display for DeviceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceStatus::Available => write!(f, "available"),
            DeviceStatus::Maintenance => write!(f, "maintenance"),
            DeviceStatus::Retired => write!(f, "retired"),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Common {
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub serial_number: Option<String>,
    pub status: DeviceStatus,
}

impl fmt::Display for Common {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}\t{}\t{}\t{}",
            self.name.as_deref().unwrap_or(""),
            self.manufacturer.as_deref().unwrap_or(""),
            self.serial_number.as_deref().unwrap_or(""),
            self.status,
        )
    }
}

#[derive(Debug, PartialEq)]
pub struct Drone {
    pub model: Option<String>,
    pub battery_capacity_mah: Option<u32>,
    pub flight_hours: Option<f64>,
}

impl fmt::Display for Drone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // println!("Drone");
        write!(
            f,
            "{}\t{}\t{}",
            self.model.as_deref().unwrap_or(""),
            self.battery_capacity_mah
                .map(|v| v.to_string())
                .unwrap_or("".to_owned()),
            self.flight_hours
                .map(|v| v.to_string())
                .unwrap_or("".to_owned()),
        )
    }
}

#[derive(Debug, PartialEq)]
pub enum DriveType {
    Wheels,
    Tracks,
    None,
}

impl fmt::Display for DriveType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DriveType::Wheels => write!(f, "wheels"),
            DriveType::Tracks => write!(f, "tracks"),
            DriveType::None => write!(f, ""),
        }
    }
}

impl From<&str> for DriveType {
    fn from(s: &str) -> Self {
        match s {
            "wheels" => Self::Wheels,
            "tracks" => Self::Tracks,
            _ => Self::None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Rover {
    pub drive_type: DriveType,
    pub mileage_km: Option<f64>,
    pub operating_hours: Option<f64>,
}

impl fmt::Display for Rover {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // println!("Rover");
        write!(
            f,
            "{}\t{}\t{}",
            self.drive_type,
            self.mileage_km
                .map(|v| v.to_string())
                .unwrap_or("".to_owned()),
            self.operating_hours
                .map(|v| v.to_string())
                .unwrap_or("".to_owned())
        )
    }
}

#[derive(Debug, PartialEq)]
pub enum DeviceType {
    Rover(Rover),
    Drone(Drone),
}

impl fmt::Display for DeviceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceType::Rover(_) => write!(f, "Rover"),
            DeviceType::Drone(_) => write!(f, "Drone"),
        }
    }
}

#[derive(Debug)]
pub struct SourceLocation {
    pub path: PathBuf,
    pub line: usize,
}

#[derive(Debug)]
pub struct DeviceEntry {
    // Die id kann nicht None sein, dann wird das Gerät vom Validator bereits verworfen
    pub id: String,
    pub common: Common,
    pub device: DeviceType,
    pub source: SourceLocation,
}

impl DeviceEntry {
    pub fn print_header() {
        println!(
            "id\ttype\tname\tmanufacturer\tserial_number\tstatus\tmodel\tbattery_capacity_mah\tflight_hours\tdrive_type\tmileage_km\toperating_hours"
        )
    }
}

impl fmt::Display for DeviceEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let device = format!("{}\t{}\t{}", self.id, self.device, self.common);
        // println!("device {}", device);
        match &self.device {
            DeviceType::Drone(drone) => {
                write!(f, "{}\t{}\t\t\t", device, drone)
            }
            DeviceType::Rover(rover) => {
                write!(f, "{}\t\t\t\t{}", device, rover)
            }
        }
    }
}

impl PartialEq for DeviceEntry {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.common == other.common && self.device == other.device
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rover_output() {
        let x = DeviceEntry {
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
                path: PathBuf::from("/test/file.crab"),
                line: 1,
            },
        };
        assert_eq!(
            x.to_string(),
            "1\tRover\ttest\ttest\t123\tretired\t\t\t\ttracks\t12.3\t12.3"
        );
    }

    #[test]
    fn drone_output() {
        let x = DeviceEntry {
            id: String::from("1"),
            common: Common {
                name: Some("test".into()),
                manufacturer: Some("test".into()),
                serial_number: Some("123".into()),
                status: DeviceStatus::Retired,
            },
            device: DeviceType::Drone(Drone {
                model: Some("test".into()),
                battery_capacity_mah: Some(123),
                flight_hours: Some(12.3),
            }),
            source: SourceLocation {
                path: PathBuf::from("/test/file.crab"),
                line: 1,
            },
        };
        assert_eq!(
            x.to_string(),
            "1\tDrone\ttest\ttest\t123\tretired\ttest\t123\t12.3\t\t\t"
        );
    }
}
