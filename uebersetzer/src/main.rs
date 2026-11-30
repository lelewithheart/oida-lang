//! Der Befehl `oida`: übersetzt eine `.oida`-Datei in ein fertiges Programm
//! (unter Windows eine `.exe`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use oida_uebersetzer::{editor, treiber};
use oida_uebersetzer::woerterbuch::{Schluessel, Woerterbuch};

const HILFE: &str = "\
OIDA - de Programmiersproch

Aufruf:
  oida <datei.oida> [Optionen]

Optionen:
  -o <datei>              so soll des Programm haaßn (sunst wia de .oida-Datei,
                          unta Windows mit .exe hintn)
  --renn                  des Programm noch'm Übersetzn glei startn
  --ir                    des LLVM-IR ois .ll-Datei danebn speichern
  --ohne-optimierung      schnölla übersetzn, dafia a langsamers Programm
  --zeit                  auzagn, wia laung des Übersetzn dauert hot und wos aus'm
                          Zwischnspeicha kumma is
  --frisch                ollas neich übersetzn, nix aus'm Zwischnspeicha nehma
  --debug                 fia'n Debugger übersetzn: mit Zeilen, Nomen und Variablen drin und
                          ohne Optimierung (in VS Code mocht des F5 von söwa)
  --mit-zoinprüfung       beim Rechnen prüfn, ob a gaunze Zoi z'groß wird (mehr ois 64 Bit),
                          und daun mit ana Mödung aufhean; kost beim Rechnen Zeit
  --woerterbuch <datei>   des Wörterbuch nehma
  --woerter               de Wörter von da Sproch auzagn
  --hilfe                 des do auzagn
  --version               de Version auzagn

Tests (TESTFOI \"Nom\" ... ERWOAT(...) OIDA ... PASST SCHO):
  oida test <datei.oida>  de Tests aus dera Datei laufn lossn (a mehrare Dateien)
  oida test               olle Dateien im Ordner und drunta, wo a TESTFOI drinsteht

Ordnung und Beschreibung:
  oida format <datei>     de Datei zammrama: Einruckung, Obständ, Wörter von da Sproch groß
                          (a mehrare Dateien oda a Ordner; --schau sogt nur, wos si ändern tat)
  oida doku <datei>       a Beschreibung aus de Kommentare üba Funktionen und Klassn,
                          ois Markdown (-o datei.md schreibt s' in a Datei)

Fia Editoren:
  oida lsp                ois Language Server mit an Editor redn (Neovim, Helix, Zed ...),
                          üba de Ein- und Ausgabe (a --woerterbuch <datei> geht a)

Pakete (Bibliothekn von aundare Leit, de auf GitHub liegn):
  oida suach [wort]       im Verzeichnis vo de Pakete suachn
  oida hol paket          a Paket aus'm Verzeichnis hoin
  oida hol wer/paket      des Paket von github.com/wer/paket hoin (de neichste Version); es liegt
                          daun in pakete/paket und steht in pakete.txt.
                          Im Programm: BRAUCH \"paket\" OIS paket OIDA
  oida hol wer/paket@^1.2 a Version, de zu 1.2 passt (ab 1.2, unta 2.0); a ~1.2, >=1.2, 1.2.3
  oida hol wer/paket@v1.2 an bestimmtn Staund hoin (Marke, Zweig oda Commit)
  oida hol ../ordner      an Ordner am eiganen Rechna ois Paket nehma
  oida hol                ollas aus pakete.txt wieda hoin, genau den Staund vom letztn Moi
                          (--neich: de neichste Version, de passt)
  --ois <nom>             des Paket unta an aundan Nom oblegn

Fia Editoren (so redt de VS-Code-Erweiterung mit'm Compiler):
  --editor [datei]        Programm von da Eingabe lesn, Fehler und Wortoatn ois JSON ausgebn
                          (de Datei sogt nur, wo des Programm liegt, fia BRAUCH)
  --editor-dateien <ordner>
                          Grammatik, Einrückregln und Schnipsel fia VS Code erzeugn
  --bibliothek <teil>     den Quelltext von an Teil da Bibliothek ausgebn (listen, texte ...)
  --formatier             Programm von da Eingabe lesn und zammgramt wieda ausgebn
  --debugger              sogn, wo da Debugger liegt (lldb-dap, des Programm, üba des a Editor
                          mit'm Debugger redt)
";

/// Die Datei hinter `--woerterbuch`, wenn eine dabeisteht.
fn woerterbuch_aus(argumente: &[String]) -> Option<PathBuf> {
    let stelle = argumente.iter().position(|a| a == "--woerterbuch")?;
    argumente.get(stelle + 1).map(PathBuf::from)
}

/// Alle `.oida`-Dateien in einem Ordner und darunter (ohne `pakete/` und `target/`).
fn oida_dateien_in(ordner: &Path, dateien: &mut Vec<PathBuf>) {
    let Ok(inhalt) = std::fs::read_dir(ordner) else { return };
    let mut eintraege: Vec<PathBuf> = inhalt.flatten().map(|e| e.path()).collect();
    eintraege.sort();
    for pfad in eintraege {
        let name = pfad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if pfad.is_dir() {
            if !name.starts_with('.') && name != "pakete" && name != "target" {
                oida_dateien_in(&pfad, dateien);
            }
        } else if pfad.extension().is_some_and(|e| e == "oida" || e == "eoida") {
            dateien.push(pfad);
        }
    }
}

/// `oida format <datei oder ordner> ... [--schau]`: bringt Dateien in Form. Mit `--schau` wird
/// nichts geschrieben, nur gesagt, was sich ändern würde (Code 1, wenn es etwas gibt).
fn formatieren(argumente: &[String]) -> Result<ExitCode, String> {
    let wb = treiber::lade_woerterbuch(woerterbuch_aus(argumente).as_deref())?;
    let schau = argumente.iter().any(|a| a == "--schau");
    let mut dateien: Vec<PathBuf> = Vec::new();
    let mut ueberspring = false;
    for argument in argumente {
        if ueberspring || argument == "--schau" {
            ueberspring = false;
            continue;
        }
        if argument == "--woerterbuch" {
            ueberspring = true;
            continue;
        }
        if argument.starts_with("--") {
            return Err(format!("De Option {argument} kenn i bei format ned. Es gibt: --schau, --woerterbuch <datei>."));
        }
        let pfad = PathBuf::from(argument);
        if pfad.is_dir() {
            oida_dateien_in(&pfad, &mut dateien);
        } else {
            dateien.push(pfad);
        }
    }
    if dateien.is_empty() {
        return Err("Wos soll i zammrama? Aufruf: oida format <datei.oida oda ordner> ... [--schau]".to_string());
    }
    let (mut geaendert, mut kaputt) = (0, 0);
    for datei in &dateien {
        let name = datei.display().to_string();
        let ergebnis = std::fs::read(datei)
            .map_err(|e| format!("I kaun de Datei ned lesn: {e}"))
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "Des is ka UTF-8.".to_string()))
            .and_then(|text| oida_uebersetzer::format::formatiere(&text, wb.fuer_datei(Some(datei.as_path()))).map(|neu| (text, neu)));
        match ergebnis {
            Err(meldung) => {
                eprintln!("{name}: {meldung}");
                kaputt += 1;
            }
            Ok((alt, neu)) if alt == neu => println!("{name}: passt scho"),
            Ok((_, neu)) => {
                geaendert += 1;
                if schau {
                    println!("{name}: ghört zammgramt");
                } else {
                    std::fs::write(datei, neu).map_err(|e| format!("I kaun {name} ned schreibn: {e}"))?;
                    println!("{name}: zammgramt");
                }
            }
        }
    }
    Ok(ExitCode::from(u8::from(kaputt > 0 || (schau && geaendert > 0))))
}

/// `oida doku <datei.oida> [-o datei.md]`: schreibt eine Beschreibung der Datei als Markdown
/// (auf die Ausgabe, oder in die Datei hinter `-o`).
fn doku(argumente: &[String]) -> Result<ExitCode, String> {
    let wb = treiber::lade_woerterbuch(woerterbuch_aus(argumente).as_deref())?;
    let mut datei: Option<PathBuf> = None;
    let mut ziel: Option<PathBuf> = None;
    let mut i = 0;
    while i < argumente.len() {
        match argumente[i].as_str() {
            "-o" => {
                i += 1;
                ziel = Some(PathBuf::from(argumente.get(i).ok_or("Noch -o ghört a Dateinom.")?));
            }
            "--woerterbuch" => i += 1,
            anderes if anderes.starts_with('-') => return Err(format!("De Option {anderes} kenn i bei doku ned. Es gibt: -o <datei.md>.")),
            anderes => datei = Some(PathBuf::from(anderes)),
        }
        i += 1;
    }
    let Some(datei) = datei else {
        return Err("Wöche Datei soll i beschreibn? Aufruf: oida doku <datei.oida> [-o datei.md]".to_string());
    };
    let name = datei.display().to_string();
    let bytes = std::fs::read(&datei).map_err(|e| format!("I kaun {name} ned lesn: {e}"))?;
    let quelltext = String::from_utf8(bytes).map_err(|_| format!("{name} is ka UTF-8."))?;
    let titel = datei.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name);
    let text = editor::doku(&quelltext, &titel, wb.fuer_datei(Some(datei.as_path())));
    match ziel {
        Some(ziel) => {
            std::fs::write(&ziel, text).map_err(|e| format!("I kaun {} ned schreibn: {e}", ziel.display()))?;
            println!("Passt! {} is fertig.", ziel.display());
        }
        None => print!("{text}"),
    }
    Ok(ExitCode::SUCCESS)
}

struct Optionen {
    datei: Option<PathBuf>,
    ausgabe: Option<PathBuf>,
    renn: bool,
    ir: bool,
    optimieren: bool,
    zoin_pruefen: bool,
    /// `--debug`: für den Debugger übersetzen.
    debug: bool,
    /// `--zeit`: zeigen, wie lang das Übersetzen gedauert hat.
    zeit: bool,
    woerterbuch: Option<PathBuf>,
    woerter: bool,
    editor: bool,
    editor_dateien: Option<PathBuf>,
}

fn optionen_lesen(argumente: &[String]) -> Result<Optionen, String> {
    let mut o = Optionen {
        datei: None,
        ausgabe: None,
        renn: false,
        ir: false,
        optimieren: true,
        zoin_pruefen: false,
        debug: false,
        zeit: false,
        woerterbuch: None,
        woerter: false,
        editor: false,
        editor_dateien: None,
    };
    let mut i = 0;
    while i < argumente.len() {
        let argument = argumente[i].as_str();
        let mut wert = |wofuer: &str| -> Result<PathBuf, String> {
            i += 1;
            argumente.get(i).map(PathBuf::from).ok_or(format!("Noch {wofuer} fehlt de Datei."))
        };
        match argument {
            "-o" => o.ausgabe = Some(wert("-o")?),
            "--woerterbuch" => o.woerterbuch = Some(wert("--woerterbuch")?),
            "--renn" => o.renn = true,
            "--ir" => o.ir = true,
            "--ohne-optimierung" => o.optimieren = false,
            "--mit-zoinprüfung" | "--mit-zoinpruefung" => o.zoin_pruefen = true,
            "--debug" => o.debug = true,
            "--zeit" => o.zeit = true,
            "--frisch" => treiber::ohne_zwischenspeicher(),
            "--woerter" => o.woerter = true,
            "--editor" => o.editor = true,
            "--editor-dateien" => o.editor_dateien = Some(wert("--editor-dateien")?),
            _ if argument.starts_with('-') => {
                return Err(format!("De Option {argument} kenn i ned. Schau mit --hilfe noch."));
            }
            _ if o.datei.is_some() => {
                return Err("Ane noch da aundan: i übersetz nur a Datei auf amoi.".to_string());
            }
            _ => o.datei = Some(PathBuf::from(argument)),
        }
        i += 1;
    }
    Ok(o)
}

fn woerter_anzeigen(wb: &Woerterbuch) {
    println!("Wörterbuch: {}", wb.herkunft);
    println!();
    for (schluessel, fest) in Schluessel::ALLE {
        println!("  {:<10} {}", fest, wb.varianten(schluessel).join(", "));
    }
}

fn hauptprogramm() -> Result<ExitCode, String> {
    let argumente: Vec<String> = std::env::args().skip(1).collect();
    if argumente.is_empty() || argumente.iter().any(|a| a == "--hilfe" || a == "-h") {
        print!("{HILFE}");
        return Ok(ExitCode::SUCCESS);
    }
    if argumente.iter().any(|a| a == "--version") {
        println!("oida {}", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    }
    // oida test ...: die Tests laufen lassen (siehe testlauf.rs).
    if argumente[0] == "test" {
        let alles_passt = oida_uebersetzer::testlauf::test(&argumente[1..])?;
        return Ok(ExitCode::from(u8::from(!alles_passt)));
    }
    // oida hol ...: ein Paket holen (siehe pakete.rs).
    // oida --bibliothek <teil>: den Quelltext eines Teils der Bibliothek ausgeben (dorthin springt
    // der Editor, wenn jemand wissen will, wo `summe` herkommt).
    if argumente[0] == "--bibliothek" {
        let teil = argumente.get(1).map(String::as_str).unwrap_or("");
        return match treiber::BIBLIOTHEK.iter().find(|(name, _)| *name == teil) {
            Some((_, text)) => {
                print!("{text}");
                Ok(ExitCode::SUCCESS)
            }
            None => {
                let alle: Vec<&str> = treiber::BIBLIOTHEK.iter().map(|(name, _)| *name).collect();
                Err(format!("An Teil \"{teil}\" hot de Bibliothek ned. Es gibt: {}.", alle.join(", ")))
            }
        };
    }
    // oida --debugger: wo liegt lldb-dap? (Das fragt die VS-Code-Erweiterung vor F5.)
    if argumente[0] == "--debugger" {
        println!("{}", treiber::finde_debugger()?.display());
        return Ok(ExitCode::SUCCESS);
    }
    // oida format ...: Dateien in Form bringen (siehe format.rs).
    if argumente[0] == "format" {
        return formatieren(&argumente[1..]);
    }
    // oida --formatier: das Programm von der Eingabe lesen und in Form wieder ausgeben (für Editoren).
    if argumente[0] == "--formatier" {
        let wb = treiber::lade_woerterbuch(woerterbuch_aus(&argumente[1..]).as_deref())?;
        let mut bytes = Vec::new();
        std::io::stdin().read_to_end(&mut bytes).map_err(|e| format!("I kaun de Eingabe ned lesn: {e}"))?;
        let quelltext = String::from_utf8(bytes).map_err(|_| "De Eingabe is ka UTF-8.".to_string())?;
        // Steht ein Dateiname dabei, sagt seine Endung, welche Wörter gelten (.eoida: englische).
        let mut datei: Option<PathBuf> = None;
        let mut i = 1;
        while i < argumente.len() {
            match argumente[i].as_str() {
                "--woerterbuch" => i += 1,
                anderes if !anderes.starts_with("--") => datei = Some(PathBuf::from(anderes)),
                _ => {}
            }
            i += 1;
        }
        print!("{}", oida_uebersetzer::format::formatiere(&quelltext, wb.fuer_datei(datei.as_deref()))?);
        return Ok(ExitCode::SUCCESS);
    }
    // oida doku <datei> [-o datei.md]: eine Beschreibung aus den Kommentaren über Funktionen und Klassen.
    if argumente[0] == "doku" {
        return doku(&argumente[1..]);
    }
    // oida lsp: als Language Server mit einem Editor reden (siehe lsp.rs).
    if argumente[0] == "lsp" {
        let wb = treiber::lade_woerterbuch(woerterbuch_aus(&argumente[1..]).as_deref())?;
        return Ok(ExitCode::from(oida_uebersetzer::lsp::starte(wb) as u8));
    }
    if argumente[0] == "suach" {
        oida_uebersetzer::pakete::suach(&argumente[1..])?;
        return Ok(ExitCode::SUCCESS);
    }
    if argumente[0] == "hol" {
        oida_uebersetzer::pakete::hol(&argumente[1..])?;
        return Ok(ExitCode::SUCCESS);
    }
    let optionen = optionen_lesen(&argumente)?;
    let wb = treiber::lade_woerterbuch(optionen.woerterbuch.as_deref())?;
    if optionen.woerter {
        woerter_anzeigen(&wb);
        return Ok(ExitCode::SUCCESS);
    }
    if optionen.editor {
        let mut bytes = Vec::new();
        std::io::stdin().read_to_end(&mut bytes).map_err(|e| format!("I kaun de Eingabe ned lesn: {e}"))?;
        let quelltext = String::from_utf8(bytes).map_err(|_| "De Eingabe is ka UTF-8.".to_string())?;
        // Steht eine Datei dabei, ist das die, aus der die Eingabe stammt:
        // Von dort aus werden die Dateien gesucht, die sie mit BRAUCH dazuholt.
        println!("{}", editor::untersuche_datei(&quelltext, &wb, optionen.datei.as_deref()));
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(ordner) = optionen.editor_dateien {
        for (name, inhalt) in editor::dateien(&wb) {
            let datei = ordner.join(name);
            let fehler = |e: std::io::Error| format!("I kaun {} ned schreibn: {e}", datei.display());
            std::fs::create_dir_all(datei.parent().unwrap_or(&ordner)).map_err(fehler)?;
            std::fs::write(&datei, inhalt).map_err(fehler)?;
            println!("{}", datei.display());
        }
        return Ok(ExitCode::SUCCESS);
    }

    let Some(datei) = optionen.datei else {
        return Err("Wöche Datei soll i übersetzn? Aufruf: oida <datei.oida>".to_string());
    };
    let name = datei.display().to_string();
    let bytes = std::fs::read(&datei).map_err(|e| format!("I kaun {name} ned lesn: {e}"))?;
    let quelltext = String::from_utf8(bytes)
        .map_err(|_| format!("{name} is ka UTF-8. Speicher de Datei im Editor ois UTF-8 o."))?;

    let uhr = std::time::Instant::now();
    let (quellen, ergebnis) = if optionen.debug {
        treiber::uebersetze_debug(Some(&datei), &quelltext, &wb)
    } else {
        treiber::uebersetze(Some(&datei), &quelltext, &wb)
    };
    let ir = match ergebnis {
        Ok(ir) => ir,
        Err(fehler) => {
            for f in &fehler {
                // Der Fehler kann in einer Datei stecken, die mit BRAUCH dazugekommen ist.
                let quelle = &quellen[f.pos.datei as usize];
                eprintln!("{}", f.anzeigen(&quelle.name, &quelle.text));
            }
            eprintln!("Na, des wird nix: {} Fehler.", fehler.len());
            return Ok(ExitCode::from(1));
        }
    };
    let ir = if optionen.zoin_pruefen { ir } else { oida_uebersetzer::irgen::ohne_ueberlaufpruefung(&ir) };

    if optionen.ir {
        let ir_datei = datei.with_extension("ll");
        std::fs::write(&ir_datei, &ir).map_err(|e| format!("I kaun {} ned schreibn: {e}", ir_datei.display()))?;
    }
    // Ohne -o heißt das Programm wie die Datei: unter Windows mit .exe, sonst ohne Endung.
    let ausgabe = optionen.ausgabe.unwrap_or_else(|| datei.with_extension(std::env::consts::EXE_EXTENSION));
    if ausgabe == datei {
        return Err(format!("Des Programm tät genauso haaßn wia de Datei {name}. Gib mit -o an aundan Nom au."));
    }
    let vorn = uhr.elapsed();
    if optionen.debug {
        treiber::baue_exe_debug(&ir, &ausgabe)?;
    } else {
        treiber::baue_exe(&ir, &ausgabe, optionen.optimieren)?;
    }
    if optionen.zeit {
        if let Some(zeit) = treiber::bauzeit() {
            let ms = |dauer: std::time::Duration| dauer.as_millis();
            let wie = if zeit.fertig_gefunden {
                format!("des fertige Programm aus'm Zwischnspeicha: {} ms", ms(zeit.uebersetzen))
            } else if zeit.teile > 1 {
                format!(
                    "clang: {} ms ({} Teile auf amoi, {} davo aus'm Zwischnspeicha), linkn: {} ms",
                    ms(zeit.uebersetzen),
                    zeit.teile,
                    zeit.teile_gefunden,
                    ms(zeit.linken)
                )
            } else {
                format!("clang und linkn: {} ms", ms(zeit.uebersetzen))
            };
            // Auf die Fehlerausgabe: Mit --renn gehört die gewöhnliche Ausgabe dem Programm.
            eprintln!("Zeit: lesn, prüfn und IR schreibn: {} ms, {wie}, zamm: {} ms", ms(vorn), ms(uhr.elapsed()));
            if let Some(hinweis) = &zeit.hinweis {
                eprintln!("Zeit: {hinweis}");
            }
        }
    }

    if optionen.renn {
        return starten(&ausgabe);
    }
    println!("Passt! {} is fertig.", ausgabe.display());
    Ok(ExitCode::SUCCESS)
}

fn starten(programm: &Path) -> Result<ExitCode, String> {
    // Ohne Ordner davor würde Windows im PATH suchen statt hier.
    let pfad = if programm.components().count() == 1 { Path::new(".").join(programm) } else { programm.to_path_buf() };
    let status =
        Command::new(&pfad).status().map_err(|e| format!("I kaun {} ned startn: {e}", pfad.display()))?;
    match status.code() {
        Some(code) if (0..=255).contains(&code) => Ok(ExitCode::from(code as u8)),
        // Windows meldet einen Absturz (etwa einen Zugriff auf falschen Speicher) mit einer riesigen Zahl.
        Some(code) => Err(format!("Des Programm is ogstürzt (Windows sogt: 0x{:08X}).", code as u32)),
        // Linux beendet es mit einem Signal (11: Zugriff auf falschen Speicher).
        None => Err(match signal(&status) {
            Some(nummer) => format!("Des Programm is ogstürzt (Signal {nummer})."),
            None => "Des Programm is ogstürzt.".to_string(),
        }),
    }
}

#[cfg(unix)]
fn signal(status: &std::process::ExitStatus) -> Option<i32> {
    std::os::unix::process::ExitStatusExt::signal(status)
}

#[cfg(not(unix))]
fn signal(_: &std::process::ExitStatus) -> Option<i32> {
    None
}

fn main() -> ExitCode {
    match hauptprogramm() {
        Ok(code) => code,
        Err(meldung) => {
            eprintln!("Heast! {meldung}");
            ExitCode::from(2)
        }
    }
}
