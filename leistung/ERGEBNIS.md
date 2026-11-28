# Leistungsvergleich

Erzeugt mit `cargo run --release -p oida-messen` am 2026-11-28. Nicht von Hand ändern.

![Laufzeit je Programm und Sprache](ergebnis.svg)

Rechner: AMD Ryzen 5 8645HS w/ Radeon 760M Graphics, 14 GB Arbeitsspeicher, Microsoft Windows 11 Pro

| Sprache | Art | Version |
|---|---|---|
| OIDA | übersetzt (LLVM) | oida 0.25.0 |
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
| hallo | 14 ms | 13 ms | 12 ms | 99 ms | 115 ms | 83 ms | 174 ms |
| fib | 397 ms | 467 ms | 370 ms | 628 ms | 559 ms | 1,66 s | 19,09 s |
| primzahlen | 478 ms | 491 ms | 491 ms | 654 ms | 680 ms | 573 ms | 18,81 s |
| collatz | 189 ms | 189 ms | 195 ms | 382 ms | 441 ms | 2,91 s | 25,83 s |
| mandelbrot | 245 ms | 366 ms | 234 ms | 315 ms | 469 ms | 301 ms | 30,83 s |
| teilchen | 96 ms | 75 ms | 73 ms | 206 ms | 291 ms | 247 ms | 11,48 s |
| objekte | 277 ms | 184 ms | 169 ms | 297 ms | 622 ms | 274 ms | 12,45 s |
| texte | 172 ms | 103 ms | 190 ms | 127 ms | 156 ms | 137 ms | 620 ms |
| ausgabe | 102 ms | 529 ms | 147 ms | 226 ms | 417 ms | 321 ms | 4,57 s |

## Überblick: Zeit im Verhältnis zu OIDA

1,00× heißt gleich schnell wie OIDA, 2× heißt doppelt so lang, 0,5× halb so lang. Die letzte Zeile ist das geometrische Mittel über alle Programme.

| Programm | OIDA | C | Rust | C# | Java | JavaScript | Python |
|---|---:|---:|---:|---:|---:|---:|---:|
| hallo | 1,00× | 0,91× | 0,90× | 7,20× | 8,33× | 6,01× | 13× |
| fib | 1,00× | 1,18× | 0,93× | 1,58× | 1,41× | 4,17× | 48× |
| primzahlen | 1,00× | 1,03× | 1,03× | 1,37× | 1,42× | 1,20× | 39× |
| collatz | 1,00× | 1,00× | 1,03× | 2,02× | 2,33× | 15× | 137× |
| mandelbrot | 1,00× | 1,50× | 0,96× | 1,29× | 1,91× | 1,23× | 126× |
| teilchen | 1,00× | 0,78× | 0,77× | 2,15× | 3,04× | 2,58× | 120× |
| objekte | 1,00× | 0,66× | 0,61× | 1,07× | 2,24× | 0,99× | 45× |
| texte | 1,00× | 0,60× | 1,10× | 0,74× | 0,91× | 0,80× | 3,61× |
| ausgabe | 1,00× | 5,19× | 1,44× | 2,22× | 4,09× | 3,15× | 45× |
| **Mittel** | **1,00×** | **1,11×** | **0,95×** | **1,75×** | **2,31×** | **2,49×** | **41×** |

## Überblick: Speicher

Der höchste Arbeitsspeicher, den das Programm gebraucht hat. Kleiner ist besser.

![Arbeitsspeicher je Sprache](speicher.svg)

| Programm | OIDA | C | Rust | C# | Java | JavaScript | Python |
|---|---:|---:|---:|---:|---:|---:|---:|
| hallo | 4,7 MB | 4,6 MB | 4,7 MB | 22,2 MB | 54,9 MB | 33,5 MB | 23,5 MB |
| fib | 4,7 MB | 4,7 MB | 4,7 MB | 22,2 MB | 55,4 MB | 35,4 MB | 23,4 MB |
| primzahlen | 4,9 MB | 4,6 MB | 4,7 MB | 22,2 MB | 55,8 MB | 36,1 MB | 23,4 MB |
| collatz | 4,7 MB | 4,6 MB | 4,7 MB | 23,1 MB | 56,2 MB | 36,2 MB | 23,3 MB |
| mandelbrot | 4,7 MB | 4,6 MB | 4,7 MB | 22,3 MB | 56,3 MB | 38,2 MB | 23,4 MB |
| teilchen | 9,2 MB | 7,2 MB | 9,2 MB | 29,1 MB | 62,5 MB | 72,6 MB | 47,0 MB |
| objekte | 10,3 MB | 9,5 MB | 9,6 MB | 28,6 MB | 62,3 MB | 61,5 MB | 38,4 MB |
| texte | 4,7 MB | 4,6 MB | 4,7 MB | 32,2 MB | 95,2 MB | 44,0 MB | 23,5 MB |
| ausgabe | 4,8 MB | 4,6 MB | 4,7 MB | 33,0 MB | 129,4 MB | 79,2 MB | 25,0 MB |

## Die Programme im Einzelnen

### hallo

Nur eine Zeile ausgeben. Misst, wie lange ein Programm zum Starten braucht.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 14 ms | 1,00× | 7 | 4,7 MB | 351 ms | 330 KB |
| C | 13 ms | 0,91× | 7 | 4,6 MB | 505 ms | 60 KB |
| Rust | 12 ms | 0,90× | 7 | 4,7 MB | 440 ms | 412 KB |
| C# | 99 ms | 7,20× | 7 | 22,2 MB | 1,69 s | 4 KB |
| Java | 115 ms | 8,33× | 7 | 54,9 MB | 1,09 s | 0 KB |
| JavaScript | 83 ms | 6,01× | 7 | 33,5 MB | – | – |
| Python | 174 ms | 13× | 7 | 23,5 MB | – | – |

### fib

Fibonacci-Zahl 40, rekursiv. Misst Funktionsaufrufe (rund 330 Millionen).

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 397 ms | 1,00× | 7 | 4,7 MB | 351 ms | 330 KB |
| C | 467 ms | 1,18× | 7 | 4,7 MB | 395 ms | 61 KB |
| Rust | 370 ms | 0,93× | 7 | 4,7 MB | 464 ms | 414 KB |
| C# | 628 ms | 1,58× | 7 | 22,2 MB | 979 ms | 4 KB |
| Java | 559 ms | 1,41× | 7 | 55,4 MB | 819 ms | 1 KB |
| JavaScript | 1,66 s | 4,17× | 5 | 35,4 MB | – | – |
| Python | 19,09 s | 48× | 3 | 23,4 MB | – | – |

### primzahlen

Primzahlen unter 2 Millionen zählen, durch Probeteilen. Misst Schleifen und Teilen mit Rest.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 478 ms | 1,00× | 7 | 4,9 MB | 377 ms | 330 KB |
| C | 491 ms | 1,03× | 7 | 4,6 MB | 296 ms | 61 KB |
| Rust | 491 ms | 1,03× | 7 | 4,7 MB | 419 ms | 414 KB |
| C# | 654 ms | 1,37× | 7 | 22,2 MB | 998 ms | 4 KB |
| Java | 680 ms | 1,42× | 7 | 55,8 MB | 813 ms | 1 KB |
| JavaScript | 573 ms | 1,20× | 7 | 36,1 MB | – | – |
| Python | 18,81 s | 39× | 3 | 23,4 MB | – | – |

### collatz

Längste Collatz-Folge für Startwerte unter 1 Million. Misst Schleifen, Verzweigungen und Rechnen mit ganzen Zahlen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 189 ms | 1,00× | 7 | 4,7 MB | 370 ms | 330 KB |
| C | 189 ms | 1,00× | 7 | 4,6 MB | 363 ms | 61 KB |
| Rust | 195 ms | 1,03× | 7 | 4,7 MB | 482 ms | 414 KB |
| C# | 382 ms | 2,02× | 7 | 23,1 MB | 1,04 s | 4 KB |
| Java | 441 ms | 2,33× | 7 | 56,2 MB | 817 ms | 1 KB |
| JavaScript | 2,91 s | 15× | 5 | 36,2 MB | – | – |
| Python | 25,83 s | 137× | 1 | 23,3 MB | – | – |

### mandelbrot

Mandelbrot-Menge auf 1000 x 1000 Punkten. Höchstens 300 Schritte je Punkt; misst Rechnen mit Kommazahlen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 245 ms | 1,00× | 7 | 4,7 MB | 356 ms | 330 KB |
| C | 366 ms | 1,50× | 7 | 4,6 MB | 312 ms | 62 KB |
| Rust | 234 ms | 0,96× | 7 | 4,7 MB | 466 ms | 414 KB |
| C# | 315 ms | 1,29× | 7 | 22,3 MB | 949 ms | 4 KB |
| Java | 469 ms | 1,91× | 7 | 56,3 MB | 753 ms | 1 KB |
| JavaScript | 301 ms | 1,23× | 7 | 38,2 MB | – | – |
| Python | 30,83 s | 126× | 1 | 23,4 MB | – | – |

### teilchen

Hunderttausend Teilchen in einer Liste, 300 Runden lang bewegt. Misst Listen von Strukturen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 96 ms | 1,00× | 7 | 9,2 MB | 357 ms | 334 KB |
| C | 75 ms | 0,78× | 7 | 7,2 MB | 407 ms | 62 KB |
| Rust | 73 ms | 0,77× | 7 | 9,2 MB | 516 ms | 414 KB |
| C# | 206 ms | 2,15× | 7 | 29,1 MB | 955 ms | 4 KB |
| Java | 291 ms | 3,04× | 7 | 62,5 MB | 929 ms | 1 KB |
| JavaScript | 247 ms | 2,58× | 7 | 72,6 MB | – | – |
| Python | 11,48 s | 120× | 3 | 47,0 MB | – | – |

### objekte

Hunderttausend Objekte aus drei Klassen, 200 Runden lang bewegt. Misst Klassen und überschriebene Methoden.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 277 ms | 1,00× | 7 | 10,3 MB | 338 ms | 338 KB |
| C | 184 ms | 0,66× | 7 | 9,5 MB | 312 ms | 62 KB |
| Rust | 169 ms | 0,61× | 7 | 9,6 MB | 648 ms | 417 KB |
| C# | 297 ms | 1,07× | 7 | 28,6 MB | 948 ms | 5 KB |
| Java | 622 ms | 2,24× | 7 | 62,3 MB | 899 ms | 3 KB |
| JavaScript | 274 ms | 0,99× | 7 | 61,5 MB | – | – |
| Python | 12,45 s | 45× | 3 | 38,4 MB | – | – |

### texte

Eine Million kurze Texte zusammenbauen und vergleichen. Misst Texte und den Speicher dafür.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 172 ms | 1,00× | 7 | 4,7 MB | 298 ms | 333 KB |
| C | 103 ms | 0,60× | 7 | 4,6 MB | 389 ms | 63 KB |
| Rust | 190 ms | 1,10× | 7 | 4,7 MB | 502 ms | 416 KB |
| C# | 127 ms | 0,74× | 7 | 32,2 MB | 913 ms | 4 KB |
| Java | 156 ms | 0,91× | 7 | 95,2 MB | 848 ms | 1 KB |
| JavaScript | 137 ms | 0,80× | 7 | 44,0 MB | – | – |
| Python | 620 ms | 3,61× | 7 | 23,5 MB | – | – |

### ausgabe

Zwei Millionen Zeilen ausgeben. Misst die Ausgabe.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 102 ms | 1,00× | 7 | 4,8 MB | 300 ms | 330 KB |
| C | 529 ms | 5,19× | 7 | 4,6 MB | 279 ms | 61 KB |
| Rust | 147 ms | 1,44× | 7 | 4,7 MB | 624 ms | 420 KB |
| C# | 226 ms | 2,22× | 7 | 33,0 MB | 951 ms | 4 KB |
| Java | 417 ms | 4,09× | 7 | 129,4 MB | 814 ms | 1 KB |
| JavaScript | 321 ms | 3,15× | 7 | 79,2 MB | – | – |
| Python | 4,57 s | 45× | 3 | 25,0 MB | – | – |

