# Leistungsvergleich

Erzeugt mit `cargo run --release -p oida-messen` am 2026-11-29. Nicht von Hand ändern.

![Laufzeit je Programm und Sprache](ergebnis.svg)

Rechner: AMD Ryzen 5 8645HS w/ Radeon 760M Graphics, 14 GB Arbeitsspeicher, Microsoft Windows 11 Pro

| Sprache | Art | Version |
|---|---|---|
| OIDA | übersetzt (LLVM) | oida 0.30.0 |
| C | übersetzt (LLVM, clang -O2) | clang version 23.1.5 |
| Rust | übersetzt (LLVM, opt-level 3) | rustc 1.100.0 (0ef1bc386 2026-11-09) |
| C# | Bytecode + JIT (.NET) | .NET SDK 10.0.403 |
| Java | Bytecode + JIT | openjdk version "25.0.4.1" 2026-08-18 |
| JavaScript | JIT (Node) | v26.13.0 |
| Python | Interpreter | Python 3.13.14 |

## Überblick: Zeit

Kleiner ist besser. Der mittlere Wert (Median) von mehreren Runden, samt Starten des Programms.

| Programm | OIDA | C | Rust | C# | Java | JavaScript | Python |
|---|---:|---:|---:|---:|---:|---:|---:|
| hallo | 12 ms | 11 ms | 14 ms | 91 ms | 95 ms | 79 ms | 172 ms |
| fib | 415 ms | 464 ms | 368 ms | 630 ms | 584 ms | 1,62 s | 19,21 s |
| primzahlen | 483 ms | 502 ms | 477 ms | 633 ms | 651 ms | 560 ms | 18,45 s |
| collatz | 231 ms | 195 ms | 187 ms | 365 ms | 420 ms | 2,87 s | 26,87 s |
| mandelbrot | 251 ms | 357 ms | 233 ms | 315 ms | 468 ms | 300 ms | 27,23 s |
| teilchen | 85 ms | 70 ms | 71 ms | 197 ms | 284 ms | 246 ms | 11,77 s |
| objekte | 233 ms | 189 ms | 165 ms | 292 ms | 613 ms | 266 ms | 12,50 s |
| texte | 151 ms | 112 ms | 268 ms | 127 ms | 158 ms | 124 ms | 602 ms |
| ausgabe | 104 ms | 511 ms | 151 ms | 219 ms | 414 ms | 328 ms | 4,73 s |

## Überblick: Zeit im Verhältnis zu OIDA

1,00× heißt gleich schnell wie OIDA, 2× heißt doppelt so lang, 0,5× halb so lang. Die letzte Zeile ist das geometrische Mittel über alle Programme.

| Programm | OIDA | C | Rust | C# | Java | JavaScript | Python |
|---|---:|---:|---:|---:|---:|---:|---:|
| hallo | 1,00× | 0,88× | 1,18× | 7,42× | 7,70× | 6,40× | 14× |
| fib | 1,00× | 1,12× | 0,89× | 1,52× | 1,41× | 3,90× | 46× |
| primzahlen | 1,00× | 1,04× | 0,99× | 1,31× | 1,35× | 1,16× | 38× |
| collatz | 1,00× | 0,84× | 0,81× | 1,58× | 1,82× | 12× | 116× |
| mandelbrot | 1,00× | 1,42× | 0,93× | 1,26× | 1,87× | 1,20× | 109× |
| teilchen | 1,00× | 0,82× | 0,83× | 2,31× | 3,33× | 2,88× | 138× |
| objekte | 1,00× | 0,81× | 0,71× | 1,25× | 2,63× | 1,14× | 54× |
| texte | 1,00× | 0,74× | 1,77× | 0,84× | 1,04× | 0,82× | 3,97× |
| ausgabe | 1,00× | 4,91× | 1,45× | 2,11× | 3,98× | 3,15× | 45× |
| **Mittel** | **1,00×** | **1,13×** | **1,02×** | **1,75×** | **2,30×** | **2,49×** | **42×** |

## Überblick: Speicher

Der höchste Arbeitsspeicher, den das Programm gebraucht hat. Kleiner ist besser.

![Arbeitsspeicher je Sprache](speicher.svg)

| Programm | OIDA | C | Rust | C# | Java | JavaScript | Python |
|---|---:|---:|---:|---:|---:|---:|---:|
| hallo | 4,2 MB | 4,1 MB | 4,2 MB | 22,2 MB | 55,1 MB | 33,6 MB | 23,6 MB |
| fib | 4,2 MB | 4,1 MB | 4,2 MB | 22,3 MB | 55,4 MB | 35,5 MB | 23,4 MB |
| primzahlen | 4,2 MB | 4,1 MB | 4,2 MB | 22,2 MB | 55,8 MB | 36,0 MB | 23,4 MB |
| collatz | 4,2 MB | 4,1 MB | 4,2 MB | 23,1 MB | 56,2 MB | 36,2 MB | 23,4 MB |
| mandelbrot | 4,2 MB | 4,1 MB | 4,2 MB | 22,4 MB | 56,2 MB | 37,4 MB | 23,3 MB |
| teilchen | 8,5 MB | 6,7 MB | 8,7 MB | 28,9 MB | 62,6 MB | 68,9 MB | 47,0 MB |
| objekte | 9,9 MB | 9,0 MB | 9,1 MB | 28,4 MB | 62,4 MB | 61,3 MB | 38,3 MB |
| texte | 4,4 MB | 4,1 MB | 4,2 MB | 32,2 MB | 95,5 MB | 44,0 MB | 23,5 MB |
| ausgabe | 4,3 MB | 4,1 MB | 4,2 MB | 33,1 MB | 132,0 MB | 80,1 MB | 25,0 MB |

## Die Programme im Einzelnen

### hallo

Nur eine Zeile ausgeben. Misst, wie lange ein Programm zum Starten braucht.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 12 ms | 1,00× | 7 | 4,2 MB | 292 ms | 330 KB |
| C | 11 ms | 0,88× | 7 | 4,1 MB | 264 ms | 60 KB |
| Rust | 14 ms | 1,18× | 7 | 4,2 MB | 398 ms | 412 KB |
| C# | 91 ms | 7,42× | 7 | 22,2 MB | 963 ms | 4 KB |
| Java | 95 ms | 7,70× | 7 | 55,1 MB | 755 ms | 0 KB |
| JavaScript | 79 ms | 6,40× | 7 | 33,6 MB | – | – |
| Python | 172 ms | 14× | 7 | 23,6 MB | – | – |

### fib

Fibonacci-Zahl 40, rekursiv. Misst Funktionsaufrufe (rund 330 Millionen).

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 415 ms | 1,00× | 7 | 4,2 MB | 311 ms | 330 KB |
| C | 464 ms | 1,12× | 7 | 4,1 MB | 280 ms | 61 KB |
| Rust | 368 ms | 0,89× | 7 | 4,2 MB | 410 ms | 414 KB |
| C# | 630 ms | 1,52× | 7 | 22,3 MB | 879 ms | 4 KB |
| Java | 584 ms | 1,41× | 7 | 55,4 MB | 801 ms | 1 KB |
| JavaScript | 1,62 s | 3,90× | 5 | 35,5 MB | – | – |
| Python | 19,21 s | 46× | 3 | 23,4 MB | – | – |

### primzahlen

Primzahlen unter 2 Millionen zählen, durch Probeteilen. Misst Schleifen und Teilen mit Rest.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 483 ms | 1,00× | 7 | 4,2 MB | 313 ms | 330 KB |
| C | 502 ms | 1,04× | 7 | 4,1 MB | 279 ms | 61 KB |
| Rust | 477 ms | 0,99× | 7 | 4,2 MB | 430 ms | 414 KB |
| C# | 633 ms | 1,31× | 7 | 22,2 MB | 1,13 s | 4 KB |
| Java | 651 ms | 1,35× | 7 | 55,8 MB | 821 ms | 1 KB |
| JavaScript | 560 ms | 1,16× | 7 | 36,0 MB | – | – |
| Python | 18,45 s | 38× | 3 | 23,4 MB | – | – |

### collatz

Längste Collatz-Folge für Startwerte unter 1 Million. Misst Schleifen, Verzweigungen und Rechnen mit ganzen Zahlen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 231 ms | 1,00× | 7 | 4,2 MB | 297 ms | 330 KB |
| C | 195 ms | 0,84× | 7 | 4,1 MB | 275 ms | 61 KB |
| Rust | 187 ms | 0,81× | 7 | 4,2 MB | 421 ms | 414 KB |
| C# | 365 ms | 1,58× | 7 | 23,1 MB | 979 ms | 4 KB |
| Java | 420 ms | 1,82× | 7 | 56,2 MB | 778 ms | 1 KB |
| JavaScript | 2,87 s | 12× | 5 | 36,2 MB | – | – |
| Python | 26,87 s | 116× | 1 | 23,4 MB | – | – |

### mandelbrot

Mandelbrot-Menge auf 1000 x 1000 Punkten. Höchstens 300 Schritte je Punkt; misst Rechnen mit Kommazahlen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 251 ms | 1,00× | 7 | 4,2 MB | 307 ms | 330 KB |
| C | 357 ms | 1,42× | 7 | 4,1 MB | 273 ms | 62 KB |
| Rust | 233 ms | 0,93× | 7 | 4,2 MB | 399 ms | 414 KB |
| C# | 315 ms | 1,26× | 7 | 22,4 MB | 937 ms | 4 KB |
| Java | 468 ms | 1,87× | 7 | 56,2 MB | 723 ms | 1 KB |
| JavaScript | 300 ms | 1,20× | 7 | 37,4 MB | – | – |
| Python | 27,23 s | 109× | 1 | 23,3 MB | – | – |

### teilchen

Hunderttausend Teilchen in einer Liste, 300 Runden lang bewegt. Misst Listen von Strukturen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 85 ms | 1,00× | 7 | 8,5 MB | 310 ms | 334 KB |
| C | 70 ms | 0,82× | 7 | 6,7 MB | 290 ms | 62 KB |
| Rust | 71 ms | 0,83× | 7 | 8,7 MB | 457 ms | 414 KB |
| C# | 197 ms | 2,31× | 7 | 28,9 MB | 900 ms | 4 KB |
| Java | 284 ms | 3,33× | 7 | 62,6 MB | 857 ms | 1 KB |
| JavaScript | 246 ms | 2,88× | 7 | 68,9 MB | – | – |
| Python | 11,77 s | 138× | 3 | 47,0 MB | – | – |

### objekte

Hunderttausend Objekte aus drei Klassen, 200 Runden lang bewegt. Misst Klassen und überschriebene Methoden.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 233 ms | 1,00× | 7 | 9,9 MB | 321 ms | 342 KB |
| C | 189 ms | 0,81× | 7 | 9,0 MB | 320 ms | 62 KB |
| Rust | 165 ms | 0,71× | 7 | 9,1 MB | 564 ms | 417 KB |
| C# | 292 ms | 1,25× | 7 | 28,4 MB | 960 ms | 5 KB |
| Java | 613 ms | 2,63× | 7 | 62,4 MB | 825 ms | 3 KB |
| JavaScript | 266 ms | 1,14× | 7 | 61,3 MB | – | – |
| Python | 12,50 s | 54× | 3 | 38,3 MB | – | – |

### texte

Eine Million kurze Texte zusammenbauen und vergleichen. Misst Texte und den Speicher dafür.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 151 ms | 1,00× | 7 | 4,4 MB | 365 ms | 336 KB |
| C | 112 ms | 0,74× | 7 | 4,1 MB | 338 ms | 63 KB |
| Rust | 268 ms | 1,77× | 7 | 4,2 MB | 447 ms | 416 KB |
| C# | 127 ms | 0,84× | 7 | 32,2 MB | 901 ms | 4 KB |
| Java | 158 ms | 1,04× | 7 | 95,5 MB | 928 ms | 1 KB |
| JavaScript | 124 ms | 0,82× | 7 | 44,0 MB | – | – |
| Python | 602 ms | 3,97× | 7 | 23,5 MB | – | – |

### ausgabe

Zwei Millionen Zeilen ausgeben. Misst die Ausgabe.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 104 ms | 1,00× | 7 | 4,3 MB | 296 ms | 330 KB |
| C | 511 ms | 4,91× | 7 | 4,1 MB | 266 ms | 61 KB |
| Rust | 151 ms | 1,45× | 7 | 4,2 MB | 548 ms | 420 KB |
| C# | 219 ms | 2,11× | 7 | 33,1 MB | 938 ms | 4 KB |
| Java | 414 ms | 3,98× | 7 | 132,0 MB | 773 ms | 1 KB |
| JavaScript | 328 ms | 3,15× | 7 | 80,1 MB | – | – |
| Python | 4,73 s | 45× | 5 | 25,0 MB | – | – |

