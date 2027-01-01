# Security considerations

| Risk | Control |
|---|---|
| Unwanted network traffic | Only the update module connects, to the releases of this repository on GitHub. It sends the address of the file and the name `PC-Inspect`, nothing about the computer; GitHub sees the IP address, as with every connection. The check can be switched off. The window cannot connect at all: its content security policy allows only the application's own origin and IPC. No Tauri shell or http plugin. WebView2 background networking is switched off by launch flags; Windows itself may still update the WebView2 component |
| Manipulated update | HTTPS with certificate check, fixed repository address, only newer versions, size limit, SHA-256 from the release. Installed only after a click. There is no separate signature, so whoever controls the GitHub repository controls updates |
| Malicious JSON import | Size limit, schema version check, typed deserialisation, bounds checks. Imported data is only displayed, never executed or used as a path |
| Script injection through hardware names or notes | React escaping, HTML escaping in the HTML report, data values in the PDF engine |
| Leaking identifiers | Redaction is applied to the data before any exporter sees it, on by default |
| Privilege escalation | Runs as the invoking user. "Restart as administrator" uses the standard UAC prompt after an explanation |
| Data loss by benchmarks | Writes only to one newly created file in a chosen folder, checks free space first, deletes the file afterwards. Raw devices are opened for queries only |
| Driver attack surface | No kernel driver, see ADR-4 |
| Executables found in PATH | Windows tools are started by absolute system path |
