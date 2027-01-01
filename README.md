<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Bolle1987/brename" alt="License" /></a>
  <a href="https://github.com/Bolle1987/brename/releases/latest"><img src="https://img.shields.io/github/v/release/Bolle1987/brename" alt="Latest release" /></a>
  <a href="https://github.com/Bolle1987/brename/releases"><img src="https://img.shields.io/github/downloads/Bolle1987/brename/total" alt="Downloads" /></a>
</p>

<p align="center"><img src="docs/images/banner.svg" alt="brename" /></p>

[Deutsche Version ↓](#deutsch)

brename renames many files at once on Windows and shows every new name before anything changes.

<p align="center"><img src="docs/images/screenshot-en.png" alt="Main window of brename with rules and preview" /></p>

<p align="center"><img src="docs/images/screenshot-settings-en.png" alt="Settings of brename" /></p>

## Download

Get the latest version from [Releases](https://github.com/Bolle1987/brename/releases/latest). brename runs on Windows 10 and 11 (x64) with OpenGL 2.0 or later and needs no administrator rights.

| Package | Use |
| --- | --- |
| `brename-<version>-setup.exe` | Installer for the current user, keeps settings in `%LOCALAPPDATA%\brename` |
| `brename-<version>-portable.zip` | Unpack and run, keeps settings next to `brename.exe`. The ZIP contains an empty `portable.dat`. When updating, do not replace an existing one, because it may hold chosen storage locations. |

brename only connects to the internet to check for updates. The automatic check is off by default.

## Features

- Replace, insert, remove, or swap parts of a name
- Add running numbers as digits, Roman numerals, or letters, and pad existing numbers with zeros
- Clean up spaces and underscores, and change upper and lower case
- Insert placeholders such as date, size, folder, or parts of the old name
- Check the preview, which marks duplicate names, existing files, and invalid characters before you start
- Keep existing files safe, because brename never overwrites a file
- Sort by many criteria, so that numbers follow the order you want
- Collect files from several folders by dragging them into the list, or include subfolders and filter by file mask
- Switch between a standard and an extended view, and save your own views as profiles
- Undo all renames as long as brename is open
- Restore names if a swap was interrupted
- Write a log of all renames and back up the settings, both optional
- Check for updates manually or automatically, verify the signature of the version file and open the download page on request
- Open the manual for the current area with F1

## Quick start

1. Choose a folder under "Folders and files" or drag files into the list.
2. Tick a rule, for example "Replace", and fill in its fields.
3. Check the new names in the "Preview" column.
4. Click "Start" to rename the files marked "X".
5. Use "Undo all" if the result is not what you wanted.

Everything else is in the [manual](https://boll.digital/brename/manual/). The packages also contain it as a file for offline use.

## Languages

brename is available in English and German, the languages of its users. It follows the display language of Windows, and you can change the language in the settings.

## Build

Requires Rust (stable, MSVC toolchain) and the Visual C++ Build Tools with a Windows SDK.

```
cargo build --release
```

The program is then at `target\release\brename.exe`.

## Security

GitHub receives your IP address and installed version with each update check. If the signature identifies a key other than the built-in key, brename fetches the public key `signing-key.asc` from `raw.githubusercontent.com`. If that key verifies the signature, brename shows a warning with the fingerprint found on GitHub and offers no update. If automatic checks are on, a different key triggers a notification only for a newer version and at most once every 24 hours. Clicking it opens the warning instead of the download page.

Please report security issues privately as described in [SECURITY.md](SECURITY.md).

## License

GPL-3.0-only, see [LICENSE](LICENSE).

The icons of the interface come from the Fluent UI System Icons ([MIT](res/fluent/LICENSE)).

## Support

If brename is useful to you, you can [say thanks](https://chris-boll.de/donate).

<table><tr></tr><tr><td width="10000"></td></tr></table>

<a name="deutsch"></a>

<p align="center"><img src="docs/images/banner.svg" alt="brename" /></p>

brename benennt unter Windows viele Dateien auf einmal um und zeigt jeden neuen Namen, bevor sich etwas ändert.

<p align="center"><img src="docs/images/screenshot-de.png" alt="Hauptfenster von brename mit Regeln und Vorschau" /></p>

<p align="center"><img src="docs/images/screenshot-settings-de.png" alt="Einstellungen von brename" /></p>

## Download

Die neueste Version gibt es unter [Releases](https://github.com/Bolle1987/brename/releases/latest). brename läuft unter Windows 10 und 11 (x64) mit OpenGL 2.0 oder neuer und braucht keine Administratorrechte.

| Paket | Verwendung |
| --- | --- |
| `brename-<version>-setup.exe` | Installer für den aktuellen Benutzer, speichert Einstellungen in `%LOCALAPPDATA%\brename` |
| `brename-<version>-portable.zip` | Entpacken und starten, speichert Einstellungen neben `brename.exe`. Das ZIP enthält eine leere `portable.dat`. Eine vorhandene beim Aktualisieren nicht ersetzen, weil darin gewählte Speicherorte stehen können. |

brename geht nur für die Suche nach Updates ins Internet. Die automatische Suche ist standardmäßig aus.

## Funktionen

- Teile eines Namens ersetzen, einfügen, entfernen oder tauschen
- Laufende Nummern als Ziffern, römische Zahlen oder Buchstaben einfügen und vorhandene Nummern mit Nullen auffüllen
- Leerzeichen und Unterstriche bereinigen und die Groß- und Kleinschreibung ändern
- Platzhalter wie Datum, Größe, Ordner oder Teile des alten Namens einsetzen
- Die Vorschau prüfen, die doppelte Namen, vorhandene Dateien und ungültige Zeichen vor dem Start markiert
- Vorhandene Dateien behalten, denn brename überschreibt nie eine Datei
- Nach vielen Kriterien sortieren, damit Nummern in der gewünschten Reihenfolge vergeben werden
- Dateien aus mehreren Ordnern in die Liste ziehen oder Unterordner einbeziehen und nach Dateimaske filtern
- Zwischen Standardansicht und erweiterter Ansicht wechseln und eigene Ansichten als Profil speichern
- Alle Umbenennungen rückgängig machen, solange brename geöffnet ist
- Namen wiederherstellen, wenn ein Tausch unterbrochen wurde
- Auf Wunsch alle Umbenennungen protokollieren und die Einstellungen sichern
- Manuell oder automatisch nach Updates suchen, die Signatur der Versionsdatei prüfen und auf Wunsch die Download-Seite öffnen
- Mit F1 das Handbuch zum aktuellen Bereich öffnen

## Schnellstart

1. Unter "Ordner und Dateien" einen Ordner wählen oder Dateien in die Liste ziehen.
2. Eine Regel anhaken, zum Beispiel "Ersetzen", und ihre Felder ausfüllen.
3. Die neuen Namen in der Spalte "Vorschau" prüfen.
4. Auf "Start" klicken, um die mit "X" markierten Dateien umzubenennen.
5. Mit "Alles rückgängig" zurücknehmen, falls das Ergebnis nicht passt.

Alles Weitere steht im [Handbuch](https://boll.digital/brename/manual/). Den Paketen liegt es auch als Datei für die Nutzung ohne Internet bei.

## Sprachen

brename gibt es auf Deutsch und Englisch, den Sprachen seiner Benutzer. Es richtet sich nach der Anzeigesprache von Windows, in den Einstellungen lässt sich die Sprache ändern.

## Bauen

Zum Bauen benötigen Sie Rust (stable, MSVC-Toolchain) und die Visual C++ Build Tools mit einem Windows SDK.

```
cargo build --release
```

Das Programm liegt danach unter `target\release\brename.exe`.

## Sicherheit

Bei jeder Update-Suche sieht GitHub die IP-Adresse und die installierte Version. Nennt die Signatur einen anderen Schlüssel als den im Programm hinterlegten, ruft brename zusätzlich den öffentlichen Schlüssel `signing-key.asc` von `raw.githubusercontent.com` ab. Ist die Signatur mit diesem Schlüssel gültig, zeigt brename eine Warnung mit dem gefundenen Fingerabdruck und bietet kein Update an. Ist die automatische Suche eingeschaltet, meldet sie bei einem anderen Schlüssel nur eine neuere Version und höchstens einmal in 24 Stunden. Ein Klick öffnet die Warnung statt der Download-Seite.

Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](SECURITY.md#sicherheit) beschrieben.

## Lizenz

GPL-3.0-only, siehe [LICENSE](LICENSE).

Die Symbole der Oberfläche stammen aus den Fluent UI System Icons ([MIT](res/fluent/LICENSE)).

## Danke sagen

Wenn Ihnen brename hilft, können Sie [Danke sagen](https://chris-boll.de/danke).
