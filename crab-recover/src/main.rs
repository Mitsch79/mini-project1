use crab::parser::parse;
use crab::reader::{ParseArgumentError, collect_crab_files, parse_arguments};
use inventory::deduplicator::deduplicate;
use inventory::device::DeviceEntry;
use inventory::validator::validate;

mod crab {
    pub mod parser;
    pub mod reader;
    pub mod syntax;
}

mod inventory {
    pub mod deduplicator;
    pub mod device;
    pub mod validator;
}

fn main() {
    let path = match parse_arguments() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("Error: {}", error);
            let exit_code = match error {
                ParseArgumentError::FilesystemError(_) => 1,
                _ => 2,
            };
            std::process::exit(exit_code);
        }
    };

    let result = collect_crab_files(&path);

    let mut errors: Vec<String> = result.errors.iter().map(|e| e.to_string()).collect();
    let mut records = vec![];

    for file in &result.files {
        let parsed = parse(file);
        records.extend(parsed.records);
        errors.extend(parsed.errors);
    }

    let mut devices = vec![];
    for record in &records {
        match validate(record) {
            Ok(device) => devices.push(device),
            Err(message) => errors.push(message),
        }
    }

    let (unique_devices, duplicates) = deduplicate(devices);

    DeviceEntry::print_header();
    for device in &unique_devices {
        println!("{}", device);
    }

    for error in &errors {
        eprintln!("An error occured : {}", error);
    }
    for dup in &duplicates {
        eprintln!("{}", dup);
    }

    if !errors.is_empty() && !duplicates.is_empty() {
        std::process::exit(1);
    }
}
