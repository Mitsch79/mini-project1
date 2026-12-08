use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(String),
    Decimal(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub value: Value,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub name: String,
    pub line: usize,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub kind: String,
    pub id: String,
    pub path: PathBuf,
    pub line: usize,
    pub sections: Vec<Section>,
}
