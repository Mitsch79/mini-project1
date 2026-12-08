use crab::parser::Parser;
use crab::reader::{collect_crab_files, parse_arguments, ParseArgumentError};

mod crab {
    pub mod parser;
    pub mod reader;
    pub mod syntax;
}

mod inventory {
    pub mod device;
    pub mod validator;
}

fn main() {
    // test commandline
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

    //find and read .crab files
    let result = collect_crab_files(&path);

    //output
    println!("Found {} .crab files", result.files.len());

    for file in &result.files {
        println!("File: {}", file.path.display());

        //output file content
        for line in &file.lines {
            println!("{}", line);
        }
    }

    for error in &result.errors {
        eprintln!("Error: {}", error);
    }
    Parser::good_case();
}
