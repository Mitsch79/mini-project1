use crab::parser::Parser;

mod crab {
    pub mod device;
    pub mod parser;
}

fn main() {
    println!("Hello, world!");
    Parser::good_case();
}
