use std::fmt;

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

pub struct Common {
    name: String,
    manufacturer: String,
    serial_number: String,
    status: DeviceStatus,
}

pub struct Drone {
    model: String,
    battery_capacity_mah: u32,
    flight_hours: f64,
}

pub enum DriveType {
    Wheels,
    Tracks,
}

impl fmt::Display for DriveType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DriveType::Wheels => write!(f, "wheels"),
            DriveType::Tracks => write!(f, "tracks"),
        }
    }
}

pub struct Rover {
    drive_type: DriveType,
    mileage_km: f64,
    operating_hours: f64,
}

pub enum DeviceType {
    Rover(Rover),
    Drone(Drone),
}

impl fmt::Display for DeviceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceType::Rover(_) => write!(f, "rover"),
            DeviceType::Drone(_) => write!(f, "drone"),
        }
    }
}

pub struct DeviceEntry {
    id: String,
    common: Common,
    device: DeviceType,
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
        let common = format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            self.id,
            self.device,
            self.common.name,
            self.common.manufacturer,
            self.common.serial_number,
            self.common.status,
        );
        match &self.device {
            DeviceType::Drone(drone) => {
                write!(
                    f,
                    "{}\t{}\t{}\t{}\t\t\t",
                    common, drone.model, drone.battery_capacity_mah, drone.flight_hours
                )
            }
            DeviceType::Rover(rover) => {
                write!(
                    f,
                    "{}\t\t\t\t{}\t{}\t{}",
                    common, rover.drive_type, rover.mileage_km, rover.operating_hours
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rover_output() {
        let x = DeviceEntry {
            id: "1".into(),
            common: Common {
                name: "test".into(),
                manufacturer: "test".into(),
                serial_number: "123".into(),
                status: DeviceStatus::Retired,
            },
            device: DeviceType::Rover(Rover {
                drive_type: DriveType::Tracks,
                mileage_km: 12.3,
                operating_hours: 12.3,
            }),
        };
        assert_eq!(
            x.to_string(),
            "1\trover\ttest\ttest\t123\tretired\t\t\t\ttracks\t12.3\t12.3"
        );
    }

    #[test]
    fn drone_output() {
        let x = DeviceEntry {
            id: "1".into(),
            common: Common {
                name: "test".into(),
                manufacturer: "test".into(),
                serial_number: "123".into(),
                status: DeviceStatus::Retired,
            },
            device: DeviceType::Drone(Drone {
                model: "test".into(),
                battery_capacity_mah: 123,
                flight_hours: 12.3,
            }),
        };
        assert_eq!(
            x.to_string(),
            "1\tdrone\ttest\ttest\t123\tretired\ttest\t123\t12.3\t\t\t"
        );
    }
}
