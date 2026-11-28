//! `oida test`: die Tests eines Programms laufen lassen.
//!
//! ```text
//! oida test rechnen.oida        die Tests aus dieser Datei
//! oida test a.oida b.oida       ... aus mehreren
//! oida test                     alle Dateien im Ordner (und darunter), in denen ein TESTFOI steht
//! ```
//!
//! Jede Datei wird für sich übersetzt, aber so, dass statt ihres Hauptprogramms ihre Tests
//! laufen (siehe `irgen::erzeugen_tests`). Was dabei herauskommt, schreibt das Testprogramm
//! selbst hin; hier wird nur zusammengezählt. Bricht ein Test das Programm ab, wird es beim
//! nächsten Test noch einmal gestartet: So laufen die übrigen trotzdem
//! (siehe `laufzeit/src/testlauf.rs`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::lexer::{self, TokenArt};
use crate::woerterbuch::{Schluessel, Woerterbuch};
use crate::{irgen, treiber};

/// Was bei den Tests einer Datei herausgekommen ist.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Ergebnis {
    gepasst: usize,
    gesamt: usize,
}

/// Liest, was hinter `oida test` steht, und lässt die Tests laufen. Gibt zurück, ob alles
/// gepasst hat (und sich alles übersetzen ließ).
pub fn test(argumente: &[String]) -> Result<bool, String> {
    let mut dateien: Vec<PathBuf> = Vec::new();
    let mut woerterbuch: Option<PathBuf> = None;
    let mut i = 0;
    while i < argumente.len() {
        match argumente[i].as_str() {
            "--woerterbuch" => {
                i += 1;
                woerterbuch = Some(PathBuf::from(argumente.get(i).ok_or("Noch --woerterbuch fehlt de Datei.")?));
            }
            a if a.starts_with("--") => {
                return Err(format!("De Option {a} kenn i bei 'test' ned. Es gibt: --woerterbuch <datei>."));
            }
            a => dateien.push(PathBuf::from(a)),
        }
        i += 1;
    }
    let wb = treiber::lade_woerterbuch(woerterbuch.as_deref())?;
    let wort = wb.wort(Schluessel::Test);
    if dateien.is_empty() {
        suche(Path::new("."), &wb, &mut dateien)?;
        dateien.sort();
        if dateien.is_empty() {
            println!(
                "Do gibt's kane Tests. A Test schaut so aus:\n\n    {wort} \"ans und ans\"\n        {}(1 + 1 == 2) {}\n    {}",
                wb.wort(Schluessel::Expect),
                wb.wort(Schluessel::Oida),
                wb.wort(Schluessel::End)
            );
            return Ok(true);
        }
    }

    let mut summe = Ergebnis::default();
    let mut alles_uebersetzt = true;
    for datei in &dateien {
        println!("{}:", anzeige(datei));
        match eine_datei(datei, &wb)? {
            Some(ergebnis) => {
                summe.gepasst += ergebnis.gepasst;
                summe.gesamt += ergebnis.gesamt;
            }
            None => alles_uebersetzt = false,
        }
    }
    match (summe.gepasst, summe.gesamt) {
        (_, 0) => println!("Kane Tests gloffn."),
        (1, 1) => println!("Da ane Test passt."),
        (gepasst, gesamt) if gepasst == gesamt => println!("Olle {gesamt} Tests passn."),
        (gepasst, gesamt) => println!("{gepasst} von {gesamt} Tests passn."),
    }
    Ok(alles_uebersetzt && summe.gepasst == summe.gesamt)
}

/// Wie eine Datei in der Ausgabe heißt: mit `/` und ohne `./` davor.
fn anzeige(datei: &Path) -> String {
    let text = datei.display().to_string().replace('\\', "/");
    text.strip_prefix("./").unwrap_or(&text).to_string()
}

/// Sucht unter `ordner` alle `.oida`-Dateien, in denen ein Test steht. Ordner, die nicht zum
/// eigenen Programm gehören, bleiben aus: geholte Pakete, was beim Bauen entsteht, Verstecktes.
fn suche(ordner: &Path, wb: &Woerterbuch, gefunden: &mut Vec<PathBuf>) -> Result<(), String> {
    let lies = |e: std::io::Error| format!("I kaun {} ned lesn: {e}", ordner.display());
    for eintrag in fs::read_dir(ordner).map_err(lies)? {
        let eintrag = eintrag.map_err(lies)?;
        let name = eintrag.file_name().to_string_lossy().into_owned();
        let pfad = eintrag.path();
        let art = eintrag.file_type().map_err(lies)?;
        if art.is_dir() {
            if !name.starts_with('.') && name != crate::pakete::ORDNER && name != "target" && name != "node_modules" {
                suche(&pfad, wb, gefunden)?;
            }
        } else if art.is_file() && pfad.extension().is_some_and(|e| e == "oida") && hat_tests(&pfad, wb) {
            gefunden.push(pfad);
        }
    }
    Ok(())
}

/// Steht in der Datei ein `TESTFOI`? (Lässt sie sich gar nicht lesen, gilt sie als ohne Tests;
/// hat sie einen Fehler, der schon die Wörter betrifft, entscheidet das Wort im Text: Dann
/// zeigt sich der Fehler beim Übersetzen.)
fn hat_tests(datei: &Path, wb: &Woerterbuch) -> bool {
    let Ok(text) = fs::read_to_string(datei) else { return false };
    match lexer::zerlegen(&text, wb) {
        Ok(tokens) => tokens.iter().any(|t| t.art == TokenArt::Schluessel(Schluessel::Test)),
        Err(_) => {
            let gross = text.to_uppercase();
            wb.varianten(Schluessel::Test).iter().any(|wort| gross.contains(&wort.to_uppercase()))
        }
    }
}

/// Übersetzt eine Datei für den Testlauf und lässt ihre Tests laufen. `None` heißt: Sie ließ
/// sich nicht übersetzen (die Fehler stehen dann schon da).
fn eine_datei(datei: &Path, wb: &Woerterbuch) -> Result<Option<Ergebnis>, String> {
    let name = datei.display().to_string();
    let bytes = fs::read(datei).map_err(|e| format!("I kaun {name} ned lesn: {e}"))?;
    let quelltext =
        String::from_utf8(bytes).map_err(|_| format!("{name} is ka UTF-8. Speicher de Datei im Editor ois UTF-8 o."))?;
    let (quellen, ergebnis) = treiber::uebersetze_tests(Some(datei), &quelltext, wb);
    let (ir, anzahl) = match ergebnis {
        Ok(fertig) => fertig,
        Err(fehler) => {
            for f in &fehler {
                let quelle = &quellen[f.pos.datei as usize];
                eprintln!("{}", f.anzeigen(&quelle.name, &quelle.text));
            }
            eprintln!("Na, des wird nix: {} Fehler.", fehler.len());
            return Ok(None);
        }
    };
    if anzahl == 0 {
        println!("  (do steht ka {} drin)", wb.wort(Schluessel::Test));
        return Ok(Some(Ergebnis::default()));
    }

    let zeit = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let arbeit = std::env::temp_dir().join("oida").join(format!("test-{}-{zeit}", std::process::id()));
    fs::create_dir_all(&arbeit).map_err(|e| format!("I kaun {} ned aulegn: {e}", arbeit.display()))?;
    let ergebnis = (|| {
        let programm = arbeit.join("test").with_extension(std::env::consts::EXE_EXTENSION);
        treiber::baue_exe(&irgen::ohne_ueberlaufpruefung(&ir), &programm, true)?;
        laufen_lassen(&programm, &arbeit.join("stand.txt"), anzahl)
    })();
    let _ = fs::remove_dir_all(&arbeit);
    ergebnis.map(Some)
}

/// Startet das Testprogramm, so oft es nötig ist: Bricht es bei einem Test ab, geht es mit dem
/// nächsten weiter.
fn laufen_lassen(programm: &Path, stand: &Path, anzahl: usize) -> Result<Ergebnis, String> {
    let mut ergebnis = Ergebnis { gepasst: 0, gesamt: anzahl };
    let mut ab = 0;
    while ab < anzahl {
        let _ = fs::remove_file(stand);
        let status = Command::new(programm)
            .env("OIDA_TEST_STAND", stand)
            .env("OIDA_TEST_AB", ab.to_string())
            .status()
            .map_err(|e| format!("I kaun {} ned startn: {e}", programm.display()))?;
        let mitschrift = fs::read_to_string(stand).unwrap_or_default();
        // "b 3 Name": Test 3 hat begonnen. "e 3 1": Er ist fertig und hat gepasst (0: nicht).
        let mut offen: Option<(usize, String)> = None;
        for zeile in mitschrift.lines() {
            let mut teile = zeile.splitn(3, ' ');
            match (teile.next(), teile.next().and_then(|n| n.parse::<usize>().ok()), teile.next()) {
                (Some("b"), Some(nummer), name) => offen = Some((nummer, name.unwrap_or_default().to_string())),
                (Some("e"), Some(_), ausgang) => {
                    if ausgang == Some("1") {
                        ergebnis.gepasst += 1;
                    }
                    offen = None;
                }
                _ => {}
            }
        }
        match offen {
            // Mitten in einem Test war Schluss: Der zählt als gescheitert, die danach laufen noch.
            Some((nummer, name)) => {
                let wie = match status.code() {
                    Some(1) => "Des Programm hot do obbrochn (de Mödung steht drüba).".to_string(),
                    Some(code) => format!("Des Programm is do ogstürzt (Code {code})."),
                    None => "Des Programm is do ogstürzt.".to_string(),
                };
                println!("  FOISCH  {name}\n          {wie}");
                ab = nummer + 1;
            }
            None => {
                if mitschrift.is_empty() {
                    return Err(format!("Des Testprogramm hot nix gmödt ({status}). Des is a Fehler im OIDA-Compiler."));
                }
                break;
            }
        }
    }
    Ok(ergebnis)
}
