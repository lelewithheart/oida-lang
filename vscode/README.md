# OIDA für VS Code

Damit schreibt und startet man [OIDA](https://github.com/lelewithheart)-Programme in VS Code.

## Was die Erweiterung kann

- **Einfärben** von `.oida`-Dateien: Wörter der Sprache, Typen (auch eigene Strukturen und Klassen), Funktionen und Methoden, Variablen, Felder, Zahlen, Texte, Kommentare.
- **Fehler beim Tippen**: rot unterstrichen, mit der Meldung vom Compiler (`Heast, wo is des OIDA?`).
- **Debugger mit F5**: übersetzt das Programm (`oida --debug`) und startet es unter dem Debugger `lldb`. Es hält an den Haltepunkten (links neben die Zeilennummer klicken oder F9), geht Zeile für Zeile weiter (F10, F11, Umschalt+F11) und zeigt die Variablen so, wie `SCHREIB` sie ausgibt; Listen, Verzeichnisse, Strukturen und Objekte lassen sich aufklappen. Hört das Programm wegen eines Fehlers auf (durch null, neben die Liste gegriffen), bleibt es an der Zeile stehen. Das Programm schreibt und liest dabei unten im Terminal.
- **Starten mit Strg+F5** (oder dem Pfeil rechts oben): übersetzt das Programm und lässt es unten im Terminal laufen, ohne Debugger.
- **Übersetzen mit Strg+Umschalt+B**: legt die `.exe` neben die `.oida`-Datei.
- **Tests mit Strg+Umschalt+T**: lässt die `TESTFOI`-Blöcke der Datei laufen (`oida test`) und zeigt unten, welche passen.
- **Vorschläge** für die Wörter der Sprache und **Schnipsel** (`wenn`, `wennsunst`, `solong`, `fia`, `fiajede`, `struktur`, `funktiaun`, `sogau`, `schreib`).
- **Vorschläge für das eigene Programm:** Funktionen (mit ihren Parametern zum Überschreiben und dem Kommentar, der über ihnen steht), Klassen, Strukturen, Aufzählungen, Variablen und feste Werte, auch aus Dateien und Teilen der Bibliothek, die mit `BRAUCH` dazugeholt sind. Hinter einem Punkt kommen genau die Felder und Methoden von dem, was davor steht, samt den geerbten (`hund.ort.` zeigt die Felder des Punkts, `MEI.` die der eigenen Klasse), hinter dem Namen einer Aufzählung ihre Werte (`Ampl.` zeigt `ROT`, `GRÜN`). Variablen kommen nur dort, wo sie gelten: die einer Funktion nur in ihr, die des Hauptprogramms nicht in Funktionen. Das geht auch, während die Zeile noch unfertig ist.
- **Groß oder klein:** Der Compiler nimmt `WENN` genauso wie `wenn`. Vorschläge und Schnipsel richten sich danach, wie man tippt: Wer klein tippt, bekommt `wenn ... daun`. Mit der Einstellung `oida.schreibweise` (`wie getippt`, `GROSS`, `klein`) lässt es sich festlegen.
- **Einrücken** nach `DAUN`, `TUA`, `SUNST` und `FUNKTIAUN`, zurück bei `PASST SCHO`.
- Eingebaute Funktionen wie `LÄNGN(...)` werden als Funktionen eingefärbt, aber nur mit Klammer.
- Kommentare mit Strg+# ein- und ausschalten.
- **Springen mit F12** (oder Strg+Klick) dorthin, wo eine Funktion, ein Typ, ein Feld oder eine Variable angelegt ist, auch in andere Dateien und in den Quelltext der Bibliothek. **Umschalt+F12** zeigt alle Stellen, an denen der Name vorkommt.
- **Umbenennen mit F2**: an allen Stellen, die dasselbe meinen, auch in den anderen `.oida`-Dateien des geöffneten Ordners. Ein Name, den es schon gibt, ein Wort der Sprache und alles aus der Bibliothek werden abgelehnt.
- **Mit der Maus über einem Namen** steht, was er ist: der Kopf einer Funktion samt Kommentar, der Typ einer Variable, die Felder einer Struktur.

Alles richtet sich nach dem Wörterbuch: Die Erweiterung fragt bei jedem Schritt den Compiler.
Wer in `woerterbuch.txt` ein Wort ändert und speichert, sieht es sofort im Editor.

## Befehle (Strg+Umschalt+P)

| Befehl                                   | Taste              |
|------------------------------------------|--------------------|
| OIDA: Programm mit dem Debugger starten  | F5                 |
| OIDA: Programm starten                   | Strg+F5            |
| OIDA: Programm übersetzen (.exe erzeugen)| Strg+Umschalt+B    |
| OIDA: Tests laufen lassen (TESTFOI)      | Strg+Umschalt+T    |
| OIDA: Wörterbuch öffnen                  |                    |
| OIDA: Compiler (oida.exe) aussuchen      |                    |

## Einstellungen

| Einstellung        | Bedeutung                                                               |
|--------------------|-------------------------------------------------------------------------|
| `oida.compiler`    | Pfad zur `oida.exe`. Leer: die Erweiterung sucht selbst (siehe unten).   |
| `oida.woerterbuch` | Pfad zu einem eigenen Wörterbuch. Leer: das vom Compiler.               |

Die `oida.exe` wird in dieser Reihenfolge gesucht: Einstellung `oida.compiler`, im geöffneten Ordner
unter `target\release` und `target\debug`, dort, wo sie beim Bauen der Erweiterung lag, im `PATH`.

## Der Debugger

Der Debugger ist `lldb` aus LLVM; VS Code redet mit ihm über das Programm `lldb-dap`. Wo es liegt,
fragt die Erweiterung den Compiler (`oida --debugger`): neben `clang` (bei llvm-mingw ist es
dabei), sonst im `PATH`; die Umgebungsvariable `OIDA_LLDB_DAP` geht vor. Findet sich keines,
startet F5 das Programm ohne Debugger und sagt das einmal dazu.

Bei F5 wird die Datei mit `oida --debug` in den Temp-Ordner übersetzt (neben die `.oida`-Datei
kommt nichts) und unter dem Debugger gestartet. Die Datei `oida_lldb.py` aus der Erweiterung
sagt ihm, wie Texte, Listen, Verzeichnisse und Objekte von OIDA aussehen.

Wer dem Programm etwas mitgeben oder es in einem anderen Ordner laufen lassen will, legt eine
`.vscode/launch.json` an (im Bereich "Ausführen und Debuggen": "launch.json-Datei erstellen"):

```json
{
  "version": "0.2.0",
  "configurations": [
    {
      "type": "oida",
      "request": "launch",
      "name": "OIDA: de Datei, de grod offn is",
      "program": "${file}",
      "args": ["ans", "zwa"],
      "cwd": "${workspaceFolder}"
    }
  ]
}
```

| Angabe    | Bedeutung                                                                                  |
|-----------|--------------------------------------------------------------------------------------------|
| `program` | die `.oida`-Datei (`${file}`: die gerade offene)                                           |
| `args`    | was dem Programm mitgegeben wird (im Programm: `argumente()` aus `BRAUCH programm`)        |
| `cwd`     | der Ordner, in dem es läuft; ohne Angabe der Ordner der Datei                              |
| `env`     | Umgebungsvariablen für das Programm                                                        |
| `console` | `integratedTerminal` (ohne Angabe), `internalConsole` (kann nichts lesen), `externalTerminal` |

Was der Debugger kann und was noch nicht, steht in der README des Projekts unter
"Fehler suchen mit dem Debugger". Ausprobiert ist er nur unter Windows.

## Bauen und installieren

Im Ordner `vscode` des OIDA-Projekts `installieren.bat` doppelklicken. Das baut den Compiler,
packt die Erweiterung als `oida-vscode.vsix` und installiert sie in VS Code.

Von Hand:

```
powershell -ExecutionPolicy Bypass -File vscode\bauen.ps1 -Installieren
```

Die Dateien `language-configuration.json`, `syntaxes\oida.tmLanguage.json` und `snippets\oida.json`
werden dabei aus `woerterbuch.txt` erzeugt (`oida --editor-dateien vscode`); nicht von Hand ändern.

## Testen

```
powershell -ExecutionPolicy Bypass -File vscode\testen.ps1
```

Es geht kurz ein eigenes VS-Code-Fenster auf, in dem die Prüfungen aus `test\lauf.js` laufen
(Fehler, Farben, Vorschläge, Springen, Umbenennen, Starten, Debugger). Mit `-Vsix` wird die fertig gepackte Erweiterung getestet.
