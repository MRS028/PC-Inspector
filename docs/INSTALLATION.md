# Installation

## Requirements

Windows 11 x64, or Windows 10 x64 version 1809 or newer. No internet connection is needed, except for updates.

## Installer

`PC-Inspect-<version>-x64-setup.exe` installs for the current user and needs no administrator rights. It contains the
WebView2 Runtime for computers that do not have it; installing that part can ask for confirmation.

## Portable package

Unpack `PC-Inspect-<version>-x64-portable.zip`, for example to a USB stick, and start `PC Inspect.exe`. It needs
WebView2, which current Windows already has.

## Updates

The **Update** button at the top becomes active when the computer is online and a newer version has been released. It shows
what is new, downloads about 20 MB, checks the checksum, and starts the new version. Settings and saved inspections
stay. The program can only replace itself in a folder where you may write, so not on a write-protected USB stick.

Versions up to 0.2.0 have no such button. Install the next version over them by hand once.

The automatic check can be switched off under Settings, About.

## Unsigned program

The files are **not digitally signed**. SmartScreen can show "Windows protected your PC", and the publisher is shown as
unknown. This is expected. Download only from the Releases page of this repository, and compare the checksum:

```powershell
Get-FileHash .\PC-Inspect-0.2.0-x64-setup.exe -Algorithm SHA256
```

The result must be the same as in `SHA256SUMS.txt`. If it is not, delete the file.

## Administrator rights

PC Inspect starts without them. Only the health data of SATA drives needs them; the Diagnostics page offers a restart
and explains why.

## Data and removal

Settings, saved inspections and the log are in `%LOCALAPPDATA%\io.github.pcinspect.desktop`. Uninstall the program in
Windows Settings. The uninstaller asks whether this folder should be deleted too.
