# Leistungsvergleich

Erzeugt mit `cargo run --release -p oida-messen` am 2026-11-30. Nicht von Hand ändern.

![Laufzeit je Programm und Sprache](ergebnis.svg)

Rechner: AMD Ryzen 5 8645HS w/ Radeon 760M Graphics, 14 GB Arbeitsspeicher, Microsoft Windows 11 Pro

| Sprache | Art | Version |
|---|---|---|
| OIDA | übersetzt (LLVM) | oida 0.61.0 |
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
| hallo | 19 ms | 14 ms | 12 ms | 106 ms | 105 ms | 81 ms | 195 ms |
| fib | 420 ms | 453 ms | 384 ms | 651 ms | 580 ms | 1,64 s | 19,41 s |
| primzahlen | 502 ms | 478 ms | 480 ms | 647 ms | 650 ms | 579 ms | 18,97 s |
| collatz | 192 ms | 196 ms | 191 ms | 392 ms | 442 ms | 2,90 s | 27,96 s |
| mandelbrot | 237 ms | 365 ms | 236 ms | 325 ms | 486 ms | 316 ms | 28,93 s |
| teilchen | 100 ms | 74 ms | 80 ms | 235 ms | 299 ms | 265 ms | 13,12 s |
| objekte | 247 ms | 247 ms | 187 ms | 308 ms | 646 ms | 283 ms | 13,29 s |
| texte | 159 ms | 100 ms | 185 ms | 155 ms | 172 ms | 134 ms | 627 ms |
| verzeichnis | 120 ms | 85 ms | 92 ms | 305 ms | 267 ms | 352 ms | 1,47 s |
| ausgabe | 129 ms | 530 ms | 161 ms | 243 ms | 433 ms | 383 ms | 4,70 s |

## Überblick: Zeit im Verhältnis zu OIDA

1,00× heißt gleich schnell wie OIDA, 2× heißt doppelt so lang, 0,5× halb so lang. Die letzte Zeile ist das geometrische Mittel über alle Programme.

| Programm | OIDA | C | Rust | C# | Java | JavaScript | Python |
|---|---:|---:|---:|---:|---:|---:|---:|
| hallo | 1,00× | 0,71× | 0,64× | 5,51× | 5,48× | 4,25× | 10× |
| fib | 1,00× | 1,08× | 0,92× | 1,55× | 1,38× | 3,90× | 46× |
| primzahlen | 1,00× | 0,95× | 0,96× | 1,29× | 1,30× | 1,15× | 38× |
| collatz | 1,00× | 1,02× | 0,99× | 2,04× | 2,30× | 15× | 146× |
| mandelbrot | 1,00× | 1,54× | 1,00× | 1,37× | 2,05× | 1,34× | 122× |
| teilchen | 1,00× | 0,74× | 0,79× | 2,34× | 2,99× | 2,64× | 131× |
| objekte | 1,00× | 1,00× | 0,76× | 1,25× | 2,61× | 1,15× | 54× |
| texte | 1,00× | 0,63× | 1,16× | 0,98× | 1,08× | 0,84× | 3,93× |
| verzeichnis | 1,00× | 0,71× | 0,77× | 2,54× | 2,22× | 2,94× | 12× |
| ausgabe | 1,00× | 4,11× | 1,25× | 1,89× | 3,36× | 2,97× | 36× |
| **Mittel** | **1,00×** | **1,04×** | **0,90×** | **1,83×** | **2,22×** | **2,47×** | **36×** |

## Überblick: Speicher

Der höchste Arbeitsspeicher, den das Programm gebraucht hat. Kleiner ist besser.

![Arbeitsspeicher je Sprache](speicher.svg)

| Programm | OIDA | C | Rust | C# | Java | JavaScript | Python |
|---|---:|---:|---:|---:|---:|---:|---:|
| hallo | 4,4 MB | 4,1 MB | 4,2 MB | 22,1 MB | 54,9 MB | 33,4 MB | 23,5 MB |
| fib | 4,4 MB | 4,1 MB | 4,2 MB | 22,2 MB | 55,4 MB | 35,4 MB | 23,4 MB |
| primzahlen | 4,4 MB | 4,1 MB | 4,2 MB | 22,3 MB | 55,7 MB | 36,0 MB | 23,4 MB |
| collatz | 4,4 MB | 4,1 MB | 4,2 MB | 23,1 MB | 56,1 MB | 36,2 MB | 23,3 MB |
| mandelbrot | 4,4 MB | 4,1 MB | 4,2 MB | 22,4 MB | 56,1 MB | 37,4 MB | 23,2 MB |
| teilchen | 8,9 MB | 6,6 MB | 8,7 MB | 29,2 MB | 62,6 MB | 69,8 MB | 46,8 MB |
| objekte | 10,0 MB | 9,0 MB | 9,0 MB | 28,4 MB | 62,2 MB | 61,5 MB | 38,1 MB |
| texte | 4,4 MB | 4,1 MB | 4,2 MB | 32,3 MB | 96,0 MB | 43,8 MB | 23,4 MB |
| verzeichnis | 8,2 MB | 7,1 MB | 8,0 MB | 27,7 MB | 111,8 MB | 44,1 MB | 28,6 MB |
| ausgabe | 4,5 MB | 4,1 MB | 4,2 MB | 33,1 MB | 130,4 MB | 79,9 MB | 25,0 MB |

## Die Programme im Einzelnen

### hallo

Nur eine Zeile ausgeben. Misst, wie lange ein Programm zum Starten braucht.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 19 ms | 1,00× | 7 | 4,4 MB | 359 ms | 377 KB |
| C | 14 ms | 0,71× | 7 | 4,1 MB | 330 ms | 60 KB |
| Rust | 12 ms | 0,64× | 7 | 4,2 MB | 754 ms | 412 KB |
| C# | 106 ms | 5,51× | 7 | 22,1 MB | 1,43 s | 4 KB |
| Java | 105 ms | 5,48× | 7 | 54,9 MB | 859 ms | 0 KB |
| JavaScript | 81 ms | 4,25× | 7 | 33,4 MB | – | – |
| Python | 195 ms | 10× | 7 | 23,5 MB | – | – |

### fib

Fibonacci-Zahl 40, rekursiv. Misst Funktionsaufrufe (rund 330 Millionen).

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 420 ms | 1,00× | 7 | 4,4 MB | 339 ms | 378 KB |
| C | 453 ms | 1,08× | 7 | 4,1 MB | 332 ms | 61 KB |
| Rust | 384 ms | 0,92× | 7 | 4,2 MB | 495 ms | 414 KB |
| C# | 651 ms | 1,55× | 7 | 22,2 MB | 1,08 s | 4 KB |
| Java | 580 ms | 1,38× | 7 | 55,4 MB | 846 ms | 1 KB |
| JavaScript | 1,64 s | 3,90× | 5 | 35,4 MB | – | – |
| Python | 19,41 s | 46× | 3 | 23,4 MB | – | – |

### primzahlen

Primzahlen unter 2 Millionen zählen, durch Probeteilen. Misst Schleifen und Teilen mit Rest.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 502 ms | 1,00× | 7 | 4,4 MB | 386 ms | 378 KB |
| C | 478 ms | 0,95× | 7 | 4,1 MB | 313 ms | 61 KB |
| Rust | 480 ms | 0,96× | 7 | 4,2 MB | 555 ms | 414 KB |
| C# | 647 ms | 1,29× | 7 | 22,3 MB | 1,02 s | 4 KB |
| Java | 650 ms | 1,30× | 7 | 55,7 MB | 832 ms | 1 KB |
| JavaScript | 579 ms | 1,15× | 7 | 36,0 MB | – | – |
| Python | 18,97 s | 38× | 3 | 23,4 MB | – | – |

### collatz

Längste Collatz-Folge für Startwerte unter 1 Million. Misst Schleifen, Verzweigungen und Rechnen mit ganzen Zahlen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 192 ms | 1,00× | 7 | 4,4 MB | 373 ms | 378 KB |
| C | 196 ms | 1,02× | 7 | 4,1 MB | 343 ms | 61 KB |
| Rust | 191 ms | 0,99× | 7 | 4,2 MB | 577 ms | 414 KB |
| C# | 392 ms | 2,04× | 7 | 23,1 MB | 1,16 s | 4 KB |
| Java | 442 ms | 2,30× | 7 | 56,1 MB | 886 ms | 1 KB |
| JavaScript | 2,90 s | 15× | 5 | 36,2 MB | – | – |
| Python | 27,96 s | 146× | 1 | 23,3 MB | – | – |

### mandelbrot

Mandelbrot-Menge auf 1000 x 1000 Punkten. Höchstens 300 Schritte je Punkt; misst Rechnen mit Kommazahlen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 237 ms | 1,00× | 7 | 4,4 MB | 375 ms | 379 KB |
| C | 365 ms | 1,54× | 7 | 4,1 MB | 348 ms | 62 KB |
| Rust | 236 ms | 1,00× | 7 | 4,2 MB | 530 ms | 414 KB |
| C# | 325 ms | 1,37× | 7 | 22,4 MB | 1,02 s | 4 KB |
| Java | 486 ms | 2,05× | 7 | 56,1 MB | 881 ms | 1 KB |
| JavaScript | 316 ms | 1,34× | 7 | 37,4 MB | – | – |
| Python | 28,93 s | 122× | 1 | 23,2 MB | – | – |

### teilchen

Hunderttausend Teilchen in einer Liste, 300 Runden lang bewegt. Misst Listen von Strukturen.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 100 ms | 1,00× | 7 | 8,9 MB | 384 ms | 381 KB |
| C | 74 ms | 0,74× | 7 | 6,6 MB | 407 ms | 62 KB |
| Rust | 80 ms | 0,79× | 7 | 8,7 MB | 619 ms | 414 KB |
| C# | 235 ms | 2,34× | 7 | 29,2 MB | 1,07 s | 4 KB |
| Java | 299 ms | 2,99× | 7 | 62,6 MB | 923 ms | 1 KB |
| JavaScript | 265 ms | 2,64× | 7 | 69,8 MB | – | – |
| Python | 13,12 s | 131× | 3 | 46,8 MB | – | – |

### objekte

Hunderttausend Objekte aus drei Klassen, 200 Runden lang bewegt. Misst Klassen und überschriebene Methoden.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 247 ms | 1,00× | 7 | 10,0 MB | 404 ms | 386 KB |
| C | 247 ms | 1,00× | 7 | 9,0 MB | 352 ms | 62 KB |
| Rust | 187 ms | 0,76× | 7 | 9,0 MB | 644 ms | 417 KB |
| C# | 308 ms | 1,25× | 7 | 28,4 MB | 959 ms | 5 KB |
| Java | 646 ms | 2,61× | 7 | 62,2 MB | 908 ms | 3 KB |
| JavaScript | 283 ms | 1,15× | 7 | 61,5 MB | – | – |
| Python | 13,29 s | 54× | 3 | 38,1 MB | – | – |

### texte

Eine Million kurze Texte zusammenbauen und vergleichen. Misst Texte und den Speicher dafür.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 159 ms | 1,00× | 7 | 4,4 MB | 409 ms | 380 KB |
| C | 100 ms | 0,63× | 7 | 4,1 MB | 356 ms | 63 KB |
| Rust | 185 ms | 1,16× | 7 | 4,2 MB | 521 ms | 416 KB |
| C# | 155 ms | 0,98× | 7 | 32,3 MB | 1,05 s | 4 KB |
| Java | 172 ms | 1,08× | 7 | 96,0 MB | 901 ms | 1 KB |
| JavaScript | 134 ms | 0,84× | 7 | 43,8 MB | – | – |
| Python | 627 ms | 3,93× | 7 | 23,4 MB | – | – |

### verzeichnis

Ein Verzeichnis (Hash-Map) mit ganzen Zahlen: drei Millionen Mal zählen, dann 150 001 Mal nachschauen. Misst Verzeichnisse.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 120 ms | 1,00× | 7 | 8,2 MB | 366 ms | 382 KB |
| C | 85 ms | 0,71× | 7 | 7,1 MB | 333 ms | 62 KB |
| Rust | 92 ms | 0,77× | 7 | 8,0 MB | 965 ms | 419 KB |
| C# | 305 ms | 2,54× | 7 | 27,7 MB | 985 ms | 4 KB |
| Java | 267 ms | 2,22× | 7 | 111,8 MB | 920 ms | 2 KB |
| JavaScript | 352 ms | 2,94× | 7 | 44,1 MB | – | – |
| Python | 1,47 s | 12× | 5 | 28,6 MB | – | – |

### ausgabe

Zwei Millionen Zeilen ausgeben. Misst die Ausgabe.

| Sprache | Zeit | zu OIDA | Runden | Speicher | Bauen | Größe |
|---|---:|---:|---:|---:|---:|---:|
| OIDA | 129 ms | 1,00× | 7 | 4,5 MB | 358 ms | 378 KB |
| C | 530 ms | 4,11× | 7 | 4,1 MB | 357 ms | 61 KB |
| Rust | 161 ms | 1,25× | 7 | 4,2 MB | 619 ms | 420 KB |
| C# | 243 ms | 1,89× | 7 | 33,1 MB | 989 ms | 4 KB |
| Java | 433 ms | 3,36× | 7 | 130,4 MB | 868 ms | 1 KB |
| JavaScript | 383 ms | 2,97× | 7 | 79,9 MB | – | – |
| Python | 4,70 s | 36× | 5 | 25,0 MB | – | – |

