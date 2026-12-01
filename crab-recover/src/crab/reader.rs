// Liest das übergebene Verzeichnis und traversiert in die Unterverzeichnisse
// sammelt alle .crab-Dateien (laut Anforderungen sollen ausschließlich .crab-Files gelesen werden)
//
// Verarbeitet Datei- und Verzeichnisnamen als OsString oder PathBuf
//
// Wirft Fehler, wenn
//      * Das Verzeichnis nicht gefunden wurde
//      * Auf Dateien oder Verzeichnisse nicht zugegriffen werden konnte
//      * ?? gar keine .crab-Dateien gefunden wurden ??
//
// Schnittstellendefinition:
//
