# Programmieren lernen mit OIDA

Diese Einführung ist für alle, die noch nie programmiert haben, oder nur ein bisschen. Sie geht in
zwölf Lektionen vom ersten `SCHREIB` bis zu einem kleinen Spiel. Jede Lektion hat ein Programm,
das du abtippen (oder aus diesem Ordner nehmen) und laufen lassen kannst, und am Ende ein paar
Aufgaben zum Selbermachen.

Alles, was hier steht, ist echt: Jedes Programm in dieser Einführung wird bei jedem Test des
Compilers übersetzt und gestartet, und die Ausgabe muss genau die sein, die hier steht.

Wenn du schon eine andere Sprache kannst, bist du in der [README](../README.md#typen)
schneller: Dort steht alles auf einmal.

**Inhalt**

1. [Das erste Programm](#1-das-erste-programm)
2. [Variablen und Rechnen](#2-variablen-und-rechnen)
3. [Entscheidungen](#3-entscheidungen)
4. [Schleifen](#4-schleifen)
5. [Funktionen](#5-funktionen)
6. [Listen und Verzeichnisse](#6-listen-und-verzeichnisse)
7. [Strukturen](#7-strukturen)
8. [Eingaben und Fehler](#8-eingaben-und-fehler)
9. [Werte, die fehlen können](#9-werte-die-fehlen-können)
10. [Klassen](#10-klassen)
11. [Dateien und die Bibliothek](#11-dateien-und-die-bibliothek)
12. [Ein ganzes Spiel: Zahlenraten](#12-ein-ganzes-spiel-zahlenraten)
13. [Wie es weitergeht](#wie-es-weitergeht)

## Bevor es losgeht

Du brauchst OIDA auf deinem Rechner: Wie du es installierst, steht in der
[README](../README.md#installieren). Zum Schreiben nimmst du am besten VS Code mit der
[Erweiterung für OIDA](../README.md#in-vs-code-programmieren): Sie färbt den Text ein, zeigt
Fehler gleich beim Tippen und startet das Programm mit Strg+F5 (mit F5 im Debugger). Ein gewöhnlicher Texteditor geht auch.

Ein Programm ist eine Textdatei mit der Endung `.oida`. So machst du daraus ein Programm, das
läuft, und startest es (in einer Eingabeaufforderung, PowerShell oder einem Terminal):

```
oida servas.oida
servas
```

Unter Linux heißt die zweite Zeile `./servas`. Oder beides auf einmal: `oida servas.oida --renn`.

## 1. Das erste Programm

```
# Lektion 1: Das erste Programm.
# Alles hinter einer Raute ist ein Kommentar: Der Compiler überliest es.

SCHREIB("Servas, Welt!") OIDA
SCHREIB("I lern grod OIDA.") OIDA

# SCHREIB nimmt auch mehrere Werte; dazwischen kommt ein Leerzeichen.
SCHREIB("1 + 2 =", 1 + 2) OIDA
```

Das Programm gibt aus:

```
Servas, Welt!
I lern grod OIDA.
1 + 2 = 3
```

Was du daran schon siehst:

- **Jede Anweisung hört mit `OIDA` auf.** So weiß der Compiler, wo eine aufhört und die nächste
  anfängt.
- `SCHREIB(...)` gibt aus, was in der Klammer steht, und macht danach eine neue Zeile.
- Ein **Text** steht zwischen Anführungszeichen: `"Servas, Welt!"`. Ohne Anführungszeichen wird
  gerechnet: `1 + 2` gibt `3`.
- Alles hinter `#` ist ein **Kommentar**, für Menschen, die das Programm lesen.
- Die Wörter der Sprache (`SCHREIB`, `OIDA` ...) schreibt man groß. Der Compiler versteht sie auch
  klein, aber groß sieht man sofort, was zur Sprache gehört und was deins ist.

Wenn du dich vertippst, sagt dir der Compiler, wo und was nicht passt, zum Beispiel bei einem
vergessenen `OIDA`. Lies die Meldung ganz: Sie zeigt die Zeile und mit `^` die Stelle.

**Probier's selbst**

- Gib deinen Namen und deine Klasse in zwei Zeilen aus.
- Lass rechnen, wie viele Minuten ein Tag hat (`24 * 60`).

## 2. Variablen und Rechnen

Eine **Variable** ist ein Name für einen Wert. Mit `SOG AU` ("sag an") legst du sie an.

```
# Lektion 2: Variablen, Typen und Rechnen.

SOG AU nam = "Mitzi" OIDA          # ein Text (KETTN)
SOG AU oita = 16 OIDA              # eine ganze Zahl (ZOI)
SOG AU größe = 1.68 OIDA           # eine Kommazahl (KOMMAZOI), mit Punkt geschrieben
SOG AU schüla = WOAHR OIDA         # ein Wahrheitswert (JONA): WOAHR oder FOISCH

SCHREIB(nam, "is", oita, "Joa oid.") OIDA

# Eine Variable kann sich ändern, ihr Typ nicht.
oita = oita + 1 OIDA
oita += 1 OIDA
SCHREIB("In zwa Joa is", nam, oita) OIDA

# Ganze Zahlen teilen ganz; mit einer Kommazahl wird genau gerechnet.
SCHREIB(7 / 2, 7 % 2, 7 / 2.0) OIDA

# Texte hängt man mit + zusammen. Eine Zahl wird mit KETTN(...) zum Text.
SOG AU satz = nam + " is " + KETTN(größe) + " m groß." OIDA
SCHREIB(satz) OIDA

# Noch bequemer: ein Text mit $ davor, die Werte stehen in { }.
SCHREIB($"{nam} is {oita}, Schüla: {schüla}") OIDA
```

```
Mitzi is 16 Joa oid.
In zwa Joa is Mitzi 18
3 1 3.5
Mitzi is 1.68 m groß.
Mitzi is 18, Schüla: WOAHR
```

- Jede Variable hat einen **Typ**, und den behält sie: `ZOI` (ganze Zahl), `KOMMAZOI`
  (Kommazahl, mit Punkt geschrieben), `KETTN` (Text) und `JONA` (`WOAHR` oder `FOISCH`).
  Hinschreiben musst du ihn nicht, der Compiler sieht ihn am Wert. `oita = "siebzehn" OIDA` wäre
  ein Fehler, weil `oita` eine Zahl ist.
- `oita += 1` ist kurz für `oita = oita + 1`. Genauso gibt es `-=`, `*=` und `/=`.
- Rechnen: `+ - * /` und `%` für den Rest beim Teilen. Zwei ganze Zahlen teilen ganz: `7 / 2`
  ist `3`. Ist eine Kommazahl dabei, wird genau gerechnet: `7 / 2.0` ist `3.5`.
- Texte hängt man mit `+` zusammen. Eine Zahl wird mit `KETTN(...)` zum Text.
- Ein Text mit `$` davor setzt Werte ein, die in `{ }` stehen. Das ist meistens am
  übersichtlichsten.

**Namen.** Ein Name besteht aus Buchstaben (auch ä, ö, ü, ß), Ziffern und `_` und fängt mit einem
Buchstaben an. Ein Wort der Sprache kann kein Name sein, auch klein geschrieben nicht: `klasse`,
`zoi`, `von` oder `suach` gehen nicht, weil es `KLASSE`, `ZOI`, `VON` und `SUACH` gibt. Der
Compiler sagt es dir, wenn du so einen erwischst.

**Probier's selbst**

- Rechne aus, wie viele Tage du ungefähr schon lebst (`oita * 365`).
- Rechne einen Preis mit 20 % Mehrwertsteuer aus und gib ihn mit `$"..."` schön aus.

## 3. Entscheidungen

Mit `WENN ... DAUN` macht ein Programm etwas nur dann, wenn eine Bedingung stimmt.

```
# Lektion 3: Entscheidungen mit WENN und JE NOCHDEM.

SOG AU punkte = 83 OIDA

WENN punkte >= 50 DAUN
    SCHREIB("Bestanden!") OIDA
SUNST
    SCHREIB("Leida ned bestanden.") OIDA
PASST SCHO

# Mehrere Fälle hintereinander: Es gilt der erste, der passt.
WENN punkte >= 90 DAUN
    SCHREIB("Note 1") OIDA
SUNST WENN punkte >= 80 DAUN
    SCHREIB("Note 2") OIDA
SUNST WENN punkte >= 65 DAUN
    SCHREIB("Note 3") OIDA
SUNST
    SCHREIB("Note 4 oda 5") OIDA
PASST SCHO

# Bedingungen verknüpfen: UND, ODA, NED.
SOG AU regnt = FOISCH OIDA
SOG AU zeit = WOAHR OIDA
WENN zeit UND NED regnt DAUN
    SCHREIB("Mia gehn ausse.") OIDA
PASST SCHO

# Hängt alles an einem Wert, ist JE NOCHDEM übersichtlicher.
SOG AU tog = 6 OIDA
JE NOCHDEM tog
    BEI 1 BIS 5 DAUN
        SCHREIB("Schule") OIDA
    BEI 6, 7 DAUN
        SCHREIB("Wochenend!") OIDA
    SUNST
        SCHREIB("Den Tog gibt's ned.") OIDA
PASST SCHO
```

```
Bestanden!
Note 2
Mia gehn ausse.
Wochenend!
```

- Ein Block geht von `WENN` bis `PASST SCHO`. Was darin steht, rückt man ein (vier Leerzeichen):
  Der Compiler braucht das nicht, aber du siehst so, was zusammengehört. `oida format datei.oida`
  rückt alles von selbst richtig ein.
- `SUNST` ist der Teil für "sonst", `SUNST WENN` prüft die nächste Bedingung. Es gilt nur der erste
  Fall, der passt.
- Vergleichen: `==` (gleich), `!=` (ungleich), `<`, `<=`, `>`, `>=`. Verknüpfen: `UND`, `ODA`,
  `NED` (nicht).
- `JE NOCHDEM` ist praktisch, wenn alles an einem Wert hängt. Hinter `BEI` stehen ein Wert,
  mehrere mit Beistrich oder ein Bereich mit `BIS`.

**Probier's selbst**

- Ist ein Jahr ein Schaltjahr? Es muss durch 4 teilbar sein, aber nicht durch 100, außer es ist
  auch durch 400 teilbar. Prüf 1900, 2000, 2024 und 2026.
  ([Lösung](loesungen/03_schaltjoa.oida))
- Gib zu einer Uhrzeit (eine Zahl von 0 bis 23) "Guadn Morgn", "Moizeit" oder "Guade Nocht" aus.

## 4. Schleifen

Eine Schleife wiederholt etwas. `FIA` zählt, `SOLONG` wiederholt, solange etwas stimmt.

```
# Lektion 4: Schleifen.

# FIA zählt von einer Zahl bis zu einer anderen (beide gehören dazu).
FIA i VON 1 BIS 5 TUA
    SCHREIB(i, "mal 7 is", i * 7) OIDA
PASST SCHO

# SOLONG wiederholt, solange die Bedingung gilt.
SOG AU geld = 100 OIDA
SOG AU wochn = 0 OIDA
SOLONG geld > 0 TUA
    geld -= 30 OIDA
    wochn += 1 OIDA
PASST SCHO
SCHREIB($"Noch {wochn} Wochn is des Göd weg.") OIDA

# HAU OB verlässt die Schleife, WEIDA springt zum nächsten Durchlauf.
FIA n VON 1 BIS 20 TUA
    WENN n % 2 == 0 DAUN
        WEIDA OIDA                  # gerade Zahlen auslassen
    PASST SCHO
    WENN n > 9 DAUN
        HAU OB OIDA                 # ab 10 ist Schluss
    PASST SCHO
    SCHREIB(n) OIDA
PASST SCHO

# Eine Schleife in einer Schleife: ein kleines Dreieck aus Sternen.
FIA zeile VON 1 BIS 4 TUA
    SOG AU sterne = "" OIDA
    FIA s VON 1 BIS zeile TUA
        sterne += "*" OIDA
    PASST SCHO
    SCHREIB(sterne) OIDA
PASST SCHO
```

```
1 mal 7 is 7
2 mal 7 is 14
3 mal 7 is 21
4 mal 7 is 28
5 mal 7 is 35
Noch 4 Wochn is des Göd weg.
1
3
5
7
9
*
**
***
****
```

- `FIA i VON 1 BIS 5` zählt 1, 2, 3, 4, 5: Beide Enden gehören dazu. Rückwärts oder in Schritten
  geht mit `SCHRITT`: `FIA i VON 10 BIS 0 SCHRITT -2`.
- Bei `SOLONG` musst du selbst dafür sorgen, dass die Bedingung irgendwann nicht mehr stimmt.
  Sonst läuft das Programm ewig (aufhören mit Strg+C).
- `WEIDA` springt zum nächsten Durchlauf, `HAU OB` verlässt die Schleife ganz.
- Eine Variable gilt nur in dem Block, in dem sie angelegt wurde: `sterne` gibt es nur innerhalb
  der äußeren Schleife und jedes Mal neu.

**Probier's selbst**

- FizzBuzz: Zähl von 1 bis 15. Ist die Zahl durch 3 teilbar, gib "Fizz" aus, durch 5 "Buzz",
  durch beides "FizzBuzz", sonst die Zahl. ([Lösung](loesungen/04_fizzbuzz.oida))
- Das ganze kleine Einmaleins: zwei Schleifen ineinander.

## 5. Funktionen

Eine **Funktion** ist ein Stück Programm mit einem Namen. Du schreibst es einmal und benutzt es,
so oft du willst.

```
# Lektion 5: Funktionen.

# Eine Funktion bekommt Werte (Parameter: erst der Name, dann der Typ) und gibt einen zurück.
FUNKTIAUN fläche(breite KOMMAZOI, höhe KOMMAZOI) GIBT ZRUCK KOMMAZOI
    GIB ZRUCK breite * höhe OIDA
PASST SCHO

# Ohne GIBT ZRUCK gibt sie nichts zurück, sondern tut nur etwas.
FUNKTIAUN gruaß(wen KETTN, wia_oft ZOI = 1)
    FIA i VON 1 BIS wia_oft TUA
        SCHREIB("Griaß di, " + wen + "!") OIDA
    PASST SCHO
PASST SCHO

# Eine Funktion darf sich selbst aufrufen: n! = n * (n-1)!
FUNKTIAUN fakultät(n ZOI) GIBT ZRUCK ZOI
    WENN n <= 1 DAUN
        GIB ZRUCK 1 OIDA
    PASST SCHO
    GIB ZRUCK n * fakultät(n - 1) OIDA
PASST SCHO

FUNKTIAUN is_primzoi(n ZOI) GIBT ZRUCK JONA
    WENN n < 2 DAUN
        GIB ZRUCK FOISCH OIDA
    PASST SCHO
    SOG AU teiler = 2 OIDA
    SOLONG teiler * teiler <= n TUA
        WENN n % teiler == 0 DAUN
            GIB ZRUCK FOISCH OIDA
        PASST SCHO
        teiler += 1 OIDA
    PASST SCHO
    GIB ZRUCK WOAHR OIDA
PASST SCHO

SCHREIB("Zimmer:", fläche(4, 3.5), "m²") OIDA
gruaß("Sepp") OIDA
gruaß("Resi", 2) OIDA
SCHREIB("5! =", fakultät(5)) OIDA

SOG AU primzoin = "" OIDA
FIA n VON 1 BIS 30 TUA
    WENN is_primzoi(n) DAUN
        primzoin += KETTN(n) + " " OIDA
    PASST SCHO
PASST SCHO
SCHREIB("Primzoin bis 30:", STUTZ(primzoin)) OIDA
```

```
Zimmer: 14.0 m²
Griaß di, Sepp!
Griaß di, Resi!
Griaß di, Resi!
5! = 120
Primzoin bis 30: 2 3 5 7 11 13 17 19 23 29
```

- Hinter dem Namen stehen die **Parameter**: erst der Name, dann der Typ. Hier musst du den Typ
  hinschreiben, denn der Compiler weiß noch nicht, womit die Funktion aufgerufen wird.
- `GIBT ZRUCK KOMMAZOI` sagt, was herauskommt, und `GIB ZRUCK` gibt es zurück. Eine Funktion ohne
  `GIBT ZRUCK` tut nur etwas, wie `gruaß`.
- `wia_oft ZOI = 1` ist eine **Vorgabe**: Wer nichts angibt, bekommt 1.
- Eine Funktion darf sich **selbst aufrufen**, wie `fakultät`. Wichtig ist ein Fall, in dem sie
  es nicht mehr tut (hier `n <= 1`), sonst hört sie nie auf.
- Eine Funktion sieht nur ihre Parameter, nicht die Variablen des Hauptprogramms. Was sie braucht,
  gibst du ihr mit.

**Probier's selbst**

- Schreib `ggt(a, b)`: den größten gemeinsamen Teiler, nach Euklid: `ggt(a, b)` ist
  `ggt(b, a % b)`, und wenn `b` 0 ist, ist es `a`. Kürze damit einen Bruch.
  ([Lösung](loesungen/05_ggt.oida))
- Schreib eine Funktion, die aus Celsius Fahrenheit macht (`c * 9 / 5 + 32`).

## 6. Listen und Verzeichnisse

Eine **Liste** hält viele Werte derselben Art, der Reihe nach.

```
# Lektion 6: Listen und Verzeichnisse.

SOG AU noten = [2, 1, 3, 1, 4] OIDA        # eine LISTN VON ZOI
HAU EINE(noten, 2) OIDA                    # hinten anhängen
SCHREIB(noten, "san", LÄNGN(noten), "Notn") OIDA
SCHREIB("De erste:", noten[0], "de letzte:", noten[LÄNGN(noten) - 1]) OIDA

# Alle der Reihe nach durchgehen.
SOG AU summe = 0 OIDA
FIA JEDE n IN noten TUA
    summe += n OIDA
PASST SCHO
SCHREIB("Schnitt:", AUF STÖN(KOMMAZOI(summe) / LÄNGN(noten), 2)) OIDA

# Eine leere Liste braucht ihren Typ dazu.
SOG AU guade LISTN VON ZOI = [] OIDA
FIA JEDE n IN noten TUA
    WENN n <= 2 DAUN
        HAU EINE(guade, n) OIDA
    PASST SCHO
PASST SCHO
SCHREIB("Nur de guadn:", guade) OIDA

# Ein Verzeichnis ordnet einem Schlüssel einen Wert zu: hier jedem Wort, wie oft es vorkommt.
SOG AU wia_oft = VAZEICHNIS VON KETTN UND ZOI() OIDA
FIA JEDE wort IN ["oida", "geh", "oida", "heast", "oida", "geh"] TUA
    wia_oft[wort] = (wia_oft[wort] ODA HOID 0) + 1 OIDA
PASST SCHO
SCHREIB("oida kummt", wia_oft["oida"] ODA HOID 0, "Moi vor") OIDA
SCHREIB("schau kummt", wia_oft["schau"] ODA HOID 0, "Moi vor") OIDA
```

```
[2, 1, 3, 1, 4, 2] san 6 Notn
De erste: 2 de letzte: 2
Schnitt: 2.17
Nur de guadn: [2, 1, 1, 2]
oida kummt 3 Moi vor
schau kummt 0 Moi vor
```

- Gezählt wird **ab 0**: `noten[0]` ist die erste, `noten[LÄNGN(noten) - 1]` die letzte. Eine
  Stelle, die es nicht gibt, beendet das Programm mit einer Meldung.
- `HAU EINE(liste, wert)` hängt hinten an, `HAU AUSSE(liste, stelle)` nimmt heraus.
- `FIA JEDE n IN noten` geht alle der Reihe nach durch.
- Eine leere Liste braucht ihren Typ: `LISTN VON ZOI`.
- Ein **Verzeichnis** (`VAZEICHNIS VON KETTN UND ZOI`) ordnet jedem Schlüssel einen Wert zu.
  Weil ein Schlüssel fehlen kann, gibt `wia_oft[wort]` nicht einfach eine Zahl: `ODA HOID 0` sagt,
  was gilt, wenn es ihn noch nicht gibt.
- `AUF STÖN(zahl, 2)` macht aus einer Kommazahl einen Text mit zwei Kommastellen.

**Probier's selbst**

- Such in einer Liste von Temperaturen selbst die größte und die kleinste, und an welchen Stellen
  es Frost hatte. ([Lösung](loesungen/06_groesste.oida))
- Dreh eine Liste um, in eine neue Liste.

## 7. Strukturen

Eine **Struktur** fasst mehrere Werte, die zusammengehören, unter einem Namen zusammen.

```
# Lektion 7: Strukturen: mehrere Werte unter einem Namen.

STRUKTUR Schüla
    nam KETTN
    klass KETTN
    punkte ZOI
PASST SCHO

SOG AU olle LISTN VON Schüla = [
    Schüla("Mitzi", "4AHIT", 87),
    Schüla("Sepp", "4AHIT", 64),
    Schüla("Resi", "4BHIT", 93)
] OIDA

# Auf die Felder greift man mit einem Punkt zu.
SOG AU erste = olle[0] OIDA
SCHREIB(erste.nam, "hot", erste.punkte, "Punkte") OIDA

# Wer hat am meisten?
SOG AU beste = olle[0] OIDA
FIA JEDE s IN olle TUA
    WENN s.punkte > beste.punkte DAUN
        beste = s OIDA
    PASST SCHO
PASST SCHO
SCHREIB("Am bestn:", beste.nam) OIDA

# Eine Struktur ist ein Wert: Zuweisen macht eine Kopie.
SOG AU kopie = erste OIDA
kopie.punkte = 0 OIDA
SCHREIB(erste.punkte, kopie.punkte) OIDA

# In der Liste ändert man ein Element über seine Stelle.
olle[1].punkte += 10 OIDA
SCHREIB(olle[1]) OIDA
```

```
Mitzi hot 87 Punkte
Am bestn: Resi
87 0
Schüla("Sepp", "4AHIT", 74)
```

- `STRUKTUR Schüla` steht ganz außen und sagt, welche Felder es gibt. `Schüla("Mitzi", ...)` baut
  eine, mit den Feldern der Reihe nach.
- Mit einem Punkt kommst du an die Felder: `erste.nam`.
- Eine Struktur ist ein **Wert**: `SOG AU kopie = erste` macht eine Kopie, und was du an der Kopie
  änderst, ändert das Original nicht.
- Eine Liste kann in mehreren Zeilen stehen, wenn das übersichtlicher ist.

**Probier's selbst**

- Rechne den Punkteschnitt jeder Klasse aus. Tipp: zwei Verzeichnisse, eines für die Summe und
  eines für die Anzahl. ([Lösung](loesungen/07_klassnschnitt.oida))

## 8. Eingaben und Fehler

Bis jetzt haben die Programme nur ausgegeben. Mit `LIES` fragen sie auch.

```
# Lektion 8: Eingaben und Fehler.

SOG AU nam = LIES("Wia haaßt du? ") OIDA
SCHREIB("Servas, " + nam + "!") OIDA

# ZOI AUS macht aus einem Text eine Zahl. Steht keine drin, ist das ein Fehler,
# kein Absturz. ODA HOID gibt dann einen Ersatz.
SOG AU oita = ZOI AUS(LIES("Wia oid bist? ")) ODA HOID -1 OIDA
WENN oita < 0 DAUN
    SCHREIB("Des woa ka Zoi.") OIDA
SUNST
    SCHREIB("In zehn Joa bist", oita + 10) OIDA
PASST SCHO

# Eine eigene Funktion, die schiefgehen kann, sagt das mit ODA FEHLA.
FUNKTIAUN teil(a ZOI, b ZOI) GIBT ZRUCK ZOI ODA FEHLA
    WENN b == 0 DAUN
        GIB ZRUCK FEHLA("Durch nix kaun ma ned teiln.") OIDA
    PASST SCHO
    GIB ZRUCK a / b OIDA
PASST SCHO

# Mit PROBIER kümmert man sich darum: der eine Block, wenn es geklappt hat, der andere, wenn nicht.
FIA JEDE b IN [4, 0] TUA
    PROBIER ergebnis = teil(20, b)
        SCHREIB("20 durch", b, "is", ergebnis) OIDA
    WONNS SCHIEFGEHT f
        SCHREIB("Na:", f.meldung) OIDA
    PASST SCHO
PASST SCHO
```

Wenn jemand `Mitzi` und dann `sechzehn` eintippt, steht da:

```
Wia haaßt du? Servas, Mitzi!
Wia oid bist? Des woa ka Zoi.
20 durch 4 is 5
Na: Durch nix kaun ma ned teiln.
```

(Was eingetippt wurde, siehst du hier nicht, weil der Test es aus einer Datei nimmt.)

- `LIES("...")` zeigt die Frage und wartet auf eine Zeile. Heraus kommt immer ein Text.
- Aus einem Text macht `ZOI AUS(...)` eine Zahl. Steht keine drin, ist das kein Absturz, sondern
  ein **Fehler**, um den du dich kümmern musst. Am einfachsten mit `ODA HOID`: Dann gilt der Wert
  dahinter.
- Eine eigene Funktion, die schiefgehen kann, sagt das im Rückgabetyp: `ZOI ODA FEHLA`. Sie gibt
  dann entweder die Zahl zurück oder `FEHLA("...")` mit einer Meldung.
- Wer so eine Funktion aufruft, muss den Fehler behandeln: mit `ODA HOID`, oder mit `PROBIER`:
  Der erste Block läuft, wenn es geklappt hat, der Block nach `WONNS SCHIEFGEHT`, wenn nicht.
  Einfach übersehen lässt einen der Compiler den Fehler nicht.

**Probier's selbst**

- Frag nach zwei Zahlen und gib ihre Summe aus. Was passiert, wenn jemand keine Zahl eintippt?
- Frag so lange nach einem Passwort, bis das richtige kommt.

## 9. Werte, die fehlen können

Manchmal gibt es einen Wert, manchmal nicht: Nicht jeder hat eine Telefonnummer, und eine Suche
findet nicht immer etwas. Dafür gibt es `VIELLEICHT` und `NIX`.

```
# Lektion 9: Werte, die fehlen können: VIELLEICHT und NIX.

STRUKTUR Kontakt
    nam KETTN
    telefon VIELLEICHT KETTN       # ned jeder hot oane
PASST SCHO

SOG AU leit = [Kontakt("Mitzi", "0664 1234567"), Kontakt("Sepp", NIX)] OIDA

FIA JEDE k IN leit TUA
    # Bevor man den Wert benutzt, muss man nachschauen. Sonst lässt es der Compiler nicht zu.
    WENN k.telefon != NIX DAUN
        SCHREIB(k.nam, "hot de Numma", k.telefon) OIDA
    SUNST
        SCHREIB(k.nam, "hot ka Telefon.") OIDA
    PASST SCHO
PASST SCHO

# Eine Funktion, die nicht immer etwas findet, gibt VIELLEICHT zurück.
FUNKTIAUN find(leit LISTN VON Kontakt, nam KETTN) GIBT ZRUCK VIELLEICHT Kontakt
    FIA JEDE k IN leit TUA
        WENN k.nam == nam DAUN
            GIB ZRUCK k OIDA
        PASST SCHO
    PASST SCHO
    GIB ZRUCK NIX OIDA
PASST SCHO

SOG AU gfundn = find(leit, "Resi") OIDA
WENN gfundn == NIX DAUN
    SCHREIB("De Resi kenn i ned.") OIDA
PASST SCHO

# Oder kurz mit einem Ersatz:
SOG AU numma = find(leit, "Sepp") OIDA
WENN numma != NIX DAUN
    SCHREIB("Sepp:", numma.telefon ODA HOID "(nix)") OIDA
PASST SCHO
```

```
Mitzi hot de Numma 0664 1234567
Sepp hot ka Telefon.
De Resi kenn i ned.
Sepp: (nix)
```

- `VIELLEICHT KETTN` heißt: ein Text oder `NIX`.
- Bevor du so einen Wert benutzt, musst du nachschauen (`!= NIX`). Danach weiß der Compiler, dass
  es ihn gibt. Vergisst du es, ist das ein Fehler beim Übersetzen, nicht erst ein Absturz, wenn
  das Programm schon läuft.
- `ODA HOID` geht auch hier: der Wert, oder der Ersatz, wenn er fehlt.

**Probier's selbst**

- Schreib `erste_gerade(liste)`: die erste gerade Zahl der Liste, oder `NIX`, wenn keine drin ist.

## 10. Klassen

Eine **Klasse** hat Felder wie eine Struktur und dazu **Methoden**: Funktionen, die zu ihr
gehören und mit ihren Feldern arbeiten.

```
# Lektion 10: Klassen: Daten und was man damit tun kann.

KLASSE Konto
    besitza KETTN
    stand ZOI = 0                  # mit Wert: muss man beim Anlegen nicht angeben

    FUNKTIAUN einzahln(betrag ZOI)
        SÖWA.stand += betrag OIDA
    PASST SCHO

    # Abheben kann schiefgehen.
    FUNKTIAUN abhebn(betrag ZOI) GIBT ZRUCK NIX ODA FEHLA
        WENN betrag > SÖWA.stand DAUN
            GIB ZRUCK FEHLA($"Nur {SÖWA.stand} Euro do, ned {betrag}.") OIDA
        PASST SCHO
        SÖWA.stand -= betrag OIDA
    PASST SCHO

    FUNKTIAUN beschreibung() GIBT ZRUCK KETTN
        GIB ZRUCK $"{SÖWA.besitza}: {SÖWA.stand} Euro" OIDA
    PASST SCHO
PASST SCHO

# Ein Sparkonto ist ein Konto mit Zinsen: Es erbt alles und gibt etwas dazu.
KLASSE Sparkonto ERBT VON Konto
    zinsn ZOI                      # in Prozent

    FUNKTIAUN joa_vuabei()
        SÖWA.einzahln(SÖWA.stand * SÖWA.zinsn / 100) OIDA
    PASST SCHO

    FUNKTIAUN beschreibung() GIBT ZRUCK KETTN
        GIB ZRUCK DE OIDN.beschreibung() + $" ({SÖWA.zinsn} % Zinsn)" OIDA
    PASST SCHO
PASST SCHO

SOG AU mitzi = Konto("Mitzi") OIDA
mitzi.einzahln(50) OIDA
PROBIER mitzi.abhebn(80)
WONNS SCHIEFGEHT f
    SCHREIB("Abhebn geht ned:", f.meldung) OIDA
PASST SCHO

SOG AU sepp = Sparkonto("Sepp", 3) OIDA     # stand hat einen Wert: nur besitza und zinsn
sepp.einzahln(1000) OIDA
sepp.joa_vuabei() OIDA

# Ein Objekt ist ein Verweis: Beide Namen meinen dasselbe Konto.
SOG AU gleiche = mitzi OIDA
gleiche.einzahln(5) OIDA

FIA JEDE k IN [mitzi, sepp] TUA
    SCHREIB(k.beschreibung()) OIDA
PASST SCHO
```

```
Abhebn geht ned: Nur 50 Euro do, ned 80.
Mitzi: 55 Euro
Sepp: 1030 Euro (3 % Zinsn)
```

- In einer Methode ist `SÖWA` ("selber") das Objekt, an dem sie aufgerufen wurde:
  `mitzi.einzahln(50)` ändert `mitzi.stand`.
- Felder mit einem Wert (`stand ZOI = 0`) gibt man beim Anlegen nicht an: `Konto("Mitzi")`.
- `ERBT VON` macht eine Klasse, die alles von einer anderen hat und etwas dazugibt. Eine Methode
  mit demselben Namen ersetzt die geerbte; `DE OIDN.beschreibung()` ruft die alte Fassung.
- Ein Objekt ist ein **Verweis**, anders als eine Struktur: `gleiche` und `mitzi` sind dasselbe
  Konto, darum hat Mitzi am Ende 55 Euro.
- In einer `FIA JEDE`-Schleife über `[mitzi, sepp]` ruft `k.beschreibung()` bei jedem die
  passende Fassung.

**Probier's selbst**

- Bau eine Klasse `Stapel`: `leg_drauf(wos)`, `nimm_owa()` (gibt `VIELLEICHT KETTN`, weil der
  Stapel leer sein kann) und `is_laar()`. ([Lösung](loesungen/10_stapel.oida))

## 11. Dateien und die Bibliothek

OIDA bringt eine **Bibliothek** mit: fertige Funktionen für Dateien, Zeit, Netz, Fenster und mehr.
Mit `BRAUCH` holst du einen Teil davon dazu.

```
# Lektion 11: Dateien und die Bibliothek.
# BRAUCH holt einen Teil der Bibliothek dazu, hier alles für Dateien.

BRAUCH dateien OIDA

# Schreiben kann schiefgehen (kein Platz, kein Zugriff): darum PROBIER.
PROBIER schreib_datei("eikauf.txt", "Milch\nBrot\n")
WONNS SCHIEFGEHT f
    SCHREIB("Schreibn geht ned:", f.meldung) OIDA
PASST SCHO

PROBIER häng_au("eikauf.txt", "Kaffee\n")
WONNS SCHIEFGEHT f
    SCHREIB("Anhängen geht ned:", f.meldung) OIDA
PASST SCHO

# Zeile für Zeile wieder einlesen.
PROBIER zeilen = lies_zeilen("eikauf.txt")
    SCHREIB("Am Zettl stehn", LÄNGN(zeilen), "Sochn:") OIDA
    FIA JEDE z IN zeilen TUA
        SCHREIB("-", z) OIDA
    PASST SCHO
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA
PASST SCHO

# Eine Datei, die es nicht gibt: ein Fehler, kein Absturz.
SCHREIB(lies_datei("gibts_ned.txt") ODA HOID "(de Datei gibt's ned)") OIDA

PROBIER lösch_datei("eikauf.txt")
WONNS SCHIEFGEHT f
    SCHREIB(f.meldung) OIDA
PASST SCHO
```

```
Am Zettl stehn 3 Sochn:
- Milch
- Brot
- Kaffee
(de Datei gibt's ned)
```

- Mit Dateien kann immer etwas schiefgehen (die Datei gibt es nicht, kein Platz). Darum geben
  diese Funktionen `... ODA FEHLA` zurück, und du nimmst `PROBIER` oder `ODA HOID`.
- Ein Dateiname ohne Ordner meint den Ordner, in dem das Programm gestartet wurde.
- Was es in der Bibliothek alles gibt, steht in der [README](../README.md#die-bibliothek).

**Probier's selbst**

- Ein Tagebuch: Frag nach einem Satz und häng ihn mit `häng_au` an `tagebuach.txt` an. Gib danach
  alles aus, was schon drinsteht.

## 12. Ein ganzes Spiel: Zahlenraten

Jetzt kommt alles zusammen: Der Computer denkt sich eine Zahl, du rätst.

```
# Lektion 12: Ein ganzes kleines Spiel: Zahlenraten.
# Der Computer denkt sich eine Zahl von 1 bis 100, du rätst, er sagt "mehr" oder "weniger".

FUNKTIAUN frog_zoi(frog KETTN) GIBT ZRUCK VIELLEICHT ZOI
    SOG AU eingabe = LIES(frog) OIDA
    WENN eingabe == "" DAUN
        GIB ZRUCK NIX OIDA                       # die Eingabe ist zu Ende: aufhören
    PASST SCHO
    SOG AU wert = ZOI AUS(STUTZ(eingabe)) ODA HOID -1 OIDA
    WENN wert < 1 ODA wert > 100 DAUN
        SCHREIB("Bitte a Zoi von 1 bis 100.") OIDA
        GIB ZRUCK frog_zoi(frog) OIDA             # nochamoi frogn
    PASST SCHO
    GIB ZRUCK wert OIDA
PASST SCHO

SOG AU gsuacht = ZUFOI(1, 100) OIDA
SOG AU versuche = 0 OIDA
SCHREIB("I denk ma a Zoi von 1 bis 100. Rot amoi!") OIDA

SOLONG WOAHR TUA
    SOG AU tipp = frog_zoi("Dei Tipp: ") OIDA
    WENN tipp == NIX DAUN
        SCHREIB("Schod, de Zoi woa", gsuacht) OIDA
        HAU OB OIDA
    PASST SCHO
    versuche += 1 OIDA
    WENN tipp < gsuacht DAUN
        SCHREIB("Mehr!") OIDA
    SUNST WENN tipp > gsuacht DAUN
        SCHREIB("Weniga!") OIDA
    SUNST
        SCHREIB($"Richtig! Du host {versuche} Versuche braucht.") OIDA
        HAU OB OIDA
    PASST SCHO
PASST SCHO
```

Ein Spiel (die Zahl war 36):

```
I denk ma a Zoi von 1 bis 100. Rot amoi!
Dei Tipp: Weniga!
Dei Tipp: Mehr!
Dei Tipp: Bitte a Zoi von 1 bis 100.
Dei Tipp: Weniga!
Dei Tipp: Mehr!
Dei Tipp: Richtig! Du host 5 Versuche braucht.
```

- `ZUFOI(1, 100)` gibt eine zufällige ganze Zahl von 1 bis 100.
- `frog_zoi` fragt, bis eine passende Zahl kommt: Bei einer falschen ruft sie sich selbst noch
  einmal auf. Ist die Eingabe zu Ende (`""`), gibt sie `NIX` zurück, und das Spiel hört auf.
- `SOLONG WOAHR` läuft "für immer"; aus der Schleife kommt man nur mit `HAU OB`.

**Probier's selbst**

- Begrenz die Versuche auf 7.
- Dreh es um: Du denkst dir eine Zahl, und der Computer rät. Er nimmt immer die Mitte von dem, was
  noch möglich ist. ([Lösung](loesungen/12_umgekehrt.oida))

## Wie es weitergeht

Du kennst jetzt alles, was man für die meisten Programme braucht. Was es sonst noch gibt, steht
in der [README](../README.md#typen). Ein paar Ideen, was du als Nächstes bauen kannst:

- **Ein Spiel mit Fenster:** [Fenster, Tasten und Maus](../README.md#ein-fenster-zeichnen-tasten-und-maus),
  zum Beispiel ein Pong. Wie weit das geht, zeigt [RogueWave](../README.md#ein-ganzes-spiel-roguewave).
- **Etwas für den Browser:** ein [HTTP-Server](../README.md#ein-http-server-brauch-wirt) mit einer
  [Datenbank](../README.md#eine-datenbank-sqlite) dahinter, wie die
  [Tafel](../README.md#ein-zweites-programm-die-tafel).
- **Ein Werkzeug für die Kommandozeile**, das Dateien liest und auswertet: siehe
  [Das Programm und seine Umgebung](../README.md#das-programm-und-seine-umgebung).
- **Tests für dein Programm:** mit [`TESTFOI`](../README.md#tests-prüfen-ob-das-programm-tut-was-es-soll)
  prüft OIDA, ob deine Funktionen das Richtige tun.

Die Beispiele im Ordner [`beispiele`](../beispiele) sind alle zum Abschauen da.
