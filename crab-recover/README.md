# crab-recover

**Work in progress.** `crab-recover`

## Project structure

- `src/main.rs` - command-line entry point; currently demonstrates the reader parser example.
- `src/crab/reader.rs` - implements argument handling, recursive file discovery, and
  line-by-line file reading.
- `src/crab/parser.rs` - converts file input into a parsed result
- `src/crab/syntax.rs` - structures to represent parsed crab files
- `src/crab/parser/fsm.rs` - tracks file and device parsing states.
- `src/crab/parser/line.rs` - tracks file and device parsing states.
- `src/crab/inventory/device.rs` - device data types and tab-separated `Display`
  formatting.
- `src/crab/inventory/validator.rs` - validates and creates device objects
- `src/crab/inventory/deduplicator.rs` - finds duplicate devices and removes them from the collection
- `src/tsv/writer.rs` - placeholder; a TSV writer is not implemented.

## Current implementation

The Reader expects exactly one directory argument. It checks that the path is a
readable directory, searches it and its subdirectories for files with the exact
`.crab` extension, and reads each file into lines. Filesystem and read errors
are collected and reported.

The Parser uses a state machine to recognize the CRAB header, device boundaries,
sections, and key-value pairs. It maps recognized fields to `DeviceEntry`,
`Drone`, and `Rover` values, and collects parsing and numeric conversion
errors. Required-field validation and recovery from invalid records are not
implemented.

## Build and run

From the `crab-recover` directory:

```sh
cargo build
cargo run -- <directory>
```

Pass exactly one directory path. At present, `main` prints the number of
discovered files, their paths and contents. TODO:

## Testing

Run the existing tests from this directory:

```sh
cargo test
```

Reader tests cover extension filtering, recursive discovery, reading lines,
filesystem errors, empty directories, and invalid UTF-8. The Parser has a basic
smoke test; `device.rs` tests the displayed drone and rover rows.

## Work in progress

Implemented: directory argument handling, recursive `.crab` reading, basic
state-machine parsing, device data types, and display formatting.

Not implemented or integrated: semantic validation, deduplication and conflict
handling, and the TSV writer. `main` does not yet connect the Reader output to
the Parser, Validator, Deduplicator, and Writer as a complete import pipeline.
