# Security considerations

| Risk | Control |
|---|---|
| Unwanted network traffic | No HTTP client in the application. The content security policy allows only the application's own origin and IPC. No Tauri updater, shell or http plugin. WebView2 background networking is switched off by launch flags; Windows itself may still update the WebView2 component |
| Malicious JSON import | Size limit, schema version check, typed deserialisation, bounds checks. Imported data is only displayed, never executed or used as a path |
| Script injection through hardware names or notes | React escaping, HTML escaping in the HTML report, data values in the PDF engine |
| Leaking identifiers | Redaction is applied to the data before any exporter sees it, on by default |
| Privilege escalation | Runs as the invoking user. "Restart as administrator" uses the standard UAC prompt after an explanation |
| Data loss by benchmarks | Writes only to one newly created file in a chosen folder, checks free space first, deletes the file afterwards. Raw devices are opened for queries only |
| Driver attack surface | PC Inspect contains and installs no kernel driver, see ADR-4. If the user switches it on, it reads the processor temperature through a PawnIO driver they installed, with signed modules and read functions only, see ADR-9 |
| Executables found in PATH | Windows tools are started by absolute system path |
