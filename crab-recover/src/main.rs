use std::collections::HashSet;
use std::env::{self, ArgsOs};
use std::process::ExitCode;

use crab::reader::collect_crab_files;
use inventory::deduplicator::deduplicate;
use inventory::device::DeviceEntry;

use crate::cli::args::read_args;
use crate::crab::parser::parse_files;
use crate::inventory::validator::validate_records;
use runtime_error::RuntimeError;

mod runtime_error;

mod cli {
    pub mod args;
    pub mod cli_error;
}

mod crab {
    pub mod parser;
    pub mod parser_error;
    pub mod reader;
    pub mod syntax;
}

mod inventory {
    pub mod deduplicator;
    pub mod device;
    pub mod duplication_error;
    pub mod validation_error;
    pub mod validator;
}

fn run(args: &mut ArgsOs) -> Result<(), Vec<RuntimeError>> {
    let mut errors: Vec<RuntimeError> = vec![];
    let mut records = vec![];
    let mut devices = vec![];

    // Prüfen der übergebenen CLI-Argumente
    let path = read_args(args).map_err(|error| vec![RuntimeError::from(error)])?;

    // Einlesen der Crabfiles
    let read_result = collect_crab_files(&path);
    errors.extend(read_result.errors.into_iter().map(RuntimeError::from));

    // parsen aller Dateien
    for parsed in parse_files(&read_result.files) {
        records.extend(parsed.records);
        errors.extend(parsed.errors.into_iter().map(RuntimeError::from));
    }

    // validieren aller Einträge
    for validated in validate_records(&records) {
        match validated {
            Ok(device) => devices.push(device),
            Err(err) => errors.push(err.into()),
        }
    }

    let (unique_devices, duplicates) = deduplicate(devices);
    errors.extend(duplicates.into_iter().map(RuntimeError::from));

    DeviceEntry::print_header();
    for device in &unique_devices {
        println!("{}", device);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

// Hier erfolgt die Ausgabe der gesammelten Fehler und die Rückgabe des finalen Exitcodes.
fn handle_errors(errors: &Vec<RuntimeError>) -> ExitCode {
    let exit_codes: HashSet<u8> = errors
        .iter()
        .inspect(|err| eprintln!("{err}"))
        .map(RuntimeError::exit_code)
        .collect();

    let mut exit_codes_iter = exit_codes.iter();

    match (exit_codes_iter.next(), exit_codes_iter.next()) {
        // Erwarteter Standardfall
        (Some(exit_code), None) => ExitCode::from(*exit_code),
        // Wenn das eintritt, dann ist etwas unerwartetes passiert.
        (_, _) => {
            eprintln!(
                "Unexpected combination of errors. Please contact your local Rustafari: {:?}",
                exit_codes
            );
            ExitCode::from(3)
        }
    }
}

fn main() -> ExitCode {
    match run(&mut env::args_os()) {
        Ok(()) => ExitCode::SUCCESS,
        // Das Errorhandling ist hier zentralisiert.
        // Beim Parsen der CLI-Argumente wird direkt retourniert, sodass alle Error-Einträge den gleichen Exitcode haben
        // müssen. Wir sichern das trotzdem ab.
        Err(errors) => handle_errors(&errors),
    }
}
