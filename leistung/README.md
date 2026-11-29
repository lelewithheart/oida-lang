# Leistungsvergleich

Wie schnell ist OIDA im Vergleich zu anderen Sprachen? Hier liegen dieselben neun Programme
in OIDA, C, Rust, C#, Java, JavaScript und Python, dazu ein Werkzeug, das sie baut, laufen lässt und misst.

![Laufzeit je Programm und Sprache](ergebnis.svg)

![Arbeitsspeicher je Sprache](speicher.svg)

Alle Zahlen als Tabellen stehen in [ERGEBNIS.md](ERGEBNIS.md), die rohen Messwerte in [ergebnis.csv](ergebnis.csv).

## Messen

Im Projektordner:

```
cargo build --release
cargo run --release -p oida-messen
```

Das dauert rund zehn Minuten (Python braucht am längsten) und schreibt `ERGEBNIS.md`,
`ergebnis.csv` und die beiden Grafiken neu. Währenddessen den Rechner in Ruhe lassen und das
Netzteil anstecken, sonst schwanken die Zeiten.

```
cargo run --release -p oida-messen -- fib collatz     nur diese Programme
cargo run --release -p oida-messen -- --ohne python   eine Sprache auslassen
cargo run --release -p oida-messen -- --nur-grafik    nicht messen, nur die Grafiken neu zeichnen
```

Sprachen, die am Rechner fehlen, werden ausgelassen. Gebraucht werden:

| Sprache    | Was da sein muss                                                            |
|------------|-----------------------------------------------------------------------------|
| C          | `clang` (aus llvm-mingw)                                                    |
| Rust       | `rustc`                                                                     |
| C#         | das .NET-SDK (`dotnet`); der Compiler wird direkt aufgerufen, ohne Projekt und ohne Netz |
| Java       | `javac` und `java` (im PATH, über `JAVA_HOME` oder das Java von DataGrip)   |
| JavaScript | `node`                                                                      |
| Python     | `python`                                                                    |

## Die Programme

| Programm     | Was es tut                                              | Was es misst                         |
|--------------|---------------------------------------------------------|--------------------------------------|
| `hallo`      | eine Zeile ausgeben                                     | wie lange das Starten dauert         |
| `fib`        | Fibonacci-Zahl 40, rekursiv                             | Funktionsaufrufe                     |
| `primzahlen` | Primzahlen unter 2 Millionen zählen (Probeteilen)       | Schleifen, Teilen mit Rest           |
| `collatz`    | längste Collatz-Folge unter 1 Million                   | Schleifen, Verzweigungen, ganze Zahlen |
| `mandelbrot` | Mandelbrot-Menge auf 1000 x 1000 Punkten                | Rechnen mit Kommazahlen              |
| `teilchen`   | 100 000 Teilchen in einer Liste, 300 Runden bewegt      | Listen von Strukturen                |
| `objekte`    | 100 000 Objekte aus drei Klassen, 200 Runden bewegt     | Klassen, überschriebene Methoden     |
| `texte`      | eine Million kurze Texte bauen und vergleichen          | Texte und ihr Speicher               |
| `ausgabe`    | zwei Millionen Zeilen ausgeben                          | die Ausgabe                          |

Sie liegen in `programme/<name>/`, eines je Sprache.

## Wie gemessen wird

- **Zeit:** vom Starten bis zum Ende des Programms, also samt Hochfahren von .NET, Java, Node oder Python.
  Jedes Programm läuft mehrmals (schnelle 7-mal, sehr langsame nur einmal), es zählt der mittlere
  Wert (Median). So verfälscht ein einzelner Ausreißer nach oben oder unten nichts.
- **Speicher:** der höchste Arbeitsspeicher, den der Prozess gebraucht hat (fragt Windows).
- **Bauen und Größe:** wie lange das Übersetzen dauert und wie groß das Ergebnis wird.
- **Richtigkeit:** Jede Sprache muss dieselbe Ausgabe liefern (die `.erwartet`-Datei, bei `ausgabe`
  das, was OIDA ausgibt). Sonst zählt die Messung nicht.

Damit es fair bleibt:

- Überall derselbe Rechenweg, so geschrieben, wie man es in der Sprache üblicherweise schreibt.
  Keine Tricks, keine Sonderbibliotheken.
- Ganze Zahlen haben überall 64 Bit (JavaScript nimmt seine normalen Zahlen, Python seine beliebig großen).
- C wird mit `clang -O2` gebaut, Rust mit `opt-level=3` (wie `cargo build --release`), C# mit
  `-optimize+`, OIDA wie immer.
- Bei `ausgabe` verwenden Rust, C#, Java und JavaScript einen Puffer, weil man das dort bei viel Ausgabe so macht.
- Bei `teilchen` ist ein Teilchen in C, Rust und OIDA ein Wert in der Liste, in C#, Java,
  JavaScript und Python ein eigenes Objekt (eine Klasse), weil man es dort üblicherweise so schreibt.
- Bei `objekte` hat C keine Klassen und Rust keine Vererbung. Dort steht das Übliche stattdessen:
  in C ein Zeiger auf eine Tabelle mit Funktionen, in Rust ein Trait mit `Box<dyn ...>`.

## Was die Zahlen sagen

Stand der Messung vom 29.11.2026 mit OIDA 0.30 (Ryzen 5 8645HS, Windows 11). Die genauen Werte
ändern sich von Lauf zu Lauf um ein paar Prozent, bei einzelnen Programmen um mehr (steht dabei).
Die Messungen davor waren vom 28.11.2026 mit OIDA 0.25 und vom 18.11.2026 mit OIDA 0.4.

**Beim Rechnen ist OIDA so schnell wie C und Rust.** Bei `fib`, `primzahlen` und `mandelbrot`
liegen OIDA und Rust innerhalb von 11 %, C ist dort gleich schnell oder langsamer. Das ist keine
Überraschung: Alle drei lassen LLVM den Maschinencode erzeugen, und die Typen stehen in OIDA beim
Übersetzen fest. C# braucht bei den vier Rechenprogrammen 1,3- bis 1,6-mal so lang, Java 1,4-
bis 1,9-mal, JavaScript 1,2- bis 12-mal, Python 38- bis 116-mal.

**`collatz` ist die Ausnahme:** 231 ms, C 195 ms, Rust 187 ms. Bei der Messung mit OIDA 0.25
waren es 189 ms, gleich wie C und Rust. Am Compiler liegt das nicht: 0.25 und 0.30 erzeugen für
dieses Programm denselben Code (nachgeschaut am LLVM-IR), und die zwei fertigen Programme laufen
auf demselben Rechner abwechselnd gestartet gleich schnell. Warum die Messung in dieser Nacht
dreimal 221 bis 231 ms ergeben hat und am Tag davor 189 ms, während C und Rust gleich geblieben
sind, ist nicht geklärt.

**Listen von Strukturen:** `teilchen` läuft in 85 ms, C in 70 ms, Rust in 71 ms; OIDA braucht
also um ein Fünftel länger. OIDA prüft bei jedem Zugriff, ob es die Stelle in der Liste gibt.
C#, Java und JavaScript brauchen 2,3- bis 3,3-mal so lang wie OIDA. Der Grund steht in der
Speicher-Spalte: In OIDA liegen die Teilchen als Werte dicht hintereinander in der Liste (9 MB),
dort ist jedes ein eigenes Objekt (29 bis 69 MB).

**Klassen: C und Rust sind schneller.** `objekte` läuft in 233 ms, C in 189 ms, Rust in 165 ms.
Dieser Wert streut bei OIDA stark: Mit OIDA 0.4 waren es 239 ms, bei der Messung mit 0.25
277 ms, in den anderen Läufen dieser Nacht 266 bis 291 ms. Ob zwischen 0.4 und 0.25 wirklich
etwas langsamer geworden ist, lässt sich daraus nicht sagen; untersucht ist es nicht.
Bekannt ist ein Teil des Abstands zu C und Rust: OIDA zählt bei jedem Objekt mit, das die
Schleife aus der Liste nimmt, damit es nicht verschwindet, während damit gearbeitet wird; C und
Rust tun das hier nicht (mit OIDA 0.4 nachgemessen: ohne das Mitzählen 208 statt 231 ms).
C# braucht 1,25-mal so lang wie OIDA, JavaScript 1,14-mal, Java 2,6-mal, Python 54-mal; beim
Speicher sind es 10 MB gegen 28 bis 62 MB.

**Starten und Speicher:** Ein OIDA-Programm startet in rund 12 ms und braucht 4 MB, wie C und
Rust. C# braucht 91 ms und 22 MB, Java 95 ms und 55 MB, Node 79 ms und 34 MB, Python 172 ms
und 24 MB, bevor überhaupt etwas gerechnet ist.

**Texte:** 151 ms und 4 MB (mit OIDA 0.25: 172 ms). Das ist gleich schnell wie Java (158 ms) und
langsamer als C# (127 ms), JavaScript (124 ms) und C (112 ms), das hier ohne Heap auskommt. Rust
steht diesmal mit 268 ms da, bei der Messung davor mit 190 ms; auch dieser Wert streut.

**Ausgabe:** 104 ms, am schnellsten von allen. `SCHREIB` schreibt Zahlen direkt in einen Puffer.

**Im Mittel über alle neun Programme** (geometrisches Mittel, OIDA = 1): Rust 1,02, C 1,13,
C# 1,75, Java 2,30, JavaScript 2,49, Python 42. Mit OIDA 0.25 waren es Rust 0,95, C 1,11,
C# 1,75, Java 2,31, JavaScript 2,49, Python 41; mit OIDA 0.4 Rust 1,02, C 1,17, C# 1,77,
Java 2,17, JavaScript 2,46, Python 41. Zwischen 0.25 und 0.30 hat sich also nichts verschoben,
das über die Streuung der Messung hinausgeht.

**Was noch fehlt:** Programme mit mehreren Threads. Alle neun rechnen in einem einzigen.

### Was die Optimierung gebracht hat

Die allererste Messung (noch vor OIDA 0.4) hatte Schwächen gezeigt, die danach behoben wurden.
Die Werte in der Spalte "nachher" sind die mit OIDA 0.4:

| Programm  | vorher                  | nachher           | Was geändert wurde                                   |
|-----------|-------------------------|-------------------|------------------------------------------------------|
| `texte`   | 230 bis 390 ms, 111 MB  | 172 ms, 5 MB      | Texte werden freigegeben, sobald sie niemand mehr braucht (Referenzzählung); `a + b + c` entsteht in einem Schritt |
| `ausgabe` | 365 ms                  | 118 ms            | Ausgabe ohne Sperre, Zahlen direkt in den Puffer     |
| `teilchen`| 132 ms                  | 110 ms            | LLVM erfährt, dass der Kopf einer Liste und ihre Elemente getrennter Speicher sind, und liest Länge und Datenzeiger nicht bei jedem Zugriff neu |

### Was man nicht falsch lesen soll

- **OIDA ist nicht schneller als C.** Dass C im Mittel hinter OIDA liegt, kommt von zwei Stellen,
  die nichts mit der Sprache zu tun haben: Bei `ausgabe` ist `printf` langsam (mit einem eigenen
  Puffer wäre C mindestens so schnell wie OIDA), und bei `mandelbrot` bremst eine Voreinstellung
  von clang (mit `-ffp-contract=off` ist das C-Programm genauso schnell, nachgemessen).
- **OIDA wurde auf genau diese Programme hin verbessert.** Die Optimierungen kamen, nachdem
  dieser Vergleich die Schwächen gezeigt hatte. Die Programme der anderen Sprachen sind normal
  geschrieben und nicht nachgeschärft. Der Vergleich ist also für OIDA eher freundlich.
- **Kleine Unterschiede sind Zufall.** Bis etwa 15 % zwischen OIDA, C und Rust hängen von
  Kleinigkeiten im erzeugten Code und vom Zustand des Rechners ab. Das C-Programm zu `teilchen`
  etwa lief in drei Messungen in 80 ms, in 107 ms und in 75 ms, ohne dass es jemand angefasst hat.
  Bei `fib` lief das OIDA-Programm in einem Messlauf sogar einmal in 260 ms statt 410 ms, ohne
  dass sich etwas geändert hatte.
- **Die Programme sind dieselben neun wie am Anfang.** Sie kommen mit Zahlen, Texten,
  Strukturen, Listen, Klassen, Schleifen und Funktionen aus, weil OIDA damals nicht mehr konnte.
  Was seither dazugekommen ist (Vorlagen, Verzeichnisse, JSON, Dateien, Netzwerk, Threads), ist
  hier nicht gemessen.

## Was der Vergleich nicht zeigt

Geschwindigkeit ist nur ein Teil davon, wie gut eine Sprache ist, und diese neun Programme sind
nur ein Teil der Sprache. Ehrlich zusammengefasst: Beim Rechnen, beim Starten und beim Speicher
hält OIDA mit C und Rust mit; bei Listen von Strukturen fehlt ein Fünftel, bei Objekten derzeit
ein Drittel. Vor C#, Java und JavaScript liegt es im Mittel deutlich, bei Objekten nur noch knapp.

Die Referenzzählung kostete bei `objekte` mit OIDA 0.4 rund 10 % der Zeit (siehe oben). Offen ist,
was sie bei großen Mengen von Texten und Listen in Listen kostet (das belasten die Programme
hier kaum) und was Threads, Verzeichnisse und JSON kosten.
