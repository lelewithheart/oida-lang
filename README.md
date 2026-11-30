# OIDA

Eine Programmiersprache im österreichischen Dialekt, die zu echtem Maschinencode übersetzt wird.
Jede Anweisung hört mit `OIDA` auf.

```
# Fakultät, rekursiv gerechnet

FUNKTIAUN fakultaet(n ZOI) GIBT ZRUCK ZOI
    WENN n <= 1 DAUN
        GIB ZRUCK 1 OIDA
    PASST SCHO
    GIB ZRUCK n * fakultaet(n - 1) OIDA
PASST SCHO

SOG AU i = 1 OIDA
SOLONG i <= 10 TUA
    SCHREIB(KETTN(i) + "! =", fakultaet(i)) OIDA
    i = i + 1 OIDA
PASST SCHO
```

```
> oida beispiele\fakultaet.oida
Passt! beispiele\fakultaet.exe is fertig.
> beispiele\fakultaet.exe
1! = 1
2! = 2
...
10! = 3628800
```

Der Compiler heißt `oida`, ist in Rust geschrieben und erzeugt über LLVM ein normales Programm
für Windows oder Linux (rund 340 KB; unter Windows eine `.exe`, die ohne zusätzliche DLLs läuft). OIDA ist die große Schwester von
[OIDA-SQL](https://github.com/lelewithheart/oida-sql).

**Stand: v0.23.** Zahlen, Texte, Strukturen, Listen, Verzeichnisse, Klassen mit Vererbung, Vorlagen
(Generics), Funktionen als Werte, fehlende Werte (`NIX`), Fehler ohne Absturz, Programme aus
mehreren Dateien, eine mitgelieferte Bibliothek, ein eigenes
[Fenster](#ein-fenster-zeichnen-tasten-und-maus) zum Zeichnen mit Tasten und Maus,
[Töne](#töne) und [Dateien](#dateien) sind da, und damit ist ein ganzes Spiel geschrieben,
[RogueWave](#ein-ganzes-spiel-roguewave), rund 7500 Zeilen OIDA. Neu: Ordner, Pfade, große
Dateien Zeile für Zeile, Bytes, und [das Programm selbst](#das-programm-und-seine-umgebung):
Argumente von der Kommandozeile, Umgebungsvariablen, andere Programme starten. Neu: [JSON](#json),
direkt aus einer `STRUKTUR` und zurück, ohne dass man dafür etwas schreiben muss. Und OIDA läuft
jetzt auch unter [Linux](#windows-und-linux), und für beide Systeme gibt es [Installer](#installieren).
Zuletzt dazugekommen: [Texte mit eingesetzten Werten](#texte-mit-eingesetzten-werten)
(`$"Servas {nam}"`), `==` für Strukturen und Listen, und das [Netzwerk](#netzwerk): Seiten holen
über HTTP und HTTPS und eigene Verbindungen über TCP. Und zuletzt: [Aufzählungen](#aufzählungen)
und die Verzweigung nach Fällen, [`JE NOCHDEM`](#nach-fällen-je-nochdem).
Wohin es geht, steht unten im [Fahrplan](#fahrplan).
**Neu beim Programmieren?** Die [Einführung](einfuehrung/README.md) geht in zwölf Lektionen vom
ersten `SCHREIB` bis zu einem kleinen Spiel, mit Aufgaben und Lösungen.
Für VS Code gibt es eine [Erweiterung](#in-vs-code-programmieren).
Für Windows und Linux (64 Bit); seit v0.41 gibt es auch [Fenster und Ton unter Linux](#windows-und-linux).
Seit v0.63 lässt es sich auch für [macOS](#macos-ungeprüft) bauen, ungeprüft und ohne Fenster und Ton.


## Installieren

Am einfachsten kommt OIDA mit einem Installer auf den Rechner. Es gibt drei, zum Herunterladen
bei den [Releases](https://github.com/lelewithheart/oida-lang/releases/latest); dort liegt auch
die Erweiterung für VS Code (`oida-vscode.vsix`). Sie entstehen aus diesem Projekt (siehe
[Installer bauen](#installer-bauen)) und landen beim Bauen in `installer/aus/`.
Wer OIDA lieber selbst baut, liest bei [Was man braucht](#was-man-braucht) weiter.

### Windows

`oida-<version>-windows-x86_64-setup.exe` starten (Doppelklick oder im Terminal). Der Installer

1. legt OIDA nach `%LOCALAPPDATA%\Programs\oida`: nur für dich, ohne Admin-Rechte,
2. trägt diesen Ordner in deinen PATH ein, damit man überall einfach `oida` tippen kann,
3. schaut, ob `clang` aus llvm-mingw da ist. Fehlt es, fragt er und holt es dann von
   [GitHub](https://github.com/mstorsjo/llvm-mingw/releases): rund 190 MB, ausgepackt 720 MB.
   Die geholte Datei wird mit ihrer Prüfsumme (SHA-256) verglichen, bevor etwas ausgepackt wird,
4. baut, wenn VS Code da ist und du ja sagst, die OIDA-Erweiterung ein.

Danach in einem neuen Terminal: `oida --version`.

| Option | |
|---|---|
| `--jo` | nichts fragen, überall "ja" |
| `--ordner <pfad>` | dorthin statt nach `%LOCALAPPDATA%\Programs\oida` |
| `--ohne-pfad`, `--ohne-llvm`, `--ohne-vscode` | diesen Schritt auslassen |
| `--weg` | OIDA wieder entfernen |

Entfernen geht auch in den Einstellungen von Windows unter "Installierte Apps" (Eintrag OIDA).
Weg kommt genau das, was der Installer hingelegt hat; eigene Dateien im Ordner, llvm-mingw und
die VS-Code-Erweiterung bleiben.

Der Installer ist nicht signiert. Kommt er aus dem Internet, warnt Windows beim ersten Start
("Der Computer wurde durch Windows geschützt"); weiter geht es mit "Weitere Informationen" und
"Trotzdem ausführen".

### Linux

Eine Datei, die sich selbst auspackt und auf jeder Distribution geht:

```
sh oida-<version>-linux-x86_64.sh                 # nur für dich, nach ~/.local
sudo sh oida-<version>-linux-x86_64.sh --system   # für alle, nach /usr/local
```

Sie legt den Compiler nach `bin/oida` und Beispiele samt Anleitung nach `share/oida/`, fragt, ob
sie `~/.local/bin` in dein `~/.profile` eintragen soll (wenn es noch nicht im PATH ist), und
schaut nach `clang`. Fehlt es, zeigt sie den Befehl für deine Paketverwaltung und führt ihn auf
Wunsch aus. Dieselben Optionen wie unter Windows gibt es hier auch (`--jo`, `--ordner`,
`--ohne-pfad`, `--ohne-clang`, `--ohne-vscode`, `--weg`).

Unter Ubuntu und Debian geht es auch als Paket, das `clang` gleich mitholt:

```
sudo apt install ./oida_<version>_amd64.deb
```

Entfernen: `sh ~/.local/share/oida/deinstalliern.sh --weg` beziehungsweise `sudo apt remove oida`.

Der Compiler in beiden hängt von keiner Bibliothek des Systems ab und läuft darum auf alten wie
auf neuen Distributionen. Die Programme, die er baut, sind gewöhnliche Linux-Programme und
brauchen die übliche C-Bibliothek (glibc); auf Alpine geht es darum nicht.

### macOS (ungeprüft)

**Achtung: OIDA ist für macOS gebaut worden, ohne dass es je auf einem Mac gelaufen ist.** Bis
jemand es dort ausprobiert hat, gilt es als ungeprüft. Einen Installer gibt es darum noch nicht;
man baut es selbst. Gebraucht werden Rust und clang (aus den Kommandozeilen-Werkzeugen von Xcode):

```
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
git clone https://github.com/lelewithheart/oida-lang
cd oida-lang
sh installer/macos/pruefen.sh
```

Das letzte baut den Compiler (`target/release/oida`), übersetzt damit alle Beispiele,
Testprogramme und die Einführung, vergleicht, was sie ausgeben, und probiert Datenbank, HTTPS
und englische Wörter. Am Ende steht, wie viel gut gegangen ist; der ganze Bericht liegt in
`installer/macos/bericht.txt`. Wer das auf einem Mac laufen lässt: Bitte den Bericht als
[Issue](https://github.com/lelewithheart/oida-lang/issues) schicken, ob es geht oder nicht.

Was auf macOS anders ist (so ist es gebaut, ausprobiert ist es nicht):

- **Fenster und Ton gibt es nicht.** Ein Programm mit `BRAUCH fensta` oder `BRAUCH ton` lässt
  sich übersetzen, sagt beim Aufmachen des Fensters oder beim ersten Ton aber, dass es das hier
  noch nicht gibt, und hört auf. Dafür bräuchte es eigenen Code für Cocoa und Core Audio.
- Programme laufen ab macOS 11 (Apple-Prozessoren) beziehungsweise 10.12 (Intel).
- **HTTPS** braucht OpenSSL 3 (`brew install openssl@3`); gesucht wird auch dort, wo Homebrew
  es hinlegt.
- Die **Datenbank** nimmt das SQLite, das zu macOS gehört.
- Der **Debugger** (`--debug`, F5 in VS Code) braucht `lldb-dap` aus Xcode.


## Was man braucht

### Unter Windows

Zwei Dinge, kein Visual Studio:

1. **Rust** mit der Toolchain `x86_64-pc-windows-gnullvm`
2. **llvm-mingw** (bringt `clang` mit, das aus dem LLVM-Code die `.exe` macht)

Einrichten:

```
winget install Rustlang.Rustup
rustup default stable-x86_64-pc-windows-gnullvm
```

Dann von <https://github.com/mstorsjo/llvm-mingw/releases> die Datei
`llvm-mingw-...-ucrt-x86_64.zip` herunterladen und nach
`%LOCALAPPDATA%\Programs\llvm-mingw` entpacken (so, dass dort der Ordner `bin` liegt).
Dort sucht `oida` von selbst nach `clang`.

Damit auch Rust ohne Visual Studio linken kann, kommt in die Datei `%USERPROFILE%\.cargo\config.toml`
(den Pfad an den eigenen Benutzernamen anpassen):

```toml
[target.x86_64-pc-windows-gnullvm]
linker = "C:/Users/DEINNAME/AppData/Local/Programs/llvm-mingw/bin/x86_64-w64-mingw32-clang.exe"
```

Liegt llvm-mingw woanders, entweder den `bin`-Ordner in den `PATH` geben oder die
Umgebungsvariable `OIDA_CLANG` auf die `clang.exe` setzen.

### Unter Linux

Auch zwei Dinge: **Rust** und **clang** aus der Paketverwaltung.

```
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo apt install clang          # Ubuntu, Debian
```

Unter Fedora heißt es `sudo dnf install clang`, unter Arch `sudo pacman -S clang`. Einen `gcc`
braucht man nicht: In [`.cargo/config.toml`](.cargo/config.toml) steht, dass `clang` auch für Rust
linkt. `oida` sucht `clang` im `PATH` (und nimmt sonst das neueste `clang-<nummer>`); mit
`OIDA_CLANG` gibt man ein bestimmtes an.

Programme mit einem **Fenster** brauchen beim Laufen Cairo und X11, Programme mit **Ton** ALSA,
und wer **MP3-Dateien** abspielt, dazu libmpg123. Auf einem Rechner mit Bildschirm ist das fast
immer schon da; sonst:

```
sudo apt install libcairo2 libx11-6 libasound2 libmpg123-0      # neueres Ubuntu: libasound2t64, libmpg123-0t64
```

Zum Übersetzen braucht man davon nichts (keine `-dev`-Pakete): Das Programm sucht sich die
Bibliotheken erst, wenn es das Fenster aufmacht oder den ersten Ton spielt.

Gebaut und getestet ist das unter Ubuntu 26.04 auf x86_64 (in WSL). Andere Distributionen und
ARM sollten gehen, sind aber nicht ausprobiert.


## Bauen

Im Projektordner:

```
cargo build --release
```

Danach liegt der Compiler in `target\release\oida.exe` (unter Linux `target/release/oida`). Die
Laufzeitbibliothek wird dabei mitgebaut und steckt im Compiler drin; man braucht also nur diese
eine Datei (plus `clang`).

Die Tests:

```
cargo test
```

Dazu gehört eine kleine Runde **Beschuss** (`uebersetzer/tests/beschuss.rs`): Ein Erzeuger baut
zufällige, aber richtige Programme (Zahlen, Texte, Listen, Verzeichnisse, Strukturen, Objekte,
Funktionen auch mit Rekursion und Listen als Parameter, Schleifen, Verzweigungen, Texte mit
eingesetzten Werten) und rechnet selbst aus, was sie ausgeben müssen. Jedes wird mit und ohne
Optimierung und in Teilen übersetzt; alle müssen genau das ausgeben, und am Ende darf nichts
übrig sein. Dazu kommen die Beispiele und Testprogramme, an zufälligen Stellen verdorben (ein
Wort weg, eine Zeile doppelt, ein fremdes Zeichen hinein ...): Dazu muss der Compiler eine Meldung
bringen oder ein Programm bauen, abstürzen oder hängen darf er nie, und auch die Schnittstelle
für Editoren und das Zammramen nicht. Eine große Runde:

```
OIDA_BESCHUSS=300 OIDA_SAMEN=7 cargo test --release --test beschuss -- --ignored --nocapture
```

### Installer bauen

```
installer\bauen.ps1 -Linux       # unter Windows: alle drei (die für Linux baut es im WSL)
installer\testen.ps1             # probiert den Windows-Installer aus
bash installer/linux/bauen.sh    # unter Linux: die beiden für Linux
bash installer/linux/testen.sh   # probiert die selbstauspackende Datei aus
sudo bash installer/linux/testen.sh --deb
```

Die Tests installieren in einen Probe-Ordner: Unter Windows landen PATH und App-Eintrag unter
einem eigenen Schlüssel in der Registry, unter Linux gibt es einen nachgemachten Home-Ordner.
Nur der Test für das `.deb` installiert das Paket wirklich (und entfernt es wieder). Mit
`installer\testen.ps1 -Laden` holt der Installer llvm-mingw einmal echt von GitHub.

Welche Ausgabe von llvm-mingw der Windows-Installer holt, steht samt Prüfsumme oben in
[`installer/windows/src/ablauf.rs`](installer/windows/src/ablauf.rs). Die VS-Code-Erweiterung baut
derzeit nur `vscode\bauen.ps1`; die Linux-Installer nehmen sie mit, wenn sie in `installer/aus/` liegt.


## Ein Programm übersetzen

```
target\release\oida beispiele\fizzbuzz.oida
beispiele\fizzbuzz.exe
```

Oder in einem Schritt übersetzen und gleich starten:

```
target\release\oida beispiele\fizzbuzz.oida --renn
```

Unter Linux genauso, nur mit `/`. Ohne `-o` heißt das Programm wie die Datei: unter Windows mit
`.exe`, unter Linux ohne Endung.

```
target/release/oida beispiele/fizzbuzz.oida -o fizzbuzz
./fizzbuzz
```

| Option                  | Bedeutung                                                    |
|-------------------------|--------------------------------------------------------------|
| `-o <datei>`            | so soll das Programm heißen (sonst wie die `.oida`-Datei)    |
| `--renn`                | das Programm nach dem Übersetzen gleich starten              |
| `--ir`                  | das LLVM-IR als `.ll`-Datei daneben speichern (zum Anschauen)|
| `--ohne-optimierung`    | schneller übersetzen, dafür ein langsameres Programm         |
| `--zeit`                | anzeigen, [wie lang das Übersetzen gedauert hat](#wie-lang-dauert-das-übersetzen) |
| `--frisch`              | alles neu übersetzen, nichts aus dem Zwischenspeicher nehmen |
| `--debug`               | für den [Debugger](#fehler-suchen-mit-dem-debugger) übersetzen |
| `--woerterbuch <datei>` | dieses Wörterbuch verwenden                                  |
| `--woerter`             | die Wörter der Sprache anzeigen                              |
| `--hilfe`, `--version`  |                                                              |

Daneben gibt es `oida test` (lässt die [Tests](#tests-prüfen-ob-das-programm-tut-was-es-soll)
laufen) und `oida hol` (holt [Pakete](#pakete-bibliotheken-von-anderen-holen)).

`.oida`-Dateien müssen als UTF-8 gespeichert sein.


## In VS Code programmieren

Im Ordner [`vscode`](vscode) liegt eine Erweiterung für VS Code. Einmal `vscode/installieren.bat`
doppelklicken, das baut sie und installiert sie. Danach in VS Code eine `.oida`-Datei aufmachen:

- Die Wörter sind eingefärbt, Fehler werden schon beim Tippen rot unterstrichen.
- **F5** übersetzt das Programm und startet es mit dem [Debugger](#fehler-suchen-mit-dem-debugger):
  Es hält an den Haltepunkten, und man sieht, was in den Variablen steht.
- **Strg+F5** (oder der Pfeil rechts oben) startet es ohne Debugger, unten im Terminal.
- **Strg+Umschalt+B** legt die `.exe` neben die Datei.
- **Strg+Umschalt+T** lässt die [Tests](#tests-prüfen-ob-das-programm-tut-was-es-soll) der Datei laufen.
- Beim Tippen kommen Vorschläge für die Wörter der Sprache, dazu Schnipsel wie `wenn` und `solong`.
- Vorgeschlagen werden auch die eigenen Funktionen (samt Parametern), Klassen, Strukturen, Aufzählungen und
  Variablen (nur dort, wo sie gelten), und alles aus Dateien und Bibliotheken, die mit `BRAUCH` dazugeholt
  sind. Hinter einem Punkt kommen die Felder und Methoden von dem, was davor steht (`hund.ort.` zeigt die
  Felder des Punkts), hinter `Ampl.` die Werte der Aufzählung.
  Wer lieber klein schreibt (`wenn x > 3 daun ... passt scho`, der Compiler nimmt beides), bekommt
  sie auch klein; die Einstellung `oida.schreibweise` legt es auf Wunsch fest.
- **F12** springt dorthin, wo etwas angelegt ist, **F2** benennt es überall um, und wer mit der Maus
  über einen Namen fährt, sieht, was er ist. Mehr dazu unter
  [Sich im Programm zurechtfinden](#sich-im-programm-zurechtfinden).

Die Erweiterung fragt für alles den Compiler, sie richtet sich also nach dem Wörterbuch.
Gebaut und getestet wird sie derzeit nur unter Windows; unter Linux ist sie nicht ausprobiert.
Mehr dazu in [`vscode/README.md`](vscode/README.md).

### Sich im Programm zurechtfinden

```
# Mocht aus ana Zoi des Dopplte.
FUNKTIAUN dopplt(n ZOI) GIBT ZRUCK ZOI
    GIB ZRUCK n * 2 OIDA
PASST SCHO

SOG AU wert = dopplt(3) OIDA
SCHREIB($"Wert: {wert}") OIDA
```

| Taste | |
|---|---|
| **F12** (oder Strg+Klick) | springt dorthin, wo der Name unter dem Cursor angelegt ist |
| **Umschalt+F12** | zeigt alle Stellen, an denen er vorkommt |
| **F2** | benennt ihn um, an allen diesen Stellen auf einmal |
| Maus über einen Namen | zeigt, was er ist |

- **Springen** geht bei Funktionen, Methoden, Strukturen, Klassen, Aufzählungen und ihren Werten,
  Feldern, festen Werten, Variablen und Parametern, auch in eine andere Datei, die mit `BRAUCH`
  dazugeholt ist. Bei etwas aus der Bibliothek (`summe` aus `BRAUCH listen`) geht ihr Quelltext
  zum Nachlesen auf. Hinter einem Punkt richtet es sich nach dem, was davor steht: Bei `hund.sog()`
  landet man bei der Methode von `Hund`, nicht bei der gleichnamigen von `Katz`.
- **Beim Drüberfahren** steht bei `dopplt` der Kopf der Funktion samt dem Kommentar darüber
  (`FUNKTIAUN dopplt(n ZOI) GIBT ZRUCK ZOI`, "Mocht aus ana Zoi des Dopplte."), bei `wert` sein Typ
  (`wert ZOI`, weil `dopplt` eine `ZOI` zurückgibt) und die Zeile, in der er angelegt ist, bei
  einer Struktur ihre Felder.
- **Umbenennen** ändert genau die Stellen, die dasselbe meinen: `wert` oben auch im Text mit
  `{wert}`, eine Variable nur in ihrer Funktion, eine Methode auch dort, wo eine Kindklasse sie
  ersetzt, und alles außer Variablen auch in den anderen `.oida`-Dateien des geöffneten Ordners.
  Abgelehnt wird ein Name, den es dort schon gibt, ein Wort der Sprache und alles, was zur
  Bibliothek oder zu einem geholten Paket gehört. Ändert sich nur diese eine Datei und würde das
  Programm danach nicht mehr passen, bleibt es, wie es ist.

Was noch nicht geht:

- Was ein Name hinter einem Punkt meint, rechnet die Erweiterung aus dem aus, was im Programm
  dasteht (Typen bei `SOG AU`, bei Parametern und Feldern, Rückgaben von Funktionen). Wo sie das
  nicht kann (bei einem Wert aus einer Vorlage, einer Liste wie `[1, 2]` ohne Typ davor, einer
  Kette über mehrere Zeilen), zeigt F12 alle Felder und Methoden mit diesem Namen, und F2 lehnt
  ab, statt zu raten. Dann hilft es, den Typ zur Variable dazuzuschreiben (`SOG AU p Punkt = ...`).
- Parameter einer Funktion ohne Namen (`FUNKTIAUN(n ZOI) => ...`) kennt sie nicht.
- Die Methode einer `SCHNITTSTÖ` lässt sich nicht umbenennen: Die Klassen, die sie umsetzen, kämen
  nicht mit (F2 lehnt dann ab).

### Fehler suchen mit dem Debugger

Mit dem Debugger schaut man einem Programm beim Laufen zu: Es bleibt an einer Zeile stehen, man
sieht, was in den Variablen steht, und geht Zeile für Zeile weiter.

```
FUNKTIAUN dopplt(n ZOI) GIBT ZRUCK ZOI
    SOG AU aus = n * 2 OIDA
    GIB ZRUCK aus OIDA
PASST SCHO

SOG AU zoin = [10, 20, 30] OIDA
SOG AU gruaß = "Grüß di" OIDA
SOG AU d = dopplt(21) OIDA        # hier der Haltepunkt
SCHREIB(gruaß, zoin, d) OIDA
```

1. Links neben die Zeilennummer klicken (oder **F9**): Ein roter Punkt erscheint, der Haltepunkt.
2. **F5**. Das Programm läuft unten im Terminal (dort schreibt und liest es wie sonst) und bleibt
   am Haltepunkt stehen.
3. Links stehen die Variablen, so wie `SCHREIB` sie ausgibt:

   ```
   zoin: LISTN VON ZOI = [10, 20, 30]
   gruaß: KETTN = "Grüß di"
   d: ZOI = 0
   ```

   Listen, Verzeichnisse, Strukturen und Objekte lassen sich aufklappen. Darunter steht, über
   welche Funktionen das Programm hierher gekommen ist (`dopplt`, `Hauptprogramm`; eine Methode
   heißt `Viech.sog`, eine Funktion ohne Namen `FUNKTIAUN aus Zeile 12`).

| Taste | |
|---|---|
| **F10** | eine Zeile weiter |
| **F11** | in die Funktion hinein, die in der Zeile aufgerufen wird |
| **Umschalt+F11** | aus der Funktion wieder hinaus |
| **F5** | weiterlaufen bis zum nächsten Haltepunkt |
| **Umschalt+F5** | aufhören |

Was noch geht:

- **Mit der Maus über einen Namen fahren** zeigt seinen Wert. Bei "Überwachen" kann man Namen,
  Felder (`hund.nam`), Stellen einer Liste (`zoin[1]`) und einfache Rechnungen mit Zahlen
  (`d + 1`) eintragen.
- **Hört das Programm wegen eines Fehlers auf** (durch null geteilt, neben die Liste gegriffen),
  steht die Meldung im Terminal, und der Debugger bleibt an der Zeile stehen: Man sieht noch,
  was in den Variablen war. Mit F5 endet das Programm dann.
- Ein Haltepunkt mit Bedingung (Rechtsklick auf den roten Punkt) hält nur, wenn sie stimmt;
  die Bedingung ist ein Vergleich mit Zahlen wie `i == 7`.
- In einer Variable vom Typ `Viech` kann ein `Hund` stecken: Der Debugger zeigt, was es wirklich ist.
- Auch Funktionen, die `NEBNBEI` in einem eigenen Thread laufen, halten an ihren Haltepunkten.

Der Debugger selbst ist `lldb` aus LLVM. Unter Windows ist er bei llvm-mingw dabei (das der
Installer mitholt); es braucht nichts Zusätzliches. Unter Linux wäre es `sudo apt install lldb`;
dort ist der Debugger aber nicht ausprobiert.

Ohne VS Code, im Terminal:

```
oida programm.oida --debug
lldb programm.exe
(lldb) command script import <ordner von OIDA>/vscode/oida_lldb.py
(lldb) breakpoint set -f programm.oida -l 8
(lldb) run
(lldb) frame variable
```

`--debug` schreibt ins Programm, welcher Befehl zu welcher Zeile gehört, wie die Funktionen und
Variablen heißen und wie die Werte im Speicher liegen, und lässt die Optimierung weg (sonst
passen Befehle und Zeilen nicht mehr zusammen). So ein Programm ist größer und langsamer; zum
Weitergeben übersetzt man ohne `--debug`. Die Datei `oida_lldb.py` sagt dem Debugger, wie ein
Text, eine Liste oder ein Objekt von OIDA aussieht; die Erweiterung lädt sie von selbst.

Was der Debugger noch nicht kann:

- Er rechnet keine Ausdrücke von OIDA aus: kein Aufruf einer Funktion, kein `w["ans"]`, kein
  `LÄNGN(zoin)` bei "Überwachen" oder in einer Bedingung.
- In die Funktionen der Bibliothek geht er nicht hinein (F11 geht über sie hinweg).
- Eine Variable steht schon da, bevor ihre Zeile dran war; bis dahin ist sie `0`, leer oder `NIX`.
- Eine Funktion als Wert ist nur eine Adresse.
- Die [Tests](#tests-prüfen-ob-das-programm-tut-was-es-soll) (`TESTFOI`) laufen noch nicht im Debugger.
- Mit einem Fenster ([`BRAUCH fensta`](#ein-fenster-zeichnen-tasten-und-maus)) ist er nicht ausprobiert.

## In anderen Editoren programmieren

Für alle anderen Editoren gibt es `oida lsp`, einen *Language Server*: Der Editor startet ihn
und fragt ihn, was er wissen will, in einer Sprache, die Neovim, Helix, Zed, Emacs, Sublime
Text, Kate und viele andere sprechen. Er kann:

- Fehler beim Tippen unterstreichen (mit derselben Meldung wie beim Übersetzen),
- einfärben, was ein Wort ist (Wort der Sprache, Typ, Funktion, Variable, Feld),
- Vorschläge machen: die Wörter der Sprache (`SOG A` wird zu `SOG AU`), Funktionen samt ihren
  Parametern, Typen, die Variablen, die an der Stelle gelten, und hinter einem Punkt die Felder
  und Methoden dessen, was davor steht,
- beim Drüberfahren zeigen, was etwas ist (der Kopf einer Funktion, ihr Kommentar, woher sie kommt),
- zu der Stelle springen, an der etwas angelegt ist, auch in eine andere Datei oder in die
  mitgelieferte Bibliothek,
- die Datei gliedern (Strukturen und Klassen mit ihren Feldern, Funktionen) und
- [zammramen](#ordnung-und-beschreibung-oida-format-und-oida-doku).

Er weiß dasselbe wie die VS-Code-Erweiterung, nur Umbenennen, die Suche nach allen Stellen und
den Debugger gibt es dort nicht. Ein eigenes Wörterbuch geht mit `oida lsp --woerterbuch <datei>`
oder der Umgebungsvariablen `OIDA_WOERTERBUCH`.

**Neovim** (ab 0.11), in `init.lua`:

```lua
vim.filetype.add({ extension = { oida = 'oida' } })
vim.lsp.config('oida', { cmd = { 'oida', 'lsp' }, filetypes = { 'oida' }, root_markers = { '.git' } })
vim.lsp.enable('oida')
```

**Helix**, in `languages.toml`:

```toml
[language-server.oida]
command = "oida"
args = ["lsp"]

[[language]]
name = "oida"
scope = "source.oida"
file-types = ["oida"]
comment-token = "#"
language-servers = ["oida"]
```

Bei anderen Editoren ist es dasselbe: als Befehl `oida lsp`, für Dateien mit der Endung `.oida`
(und `.eoida`, siehe [Englische Wörter](#englische-wörter-eoida)).
Liegt `oida` nicht im PATH, steht dort der ganze Pfad.

Ausprobiert ist er mit einem Test, der ihn wie ein Editor anspricht (bei jedem Bauen, unter
Windows und Linux), und mit Neovim unter Linux. Helix und die anderen Editoren sind nicht
ausprobiert; was dort anders ist, schreibt man am besten als Fehler auf GitHub.


## Die Sprache (v0.63)

Wer noch nie programmiert hat, fängt besser mit der [Einführung](einfuehrung/README.md) an: Sie
erklärt dasselbe langsam, Lektion für Lektion. Hier steht alles auf einmal, zum Nachschlagen.

### Typen

| Typ        | Bedeutung             | Beispiel             |
|------------|-----------------------|----------------------|
| `ZOI`      | ganze Zahl, 64 Bit    | `17`, `-3`           |
| `KOMMAZOI` | Kommazahl, 64 Bit     | `3.14` (mit Punkt)   |
| `JONA`     | Wahrheitswert         | `WOAHR`, `FOISCH`    |
| `KETTN`    | Text                  | `"Servas"`, `'Oida'` |

Dazu kommen eigene [Strukturen](#strukturen) und [Listen](#listen) (`LISTN VON ZOI`).

**Kleine Zahlentypen: `BYTE`, `ZOI32`, `KOMMAZOI32`.** Sie sind zum *Speichern* da: für Bytes aus
Dateien und vom Netz, für große Listen, die wenig Platz brauchen sollen, und für Daten, die
C-Bibliotheken so haben wollen.

| Typ | Bedeutung | Platz |
|---|---|---|
| `BYTE` | ganze Zahl von 0 bis 255 | 1 Byte |
| `ZOI32` | ganze Zahl von -2147483648 bis 2147483647 | 4 Bytes |
| `KOMMAZOI32` | Kommazahl mit etwa 7 Stellen | 4 Bytes |

```
SOG AU rot BYTE = 200 OIDA                      # eine hingeschriebene Zahl, die passt, geht direkt
SOG AU punkte LISTN VON BYTE = [72, 97, 108] OIDA   # 3 Bytes statt 24

SOG AU summe = rot + 100 OIDA                   # gerechnet wird immer mit ZOI: 300
rot = BYTE(summe - 150) OIDA                    # zurück hinein nur mit Absicht
rot += 50 OIDA                                  # ... oder mit += (150 + 50 = 200, passt)
rot += 100 OIDA                                 # Heast! Zeile 7: 300 passt ned in a BYTE: Do gehn nur 0 bis 255 eine.
```

- **Gerechnet und verglichen wird mit `ZOI` und `KOMMAZOI`.** Ein `BYTE` oder `ZOI32` wird dabei
  von selbst zur `ZOI`, eine `KOMMAZOI32` zur `KOMMAZOI`; das passt immer. `rot + rot` ist darum
  eine `ZOI` (400) und läuft nicht über. Auch überall sonst, wo eine `ZOI` oder `KOMMAZOI` verlangt
  ist (Parameter, Stelle in einer Liste, `WURZL(...)`), kann einer der kleinen stehen.
- **Hinein geht es nur mit Absicht:** `BYTE(x)`, `ZOI32(x)`, `KOMMAZOI32(x)`. Passt die Zahl nicht,
  hört das Programm mit einer Meldung auf, statt still etwas anderes zu speichern. Eine
  hingeschriebene Zahl, die passt, braucht das nicht (`SOG AU b BYTE = 200`); eine, die nicht
  passt, lehnt schon der Compiler ab. Ein `BYTE` passt von selbst in ein `ZOI32`.
- Es gibt sie überall, wo es Typen gibt: Variablen, Felder, Parameter, Listen, Tupel,
  `VIELLEICHT BYTE`, als Schlüssel im Verzeichnis, als [JSON](#json) (eine Zahl; beim Lesen muss
  sie hineinpassen).
- Eine `KOMMAZOI32` wird so kurz ausgegeben, wie sie hingeschrieben wurde (`0.1`). Beim Rechnen
  zeigt sich, dass sie nur etwa 7 Stellen hat: `zehntl + 0` ist `0.10000000149011612`. Zum
  Rechnen nimmt man `KOMMAZOI`.
- `BYTE`, `ZOI32` und `KOMMAZOI32` sind keine Wörter der Sprache, sondern Namen: Wer selbst eine
  Struktur `BYTE` hat, behält sie. Mit einem [eigenen Wörterbuch](#die-wörter-ändern) heißen die
  beiden mit 32 wie das Wort für `ZOI` und `KOMMAZOI` darin, mit 32 dahinter.

Zahlen kann man auch so schreiben:

| Schreibweise | Bedeutung |
|---|---|
| `1_000_000` | Unterstriche zum Gliedern (zwischen zwei Ziffern); die Zahl ist dieselbe |
| `0xFF`, `0b1010` | mit sechzehn Ziffern (0-9, A-F) oder mit zwei (0 und 1): `255` und `10` |
| `1e9`, `2.5e-3` | mal zehn hoch so viel; das ist immer eine `KOMMAZOI` |

Die Typen sind fest, aber man muss sie fast nie hinschreiben: Der Compiler erkennt sie am Wert.

### Variablen

```
SOG AU alter = 17 OIDA            # alter ist eine ZOI
SOG AU name = "Franz" OIDA        # name ist eine KETTN
SOG AU schnitt KOMMAZOI = 2 OIDA  # Typ dazuschreiben geht auch: aus 2 wird 2.0
alter = alter + 1 OIDA
```

Eine Variable behält ihren Typ. `alter = "siebzehn" OIDA` ist ein Fehler.
Eine Variable gilt nur in dem Block (`WENN`, `SOLONG`, Funktion), in dem sie angesagt wurde.
Eine Funktion sieht also nicht, was außerhalb von ihr angesagt wurde. Was überall gelten soll
und sich nie ändert, sagt man mit `FIX` an:

### Feste Werte: FIX

```
FIX BREITE = 960 OIDA
FIX HÖHE = 640 OIDA
FIX MITTE_X = BREITE / 2 OIDA               # aus anderen festen Werten gerechnet
FIX TEMPO KOMMAZOI = 200 OIDA               # Typ dazuschreiben geht auch: 200.0
FIX TITL = "Mei Spü" OIDA

FUNKTIAUN is_drin(x KOMMAZOI) GIBT ZRUCK JONA
    GIB ZRUCK x >= 0 UND x < BREITE OIDA    # gilt auch hier, ohne dass man es übergibt
PASST SCHO

SCHREIB(TITL, MITTE_X, TEMPO, is_drin(1000)) OIDA    # Mei Spü 480 200.0 FOISCH
```

- `FIX` steht ganz außen (nicht in einer Funktion) und gilt im ganzen Programm, auch in
  Funktionen, Methoden und in Dateien, die mit `BRAUCH` zusammengehören. Die Reihenfolge ist egal.
- Der Wert muss schon beim Übersetzen feststehen: Zahlen, Texte, `WOAHR`/`FOISCH`, Rechnen damit,
  andere feste Werte und Rechenfunktionen wie `WURZL`. Eine Eingabe oder `ZUFOI()` geht nicht.
- Ändern kann man ihn nicht (`BREITE = 5 OIDA` ist ein Fehler). Es geht nur `ZOI`, `KOMMAZOI`,
  `JONA` und `KETTN`.
- Eine Variable oder ein Parameter mit demselben Namen verdeckt den festen Wert dort, wo sie gilt.

### Rechnen und Vergleichen

- Rechnen: `+  -  *  /  %` (Rest). Trifft eine `ZOI` auf eine `KOMMAZOI`, wird mit Kommazahlen gerechnet.
  `7 / 2` ist `3` (ganze Zahlen), `7 / 2.0` ist `3.5`.
- Texte zusammenhängen: `"Servas " + name`
- Vergleichen: `=` oder `==`, `!=` oder `<>`, `<`, `<=`, `>`, `>=`
- Gleich oder nicht (`==`, `!=`) geht auch mit ganzen Strukturen, Listen und Verzeichnissen: Zwei
  sind gleich, wenn alles darin gleich ist. `Punkt(1, 2) == Punkt(1, 2)` und `[1, 2] == [1, 2]`
  sind `WOAHR`, `liste == []` fragt, ob sie leer ist. Bei einem Verzeichnis zählt die Reihenfolge
  der Einträge nicht. Objekte von Klassen sind nur gleich, wenn es dasselbe Objekt ist.
  Was eine Funktion enthält, lässt sich nicht vergleichen; größer und kleiner gibt es nur für
  Zahlen und Texte.
- Verknüpfen: `UND`, `ODA`, `NED`. Die rechte Seite wird nur ausgerechnet, wenn sie gebraucht wird.
- Umwandeln: `ZOI(...)`, `KOMMAZOI(...)`, `KETTN(...)`, zum Beispiel `"I bin " + KETTN(alter)`
  oder `ZOI("17") + 1`. `KETTN(...)` geht mit jedem Wert: Eine Struktur, Liste oder ein Objekt
  wird zu dem Text, den `SCHREIB` ausgeben würde.
- Rechnen und gleich zuweisen: `x += 1`, ebenso `-=`, `*=`, `/=`, `%=`. Bei Texten hängt `+=` an.

Rangfolge von schwach zu stark: `ODA`, `UND`, `NED`, Vergleiche, `+ -`, `* / %`, Minus als Vorzeichen.
Klammern gehen immer.

### Verzweigung

```
WENN alter >= 18 DAUN
    SCHREIB("erwachsen") OIDA
SUNST WENN alter >= 14 DAUN
    SCHREIB("mündig") OIDA
SUNST
    SCHREIB("Kind") OIDA
PASST SCHO
```

`SUNST` und `SUNST WENN` sind freiwillig. Nach `PASST SCHO` darf ein `OIDA` stehen, muss aber nicht.

`SUNST WENN` gehört nur zusammen, wenn beides in derselben Zeile steht; dann reicht ein
`PASST SCHO` für die ganze Kette. Steht das `WENN` in der Zeile nach `SUNST`, ist es eine eigene
Anweisung im `SUNST`-Teil und braucht sein eigenes `PASST SCHO`.

#### Nach Fällen: JE NOCHDEM

Hängt es von einem Wert ab, was passiert, schreibt man statt einer langen Kette aus
`SUNST WENN` die Fälle untereinander:

```
JE NOCHDEM punkte
    BEI 90 BIS 100 DAUN
        SCHREIB("Sehr gut") OIDA
    BEI 80 BIS 89 DAUN
        SCHREIB("Gut") OIDA
    BEI 0, 1, 2 DAUN
        SCHREIB("Host di vatippt?") OIDA
    SUNST
        SCHREIB("Do geht no wos") OIDA
PASST SCHO
```

- Hinter `BEI` stehen ein oder mehrere Werte mit Beistrich dazwischen, oder ein Bereich
  `von BIS bis` (beide Enden gehören dazu). Es geht mit Zahlen, Texten und
  [Aufzählungen](#aufzählungen).
- Es gilt der erste Fall, der passt; danach geht es hinter `PASST SCHO` weiter (ein `break` wie
  in anderen Sprachen braucht es nicht, und nichts "fällt durch" in den nächsten Fall).
- `SUNST` steht ganz hinten und gilt für alles andere. Ohne `SUNST` passiert dann einfach nichts.
- Der Wert hinter `JE NOCHDEM` wird nur einmal ausgerechnet.
- Bei einer Aufzählung prüft der Compiler, dass **kein Wert vergessen** ist (oder ein `SUNST`
  dasteht): `Bei dem JE NOCHDEM fehlt no: Ampl.GÖB.` Kommt später ein Wert dazu, zeigt er
  jede Stelle, an der er noch fehlt.
- Hat der Wert einer Aufzählung [Daten dabei](#werte-mit-daten), holt `BEI Form.KREIS(r) DAUN`
  sie heraus: `r` gibt es dann in diesem Fall.

**Muster.** Hinter `BEI` kann auch stehen, wie der Wert *aussieht*. Das geht mit Objekten, mit
[Tupeln](#tupel) und mit [Aufzählungen, die Daten tragen](#werte-mit-daten), auch ineinander.

*Was ist das Objekt wirklich?* Steht hinter `JE NOCHDEM` ein Objekt (einer Klasse oder einer
Schnittstelle), nennt ein Fall die Klasse. Mit `OIS name` gibt es das Objekt in diesem Fall
unter dem Namen als diese Klasse:

```
FUNKTIAUN wos_is(v Viech) GIBT ZRUCK KETTN
    JE NOCHDEM v
        BEI Dackl OIS d DAUN                    # d ist hier ein Dackl
            GIB ZRUCK d.nam + ", " + KETTN(d.läng) + " cm" OIDA
        BEI Hund OIS h DAUN                     # jeder andere Hund
            GIB ZRUCK h.nam + " sogt " + h.bell() OIDA
        BEI Kotz, Hendl DAUN                    # nur die Frage, ohne Namen
            GIB ZRUCK "ka Hund" OIDA
        SUNST
            GIB ZRUCK v.nam OIDA
    PASST SCHO
PASST SCHO
```

Es gilt der erste Fall, der passt. Steht `Hund` vor `Dackl`, käme der Dackl nie dran; das sagt
schon der Compiler: `Der Foi 'Dackl' kummt nia drau: Davua steht scho 'Hund' ...` Weil niemand
wissen kann, welche Klassen es noch geben wird, prüft der Compiler hier nicht, ob ein Fall
fehlt: Soll jeder Weg etwas zurückgeben, braucht es ein `SUNST`.

*Tupel.* Steht hinter `JE NOCHDEM` ein Tupel, schaut ein Fall auf alle Teile zugleich. Ein Wert
muss gleich sein, `_` nimmt alles, und ein Name holt den Teil heraus:

```
JE NOCHDEM (n % 3, n % 5)
    BEI (0, 0) DAUN
        SCHREIB("FizzBuzz") OIDA
    BEI (0, _) DAUN
        SCHREIB("Fizz") OIDA
    BEI (_, 0) DAUN
        SCHREIB("Buzz") OIDA
    SUNST
        SCHREIB(n) OIDA
PASST SCHO

JE NOCHDEM punkt                        # ein (ZOI, ZOI)
    BEI (0, 0) DAUN
        SCHREIB("in da Mittn") OIDA
    BEI (x, 0) DAUN                     # x gibt es in diesem Fall
        SCHREIB("auf da x-Achsn bei", x) OIDA
    BEI (x, y) DAUN
        SCHREIB(x + y) OIDA
PASST SCHO
```

Ein Name in so einer Klammer ist immer eine neue Variable für diesen Fall, auch wenn es außen
schon eine gleichnamige gibt. Wer mit einer Variable vergleichen will, nimmt `WENN`.

*Ineinander.* In der Klammer hinter dem Wert einer Aufzählung darf statt eines Namens wieder ein
Muster stehen: ein fester Wert, ein Tupel oder der Wert einer anderen Aufzählung samt Klammer.

```
AUFZÖHLUNG Auftrog
    ZEICHN(form Form, plotz (ZOI, ZOI))
    RED(text KETTN)
    NIX_DO
PASST SCHO

JE NOCHDEM a
    BEI Auftrog.ZEICHN(Form.KREIS(r), (0, 0)) DAUN      # ein Kreis genau im Eck
        SCHREIB("Kreis im Eck mit", r) OIDA
    BEI Auftrog.ZEICHN(Form.PUNKT, _) DAUN              # ein Punkt, egal wo
        SCHREIB("a Punkt") OIDA
    BEI Auftrog.ZEICHN(form, (x, _)) DAUN               # alles andere zum Zeichnen
        SCHREIB(form, "bei x =", x) OIDA
    BEI Auftrog.RED("servas") DAUN                      # genau dieser Text
        SCHREIB("a Gruaß") OIDA
    BEI Auftrog.RED(text) DAUN
        SCHREIB(text) OIDA
    BEI Auftrog.NIX_DO DAUN
PASST SCHO
```

Ob ein Wert der Aufzählung vergessen ist, prüft der Compiler weiter. Ein Fall zählt dafür nur,
wenn er den Wert mit allen Daten nimmt: `Auftrog.RED("servas")` allein deckt `RED` nicht ab,
`Auftrog.RED(text)` oder `Auftrog.RED(_)` schon.

### Schleifen

Solange eine Bedingung gilt:

```
SOG AU i = 1 OIDA
SOLONG i <= 10 TUA
    SCHREIB(i) OIDA
    i += 1 OIDA
PASST SCHO
```

Zählen von einer Zahl bis zu einer anderen (beide gehören dazu):

```
FIA i VON 1 BIS 10 TUA
    SCHREIB(i) OIDA
PASST SCHO

FIA i VON 10 BIS 0 SCHRITT -2 TUA      # 10, 8, 6, 4, 2, 0
    SCHREIB(i) OIDA
PASST SCHO
```

Die Zählvariable gilt nur in der Schleife. `VON`, `BIS` und `SCHRITT` werden einmal am Anfang
ausgerechnet und müssen ganze Zahlen sein.

Mit `HAU OB` verlässt man die innerste Schleife, mit `WEIDA` geht es gleich zum nächsten Durchlauf:

```
SOLONG WOAHR TUA
    SOG AU eingabe = LIES("Zoi (leer zum Aufhören): ") OIDA
    WENN eingabe = "" DAUN
        HAU OB OIDA
    PASST SCHO
    WENN ZOI(eingabe) < 0 DAUN
        WEIDA OIDA
    PASST SCHO
    SCHREIB(WURZL(ZOI(eingabe))) OIDA
PASST SCHO
```

### Funktionen

```
FUNKTIAUN schnitt(a ZOI, b ZOI) GIBT ZRUCK KOMMAZOI
    GIB ZRUCK KOMMAZOI(a + b) / 2 OIDA
PASST SCHO

FUNKTIAUN gruess(wen KETTN)          # ohne GIBT ZRUCK: gibt nichts zurück
    SCHREIB("Servas " + wen + "!") OIDA
PASST SCHO

gruess("Resi") OIDA
SCHREIB(schnitt(1, 2)) OIDA
```

Bei den Parametern steht erst der Name, dann der Typ. Funktionen stehen ganz außen (nicht in
anderen Blöcken), die Reihenfolge ist egal, und sie dürfen sich selbst aufrufen.
Alles, was außerhalb von Funktionen steht, ist das Hauptprogramm. Funktionen sehen die
Variablen des Hauptprogramms nicht; was sie brauchen, bekommen sie als Parameter.

#### Vorgaben und Werte mit Namen

Ein Parameter kann eine Vorgabe haben: Die bekommt er, wenn der Aufruf nichts angibt. Und beim
Aufruf kann man dazuschreiben, für welchen Parameter ein Wert ist.

```
FUNKTIAUN zeichn(x ZOI, y ZOI, foab KETTN = "rot", dick ZOI = 1)
    SCHREIB($"({x}, {y}) in {foab}, {dick} dick") OIDA
PASST SCHO

zeichn(1, 2) OIDA                        # (1, 2) in rot, 1 dick
zeichn(1, 2, "blau") OIDA                # (1, 2) in blau, 1 dick
zeichn(1, 2, dick: 3) OIDA               # foab bleibt "rot"
zeichn(y: 5, x: 4, foab: "grün") OIDA    # mit Namen ist die Reihenfolge egal
```

- Die Parameter mit Vorgabe stehen am Ende.
- Beim Aufruf kommen zuerst die Werte ohne Namen, der Reihe nach; hinter dem ersten Wert mit
  Namen haben alle weiteren einen.
- Die Vorgabe ist ein Ausdruck, der ohne die anderen Parameter auskommt: ein Wert, ein `FIX`,
  ein Wert einer Aufzählung, `NIX`, `[]`, auch eine Rechnung oder ein Aufruf
  (`bis ZOI = LÄNGN(ALPHABET)`). Sie wird bei jedem Aufruf, der sie braucht, frisch
  ausgerechnet: Eine Liste als Vorgabe ist jedes Mal eine neue.
- Beides geht auch bei [Methoden](#klassen), in einer [Schnittstelle](#schnittstellen) und bei
  [Vorlagen](#vorlagen-von-t). Wird eine Methode überschrieben, gelten die Vorgaben der Klasse,
  als die die Variable angesagt ist.
- Namen gehen auch beim Bauen: `Punkt(y: 2, x: 1)`, `Gegner(nam: "Sepp", staerke: 30)`,
  `Form.RECHTECK(hechn: 2, breitn: 1)`.
- Eine `FUNKTIAUN` ohne Namen hat keine Vorgaben. Wer eine Funktion als Wert aufruft
  (`SOG AU f = zeichn OIDA`), gibt alle Werte an, ohne Namen: Der Wert kennt nur die Typen.
  Auch die eingebauten Funktionen (`LÄNGN`, `STICKL` ...) nehmen keine Namen.

Ein Beispiel: [`beispiele/heiriga.oida`](beispiele/heiriga.oida).

#### Mehrere Fassungen und eigene Rechenzeichen

Zwei Funktionen dürfen gleich heißen, wenn sie sich in den Typen ihrer Werte unterscheiden. Welche
ein Aufruf meint, sagen die Werte:

```
FUNKTIAUN zeig(z ZOI) GIBT ZRUCK KETTN
    GIB ZRUCK "Zoi " + KETTN(z) OIDA
PASST SCHO

FUNKTIAUN zeig(t KETTN) GIBT ZRUCK KETTN
    GIB ZRUCK "Text '" + t + "'" OIDA
PASST SCHO

SCHREIB(zeig(5), zeig("a")) OIDA      # Zoi 5 Text 'a'
```

Passt eine Fassung genau, gilt die. Sonst gilt die eine, bei der sich jeder Wert anpassen lässt
(eine `ZOI`, wo eine `KOMMAZOI` verlangt ist); passen so mehrere oder keine, sagt es der Compiler.

Eine Funktion kann auch wie ein **Rechenzeichen** heißen. Dann gilt sie, wo dieses Zeichen zwischen
zwei Werten steht, mit denen die Sprache selbst nicht rechnen kann:

```
STRUKTUR Vektor
    x KOMMAZOI
    y KOMMAZOI
PASST SCHO

FUNKTIAUN +(a Vektor, b Vektor) GIBT ZRUCK Vektor
    GIB ZRUCK Vektor(a.x + b.x, a.y + b.y) OIDA
PASST SCHO

FUNKTIAUN *(a Vektor, moi KOMMAZOI) GIBT ZRUCK Vektor
    GIB ZRUCK Vektor(a.x * moi, a.y * moi) OIDA
PASST SCHO

SOG AU ort = Vektor(1, 2) + Vektor(3, 4) * 2 OIDA      # Vektor(7.0, 10.0)
ort += Vektor(1, 1) OIDA                              # Vektor(8.0, 11.0)
```

- Es gehen `+`, `-`, `*`, `/`, `%`, `<` und `==`. Aus `<` ergeben sich `>`, `<=` und `>=` von selbst.
  `-` mit einem einzigen Wert ist das Minus davor (`-ort`).
- So eine Funktion steht ganz außen und nimmt beide Seiten als Werte, darum geht sie auch für
  eine `STRUKTUR` und in beide Richtungen: `Vektor * KOMMAZOI` und `KOMMAZOI * Vektor` sind zwei
  Funktionen.
- Auch **`==`** geht: `FUNKTIAUN ==(a Bruch, b Bruch) GIBT ZRUCK JONA`. Ohne so eine Funktion
  vergleicht `==` bei Strukturen alle Felder und fragt bei Objekten, ob es dasselbe Objekt ist;
  mit ihr gilt, was sie sagt (ein Halb ist zwei Viertel), und `!=` ist das Gegenteil davon. Das
  gilt überall, wo zwei solche Werte mit `==` verglichen werden, auch in einer Funktion mit `VON`.
  Nicht aber dort, wo die Laufzeit vergleicht: bei ganzen Listen (`liste_a == liste_b`) und bei
  Schlüsseln im Verzeichnis zählt weiter jedes Feld.
- Als Wert (`SOG AU f = zeig OIDA`) geht eine Funktion mit mehreren Fassungen nicht.

**Eine Funktion mit `VON` neben festen Fassungen.** Neben den festen Fassungen darf es eine geben,
die für jeden Typ gilt. Passt eine feste, gilt die; sonst die mit `VON`:

```
FUNKTIAUN zeig VON T(wert T) GIBT ZRUCK KETTN       # für alles andere
    GIB ZRUCK "irgendwos" OIDA
PASST SCHO

SCHREIB(zeig(5), zeig("a"), zeig(2.5)) OIDA         # Zoi 5 Text 'a' irgendwos
```

**Mehrere Fassungen einer Methode.** In einer Klasse geht dasselbe: mehrere Methoden mit einem
Namen, die verschiedene Werte nehmen.

```
KLASSE Schreiba
    zeiln LISTN VON KETTN = []

    FUNKTIAUN notier(text KETTN)
        HAU EINE(SÖWA.zeiln, text) OIDA
    PASST SCHO

    FUNKTIAUN notier(numma ZOI)                     # ruft die Fassung für Texte auf
        SÖWA.notier("Zoi " + KETTN(numma)) OIDA
    PASST SCHO
PASST SCHO
```

- Eine Klasse, die erbt, kann jede Fassung für sich ersetzen: mit genau denselben Werten.
  Eine neue Fassung dazustellen kann sie nicht (alle Fassungen stehen in der Klasse, die die
  Methode als erste hat). So bleibt ein Tippfehler bei den Werten ein Fehler: `De Methode
  'notier' in 'Lauta' passt ned zu der in 'Schreiba' ...`
- Was eine [Schnittstelle](#schnittstellen) verlangt, darf in der Klasse nur eine Fassung haben.

Ein Beispiel: [`beispiele/vektorn.oida`](beispiele/vektorn.oida).

### Strukturen

Eine Struktur fasst mehrere Werte unter einem Namen zusammen:

```
STRUKTUR Punkt
    x KOMMAZOI
    y KOMMAZOI
PASST SCHO

SOG AU p = Punkt(1.5, 2) OIDA     # die Felder der Reihe nach
p.x += 10 OIDA
SCHREIB(p.x, p) OIDA              # 11.5 Punkt(11.5, 2.0)
```

- Eine Struktur ist ein **Wert**, der direkt in der Variable liegt. Zuweisen heißt kopieren:
  Nach `SOG AU q = p OIDA` sind `p` und `q` unabhängig. Auch eine Funktion bekommt eine Kopie.
- Felder können alles sein: Zahlen, Texte, andere Strukturen, Listen. Nur sich selbst kann eine
  Struktur nicht enthalten (über eine Liste geht es).
- Strukturen stehen ganz außen wie Funktionen, die Reihenfolge ist egal.

### Tupel

Ein Tupel sind mehrere Werte als einer, ohne dass man dafür eine `STRUKTUR` ansagen muss. Am
öftesten braucht man das, wenn eine Funktion mehr als einen Wert zurückgibt:

```
FUNKTIAUN teil_mit_rest(a ZOI, b ZOI) GIBT ZRUCK (ZOI, ZOI)
    GIB ZRUCK (a / b, a % b) OIDA
PASST SCHO

SOG AU (ganz, rest) = teil_mit_rest(17, 5) OIDA    # zerlegen: ganz ist 3, rest ist 2
SOG AU (_, nur_rest) = teil_mit_rest(9, 4) OIDA    # _ heißt: brauch ich nicht

SOG AU t = teil_mit_rest(17, 5) OIDA               # oder als Ganzes behalten
SCHREIB(t, t.0, t.1) OIDA                          # (3, 2) 3 2
```

- Der Typ ist die Liste der Typen in Klammern: `(ZOI, KETTN)`, `(KETTN, (ZOI, ZOI))`,
  `LISTN VON (KETTN, KOMMAZOI)`. Er geht überall, wo ein Typ steht: bei Variablen, Parametern,
  Feldern, in Listen und Verzeichnissen, mit `VIELLEICHT` und `ODA FEHLA`.
- An die Teile kommt man mit `.0`, `.1` ... (gezählt ab 0, wie bei Listen) oder durch Zerlegen.
- Zerlegen geht auch in Variablen, die es schon gibt, und damit das Tauschen in einer Zeile:
  `(a, b) = (b, a) OIDA`. Links dürfen auch Felder und Stellen einer Liste stehen.
- In einer Schleife: `FIA JEDE (nam, punkte) IN tabelle TUA`.
- Zwei Tupel mit denselben Typen sind derselbe Typ. Sie lassen sich mit `==` vergleichen,
  ausgeben, in einen anderen Thread schicken und sind Werte wie eine `STRUKTUR`: Beim Zuweisen
  wird kopiert.
- Ein hingeschriebenes Tupel passt sich an: `(1, 2)` geht, wo `(KOMMAZOI, KOMMAZOI)` verlangt ist.

Sobald die Teile Namen verdienen (`punkt.x` liest sich besser als `punkt.0`), ist eine
`STRUKTUR` die bessere Wahl. Ein Beispiel: [`beispiele/wetta.oida`](beispiele/wetta.oida).

### Aufzählungen

Eine Aufzählung ist ein eigener Typ mit genau den Werten, die man hinschreibt:

```
AUFZÖHLUNG Ampl
    ROT, GÖB, GRÜN          # mit Beistrich oder untereinander
PASST SCHO

FUNKTIAUN nächste(a Ampl) GIBT ZRUCK Ampl
    JE NOCHDEM a
        BEI Ampl.ROT DAUN
            GIB ZRUCK Ampl.GRÜN OIDA
        BEI Ampl.GRÜN DAUN
            GIB ZRUCK Ampl.GÖB OIDA
        BEI Ampl.GÖB DAUN
            GIB ZRUCK Ampl.ROT OIDA
    PASST SCHO
PASST SCHO

SOG AU ampl = Ampl.ROT OIDA
ampl = nächste(ampl) OIDA
SCHREIB(ampl, ampl == Ampl.GRÜN) OIDA          # GRÜN WOAHR
```

- Einen Wert schreibt man `Ampl.ROT`. Eine `Ampl` kann nie etwas anderes sein als einer ihrer
  Werte: Eine Zahl oder ein Text passt dort nicht hinein, und "bauen" lässt sich keiner.
- Vergleichen geht mit `==` und `!=`. `SCHREIB` und `$"{ampl}"` geben den Namen aus.
- `KETTN(ampl)` ist der Name (`"ROT"`), `ZOI(ampl)` die Stelle in der Liste, gezählt ab 0.
- Als [JSON](#json) steht der Name da (`"ROT"`); beim Lesen muss es einer der Werte sein.
- Zusammen mit [`JE NOCHDEM`](#nach-fällen-je-nochdem) prüft der Compiler, dass jeder Wert
  bedacht ist. Im Beispiel oben weiß er darum auch, dass jeder Weg etwas zurückgibt.

Ein Beispiel: [`beispiele/ampl.oida`](beispiele/ampl.oida).

#### Werte mit Daten

Ein Wert kann etwas dabei haben, und jeder Wert etwas anderes. Was, steht in einer Klammer
dahinter, geschrieben wie die Parameter einer Funktion:

```
AUFZÖHLUNG Form
    KREIS(radius KOMMAZOI)
    RECHTECK(breitn KOMMAZOI, hechn KOMMAZOI)
    SCHRIFT(text KETTN, greß ZOI)
    PUNKT                                   # hat nichts dabei
PASST SCHO

FUNKTIAUN flächn(f Form) GIBT ZRUCK KOMMAZOI
    JE NOCHDEM f
        BEI Form.KREIS(r) DAUN              # r ist hier der Radius
            GIB ZRUCK r * r * 3.14159 OIDA
        BEI Form.RECHTECK(b, h) DAUN
            GIB ZRUCK b * h OIDA
        BEI Form.SCHRIFT(_, greß) DAUN      # _ heißt: brauch ich nicht
            GIB ZRUCK KOMMAZOI(greß) OIDA
        BEI Form.PUNKT DAUN
            GIB ZRUCK 0.0 OIDA
    PASST SCHO
PASST SCHO

SOG AU f = Form.RECHTECK(2, 3.5) OIDA
SCHREIB(f, flächn(f)) OIDA                  # RECHTECK(2.0, 3.5) 7.0
```

- **Bauen:** `Form.KREIS(2.5)`, die Daten der Reihe nach; ein Wert ohne Daten bleibt `Form.PUNKT`.
- **Herausholen** geht nur in [`JE NOCHDEM`](#nach-fällen-je-nochdem): Die Namen in der Klammer
  hinter `BEI` sind Variablen, die es in diesem Fall gibt (Kopien, wie bei einer Struktur).
  An die Daten kommt man also nur dort, wo feststeht, welcher Wert es ist: Einen Radius von einem
  Rechteck zu lesen, lässt sich gar nicht hinschreiben. Ohne Klammer (`BEI Form.KREIS DAUN`)
  bleiben die Daten liegen; mit Klammer steht genau ein Wert hinter `BEI`.
- Der Compiler prüft auch hier, dass **kein Wert vergessen** ist.
- `f IS A Form.KREIS` fragt nur, ob es dieser Wert ist, egal mit welchen Daten (geht auch bei
  Aufzählungen ohne Daten).
- `==` vergleicht den Wert samt Daten, `SCHREIB` gibt beides aus, `ZOI(f)` ist weiter die Stelle
  in der Liste.
- Dabei haben kann ein Wert alles, was auch ein Feld einer Struktur sein kann: Zahlen, Texte,
  Strukturen, Listen, Objekte, Funktionen, etwas mit `VIELLEICHT`. Sich selbst enthalten kann eine
  Aufzählung wie eine Struktur nur über eine Liste (`ZWEIG(kinda LISTN VON Baum)`).
- Wie eine Struktur ist so ein Wert ein **Wert**: Er liegt direkt in der Variable oder in der
  Liste, zuweisen heißt kopieren.

Ein Beispiel: [`beispiele/wiaschtlstand.oida`](beispiele/wiaschtlstand.oida).

### Klassen

Eine Klasse hat Felder wie eine Struktur und dazu **Methoden**: Funktionen, die zu ihr gehören.

```
KLASSE Wesen
    name KETTN
    lebn ZOI = 100                # mit Wert: muss man beim Anlegen nicht angeben

    FUNKTIAUN sog() GIBT ZRUCK KETTN
        GIB ZRUCK "I bin " + SÖWA.name OIDA
    PASST SCHO

    FUNKTIAUN kriag(schaden ZOI)
        SÖWA.lebn -= schaden OIDA
    PASST SCHO
PASST SCHO

SOG AU hansi = Wesen("Hansi") OIDA    # die Felder ohne Wert, der Reihe nach
hansi.kriag(30) OIDA
SCHREIB(hansi.sog(), hansi.lebn) OIDA # I bin Hansi 70
```

- In einer Methode ist `SÖWA` (auch: `MEI`) das Objekt, an dem sie aufgerufen wurde. Felder und
  andere Methoden erreicht man nur darüber: `SÖWA.lebn`, `SÖWA.sog()`.
- Ein Objekt ist ein **Verweis**, anders als eine Struktur: Nach `SOG AU a = hansi OIDA` meinen `a`
  und `hansi` dasselbe Wesen, und eine Funktion, die ein Objekt bekommt, ändert das Original.
  `a == hansi` fragt, ob es dasselbe Objekt ist.
- Klassen stehen ganz außen, die Reihenfolge ist egal.

**Erben.** Eine Klasse kann von einer anderen erben. Sie hat dann deren Felder und Methoden, kann
eigene dazugeben und geerbte Methoden durch eine eigene Fassung ersetzen:

```
KLASSE Gegner ERBT VON Wesen
    staerke ZOI

    FUNKTIAUN sog() GIBT ZRUCK KETTN              # ersetzt sog() von Wesen
        GIB ZRUCK "Grr! " + DE OIDN.sog() OIDA    # DE OIDN: die Fassung der Elternklasse
    PASST SCHO
PASST SCHO

SOG AU sepp = Gegner("Sepp", 30) OIDA             # erst die geerbten Felder, dann die eigenen
SOG AU olle LISTN VON Wesen = [hansi, sepp] OIDA
FIA JEDE w IN olle TUA
    SCHREIB(w.sog()) OIDA                         # I bin Hansi / Grr! I bin Sepp
PASST SCHO
```

- Wo ein `Wesen` verlangt ist, passt auch ein `Gegner` (in einer Variable, als Parameter, in einer
  Liste). Umgekehrt nicht.
- Welche Fassung einer Methode läuft, richtet sich danach, was das Objekt wirklich ist, nicht nach
  dem Typ der Variable: `w.sog()` ruft bei einem Gegner die Fassung von `Gegner`.
- Eine ersetzte Methode muss dieselben Parameter und denselben Rückgabetyp haben wie die geerbte.
- Über eine Variable vom Typ `Wesen` erreicht man nur, was jedes Wesen hat (`w.staerke` geht nicht).
- `SCHREIB(sepp)` gibt `Gegner("Sepp", 100, 30)` aus.
- Um den Speicher kümmert sich OIDA: Ein Objekt wird freigegeben, sobald es niemand mehr braucht.
  Das gilt auch für Objekte, die nur noch **im Kreis aufeinander zeigen** (das Kind auf den Vater,
  der Vater über seine Liste auf das Kind): Die halten einander fest, aber OIDA schaut von Zeit zu
  Zeit nach, findet solche Kreise und räumt sie weg, spätestens am Ende des Programms. Sofort
  freigegeben wird, wenn eine der beiden Richtungen gar nicht erst festhält; dafür gibt es Felder
  mit `SCHWOCH`:

**Felder, die nicht festhalten: `SCHWOCH`.** Ein Kind kennt seine Eltern, die Eltern kennen ihre
Kinder: Hielten beide einander fest, würde keines je freigegeben. Darum sagt man bei einer der
beiden Richtungen `SCHWOCH` dazu. So ein Feld zeigt auf das Objekt, hält es aber nicht fest; ist
das Objekt inzwischen weg, steht im Feld `NIX`.

```
KLASSE Knotn
    nam KETTN
    kinda LISTN VON Knotn = []      # hält die Kinder fest
    voda SCHWOCH Knotn              # zeigt zurück, ohne festzuhalten

    FUNKTIAUN häng_dro(kind Knotn)
        HAU EINE(MEI.kinda, kind) OIDA
        kind.voda = MEI OIDA
    PASST SCHO
PASST SCHO

SOG AU obn = blattl.voda OIDA       # VIELLEICHT Knotn: Den Vater könnte es nicht mehr geben
WENN obn != NIX DAUN
    SCHREIB(obn.nam) OIDA
PASST SCHO
```

- Lesen ergibt immer `VIELLEICHT Klasse`: erst in eine Variable, dann nachschauen (`!= NIX`).
- Am Anfang steht `NIX` drin; beim Anlegen des Objekts gibt man das Feld nicht an. Zuweisen
  geht wie bei jedem Feld: ein Objekt oder `NIX`.
- `SCHWOCH` gibt es nur bei Feldern einer Klasse und nur für Objekte von Klassen (auch
  Schnittstellen), nicht in Strukturen, Listen oder bei Variablen.
- `SCHREIB` zeigt von so einem Feld nur, was dort hängt (`<Knotn>`), nicht den ganzen Inhalt.
- Als Faustregel: Wer wem **gehört**, hält fest (die Liste der Kinder); wer nur **zurückzeigt**
  (Vater, Besitzer, wer zuschaut), ist `SCHWOCH`.

**Was ist es wirklich?** In einer `LISTN VON Wesen` können auch Gegner stecken. Mit `OIS` holt
man sich ein Objekt als das, was es wirklich ist:

```
FIA JEDE w IN olle TUA
    SOG AU gegner = w OIS Gegner OIDA          # VIELLEICHT Gegner: NIX, wenn es keiner ist
    WENN gegner != NIX DAUN
        SCHREIB(gegner.staerke) OIDA           # hier ist es sicher ein Gegner
    PASST SCHO
    WENN w IS A Gegner DAUN ... PASST SCHO     # nur die Frage: WOAHR oder FOISCH
PASST SCHO
```

Weil `OIS` ein `VIELLEICHT` ergibt, kann man nicht vergessen nachzuschauen: Ein Absturz wie bei
einer falschen Umwandlung in anderen Sprachen ist so nicht möglich. Es gilt auch für alles, was
von der Klasse erbt (ein `Dackl` ist ein `Hund`). Bei zwei Klassen, die nichts miteinander zu
tun haben, sagt schon der Compiler, dass das nie zutreffen kann.

**`GHEIM` in einer Klasse:** Ein Feld oder eine Methode mit `GHEIM` davor gehört nur der Klasse
selbst. Von außen und auch aus einer Klasse, die von ihr erbt, kommt man nicht dazu.

```
KLASSE Konto
    inhaba KETTN
    GHEIM stand ZOI = 0

    FUNKTIAUN zoih_ei(betrog ZOI)
        MEI.stand += MEI.prüf(betrog) OIDA
    PASST SCHO

    FUNKTIAUN wia_vü() GIBT ZRUCK ZOI
        GIB ZRUCK MEI.stand OIDA
    PASST SCHO

    GHEIM FUNKTIAUN prüf(betrog ZOI) GIBT ZRUCK ZOI     # negative Beträge zählen nicht
        WENN betrog < 0 DAUN
            GIB ZRUCK 0 OIDA
        PASST SCHO
        GIB ZRUCK betrog OIDA
    PASST SCHO
PASST SCHO

SOG AU k = Konto("Franz") OIDA
k.zoih_ei(50) OIDA
SCHREIB(k.wia_vü()) OIDA        # 50
k.stand = 1000000 OIDA          # Des Föd 'stand' is GHEIM: Do kumman nur de Methodn von 'Konto' söwa dazua.
```

So kann niemand den Kontostand ändern, ohne dass `prüf` gefragt wird. Die Methoden der Klasse
kommen auch an das `GHEIME` eines anderen Objekts derselben Klasse (`aundas.stand`).

Ein größeres Beispiel steht in [`beispiele/arena.oida`](beispiele/arena.oida).

**Eigener Code beim Anlegen: `BEIM BAUN`.** Manchmal reicht es nicht, dass jedes Feld seinen
Wert bekommt: Ein Feld soll aus anderen ausgerechnet oder ein Wert geprüft werden. Dafür gibt es
in der Klasse einen Block, der läuft, sobald ein neues Objekt seine Felder hat:

```
KLASSE Kreis
    radius KOMMAZOI
    flächn KOMMAZOI = 0

    BEIM BAUN
        WENN SÖWA.radius < 0 DAUN
            SÖWA.radius = 0 OIDA
        PASST SCHO
        SÖWA.flächn = SÖWA.radius * SÖWA.radius * 3.14159 OIDA
    PASST SCHO
PASST SCHO

SCHREIB(Kreis(2).flächn) OIDA     # 12.56636
```

Erbt die Klasse, läuft zuerst der Block der Elternklasse, dann der eigene. Werte nimmt der
Block keine; was ein Objekt beim Anlegen braucht, sind seine Felder.

**Was zur Klasse gehört: `GMEINSAM` und `FIX`.** Eine `GMEINSAM FUNKTIAUN` gehört zur Klasse
und nicht zu einem Objekt: Man ruft sie mit dem Namen der Klasse davor auf, und `SÖWA` gibt es
darin nicht. Das passt für alles, was ein Objekt erst macht; an die `GHEIMEN` Felder und
Methoden ihrer Klasse kommt sie wie eine Methode. Ein `FIX` in der Klasse ist ein
fester Wert, der zu ihr gehört:

```
KLASSE Gegner
    FIX HECHSTE_STÄRKN = 100 OIDA

    nam KETTN
    stärkn ZOI

    GMEINSAM FUNKTIAUN boss() GIBT ZRUCK Gegner
        GIB ZRUCK Gegner("Boss", Gegner.HECHSTE_STÄRKN) OIDA
    PASST SCHO

    # Kann schiefgehen: Darum eine Funktion der Klasse und nicht BEIM BAUN.
    GMEINSAM FUNKTIAUN aus_text(text KETTN) GIBT ZRUCK Gegner ODA FEHLA
        SOG AU stärkn = PROBIER ZOI AUS(text) OIDA
        GIB ZRUCK Gegner("Namenlos", stärkn) OIDA
    PASST SCHO
PASST SCHO

SOG AU b = Gegner.boss() OIDA
SCHREIB(b.nam, Gegner.HECHSTE_STÄRKN) OIDA    # Boss 100
```

Auch in den Methoden der Klasse selbst schreibt man den Namen der Klasse davor
(`Gegner.HECHSTE_STÄRKN`). Ein Feld, das sich alle Objekte teilen und das sich ändern lässt,
gibt es absichtlich nicht: In OIDA teilen sich zwei Threads nie einen Wert, und Funktionen sehen
nur, was sie bekommen. Wer so etwas braucht, gibt ein Objekt weiter, das den gemeinsamen Stand hält.

### Schnittstellen

Eine Schnittstelle sagt, was etwas können muss, ohne zu sagen, was es ist. Eine Funktion kann
dann alles annehmen, was das kann, auch Klassen, die sonst nichts miteinander zu tun haben.

```
SCHNITTSTÖ Bella
    FUNKTIAUN bell(wia_oft ZOI) GIBT ZRUCK KETTN       # nur der Kopf, kein Inhalt
    FUNKTIAUN nam() GIBT ZRUCK KETTN
PASST SCHO

KLASSE Hund KAUN Bella                                 # verspricht: Ich hab diese Methoden
    ruaf KETTN
    FUNKTIAUN bell(wia_oft ZOI) GIBT ZRUCK KETTN
        GIB ZRUCK wiederhoi("Wau", wia_oft) OIDA
    PASST SCHO
    FUNKTIAUN nam() GIBT ZRUCK KETTN
        GIB ZRUCK MEI.ruaf OIDA
    PASST SCHO
PASST SCHO

KLASSE Robota KAUN Bella                               # hat mit Hunden nichts zu tun
    ...
PASST SCHO

FUNKTIAUN loss_belln(wer Bella, wia_oft ZOI)           # nimmt Hund, Robota und alles andere, das bellt
    SCHREIB(wer.nam(), wer.bell(wia_oft)) OIDA
PASST SCHO

SOG AU olle LISTN VON Bella = [Hund("Rex"), Robota(7)] OIDA
```

- Hinter `KAUN` können mehrere Schnittstellen stehen: `KLASSE Hund ERBT VON Viech KAUN Bella, Schwimma`.
- Der Compiler prüft, dass die Klasse jede Methode der Schnittstelle hat, mit denselben Werten
  und demselben Ergebnis: `'Stumm' kaun 'Bella' no ned: De Methode 'bell' fehlt.`
- Wer von einer Klasse erbt, die etwas kann, kann es auch; seine eigene Fassung einer Methode zählt.
- An einem Wert vom Typ `Bella` gehen nur die Methoden der Schnittstelle. Was dahintersteckt,
  fragt man wie bei Klassen: `wer IS A Hund`, `wer OIS Hund`, auch quer zu einer anderen
  Schnittstelle (`wer OIS Schwimma`).
- Eine Schnittstelle selbst lässt sich nicht bauen (`Bella()` geht nicht), und Felder hat sie keine.
- `VIELLEICHT Bella`, `LISTN VON Bella`, Felder und Rückgabewerte vom Typ `Bella` gehen wie bei Klassen.

Das ganze Beispiel: [`beispiele/schnittstön.oida`](beispiele/schnittstön.oida).

**Struktur oder Klasse?** Eine Struktur für kleine Werte, die man kopiert (ein Punkt, eine Farbe);
eine Klasse für Dinge, die es einmal gibt und die sich ändern (ein Spieler, ein Gegner), und
überall, wo man erben will.

### Listen

```
SOG AU zahlen = [3, 1, 4] OIDA                  # eine LISTN VON ZOI
SOG AU namen LISTN VON KETTN = [] OIDA          # leer: den Typ dazusagen

HAU EINE(zahlen, 5) OIDA                        # hinten anhängen
zahlen[0] = 30 OIDA                             # gezählt wird ab 0
HAU AUSSE(zahlen, 1) OIDA                       # die Stelle 1 herausnehmen
SCHREIB(zahlen, LÄNGN(zahlen), zahlen[0]) OIDA  # [30, 4, 5] 3 30

FIA JEDE z IN zahlen TUA
    SCHREIB(z) OIDA
PASST SCHO
```

- In einer Liste haben alle Elemente denselben Typ. Der Typ heißt `LISTN VON <typ>`, zum Beispiel
  `LISTN VON Punkt` oder `LISTN VON LISTN VON ZOI`.
- Eine Liste ist ein **Verweis**: Nach `SOG AU b = a OIDA` meinen `a` und `b` dieselbe Liste, und
  eine Funktion, die eine Liste bekommt, ändert das Original.
- Strukturen liegen direkt in der Liste, ohne Umweg. `punkte[0].x = 5 OIDA` ändert das Element.
- In `FIA JEDE` ist die Variable eine Kopie des Elements. Wer Elemente ändern will, zählt mit
  `FIA i VON 0 BIS LÄNGN(liste) - 1` und schreibt `liste[i]`.
- Greift man auf eine Stelle zu, die es nicht gibt, bricht das Programm mit einer Meldung ab.
  Wer das nicht will, gibt einen Ersatz an: `liste[5] ODA HOID 0` ist das Element an der Stelle 5,
  und `0`, wenn es die Stelle nicht gibt. So bricht nichts ab, auch bei einer leeren Liste nicht.
- Um den Speicher kümmert sich OIDA: Eine Liste wird freigegeben, sobald sie niemand mehr braucht.

### Fehlende Werte: VIELLEICHT und NIX

Normalerweise steht in einer Variable immer ein Wert. Soll etwas auch fehlen dürfen, sagt man
das beim Typ dazu: `VIELLEICHT <typ>`. Der fehlende Wert heißt `NIX`.

```
KLASSE Wesen
    name KETTN
    ziel VIELLEICHT Wesen = NIX          # am Anfang hat niemand ein Ziel
PASST SCHO

FUNKTIAUN such(olle LISTN VON Wesen, name KETTN) GIBT ZRUCK VIELLEICHT Wesen
    FIA JEDE w IN olle TUA
        WENN w.name == name DAUN
            GIB ZRUCK w OIDA
        PASST SCHO
    PASST SCHO
    GIB ZRUCK NIX OIDA
PASST SCHO

SOG AU wer = such(olle, "Sepp") OIDA
SCHREIB(wer.name) OIDA                   # geht nicht: 'wer' kunnt NIX sei
WENN wer != NIX DAUN
    SCHREIB(wer.name) OIDA               # hier schon: Es steht fest, dass wer da ist
PASST SCHO
```

Das ist der Unterschied zu `null` in C# oder Java: Was `NIX` sein könnte, lässt der Compiler
nicht verwenden, bevor nachgeschaut wurde. Ein Programm kann also nicht mittendrin abstürzen,
weil etwas fehlt, mit dem niemand gerechnet hat.

- **Nachschauen** geht mit `x != NIX` und `x == NIX`. Der Compiler merkt sich, was daraus folgt:
  im Block von `WENN x != NIX DAUN`, im `SUNST` von `WENN x == NIX DAUN`, nach
  `WENN x == NIX DAUN GIB ZRUCK ... PASST SCHO` (auch mit `HAU OB` oder `WEIDA`), rechts von
  `x != NIX UND ...` und in `SOLONG x != NIX TUA`.
- Weist man der Variable wieder etwas zu, das `NIX` sein kann, muss man neu nachschauen.
- Das gilt auch für **Felder**: Nach `WENN hansi.ziel != NIX DAUN` geht `hansi.ziel.nam`, auch
  über mehrere Stufen (`WENN a.b != NIX UND a.b.c != NIX DAUN`) und mit `SÖWA`. Ein Feld kann
  aber jemand anderer ändern, darum vergisst der Compiler bei Feldern früher, was er weiß:
  - nach jedem Aufruf einer Funktion oder Methode und nach dem Anlegen eines Objekts (dabei
    könnte das Feld geändert werden);
  - nach einer Zuweisung an ein Feld mit demselben Namen, egal an welchem Objekt (zwei
    Variablen können dasselbe Objekt meinen);
  - am Anfang einer Schleife und nach ihr (drinnen kann man neu nachschauen).

  Braucht man den Wert länger, holt man ihn wie bisher in eine Variable:
  `SOG AU z = hansi.ziel OIDA` und dann `WENN z != NIX DAUN`.
- Für eine Stelle in einer Liste (`liste[3]`) und ein Feld mit [`SCHWOCH`](#klassen) gilt das
  nicht: Die holt man immer zuerst in eine Variable.
- **Ersatz angeben:** `wert ODA HOID ersatz` nimmt den Wert, und wenn er fehlt, den Ersatz:
  `SOG AU name = spitznom ODA HOID "neamd" OIDA`.
- Wo `VIELLEICHT ZOI` verlangt ist, passt jede `ZOI` und `NIX`. Umgekehrt nicht.
- `VIELLEICHT` geht mit jedem Typ, auch in Listen (`[hansi, NIX]` ist eine `LISTN VON VIELLEICHT Wesen`).
  Bei Texten, Listen und Objekten kostet es nichts extra.
- `SCHREIB` gibt `NIX` aus, wenn nichts da ist.

Damit geht auch eine Kette, in der jedes Glied auf das nächste zeigt:

```
KLASSE Knoten
    wert ZOI
    naechster VIELLEICHT Knoten
PASST SCHO

SOG AU hier VIELLEICHT Knoten = Knoten(1, Knoten(2, NIX)) OIDA
SOLONG hier != NIX TUA
    SCHREIB(hier.wert) OIDA
    hier = hier.naechster OIDA
PASST SCHO
```

### Fehler: FEHLA und PROBIER

Eine Funktion, bei der etwas schiefgehen kann, sagt das in ihrem Rückgabetyp: `<typ> ODA FEHLA`.
Sie gibt dann entweder den Wert zurück oder einen Fehler mit einer Meldung.

```
FUNKTIAUN teil(a ZOI, b ZOI) GIBT ZRUCK ZOI ODA FEHLA
    WENN b == 0 DAUN
        GIB ZRUCK FEHLA("Durch nix kaun ma ned teilen.") OIDA
    PASST SCHO
    GIB ZRUCK a / b OIDA
PASST SCHO
```

Wer so eine Funktion aufruft, muss sich um den Fehler kümmern; einfach ignorieren lässt der
Compiler nicht zu. Dafür gibt es drei Wege:

```
# 1. Auffangen: der eine Block, wenn es geklappt hat, der andere, wenn nicht.
PROBIER q = teil(10, 0)
    SCHREIB("Ergebnis:", q) OIDA
WONNS SCHIEFGEHT f
    SCHREIB("Na:", f.meldung) OIDA
PASST SCHO

# 2. Einen Ersatz nehmen.
SOG AU q = teil(10, 0) ODA HOID 0 OIDA

# 3. Weitergeben: Geht es schief, hört die Funktion hier auf und gibt denselben Fehler zurück.
FUNKTIAUN hoibe_hoibe(a ZOI, b ZOI) GIBT ZRUCK KETTN ODA FEHLA
    SOG AU q = PROBIER teil(a, b) OIDA
    GIB ZRUCK "jeda kriagt " + KETTN(q) OIDA
PASST SCHO
```

- Es gibt keine Exceptions: Ein Fehler ist ein ganz normaler Rückgabewert. Man sieht am Typ,
  welche Funktion schiefgehen kann, und an jedem Aufruf, was dann passiert.
- Das Weitergeben (`PROBIER` ohne Block) geht nur in einer Funktion, die selbst `... ODA FEHLA`
  zurückgibt, und es steht ganz vorne: `SOG AU x = PROBIER f() OIDA`, `x = PROBIER f() OIDA`,
  `GIB ZRUCK PROBIER f() OIDA` oder allein als `PROBIER f() OIDA`.
- Gibt eine Funktion keinen Wert zurück, kann aber scheitern: `GIBT ZRUCK NIX ODA FEHLA`. Kommt sie
  ohne `GIB ZRUCK FEHLA(...)` ans Ende, hat es geklappt.
- Den Namen hinter `PROBIER` und hinter `WONNS SCHIEFGEHT` kann man weglassen, wenn man den Wert
  oder den Fehler nicht braucht.
- Ein `FEHLA` hat ein Feld: `f.meldung`. Dazu kann er eine Art haben (siehe gleich).
- Aus einem Text eine Zahl machen, ohne dass das Programm bei `"abc"` abbricht:
  `ZOI AUS(text)` und `KOMMAZOI AUS(text)` geben `ZOI ODA FEHLA` bzw. `KOMMAZOI ODA FEHLA` zurück.

Ein Beispiel mit beidem steht in [`beispiele/loga.oida`](beispiele/loga.oida).

**Arten von Fehlern.** Wer einen Fehler auffängt, will oft wissen, *was* schiefgegangen ist, ohne
die Meldung zu zerlegen. Dafür bekommt ein Fehler eine Art: einen Wert aus einer
[Aufzählung](#aufzählungen), die man selbst anlegt.

```
AUFZÖHLUNG DateiFehla
    NED_DO, KA_ZUGRIFF, Z_GROSS
PASST SCHO

FUNKTIAUN hol_datei(pfad KETTN) GIBT ZRUCK KETTN ODA FEHLA
    WENN pfad == "geheim.txt" DAUN
        GIB ZRUCK FEHLA("Do derfst ned eine: " + pfad, DateiFehla.KA_ZUGRIFF) OIDA
    PASST SCHO
    ...
PASST SCHO

PROBIER inhalt = hol_datei("geheim.txt")
    SCHREIB(inhalt) OIDA
WONNS SCHIEFGEHT f
    WENN f IS A DateiFehla.KA_ZUGRIFF DAUN          # genau diese Art?
        SCHREIB("Frog wen, der eine derf.") OIDA
    SUNST WENN f IS A DateiFehla DAUN               # irgendeine Art aus dieser Aufzählung?
        SCHREIB("Wos mit da Datei:", f.meldung) OIDA
    SUNST
        SCHREIB("Wos aundas:", f.meldung) OIDA
    PASST SCHO
PASST SCHO
```

| Schreibweise | Bedeutung |
|---|---|
| `FEHLA(meldung, DateiFehla.NED_DO)` | ein Fehler mit dieser Art |
| `FEHLA(meldung, aundara_fehla)` | ein Fehler mit neuer Meldung und der Art des anderen (zum Ergänzen: `FEHLA("Beim Lodn: " + f.meldung, f)`) |
| `f IS A DateiFehla.NED_DO` | hat der Fehler genau diese Art? |
| `f IS A DateiFehla` | hat er eine Art aus dieser Aufzählung? |
| `f OIS DateiFehla` | die Art als `VIELLEICHT DateiFehla`, oder `NIX` |

Mit `f OIS DateiFehla` und [`JE NOCHDEM`](#nach-fällen-je-nochdem) prüft der Compiler, dass
keine Art vergessen ist:

```
SOG AU oat = f OIS DateiFehla OIDA
WENN oat != NIX DAUN
    JE NOCHDEM oat
        BEI DateiFehla.NED_DO DAUN ...
        BEI DateiFehla.KA_ZUGRIFF DAUN ...
        BEI DateiFehla.Z_GROSS DAUN ...
    PASST SCHO
PASST SCHO
```

- Die Art geht mit dem Fehler mit: beim Weitergeben mit `PROBIER`, in Listen und Variablen, und
  wenn ihn eine Funktion zurückgibt, die [nebenbei](#nebenbei-mehrere-dinge-gleichzeitig) in
  einem anderen Thread gelaufen ist.
- Ein Fehler hat höchstens eine Art. Ohne Art ist er wie bisher: `f IS A ...` ist dann `FOISCH`,
  `f OIS ...` ist `NIX`.
- Zwei Aufzählungen sind zwei verschiedene Dinge, auch wenn ihre Werte gleich heißen.
- Die Fehler aus der Bibliothek (`lies_datei`, `hol` ...) haben noch keine Arten; `SCHREIB(f)`
  und der Debugger zeigen nur die Meldung.

### Funktionen als Werte

Eine Funktion kann man in eine Variable tun, einer anderen Funktion mitgeben, in eine Liste oder
ein Feld stecken und später aufrufen.

```
FUNKTIAUN doppelt(x ZOI) GIBT ZRUCK ZOI
    GIB ZRUCK x * 2 OIDA
PASST SCHO

FUNKTIAUN zwamoi(f FUNKTIAUN(ZOI) GIBT ZRUCK ZOI, x ZOI) GIBT ZRUCK ZOI
    GIB ZRUCK f(f(x)) OIDA
PASST SCHO

SCHREIB(zwamoi(doppelt, 3)) OIDA                       # 12: eine Funktion mit Namen als Wert
SCHREIB(zwamoi(FUNKTIAUN(x ZOI) => x + 1, 3)) OIDA     # 5: eine Funktion ohne Namen, kurz

SOG AU griaß = FUNKTIAUN(wen KETTN)                    # eine Funktion ohne Namen, mit Block
    SCHREIB("Servas " + wen + "!") OIDA
PASST SCHO OIDA
griaß("Hansi") OIDA
```

- Der **Typ** einer Funktion: `FUNKTIAUN(<typen>) GIBT ZRUCK <typ>`, ohne Rückgabe nur `FUNKTIAUN(<typen>)`.
- **Ohne Namen** gibt es zwei Formen: kurz `FUNKTIAUN(x ZOI) => ausdruck` (was der Ausdruck ergibt,
  kommt zurück; auch `=> SCHREIB(...)` und `=> ziel += wert` gehen) oder mit Block bis `PASST SCHO`.
- Eine Funktion ohne Namen **nimmt mit, was sie von außen braucht**: Variablen und in einer Methode
  auch `SÖWA`. Was sie nur liest, bekommt sie als Kopie in dem Moment, in dem sie entsteht:

  ```
  SOG AU grenz = 3 OIDA
  SOG AU groß = FUNKTIAUN(x ZOI) => x > grenz OIDA
  grenz = 100 OIDA
  SCHREIB(groß(5)) OIDA           # WOAHR: Die Funktion hat ihre eigene 3
  ```

  Zeigt die Kopie auf eine Liste oder ein Objekt, ist das dasselbe wie draußen; was dort geändert
  wird, sehen beide.
- Eine Variable, die sie **ändert**, teilt sie sich mit ihrer Umgebung: Es ist dieselbe Variable,
  und sie lebt so lange, wie jemand sie braucht, auch wenn die Funktion rundherum längst fertig ist.

  ```
  FUNKTIAUN zöhla() GIBT ZRUCK FUNKTIAUN() GIBT ZRUCK ZOI
      SOG AU stand = 0 OIDA
      GIB ZRUCK FUNKTIAUN() GIBT ZRUCK ZOI
          stand += 1 OIDA             # dieselbe Variable wie oben
          GIB ZRUCK stand OIDA
      PASST SCHO OIDA
  PASST SCHO

  SOG AU a = zöhla() OIDA
  SOG AU b = zöhla() OIDA
  SCHREIB(a(), a(), b(), a()) OIDA    # 1 2 1 3: Jeder Zähler hat seinen eigenen Stand

  SOG AU summe = 0 OIDA
  FIA JEDE z IN [3, 9, 4] TUA
      SOG AU dazua_zöhn = FUNKTIAUN() => summe += z OIDA
      dazua_zöhn() OIDA
  PASST SCHO
  SCHREIB(summe) OIDA                 # 16
  ```

  Das gilt für Variablen, die mit `SOG AU` angesagt sind. Ein Parameter oder die Variable einer
  Schleife bleibt eine Kopie; wer so etwas ändern will, legt es vorher in eine eigene Variable.
- Steckt eine Funktion in einem Feld, ruft man sie wie eine Methode auf: `kortn.wirkung(spiela)`.
- Zwei Funktionen kann man nicht vergleichen. `SCHREIB` gibt `<FUNKTIAUN>` aus.

### Vorlagen: VON T

Manches ist für jeden Typ gleich: das erste Element einer Liste, ein Stapel, ein Paar. Dafür
lässt man den Typ offen und gibt ihm einen Namen (üblich: `T`):

```
FUNKTIAUN nur VON T(liste LISTN VON T, passt FUNKTIAUN(T) GIBT ZRUCK JONA) GIBT ZRUCK LISTN VON T
    SOG AU aus LISTN VON T = [] OIDA
    FIA JEDE x IN liste TUA
        WENN passt(x) DAUN
            HAU EINE(aus, x) OIDA
        PASST SCHO
    PASST SCHO
    GIB ZRUCK aus OIDA
PASST SCHO

SCHREIB(nur([4, 9, 2], FUNKTIAUN(z ZOI) => z > 3)) OIDA                        # [4, 9]
SCHREIB(nur(["Sepp", "Hansi"], FUNKTIAUN(n KETTN) => LÄNGN(n) == 4)) OIDA      # ["Sepp"]
```

Beim Aufruf einer solchen Funktion liest OIDA aus den Werten ab, wofür `T` steht. Dasselbe gibt es
für Klassen und Strukturen; mehrere offene Typen trennt `UND`:

```
KLASSE Stopl VON T
    drin LISTN VON T = []

    FUNKTIAUN drauf(wos T)
        HAU EINE(SÖWA.drin, wos) OIDA
    PASST SCHO
PASST SCHO

STRUKTUR Paar VON A UND B
    ans A
    zwa B
PASST SCHO

SOG AU zoin = Stopl VON ZOI() OIDA             # der Typ steht dabei
zoin.drauf(5) OIDA
SOG AU p = Paar("Hansi", 17) OIDA              # ein Paar VON KETTN UND ZOI: aus den Werten abgelesen
SOG AU olle LISTN VON Paar VON KETTN UND ZOI = [p] OIDA
```

- `Stopl VON ZOI` und `Stopl VON KETTN` sind zwei verschiedene Typen; der eine passt nicht, wo der
  andere verlangt ist.
- Lässt sich der Typ nicht aus den Werten ablesen (wie bei `Stopl()`), schreibt man ihn dazu.
- Eine Vorlage wird für jeden Typ, mit dem sie verwendet wird, einmal übersetzt und dabei
  geprüft. Ob etwa `a < b` mit dem Typ geht, zeigt sich also erst beim Verwenden; die Meldung
  sagt dann dazu, bei welcher Fassung (`bei 'größtes VON Punkt'`). Der Vorteil: In einer Vorlage
  geht alles, was der Typ kann, und sie ist so schnell wie von Hand für diesen Typ geschrieben.
- Eine Klasse mit `VON` kann nicht erben und nicht vererbt werden.
- **Was der Typ können muss,** kann man dazusagen: `VON T IS A Bella` nimmt für `T` nur Klassen,
  die die [Schnittstelle](#schnittstellen) `Bella` können (oder `Bella` selbst).

  ```
  FUNKTIAUN de_lautn VON T IS A Bella(olle LISTN VON T) GIBT ZRUCK LISTN VON T
      ...  ana.bell()  ...
  PASST SCHO

  KLASSE Zwinga VON T IS A Bella
      drin LISTN VON T = []
  PASST SCHO

  STRUKTUR Paarl VON A IS A Bella UND B        # nur A muss bellen können
  ```

  Passt der Typ nicht, sagt es der Compiler dort, wo die Vorlage verwendet wird (`Bei 'de_lautn'
  muass T 'Bella' kenna, oba a Katz kaun des ned`), und nicht erst an einer Zeile mitten in der
  Vorlage. Anders als mit einem Parameter vom Typ `LISTN VON Bella` behält die Funktion dabei den
  genauen Typ: Aus einer `LISTN VON Hund` kommt wieder eine `LISTN VON Hund` heraus.
- Drei Bedingungen kennt die Sprache selbst, ohne dass es dafür eine Schnittstelle braucht:

  | Bedingung | Was der Typ sein muss |
  |---|---|
  | `VON T IS A Rechnzoi` | eine Zahl: `ZOI` oder `KOMMAZOI` |
  | `VON T IS A Vagleichboa` | etwas, das sich mit `<` vergleichen lässt: Zahlen, Texte und alles, wofür es ein [eigenes `<`](#mehrere-fassungen-und-eigene-rechenzeichen) gibt |
  | `VON T IS A Schlissl` | etwas, das Schlüssel in einem [Verzeichnis](#verzeichnis) sein kann |

  ```
  FUNKTIAUN greßa VON T IS A Vagleichboa(a T, b T) GIBT ZRUCK T
      WENN a < b DAUN
          GIB ZRUCK b OIDA
      PASST SCHO
      GIB ZRUCK a OIDA
  PASST SCHO

  SCHREIB(greßa(3, 7), greßa("Apfl", "Birn")) OIDA     # 7 Birn
  SCHREIB(greßa(WOAHR, FOISCH)) OIDA                   # Fehler beim Übersetzen: a JONA is des ned
  ```

  So sind in der Bibliothek `klanstes`, `größtes`, `gordnet` und `klemm` angesagt, und `Menge`
  nimmt nur, was Schlüssel sein kann.
- Eine Klasse mit `VON` kann [Schnittstellen](#schnittstellen) versprechen wie jede andere:
  `KLASSE Stapl VON T KAUN Zöhboa`. Ob sie es hält, prüft der Compiler für jede Fassung, die
  verwendet wird (`Stapl VON ZOI`, `Stapl VON KETTN`).
- Eine Funktion mit `VON` kann man nicht als Wert verwenden; man packt den Aufruf in eine Funktion ohne Namen.

### Verzeichnis

Ein `VAZEICHNIS` merkt sich zu einem Schlüssel einen Wert. Der Schlüssel ist meistens eine `ZOI`
oder eine `KETTN`, der Wert kann alles sein.

```
SOG AU oida_von = VAZEICHNIS VON KETTN UND ZOI() OIDA      # Schlüssel KETTN, Wert ZOI; am Anfang leer
oida_von["Hansi"] = 17 OIDA
oida_von["Sepp"] = 40 OIDA
oida_von["Hansi"] = 18 OIDA                                 # ersetzt den alten Wert

SCHREIB(oida_von["Hansi"], oida_von["Resi"]) OIDA           # 18 NIX
SCHREIB(oida_von["Resi"] ODA HOID 0) OIDA                   # 0
FIA JEDE name IN oida_von TUA                               # geht die Schlüssel durch
    SCHREIB(name, oida_von[name] ODA HOID 0) OIDA
PASST SCHO
HAU AUSSE(oida_von, "Sepp") OIDA
SCHREIB(oida_von, LÄNGN(oida_von)) OIDA                     # {"Hansi": 18} 1
```

- Lesen gibt `VIELLEICHT <wert>` zurück, weil es den Schlüssel nicht geben muss: Man schaut nach
  (`!= NIX`) oder gibt einen Ersatz an (`ODA HOID`). Zählen geht so:
  `wia_oft[wort] = (wia_oft[wort] ODA HOID 0) + 1 OIDA`.
- Die Schlüssel bleiben in der Reihenfolge, in der sie dazugekommen sind.
- Wie eine Liste ist ein Verzeichnis ein **Verweis**: Zwei Variablen können dasselbe meinen.
- `FIA JEDE` geht über die Schlüssel, wie sie am Anfang der Schleife waren; man darf in der
  Schleife also Einträge herausnehmen.
- `HAU AUSSE` bei einem Schlüssel, den es nicht gibt, tut nichts.
- **Als Schlüssel** geht jeder Wert, der für sich selbst steht: `ZOI`, `KETTN`, `KOMMAZOI`, `JONA`,
  eine `STRUKTUR`, ein [Tupel](#tupel), eine [Aufzählung](#aufzählungen) ohne Daten und Listen
  davon. Gleich ist, was gleich aussieht: `Punkt(1, 2)` findet, was unter `Punkt(1, 2)` abgelegt
  wurde.

  ```
  SOG AU föd = VAZEICHNIS VON (ZOI, ZOI) UND KETTN() OIDA    # ein Spielfeld: (Zeile, Spalte) -> Stein
  föd[(0, 0)] = "X" OIDA
  föd[(1, 1)] = "O" OIDA
  SCHREIB(föd[(1, 1)] ODA HOID ".", föd[(2, 2)] ODA HOID ".") OIDA    # O .
  SCHREIB(föd) OIDA                                           # {(0, 0): "X", (1, 1): "O"}
  ```

  Ein Objekt einer Klasse, eine Funktion oder ein Verzeichnis geht nicht als Schlüssel. Schlüssel,
  die weder Zahl noch Text sind, kosten bei jedem Zugriff etwas mehr: Sie werden dafür in einen
  Text umgerechnet.

**Mengen: `BRAUCH mengen OIDA`.** Eine `Menge` merkt sich Werte, jeden nur einmal:

```
BRAUCH mengen OIDA

SOG AU gsehn = Menge VON KETTN() OIDA
gsehn.eine("Mitzi") OIDA
gsehn.eine("Sepp") OIDA
gsehn.eine("Mitzi") OIDA                                # ist schon drin
SCHREIB(gsehn.hot("Mitzi"), gsehn.wia_vü(), gsehn.olle()) OIDA    # WOAHR 2 ["Mitzi", "Sepp"]

SOG AU ohne_doppelte = menge_aus([3, 1, 3, 2, 1]).olle() OIDA     # [3, 1, 2]
```

| Methode oder Funktion | Was sie tut |
|---|---|
| `m.eine(wert)` | tut den Wert hinein; sagt, ob er neu war |
| `m.hot(wert)` | ist er dabei? |
| `m.ausse(wert)` | nimmt ihn heraus; sagt, ob er dabei war |
| `m.wia_vü()`, `m.olle()`, `m.kopie()` | Anzahl, alle Werte als Liste (in der Reihenfolge, in der sie kamen), eine neue Menge mit denselben Werten |
| `menge_aus(liste)` | eine Menge mit den Werten der Liste |
| `vereint(a, b)`, `beides(a, b)`, `ohne(a, b)` | was in einer von beiden ist, was in beiden ist, was nur in `a` ist |

In eine Menge geht, was auch Schlüssel sein kann. Sie ist eine Klasse aus der Bibliothek, gebaut
auf einem Verzeichnis.

Ein Beispiel mit allem aus diesem und den zwei Abschnitten davor: [`beispiele/woatzöhla.oida`](beispiele/woatzöhla.oida).

### Ausgabe

```
SCHREIB("Summe:", 5050, 3.5, WOAHR) OIDA    # Summe: 5050 3.5 WOAHR
SCHREIB([1, 2], Punkt(1, 2)) OIDA           # [1, 2] Punkt(1.0, 2.0)
```

`SCHREIB` nimmt beliebig viele Werte, schreibt sie mit Leerzeichen dazwischen und macht eine neue Zeile.
Listen und Strukturen werden so ausgegeben, wie man sie hinschreibt.

### Texte mit eingesetzten Werten

Mit einem `$` vor dem Text setzt man Werte direkt hinein, statt sie mit `+` und `KETTN(...)`
zusammenzuhängen:

```
SOG AU nam = "Hansi" OIDA
SOG AU punkte = 1200 OIDA
SOG AU preis = 3.14159 OIDA

SCHREIB($"Servas {nam}, du host {punkte} Punkte!") OIDA     # Servas Hansi, du host 1200 Punkte!
SCHREIB($"Des mocht {preis:2} Euro.") OIDA                  # Des mocht 3.14 Euro.
SCHREIB($"Doppet: {punkte * 2}, vü? {punkte > 1000}") OIDA  # Doppet: 2400, vü? WOAHR
```

- In den geschweiften Klammern steht ein beliebiger Ausdruck: Rechnungen, Felder (`{p.x}`),
  Listenstellen, Aufrufe (`{LÄNGN(sochn)}`), auch wieder ein Text mit `$`.
- `{wert:2}` schreibt eine Zahl mit genau zwei Kommastellen (gerundet). Dasselbe als Funktion:
  `AUF STÖN(preis, 2)` ist `"3.14"`.
- Eine geschweifte Klammer selbst schreibt man doppelt: `$"{{so}}"` ist `{so}`.
- Es geht jeder Wert: Zahlen, Texte und `JONA` wie sie sind; eine Struktur, Liste, ein
  Verzeichnis, Objekt oder eine Aufzählung so, wie `SCHREIB` sie ausgibt
  (`$"{p}"` ist `Paar(1, "zwa")`, `$"{l}"` ist `[1, 2, 3]`).
- Ein Text ohne `$` bleibt, wie er ist: `"{nix}"` ist genau das.

Das Ergebnis ist ein gewöhnlicher Text (`KETTN`). Der Compiler macht daraus dasselbe, was man
sonst von Hand schriebe: `"Servas " + KETTN(nam) + ...`.

Ein Beispiel damit: [`beispiele/kassa.oida`](beispiele/kassa.oida).

**Texte mit `@` davor** nehmen jedes Zeichen so, wie es dasteht: Der Rückstrich bedeutet darin
nichts Besonderes. Das ist für [Muster](#muster-in-texten-reguläre-ausdrücke) und für Pfade von
Windows gedacht:

```
SCHREIB(@"C:\neu\tabelle.txt") OIDA      # C:\neu\tabelle.txt  (ohne @ wäre \n ein Zeilenende und \t ein Tabulator)
SOG AU ziffern = @"\d+" OIDA             # statt "\\d+"
```

Ein Anführungszeichen im Text schreibt man, indem man außen das andere nimmt: `@'Er sogt "na"'`.

### Eingabe

```
SOG AU name = LIES("Wia haaßt du? ") OIDA    # zeigt die Frage und wartet auf eine Zeile
SOG AU zeile = LIES() OIDA                   # ohne Frage
```

`LIES` gibt immer einen Text zurück, ohne den Zeilenumbruch. Für eine Zahl: `ZOI(LIES("Oida, wia oid? "))`;
steht dort keine Zahl, bricht das Programm ab. Wer das abfangen will, nimmt `ZOI AUS(...)`
(siehe [Fehler](#fehler-fehla-und-probier)). Ist die Eingabe zu Ende, kommt ein leerer Text.

### Eingebaute Funktionen

Für Texte (gezählt wird ab 0, in Zeichen):

| Funktion                       | Ergebnis                                              | Beispiel                              |
|--------------------------------|-------------------------------------------------------|---------------------------------------|
| `LÄNGN(text)`                  | Anzahl der Zeichen                                    | `LÄNGN("Grüß di")` ist `7`            |
| `STICKL(text, von)`            | das Stück ab der Stelle `von` bis zum Ende            | `STICKL("Servas", 3)` ist `"vas"`     |
| `STICKL(text, von, anzahl)`    | `anzahl` Zeichen ab der Stelle `von`                  | `STICKL("Servas", 0, 3)` ist `"Ser"`  |
| `SUACH(text, gesucht)`         | Stelle des ersten Treffers, oder `-1`                 | `SUACH("Servas", "v")` ist `3`        |
| `SCHREI(text)`                 | in Großbuchstaben                                     | `SCHREI("oida")` ist `"OIDA"`         |
| `FLÜSTER(text)`                | in Kleinbuchstaben                                    | `FLÜSTER("OIDA")` ist `"oida"`        |
| `STUTZ(text)`                  | ohne Leerraum am Anfang und am Ende                   | `STUTZ("  jo  ")` ist `"jo"`          |
| `ERSETZ(text, alt, neu)`       | jedes `alt` durch `neu` ersetzt                       | `ERSETZ("aba", "a", "o")` ist `"obo"` |
| `ZOI AUS(text)`                | die ganze Zahl im Text, als `ZOI ODA FEHLA`           | `ZOI AUS("17") ODA HOID 0` ist `17`   |
| `KOMMAZOI AUS(text)`           | die Kommazahl im Text, als `KOMMAZOI ODA FEHLA`       | `KOMMAZOI AUS("x") ODA HOID 0.0` ist `0.0` |
| `AUF STÖN(zahl, stön)`         | die Zahl als Text mit genau so vielen Kommastellen    | `AUF STÖN(2.5, 0)` ist `"3"`          |

Für Listen:

| Funktion                   | Was sie tut                                        |
|----------------------------|----------------------------------------------------|
| `LÄNGN(liste)`             | Anzahl der Elemente                                |
| `HAU EINE(liste, wert)`    | hängt den Wert hinten an (auch: `DAZUA`)           |
| `HAU AUSSE(liste, stelle)` | nimmt das Element an der Stelle heraus             |
| `LÄNGN(verzeichnis)`       | Anzahl der Einträge                                |
| `HAU AUSSE(verzeichnis, schlüssel)` | nimmt den Eintrag heraus, wenn es ihn gibt |

Zum Rechnen (wo eine `KOMMAZOI` verlangt ist, geht auch eine `ZOI`):

| Funktion                         | Ergebnis                                                  |
|----------------------------------|-----------------------------------------------------------|
| `WURZL(x)`                       | Wurzel, als `KOMMAZOI`                                    |
| `HOCH(x, y)`                     | x hoch y, als `KOMMAZOI`                                  |
| `BETROG(x)`                      | Betrag (ohne Vorzeichen), Typ wie `x`                     |
| `KLANSTA(a, b)`, `GRÖSSTA(a, b)` | die kleinere bzw. größere von zwei Zahlen                 |
| `OBRUNDN(x)`, `AUFRUNDN(x)`      | ab- bzw. aufgerundet, als `KOMMAZOI`                      |
| `RUNDN(x)`                       | gerundet (ab ,5 weg von der Null), als `KOMMAZOI`         |
| `SINUS(x)`, `KOSINUS(x)`         | Winkel im Bogenmaß                                        |
| `WINKL(y, x)`                    | der Winkel zum Punkt (x, y), im Bogenmaß                  |
| `E_HOCH(x)`                      | e hoch x                                                  |
| `PI`                             | die Kreiszahl (ohne Klammern)                             |
| `ZUFOI()`                        | zufällige `KOMMAZOI` von 0 bis unter 1                    |
| `ZUFOI(a, b)`                    | zufällige `ZOI` von `a` bis `b` (beide möglich)           |
| `SOMEN(n)`                       | Startwert für den Zufall: danach kommt immer dieselbe Folge |

Die gerundeten Werte sind Kommazahlen; für eine ganze Zahl nimmt man `ZOI(RUNDN(x))`.

Die Namen dieser Funktionen gelten nur mit Klammer. Eine Variable darf also `winkl` oder `hoch` heißen.

Greift man bei `STICKL` über den Text hinaus, bricht das Programm mit einer Meldung ab.

Dazu kommen `OIS JSON(wert)`, `OIS SCHEES JSON(wert)` und `AUS JSON VON Typ(text)`: siehe [JSON](#json).

### Mehrere Dateien: BRAUCH

Ein größeres Programm verteilt man auf mehrere Dateien. `BRAUCH` holt Funktionen, Klassen und
Strukturen aus einer anderen Datei dazu:

```
# spui.oida
BRAUCH "gegner.oida" OIDA          # eine eigene Datei, vom Ordner dieser Datei aus gesucht
BRAUCH "teile/kortn" OIDA          # die Endung .oida darf fehlen
BRAUCH listen OIDA                 # ohne Anführungszeichen: ein Teil der mitgelieferten Bibliothek

SOG AU g = Gegner("Sepp") OIDA     # Gegner steht in gegner.oida
```

Übersetzt wird nur die eine Datei (`oida spui.oida`); den Rest holt der Compiler selbst. Heraus
kommt wie immer eine einzige `.exe`.

- `BRAUCH` steht ganz außen, am besten ganz oben.
- In einer dazugeholten Datei stehen nur `FUNKTIAUN`, `KLASSE`, `STRUKTUR` und weitere `BRAUCH`.
  Was gleich laufen soll, steht in der Datei, die übersetzt wird.
- Alles gilt im ganzen Programm, egal aus welcher Datei es kommt und in welcher Reihenfolge.
  Zwei Funktionen (oder Klassen) mit demselben Namen gehen deshalb nicht, auch nicht in
  verschiedenen Dateien.
- Jede Datei zählt nur einmal, auch wenn mehrere sie brauchen oder zwei sich gegenseitig.
- Steckt ein Fehler in einer dazugeholten Datei, nennt die Meldung diese Datei und die Zeile dort.

#### Ordnung halten: GHEIM und Namensräume

Je größer ein Programm wird, desto eher kommen sich Namen in die Quere. Dagegen gibt es zwei Dinge.

**`GHEIM`** vor `FUNKTIAUN`, `KLASSE`, `STRUKTUR`, `AUFZÖHLUNG` oder `FIX` heißt: Das gilt nur in
dieser Datei. Eine andere Datei sieht es nicht und kann denselben Namen für etwas Eigenes nehmen.

```
# wüafl.oida
GHEIM FIX SEITN = 6 OIDA

GHEIM FUNKTIAUN ans(seitn ZOI) GIBT ZRUCK ZOI      # nur für diese Datei
    GIB ZRUCK ZUFOI(1, seitn) OIDA
PASST SCHO

FUNKTIAUN wuaf() GIBT ZRUCK ZOI                    # für alle
    GIB ZRUCK ans(SEITN) OIDA
PASST SCHO
```

**Ein Namensraum:** `BRAUCH "datei.oida" OIS name` holt eine Datei so dazu, dass alles von dort
den Namen davor braucht:

```
BRAUCH "wüafl.oida" OIS w OIDA
BRAUCH mathe OIS m OIDA                 # geht auch mit der Bibliothek

FUNKTIAUN wuaf() GIBT ZRUCK KETTN       # eine eigene Funktion mit demselben Namen: kein Streit
    GIB ZRUCK "mei eigana Wuaf" OIDA
PASST SCHO

SCHREIB(wuaf(), w.wuaf(), m.klemm(15, 0, 10)) OIDA
SOG AU e w.Ergebnis = w.mehrmois(3) OIDA           # auch Typen: w.Ergebnis, w.Glück.PECH
```

- Der Name hinter `OIS` gilt nur in der Datei, in der das `BRAUCH` steht. Jede Datei kann sich
  ihren eigenen aussuchen.
- Wird dieselbe Datei irgendwo im Programm auch ohne `OIS` dazugeholt, gelten ihre Namen wie
  bisher überall; `w.wuaf()` und `wuaf()` sind dann dasselbe.
- An das `GHEIME` einer Datei kommt man auch mit dem Namen davor nicht:
  `In wüafl.oida gibt's 'ans', oba des is durt GHEIM.`
- Vergisst man den Namen davor, sagt die Meldung, wo es die Funktion gibt.
- Ein Namensraum sollte nicht so heißen wie eine Variable in derselben Datei.

#### Pakete: Bibliotheken von anderen holen

Ein Paket ist eine Bibliothek, die jemand auf GitHub gelegt hat. `oida hol` holt sie in den
Ordner `pakete` neben dem eigenen Programm:

```
oida suach würfel                       # im Verzeichnis der Pakete suchen
oida hol wuerfel                        # ein Paket aus dem Verzeichnis holen
```

```
BRAUCH "wuerfel" OIS w OIDA             # nur der Name, kein Pfad
SCHREIB(w.wuaf(), w.mehrmois(3), w.münze()) OIDA
```

**Das Verzeichnis** liegt im Repository [`lelewithheart/oida-pakete`](https://github.com/lelewithheart/oida-pakete):
eine Liste von Paketen mit kurzen Namen. Wer ein eigenes Paket dazu haben will, schickt dort
einen Pull Request mit einer Zeile mehr. Ein Paket muss aber nicht im Verzeichnis stehen:
`oida hol wer/paket` holt jedes öffentliche Repository auf GitHub. Das Paket
[`oida-wuerfel`](https://github.com/lelewithheart/oida-wuerfel) gibt es wirklich: ein kleines
Beispiel zum Ausprobieren und zum Abschauen, wie ein Paket aufgebaut ist.

| Befehl | was er tut |
|---|---|
| `oida suach wort` | sucht im Verzeichnis (ohne Wort: zeigt alles) |
| `oida hol name` | holt das Paket mit diesem Namen aus dem Verzeichnis |
| `oida hol wer/paket` | holt das Paket von GitHub (die neueste Version) nach `pakete/paket` und trägt es in `pakete.txt` ein |
| `oida hol wer/paket@^1.2` | eine Version, die zu 1.2 passt (siehe unten); geht auch mit einem Namen: `oida hol wuerfel@^1` |
| `oida hol wer/paket@v1.2` | einen bestimmten Stand: eine Marke, einen Zweig oder einen Commit |
| `oida hol wer/paket --ois nom` | legt es unter einem anderen Namen ab |
| `oida hol ../ordner` | nimmt einen Ordner am eigenen Rechner als Paket (zum Ausprobieren) |
| `oida hol` | holt alles aus `pakete.txt` wieder, genau so wie beim letzten Mal |
| `oida hol --neich` | dasselbe, aber jeweils mit der neuesten Version, die passt |

**Versionen** sind Marken (Git-Tags) wie `v1.2.0`: drei Zahlen, und wer etwas ändert, das alte
Programme nicht mehr verstehen, erhöht die erste. Was man verlangen kann:

| hinter `@` | heißt |
|---|---|
| `^1.2` | ab 1.2, bis unter 2.0 (bei `^0.3`: bis unter 0.4); das Übliche |
| `~1.2` | ab 1.2, bis unter 1.3: nur Ausbesserungen |
| `>=1.2` | ab 1.2, egal wie neu |
| `1.2.3` oder `v1.2.3` | genau diese |
| `*` | irgendeine, die neueste |

Ohne `@` kommt die neueste fertige Version, und in `pakete.txt` steht dann `@^1.2` (zu dem, was
geholt wurde) samt der Marke selbst. Vorabversionen (`v2.0.0-beta`) gibt es nur, wenn man sie
ausdrücklich verlangt. Hat ein Repository gar keine Marken, kommt sein neuester Stand.

- **Was ein Paket ist:** ein Ordner (auf GitHub: ein Repository), in dem `paket.oida` liegt oder
  eine Datei, die so heißt wie das Paket (`wüafl.oida`). Mit dieser Datei fängt es an; weitere
  Dateien holt sie selbst mit `BRAUCH` dazu. Wer ein eigenes Paket machen will, braucht also
  nur ein öffentliches Repository mit so einer Datei.
- **`pakete.txt`** ist die Liste der Pakete eines Programms, mit dem Stand, der geholt wurde,
  und einer Prüfsumme über den Inhalt:

  ```
  wuerfel = lelewithheart/oida-wuerfel@^1.0 v1.0 sha256:bdcd7a63...
  ```

  Wer das Programm weitergibt, gibt die Liste mit (der Ordner `pakete` muss nicht mit);
  `oida hol` ohne etwas dahinter holt genau diese Stände wieder, auch wenn es inzwischen
  neuere gibt. Hat sich ein Paket unter derselben Marke geändert, wird es nicht genommen:
  `Des Paket 'wüafl' is nimma desöwe wia beim letztn Moi.` Erst `oida hol --neich` sucht die
  neueste passende Version.
- Braucht ein Paket selbst andere Pakete (es hat eine eigene `pakete.txt`), werden die mitgeholt.
  Ist eines davon schon da, bleibt es; passt seine Version nicht zu dem, was das andere Paket
  verlangt, steht ein Hinweis da (`Obacht: 'bericht' wü 'tabelle' in ^2.0, do is oba v1.4.0.`).
- Ganz oder gar nicht: Erst wenn alles geholt und geprüft ist, kommt es in den Ordner `pakete`
  und in die Liste. Geht vorher etwas schief, bleibt beides, wie es war.
- `BRAUCH "name"` sucht zuerst eine Datei `name.oida` daneben, dann einen Ordner `name`, dann
  das Paket `pakete/name`.
- Zum Holen werden `curl` und `tar` verwendet, die bei Windows 10 und 11 und bei Linux dabei sind.
  Welche Versionen es gibt, fragt `oida hol` GitHub so wie `git` es tut (ohne Konto, ohne Grenze).
- Hat ein Paket einen Bindestrich im Namen, nimmt man hinter `OIS` einen anderen Namen: ein
  Bindestrich geht dort nicht.

**Vorsicht:** Ein Paket ist fremder Code, der Teil des eigenen Programms wird und alles darf,
was das Programm darf. Hol nur Pakete von Leuten, denen du traust, und schau hinein.

### C-Bibliotheken aufrufen: VON DRAUSSN

Was es für C schon gibt (und das ist fast alles: SQLite, SDL, die Funktionen von Windows und
Linux selbst), lässt sich aus OIDA aufrufen. Man sagt die Funktion an, wie sie in C heißt und
was sie nimmt, und woher sie kommt:

```
# Diese Bibliothek kommt beim Zusammenbauen dazu. SQLite heißt bei Windows anders als bei Linux:
BRAUCH VON DRAUSSN "windows:winsqlite3" OIDA
BRAUCH VON DRAUSSN "linux:sqlite3" OIDA

# in C: const char *sqlite3_libversion(void);
FUNKTIAUN sqlite_fassung() GIBT ZRUCK KETTN VON DRAUSSN "sqlite3_libversion" OIDA

SCHREIB(sqlite_fassung()) OIDA           # 3.46.1
```

Die Funktion hat keinen Rumpf: Hinter `VON DRAUSSN` steht ihr Name in C. In OIDA heißt sie, wie
man will, und wird aufgerufen wie jede andere (auch mit [Vorgaben und Namen](#vorgaben-und-werte-mit-namen)).

**Die Typen.** Im Kopf so einer Funktion stehen die Typen so, wie C sie haben will:

| Im Kopf | In C | In OIDA ist der Wert |
|---|---|---|
| `ZOI` | `long long`, `int64_t`, `size_t` (64 Bit) | eine `ZOI` |
| `ZOI32` | `int`, `int32_t`, `unsigned` (32 Bit) | eine `ZOI`; was nicht hineinpasst, fällt oben weg |
| `KOMMAZOI` | `double` | eine `KOMMAZOI` |
| `KOMMAZOI32` | `float` | eine `KOMMAZOI` |
| `JONA` | `bool` | ein `JONA` |
| `KETTN` | `const char *` (Bytes mit einer 0 am Ende) | eine `KETTN` |
| `ZEIGA` | jede Adresse: `void *`, `sqlite3 *`, `int *` ... | eine `ZOI` (0 ist "keine") |
| nichts hinter `GIBT ZRUCK` | `void` | |

`ZEIGA` gibt es nur im Kopf einer Funktion `VON DRAUSSN`. Was so eine Funktion als `ZOI32` oder
`KOMMAZOI32` nimmt und zurückgibt, ist in OIDA eine `ZOI` oder `KOMMAZOI` (anders als bei den
[kleinen Zahlentypen](#typen) in Variablen und Listen, die ihren Platz wirklich so belegen).

- Ein Text als Parameter wird für den Aufruf kopiert (mit einer 0 am Ende) und danach wieder
  freigegeben. Braucht C ihn länger, holt man ihm eigenen Speicher: `c_text(text)` (siehe unten).
- Ein Text als Rückgabe wird in einen neuen Text von OIDA kopiert; das Original gehört weiter
  der Bibliothek. Gibt C keine Adresse zurück (null), kommt bei `GIBT ZRUCK KETTN` der leere Text
  heraus und bei `GIBT ZRUCK VIELLEICHT KETTN` `NIX`.
- `long` ist unter Windows 32 Bit breit (`ZOI32`) und unter Linux 64 (`ZOI`).

**Woher die Funktion kommt.** `BRAUCH VON DRAUSSN "..." OIDA` steht ganz außen, am besten oben:

| Angabe | Was dazukommt |
|---|---|
| `"user32"`, `"sqlite3"`, `"m"` | eine Bibliothek, die der Linker unter diesem Namen sucht |
| `"hüf.c"` | eine C-Datei neben dem Programm: Sie wird mit übersetzt |
| `"lib/foo.dll"`, `"foo.so"`, `"foo.a"`, `"foo.lib"`, `"foo.o"` | genau diese Datei, gesucht neben der Datei, in der die Zeile steht |
| `"windows:winmm"`, `"linux:asound"` | nur auf diesem System; auf dem anderen zählt die Zeile nicht |

Was in der C-Bibliothek des Systems steckt (`strlen`, `getenv`, `pow` ...), braucht keine solche
Zeile. Unter Windows findet OIDA auch die DLLs von Windows selbst (`"winsqlite3"`), unter Linux
auch eine Bibliothek, von der nur die Fassung mit Nummer installiert ist (`libsqlite3.so.0`).
Eine DLL, die nicht zum System gehört, muss beim Laufen neben der `.exe` liegen.

**Speicher für C: `BRAUCH speicha OIDA`.** Viele C-Funktionen wollen eine Adresse, an die sie
etwas schreiben, oder geben eine zurück, an der etwas steht:

```
BRAUCH speicha OIDA
BRAUCH VON DRAUSSN "windows:winsqlite3" OIDA
BRAUCH VON DRAUSSN "linux:sqlite3" OIDA

# in C: int sqlite3_open(const char *datei, sqlite3 **wohin);  int sqlite3_close(sqlite3 *db);
FUNKTIAUN sqlite_auf(datei KETTN, wohin ZEIGA) GIBT ZRUCK ZOI32 VON DRAUSSN "sqlite3_open" OIDA
FUNKTIAUN sqlite_zua(db ZEIGA) GIBT ZRUCK ZOI32 VON DRAUSSN "sqlite3_close" OIDA

SOG AU plotz = hol_speicha(8) OIDA          # 8 Bytes: Platz für eine Adresse
WENN sqlite_auf("daten.db", plotz) == 0 DAUN
    SOG AU db = lies_adress(plotz) OIDA     # die Adresse, die C hineingeschrieben hat
    SCHREIB("offn") OIDA
    sqlite_zua(db) OIDA
PASST SCHO
gib_frei(plotz) OIDA
```

| Funktion | Was sie tut |
|---|---|
| `hol_speicha(bytes)` | so viele Bytes, alle 0; die Adresse davon |
| `gib_frei(adress)` | gibt Speicher wieder her (auch solchen, den C mit `malloc` geholt hat) |
| `lies_zoi(adress)`, `schreib_zoi(adress, wert)` | 8 Bytes (`long long`) |
| `lies_zoi32`, `lies_zoi16`, `lies_byte` und `schreib_...` | 4, 2 und 1 Byte; `lies_zoi32(a, vuazeichn: FOISCH)` liest ohne Vorzeichen |
| `lies_kommazoi`, `lies_kommazoi32` und `schreib_...` | `double` und `float` |
| `lies_adress(adress)`, `schreib_adress(adress, wert)` | eine Adresse, die an einer Adresse steht |
| `lies_text(adress)` | der Text bis zur ersten 0 |
| `lies_text_bytes(adress, wia_vü)` | genau so viele Bytes als Text |
| `c_text(text)` | der Text als eigener Speicher für C; wieder hergeben mit `gib_frei` |

Mit einer Adresse rechnet man wie mit jeder `ZOI`: Das dritte `int` in einem Speicher steht bei
`adress + 2 * 4`.

**Worauf man aufpassen muss.** Hier prüft niemand mehr mit. Stimmt der Kopf nicht mit der
C-Funktion überein, liest man an einer falschen Adresse oder gibt Speicher zweimal frei, stürzt
das Programm ab oder rechnet falsch, ohne Meldung von OIDA. Die Sicherheiten der Sprache (`NIX`,
`FEHLA`, geprüfte Stellen in Listen) gelten bis zur Grenze zu C und nicht dahinter. Am besten
packt man die C-Funktionen in eine eigene Datei und gibt nach außen nur gewöhnliche
OIDA-Funktionen weiter (die angesagten C-Funktionen mit [`GHEIM`](#ordnung-halten-gheim-und-namensräume)).

Noch nicht: Funktionen, die C zurückruft (Callbacks), Strukturen als Wert (nur über ihre
Adresse), Funktionen mit beliebig vielen Werten wie `printf`, und Zahlen mit 8 oder 16 Bit als
Parameter.

Ein Beispiel mit einer eigenen C-Datei: [`beispiele/draussn.oida`](beispiele/draussn.oida) und
[`beispiele/draussn.c`](beispiele/draussn.c).

### Tests: prüfen, ob das Programm tut, was es soll

Ein Test ist ein Block mit einem Namen, in dem steht, was herauskommen muss:

```
BRAUCH listen OIDA

FUNKTIAUN schnitt(zoin LISTN VON ZOI) GIBT ZRUCK KOMMAZOI
    GIB ZRUCK KOMMAZOI(summe(zoin)) / KOMMAZOI(LÄNGN(zoin) + 1) OIDA    # da steckt ein Fehler
PASST SCHO

TESTFOI "Summe von drei Zoin"
    ERWOAT(summe([1, 2, 3]) == 6) OIDA
    ERWOAT(summe([]) == 0) OIDA
PASST SCHO

TESTFOI "Durchschnitt"
    ERWOAT(schnitt([2, 4]) == 3.0) OIDA
PASST SCHO
```

`oida test` lässt die Tests laufen und sagt bei jedem, ob er gepasst hat. Stimmt eine Erwartung
nicht, stehen die Zeile, die Bedingung und die beiden Werte da:

```
> oida test rechnen.oida
rechnen.oida:
  passt   Summe von drei Zoin
  FOISCH  Durchschnitt (Zeile 13)
          erwoat: schnitt([2, 4]) == 3.0
          woa:    2.0 == 3.0
1 von 2 Tests passn.
```

| Befehl | was er tut |
|---|---|
| `oida test datei.oida` | die Tests aus dieser Datei (auch mehrere Dateien hintereinander) |
| `oida test` | alle Dateien im Ordner und darunter, in denen ein `TESTFOI` steht |

Der Befehl hört mit 0 auf, wenn alles gepasst hat, sonst mit 1. In VS Code: **Strg+Umschalt+T**.

- **Wo Tests stehen:** überall ganz außen, gleich neben dem, was sie prüfen, oder in einer
  eigenen Datei. Im fertigen Programm sind sie nicht drin: `oida datei.oida` lässt sie weg (geprüft
  werden sie trotzdem, ein Tippfehler in einem Test fällt also gleich auf).
- **Beim Testen läuft das Hauptprogramm nicht**, nur die Tests. Ein Test sieht darum auch keine
  Variablen von dort; er legt an, was er braucht.
- **`ERWOAT(bedingung)`**: Stimmt sie nicht, ist der Test hier zu Ende und gescheitert; die
  anderen laufen weiter. Bei einem Vergleich (`==`, `!=`, `<` ...) zeigt die Meldung beide
  Seiten; Texte stehen dabei in Anführungszeichen, damit man auch ein Leerzeichen am Rand sieht.
- Nach `ERWOAT(x != NIX)` gilt `x` als da, wie nach einem `WENN` (siehe
  [Fehlende Werte](#fehlende-werte-vielleicht-und-nix)).
- **Fehler:** In einem Test geht `PROBIER`. Kommt dabei ein `FEHLA`, ist der Test gescheitert,
  und die Meldung steht da (`FEHLA: Durch nix geht ned`). Wer prüfen will, *dass* etwas
  schiefgeht, fängt den Fehler auf:

  ```
  TESTFOI "durch nix geht ned"
      PROBIER x = teil_durch(4, 0)
          ERWOAT(FOISCH) OIDA                                   # hierher darf es nicht kommen
      WONNS SCHIEFGEHT f
          ERWOAT(f.meldung == "Durch nix geht ned") OIDA
      PASST SCHO
  PASST SCHO
  ```

- **Bricht ein Test das Programm ab** (eine Stelle, die es in der Liste nicht gibt, durch 0
  geteilt), zählt er als gescheitert, und die Tests danach laufen trotzdem.
- `GIB ZRUCK OIDA` beendet einen Test vorzeitig (er hat dann gepasst).
- Die Tests einer Datei, die mit `BRAUCH` dazukommt, laufen nicht mit: nur, wenn man sie selbst
  testet. `oida test` ohne etwas dahinter lässt geholte Pakete (`pakete/`) aus.
- `ERWOAT` ist nur ein Wort der Sprache, wenn eine Klammer folgt; `TESTFOI` kann kein Name mehr sein.

Ein Beispiel mit Hauptprogramm und Tests in einer Datei: [`beispiele/römisch.oida`](beispiele/römisch.oida).

### Ordnung und Beschreibung: oida format und oida doku

**`oida format`** bringt eine Datei in Form:

```
> oida format spü.oida
spü.oida: zammgramt
```

Aus

```
funktiaun fakultaet( n zoi )gibt zruck ZOI
wenn n<=1 daun
  gib zruck 1 oida
      passt scho
 gib zruck n*fakultaet(n-1) OIDA
passt   scho
```

wird

```
FUNKTIAUN fakultaet(n ZOI) GIBT ZRUCK ZOI
    WENN n <= 1 DAUN
        GIB ZRUCK 1 OIDA
    PASST SCHO
    GIB ZRUCK n * fakultaet(n-1) OIDA
PASST SCHO
```

- Was sich ändert: die Einrückung (vier Leerzeichen je Block), die Abstände (einer hinter dem
  Beistrich, einer um `=`, `+`, `==` ..., keiner hinter `(` und vor `)`), die Wörter der Sprache
  in Großbuchstaben, Leerraum am Zeilenende, mehr als zwei leere Zeilen hintereinander.
- Was bleibt: die Zeilen selbst (nichts wird umgebrochen oder zusammengezogen), Kommentare,
  Texte, alle Namen, und ob um ein `-` Abstände stehen (`-x` und `a - b` sind beide richtig).
- `oida format ordner` nimmt alle `.oida`-Dateien darin und darunter. Mit `--schau` wird nichts
  geschrieben, nur gesagt, welche Dateien sich ändern würden (und der Befehl endet dann mit Code 1:
  praktisch, um vor dem Einchecken zu prüfen).
- Der Formatierer prüft sich selbst: Nach dem Aufräumen muss der Compiler genau dieselben Wörter
  und Zeichen lesen wie davor, sonst bleibt die Datei, wie sie ist. Auch eine Datei, in der ein
  `PASST SCHO` fehlt, fasst er nicht an.
- In VS Code: Rechtsklick > "Dokument formatieren" (oder beim Speichern, wenn man das in den
  Einstellungen von VS Code einschaltet).

**`oida doku`** macht aus den Kommentaren eine Beschreibung als Markdown:

```
> oida doku viecha.oida -o viecha.md
Passt! viecha.md is fertig.
```

Hinein kommt: was ganz oben in der Datei steht, dann jede Klasse, Struktur und Aufzählung mit
ihren Feldern und Methoden, die festen Werte und die Funktionen, jeweils mit dem Kommentar, der
direkt darüber steht (derselbe, den VS Code beim Drüberfahren zeigt). Was `GHEIM` ist, fehlt.
Ohne `-o` kommt die Beschreibung auf die Ausgabe.

### Die Bibliothek

Mit OIDA kommt eine kleine Sammlung von Funktionen, die selbst in OIDA geschrieben ist
([`bibliothek/`](bibliothek/)). Sie steckt im Compiler; man braucht keine Dateien dazu.

**`BRAUCH listen OIDA`** (gehen mit jeder Liste; `passt` und `vuaher` sind Funktionen):

| Funktion | Ergebnis |
|---|---|
| `nur(liste, passt)` | nur die Elemente, bei denen `passt` WOAHR sagt |
| `mach(liste, f)` | aus jedem Element wird `f(element)` |
| `erstes(liste, passt)` | das erste passende Element, oder `NIX` |
| `wo(liste, passt)` | die Stelle des ersten passenden Elements, oder `-1` |
| `olle(liste, passt)`, `irgendans(liste, passt)` | passen alle? passt mindestens eines? |
| `wievü(liste, passt)` | wie viele passen |
| `hot(liste, wert)` | kommt der Wert vor? |
| `sortiert(liste, vuaher)` | sortierte Kopie; `vuaher(a, b)` sagt, ob `a` vor `b` gehört |
| `sortier(liste, vuaher)` | sortiert die Liste selbst |
| `kopie(liste)`, `umdraht(liste)`, `zamm(a, b)` | Kopie, von hinten nach vorne, hintereinandergehängt |
| `ausschnitt(liste, ab, anzahl)` | `anzahl` Elemente ab der Stelle `ab` |
| `klanstes(liste)`, `größtes(liste)` | kleinstes und größtes Element, oder `NIX` |
| `gordnet(liste)` | neue Liste von klein nach groß (für alles, was sich mit `<` vergleichen lässt) |
| `summe(zahlen)`, `kommasumme(zahlen)` | Summe einer `LISTN VON ZOI` bzw. `KOMMAZOI` |
| `zoin(erste, letzte)` | die ganzen Zahlen von `erste` bis `letzte` |
| `zufoi_aus(liste)` | ein zufälliges Element, oder `NIX` |
| `misch(liste)` | bringt die Liste selbst in zufällige Reihenfolge |

```
BRAUCH listen OIDA
SOG AU zahlen = [5, 3, 8, 1] OIDA
SCHREIB(sortiert(nur(zahlen, FUNKTIAUN(z ZOI) => z > 2), FUNKTIAUN(a ZOI, b ZOI) => a < b)) OIDA   # [3, 5, 8]
```

**`BRAUCH texte OIDA`**

| Funktion | Ergebnis |
|---|---|
| `teil(text, trenna)` | zerlegt: `teil("a,b", ",")` ist `["a", "b"]` |
| `wörter(text)` | an Leerzeichen zerlegt, ohne leere Stücke |
| `zeichn(text)` | die einzelnen Zeichen |
| `verbind(teile, dazwischn)` | hängt zusammen: `verbind(["a", "b"], "-")` ist `"a-b"` |
| `enthoit(text, gsuacht)`, `fangt_au(text, anfang)`, `hört_auf(text, schluss)` | `JONA` |
| `wiederhoi(text, wia_oft)` | derselbe Text mehrmals |
| `vuan_auffülln(text, breite, füllung)`, `hintn_auffülln(...)` | auf eine Breite auffüllen: `"007"` |

**`BRAUCH mathe OIDA`**

| Funktion | Ergebnis |
|---|---|
| `klemm(wert, untn, obn)` | hält den Wert zwischen zwei Grenzen |
| `abstand(x1, y1, x2, y2)` | wie weit zwei Punkte auseinanderliegen |
| `zwischn(a, b, wia_weit)` | der Wert zwischen `a` und `b` (bei 0 `a`, bei 1 `b`) |
| `vuazeichn(x)`, `quadrat(x)`, `is_grod(n)` | -1/0/1, x mal x, gerade? |
| `in_grad(bogn)`, `in_bogn(grad)` | Winkel umrechnen |
| `zufoi_zwischn(untn, obn)` | zufällige `KOMMAZOI` in dem Bereich |

Dazu kommen vier Teile, die mit Windows reden; sie haben unten eigene Abschnitte:
**`BRAUCH dateien OIDA`**, **`BRAUCH programm OIDA`**, **`BRAUCH fensta OIDA`** und **`BRAUCH ton OIDA`**.
Und **`BRAUCH json OIDA`** für [JSON](#json), dessen Aufbau man nicht vorher kennt,
**`BRAUCH netz OIDA`** für das [Netzwerk](#netzwerk), **`BRAUCH nebnbei OIDA`** für
[Threads und Kanäle](#nebenbei-mehrere-dinge-gleichzeitig), **`BRAUCH zeit OIDA`** für
[Datum und Uhrzeit](#datum-und-uhrzeit), **`BRAUCH musta OIDA`** für
[Muster in Texten](#muster-in-texten-reguläre-ausdrücke), **`BRAUCH speicha OIDA`** für
Speicher, den [C-Bibliotheken](#c-bibliotheken-aufrufen-von-draussn) brauchen,
**`BRAUCH mengen OIDA`** für [Mengen](#verzeichnis), **`BRAUCH datnbank OIDA`** für eine
[Datenbank](#eine-datenbank-sqlite), **`BRAUCH knepf OIDA`** für
[Knöpfe, Textfelder und Listen](#knöpfe-textfelder-und-listen-brauch-knepf) im Fenster und
**`BRAUCH wirt OIDA`** für einen [HTTP-Server](#ein-http-server-brauch-wirt).

Weil alles im ganzen Programm gilt, kann eine eigene Funktion nicht so heißen wie eine aus einem
Teil der Bibliothek, den man dazuholt. Eine Variable schon (`SOG AU summe = 0 OIDA` geht).

Ein Beispiel mit zwei Dateien und der Bibliothek: [`beispiele/turnier.oida`](beispiele/turnier.oida).

### Dateien

Beim Lesen und Schreiben kann immer etwas schiefgehen. Darum geben diese Funktionen einen Wert
`ODA FEHLA` zurück, und der Compiler lässt einen den Fehler nicht übersehen.

```
BRAUCH dateien OIDA

PROBIER schreib_datei("gruass.txt", "Servas!\nPfiat di!\n")
WONNS SCHIEFGEHT f
    SCHREIB("Des woa nix:", f.meldung) OIDA
PASST SCHO

SOG AU zeilen = lies_zeilen("gruass.txt") ODA HOID [] OIDA
SCHREIB(LÄNGN(zeilen), zeilen[0]) OIDA                        # 2 Servas!
SCHREIB(lies_datei("gibts_ned.txt") ODA HOID "nix do") OIDA   # nix do

PROBIER inhalt = lies_datei("gibts_ned.txt")
    SCHREIB(inhalt) OIDA
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA                                   # gibts_ned.txt: De gibt's ned.
PASST SCHO
```

| Funktion | Ergebnis |
|---|---|
| `lies_datei(pfad)` | der ganze Inhalt als `KETTN ODA FEHLA` |
| `lies_zeilen(pfad)` | die Zeilen als `LISTN VON KETTN ODA FEHLA`, ohne Zeilenenden |
| `schreib_datei(pfad, inhalt)` | ersetzt den Inhalt; `NIX ODA FEHLA` |
| `häng_au(pfad, inhalt)` | hängt hinten an (legt die Datei an, wenn es sie nicht gibt) |
| `lösch_datei(pfad)` | löscht die Datei; `NIX ODA FEHLA` |
| `gibts_datei(pfad)` | `JONA` |

| `programm_ordna()` | der Ordner, in dem das Programm selbst liegt, mit `/` am Ende |

Dateien sind UTF-8. Ein Pfad ohne Ordner meint den Ordner, in dem das Programm gestartet wurde.
Was zum Programm gehört (Bilder, Musik, Speicherstände), findet man mit `programm_ordna()`, egal
von wo es gestartet wurde: `lies_datei(programm_ordna() + "stand.txt")`.

**Ordner und mehr über Dateien.** Pfade schreibt man mit `/` (`\` geht auch); was zurückkommt,
hat immer `/`.

```
PROBIER leg_ordna_au("daten/sicherung")            # legt auch "daten" an, wenn es fehlt
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA
PASST SCHO

FIA JEDE nam IN ordna_inhalt("daten") ODA HOID [] TUA
    SOG AU pfad = pfad_zamm("daten", nam) OIDA
    WENN gibts_ordna(pfad) DAUN
        SCHREIB(nam + "/") OIDA
    SUNST
        SCHREIB(nam, datei_größe(pfad) ODA HOID 0, "Bytes") OIDA
    PASST SCHO
PASST SCHO
```

| Funktion | Ergebnis |
|---|---|
| `gibts_ordna(pfad)` | `JONA` |
| `ordna_inhalt(pfad)` | die Namen im Ordner, nach dem Alphabet, als `LISTN VON KETTN ODA FEHLA` |
| `leg_ordna_au(pfad)` | legt den Ordner an, mit allen davor, die fehlen; gibt es ihn schon, passt das auch |
| `lösch_ordna(pfad)` | löscht einen leeren Ordner |
| `lösch_ordna_mit_ollm(pfad)` | löscht einen Ordner samt Inhalt (nicht in den Papierkorb!) |
| `datei_größe(pfad)` | Bytes, als `ZOI ODA FEHLA` |
| `gändat_um(pfad)` | wann zuletzt geändert: Sekunden seit dem 1. Jänner 1970, als `ZOI ODA FEHLA` |
| `kopier_datei(vo_wo, wohi)` | kopiert; ein Ziel, das es schon gibt, wird ersetzt |
| `vaschiab(vo_wo, wohi)` | verschiebt eine Datei oder einen Ordner, oder benennt um |

| Pfade (die Datei muss es dafür nicht geben) | |
|---|---|
| `pfad_zamm("daten", "stand.txt")` | `"daten/stand.txt"`: zwei Stücke mit genau einem `/` |
| `pfad_nam("daten/stand.txt")` | `"stand.txt"` |
| `pfad_ordna("daten/stand.txt")` | `"daten"` (ohne Ordner: `""`) |
| `pfad_endung("stand.txt")` | `"txt"` (ohne Endung: `""`) |
| `pfad_ohne_endung("daten/stand.txt")` | `"daten/stand"` |
| `pfad_gaunz("stand.txt")` | der ganze Pfad ab dem Laufwerk, etwa `"C:/spü/stand.txt"` |

**Große Dateien, Zeile für Zeile.** `lies_datei` holt alles auf einmal in den Speicher. Ein
`Lesa` gibt eine Zeile nach der anderen her, ein `Schreiba` nimmt eine nach der anderen an: So
geht auch eine Datei, die größer ist als der Speicher.

```
FUNKTIAUN zöh_zeilen(pfad KETTN) GIBT ZRUCK ZOI ODA FEHLA
    SOG AU datei = PROBIER lesa_auf(pfad) OIDA
    SOG AU anzahl = 0 OIDA
    SOG AU zeile = datei.zeile() OIDA
    SOLONG zeile != NIX TUA
        anzahl += 1 OIDA
        zeile = datei.zeile() OIDA
    PASST SCHO
    datei.zua() OIDA
    GIB ZRUCK anzahl OIDA
PASST SCHO

FUNKTIAUN schreib_tabölln(pfad KETTN) GIBT ZRUCK NIX ODA FEHLA
    SOG AU datei = PROBIER schreiba_auf(pfad) OIDA
    FIA i VON 1 BIS 1000000 TUA
        PROBIER datei.zeile(KETTN(i) + ";" + KETTN(i * i)) OIDA
    PASST SCHO
    PROBIER datei.zua() OIDA
PASST SCHO
```

| | |
|---|---|
| `lesa_auf(pfad)` | öffnet zum Lesen: `Lesa ODA FEHLA` |
| `lesa.zeile()` | die nächste Zeile ohne Zeilenende, oder `NIX`, wenn die Datei aus ist |
| `lesa.zua()` | macht die Datei zu |
| `jede_zeile(pfad, wos)` | ruft die Funktion `wos` für jede Zeile auf |
| `schreiba_auf(pfad)` | öffnet zum Schreiben, die Datei fängt leer an: `Schreiba ODA FEHLA` |
| `schreiba_dazua(pfad)` | ... hängt hinten an |
| `schreiba.zeile(text)` | schreibt den Text und ein Zeilenende |
| `schreiba.stickl_dazua(text)` | schreibt den Text, so wie er ist |
| `schreiba.zua()` | schreibt den Rest hinaus und macht zu |

Vergisst man das `zua()`, macht es das Programm am Ende selbst; in der Datei steht dann trotzdem
alles. Eine Zeile, die kein UTF-8 ist, kommt mit Ersatzzeichen statt als Fehler.

**Dateien, die kein Text sind** (Bilder, eigene Formate), liest und schreibt man als Zahlen von 0
bis 255:

```
SOG AU inhalt = lies_bytes("büd.png") ODA HOID [] OIDA
SCHREIB(LÄNGN(inhalt) >= 4 UND inhalt[1] == 80 UND inhalt[2] == 78 UND inhalt[3] == 71) OIDA   # a PNG?
```

| | |
|---|---|
| `lies_bytes(pfad)` | `LISTN VON ZOI ODA FEHLA` |
| `schreib_bytes(pfad, zoin)` | jede Zahl muss von 0 bis 255 gehen, sonst kommt ein `FEHLA` |

Jedes Byte braucht dabei im Speicher eine ganze `ZOI` (8 Bytes): für Dateien bis einige Megabyte
ist das in Ordnung, für sehr große noch nicht. Einen eigenen Typ für Bytes gibt es noch nicht.

### Das Programm und seine Umgebung

`BRAUCH programm OIDA` macht aus einem Programm ein Werkzeug für die Kommandozeile: Es erfährt,
womit es gestartet wurde, kann mit einem Code aufhören und andere Programme starten.

```
BRAUCH programm OIDA

SOG AU angaben = argumente() OIDA                 # werkzeug.exe eingabe.txt --laut
WENN LÄNGN(angaben) == 0 DAUN
    schreib_fehla("So geht's: werkzeug <datei>") OIDA
    hea_auf(2) OIDA
PASST SCHO

SOG AU daham = umgebung("USERPROFILE") ODA HOID (umgebung("HOME") ODA HOID ".") OIDA

PROBIER lauf = fiahr_aus("git", ["status", "--short"])
    SCHREIB(lauf.code, lauf.ausgabe) OIDA
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA                       # git: De gibt's ned.
PASST SCHO
```

| Funktion | Ergebnis |
|---|---|
| `argumente()` | was beim Starten hinter dem Namen des Programms stand, als `LISTN VON KETTN` |
| `umgebung(nam)` | der Wert der Umgebungsvariable, als `VIELLEICHT KETTN` |
| `setz_umgebung(nam, wert)` | gilt für dieses Programm und alle, die es startet |
| `arbeits_ordna()` | der Ordner, in dem das Programm gestartet wurde, mit `/` am Ende |
| `wechsl_ordna(pfad)` | ab jetzt meinen Pfade ohne Ordner diesen Ordner |
| `temp_ordna()` | der Ordner von Windows für Dateien, die man nur kurz braucht |
| `hea_auf(code)` | das Programm endet sofort mit diesem Code (0 heißt: alles gut) |
| `schreib_fehla(text)` | eine Zeile auf die Fehlerausgabe statt auf die gewöhnliche |
| `fiahr_aus(programm, angaben)` | startet ein Programm und wartet darauf: `Lauf ODA FEHLA` |
| `fiahr_aus_mit(programm, angaben, eingabe)` | ... und gibt ihm `eingabe` zu lesen |
| `fiahr_befehl(zeile)` | führt eine Zeile aus, wie man sie in die Befehlszeile tippt: `Lauf ODA FEHLA` |
| `betriebssystem()` | worauf das Programm läuft: `"windows"` oder `"linux"` |

Ein `Lauf` hat `code` (womit das Programm geendet hat), `ausgabe` und `fehla_ausgabe`. Ein `FEHLA`
kommt nur, wenn sich das Programm gar nicht starten lässt; ob es selbst zufrieden war, sagt der
Code. `fiahr_befehl("git log --oneline | sort")` nimmt die Befehlszeile des Systems (unter
Windows `cmd`, unter Linux `sh`); damit gehen auch eingebaute Befehle und Umleitungen. Gibt ein
Programm unter Windows seine Ausgabe in der alten Zeichentabelle der Konsole aus, wird sie umgewandelt.

Ein kleines Werkzeug mit alledem: [`beispiele/baam.oida`](beispiele/baam.oida) zeigt einen Ordner
als Baum.

### Windows und Linux

Dasselbe OIDA-Programm lässt sich unter Windows und unter Linux übersetzen und tut auf beiden
dasselbe. Übersetzt wird immer für das System, auf dem man gerade ist. Was man wissen muss:

- **Fenster und Ton** (`BRAUCH fensta`, `BRAUCH ton`) gehen auf beiden, mit denselben Funktionen.
  Unter Windows zeichnet Direct2D, unter Linux Cairo in ein Fenster von X11 (auch unter Wayland,
  dort über XWayland); der Ton geht unter Linux an ALSA. Was unter Linux anders ist:
  - Die Schrift ist die, die das System für `sans-serif` hergibt, nicht Segoe UI. Ein Text ist
    darum anders breit; wer `text_breite()` nimmt statt fester Zahlen, merkt davon nichts.
    Emoji im Text erscheinen unter Linux als Kästchen.
  - Kanten sind um einen Hauch anders geglättet. Die Formen, Farben, Verläufe, das Leuchten und
    die Bilder sind dieselben (das prüfen dieselben Tests auf beiden Systemen).
  - MP3-Dateien entpackt unter Linux die Bibliothek libmpg123 (unter Windows macht das Windows
    selbst). Fehlt sie, lädt das Stück nicht, und `musik_fehla` sagt, was zu installieren ist;
    WAV-Dateien und die errechneten Töne gehen ohne.
  - Bilder aus Dateien: PNG immer; JPG, BMP und GIF, wenn `gdk-pixbuf` da ist.
  - Fehlt Cairo oder X11, sagt das Programm das beim Aufmachen des Fensters. Fehlt ALSA oder ein
    Gerät zum Abspielen, bleibt das Programm stumm und läuft sonst gleich weiter.
- **Pfade** schreibt man mit `/`; das versteht jedes System, und so kommen sie auch zurück.
  Ein `\` trennt nur unter Windows.
- **Zeilenenden**: Beim Lesen Zeile für Zeile verschwindet ein `\r\n` von Windows genauso wie ein `\n`.
- **Die Befehlszeile** ist verschieden (`dir` oder `ls`, `%NAM%` oder `$NAM`). Wo es darauf
  ankommt, fragt man `betriebssystem()`:

```
BRAUCH programm OIDA

SOG AU zag = "ls" OIDA
WENN betriebssystem() == "windows" DAUN
    zag = "dir /b" OIDA
PASST SCHO
PROBIER lauf = fiahr_befehl(zag)
    SCHREIB(lauf.ausgabe) OIDA
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA
PASST SCHO
```

### JSON

JSON ist in die Sprache eingebaut. Aus einem Wert wird mit `OIS JSON(...)` ein Text, aus einem
Text mit `AUS JSON VON Typ(...)` wieder ein Wert. Dafür schreibt man keine Umwandlung von Hand
und hängt nichts an die `STRUKTUR` an: Der Compiler kennt ihren Aufbau ja schon.

```
STRUKTUR Punkt
    x KOMMAZOI
    y KOMMAZOI
PASST SCHO

STRUKTUR Spiela
    nam KETTN
    punkte ZOI
    wo Punkt
    sochn LISTN VON KETTN
    spitznam VIELLEICHT KETTN
PASST SCHO

SOG AU hansi = Spiela("Hansi", 1200, Punkt(1.5, -2), ["Schwert", "Schüd"], NIX) OIDA

SOG AU inhalt = OIS JSON(hansi) OIDA
SCHREIB(inhalt) OIDA
# {"nam":"Hansi","punkte":1200,"wo":{"x":1.5,"y":-2},"sochn":["Schwert","Schüd"],"spitznam":null}

PROBIER zruck = AUS JSON VON Spiela(inhalt)
    SCHREIB(zruck.nam, zruck.wo.x, zruck.sochn[1]) OIDA      # Hansi 1.5 Schüd
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA
PASST SCHO
```

| Form | Ergebnis |
|---|---|
| `OIS JSON(wert)` | der Wert als JSON in einer Zeile, eine `KETTN` |
| `OIS SCHEES JSON(wert)` | dasselbe mit Zeilen und Einrückung, für Dateien, die auch Menschen lesen |
| `AUS JSON VON Typ(text)` | der Wert, der im Text steht, als `Typ ODA FEHLA` |

Der Typ nach `VON` kann alles sein, was als JSON geht, nicht nur eine `STRUKTUR`:
`AUS JSON VON LISTN VON Punkt(text)`, `AUS JSON VON VAZEICHNIS VON KETTN UND ZOI(text)`,
`AUS JSON VON ZOI("5")`.

| In OIDA | In JSON |
|---|---|
| `ZOI`, `KOMMAZOI` | eine Zahl (für eine `ZOI` geht auch `3.0`, aber nicht `3.5`) |
| `JONA` | `true` oder `false` |
| `KETTN` | ein Text |
| eine `STRUKTUR` | ein Objekt; die Felder heißen wie in der `STRUKTUR` |
| `LISTN VON T` | eine Liste |
| `VIELLEICHT T` | der Wert oder `null` |
| `VAZEICHNIS VON KETTN UND T` | ein Objekt mit beliebigen Namen |

Lesen kann schiefgehen, darum kommt `ODA FEHLA` heraus (siehe [Fehler](#fehler-fehla-und-probier)).
Die Meldung sagt, was wo nicht passt:

| Was los ist | `f.meldung` |
|---|---|
| ein Wert hat die falsche Art | `JSON: Bei 'punkte': Do ghört a gaunze Zoi her, im JSON steht oba a Text.` |
| ... auch tief drin | `JSON: Bei 'sochn[1]': Do ghört a Text her, im JSON steht oba a gaunze Zoi.` |
| ein Feld fehlt | `JSON: Im JSON fehlt 'wo.y'.` |
| das JSON selbst ist kaputt | `JSON: Zeile 3, Spoitn 13: Do ghört a Nom in Anführungszeichn her.` |

Dabei gilt:

- Jedes Feld der `STRUKTUR` muss im JSON stehen. Nur ein Feld mit `VIELLEICHT` darf fehlen; es ist dann `NIX`.
- Was im JSON zusätzlich steht, wird überlesen. Steht ein Name doppelt da, gilt der spätere.
- Es entsteht entweder der ganze Wert oder gar keiner: Nach einem `FEHLA` bleibt nichts Halbes zurück.
- Unendlich und "keine Zahl" gibt es in JSON nicht; sie werden als `null` geschrieben.
- Gelesen wird strenges JSON: keine Kommentare, kein Beistrich nach dem letzten Element.

Was nicht als JSON geht, sagt schon der Compiler: Klassen (ein Objekt kann erben und im Kreis auf
sich selbst zeigen; man schreibt sich eine `STRUKTUR` mit dem, was ins JSON soll), Funktionen und
ein `VAZEICHNIS` mit `ZOI` als Schlüssel.

```
A Stoi geht ned ois JSON, weu do a Viech drinsteckt. Es gehn ZOI, KOMMAZOI, JONA, KETTN, ...
```

#### JSON, dessen Aufbau man nicht kennt

Für JSON von woanders, für das man keine `STRUKTUR` hinschreiben will, gibt es
`BRAUCH json OIDA` mit dem Typ `Json`: ein Wert, der alles sein kann, was in JSON vorkommt.

```
BRAUCH json OIDA

SOG AU wetta = "{\"ort\": \"Krems\", \"woch\": [{\"tog\": \"Mo\", \"temp\": 19}, {\"tog\": \"Di\", \"temp\": 23.5}]}" OIDA

PROBIER daten = json_lesn(wetta)
    SCHREIB(j_als_text(j_feld(daten, "ort")) ODA HOID "?") OIDA                  # Krems
    SCHREIB(j_als_kommazoi(j_pfad(daten, "woch[1].temp")) ODA HOID 0.0) OIDA     # 23.5
    FIA JEDE tog IN j_teile(j_feld(daten, "woch")) TUA
        SCHREIB(j_als_text(j_feld(tog, "tog")) ODA HOID "?") OIDA                # Mo, dann Di
    PASST SCHO
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA
PASST SCHO

SOG AU antwort = j_objekt() OIDA
j_setz(antwort, "ort", j_text("Krems")) OIDA
j_setz(antwort, "tog", j_listn([j_text("Mo"), j_text("Di")])) OIDA
SCHREIB(OIS JSON(antwort)) OIDA                    # {"ort":"Krems","tog":["Mo","Di"]}
```

| Funktion | Ergebnis |
|---|---|
| `json_lesn(text)` | `Json ODA FEHLA`; dasselbe wie `AUS JSON VON Json(text)` |
| `j_feld(j, nam)` | der Eintrag eines Objekts mit diesem Namen |
| `j_stö(j, stö)` | das Element einer Liste an dieser Stelle |
| `j_pfad(j, weg)` | mehrere Stufen auf einmal: `"spiela[0].wo.x"` |
| `j_als_text(j)`, `j_als_zoi(j)`, `j_als_kommazoi(j)`, `j_als_jona(j)` | der Wert, wenn es einer von dieser Art ist, sonst `NIX` |
| `j_is_nix(j)` | steht da `null`, oder gibt es das gar nicht? |
| `j_hot(j, nam)` | gibt es im Objekt einen Eintrag mit diesem Namen? |
| `j_läng(j)` | Anzahl der Elemente einer Liste oder der Einträge eines Objekts |
| `j_teile(j)` | die Elemente einer Liste (oder die Werte eines Objekts) als `LISTN VON Json` |
| `j_nama(j)` | die Namen der Einträge eines Objekts als `LISTN VON KETTN` |
| `j_nix()`, `j_jona(w)`, `j_zoi(w)`, `j_kommazoi(w)`, `j_text(w)` | ein neues `Json` aus einem Wert |
| `j_listn(elemente)`, `j_dazua(liste, wert)` | eine Liste bauen und verlängern |
| `j_objekt()`, `j_setz(objekt, nam, wert)` | ein Objekt bauen: Eintrag anlegen oder ersetzen |

Gibt es einen Eintrag oder eine Stelle nicht, kommt ein `Json` zurück, das nix ist. So kann man
ohne Nachschauen weiter hineingreifen, und erst ganz am Schluss sagt `ODA HOID`, was dann gilt.
Welche Art ein `Json` hat, steht in seinem Feld `oat`: `JSON_NIX`, `JSON_JONA`, `JSON_ZOI`,
`JSON_KOMMAZOI`, `JSON_TEXT`, `JSON_LISTN` oder `JSON_OBJEKT`.

Beides lässt sich mischen: Ein Feld vom Typ `Json` in einer eigenen `STRUKTUR` nimmt, was auch
immer an dieser Stelle steht (und darf fehlen).

```
STRUKTUR Nochricht
    oat KETTN            # steht immer da
    drin Json            # je nach Art etwas anderes
PASST SCHO
```

Ein Beispiel mit alledem: [`beispiele/spüstaund.oida`](beispiele/spüstaund.oida) speichert einen
Spielstand als Datei, lädt ihn wieder und zeigt, was bei einer kaputten Datei passiert.

Was noch fehlt: Die Namen im JSON sind immer die Namen der Felder (ein anderer Name für ein
Feld geht nicht). Ein JSON wird immer als Ganzes gelesen, nicht Stück für Stück aus einer
riesigen Datei. Tiefer als 400 Stufen verschachtelt geht nicht.

Wie schnell das ist, gemessen mit 200 000 Strukturen (26 MB JSON): schreiben 0,25 s, in
Strukturen lesen rund 0,7 s, als `Json` lesen rund 0,9 s. Python braucht für dasselbe 0,45 s
zum Schreiben und 0,5 bis 0,8 s zum Lesen. Beim Lesen ist also noch Luft nach oben.

### Netzwerk

`BRAUCH netz OIDA` bringt zwei Dinge: Seiten und Daten aus dem Netz holen und hinschicken (HTTP
und HTTPS), und selbst mit einem anderen Programm reden (TCP). Beides geht unter Windows und
unter Linux gleich.

#### Holen und schicken: HTTP und HTTPS

```
BRAUCH netz OIDA

PROBIER antwort = hol("https://example.com")
    SCHREIB(antwort.code, LÄNGN(antwort.inhalt)) OIDA               # 200 und die Länge der Seite
    SCHREIB(antwort.köpf["content-type"] ODA HOID "?") OIDA         # text/html
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA                                         # Den Rechner example.com find i ned.
PASST SCHO
```

Zusammen mit [JSON](#json) ist eine Schnittstelle im Netz zwei Zeilen: holen, und die Antwort
direkt in eine `STRUKTUR` lesen.

```
STRUKTUR Staund
    nam KETTN
    punkte ZOI
PASST SCHO

FUNKTIAUN lod_staund(adress KETTN) GIBT ZRUCK Staund ODA FEHLA
    SOG AU inhalt = PROBIER hol_text(adress) OIDA
    GIB ZRUCK PROBIER AUS JSON VON Staund(inhalt) OIDA
PASST SCHO

FUNKTIAUN speichan(adress KETTN, staund Staund) GIBT ZRUCK NIX ODA FEHLA
    SOG AU antwort = PROBIER schick_json(adress, OIS JSON(staund)) OIDA
    WENN NED is_guat(antwort) DAUN
        GIB ZRUCK FEHLA($"Da Server sogt {antwort.code}: {antwort.inhalt}") OIDA
    PASST SCHO
PASST SCHO
```

| Funktion | Ergebnis |
|---|---|
| `hol(adress)` | holt, was dort liegt (GET): `Antwort ODA FEHLA` |
| `hol_text(adress)` | nur der Text; ist die Antwort nicht gut (etwa 404), ist das hier ein `FEHLA` |
| `hol_bytes(adress)` | der Inhalt als `LISTN VON ZOI`, für alles, was kein Text ist |
| `lod_owa(adress, pfad)` | lädt herunter und speichert als Datei, Byte für Byte |
| `schick(adress, text)` | schickt einen Text hin (POST): `Antwort ODA FEHLA` |
| `schick_json(adress, json)` | schickt JSON hin (POST); den Text macht `OIS JSON(wert)` |
| `aufrog(oat, adress, köpf, inhalt)` | die allgemeine Anfrage: `aufrog("PUT", adress, ["Authorization: Bearer obc"], inhalt)` |
| `is_guat(antwort)` | war der Code einer von 200 bis 299? |
| `netz_wortzeit(sekundn)` | wie lange gewartet wird (am Anfang 30 Sekunden, 0: ohne Ende) |
| `netz_trau(datei)` | traut ab jetzt auch dem Zertifikat in dieser Datei (`.crt`, `.pem`, `.cer`): für ein selbst unterschriebenes, etwa das vom [eigenen Wirt](#ein-http-server-brauch-wirt); `NIX ODA FEHLA` |

Eine `Antwort` hat `code` (200: passt, 404: gibt's nicht, 500: der Server hat ein Problem),
`inhalt` (als Text) und `köpf` (ein `VAZEICHNIS`, die Namen klein geschrieben).

- Ein `FEHLA` kommt nur, wenn gar keine Antwort kommt. Ein Code wie 404 ist eine Antwort; ob sie
  gut war, sagt `is_guat`.
- Umleitungen werden verfolgt (höchstens zehn hintereinander, nie von `https` zurück auf `http`).
- Bei `https` wird immer geprüft, ob die andere Seite die ist, für die sie sich ausgibt: Ihr
  Zertifikat muss von einer Stelle stammen, der das System traut, noch gelten und für genau
  diesen Namen ausgestellt sein. Abschalten lässt sich das nicht.
- Leerzeichen und Umlaute in der Adresse werden von selbst verpackt (`grüß di` wird `gr%C3%BC%C3%9F%20di`).

| Was los ist | `f.meldung` |
|---|---|
| kein Netz, oder den Namen gibt es nicht | `Den Rechner example.invalid find i ned.` |
| dort horcht niemand | `127.0.0.1 nimmt auf Port 8080 kane Vabindungen au.` |
| es kommt nichts | `example.com gibt ka Antwort.` |
| dem Zertifikat ist nicht zu trauen | `Dem Zertifikat vo expired.badssl.com trau i ned (certificate has expired).` |
| keine Adresse | `De Adress 'example.com' muass mit http:// oda https:// aufaunga.` |

(Was in der Klammer hinter dem Zertifikat steht, kommt vom System; unter Windows fehlt es.)

#### Selbst reden: TCP

Eine Verbindung ist eine Leitung zwischen zwei Programmen: Was das eine hineinschickt, liest das
andere heraus. Eines horcht auf einem Port und wartet, das andere verbindet sich dorthin.

```
BRAUCH netz OIDA

# Die eine Seite: horchen und jedem Gast antworten, einem nach dem anderen.
FUNKTIAUN server() GIBT ZRUCK NIX ODA FEHLA
    SOG AU horcha = PROBIER horch(4711) OIDA
    SOLONG WOAHR TUA
        SOG AU gost = PROBIER horcha.nächsta() OIDA      # wartet, bis jemand kommt
        SOG AU zeile = gost.zeile() ODA HOID "" OIDA
        PROBIER gost.schick_zeile($"Du host gsogt: {zeile}") OIDA
        gost.zua() OIDA
    PASST SCHO
PASST SCHO

# Die andere Seite: verbinden, eine Zeile schicken, die Antwort lesen.
FUNKTIAUN frog(wos KETTN) GIBT ZRUCK KETTN ODA FEHLA
    SOG AU v = PROBIER vabind("localhost", 4711) OIDA
    PROBIER v.schick_zeile(wos) OIDA
    SOG AU antwort = v.zeile() ODA HOID "nix" OIDA
    v.zua() OIDA
    GIB ZRUCK antwort OIDA
PASST SCHO
```

| | |
|---|---|
| `vabind(rechna, port)` | verbindet sich zu einem Programm, das dort horcht: `Vabindung ODA FEHLA` |
| `horch(port)` | horcht auf einem Port, erreichbar nur von diesem Rechner: `Horcha ODA FEHLA` |
| `horch_fia_olle(port)` | ... erreichbar auch von anderen Rechnern im Netz |
| `horcha.nächsta()` | wartet, bis sich jemand verbindet: `Vabindung ODA FEHLA` |
| `horcha.port()` | auf welchem Port gehorcht wird (nach `horch(0)`: irgendein freier) |
| `v.schick(text)`, `v.schick_zeile(text)` | schickt den Text, mit `schick_zeile` samt Zeilenende |
| `v.zeile()` | die nächste Zeile, oder `NIX`, wenn die andere Seite zugemacht hat |
| `v.ollas()` | alles, was noch kommt, bis die andere Seite zumacht |
| `v.schick_bytes(zoin)`, `v.bytes(höchstns)` | dasselbe mit Bytes (`LISTN VON ZOI`, jede Zahl von 0 bis 255) |
| `v.wer()` | mit wem die Verbindung besteht: `"127.0.0.1:51234"` |
| `v.zua()`, `horcha.zua()` | zumachen |

Zwei Beispiele: [`beispiele/netz/wetta.oida`](beispiele/netz/wetta.oida) holt das Wetter aus dem
Internet und liest es in eine `STRUKTUR`; [`beispiele/netz/plaudan.oida`](beispiele/netz/plaudan.oida)
ist ein kleiner Server, mit dem man plaudern kann.

Der Server oben bedient einen Gast nach dem anderen. Wie er viele zugleich bedient, steht bei
[Nebenbei](#ein-server-für-viele-zugleich).

Einen fertigen Server für HTTP, HTTPS und WebSockets gibt es auch: [`BRAUCH wirt`](#ein-http-server-brauch-wirt).

Was noch fehlt: UDP und WebSockets als Gast. Antworten werden ungepackt verlangt (kein gzip). Unter Linux geht eine Anfrage
immer direkt hinaus, ohne Proxy; Windows nimmt den Proxy, der dort eingestellt ist.

Darunter: Unter Windows macht HTTP und HTTPS WinHTTP, das zu Windows gehört. Unter Linux spricht
OIDA HTTP selbst und nimmt für HTTPS die OpenSSL-Bibliothek des Systems (`libssl`, auf fast
jedem Linux schon da). Beides lädt ein Programm erst, wenn es das Netz wirklich braucht.

### Ein HTTP-Server: BRAUCH wirt

Ein Wirt nimmt Anfragen aus dem Netz an und gibt Antworten: Seiten für den Browser, JSON für
andere Programme, Dateien aus einem Ordner.

```
BRAUCH wirt OIDA

SOG AU w = Wirt() OIDA
w.weg("GET", "/", FUNKTIAUN(a Anfrog) => antwort_text("Servas!")) OIDA
w.weg("GET", "/griaß/:nam", FUNKTIAUN(a Anfrog) => antwort_text("Griaß di, " + weg_teil(a, "nam") + "!")) OIDA
PROBIER w.horch(8080)
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA             # etwa: Port 8080: Der Port is scho bsetzt.
PASST SCHO
```

Solange das Programm läuft, zeigt der Browser unter `http://localhost:8080/griaß/Mitzi` den Text
`Griaß di, Mitzi!`.

Zu jedem **Weg** gehört eine Funktion: Sie bekommt die Anfrage und gibt die Antwort zurück. Im Weg
nimmt `:nam` genau ein Stück (was dort stand, liefert `weg_teil(a, "nam")`) und `*rest` alles, was
noch kommt. Der erste Weg, der passt, gewinnt.

**Die eine Regel, die alles einfach hält:** Diese Funktionen laufen der Reihe nach, nie zwei
gleichzeitig, und alle in dem Thread, der `horch` gerufen hat. Sie dürfen darum alles benutzen,
was das Programm hat (Variablen von außen, Objekte, eine [Datenbank](#eine-datenbank-sqlite)),
ohne dass sich zwei in die Quere kommen:

```
SOG AU bsuach = 0 OIDA
SOG AU zöhln = FUNKTIAUN(a Anfrog) GIBT ZRUCK Antwort
    bsuach += 1 OIDA
    GIB ZRUCK antwort_text($"Du bist da {bsuach}. Gost.") OIDA
PASST SCHO OIDA
w.weg("GET", "/zöhla", zöhln) OIDA
```

Nebenher, in eigenen Threads, wird nur gelesen und geschickt: Eine langsame Leitung hält die
anderen nicht auf. Eine Funktion, die selbst lang rechnet, schon.

| Die Anfrage (`Anfrog`) | |
|---|---|
| `a.oat` | die Art: `"GET"`, `"POST"`, `"PUT"`, `"DELETE"` ... |
| `a.pfad` | der Weg, ohne das hinter dem Fragezeichen: `"/griaß/Mitzi"` (`%C3%BC` ist schon wieder `ü`) |
| `weg_teil(a, "nam")` | das benannte Stück vom Weg |
| `frog_wert(a, "wos")` | was hinter dem Fragezeichen steht: bei `/suach?wos=bia` ist das `"bia"` |
| `kopf_wert(a, "Content-Type")` | ein Kopf der Anfrage, groß oder klein geschrieben |
| `a.inhalt` | was mitgeschickt wurde (bei `POST` und `PUT`), als Text |
| `formular(a)` | was ein Formular geschickt hat, als `VAZEICHNIS VON KETTN UND KETTN` |
| `a.wer` | von wem sie kommt: `"127.0.0.1:51234"` |

Was es nicht gibt, kommt als leerer Text. Wer alles durchgehen will, nimmt die Verzeichnisse selbst:
`a.frogn`, `a.köpf` (die Namen klein geschrieben), `a.teile`.

| Die Antwort | |
|---|---|
| `antwort_text(inhalt)` | passt (200), mit einem Text |
| `antwort_html(inhalt)` | passt, mit einer Seite für den Browser |
| `antwort_json(inhalt)` | passt, mit JSON; den Text macht `OIS JSON(wert)`. Mit einem anderen Code: `antwort_json(inhalt, 201)` |
| `antwort_datei(pfad)` | schickt eine Datei, Byte für Byte (auch Bilder); gibt es sie nicht, wird daraus 404 |
| `antwort_mit(code, inhalt)` | ein Text mit einem anderen Code: `antwort_mit(404, "Des gibt's ned.")` |
| `leit_um(wohi)` | schickt den Browser woanders hin (303) |
| `mit_kopf(antwort, nam, wert)` | dieselbe Antwort mit einem Kopf dazu |
| `und_schluss(antwort)` | dieselbe Antwort, und danach hört der Wirt auf |

Eine Antwort ist die `STRUKTUR Antwort` aus [`BRAUCH netz`](#netzwerk) (`code`, `inhalt`, `köpf`);
wer will, baut sie selbst zusammen.

| Der Wirt | |
|---|---|
| `w.weg(oat, weg, funktion)` | sagt, was bei einer Anfrage dieser Art auf diesem Weg geschieht; auf `"GET"` wird auch `HEAD` beantwortet |
| `w.api(oat, weg, funktion)` | dasselbe für eine Funktion, die scheitern darf (`... ODA FEHLA`); siehe gleich |
| `w.ordna_unta(weg, ordna)` | gibt die Dateien eines Ordners her: mit `w.ordna_unta("/seitn", "öffentlich")` liefert `/seitn/büd.png` die Datei `öffentlich/büd.png`, und `/seitn/` die Datei `öffentlich/index.html` |
| `w.sicha(zertifikat, passwort)` | macht aus dem Wirt einen sicheren (HTTPS); siehe unten |
| `w.horch(port)` | macht den Port auf und bedient, bis Schluss ist; als `NIX ODA FEHLA` (der Port kann besetzt sein) |
| `w.sperr_auf(port)` | macht nur den Port auf und gibt ihn zurück (mit `0` irgendeinen freien); bedient wird dann mit `w.bedien()` |
| `w.sperr_auf_fia_olle(port)` | wie `sperr_auf`, aber erreichbar auch von anderen Rechnern |
| `w.hea_auf()` | hört nach der Antwort auf, die gerade entsteht |
| `w.höchstns` | so groß darf der Inhalt einer Anfrage sein, in Bytes (am Anfang 1 MB; mehr wird mit 413 abgelehnt) |
| `w.oabeita` | so viele Threads lesen Anfragen, und so viele schicken Antworten (am Anfang 8) |
| `w.mitschreibn` | mit `WOAHR` steht jede Anfrage als Zeile da: `GET /griaß/Mitzi 200` |

- **Sicherheit.** `horch` und `sperr_auf` lassen nur Gäste von diesem Rechner herein. Aus einem
  Ordner von `ordna_unta` kommt niemand hinaus (`..` gibt 404). Was jemand eingetippt hat und was
  wieder in einer Seite landet, muss das Programm selbst entschärfen (`<` zu `&lt;`); das Beispiel
  zeigt es.
- **Was der Wirt selbst beantwortet:** 404 (kein Weg passt), 405 (der Weg passt, die Art nicht),
  400 (das war kein HTTP), 413 (zu viel Inhalt), 414 und 431 (Zeile oder Köpfe zu lang).
- `url_eipockn("Grüß di")` macht einen Text sicher für eine Adresse (`Gr%C3%BC%C3%9F%20di`),
  `url_auspockn` macht es rückgängig.

Ein ganzes Beispiel, ein Gästebuch für den Browser:
[`beispiele/netz/gästebuach.oida`](beispiele/netz/gästebuach.oida).

**Wege, die scheitern dürfen: `w.api`.** Hinter einem Weg für Programme (das JavaScript einer
Seite, ein anderes Programm) steckt meist eine Datenbank, und es gibt viel, was nicht passen
kann. Mit `w.api` darf die Funktion `Antwort ODA FEHLA` zurückgeben: Mit `PROBIER` gibt sie
jeden Fehler einfach weiter, und der Wirt macht daraus die Antwort.

```
w.api("PUT", "/api/kortn/:nr", FUNKTIAUN(a Anfrog) GIBT ZRUCK Antwort ODA FEHLA
    SOG AU nr = PROBIER ZOI AUS(weg_teil(a, "nr")) OIDA        # keine Zahl: 500 (ein FEHLA ohne Art)
    SOG AU k = PROBIER inhalt_ois VON Kortn(a) OIDA             # kein passendes JSON: 400
    SOG AU gfundn = PROBIER lager.speichan(nr, k) OIDA          # Datenbank kaputt: 500
    WENN NED gfundn DAUN
        GIB ZRUCK FEHLA("De Kortn gibt's ned.", WirtFehla.NED_DO) OIDA    # 404
    PASST SCHO
    GIB ZRUCK antwort_json(OIS JSON(k)) OIDA
PASST SCHO) OIDA
```

Auf einen Fehler antwortet der Wirt mit JSON, `{"meldung":"De Kortn gibt's ned."}`, und der Code
kommt von der [Art des Fehlers](#fehler-fehla-und-probier):

| Art | Code |
|---|---|
| `WirtFehla.PASST_NED` | 400: Was geschickt wurde, passt nicht |
| `WirtFehla.KA_ZUTRITT` | 401: Wer das will, muss sich erst anmelden |
| `WirtFehla.VABOTN` | 403: Das darf der nicht |
| `WirtFehla.NED_DO` | 404: Das gibt es nicht |
| `WirtFehla.GIBTS_SCHO` | 409: Das gibt es schon, oder es passt nicht zu dem, was da ist |
| keine Art | 500 |

`inhalt_ois VON Typ(a)` liest, was mitgeschickt wurde, als JSON in den Typ (wie
[`AUS JSON VON`](#json)); passt es nicht, ist der Fehler von der Art `WirtFehla.PASST_NED`. Die
Meldung eines Fehlers ohne Art (etwa von der Datenbank) geht so, wie sie ist, an den Gast. Ein
ganzes Programm mit `w.api`: die [Tafel](#ein-zweites-programm-die-tafel).

**Sockn (WebSockets).** Bei HTTP fragt der Gast, und der Wirt antwortet. Über einen Sockn reden
beide, solange sie wollen, und jeder, wann er will: So kommt im Browser etwas an, ohne dass die
Seite neu lädt. Für Plauderstuben, Spiele zu mehreren, Anzeigen, die sich von selbst erneuern.

```
SOG AU gäst LISTN VON ZOI = [] OIDA
w.sockn("/plaudan", FUNKTIAUN(e SocknEreignis)
    WENN e.oat == "auf" DAUN                        # ein Gast ist gekommen
        HAU EINE(gäst, e.wer) OIDA
        sockn_schick(e.wer, "Servas!") OIDA
    SUNST WENN e.oat == "nochricht" DAUN            # er hat etwas geschickt: an alle weiter
        FIA JEDE gost IN gäst TUA
            sockn_schick(gost, e.inhalt) OIDA
        PASST SCHO
    PASST SCHO                                      # ("zua": er ist weg; siehe das Beispiel unten)
PASST SCHO) OIDA
```

Im Browser dazu: `sockn = new WebSocket("ws://localhost:8080/plaudan")`, dann `sockn.send("...")`
und `sockn.onmessage = e => ...`.

| Sockn | |
|---|---|
| `w.sockn(weg, funktion)` | macht aus dem Weg einen Sockn; die Funktion erfährt, was dort geschieht |
| `e.oat` | `"auf"`: ein Gast ist gekommen; `"nochricht"`: er hat etwas geschickt; `"zua"`: er ist weg |
| `e.wer` | der Gast: eine Nummer, die ihm bleibt, solange er da ist |
| `e.inhalt` | bei `"nochricht"`: was er geschickt hat |
| `e.anfrog` | womit er gekommen ist: `frog_wert(e.anfrog, "nam")`, `kopf_wert(e.anfrog, "Origin")`, `e.anfrog.pfad` |
| `sockn_schick(wer, inhalt)` | schickt dem Gast einen Text; `FOISCH` heißt: Er ist nicht mehr da |
| `sockn_zua(wer)` | verabschiedet den Gast; seine Funktion bekommt danach noch `"zua"` |
| `w.sockn_gäst_do()` | wie viele Gäste gerade an einem Sockn hängen |

- Auch diese Funktion läuft im Thread von `horch`, nie zugleich mit einer anderen: Die Liste der
  Gäste oben gehört ihr allein. Auf jeden Gast wartet nebenher ein eigener Thread.
- Jeder Gast bekommt genau ein `"auf"` und, solange der Wirt läuft, genau ein `"zua"`: ob er sich
  verabschiedet, die Leitung reißt oder der Wirt ihn hinauswirft.
- Eine Nachricht darf so groß sein wie `w.höchstns`; wer mehr schickt oder sich nicht an die
  Regeln für Sockn hält, wird hinausgeworfen. Hört der Wirt auf, verabschiedet er alle.
- Wer von einer fremden Seite aus kommen darf, entscheidet das Programm selbst:
  `kopf_wert(e.anfrog, "Origin")` sagt, von wo, und `sockn_zua(e.wer)` wirft hinaus.

Ein ganzes Beispiel, eine Plauderstube für zwei Browserfenster:
[`beispiele/netz/plaudastubn.oida`](beispiele/netz/plaudastubn.oida).

**HTTPS.** Mit einem Zertifikat redet der Wirt verschlüsselt: Aus `http://` wird `https://`, aus
`ws://` wird `wss://`, sonst ändert sich nichts.

```
FUNKTIAUN haupt() GIBT ZRUCK NIX ODA FEHLA
    SOG AU w = Wirt() OIDA
    PROBIER w.sicha("wirt.pfx", "gheim") OIDA         # Zertifikat samt Schlüssel, und ihr Passwort
    w.weg("GET", "/", FUNKTIAUN(a Anfrog) => antwort_text("Servas, sicha!")) OIDA
    PROBIER w.horch(8443) OIDA                         # https://localhost:8443
PASST SCHO
```

- `w.sicha(...)` steht vor `horch` oder `sperr_auf`. Es will eine `.pfx`- oder `.p12`-Datei: Darin
  liegen das Zertifikat, sein Schlüssel und, wenn es welche gibt, die Zertifikate dazwischen bis
  zu einer bekannten Stelle. Geht es nicht (keine solche Datei, falsches Passwort), ist das ein
  `FEHLA`. `w.is_sicha()` sagt, ob der Wirt verschlüsselt redet.
- **Zum Ausprobieren** reicht ein Zertifikat, das man sich selbst unterschreibt. Mit `openssl`
  (bei Git für Windows dabei und auf jedem Linux):

  ```
  openssl req -x509 -newkey rsa:2048 -nodes -keyout wirt.key -out wirt.crt -days 365 -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"
  openssl pkcs12 -export -out wirt.pfx -inkey wirt.key -in wirt.crt -passout pass:gheim
  ```

  (In der Git Bash unter Windows `"//CN=localhost"` schreiben.) Einem solchen Zertifikat traut
  niemand von selbst: Der Browser warnt, und `hol("https://localhost:8443/")` gibt einen `FEHLA`.
  Einem OIDA-Programm sagt man, dass es passt: `PROBIER netz_trau("wirt.crt") OIDA`.
- **Für draußen** nimmt man ein Zertifikat von einer bekannten Stelle. Aus den Dateien von Let's
  Encrypt wird so eine `.pfx`:
  `openssl pkcs12 -export -out wirt.pfx -inkey privkey.pem -in fullchain.pem`
- Darunter: Unter Windows verschlüsselt SChannel, das zu Windows gehört (TLS 1.2), unter Linux
  die OpenSSL-Bibliothek des Systems (TLS 1.2 und 1.3). Windows will den Schlüssel dafür beim
  Benutzer abgelegt haben: Das geschieht beim Einlesen, und am Ende des Programms (auch bei
  Strg+C) wird er dort wieder gelöscht.

Was noch fehlt: Verbindungen, die bei HTTP offen bleiben (nach jeder Antwort wird zugemacht),
Inhalte in Stücken (`Transfer-Encoding: chunked` gibt 501) und gepackte Antworten. Der Inhalt
einer Anfrage und eine Nachricht am Sockn kommen als Text an: Für Bilder zum Hochladen ist das
nichts. Bricht eine Funktion zu einem Weg mit einer Meldung ab, hört das ganze Programm auf. Einen
Sockn als Gast aufmachen (von OIDA aus zu einem anderen Wirt) geht noch nicht. Beim sicheren Wirt
schickt Windows die Zertifikate zwischen dem eigenen und der bekannten Stelle nicht mit (Linux
schon): Für ein gekauftes Zertifikat ist darum Linux die bessere Wahl. Zertifikate nimmt der Wirt
nur als `.pfx` oder `.p12`.

Darunter: Der Wirt ist in OIDA geschrieben ([`bibliothek/wirt.oida`](bibliothek/wirt.oida)), mit
[Threads und Kanälen](#nebenbei-mehrere-dinge-gleichzeitig): Einer nimmt Verbindungen an, einige
lesen Anfragen, einige schicken Antworten; dazwischen liegen Kanäle. Gehorcht wird über IPv4 und,
wo es das gibt, über IPv6 (`localhost` ist oft das zweite).

### Nebenbei: mehrere Dinge gleichzeitig

Mit `NEBNBEI` läuft eine Funktion in einem eigenen Thread, während das Programm weitermacht.
`WOAT AUF` wartet, bis sie fertig ist, und gibt, was sie zurückgegeben hat.

```
BRAUCH nebnbei OIDA

FUNKTIAUN zöh_prim(erste ZOI, letzte ZOI) GIBT ZRUCK ZOI
    # ... zählt die Primzahlen von erste bis letzte
PASST SCHO

SOG AU a = NEBNBEI zöh_prim(1, 2_500_000) OIDA           # läuft ab jetzt in einem eigenen Thread
SOG AU b = NEBNBEI zöh_prim(2_500_001, 5_000_000) OIDA   # ... und das gleichzeitig in einem zweiten
SCHREIB(WOAT AUF a + WOAT AUF b) OIDA                     # 348513
```

**Die eine Regel: Zwei Threads teilen sich nie einen Wert.** Was eine Funktion bei `NEBNBEI`
mitbekommt, ist ihre eigene Kopie, mit allem, was daran hängt. Ändert sie eine Liste, merkt der
Aufrufer davon nichts, und umgekehrt:

```
FUNKTIAUN häng_au(liste LISTN VON ZOI) GIBT ZRUCK LISTN VON ZOI
    HAU EINE(liste, 99) OIDA
    GIB ZRUCK liste OIDA
PASST SCHO

SOG AU meine = [1, 2, 3] OIDA
SOG AU aufgab = NEBNBEI häng_au(meine) OIDA
SCHREIB(WOAT AUF aufgab, meine) OIDA                      # [1, 2, 3, 99] [1, 2, 3]
```

Darum kann in OIDA nicht passieren, was Threads in C#, Java oder C++ schwer macht: dass zwei
gleichzeitig dasselbe ändern und es niemand merkt. Sperren (`lock`) gibt es nicht, weil es
nichts zu sperren gibt, und ob das stimmt, prüft schon der Compiler:

```
SOG AU a = NEBNBEI streichl(bello) OIDA
#          A Viech kaun ned zu an aundan Thread (bei NEBNBEI streichl). Zwa Threads teiln si nie
#          an Wert, drum wird kopiert, und des geht mit ZOI, KOMMAZOI, JONA, KETTN, ollem, wos mit
#          STRUKTUR oda AUFZÖHLUNG augsogt is, LISTN, VIELLEICHT und VAZEICHNIS. Fia a KLASSE
#          schreibst da a STRUKTUR mit dem, wos drübn braucht wird.
```

- Hinter `NEBNBEI` steht der Aufruf einer Funktion mit Namen: einer eigenen, einer aus der
  Bibliothek oder einer Vorlage. Eine Methode oder eine Funktion ohne Namen geht nicht (an
  denen hängen Werte, die dann zwei Threads gehören würden).
- Der Typ von `NEBNBEI f()` ist `Aufgab VON <was f zurückgibt>`. So schreibt man ihn, wenn man
  Aufgaben sammelt: `SOG AU olle LISTN VON Aufgab VON ZOI = [] OIDA`.
- **Zurückgeben** darf die Funktion alles, auch ein Objekt oder `... ODA FEHLA`: Wenn sie fertig
  ist, gibt es ihren Thread nicht mehr, und das Ergebnis gehört dem, der wartet. `WOAT AUF`
  steht, wo ein Wert stehen kann: `WOAT AUF a ODA HOID 0`, `PROBIER WOAT AUF a`.
- Das Ergebnis einer Aufgabe gibt es **einmal**. Ein zweites `WOAT AUF` dieselbe Aufgabe ist
  ein Fehler im Programm (`Auf de Aufgab hot scho wer gwoat.`).
- `NEBNBEI f() OIDA` allein startet die Funktion, ohne dass jemand auf sie wartet. Hört das
  Hauptprogramm auf, hören alle Threads auf, auch mitten in der Arbeit.
- Geht in einem Thread etwas schief, wofür es eine Meldung gibt (durch 0 geteilt, eine Stelle,
  die es nicht gibt), hört das ganze Programm damit auf, wie sonst auch.
- Jeder Thread würfelt für sich (`ZUFOI`); mit `SOMEN` kommt trotzdem jedes Mal dasselbe heraus.
- Was ein Thread mit `SCHREIB` ausgibt, kommt als ganze Zeilen an; zwei Threads zerreißen
  einander keine Zeile.

#### Kanäle: Threads reden miteinander

In einen Kanal schickt der eine Werte hinein, der andere holt sie heraus, in derselben
Reihenfolge. Auch das sind Kopien. Einen Kanal selbst kann man mitgeben und verschicken, so oft
man will: Es bleibt derselbe.

```
STRUKTUR Bstöllung
    tisch ZOI
    speisn LISTN VON KETTN
PASST SCHO

# Ein Koch holt Bestellungen, bis keine mehr kommen.
FUNKTIAUN koch(bstöllungen Kanal VON Bstöllung, fertige Kanal VON KETTN) GIBT ZRUCK ZOI
    SOG AU kocht = 0 OIDA
    SOLONG WOAHR TUA
        SOG AU b = aussa_oda_nix(bstöllungen) OIDA        # wartet, bis eine kommt
        WENN b == NIX DAUN
            HAU OB OIDA                                   # der Kanal ist zu und leer: Feierabend
        PASST SCHO
        schick_eine(fertige, $"Tisch {b.tisch} is fertig") OIDA
        kocht += 1 OIDA
    PASST SCHO
    GIB ZRUCK kocht OIDA
PASST SCHO

SOG AU bstöllungen = neicha_kanal VON Bstöllung() OIDA   # der Typ steht dabei
SOG AU fertige = neicha_kanal VON KETTN() OIDA
SOG AU köch = [NEBNBEI koch(bstöllungen, fertige), NEBNBEI koch(bstöllungen, fertige)] OIDA
FIA tisch VON 1 BIS 6 TUA
    schick_eine(bstöllungen, Bstöllung(tisch, ["Schnitzl"])) OIDA
PASST SCHO
moch_zua(bstöllungen) OIDA                               # mehr kommt nicht
FIA JEDE k IN köch TUA
    SCHREIB(WOAT AUF k, "kocht") OIDA
PASST SCHO
```

| | |
|---|---|
| `neicha_kanal VON T()` | ein neuer, leerer Kanal für Werte vom Typ `T`: ein `Kanal VON T` |
| `schick_eine(kanal, wert)` | legt eine Kopie des Werts hinein; wartet nie (in einen Kanal passt beliebig viel) |
| `hol_aussa(kanal)` | der älteste Wert; wartet, bis einer da ist |
| `aussa_oda_nix(kanal)` | dasselbe, aber `NIX`, wenn der Kanal zu und leer ist |
| `aussa_bis(kanal, millisekundn)` | wartet höchstens so lange, sonst `NIX` |
| `aussa_glei(kanal)` | der älteste Wert, wenn gerade einer da ist, sonst `NIX`; wartet nie |
| `moch_zua(kanal)`, `is_zua(kanal)` | zumachen: Es kommt nichts Neues mehr hinein; was drin ist, kann man noch holen |
| `wia_vü_drin(kanal)` | wie viele Werte noch nicht geholt sind |
| `is_fertig(aufgab)` | ist die Funktion schon fertig? Wartet nicht |
| `kerne()` | wie viele Dinge der Rechner wirklich gleichzeitig tun kann |
| `schlof(millisekundn)` | der Thread tut so lange nichts |

- **Wenn alle warten**, geht nie mehr etwas weiter: Jeder Thread wartet auf einen Kanal, einen
  [Topf](#ein-topf-ein-wert-für-alle-threads) oder eine Aufgabe, und keiner ist mehr da, der
  etwas schicken, zurücklegen oder fertig werden könnte. In
  anderen Sprachen hängt das Programm dann für immer. OIDA merkt es und hört auf:
  `Heast! Jetzt woatn olle, und kana tuat mehr wos: ...`
- In einen Kanal, der zu ist, kann man nichts mehr schicken; `hol_aussa` aus einem Kanal, der
  zu und leer ist, ist ein Fehler im Programm. Wer damit rechnet, nimmt `aussa_oda_nix`.
- Mit `BRAUCH nebnbei OIS n` heißt alles `n.name`: `n.Kanal VON ZOI`, `n.neicha_kanal VON ZOI()`.
- Bei einer Funktion mit `VON` kann der Typ jetzt überall dabeistehen, wo er sich nicht ablesen
  lässt: `neicha_kanal VON ZOI()`.

#### Ein Topf: ein Wert für alle Threads

Manchmal sollen mehrere Threads am selben Stand arbeiten: ein Zähler, eine Bestenliste, die
Einstellungen. Dafür gibt es den Topf. In ihm liegt ein Wert, und jeder Thread, der den Topf
hat, kommt dazu.

```
BRAUCH nebnbei OIDA

FUNKTIAUN zöh(topf Topf VON ZOI, wia_oft ZOI) GIBT ZRUCK ZOI
    FIA i VON 1 BIS wia_oft TUA
        rühr_um(topf, FUNKTIAUN(staund ZOI) => staund + 1) OIDA     # in einem Zug: lesen, ändern, zurück
    PASST SCHO
    GIB ZRUCK wia_oft OIDA
PASST SCHO

SOG AU zöhla = neicha_topf(0) OIDA
SOG AU a = NEBNBEI zöh(zöhla, 5000) OIDA
SOG AU b = NEBNBEI zöh(zöhla, 5000) OIDA
SOG AU gsamt = WOAT AUF a + WOAT AUF b OIDA
SCHREIB(schau_eine(zöhla)) OIDA             # 10000: keine Runde ist verloren gegangen
```

| Funktion | Was sie tut |
|---|---|
| `neicha_topf(wert)` | ein neuer Topf, in dem eine Kopie des Werts liegt |
| `schau_eine(topf)` | eine Kopie von dem, was drin liegt |
| `leg_eine(topf, wert)` | legt etwas Neues hinein; was vorher drin war, ist weg |
| `rühr_um(topf, wia)` | ändert in einem Zug: `wia` bekommt den Wert und gibt den neuen zurück (der kommt auch heraus) |

- **Die eine Regel gilt weiter:** Zwei Threads teilen sich nie einen Wert. Wer hineinschaut,
  bekommt eine Kopie; ändert er die, ändert er den Topf nicht. Was man hineinlegt, wird kopiert.
- **`rühr_um` ist der Grund, warum es den Topf gibt:** Solange `wia` läuft, hat dieser Thread den
  Topf für sich allein. Jeder andere, der hineinschauen oder ändern will, wartet. Zwischen
  "nachschauen" und "ändern" kann darum kein anderer dazwischenkommen, anders als bei
  `leg_eine(topf, schau_eine(topf) + 1)`: Da ginge verloren, was ein anderer inzwischen
  hineingelegt hat.
- `wia` soll kurz sein und den Topf in Ruhe lassen: `rühr_um` oder `schau_eine` mit demselben
  Topf darin ist ein Fehler im Programm, das mit einer Meldung aufhört. Wartet `wia` auf einen
  Kanal, und alle anderen warten auf den Topf, greift ["Wenn alle warten"](#kanäle-threads-reden-miteinander).
- Den Topf selbst kann man kopieren, mitgeben und verschicken wie einen Kanal: Es bleibt
  derselbe Topf.
- Hinein geht, was sich kopieren lässt (dasselbe wie bei Kanälen), also keine Objekte einer
  `KLASSE`. Für einen gemeinsamen Stand schreibt man eine `STRUKTUR`.
- Jedes Hineinschauen und Ändern kopiert den ganzen Wert. Für einen Zähler oder einen kleinen
  Stand ist das nichts; eine Liste mit einer Million Einträgen gehört nicht in einen Topf, an dem
  tausendmal in der Sekunde gerührt wird.

#### Ein Server für viele zugleich

Offene Dateien und Verbindungen gelten im ganzen Programm. Mitgegeben wird ihre Nummer (ein
Objekt kann ja nicht zu einem anderen Thread), drüben macht man daraus wieder die Verbindung:

```
BRAUCH nebnbei OIDA
BRAUCH netz OIDA

FUNKTIAUN bedien(numma ZOI)
    SOG AU gost = Vabindung(numma) OIDA
    SOLONG WOAHR TUA
        SOG AU zeile = gost.zeile() OIDA
        WENN zeile == NIX DAUN
            HAU OB OIDA
        PASST SCHO
        PROBIER gost.schick_zeile(SCHREI(zeile))
        WONNS SCHIEFGEHT
            HAU OB OIDA
        PASST SCHO
    PASST SCHO
    gost.zua() OIDA
PASST SCHO

FUNKTIAUN server() GIBT ZRUCK NIX ODA FEHLA
    SOG AU horcha = PROBIER horch(4711) OIDA
    SOLONG WOAHR TUA
        SOG AU gost = PROBIER horcha.nächsta() OIDA      # wartet, bis jemand kommt
        NEBNBEI bedien(gost.numma) OIDA                   # ... und horcht gleich wieder
    PASST SCHO
PASST SCHO
```

Eine Verbindung oder Datei kann immer nur ein Thread auf einmal verwenden; ein zweiter bekommt
in der Zeit einen `FEHLA` (`De Vabindung braucht grad a aundara Thread.`).

**Wie viel es bringt:** Gemessen an einem Programm, das die Primzahlen bis 5 Millionen zählt (ein
Rechner mit 6 Kernen, die sich als 12 melden; bester von drei Läufen): ohne Threads 1,83
Sekunden, mit zwei Threads 1,07, mit vier 0,64, mit acht 0,50 und mit sechzehn 0,43. Mehr als
viermal so schnell also; zwölfmal geht nicht, weil es nur sechs echte Kerne sind. Einen Thread
starten und auf ihn warten kostet rund 0,15 Millisekunden: Für ganz kurze Arbeiten lohnt es sich
also nicht. Über zwei Kanäle zwischen zwei Threads hin und zurück geht ein Wert gut 400 000 Mal
in der Sekunde (unter Windows und unter Linux gemessen).

Das Beispiel mit beidem, Rechnen auf allen Kernen und Köchen am Kanal:
[`beispiele/nebnbei.oida`](beispiele/nebnbei.oida).

Darunter: Ein Thread ist ein echter Thread des Betriebssystems. Kopiert wird nach der
Beschreibung des Typs, die der Compiler mitgibt (dieselbe wie für JSON und für `==`). Weil kein
Wert zwei Threads gehört, zählen Texte und Listen weiter ohne Sperre mit, und ein Programm ohne
`NEBNBEI` ist so schnell wie vorher.

### Datum und Uhrzeit

```
BRAUCH zeit OIDA

SOG AU z = jetzt() OIDA
SCHREIB(z.tog, z.monat, z.joahr, z.stund) OIDA                # 28 11 2026 22
SCHREIB(zeit_text(z, "WWWW, T. MMMM JJJJ, hh:mm")) OIDA       # Samstag, 28. November 2026, 22:15

SOG AU silvesta = datum(z.joahr, 12, 31) OIDA
SCHREIB(tog_zwischn(z, silvesta), "Tog bis Silvesta") OIDA    # 33 Tog bis Silvesta
SCHREIB(ois_datum(plus_tog(z, 7))) OIDA                       # 05.12.2026

SOG AU geburtstog = PROBIER lies_zeit("14.3.2010") OIDA       # (in einer Funktion, die ODA FEHLA zurückgibt)
```

Eine `Zeit` ist eine Struktur mit dem, was am Kalender und auf der Uhr steht: `joahr`, `monat`
(1 bis 12), `tog`, `stund` (0 bis 23), `minutn`, `sekundn`, `millis`. Man kann sie auch selbst
bauen (`Zeit(2026, 11, 28, 22, 15, 0, 0)`), mit `==` vergleichen, in Listen legen und als
[JSON](#json) schreiben. Eine Zeitzone kennt sie nicht.

| Funktion | Ergebnis |
|---|---|
| `jetzt()`, `jetzt_utc()` | wie spät es ist: auf der Uhr am Rechner, in Weltzeit |
| `datum(joahr, monat, tog)` | dieser Tag um 0 Uhr |
| `nur_datum(z)` | der Tag von `z` um 0 Uhr |
| `plus_tog(z, n)`, `plus_stundn`, `plus_minutn`, `plus_sekundn`, `plus_millis` | so viel später (mit einer negativen Zahl: früher) |
| `plus_monat(z, n)`, `plus_joahr(z, n)` | so viele Monate oder Jahre später; gibt es den Tag dort nicht, der letzte des Monats (31.1. plus ein Monat: 28.2.) |
| `tog_zwischn(a, b)` | Tage von `a` bis `b` nach dem Kalender (von gestern 23 Uhr bis heute 1 Uhr: einer) |
| `sekundn_zwischn(a, b)`, `millis_zwischn(a, b)` | wie viel Zeit von `a` bis `b` vergeht |
| `is_vor(a, b)`, `is_noch(a, b)` | liegt `a` vor `b`, nach `b`? |
| `wochntog(z)` | 1 (Montag) bis 7 (Sonntag) |
| `tog_im_joahr(z)`, `tog_im_monat(joahr, monat)`, `is_schoitjoahr(joahr)` | der wievielte Tag im Jahr; wie viele Tage der Monat hat; gibt es den 29. Februar? |
| `monat_nom(monat)`, `wochntog_nom(wochntog)` | `"Jänner"` bis `"Dezember"`, `"Montag"` bis `"Sonntag"` |
| `zeit_text(z, musta)` | als Text nach einem Muster (siehe unten) |
| `ois_datum(z)`, `ois_uhrzeit(z)`, `ois_iso(z)` | `"28.11.2026"`, `"22:15"`, `"2026-11-28T22:15:03"` |
| `lies_zeit(text)` | liest eine Zeit aus einem Text; `Zeit ODA FEHLA` |
| `gibts_zeit(z)`, `richt_zeit(z)` | gibt es diese Zeit (den 31.2. nicht)? Und in Ordnung gebracht: Der 32. Jänner wird der 1. Februar |
| `staund(z)`, `zeit_aus_staund(zoi)` | die Zeit als eine Zahl (Millisekunden seit dem 1.1.1970, 0 Uhr) und zurück |
| `unix_zeit(z)`, `zeit_aus_unix(sekundn)` | Sekunden seit 1970 in Weltzeit, wie viele Programme einen Zeitpunkt speichern |
| `utc_vasotz(z)` | um wie viele Minuten die Uhr am Rechner der Weltzeit voraus ist (in Österreich 60, im Sommer 120) |
| `stoppuhr()` | Millisekunden seit dem ersten Aufruf; zum Messen, wie lange etwas dauert |

**Das Muster für `zeit_text`:**

| im Muster | wird zu |
|---|---|
| `JJJJ`, `JJ` | das Jahr: `2026`, `26` |
| `MMMM`, `MMM`, `MM`, `M` | der Monat: `November`, `Nov`, `11` (mit 0 davor), `11` |
| `TT`, `T` | der Tag: `05`, `5` |
| `WWWW`, `WW` | der Wochentag: `Samstag`, `Sa` |
| `hh`, `h` | die Stunde: `07`, `7` |
| `mm`, `ss`, `SSS` | Minute, Sekunde, Millisekunde: `03`, `09`, `042` |

Alles andere bleibt stehen. Was zwischen `'` steht, auch: `zeit_text(z, "'um' hh:mm 'Uhr'")`
ergibt `um 22:15 Uhr`.

**`lies_zeit` versteht:** `2026-11-28`, `2026-11-28 22:15`, `2026-11-28T22:15:03`,
`2026-11-28 22:15:03.250`, `28.11.2026`, `28.11.2026 22:15` und `28.11.2026 22:15:03`. Steht
hinten eine Zeitzone (`2026-11-28T21:15:03Z`, `...-05:00`), wird auf die Uhr am Rechner
umgerechnet. Alles andere, auch ein Datum, das es nicht gibt, ist ein `FEHLA`.

```
SOG AU anfang = stoppuhr() OIDA
...
SCHREIB("des hot", stoppuhr() - anfang, "ms dauert") OIDA
```

- Gerechnet wird mit dem Kalender, wie er heute gilt (auch für die Zeit vor 1582), und ohne
  Schaltsekunden.
- `plus_stundn` und die anderen rechnen auf der Uhr: Über die Nacht, in der die Uhr umgestellt
  wird, sind "24 Stunden später" dieselbe Uhrzeit am nächsten Tag, obwohl in Wirklichkeit 23 oder
  25 Stunden vergehen. Wer es genau braucht, rechnet mit `unix_zeit`.
- Die Namen der Monate und Wochentage sind fest (Deutsch, mit `Jänner`); sie kommen nicht aus dem Wörterbuch.
- Andere Zeitzonen als die des Rechners und die Weltzeit gibt es nicht.

Ein Beispiel: [`beispiele/kalenda.oida`](beispiele/kalenda.oida) druckt den Kalender des Monats.

### Muster in Texten (reguläre Ausdrücke)

```
BRAUCH musta OIDA

SCHREIB(passt_ganz("2026-11-28", @"\d{4}-\d\d-\d\d")) OIDA                 # WOAHR

SOG AU t = find_ans("Tel: 0664 1234567", @"(\d{4}) (\d+)") OIDA
WENN t != NIX DAUN
    SCHREIB(t.text, t.wo, t.gruppn) OIDA                                   # 0664 1234567 5 ["0664", "1234567"]
PASST SCHO

SCHREIB(ersetz_musta("am 28.11.2026", @"(\d+)\.(\d+)\.(\d+)", "$3-$2-$1")) OIDA    # am 2026-11-28
SCHREIB(teil_musta("ans, zwa;drei", @"\s*[,;]\s*")) OIDA                   # ["ans", "zwa", "drei"]
```

Ein Muster beschreibt, wie ein Stück Text aussieht: "vier Ziffern, ein Strich, zwei Ziffern".
Man schreibt es am besten mit `@` davor, dann steht jeder Rückstrich für sich.

| Funktion | Ergebnis |
|---|---|
| `passt_ganz(text, musta)` | passt das Muster auf den ganzen Text? |
| `kummt_vua(text, musta)` | kommt es irgendwo vor? |
| `find_ans(text, musta)` | der erste Treffer, oder `NIX` |
| `find_olle(text, musta)` | alle Treffer von vorne nach hinten, als `LISTN VON Treffa` |
| `ersetz_musta(text, musta, ersotz)` | jeder Treffer ersetzt; im Ersatz ist `$1` die erste Klammer, `$0` der ganze Treffer, `$$` ein Dollarzeichen |
| `ersetz_musta_mit(text, musta, f)` | jeder Treffer ersetzt durch das, was `f(treffa)` liefert |
| `teil_musta(text, musta)` | der Text, an den Treffern zerlegt |
| `musta_fehla(musta)` | `NIX`, wenn das Muster stimmt; sonst, was daran falsch ist |

Ein `Treffa` hat `text` (was gefunden wurde), `wo` (die Stelle im Text, gezählt ab 0 in Zeichen)
und `gruppn` (was die Klammern im Muster gefunden haben; `gruppn[0]` ist die erste Klammer, und
war eine nicht dran, steht dort ein leerer Text).

**Was ein Muster kann:**

| im Muster | passt auf |
|---|---|
| `a` | genau dieses Zeichen |
| `.` | irgendein Zeichen (außer einem Zeilenende) |
| `\d`, `\w`, `\s` | eine Ziffer; ein Buchstabe, eine Ziffer oder `_`; ein Leerraum |
| `\D`, `\W`, `\S` | jeweils alles andere |
| `[abc]`, `[a-z]`, `[^0-9]` | eines dieser Zeichen; eines aus dem Bereich; keines davon |
| `^`, `$`, `\b` | den Anfang, das Ende, die Grenze zwischen Wort und Nicht-Wort |
| `a*`, `a+`, `a?` | beliebig oft, mindestens einmal, einmal oder gar nicht |
| `a{3}`, `a{2,}`, `a{2,5}` | genau dreimal, mindestens zweimal, zwei- bis fünfmal |
| `a*?`, `a+?`, `a??` | dasselbe, aber so wenig wie möglich |
| `(ab)`, `(?:ab)` | eine Klammer, die sich merkt, was sie findet; eine, die sich nichts merkt |
| `a\|b` | das eine oder das andere |
| `\.`, `\(`, `\\` | ein Zeichen, das sonst etwas bedeutet, als es selbst |
| `(?i)` ganz vorne | Groß und Klein zählen gleich; `(?s)`: der Punkt nimmt auch ein Zeilenende; `(?m)`: `^` und `$` gelten an jeder Zeile |

- **Immer schnell:** Die Suche dauert nie länger als Länge des Textes mal Größe des Musters. Ein
  Muster wie `(a+)+b`, an dem Maschinen mit Zurückgehen (in C#, Java und JavaScript die Vorgabe)
  bei einem langen Text praktisch hängen bleiben, ist hier harmlos. Der Preis dafür: Rückverweise
  (`\1`) und Vor- und Rückschau (`(?=...)`) gibt es nicht.
- **Ein Muster, das nicht stimmt,** bricht das Programm mit einer Meldung ab (`Des Musta "(a"
  stimmt ned: Do fehlt a )`). Kommt ein Muster von außen, fragt man vorher `musta_fehla`.
- Bei mehreren Möglichkeiten gewinnt der Treffer, der am weitesten links beginnt, und bei einer
  Auswahl der Zweig, der zuerst dasteht (`a|ab` findet in `ab` nur `a`).
- Klammern mit Namen gibt es noch nicht. `\d` meint die Ziffern 0 bis 9, `\w` jeden Buchstaben
  (auch `ö` und `ß`).

Ein Beispiel: [`beispiele/logbuach.oida`](beispiele/logbuach.oida) zerlegt ein Logbuch.

### Eine Datenbank: SQLite

`BRAUCH datnbank OIDA` gibt dem Programm eine ganze Datenbank, in einer einzigen Datei und ohne
Server: [SQLite](https://www.sqlite.org/). Gefragt wird in SQL.

```
BRAUCH datnbank OIDA

FUNKTIAUN haupt() GIBT ZRUCK NIX ODA FEHLA
    SOG AU db = PROBIER Datnbank.auf("spü.db") OIDA          # gibt es die Datei nicht, wird sie angelegt
    PROBIER db.fiahr_aus("CREATE TABLE IF NOT EXISTS bestn (nam TEXT, punkte INTEGER)") OIDA
    PROBIER db.fiahr_aus("INSERT INTO bestn VALUES (?, ?)", [dbwert("Mitzi"), dbwert(17)]) OIDA

    SOG AU beste = PROBIER db.frog("SELECT nam, punkte FROM bestn WHERE punkte > ? ORDER BY punkte DESC", [dbwert(10)]) OIDA
    FIA JEDE zeiln IN beste TUA
        SCHREIB(zeiln.text("nam"), zeiln.ganze("punkte")) OIDA       # Mitzi 17
    PASST SCHO
    db.zua() OIDA
PASST SCHO

PROBIER haupt()
WONNS SCHIEFGEHT f
    SCHREIB("Des woa nix:", f.meldung) OIDA
PASST SCHO
```

**Werte gehören nicht in den Text vom SQL.** Für jeden Wert steht im SQL ein `?`, und die Werte
kommen als Liste dahinter, der Reihe nach. So kann ein Name wie `O'Brien` oder
`x'; DROP TABLE bestn; --` nichts anstellen: Er ist für die Datenbank immer nur ein Text.
`dbwert(...)` macht aus einer `ZOI`, einer `KOMMAZOI`, einer `KETTN`, einem `JONA` (wird 1
oder 0) oder einer `LISTN VON ZOI` (rohe Bytes, in SQL: `BLOB`) einen Wert für die Datenbank;
"nichts" (in SQL: `NULL`) ist `DbWert.LAAR`. Stimmt die Zahl der Werte nicht mit der Zahl der `?`
überein, ist das ein `FEHLA`.

| Die Datenbank | |
|---|---|
| `Datnbank.auf(pfad)` | macht die Datenbank in dieser Datei auf (oder legt sie an); `Datnbank ODA FEHLA` |
| `Datnbank.im_speicha()` | eine Datenbank nur im Speicher: mit `zua()` ist sie weg |
| `db.fiahr_aus(sql, werte)` | führt SQL aus, das nichts zurückgibt (`CREATE`, `INSERT`, `UPDATE`, `DELETE` ...), auch mehrere Anweisungen mit `;` dazwischen; gibt zurück, wie viele Zeilen die letzte geändert hat |
| `db.frog(sql, werte)` | stellt eine Frage (`SELECT`) und gibt die Zeilen der Antwort als Liste zurück |
| `db.frog_zoi(sql, werte)` | für Fragen mit genau einer Zahl als Antwort: `SELECT COUNT(*) FROM bestn` |
| `db.fia_jede(sql, werte, funktion)` | stellt eine Frage und ruft die Funktion für jede Zeile auf, eine nach der anderen; gibt zurück, wie viele es waren |
| `db.fia_jede_solong(sql, werte, funktion)` | genauso, aber die Funktion sagt nach jeder Zeile, ob sie noch eine will (`FOISCH`: Schluss) |
| `frog_ois VON Typ(db, sql, werte)` | stellt eine Frage und gibt jede Zeile als `STRUKTUR` zurück: `LISTN VON Typ ODA FEHLA` |
| `db.letzte_numma()` | die Nummer (`rowid`) der Zeile, die zuletzt mit `INSERT` dazugekommen ist |
| `db.is_offn()`, `db.zua()` | ist sie offen; zumachen (ein zweites Mal schadet nicht) |
| `sqlite_fassung()` | welche Fassung von SQLite da ist, zum Beispiel `"3.46.1"` |

Die Liste der Werte kann man weglassen, wenn im SQL kein `?` steht. Was schiefgeht (ein Fehler im
SQL, eine Tabelle, die es nicht gibt, eine Datei, die sich nicht anlegen lässt), kommt als
[`FEHLA`](#fehler-fehla-und-probier) zurück, mit der Meldung von SQLite.

| Eine Zeile der Antwort (`DbZeiln`) | |
|---|---|
| `zeiln.text("nam")` | der Text in der Spalte; eine Zahl kommt als Text, bei `NULL` kommt `""` |
| `zeiln.ganze("punkte")` | die ganze Zahl; bei `NULL` kommt 0 |
| `zeiln.komma("schnitt")` | die Kommazahl (auch, wenn dort eine ganze Zahl steht); bei `NULL` kommt 0.0 |
| `zeiln.bytes("büd")` | die rohen Bytes (`BLOB`) als `LISTN VON ZOI`; bei `NULL` kommt eine leere Liste |
| `zeiln.is_laar("notiz")` | steht in der Spalte nichts (`NULL`)? |
| `zeiln.wert("nam")` | der Wert, wie er dasteht: ein `DbWert` (`LAAR`, `GANZ(zoi)`, `KOMMA(zoi)`, `TEXT(inhalt)` oder `BYTES(liste)`) für [`JE NOCHDEM`](#nach-fällen-je-nochdem) |
| `zeiln.spoitn()` | die Namen der Spalten |
| `zeiln_ois VON Typ(zeiln)` | die Zeile als `STRUKTUR`: `Typ ODA FEHLA` |
| `zeiln.ois_json()` | die Zeile als JSON: `{"nam":"Mitzi","punkte":17}` |

Die Spalte heißt so wie im SQL; mit `AS` gibt man ihr einen Namen (`SELECT COUNT(*) AS wia_vü`).
Eine Spalte, die es nicht gibt, oder `ganze()` bei einer Spalte, in der ein Text steht, ist ein
Fehler im Programm: Es hört mit einer Meldung auf (`De Spoitn 'punkt' gibt's in dera Zeiln ned.
Es gibt: nam, punkte.`).

**Eine Zeile als STRUKTUR.** Statt jede Spalte einzeln zu holen, sagt man, was eine Zeile ist:

```
STRUKTUR Bestn
    nam KETTN
    punkte ZOI
    notiz VIELLEICHT KETTN          # darf in der Datenbank leer sein
    dabei JONA                      # in der Datenbank 1 oder 0
PASST SCHO

SOG AU beste = PROBIER frog_ois VON Bestn(db, "SELECT * FROM bestn ORDER BY punkte DESC") OIDA
FIA JEDE ana IN beste TUA
    SCHREIB(ana.nam, ana.punkte) OIDA
PASST SCHO
```

Jedes Feld bekommt den Wert aus der Spalte, die so heißt wie es. Spalten ohne Feld bleiben weg.
Fehlt zu einem Feld die Spalte, ist eine Spalte leer, deren Feld kein `VIELLEICHT` hat, oder
passt die Art nicht (ein Text, wo eine Zahl hingehört), ist das ein `FEHLA`: `In da Zeiln fehlt
'punkte'.` Rohe Bytes kommen in ein Feld `LISTN VON ZOI`.

**Stück für Stück.** `db.frog` holt die ganze Antwort auf einmal. Für eine Antwort mit sehr vielen
Zeilen nimmt man `fia_jede`: Da liegt immer nur die eine Zeile im Speicher, die gerade dran ist.

```
SOG AU summe = 0 OIDA
PROBIER db.fia_jede("SELECT punkte FROM bestn", [], FUNKTIAUN(z DbZeiln) => summe += z.ganze("punkte")) OIDA
```

Die Liste der Werte steht hier immer da (auch leer: `[]`), weil die Funktion danach kommt. Mit
`fia_jede_solong` gibt die Funktion `WOAHR` zurück, solange sie noch eine Zeile will; nach `FOISCH`
wird der Rest der Antwort gar nicht erst geholt.

**Alles oder nichts.** Mehrere Änderungen, die zusammengehören, kommen zwischen `BEGIN` und
`COMMIT`; mit `ROLLBACK` ist alles seit `BEGIN` wieder weg. Viele `INSERT` hintereinander sind so
auch viel schneller.

```
PROBIER db.fiahr_aus("BEGIN") OIDA
PROBIER db.fiahr_aus("UPDATE konto SET staund = staund - ? WHERE wer = ?", [dbwert(50), dbwert("Franz")]) OIDA
PROBIER db.fiahr_aus("UPDATE konto SET staund = staund + ? WHERE wer = ?", [dbwert(50), dbwert("Resi")]) OIDA
PROBIER db.fiahr_aus("COMMIT") OIDA
```

Was man wissen muss:

- SQLite muss auf dem Rechner sein. Unter Windows 10 und 11 ist es das immer (`winsqlite3.dll`
  gehört zu Windows), unter Linux fast immer (sonst `sudo apt install libsqlite3-0`). Ein eigenes
  Paket zum Übersetzen braucht man nicht.
- Diese Bibliothek ist ganz in OIDA geschrieben ([`bibliothek/datnbank.oida`](bibliothek/datnbank.oida)):
  Sie ruft die Funktionen von SQLite über [`VON DRAUSSN`](#c-bibliotheken-aufrufen-von-draussn)
  auf. Für eine andere C-Bibliothek kann man es genauso machen.
- Ein Text mit einem 0-Byte darin endet für die Datenbank dort: Für so etwas sind rohe Bytes da
  (`dbwert(liste)` hinein, `zeiln.bytes(...)` heraus). Sie gehen Byte für Byte durch OIDA, das
  ist für Bilder gut und für hunderte Megabyte nicht.
- Eine `Datnbank` gehört dem Thread, der sie aufgemacht hat.

Ein Beispiel: [`beispiele/kassabuach.oida`](beispiele/kassabuach.oida).

### Ein Fenster: zeichnen, Tasten und Maus

Mit `BRAUCH fensta OIDA` bekommt das Programm ein eigenes Fenster. Gezeichnet wird mit Direct2D,
also von der Grafikkarte; das Programm bleibt eine einzelne `.exe` (das Spiel unten hat 420 KB).

```
BRAUCH fensta OIDA
BRAUCH ton OIDA
BRAUCH mathe OIDA

fensta_auf("Boi", 800, 600) OIDA
SOG AU x = 400.0 OIDA
SOG AU y = 300.0 OIDA

SOLONG fensta_offn() TUA
    # Bewegen: 300 Bildpunkte in der Sekunde, auf jedem Rechner gleich schnell.
    SOG AU weg = 300.0 * büd_zeit() OIDA
    WENN taste("LINKS") DAUN x -= weg OIDA PASST SCHO
    WENN taste("RECHTS") DAUN x += weg OIDA PASST SCHO
    WENN taste("AUFFE") DAUN y -= weg OIDA PASST SCHO
    WENN taste("OBE") DAUN y += weg OIDA PASST SCHO
    x = klemm(x, 30.0, fensta_breite() - 30.0) OIDA
    y = klemm(y, 30.0, fensta_höhe() - 30.0) OIDA
    WENN taste_neich("LAA") DAUN
        ton_gleitend("eckig", 880.0, 220.0, 0.15, 0.5) OIDA
    PASST SCHO
    WENN taste("ESC") DAUN fensta_zua() OIDA PASST SCHO

    # Zeichnen: zuerst alles übermalen, dann von hinten nach vorne.
    foab(20, 20, 40) OIDA
    hintagrund() OIDA
    foab_hex("#ffc800") OIDA
    kreis(x, y, 30) OIDA
    foab(255, 255, 255) OIDA
    schrift(20) OIDA
    text_links(10, 10, "Pfeiltasten: bewegn, Leertaste: Ton, ESC: aus") OIDA
PASST SCHO
```

`fensta_offn()` ist der Takt des Programms: Es zeigt, was seit dem letzten Aufruf gezeichnet
wurde, wartet auf den Bildschirm (meist 60 Bilder in der Sekunde), schaut nach Tasten und Maus
und beginnt ein neues Bild. Sobald jemand das Fenster zumacht, gibt es `FOISCH` zurück.

Der Punkt (0, 0) ist links oben, x geht nach rechts, y nach unten, eine Einheit ist ein Bildpunkt.
Winkel sind im Bogenmaß (`in_bogn(90)` aus `mathe` rechnet um). Wo eine `KOMMAZOI` verlangt ist,
geht auch eine `ZOI`.

| Fenster und Zeit | |
|---|---|
| `fensta_auf(titl, breite, höhe)` | macht das Fenster auf (eines pro Programm) |
| `fensta_offn()` | siehe oben; gehört in die Bedingung der Schleife |
| `fensta_zua()` | macht es zu: das nächste `fensta_offn()` gibt `FOISCH` |
| `fensta_breite()`, `fensta_höhe()` | die Größe jetzt (man kann das Fenster größer ziehen) |
| `zeit()` | Sekunden, seit das Fenster offen ist |
| `büd_zeit()` | Sekunden, die das letzte Bild gedauert hat; damit rechnet man Bewegungen |

| Farbe | |
|---|---|
| `foab(rot, grün, blau)` | die Farbe für alles, was danach kommt, je 0 bis 255 |
| `foab_hex("#ff8800")` | wie im Web, auch kurz (`"#f80"`) und mit Deckung (`"#ff880080"`) |
| `deckung(wert)` | 1 deckt ganz, 0 ist unsichtbar; gilt, bis man es ändert |

| Zeichnen | |
|---|---|
| `hintagrund()` | füllt das ganze Fenster |
| `rechteck(x, y, breite, höhe)` | gefüllt; (x, y) ist die linke obere Ecke |
| `rechteck_rund(x, y, breite, höhe, radius)` | mit runden Ecken |
| `rechteck_rand(x, y, breite, höhe, dicke)` | nur der Rand |
| `rechteck_rund_rand(x, y, breite, höhe, radius, dicke)` | nur der Rand, mit runden Ecken |
| `kreis(x, y, radius)`, `ellipsn(x, y, radius_x, radius_y)` | gefüllt; (x, y) ist die Mitte |
| `kreis_rand(x, y, radius, dicke)` | nur die Kreislinie |
| `bogn(x, y, radius, von_winkl, bis_winkl, dicke)` | ein Stück Kreislinie (0 zeigt nach rechts, weiter im Uhrzeigersinn) |
| `linie(x1, y1, x2, y2, dicke)` | |
| `dreieck(x1, y1, x2, y2, x3, y3)` | gefüllt |
| `vieleck(punkte)` | gefüllte Form durch die Punkte `[x, y, x, y, ...]` |
| `linienzug(punkte, dicke, zua)` | Linien von Punkt zu Punkt; mit `zua = WOAHR` zurück zum ersten |
| `gstrichlt(strich, lückn)` | Ränder und Linien sind ab jetzt gestrichelt: so lang der Strich, so lang die Lücke |
| `durchzogn()` | ... und ab jetzt wieder durchgezogen |
| `linien_rund(jo)` | Linien und Ränder haben ab jetzt runde Enden und Ecken (`WOAHR`) oder wieder eckige (`FOISCH`) |

| Farbverläufe, Mischen, Leuchten | |
|---|---|
| `valauf_grod(x1, y1, x2, y2)` | statt einer Farbe ein Übergang vom ersten Punkt zum zweiten |
| `valauf_rund(x, y, innen, außn)` | ... oder von der Mitte nach außen, vom inneren zum äußeren Radius |
| `valauf_foab(stö, foab, deckung)` | die Farbe an einer Stelle des Wegs (0 ist der Anfang, 1 das Ende) |
| `mischn_dazua()`, `mischn_normal()` | Farben zusammenzählen statt übereinanderlegen: Wo sich zwei Lichter treffen, wird es heller |
| `leuchtn(weitn, foab, deckung)`, `leuchtn_aus()` | alles, was danach gezeichnet wird, bekommt einen weichen Schein |

```
valauf_rund(400, 300, 0, 120) OIDA         # ein Lichtfleck: innen hell, außen nichts
valauf_foab(0, "#33ccff", 0.8) OIDA
valauf_foab(1, "#33ccff", 0) OIDA
kreis(400, 300, 120) OIDA

leuchtn(24, "#33ccff", 1) OIDA             # Schrift mit Neonschein
foab_hex("#ffffff") OIDA
text_mittig(400, 300, "ROGUEWAVE") OIDA
leuchtn_aus() OIDA
```

Ein Verlauf gilt, bis wieder `foab()` oder `foab_hex()` kommt. Mischen und Leuchten gelten bis zum
Ende des Bildes oder bis man sie abschaltet.

| Freie Formen und Ausschnitte | |
|---|---|
| `form_anfang()` | eine neue Form beginnt |
| `form_geh(x, y)` | hierhin, ohne zu zeichnen |
| `form_linie(x, y)` | eine gerade Linie hierher |
| `form_kurvn(zx, zy, x, y)` | eine Kurve nach (x, y), die sich zu (zx, zy) hin biegt |
| `form_kurvn3(z1x, z1y, z2x, z2y, x, y)` | eine Kurve mit zwei Punkten, zu denen sie sich biegt |
| `form_bogn(x, y, radius, von_winkl, bis_winkl)` | ein Stück Kreis |
| `form_zua()` | zurück zum Anfang dieses Teils |
| `form_fülln()`, `form_rand(dicke)` | die Form füllen, ihre Linie zeichnen (beides nacheinander geht) |
| `ausschnitt_rechteck(x, y, breite, höhe)` | ab jetzt wird nur in diesem Rechteck gezeichnet |
| `ausschnitt_rund(x, y, breite, höhe, radius)`, `ausschnitt_kreis(x, y, radius)` | ... oder nur in dieser Form |
| `ausschnitt_aus()` | der zuletzt gesetzte Ausschnitt gilt nicht mehr |

| Bilder | |
|---|---|
| `lod_büd(pfad)` | liest ein Bild aus einer Datei (PNG, JPG, BMP, GIF): `Büd ODA FEHLA` |
| `neichs_büd(breite, höhe)` | ein leeres, durchsichtiges Bild zum Hineinzeichnen |
| `moi_büd(büd, x, y)` | legt das Bild in seiner Größe hin; (x, y) ist die linke obere Ecke |
| `moi_büd_groß(büd, x, y, breite, höhe)` | ... in das Rechteck gestreckt |
| `moi_büd_stickl(büd, qx, qy, qb, qh, x, y, breite, höhe)` | nur ein Stück vom Bild |
| `moi_in(büd)`, `moi_ins_fensta()` | ab jetzt landet alles Gezeichnete im Bild; und wieder im Fenster |
| `büd_laar(büd)`, `büd_weg(büd)` | das Bild leeren; das Bild hergeben |
| `büd_glott(jo)` | vergrößerte Bilder weich (`WOAHR`) oder mit sichtbaren Kästchen (`FOISCH`) |

Ein `Büd` hat die Felder `breite` und `höhe`. Geladen wird, wenn das Fenster schon offen ist:

```
SOG AU figur = lod_büd(programm_ordna() + "figur.png") OIDA    # Büd ODA FEHLA
PROBIER b = figur
    moi_büd(b, 100, 100) OIDA
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA
PASST SCHO
```

Etwas Aufwendiges, das sich nicht ändert (ein Hintergrund), zeichnet man einmal mit `moi_in` in
ein Bild und legt dann in jedem Bild nur noch das hin.

| Text | |
|---|---|
| `schrift(größe)`, `schrift_fett(größe)` | die Schrift für alles, was danach kommt (Höhe in Bildpunkten) |
| `text_links(x, y, inhalt)` | (x, y) ist die linke obere Ecke |
| `text_mittig(x, y, inhalt)` | (x, y) ist die Mitte |
| `text_rechts(x, y, inhalt)` | (x, y) ist die rechte obere Ecke |
| `text_links_mitte(x, y, inhalt)` | der Text fängt bei x an, y ist seine halbe Höhe |
| `text_rechts_mitte(x, y, inhalt)` | der Text hört bei x auf, y ist seine halbe Höhe |
| `text_drüba(x, y, inhalt)`, `text_drunta(x, y, inhalt)` | mittig über bzw. unter dem Punkt |
| `text_breite(inhalt)` | wie breit der Text in der aktuellen Schrift wird |

Die Schrift ist unter Windows Segoe UI; bunte Zeichen (Emoji wie 🏆 oder 🔥) gehen dort im Text und
bleiben bunt. Unter Linux ist es die Schrift, die das System für `sans-serif` hergibt, und nur
diese eine: Zeichen, die sie nicht hat (die meisten Emoji), erscheinen dort als Kästchen.

| Verschieben, drehen, vergrößern | |
|---|---|
| `schiab(dx, dy)` | alles danach ist verschoben (eine Kamera: `schiab(-kamera_x, -kamera_y)`) |
| `drah(winkl)` | dreht um (0, 0); vorher dorthin schieben, worum es sich drehen soll |
| `vergrößa(faktor)` | |
| `lage_merkn()`, `lage_zruck()` | merkt sich die Lage und stellt sie wieder her; jedes neue Bild fängt gerade an |

| Tasten und Maus | |
|---|---|
| `taste(name)` | ist die Taste gerade gedrückt? |
| `taste_neich(name)` | ist sie seit dem letzten Bild neu gedrückt worden? (einmal pro Druck) |
| `taste_wieda(name)` | wie `taste_neich`, aber auch immer wieder, solange die Taste gehalten wird (für `"ZRUCK"` und die Pfeile beim Tippen) |
| `eingabe_text()` | was seit dem letzten Bild getippt wurde, als Text: meist `""` oder ein Zeichen |
| `maus_x()`, `maus_y()` | wo die Maus im Fenster ist |
| `maus_taste(knopf)`, `maus_taste_neich(knopf)` | 1 ist links, 2 rechts, 3 die Mitte |
| `maus_radl()` | wie viele Rasten das Mausrad seit dem letzten Bild gedreht wurde (nach unten positiv) |

Tasten heißen `"A"` bis `"Z"`, `"0"` bis `"9"`, `"LINKS"`, `"RECHTS"`, `"AUFFE"`, `"OBE"`, `"LAA"`
(Leertaste), `"ENTER"`, `"ESC"`, `"SHIFT"`, `"STRG"`, `"ALT"`, `"TAB"`, `"ZRUCK"`, `"F1"` bis `"F12"`.

**Text eintippen.** Eine Taste ist ein Platz auf der Tastatur, getippter Text ist, was dabei
herauskommt: mit Umschalt, Umlauten, Sonderzeichen, auf jeder Tastatur richtig. Den liefert
`eingabe_text()`:

```
SOG AU nam = "" OIDA
SOLONG fensta_offn() TUA
    nam += eingabe_text() OIDA                              # was gerade getippt wurde
    WENN taste_wieda("ZRUCK") UND LÄNGN(nam) > 0 DAUN       # Zurück löscht, auch wenn man draufbleibt
        nam = STICKL(nam, 0, LÄNGN(nam) - 1) OIDA
    PASST SCHO
    WENN taste_neich("ENTER") DAUN
        SCHREIB("Servas,", nam) OIDA
    PASST SCHO
    hintagrund() OIDA
    text_links(20, 20, nam + "_") OIDA
PASST SCHO
```

Enter, Zurück, Tab und die Pfeile sind kein Text; die fragt man als Tasten ab.

| Vollbild | |
|---|---|
| `voibüd(jo)` | legt das Fenster über den ganzen Bildschirm (`WOAHR`) oder macht wieder ein gewöhnliches Fenster daraus |
| `is_voibüd()` | ist es gerade so? |

Wie groß das Fenster dann ist, sagen `fensta_breite()` und `fensta_höhe()` (im nächsten Bild).
Üblich ist eine Taste dafür: `WENN taste_neich("F11") DAUN voibüd(NED is_voibüd()) OIDA PASST SCHO`.

Ein ganzes Spiel mit Klassen, Gegnern, Funken, Tönen und einem Bestwert, der in einer Datei
bleibt: [`beispiele/spui/sternfanga.oida`](beispiele/spui/sternfanga.oida).

**Ohne Fenster testen.** Ein Programm mit Fenster lässt sich auch prüfen, ohne dass jemand
davorsitzt. Dafür gibt es Umgebungsvariablen:

| Variable | Wirkung |
|---|---|
| `OIDA_FENSTER_BILDER=<ordner>` | kein Fenster; jedes Bild landet als `bild_001.bmp`, ... im Ordner, die Zeit läuft in festen Schritten von 1/60 Sekunde |
| `OIDA_FENSTER_BILD_JEDES=<n>` | nur jedes n-te Bild speichern |
| `OIDA_FENSTER_ENDE=<n>` | nach n Bildern von selbst zumachen (auch mit echtem Fenster) |
| `OIDA_FENSTER_TASTEN=RECHTS@10-50,LAA@20` | Tasten nach Drehbuch: `RECHTS` in den Bildern 10 bis 50, die Leertaste im Bild 20 |
| `...=MAUS(480;350)@30,KLICK@31,RADL_OBE@40-42` | auch die Maus: hinstellen, klicken (`KLICK2` rechts), am Rad drehen (`RADL_AUFFE` hinauf) |
| `OIDA_SOMEN=<zahl>` | der Zufall fängt immer gleich an |
| `OIDA_TON_AUS=1` | kein Ton |
| `OIDA_FENSTER_PRUEFEN=1` | meldet am Ende, wie lang das Programm für ein Bild gerechnet und gezeichnet hat |
| `OIDA_FENSTER_PRUEFEN=2` | dazu, wie oft jede Zeichenfunktion in einem Bild lief und wie lang |

So spielen die Tests von OIDA die Beispielspiele durch und schauen einzelne Bildpunkte nach.

Für 60 Bilder in der Sekunde hat ein Bild 16,7 Millisekunden. `OIDA_FENSTER_PRUEFEN=1` zeigt, wie
viel davon das eigene Programm braucht:

```
OIDA: 900 Büda; Rechnen und Zeichnen im Schnitt 3.27 ms, am längsten 99.63 ms, 5 moi üba 16 ms; Auzeign im Schnitt 13.52 ms
```

Mit `OIDA_FENSTER_PRUEFEN=2` kommt dazu, wo die Zeit beim Zeichnen bleibt:

```
OIDA: wo de Zeit beim Zeichnen bleibt:
  oida_g_ellipse                  411.4 moi im Büd,   1.550 ms
  oida_g_text                      58.2 moi im Büd,   1.239 ms
  oida_g_linie                    184.9 moi im Büd,   0.591 ms
```

Was ein Programm immer wieder gleich braucht, hebt die Laufzeit auf: die Farben eines Verlaufs,
fertig gesetzte Texte, den Stil für runde Linien. Ein Schein aus einem Farbverlauf, hundertmal im
Bild, kostet darum nicht mehr als hundert Kreise.

### Knöpfe, Textfelder und Listen: BRAUCH knepf

Für Einstellungen, Menüs und kleine Werkzeuge gibt es eine fertige Bedienoberfläche. Sie zeichnet
ins Fenster von `BRAUCH fensta` und funktioniert wie alles dort: In jedem Bild sagt das Programm,
was zu sehen ist, und bekommt gleich die Antwort.

```
BRAUCH fensta OIDA
BRAUCH knepf OIDA

fensta_auf("Eistöllungen", 400, 300) OIDA
SOG AU ui = Obaflächn() OIDA
SOG AU nam = "" OIDA
SOG AU ton_au = WOAHR OIDA
SOG AU laut = 70.0 OIDA
SOG AU stufn = 1 OIDA
SOLONG fensta_offn() TUA
    foab_hex("#141a28") OIDA
    hintagrund() OIDA
    nam = ui.textföd("nam", nam, 20, 20, 240, 36) OIDA
    ton_au = ui.hakal("Ton", ton_au, 20, 70) OIDA
    laut = ui.schieba("laut", laut, 0, 100, 20, 110, 240) OIDA
    stufn = ui.auswoi("stufn", ["Leicht", "Normal", "Schwer"], stufn, 20, 150, 240, 84) OIDA
    WENN ui.knopf("Passt", 20, 250, 120, 40) DAUN
        SCHREIB("Servas,", nam) OIDA
        fensta_zua() OIDA
    PASST SCHO
PASST SCHO
```

Es gibt nichts anzumelden und nichts aufzuräumen: Ein Knopf ist da, solange `knopf(...)` aufgerufen
wird. Die Werte (der Text, das Häkchen, die Lautstärke) gehören dem Programm: Jedes Element bekommt
den Wert hinein und gibt ihn zurück, so wie er nach diesem Bild ist.

| `Obaflächn()` | eine Bedienoberfläche; `x`, `y` sind immer die linke obere Ecke |
|---|---|
| `ui.knopf(text, x, y, breite, höhe)` | ein Knopf; `WOAHR` in dem Bild, in dem er gedrückt wurde (gedrückt und auf ihm wieder losgelassen) |
| `ui.textföd(kennung, inhalt, x, y, breite, höhe)` | ein Textfeld mit einer Zeile; gibt den Inhalt zurück |
| `ui.hakal(text, wert, x, y)` | ein Kästchen zum Anhaken mit Text daneben; gibt zurück, ob es angehakt ist |
| `ui.schieba(kennung, wert, klanst, greßt, x, y, breite)` | ein Schieber für eine Zahl von `klanst` bis `greßt`; gibt die Zahl zurück |
| `ui.auswoi(kennung, zeiln, gwöht, x, y, breite, höhe)` | eine Liste von Texten, eine Zeile gewählt (ihre Stelle ab 0, `-1` für keine); gibt die gewählte Stelle zurück |
| `ui.beschriftung(text, x, y)` | ein Text in der Schrift der Oberfläche |
| `ui.tippt_in(kennung)` | tippt gerade dieses Textfeld? |
| `ui.tipp_in(kennung)` | lässt dieses Textfeld tippen (mit `""` keines) |
| `ui.drüba(x, y, breite, höhe)` | steht die Maus in dem Rechteck? |

- **Kennung.** Was sich die Oberfläche von Bild zu Bild merkt (welches Textfeld tippt, wie weit eine
  Liste gerollt ist), hängt an der Kennung: irgendein Text, für jedes Element ein anderer.
- **Textfeld.** Ein Klick hinein, und es tippt (der Rand leuchtet, ein Strich blinkt). `ZRUCK`
  löscht das letzte Zeichen, `ENTER` oder ein Klick daneben hört auf, `TAB` geht zum nächsten
  Textfeld. Passt der Text nicht hinein, sieht man sein Ende.
- **Liste.** Ein Klick wählt, das Mausrad rollt; rechts zeigt ein Strich, wo man gerade ist.
- **Aussehen.** Farben, Schriftgröße und Rundung sind Felder: `ui.foab_betont = "#ff8800" OIDA`,
  `ui.schrift_greß = 22 OIDA`, `ui.rundung = 0 OIDA`. Es gibt `foab_grund`, `foab_drüba` (Maus
  darüber), `foab_druckt`, `foab_rand`, `foab_schrift` und `foab_betont`.
- Die Elemente stellen Farbe und Schrift um. Wer danach selbst zeichnet, setzt `foab(...)` und
  `schrift(...)` wieder selbst.

Ein ganzes Beispiel: [`beispiele/spui/eistöllungen.oida`](beispiele/spui/eistöllungen.oida).
Die Bibliothek ist ganz in OIDA geschrieben ([`bibliothek/knepf.oida`](bibliothek/knepf.oida)); wer
ein Element braucht, das fehlt, schaut dort ab.

### Töne

`BRAUCH ton OIDA` macht Klänge, wie ein Spiel sie braucht. Sie werden errechnet, nicht aus
Dateien gelesen. Jeder Ton wird von selbst leiser (am Anfang schnell, dann langsamer, wie eine
angeschlagene Saite) und hört auf, mehrere können zugleich laufen, und die Funktionen kommen
sofort zurück.

```
BRAUCH ton OIDA

ton(440.0, 0.3, 0.5) OIDA                              # ein weiches a
wart(0.4) OIDA
ton_gleitend("eckig", 880.0, 220.0, 0.2, 0.5) OIDA     # ein Schuss
wart(0.3) OIDA
rauschn(0.4, 0.5) OIDA                                 # ein Treffer
wart(0.5) OIDA
```

| Funktion | |
|---|---|
| `ton(höhe, dauer, laut)` | ein weicher Ton; Höhe in Hertz (440 ist das a), Dauer in Sekunden, laut von 0 bis 1 |
| `ton_art(art, höhe, dauer, laut)` | Art: `"sinus"`, `"eckig"`, `"säge"`, `"dreieck"`, `"rauschn"` |
| `ton_gleitend(art, von_höhe, bis_höhe, dauer, laut)` | gleitet von einer Höhe zur anderen |
| `rauschn(dauer, laut)` | ein Rauschen |
| `lautstärke(wert)` | für alle Töne zusammen: 0 ist stumm, 1 normal |
| `wart(sekunden)` | Pause; Töne laufen weiter. Hört das Programm auf, hören auch sie auf |
| `ton_zeit()` | die Uhr der Töne in Sekunden; sie läuft ganz gleichmäßig, sobald der erste Ton gespielt wurde |
| `ton_um(wann, art, höhe, dauer, laut)` | ein Ton, der anfängt, wenn die Uhr der Töne bei `wann` steht |
| `ton_gleitend_um(wann, art, von_höhe, bis_höhe, dauer, laut)` | dasselbe für einen gleitenden Ton |

**Musik aus Dateien.** MP3- und WAV-Dateien spielt `ton` auch ab. Ein Stück wird nebenher geladen (das
Programm stockt dabei nicht) und bekommt eine Nummer. Mehrere Stücke können zugleich laufen,
jedes mit eigener Lautstärke; so blendet man von einem ins andere über.

```
BRAUCH ton OIDA
BRAUCH dateien OIDA

SOG AU liadl = musik_lodn(programm_ordna() + "musik/liadl.mp3") OIDA
musik_schleifn(liadl, 0.5, 0, 0) OIDA      # das ganze Stück, immer wieder
# ... später:
musik_stopp(liadl, 1.5) OIDA               # in anderthalb Sekunden ausblenden
```

| Funktion | |
|---|---|
| `musik_lodn(pfad)` | fängt an zu laden und gibt gleich die Nummer vom Stück zurück |
| `musik_zuastand(numma)` | 0: lädt noch, 1: ist da, -1: hat nicht geklappt (`musik_fehla(numma)` sagt, warum) |
| `musik_läng(numma)` | die Länge in Sekunden (0, solange es lädt) |
| `musik_spü(numma, laut)` | spielt das Stück einmal; lädt es noch, fängt es an, sobald es da ist |
| `musik_schleifn(numma, laut, ab_stö, bis_stö)` | spielt von vorne und wiederholt dann den Teil zwischen den zwei Stellen (Sekunden); mit 0 und 0 das ganze Stück |
| `musik_spü_um(wann, numma, laut)`, `musik_schleifn_um(wann, ...)` | dasselbe, mit dem Einsatz als Zeitpunkt auf der Uhr der Töne |
| `musik_laut(numma, laut, sekundn)` | die Lautstärke geht in dieser Zeit auf den neuen Wert |
| `musik_stopp(numma, sekundn)` | wird in dieser Zeit leiser und hört dann auf |
| `musik_rennt(numma)`, `musik_stö(numma)` | läuft es gerade? wo im Stück ist es (Sekunden)? |
| `musik_weg(numma)` | gibt das Stück her |

Die Wiederholung ist auf den Wert genau: Was beim Packen einer MP3-Datei vorne und hinten
dazukommt, wird weggeschnitten (verglichen mit `ffmpeg`, größte Abweichung 1 von 32768).

Mit `ton_um` plant man Musik: In jedem Bild die Noten der nächsten Fünftelsekunde einplanen, und
der Takt bleibt genau, auch wenn das Programm einmal ruckelt.

### Ein ganzes Spiel: RogueWave

![RogueWave in OIDA](beispiele/roguewave/roguewave.png)

[`beispiele/roguewave/`](beispiele/roguewave/) ist ein Survivor-Roguelite, nachgebaut nach einem
Browserspiel in JavaScript: Die Figur schießt von selbst, Gegner kommen in Wellen, für Erfahrung
gibt es Verbesserungen, alle fünf Wellen kommt ein Boss, nach Welle 25 der Endboss.

```
target\release\oida beispiele\roguewave\roguewave.oida --renn
```

WASD oder die Pfeiltasten bewegen, die Leertaste (oder Shift) weicht aus, `1` bis `4` (oder ein
Klick) wählt eine Karte, `ESC` oder `P` macht Pause, `ENTER` startet.

Was alles drin ist:

- **Vier Waffen**, die von selbst arbeiten (Schild, Blitz, Frost, Feuer). Am Anfang sucht man sich
  eine aus. Ab Stufe 5 und mit der passenden Verbesserung entwickelt sich jede weiter
  (Singularity, Storm Chain, Absolute Zero, Inferno), und je zwei spielen ab Stufe 3 zusammen.
- **37 Verbesserungen** in drei Seltenheiten; neben den Karten steht, was die Figur gerade kann
  und was die Karte unter der Maus daran ändern würde.
- **Elf Arten von Gegnern**, von denen manche schießen, springen, zerfallen oder einen Strahl
  drehen, dazu Elite-Gegner. Die drei Bosse kündigen ihre Angriffe an und stehen danach kurz offen
  da; jeder bekommt ein oder zwei zufällige Eigenschaften.
- **Ereignisse** alle drei Wellen (Elite-Welle, Sturm, Brunnen, Hinterhalt, Scherben, Jagd),
  **Power-ups**, die Gegner fallen lassen, drei **Gebiete** mit eigenem Hintergrund und eigener
  Musik, nach dem Sieg ein **Endlos**-Lauf.

| Datei | Was drinsteht |
|---|---|
| `roguewave.oida` | das Hauptprogramm: Fenster auf, und die Schleife für jedes Bild |
| `werte.oida` | die festen Werte (`FIX`): Größen, Tempo, Farben, die Spielarten |
| `dinge.oida` | Spielfigur, Schüsse, Erfahrung, Funken, Schadenszahlen |
| `gegna.oida` | die Gegner: neun Klassen, die vom gewöhnlichen Gegner erben und anders aussehen; wie sie sich bewegen, was ein Treffer anrichtet |
| `bosse.oida` | die sieben Angriffe der Bosse: ankündigen, zuschlagen, offen dastehen |
| `spü.oida` | die Regeln: was in jedem Bild passiert, die Waffen, die Wellen, die Ereignisse |
| `vabessarungen.oida` | die Verbesserungen als Liste (was jede tut, steht als Funktion dabei), das Ziehen nach Seltenheit, die Übersicht |
| `effekte.oida` | Schein, Ringe, Nachbilder, die gemalten Hintergründe, Symbole, Power-ups |
| `klang.oida` | Geräusche (errechnet) und die Musik: welches Stück wo läuft, Abwechseln, Gefahr-Musik bei wenig Leben |
| `bestenlistn.oida` | die fünf besten Läufe je Spielart, in Dateien gemerkt |
| `büdschirm.oida` | alles, was gezeichnet wird: Spielfeld, Anzeige, Anfangsbild, Karten, Pause |
| `musik\`, `haut\` | zehn Musikstücke (MP3) und die Bilder für die Figur, aus dem Original |

Das Programm selbst hat 800 KB; dazu kommen 15 MB Musik, die neben der `.exe` im Ordner `musik`
liegen muss (ohne sie läuft das Spiel stumm weiter). Im dichtesten Getümmel (80 Gegner, alle
Waffen weiterentwickelt, Dauerfeuer) rechnet und zeichnet es ein Bild in rund 6 Millisekunden.

**Der Stand der Vorlage.** Nachgebaut ist das Spielen selbst, wie es im November 2026 im Original
ist. Was dort rundherum dazugekommen ist, fehlt noch und kommt als Nächstes: Beute und Truhen,
Locker, Prestige, Tagesaufgabe, Skins zum Kaufen, die weiteren Menüs. Die Scherben, die ein Lauf
einbringt, werden schon gezählt und am Ende angezeigt, ausgeben kann man sie noch nicht.

Was anders ist als im Original: Werbung, Online-Bestenliste, Bedienung am Handy, der
Leistungsmodus und die Herausforderungen ("Challenge") gibt es nicht. Treffer werden für jeden
Schuss gegen alle Gegner geprüft statt über ein Raster. Ein neuer Gegner wächst kurz auf seine
Größe, statt sich zusätzlich einzublenden. Fehlt eine Musikdatei, bleibt es still (das Original
spielt dann eine errechnete Melodie).
Die Bestenlisten liegen als `roguewave_bestenlistn_<spielart>.txt` in dem Ordner, in dem das
Spiel gestartet wurde.

### Ein zweites Programm: die Tafel

![Die Tafel im Browser](beispiele/tafel/tafel.png)

[`beispiele/tafel/`](beispiele/tafel/) ist eine Aufgabentafel für den Browser (ein Kanban-Brett):
drei Spalten (zum Tuan, in Arbeit, erledigt), Karten mit Titel, Text und Farbe, die man anlegt,
ändert, zieht und wegwirft. Wer die Tafel offen hat, sieht sofort, was die anderen tun, auch in
einem zweiten Fenster oder auf einem anderen Gerät. Gespeichert wird in einer SQLite-Datei, so
bleibt alles über einen Neustart.

```
oida beispiele\tafel\tafel.oida
beispiele\tafel\tafel
```

und dann im Browser `http://localhost:8080`. Angaben beim Starten: `--port <zahl>`,
`--datnbank <datei>` (statt `tafel.db` im Ordner, in dem man startet), `--seitn <ordna>` (wo die
Seite liegt, statt `seitn` neben dem Programm, gefunden mit `programm_ordna()`).

| Datei | Was drinsteht |
|---|---|
| `tafel.oida` | der Wirt: die Wege für die Karten (mit [`w.api`](#ein-http-server-brauch-wirt)), der Sockn `/live`, die Seite aus dem Ordner |
| `lager.oida` | die Karten in der [Datenbank](#eine-datenbank-sqlite): anlegen, ändern, verschieben (alles oder nichts, in einer Transaktion), wegwerfen; die Stellen in jeder Spalte bleiben lückenlos |
| `seitn/` | die Seite: HTML, CSS und JavaScript. Ziehen mit Maus, Stift oder Finger (Pointer-Events), mit der Tastatur Alt und die Pfeile; was jemand eintippt, kommt nur als Text in die Seite |

Wie das zusammenspielt: Die Seite holt sich nichts selbst, sondern hängt am Sockn `/live`. Nach
jeder Änderung schickt der Wirt allen, die zuschauen, die ganze Tafel als JSON
(`OIS JSON(kortn)`); die Seite zeichnet sie neu. Ändern geht über HTTP:

| Weg | |
|---|---|
| `GET /api/kortn` | alle Karten |
| `POST /api/kortn` | eine neue Karte: `{"titel", "text", "spoitn", "farb"}`; ganz unten in ihrer Spalte |
| `PUT /api/kortn/:nr` | ändern und verschieben: dazu `"stelle"` (0 ist oben, zu groß heißt ganz unten) |
| `DELETE /api/kortn/:nr` | wegwerfen; die darunter rücken nach |

Was nicht passt (kein Titel, eine Spalte, die es nicht gibt, eine Farbe, die nicht wie `#ffd166`
aussieht, eine Karte, die es nicht gibt), lehnt der Wirt mit 400 oder 404 und einer Meldung ab,
die die Seite im Formular zeigt. Eine Karte aus der Datenbank wird mit `frog_ois VON Kortn`
direkt zur `STRUKTUR`, und von dort mit `OIS JSON` zum Text für den Browser: Umwandeln von Hand
musste dafür nichts.

Der Test (`tafel_im_browser_merkt_sich_alles`) startet die übersetzte Tafel, redet mit ihr über
HTTP und hängt sich mit zwei Gästen an den Sockn: Kommen alle Änderungen bei beiden an, bleiben
die Stellen lückenlos, wird abgelehnt, was nicht passt, und ist nach dem Neustart alles noch da?
Im Browser ausprobiert ist sie unter Windows (Ziehen, Formular, Tastatur, ein zweites Fenster).

**Was dabei genervt hat, und was jetzt besser ist.** In jeder Funktion zu einem Weg stand derselbe
Turm aus `PROBIER ... WONNS SCHIEFGEHT`, um aus jedem Fehler eine Antwort mit dem passenden Code
zu machen. Dafür gibt es jetzt [`w.api`](#ein-http-server-brauch-wirt) mit `WirtFehla` und
`inhalt_ois VON Typ`, und `antwort_json` nimmt einen Code. Damit ist jede Funktion der Tafel
kaum länger als das, was sie tut. Ebenfalls aufgefallen: `AUS JSON` nahm Text an, der kein
UTF-8 ist (so schickt es manches Programm unter Windows), und gab ihn kaputt weiter; jetzt ist
das ein Fehler mit der Stelle. Noch offen: `PROBIER` steht immer ganz vorne, also schreibt man
`SOG AU nr = PROBIER numma_aus(a) OIDA` in eine eigene Zeile, statt es direkt in einen Aufruf
zu setzen.

### Kommentare

```
# bis zum Ende der Zeile
/* über
   mehrere Zeilen */
```

### Namen

Namen bestehen aus Buchstaben (auch ä, ö, ü, ß), Ziffern und `_`. Groß und klein wird bei Namen
unterschieden (`alter` ist nicht `Alter`), bei den Wörtern der Sprache nicht (`wenn` = `WENN`).
Ein Wort der Sprache kann kein Name sein, auch kleingeschrieben nicht (`klasse`, `schritt`);
nur direkt nach einem Punkt geht jeder Name (`ding.schritt`).


## Die Wörter ändern

Alle Wörter der Sprache stehen in [`woerterbuch.txt`](woerterbuch.txt), im selben Format wie bei OIDA-SQL:

```
IF        = WENN, WAUN
DECLARE   = SOG AU, DEKLARIER
END       = PASST SCHO
```

Links steht das feste Wort, das der Compiler kennt, rechts stehen deine Wörter. Mehrere Varianten
trennt ein Beistrich, ein Eintrag darf aus mehreren Wörtern bestehen (dann gewinnt der längste
Treffer: `STIMMT NED` ist `FOISCH`, `STIMMT` allein ist `WOAHR`). Auch das `OIDA` am Ende kann man umtaufen.

So geht's:

1. `woerterbuch.txt` im Projektordner ändern und speichern (als UTF-8).
2. Fertig. Neu bauen ist nicht nötig: `oida` sucht die Datei neben der `oida.exe` und bis zu zwei
   Ordner darüber, findet also von `target\release\oida.exe` aus die Datei im Projektordner.

Mit `oida --woerter` sieht man, welches Wörterbuch gerade gilt und welche Wörter drinstehen.

Wer die `oida.exe` woanders hinkopiert, legt die `woerterbuch.txt` daneben. Sonst gilt das
Wörterbuch, das beim Bauen in die `oida.exe` eingebaut wurde. Für einzelne Aufrufe gibt es
`--woerterbuch <datei>` und die Umgebungsvariable `OIDA_WOERTERBUCH`.

Achtung: Die Beispiele und die Tests sind mit den Standard-Wörtern geschrieben. Wer `WENN`
umtauft, muss sie dort auch umtaufen.

### Englische Wörter: .eoida

Eine Datei mit der Endung `.eoida` ist mit englischen Wörtern geschrieben. Es ist dieselbe
Sprache, nur die Wörter sind andere; statt `OIDA` steht am Ende einer Anweisung `DUDE` (`OIDA`
geht auch).

```
STRUCT Point
    x INT
    y INT
END

FUNCTION divide(a INT, b INT) RETURNS INT OR ERROR
    IF b == 0 THEN
        RETURN ERROR("cannot divide by zero") DUDE
    END
    RETURN a / b DUDE
END

LET numbers LIST OF INT = [] DUDE
FOR i FROM 1 TO 5 DO
    ADD(numbers, i * i) DUDE
END
LET count = MAP OF STRING AND INT() DUDE
count["a"] = (count["a"] OR ELSE 0) + 1 DUDE

TRY q = divide(20, 0)
    PRINT(q) DUDE
CATCH e
    PRINT("Error:", e.meldung) DUDE
END
```

```
oida haupt.eoida --renn
```

- Die Wörter stehen in [`woerterbuch_englisch.txt`](woerterbuch_englisch.txt), im selben Format
  wie oben. Sie sind fest eingebaut; ein eigenes `woerterbuch.txt` ändert sie nicht.
- Einige, die nicht eins zu eins gehen: `LET` (`SOG AU`), `OF` (in `LIST OF INT`,
  `MAP OF STRING AND INT`, `FUNCTION f OF T`; dasselbe wie `FROM` in `FOR i FROM 1 TO 10`),
  `OR ELSE` (`ODA HOID`), `STRING` (`KETTN`), `NOTHING` (`NIX`), `SELF` (`SÖWA`), `USE`
  (`BRAUCH`), `PARSE INT` (`ZOI AUS`), `TO JSON` und `FROM JSON OF T` (`OIS JSON`,
  `AUS JSON VON T`), `IMPLEMENTS` (`KAUN`), `SPAWN` und `AWAIT` (`NEBNBEI`, `WOAT AUF`), `TEST`
  und `EXPECT` (`TESTFOI`, `ERWOAT`).
- **Gemischt geht:** Eine `.eoida`-Datei holt Dateien im Dialekt dazu und umgekehrt, und
  `BRAUCH "teil"` (`USE "teil"`) findet `teil.oida` und `teil.eoida`. Jede Datei hat ihre eigenen
  Wörter.
- `oida format`, `oida doku`, die Schnittstelle für Editoren, `oida lsp` und die
  [VS-Code-Erweiterung](#in-vs-code-programmieren) erkennen `.eoida` an der Endung.
- Englisch sind nur die Wörter der Sprache. Die Bibliothek heißt weiter so, wie sie im Dialekt
  geschrieben ist (`lies_datei`, `f.meldung`, `Wirt`), die Meldungen des Compilers sind im
  Dialekt, und `SCHREIB` gibt `WOAHR` und `FOISCH` aus (in `.eoida` heißen sie `TRUE` und
  `FALSE`, ausgegeben werden sie wie immer).
- Wie im Dialekt sind die Wörter keine Namen mehr, auch klein geschrieben nicht. Auf Englisch
  trifft das mehr gewöhnliche Wörter: `list`, `map`, `text`, `string`, `in`, `to`, `of`, `step`,
  `test`, `find` oder `add` kann keine Variable heißen. Die eingebauten Funktionen (`LENGTH`,
  `MIN`, `ROUND` ...) gelten nur mit einer Klammer dahinter, und hinter einem Punkt ist jedes
  Wort ein Name.


## Fehlermeldungen

Der Compiler sagt, wo es hakt (Datei, Zeile, Spalte) und zeigt die Stelle:

```
beispiel.oida:3:22: Heast, wo is des OIDA?
 3 | SOG AU name = "Franz"
   |                      ^

Na, des wird nix: 1 Fehler.
```

Ein paar andere:

```
'alter' is a ZOI, do kaunst ka KETTN einetuan.
'sume' kenn i ned. Host des mit SOG AU augsogt?
A KETTN + a ZOI? Des geht si ned aus. Nimm KETTN(...) zum Umwandln.
Des haaßt WENN, ned IF!
An Strichpunkt brauchst do ned. Bei uns haaßt des OIDA.
```

Fehler bei den Typen werden alle auf einmal gemeldet, sonst hört der Compiler beim ersten auf.
Beim Laufen bricht das Programm mit einer Meldung ab, wenn es nicht mehr richtig weitergehen
kann: beim Teilen durch 0, bei einer Stelle, die es in der Liste nicht gibt, und wenn
`ZOI("...")` keine Zahl bekommt:

```
Heast! Zeile 3: Durch nix kaun ma ned teilen.
```

Für alle drei gibt es eine Form, die nie abbricht, weil man sagt, was stattdessen gelten soll:

| Statt | schreibt man | und bekommt |
|---|---|---|
| `liste[i]` | `liste[i] ODA HOID ersatz` | das Element, oder den Ersatz, wenn es die Stelle nicht gibt |
| `a / b`, `a % b` (ganze Zahlen) | `a / b ODA HOID ersatz` | das Ergebnis, oder den Ersatz, wenn `b` 0 ist |
| `ZOI(text)` | `ZOI AUS(text) ODA HOID ersatz` | die Zahl, oder den Ersatz, wenn im Text keine steht |
| `verzeichnis[schlüssel]` | ergibt immer ein `VIELLEICHT` | man muss ohnehin nachschauen |

```
SOG AU zoin = [10, 20, 30] OIDA
SCHREIB(zoin[1] ODA HOID -1, zoin[7] ODA HOID -1) OIDA      # 20 -1
SOG AU leit = 0 OIDA
SCHREIB(100 / leit ODA HOID 0) OIDA                         # 0
SCHREIB(1 + (100 / leit ODA HOID 0)) OIDA                   # mitten in einer Rechnung: mit Klammern
```

- Der Ersatz wird nur ausgerechnet, wenn er gebraucht wird.
- `ODA HOID` bindet am schwächsten. Steht die Stelle oder die Teilung mitten in einer Rechnung,
  kommt sie samt Ersatz in Klammern.
- Bei einer `LISTN VON VIELLEICHT ...` gilt der Ersatz für beides: Die Stelle gibt es nicht, oder
  dort liegt `NIX`.
- Kommazahlen brauchen das nicht: `1.0 / 0.0` ist `inf`, und sie laufen nicht über.
- Steht beim Teilen eine `0` schon im Programm (`a / 0`), meldet es der Compiler.

**Zu große Zahlen.** Eine ganze Zahl hat 64 Bit (bis rund 9 Trillionen). Wird sie beim Rechnen
größer, läuft sie still über und das Programm rechnet falsch weiter, wie in C und C#. Wer das
bemerken will, übersetzt mit `--mit-zoinprüfung`: Dann bricht das Programm an der Stelle ab.

```
oida programm.oida --mit-zoinprüfung
Heast! Zeile 9: De Zoi is z'groß wuan, de geht si in ana ZOI nimma aus (mehr ois 64 Bit).
```

Das ist nicht die Vorgabe, weil es Zeit kostet, wo ein Programm fast nur mit ganzen Zahlen
rechnet (siehe [Wie schnell ist das?](#wie-schnell-ist-das)). Zum Ausprobieren und Testen lohnt es sich.


## Wie schnell ist das?

Beim Rechnen und bei Verzeichnissen so schnell wie C und Rust, und ein Programm braucht zum
Laufen rund 4 MB. Bei Listen von Strukturen braucht OIDA ein Viertel länger als C und Rust, bei
Objekten so lang wie C und ein Drittel länger als Rust. Im Mittel braucht C# 1,83-mal so lang wie
OIDA, Java 2,2-mal, JavaScript 2,5-mal. Gemessen an zehn Programmen gegen C, Rust, C#, Java,
JavaScript und Python (zuletzt am 30.11.2026 mit OIDA 0.61):

![Laufzeit je Programm und Sprache](leistung/ergebnis.svg)

Neun davon sind dieselben wie bei der ersten Messung, mit OIDA 0.61 kamen Verzeichnisse dazu.
Diese Messung hat eine Schwäche gezeigt: Verzeichnisse brauchten 575 ms, mehr als in C#, Java
und JavaScript, und `HAU AUSSE` ging jedes Mal das ganze Verzeichnis durch. Jetzt sind es 120 ms
(C# 305 ms), und Herausnehmen kostet nicht mehr, je größer das Verzeichnis ist. Was der
Vergleich zeigt und was nicht, steht samt Messweise und Speicher-Grafik in
[`leistung/`](leistung/README.md).

**Mit `--mit-zoinprüfung`** prüft OIDA bei jedem Plus, Minus und Mal mit ganzen Zahlen, ob das
Ergebnis noch in 64 Bit passt, und bricht sonst mit einer Meldung ab. Das kostet dort Zeit, wo
ein Programm fast nur mit ganzen Zahlen rechnet. An denselben neun Programmen gemessen (mit
gegen ohne Prüfung, bester von sieben Läufen, mit OIDA 0.19):

| Programm | mit Prüfung |
|---|---|
| `fib` (fast nur Plus und Minus) | um rund 75 % langsamer |
| `collatz` (enge Schleife mit Mal und Plus) | um rund 50 % langsamer |
| die anderen sieben | zwischen 3 % schneller und 6 % langsamer, also im Rahmen der Messung gleich |

Darum ist die Prüfung nicht die Vorgabe. Die Grafik oben ist ohne sie gemessen.

### Wie lang dauert das Übersetzen?

Ein kleines Programm ist in einer halben Sekunde fertig. Bei einem großen vergeht fast die ganze
Zeit beim Optimieren in LLVM; dafür nimmt OIDA alle Kerne des Rechners und merkt sich, was schon
übersetzt ist. Gemessen an [RogueWave](#ein-ganzes-spiel-roguewave) (elf Dateien, 54 000 Zeilen
LLVM-IR) unter Windows auf einem Rechner mit 12 Kernen, mit OIDA 0.55:

| | vorher (0.54) | jetzt |
|---|---|---|
| zum ersten Mal übersetzen | 3,7 s | 1,3 s |
| noch einmal, ohne Änderung | 3,7 s | 0,2 s |
| nach einer geänderten Zahl | 3,7 s | 0,8 s |
| nach einer neuen Zeile oben in einer Datei | 3,7 s | 0,8 s |
| nach einer neuen Funktion | 3,7 s | 1,3 s |

Das Programm, das herauskommt, ist dasselbe: Im Test gibt RogueWave dasselbe aus, zeichnet Bild
für Bild dasselbe und braucht pro Bild gleich lang wie in einem Stück übersetzt.

- **In Teilen.** Ein großes Programm (ab rund 10 000 Zeilen IR) zerlegt der Compiler in Teile, und
  für jeden läuft ein eigener `clang`, alle zugleich. Kleine Funktionen bekommt jeder Teil, der
  sie aufruft, als Kopie: So kann LLVM sie weiter an Ort und Stelle einsetzen.
- **Zwischenspeicher.** Jeder übersetzte Teil und jedes fertige Programm wird aufgehoben, unter
  einem Namen, der aus allem errechnet ist, wovon das Ergebnis abhängt (dem Programm, den
  Schaltern, dem `clang`, der Laufzeit). Ein Programm, an dem sich nichts geändert hat, ist so
  sofort wieder da, auch ein kleines; hat sich etwas geändert, werden nur die Teile neu übersetzt,
  in denen es steht. Der Zwischenspeicher liegt im Temp-Ordner (unter Linux in `~/.cache/oida`)
  und räumt sich selbst auf, wenn er über 256 MB wächst. `--frisch` übersetzt alles neu.
- `--zeit` zeigt, wohin die Zeit gegangen ist:

  ```
  Zeit: lesn, prüfn und IR schreibn: 149 ms, clang: 907 ms (12 Teile auf amoi, 0 davo aus'm Zwischnspeicha), linkn: 274 ms, zamm: 1337 ms
  ```

Was noch nicht so gut ist, wie es sein könnte: Der Compiler nummeriert Zwischenwerte durch das
ganze Programm. Kommt irgendwo eine Funktion oder eine Variable dazu, verschieben sich die
Nummern in allem, was danach kommt, und diese Teile werden neu übersetzt, obwohl sich an ihnen
nichts geändert hat. Mit `--ohne-optimierung` und `--debug` wird nicht geteilt (dort ist `clang`
ohnehin gleich fertig), und ein Programm mit eigenen C-Dateien wird jedes Mal neu gelinkt.


## Aufbau

```
woerterbuch.txt        die Wörter der Sprache
beispiele/             Beispielprogramme, jeweils mit der erwarteten Ausgabe (.erwartet)
  spui/                  ein kleines Spiel mit Fenster
  roguewave/             ein ganzes Spiel in elf Dateien, mit Musik und Bildern
bibliothek/            die mitgelieferte Bibliothek, in OIDA geschrieben (wird in oida.exe eingebaut)
uebersetzer/           der Compiler (Rust), ergibt oida.exe (unter Linux: oida)
  src/woerterbuch.rs     Wörterbuch lesen, längster Treffer gewinnt
  src/lexer.rs           Quelltext -> Tokens
  src/parser.rs          Tokens -> Syntaxbaum (ast.rs)
  src/typen.rs           Typprüfung mit Typerkennung
  src/irgen.rs           Syntaxbaum -> LLVM-IR als Text
  src/debug.rs           was der Debugger braucht (oida --debug): Zeilen, Namen, Aufbau der Werte
  src/treiber.rs         ruft clang auf, linkt die Laufzeit dazu, hebt Übersetztes auf
  src/teilen.rs          zerlegt ein großes Programm in Teile für mehrere Kerne
  src/fehler.rs          Fehlermeldungen mit Zeile und Spalte
  src/editor.rs          Schnittstelle für Editoren (oida --editor)
  src/lsp.rs             der Language Server (oida lsp)
  src/testlauf.rs        der Befehl oida test
  src/format.rs          der Befehl oida format
  src/pakete.rs          der Befehl oida hol
  src/main.rs            der Befehl oida
  build.rs               baut die Laufzeit und packt sie in die oida.exe
  tests/                 Tests von Anfang bis Ende (.oida -> Programm -> Ausgabe); beschuss.rs:
                         zufällige und verdorbene Programme
laufzeit/              Laufzeitbibliothek (Rust), wird in jedes Programm gelinkt:
                       Ausgabe, Texte, Listen und Objekte samt Freigeben, Umwandlungen,
                       Fehler beim Laufen
  src/dateien.rs         Dateien, Ordner und Pfade
  src/programm.rs        Argumente, Umgebung, aufhören, andere Programme starten
  src/json.rs            JSON lesen und schreiben, nach der Beschreibung des Typs vom Compiler
  src/netz.rs            TCP; HTTP und HTTPS (Windows: WinHTTP, Linux: selbst, mit OpenSSL)
  src/nebnbei.rs         Threads, Kanäle, Töpfe und die Kopie, die von einem Thread zum anderen geht
  src/zeit.rs            Datum und Uhrzeit: Kalender rechnen, Zeitzone des Rechners, Muster, Stoppuhr
  src/muster.rs          reguläre Ausdrücke: Muster übersetzen und in linearer Zeit suchen
  src/tabelle.rs         die offenen Dateien und Verbindungen, für alle Threads zusammen
  src/testlauf.rs        was beim Testen mitschreibt und meldet
  src/fenster.rs         Fenster, Zeichnen (Direct2D, DirectWrite), Tasten und Maus unter Windows
  src/fenster/           Farbverläufe, Leuchten, Mischen; freie Formen, Ausschnitte; Bilder
  src/fenster_linux.rs   dasselbe unter Linux: Cairo und X11, erst beim Laufen dazugeholt
  src/ton.rs             Töne errechnen, mischen und ausgeben (Windows: waveOut, Linux: ALSA)
  src/ton/               Musik aus Dateien: MP3 (Windows selbst, Linux: libmpg123) und WAV lesen, abspielen, wiederholen, überblenden
vscode/                Erweiterung für VS Code
  oida_lldb.py           zeigt dem Debugger lldb, wie die Werte von OIDA aussehen
installer/             die Installer: windows/ (oida-setup.exe, Rust), linux/ (install.sh, .deb),
                       bauen und testen für beide; was herauskommt, liegt in aus/
leistung/              Leistungsvergleich mit anderen Sprachen
```

Der Compiler schreibt LLVM-IR als Text und lässt `clang` den Rest machen (Optimieren,
Maschinencode, Linken). Mit `--ir` kann man sich das IR anschauen.

Fenster, Ton und Dateien stehen in der Bibliothek als Funktionen `VON DRAUSSN`:
`FUNKTIAUN foab(rot ZOI, grün ZOI, blau ZOI) VON DRAUSSN "oida_g_farbe" OIDA` sagt, dass diese
Funktion in der Laufzeit steckt. (Im eigenen Programm heißt dieselbe Schreibweise: eine Funktion
aus einer [C-Bibliothek](#c-bibliotheken-aufrufen-von-draussn).) Die Teile von Windows dafür (Direct2D, DirectWrite, Ton) lädt ein Programm erst, wenn
es sie braucht; eines ohne Fenster merkt nichts davon.


## Was OIDA noch nicht kann

- Kreise im Speicher findet OIDA, wenn sie aus Objekten und Listen bestehen (auch über Strukturen
  und `VIELLEICHT`). Zeigt ein Kreis über ein Verzeichnis oder über eine Funktion mit mitgenommenen
  Werten (ein Objekt hält eine Funktion ohne Namen, die das Objekt selbst kennt), bleibt er wie
  bisher bis zum Ende des Programms liegen. Nachgeschaut wird nicht sofort, sondern wenn sich etwa
  10000 Objekte angesammelt haben, die in einem Kreis hängen könnten, und am Ende (von Programm
  und Thread); bis dahin belegt so ein Kreis Speicher. Wer das nicht will, nimmt `SCHWOCH`.
  `SCHWOCH` gibt es nur bei Feldern von Klassen, nicht für Listen (`LISTN VON SCHWOCH ...`).
- Ob etwas `NIX` ist, merkt sich der Compiler bei Variablen und Feldern, nicht bei Stellen in einer
  Liste. Bei Feldern vergisst er es nach jedem Aufruf wieder, auch wenn der das Feld gar nicht ändert.
- Als Bedingung an eine Vorlage (`VON T IS A ...`) geht eine Schnittstelle oder eine der drei
  eingebauten (`Rechnzoi`, `Vagleichboa`, `Schlissl`); eigene Bedingungen dieser Art und mehrere
  Bedingungen für denselben Typ gehen nicht.
- Ein `FEHLA` hat eine Meldung und höchstens eine Art (einen Wert einer Aufzählung); eigene Daten
  (etwa die Nummer einer Zeile) trägt er nicht, außer in der Meldung. Die Fehler aus der
  Bibliothek haben noch keine Arten.
- Schnittstellen: Eine Schnittstelle kann nicht von einer anderen erben, hat keine fertigen
  Methoden und kann selbst keine Vorlage sein (`SCHNITTSTÖ Sammlung VON T`). Können die Elemente einer
  hingeschriebenen Liste mehrere gemeinsame Schnittstellen, gilt die erste.
- Bei `JE NOCHDEM` gibt es keine eigenen Bedingungen an einem Fall (`BEI x WENN x > 5`). Muster
  gehen für Objekte, Tupel und Aufzählungen mit Daten, nicht für Strukturen und Listen; eine Klasse
  als Muster steht nur direkt hinter `BEI`, nicht in einer Klammer, und nicht bei einem
  `VIELLEICHT`. Bei Objekten und Tupeln prüft der Compiler nicht, ob ein Fall fehlt.
- Aufzählungen mit Daten: Sie gehen noch nicht als JSON, nicht als Art eines `FEHLA`, nicht als
  Vorlage (`AUFZÖHLUNG Vielleicht VON T`). Im Speicher braucht jeder Wert Platz für
  die Daten aller Werte zusammen, nur gleiche Typen teilen sich einen Platz; so sparsam wie eine
  `union` in C ist das nicht.
- Parameter mit Vorgabe: Die Vorgabe kann die anderen Parameter nicht verwenden
  (`bis ZOI = LÄNGN(liste)` geht nicht). Felder einer Klasse, die schon einen eigenen Wert haben,
  lassen sich beim Bauen nicht mit Namen setzen. Eine Funktion als Wert kennt weder Vorgaben
  noch Namen.
- Mehrere Fassungen: Neben festen Fassungen geht nur eine Funktion mit `VON`; in einer Vorlage
  (`KLASSE Stapl VON T`) und in einer Schnittstelle hat eine Methode nur eine Fassung, und eine
  Klasse, die erbt, kann keine neue Fassung dazustellen. Eigene Rechenzeichen: `+ - * / %`, `<`
  und `==`; `UND`, `[]` und der Aufruf lassen sich nicht festlegen. Wo die Laufzeit vergleicht
  (ganze Listen, Schlüssel im Verzeichnis), gilt ein eigenes `==` nicht.
- Klassen: `BEIM BAUN` nimmt keine eigenen Werte und kann nicht scheitern (dafür eine
  `GMEINSAM FUNKTIAUN`, die das Objekt macht). `GMEINSAM` geht nicht zusammen mit `GHEIM` und
  nicht in einer Vorlage (`KLASSE Stapl VON T`); ein `FIX` nimmt nur Zahlen, Texte und `JONA`.
- Tupel: `NIX` und `[]` gehen nicht direkt in ein hingeschriebenes Tupel (erst in eine Variable
  mit Typ). Zerlegen geht nur eine Stufe tief (kein `SOG AU (a, (b, c)) = ...`). Als JSON ist
  ein Tupel ein Objekt mit den Schlüsseln `"0"`, `"1"` ..., keine Liste.
- C-Bibliotheken: keine Funktionen, die C zurückruft (Callbacks), keine Strukturen als Wert,
  kein `printf` mit beliebig vielen Werten, keine Parameter mit 8 oder 16 Bit. Eine Adresse ist
  eine gewöhnliche `ZOI`: Der Compiler merkt nicht, wenn man eine Zahl gibt, wo eine Adresse
  hingehört. Ein Paket, das C-Code mitbringt, wird beim Übersetzen mitgebaut wie eigener.
- `oida format` bricht keine langen Zeilen um und ordnet nichts neu (etwa die `BRAUCH`-Zeilen);
  `oida doku` beschreibt eine Datei für sich, ohne Verweise zwischen Dateien und ohne Suche.
- Im Netz: kein UDP, WebSockets nur als Wirt (nicht als Gast), kein gzip; unter Linux kein Proxy. Der sichere
  Wirt (HTTPS) redet unter Windows TLS 1.2 und schickt dort keine Zertifikate dazwischen mit.
  Der HTTP-Server (`BRAUCH wirt`) macht nach jeder Antwort zu und nimmt den Inhalt einer Anfrage nur als Text.
- Tests: `ERWOAT` geht nur direkt im `TESTFOI`, nicht in einer Funktion, die er aufruft. Es
  gibt nichts, das vor oder nach jedem Test läuft, und keine Zeitgrenze: Ein Test, der nie
  fertig wird, hält alles auf. Die Tests einer Datei laufen hintereinander, nicht gleichzeitig.
- Threads: Zu einem anderen Thread kann nur, was sich kopieren lässt, also keine Objekte und
  keine Funktionen als Werte; große Listen kosten dabei ihre Kopie. Ein Kanal nimmt beliebig
  viel auf (wer schneller schickt, als geholt wird, braucht immer mehr Speicher), und ein
  Kanal bleibt bis zum Ende des Programms bestehen. Einen Thread von außen abbrechen geht nicht.
  Den Typ einer Aufgabe ohne Rückgabe und einer mit `ODA FEHLA` kann man nicht hinschreiben
  (für eine leere Liste davon); aus den Werten abgelesen wird er. Bei einer Meldung aus der
  Bibliothek (`In an Kanal, der zua is ...`) steht keine Zeile dabei. Fenster und Ton gehören
  dem Hauptprogramm.
- Pakete: Ein Paket ist ein Repository auf GitHub (andere Seiten gehen nicht). Brauchen zwei
  Pakete dasselbe dritte in Versionen, die nicht zusammenpassen, gilt, was zuerst geholt wurde
  (mit einem Hinweis); zwei Versionen nebeneinander gibt es nicht. Das Verzeichnis
  ([`oida-pakete`](https://github.com/lelewithheart/oida-pakete)) hat bisher ein einziges Paket.
- Namen aus Dateien, die ohne `OIS` dazugeholt sind, gelten im ganzen Programm. In einem Feld
  mit `GHEIM` steht beim Ausgeben eines Objekts (`SCHREIB(konto)`) trotzdem der Wert.
- Im Fenster fehlen noch: Gamepad, mehr als ein Fenster, die Zwischenablage. Unter Linux setzt
  `eingabe_text()` keine Zeichen aus zwei Tasten zusammen (´ und e ergibt kein é).
- Die Bedienoberfläche (`BRAUCH knepf`) tippt in einem Textfeld nur am Ende: kein Strich mitten im
  Text, kein Markieren, kein Einfügen. Es fehlen Textfelder mit mehreren Zeilen, Aufklappmenüs und
  eine Anordnung, die sich selbst ausrechnet: Wo ein Element steht, sagt das Programm.
  Leuchten gibt es nur beim Zeichnen ins Fenster, nicht in ein Bild.
- Tasten heißen nach dem, was auf ihnen steht, nicht nach ihrem Platz: Auf einer französischen
  Tastatur liegt `"W"` woanders.
- Musik aus Dateien geht als MP3 und als WAV (ungepackt, 8 bis 32 Bit), nicht als OGG oder FLAC.
- Datenbank: nur SQLite. Die Zeilen einer Antwort kommen alle auf einmal (nicht Stück für Stück),
  für rohe Bytes (`BLOB`) gibt es keinen eigenen Wert, und eine Anweisung lässt sich nicht
  vorbereiten und mehrmals verwenden.
- Texte in Dateien müssen UTF-8 sein.
- Bei der Zeit gibt es nur die Zeitzone des Rechners und die Weltzeit; bei Mustern keine Rückverweise,
  keine Vor- und Rückschau und keine Klammern mit Namen.
- Als JSON gehen Strukturen, aber keine Klassen; die Felder heißen im JSON immer wie in der `STRUKTUR`.
- Eine Funktion ohne Namen kann Parameter und die Variable einer Schleife von außen nicht ändern
  (nur Variablen mit `SOG AU`). Im Debugger sieht eine Variable, die sich eine solche Funktion
  mit ihrer Umgebung teilt, wie ein Objekt mit dem Feld `#wert` aus.
- Bei einem Verzeichnis geht ein Objekt einer Klasse nicht als Schlüssel. Schlüssel, die weder
  `ZOI` noch `KETTN` sind, sind langsamer (sie werden bei jedem Zugriff zu einem Text). Eine Menge
  ist eine Klasse aus der Bibliothek: `SCHREIB(menge)` zeigt sie nicht schön, dafür gibt es `menge.olle()`.
- Eine Stelle, die es in der Liste nicht gibt, Teilen durch 0 und `ZOI("abc")` brechen das
  Programm mit einer Meldung ab, wenn man keine der [sicheren Formen](#fehlermeldungen) nimmt.
  Dass man sie nimmt, verlangt der Compiler nicht.
- Ganze Zahlen laufen bei mehr als 64 Bit still über, außer man übersetzt mit `--mit-zoinprüfung`.
- Kleine Zahlentypen: Es gibt keine Zahlen ohne Vorzeichen außer dem `BYTE` und keine mit 16 Bit. Die
  Funktionen für Bytes in `dateien` und `netz` geben weiter eine `LISTN VON ZOI` zurück. `KOMMAZOI32(x)`
  mit einer zu großen Zahl ergibt unendlich statt einer Meldung. Bei `b += 1` mit einem `BYTE` wird das
  Ziel zweimal ausgerechnet (bei `liste[f()] += 1` läuft `f` zweimal). Im Debugger sind sie nicht eigens geprüft.
- Für eine Stelle mitten in einer Kette (`spü.gegna[3].nam ODA HOID "?"`) gilt der Ersatz noch
  nicht; dort schreibt man `(spü.gegna[3] ODA HOID ersatz).nam`.
- Die Meldungen beim Laufen (`Durch nix kaun ma ned teilen`) richten sich nicht nach dem Wörterbuch.
- Unter Linux fehlen noch Emoji im Text (sie erscheinen als Kästchen). Der Ton ist dort über ALSA
  und den Tonserver von WSLg geprüft (mitgeschnitten, was am Ausgang ankommt), nicht an einer
  echten Soundkarte. macOS ist nicht ausprobiert.
- Ein Programm für das andere System übersetzen (unter Windows eines für Linux) geht nicht.
- Nur 64 Bit.


## Fahrplan

Das erste Ziel war: ein ganzes Programm in OIDA schreiben können. Der Maßstab dafür war ein
Spiel mit eigenem Fenster (ein Survivor-Roguelite, das es als Browserspiel in JavaScript gibt),
nachgebaut als natives OIDA-Programm; das steht. OIDA soll dabei so etwas wie ein besseres C#
werden: Klassen, Generics und Funktionen als Werte, aber ohne Abstürze durch `null`, mit
Strukturen als direkten Werten, mit Fehlern ohne Exceptions und weiterhin als kleine `.exe`, die
sofort startet.

Das zweite Ziel: mit den großen Sprachen mithalten können. Dafür fehlte, was man für Werkzeuge
und Programme im Netz braucht (die Schritte 10 bis 17).

Das dritte: der Abstand dort, wo er jetzt am größten ist. Die Sprache selbst hält in vielem mit;
es fehlen Werkzeuge rundherum, Teile der Bibliothek und ein paar Dinge im Kern (die Schritte 18 bis 28).

Das vierte: für eigene Programme rund werden, sodass man bei Werkzeugen, Schulprojekten und
Spielen kaum mehr an Wände stößt (die Schritte 29 bis 38). Der wichtigste davon ist der erste:
Wer C-Bibliotheken aufrufen kann, kommt an alles, was es für C schon gibt, statt dass jede
Bibliothek einzeln nachgebaut werden muss. Ob das Ziel erreicht ist, zeigt danach ein zweites
größeres Programm neben RogueWave.

| Schritt | Was dazukommt | Stand |
|---|---|---|
| 0 | Grundgerüst: Typen, Variablen, `WENN`, `SOLONG`, Funktionen, `SCHREIB`; Texte werden freigegeben | fertig |
| 1 | Zählschleife, `HAU OB`, `WEIDA`, `+=`, Eingabe, Text- und Rechenfunktionen, Zufall | fertig |
| 2 | Strukturen als direkte Werte und Listen, `FIA JEDE` | fertig |
| 3 | Klassen mit Feldern, Methoden und Vererbung | fertig |
| 4 | Fehlende Werte nur, wo der Typ es erlaubt (`NIX`), und Fehler im Rückgabetyp statt Exceptions | fertig |
| 5 | Vorlagen (Generics), Funktionen als Werte, das Verzeichnis (Schlüssel → Wert) | fertig |
| 6 | Programme aus mehreren Dateien, Bibliothek in OIDA | fertig |
| 7 | Fenster, Grafik, Tasten, Ton und Dateien, direkt über Windows | fertig |
| 8 | Das Spiel nachbauen: [RogueWave](#ein-ganzes-spiel-roguewave); dazu feste Werte (`FIX`) | fertig für den Stand vom April |
| 8a | Für den heutigen Stand des Spiels: Verläufe, Leuchten, Bilder, freie Formen, MP3-Musik, Mausrad | fertig |
| 8b | Das Spielen selbst auf den heutigen Stand: Dash, Power-ups, neue Gegner, Ereignisse, Boss-Angriffe, Waffen-Entwicklungen, Endlos | fertig |
| 8c | Alles rundherum: Beute, Truhen, Locker, Prestige, Skins, die neuen Menüs | zurückgestellt |
| 9 | Der `oidasql(...)`-Block: OIDA-SQL direkt in der Sprache, samt Anbindung an MySQL | offen |
| 10 | Ordner, Pfade, große Dateien Zeile für Zeile, Bytes; Argumente, Umgebung, andere Programme starten | fertig |
| 11 | [JSON](#json) lesen und schreiben, direkt aus einer `STRUKTUR` und zurück, und frei mit dem Typ `Json` | fertig |
| 11a | Unabhängig von Windows: Compiler und alle Programme ohne Fenster und Ton laufen auch unter [Linux](#windows-und-linux) | fertig |
| 11b | [Installer](#installieren): eine `setup.exe` für Windows, für Linux eine Datei, die sich selbst auspackt, und ein `.deb` | fertig |
| 11c | Fenster und Ton unter Linux | fertig (Schritt 37) |
| 12 | Die Sprache selbst, Teil 1: [Texte mit eingesetzten Werten](#texte-mit-eingesetzten-werten), Kommastellen, Zahlen wie `1_000`, `0xFF`, `1e9`; `==` für Strukturen, Listen und Verzeichnisse | fertig |
| 13 | [Netzwerk](#netzwerk): HTTP und HTTPS als Client, dazu TCP-Verbindungen in beide Richtungen | fertig |
| 14 | Die Sprache selbst, Teil 2: [Aufzählungen](#aufzählungen), [`JE NOCHDEM`](#nach-fällen-je-nochdem) mit Prüfung, dass kein Fall fehlt; fragen, was ein Objekt wirklich ist (`OIS`, `IS A`) | fertig |
| 15 | Weniger Abstürze: `liste[i] ODA HOID ersatz` und `a / b ODA HOID ersatz` brechen nie ab; `a / 0` meldet schon der Compiler; mit `--mit-zoinprüfung` melden sich ganze Zahlen, die überlaufen | fertig |
| 16 | Ordnung für große Programme: [`GHEIM` und Namensräume](#ordnung-halten-gheim-und-namensräume) (`BRAUCH "datei" OIS name`), [Schnittstellen](#schnittstellen) (`SCHNITTSTÖ`, `KAUN`) | fertig |
| 16b | [Pakete](#pakete-bibliotheken-von-anderen-holen): `oida hol wer/paket` holt eine Bibliothek von GitHub, `pakete.txt` merkt sich Stand und Prüfsumme | fertig |
| 17 | [Threads ohne geteilte Daten](#nebenbei-mehrere-dinge-gleichzeitig): `NEBNBEI f()` und `WOAT AUF`, Kanäle zum Austauschen, ein Server für viele zugleich; wenn alle warten, meldet sich das Programm, statt zu hängen | fertig |
| 18 | [Tests](#tests-prüfen-ob-das-programm-tut-was-es-soll) in OIDA schreiben (`TESTFOI`, `ERWOAT`) und mit `oida test` laufen lassen; ein Test, der abbricht, hält die anderen nicht auf | fertig |
| 19 | [Debugger](#fehler-suchen-mit-dem-debugger) in VS Code: Haltepunkte, Schritt für Schritt, Variablen ansehen (`oida --debug`, lldb); bei einem Laufzeitfehler bleibt das Programm an der Zeile stehen | fertig |
| 20 | Im Editor: [Springen zur Definition, alle Verweise, Umbenennen, Typ beim Drüberfahren](#sich-im-programm-zurechtfinden) | fertig |
| 21 | [Datum und Uhrzeit](#datum-und-uhrzeit): `BRAUCH zeit`, rechnen mit dem Kalender, als Text und aus Text, Stoppuhr | fertig |
| 22 | [Reguläre Ausdrücke](#muster-in-texten-reguläre-ausdrücke): `BRAUCH musta`, suchen, ersetzen, zerlegen, immer in linearer Zeit; Texte mit `@` davor | fertig |
| 23 | [Arten von Fehlern](#fehler-fehla-und-probier): `FEHLA(meldung, Aufzählung.WERT)`, `f IS A ...`, `f OIS ...` | fertig |
| 24 | Verweise, die nicht mitzählen: Felder mit [`SCHWOCH`](#klassen) halten ihr Objekt nicht fest; so lassen sich Kreise von Objekten vermeiden | fertig |
| 25 | `NIX` auch bei [Feldern](#fehlende-werte-vielleicht-und-nix) merken (bei Listenstellen noch nicht); Bedingungen an [Vorlagen](#vorlagen-von-t) (`VON T IS A ...`) | fertig |
| 26 | Der [Leistungsvergleich](#wie-schnell-ist-das) neu gemessen: mit v0.25 und nach Schritt 25 noch einmal mit v0.30 (davor war er von v0.4). Offen: Programme mit Threads | zum Teil |
| 27 | Aufzählungen, deren [Werte Daten tragen](#werte-mit-daten) (`KREIS(radius KOMMAZOI)`), und `JE NOCHDEM`, das sie herausholt (`BEI Form.KREIS(r) DAUN`) | fertig |
| 28 | [Parameter mit Vorgabe](#vorgaben-und-werte-mit-namen) (`foab KETTN = "rot"`) und Werte mit Namen beim Aufruf und beim Bauen (`zeichn(1, 2, dick: 3)`) | fertig |
| 29 | [C-Bibliotheken aufrufen](#c-bibliotheken-aufrufen-von-draussn): `FUNKTIAUN ... VON DRAUSSN "name"` im eigenen Programm, `BRAUCH VON DRAUSSN "sqlite3"` oder eine `.c`-Datei, Speicher für C mit `BRAUCH speicha` | fertig |
| 30 | [Tupel](#tupel): mehrere Werte als einer (`(ZOI, KETTN)`), zurückgeben und zerlegen (`SOG AU (a, b) = f()`), tauschen (`(a, b) = (b, a)`) | fertig |
| 31 | [Klassen](#klassen): eigener Code beim Anlegen (`BEIM BAUN`); Funktionen und feste Werte, die zur Klasse gehören (`GMEINSAM FUNKTIAUN`, `FIX`, aufgerufen als `Gegner.boss()`). Ein veränderliches Feld für alle Objekte gibt es absichtlich nicht | fertig |
| 32 | [Funktionen ohne Namen](#funktionen-als-werte) ändern Variablen von außen: Was drinnen geändert wird, ist dieselbe Variable wie draußen (Zähler, Summen, Rückrufe) | fertig |
| 33 | [Verzeichnis](#verzeichnis) mit Strukturen, Tupeln, Aufzählungen, `JONA`, Kommazahlen und Listen als Schlüssel; Mengen mit `BRAUCH mengen` | fertig |
| 34 | [Mehrere Fassungen](#mehrere-fassungen-und-eigene-rechenzeichen) einer Funktion (gleicher Name, andere Werte) und Rechenzeichen für eigene Typen (`FUNKTIAUN +(a Vektor, b Vektor)`) | fertig |
| 35 | [Vorlagen](#vorlagen-von-t): eingebaute Bedingungen (`VON T IS A Rechnzoi`, `Vagleichboa`, `Schlissl`) und Klassen mit `VON`, die eine Schnittstelle können (`KLASSE Stapl VON T KAUN Zöhboa`) | fertig |
| 36 | Werkzeuge: [`oida format`](#ordnung-und-beschreibung-oida-format-und-oida-doku) bringt Dateien in Form (auch aus VS Code), `oida doku` macht aus den Kommentaren eine Beschreibung | fertig |
| 37 | [Fenster und Ton unter Linux](#windows-und-linux): Cairo und X11, Töne über ALSA; MP3-Musik dort noch nicht | fertig |
| 38 | [Eine Datenbank](#eine-datenbank-sqlite): `BRAUCH datnbank` (SQLite), ganz in OIDA geschrieben und über Schritt 29 angebunden; Werte kommen über `?` ins SQL, nie in den Text | fertig |
| 39 | [`JE NOCHDEM` mit Mustern](#nach-fällen-je-nochdem): Klassen und Schnittstellen (`BEI Dackl OIS d`), Tupel (`BEI (0, _)`), feste Werte und Muster ineinander (`BEI Auftrog.ZEICHN(Form.KREIS(r), (0, 0))`) | fertig |
| 40 | [Kleine Zahlentypen](#typen) zum Speichern: `BYTE`, `ZOI32`, `KOMMAZOI32`. Gerechnet wird mit `ZOI` und `KOMMAZOI`; hinein geht es nur mit Absicht (`BYTE(x)`), und was nicht passt, bricht ab | fertig |
| 41 | [Kreise im Speicher](#klassen): Objekte und Listen, die nur noch aufeinander zeigen, findet OIDA selbst und gibt sie frei. Programme ohne solche Typen merken davon nichts | fertig |
| 42 | [Ein Topf](#ein-topf-ein-wert-für-alle-threads): ein Wert, an den alle Threads kommen, mit `rühr_um` zum Ändern in einem Zug. Objekte einer `KLASSE` bleiben bei ihrem Thread | fertig |
| 43 | Mehr vom [Überladen](#mehrere-fassungen-und-eigene-rechenzeichen): eigenes `==` (und `!=` daraus), eine Funktion mit `VON` neben festen Fassungen, mehrere Fassungen einer Methode | fertig |
| 44 | Musik unter Linux und WAV: MP3 entpackt dort libmpg123 (kein eigener Entpacker), [WAV-Dateien](#töne) gehen auf beiden Systemen; der Ton unter Linux ist jetzt wirklich geprüft | fertig |
| 45 | Im [Fenster](#ein-fenster-zeichnen-tasten-und-maus): getippter Text (`eingabe_text()`), Tasten, die sich beim Halten wiederholen (`taste_wieda`), Vollbild (`voibüd`) | fertig |
| 46 | Eine [Bedienoberfläche](#knöpfe-textfelder-und-listen-brauch-knepf) im Fenster (`BRAUCH knepf`): Knöpfe, Textfelder, Häkchen, Schieber und Listen zum Auswählen, ganz in OIDA geschrieben | fertig |
| 47 | Ein [HTTP-Server](#ein-http-server-brauch-wirt) als Bibliothek (`BRAUCH wirt`): Wege mit benannten Stücken, Formulare, JSON, Dateien aus einem Ordner; in OIDA geschrieben, mit Threads zum Lesen und Schicken | fertig |
| 48 | [HTTPS-Server und WebSockets](#ein-http-server-brauch-wirt): `w.sockn` für Sockn, `w.sicha` für HTTPS und `wss` (unter Windows SChannel, unter Linux OpenSSL); der Gast traut mit `netz_trau` einem eigenen Zertifikat | fertig |
| 49 | [Datenbank](#eine-datenbank-sqlite): Zeilen Stück für Stück (`db.fia_jede`), rohe Bytes (`BLOB` als `LISTN VON ZOI`), eine Zeile direkt in eine `STRUKTUR` (`frog_ois VON Typ`, `zeiln_ois VON Typ`) | fertig |
| 50 | [Schnelleres Übersetzen](#wie-lang-dauert-das-übersetzen): große Programme in Teilen auf allen Kernen (RogueWave 3,7 s -> 1,3 s), ein Zwischenspeicher für Teile und fertige Programme (ohne Änderung 0,2 s), `--zeit` und `--frisch` | fertig |
| 51 | [Editor-Hilfe außerhalb von VS Code](#in-anderen-editoren-programmieren): `oida lsp`, ein Language Server mit Fehlern, Einfärben, Vorschlägen, Beschreibungen, Springen, Gliederung und Zammramen; mit Neovim ausprobiert | fertig |
| 52 | [Pakete](#pakete-bibliotheken-von-anderen-holen) mit Versionen (`oida hol wer/paket@^1.2`, die Marken auf GitHub) und einem Verzeichnis ([`oida-pakete`](https://github.com/lelewithheart/oida-pakete), `oida hol name`, `oida suach`) | fertig |
| 53 | Den Compiler mit [zufälligen Programmen beschießen](#bauen): ein Erzeuger mit bekannter Ausgabe (optimiert, ohne Optimierung, in Teilen) und verdorbene Programme gegen Compiler, Editor-Schnittstelle und Zammramen; in jedem `cargo test` eine kleine Runde | fertig |
| 54 | Ein [zweites größeres Programm](#ein-zweites-programm-die-tafel) neben RogueWave: die Tafel im Browser (Wirt, Sockn, SQLite); was dabei genervt hat, ist jetzt [`w.api`](#ein-http-server-brauch-wirt) (Wege, die scheitern dürfen) | fertig |
| 55 | Eine [Einführung zum Lernen](einfuehrung/README.md): zwölf Lektionen mit Programmen, Aufgaben und Lösungen; jedes Programm darin prüft ein Test (Ausgabe und dass es wörtlich im Text steht) | fertig |
| 56 | [Noch einmal messen](#wie-schnell-ist-das) und mit C# vergleichen: ein zehntes Programm (Verzeichnisse) in allen Sprachen; die Schwäche dort behoben (575 ms -> 120 ms, `HAU AUSSE` nicht mehr so teuer wie das ganze Verzeichnis); im Mittel braucht C# 1,83-mal so lang wie OIDA | fertig |
| 57 | [Englische Wörter](#englische-wörter-eoida): Dateien mit `.eoida` (`DUDE` statt `OIDA`), gemischt mit Dateien im Dialekt; Formatieren, Editor, Language Server und VS Code kennen sie | fertig |
| 58 | [macOS](#macos-ungeprüft), gebaut ohne Mac: Ziel und Linker für macOS, SQLite und OpenSSL von dort, Fenster und Ton mit einer Meldung, dass es sie noch nicht gibt; `installer/macos/pruefen.sh` baut und prüft alles auf einem Mac. **Ungeprüft**, bis es jemand auf einem Mac getestet hat | gebaut, ungeprüft |

Für VS Code gibt es Einfärben, Fehler, Vorschläge und Starten schon (Ordner `vscode`). Springen
zur Definition, Umbenennen und der Debugger sind die Schritte 19 und 20.

Später, ohne festen Platz: der `oidasql`-Block (9), der Rest des Spiels (8c), Programme mit
Threads im Leistungsvergleich (26).

Die Schritte 29 bis 38 waren die erste Stufe: gut genug für eigene Programme. Die Schritte 39
bis 58 sind die zweite: was noch fehlt, damit auch andere OIDA ernsthaft verwenden könnten.
ARM unter Linux ist nicht dabei (dafür fehlt ein Rechner zum Ausprobieren).
