# crab-recover

**Work in progress.** `crab-recover` recovers drone and rover records from
CRAB exports and writes the inventory as tab-separated values (TSV).

## Project structure

- `src/main.rs` - command-line entry point, TSV output, and error reporting.
- `src/cli/args.rs` - reads the directory argument.
- `src/crab/reader.rs` - recursive file discovery and line-by-line file reading.
- `src/crab/parser.rs` - collects parsed records and errors for each file.
- `src/crab/syntax.rs` - data types for records, sections, fields, and values.
- `src/crab/parser/fsm.rs` - tracks file and record states and handles recovery.
- `src/crab/parser/line.rs` - classifies lines and parses field values.
- `src/inventory/device.rs` - device data types and tab-separated `Display` formatting.
- `src/inventory/validator.rs` - validates records and creates `DeviceEntry` values.
- `src/inventory/deduplicator.rs` - finds identical and conflicting records by device ID.
- `src/runtime_error.rs` - maps errors to exit codes.

## Current implementation

The Reader searches the directory and its subdirectories for regular files
with the exact `.crab` extension and reads each file line by line.

The Parser expects `CRAB 1` on the first nonblank, noncomment line. It rejects
the entire file if the header is missing or invalid. The state machine skips
malformed records and resumes at the next record or `END EXPORT`. If
`END EXPORT` is missing, the Parser reports the error and keeps all complete
records.

The Validator checks that `COMMON` is followed by exactly one `DRONE` or `ROVER`
section. It checks the type and value of each required field and rejects
records with missing, unknown, misplaced, or repeated fields.

The Deduplicator compares valid records with the same device ID across all
files. It keeps one copy of identical records. If any field differs, it
reports the conflict and excludes that ID from the inventory.

## Build and run

Run the following commands from the `crab-recover` directory.

```sh
cargo build
cargo run -- ../examples/
cargo run -- ../export/ > inventory.tsv
```

Pass exactly one directory path. `crab-recover` writes the TSV header and
one row per recovered device to stdout. It reports errors on stderr at the
end of the run.

The example exits with code `0`. The supplied exports contain errors and
conflicting records, so the second run exits with code `1` and still writes
the recovered devices to `inventory.tsv`. Missing or extra arguments result
in exit code `2` and no TSV output.

## Testing

Run the tests from the same directory.

```sh
cargo test
```

Reader tests cover extension filtering, recursive discovery, reading lines,
filesystem errors, empty directories, and invalid UTF-8. Parser tests cover
file headers, quoted strings, numbers, line endings, and recovery from
malformed records and truncated files.

Inventory tests cover validation, duplicates, conflicts, and tab-separated
output for drones and rovers.

To check the example, compare the output of `cargo run -- ../examples/` with
`../examples/expected.tsv`. The two device rows may appear in either order.

## Work in progress

The tests do not yet run the command-line tool to check its TSV output,
error messages, and exit codes together.
