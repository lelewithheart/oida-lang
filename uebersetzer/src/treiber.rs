//! Treiber: führt die Phasen hintereinander aus und macht mit `clang`
//! aus dem LLVM-IR ein fertiges Programm (unter Windows eine `.exe`).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::ast::{Import, Programm};
use crate::fehler::{Fehler, Position};
use crate::woerterbuch::Woerterbuch;
use crate::lexer::{Token, TokenArt};
use crate::{irgen, lexer, parser, teilen, typen};

/// Die Laufzeitbibliothek, beim Bauen des Compilers fertig übersetzt
/// (siehe `build.rs`). Sie wird in jedes OIDA-Programm gelinkt.
static LAUFZEIT: &[u8] = include_bytes!(env!("OIDA_LAUFZEIT_BIBLIOTHEK"));
const LAUFZEIT_KENNUNG: &str = env!("OIDA_LAUFZEIT_KENNUNG");

/// Das braucht die Laufzeitbibliothek (Rust-Standardbibliothek) vom System.
/// Stammt aus `cargo rustc -- --print native-static-libs`.
#[cfg(windows)]
const SYSTEM_BIBLIOTHEKEN: &[&str] =
    &["-lkernel32", "-lntdll", "-luserenv", "-lws2_32", "-ldbghelp", "-lsynchronization"];
#[cfg(all(not(windows), not(target_os = "macos")))]
const SYSTEM_BIBLIOTHEKEN: &[&str] = &["-lgcc_s", "-lutil", "-lrt", "-lpthread", "-lm", "-ldl", "-lc"];
// Unter macOS steckt das alles in libSystem, die clang von selbst dazunimmt.
#[cfg(target_os = "macos")]
const SYSTEM_BIBLIOTHEKEN: &[&str] = &["-lpthread", "-lm"];

/// Das System, für das übersetzt wird, wie es vor einem `BRAUCH VON DRAUSSN "system:..."` steht.
const SYSTEM: &str = if cfg!(windows) {
    "windows"
} else if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};

/// Die mitgelieferte Bibliothek: in OIDA geschrieben und in den Compiler
/// eingebaut. `BRAUCH listen OIDA` holt den Teil mit diesem Namen dazu.
pub const BIBLIOTHEK: [(&str, &str); 17] = [
    ("listen", include_str!("../../bibliothek/listen.oida")),
    ("texte", include_str!("../../bibliothek/texte.oida")),
    ("mathe", include_str!("../../bibliothek/mathe.oida")),
    ("dateien", include_str!("../../bibliothek/dateien.oida")),
    ("programm", include_str!("../../bibliothek/programm.oida")),
    ("json", include_str!("../../bibliothek/json.oida")),
    ("netz", include_str!("../../bibliothek/netz.oida")),
    ("nebnbei", include_str!("../../bibliothek/nebnbei.oida")),
    ("zeit", include_str!("../../bibliothek/zeit.oida")),
    ("musta", include_str!("../../bibliothek/musta.oida")),
    ("fensta", include_str!("../../bibliothek/fensta.oida")),
    ("ton", include_str!("../../bibliothek/ton.oida")),
    ("speicha", include_str!("../../bibliothek/speicha.oida")),
    ("mengen", include_str!("../../bibliothek/mengen.oida")),
    ("datnbank", include_str!("../../bibliothek/datnbank.oida")),
    ("knepf", include_str!("../../bibliothek/knepf.oida")),
    ("wirt", include_str!("../../bibliothek/wirt.oida")),
];

/// Funktionen `VON DRAUSSN`: In der mitgelieferten Bibliothek stecken sie in der Laufzeit und
/// reden deren Sprache. Im eigenen Programm sind es Funktionen aus einer C-Bibliothek; dort
/// werden die Werte beim Aufruf umgewandelt (siehe [`crate::ast::CTyp`]). In der Bibliothek
/// heißt eine C-Funktion `"c:name"`.
fn draussen_markieren(teil: &mut Programm, bibliothek: bool, wb: &Woerterbuch) -> Result<(), Vec<Fehler>> {
    for f in &mut teil.funktionen {
        let Some(symbol) = &mut f.aussen else { continue };
        if !bibliothek {
            f.c_typen = Some(Vec::new());
        } else if let Some(name) = symbol.strip_prefix("c:") {
            *symbol = name.to_string();
            f.c_typen = Some(Vec::new());
        }
    }
    if bibliothek {
        return Ok(());
    }
    match teil.klassen.iter().flat_map(|k| k.methoden.iter()).find(|f| f.aussen.is_some()) {
        Some(f) => Err(vec![Fehler::neu(
            f.pos,
            format!(
                "{} geht ned bei ana Methode. Schreib de {} gaunz noch außn und ruaf sie in da Methode auf.",
                wb.wort(crate::woerterbuch::Schluessel::Extern),
                wb.wort(crate::woerterbuch::Schluessel::Function)
            ),
        )]),
        None => Ok(()),
    }
}

/// Endungen von Dateien, die der Linker (oder bei `.c` der C-Compiler) direkt nimmt.
const LINK_ENDUNGEN: [&str; 8] = [".c", ".o", ".obj", ".a", ".lib", ".dll", ".so", ".dylib"];

/// `BRAUCH VON DRAUSSN "ziel"`: was `clang` dafür beim Zusammenbauen bekommt.
///
///  - `"hüf.c"`, `"lib/foo.a"`, `"foo.dll"`: eine Datei, gesucht neben der Datei, in der es steht;
///  - `"sqlite3"`: eine Bibliothek, die der Linker selbst sucht (`-lsqlite3`);
///  - `"windows:winmm"`, `"linux:m"`, `"macos:sqlite3"`: nur auf diesem System, anderswo zählt
///    die Zeile nicht.
fn link_angabe(ordner: &Path, ziel: &str, pos: Position) -> Result<Option<String>, Vec<Fehler>> {
    let hier = SYSTEM;
    let mut ziel = ziel;
    for system in ["windows", "linux", "macos"] {
        if let Some(rest) = ziel.strip_prefix(system).and_then(|r| r.strip_prefix(':')) {
            if system != hier {
                return Ok(None);
            }
            ziel = rest;
        }
    }
    let klein = ziel.to_lowercase();
    let datei = ziel.contains(['/', '\\']) || LINK_ENDUNGEN.iter().any(|e| klein.ends_with(e)) || klein.contains(".so.");
    if datei {
        let pfad = if Path::new(ziel).is_absolute() { PathBuf::from(ziel) } else { ordner.join(ziel) };
        if !pfad.is_file() {
            let anzeige = pfad.display().to_string().replace('\\', "/");
            return Err(vec![Fehler::neu(pos, format!("De Datei {anzeige} find i ned."))]);
        }
        let ganz = std::path::absolute(&pfad).unwrap_or(pfad);
        return Ok(Some(ganz.display().to_string()));
    }
    let gut = !ziel.is_empty() && ziel.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '+' | '.')) && !ziel.starts_with('-');
    if !gut {
        return Err(vec![Fehler::neu(
            pos,
            format!("'{ziel}' is ka Nom von ana Bibliothek. Do ghört a Nom her (zum Beispü \"sqlite3\") oda a Datei (\"hüf.c\", \"foo.dll\")."),
        )]);
    }
    Ok(Some(format!("-l{ziel}")))
}

/// Trägt ein, was die Datei `VON DRAUSSN` dazubaut (jedes nur einmal).
fn linken_sammeln(programm: &mut Programm, ordner: &Path, draussen: &[(String, Position)]) -> Result<(), Vec<Fehler>> {
    for (ziel, pos) in draussen {
        if let Some(angabe) = link_angabe(ordner, ziel, *pos)?
            && !programm.linken.contains(&angabe)
        {
            programm.linken.push(angabe);
        }
    }
    Ok(())
}

/// Was beim Zusammenbauen dazukommt, reist als Kommentar ganz oben im IR mit: So brauchen die
/// Wege vom Programm zur `.exe` (übersetzen, testen, debuggen) dafür nichts Eigenes.
const LINK_ZEILE: &str = "; oida-linken: ";

fn mit_linken(programm: &Programm, ir: String) -> String {
    let mut kopf = String::new();
    for angabe in &programm.linken {
        kopf.push_str(LINK_ZEILE);
        kopf.push_str(angabe);
        kopf.push('\n');
    }
    // Auch ohne eine solche Zeile: Ruft das Programm C-Funktionen auf, kann ein Fehler beim
    // Zusammenbauen an ihm liegen (ein Name, den es in C nicht gibt). Eine leere Angabe sagt das.
    if programm.linken.is_empty() && programm.funktionen.iter().any(|f| f.c_typen.is_some()) {
        kopf.push_str(LINK_ZEILE);
        kopf.push('\n');
    }
    kopf + &ir
}

/// Eine Datei, aus der das Programm besteht. Ihre Stelle in der Liste ist
/// die Nummer in [`Position::datei`]; die erste ist die Datei, die übersetzt wird.
pub struct Quelle {
    /// Wie die Datei in Meldungen heißt.
    pub name: String,
    pub text: String,
    /// Wo in der ersten Datei das BRAUCH steht, über das diese Datei (direkt
    /// oder über andere) dazugekommen ist. Dort zeigt der Editor ihre Fehler an.
    pub von: Position,
}

/// Woran man eine Datei wiedererkennt, damit sie nur einmal geladen wird.
fn kennung(pfad: &Path) -> String {
    fs::canonicalize(pfad).unwrap_or_else(|_| pfad.to_path_buf()).to_string_lossy().to_lowercase()
}

/// Liest das Programm samt allem, was es mit BRAUCH dazuholt, und macht einen
/// Syntaxbaum daraus. `pfad` ist die Datei, aus der `quelltext` stammt (wenn
/// es eine gibt): Von ihrem Ordner aus werden die anderen Dateien gesucht.
pub fn lade(pfad: Option<&Path>, quelltext: &str, wb: &Woerterbuch) -> (Vec<Quelle>, Result<Programm, Vec<Fehler>>) {
    let name = pfad.map_or_else(|| "<eingabe>".to_string(), |p| p.display().to_string());
    let mut quellen = vec![Quelle { name, text: quelltext.to_string(), von: Position::default() }];
    let ergebnis = lade_alles(pfad, quelltext, wb, &mut quellen);
    (quellen, ergebnis)
}

/// Welche Datei mit `BRAUCH "ziel"` gemeint ist, von einer Datei im Ordner `ordner` aus:
///
/// 1. die Datei `ziel` (die Endung `.oida` oder `.eoida` darf fehlen),
/// 2. ein Ordner `ziel` daneben: dort `<name>.oida`, sonst `paket.oida`,
/// 3. ein Paket, das mit `oida hol` geholt wurde: der Ordner `pakete/ziel` neben dem Programm,
///    das übersetzt wird (`haupt_ordner`).
///
/// Gibt es nichts davon, kommt der Pfad aus 1. zurück: Den nennt dann die Meldung.
pub fn finde_brauch(ordner: &Path, ziel: &str, haupt_ordner: &Path) -> PathBuf {
    let mut datei = ordner.join(ziel);
    if datei.extension().is_none() {
        datei.set_extension("oida");
        let englisch = datei.with_extension("eoida");
        if !datei.is_file() && englisch.is_file() {
            return englisch;
        }
    }
    if datei.is_file() {
        return datei;
    }
    let name = Path::new(ziel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for kandidat in [ordner.join(ziel), haupt_ordner.join(crate::pakete::ORDNER).join(ziel)] {
        if kandidat.is_dir()
            && let Some(eingang) = crate::pakete::eingang(&kandidat, &name)
        {
            return eingang;
        }
    }
    datei
}

/// Eine geladene Datei, bevor alles zusammengesetzt wird.
struct Geladen {
    /// Ihre Nummer in der Liste der Quellen (und in jeder `Position`).
    nummer: u16,
    tokens: Vec<Token>,
    /// Der Syntaxbaum, so wie die Datei dasteht.
    teil: Programm,
    /// Ein Teil der mitgelieferten Bibliothek (mit den Wörtern, die beim Bauen des Compilers galten).
    bibliothek: bool,
    /// Wie die Datei als Namensraum heißt: `wüafl` für `wüafl.oida`.
    stamm: String,
    /// Wird sie irgendwo ohne OIS dazugeholt (oder ist es die Datei, die übersetzt wird)?
    /// Dann gelten ihre Namen im ganzen Programm.
    ueberall: bool,
    /// Die Namen hinter OIS in dieser Datei und welche Datei damit gemeint ist.
    raeume: Vec<(String, usize)>,
}

/// Hängt an einen Namen an, dass er nur in der Datei mit dieser Nummer gilt. Das `#` kann in
/// einem Programm nicht in einem Namen stehen; für Meldungen nimmt [`ohne_marken`] es wieder weg.
fn gheimer_name(name: &str, nummer: u16) -> String {
    format!("{name}#{nummer}")
}

/// Macht aus Namen wie `hüf#3` (ein GHEIM-Name samt der Nummer seiner Datei) wieder `hüf`.
pub fn ohne_marken(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    let mut zeichen = text.chars().peekable();
    while let Some(c) = zeichen.next() {
        if c == '#' && zeichen.peek().is_some_and(char::is_ascii_digit) && aus.chars().last().is_some_and(|d| d.is_alphanumeric() || d == '_') {
            while zeichen.peek().is_some_and(char::is_ascii_digit) {
                zeichen.next();
            }
        } else {
            aus.push(c);
        }
    }
    aus
}

fn lade_alles(
    pfad: Option<&Path>,
    quelltext: &str,
    wb: &Woerterbuch,
    quellen: &mut Vec<Quelle>,
) -> Result<Programm, Vec<Fehler>> {
    // Die Wörter gelten je Datei: in einer .eoida-Datei die englischen, sonst `basis`.
    let basis = wb;
    let wb = basis.fuer_datei(pfad);
    let tokens = lexer::zerlegen(quelltext, wb).map_err(|f| vec![f])?;
    let mut teil = parser::parsen_mit_text(vorlaeufig(&tokens), wb, quelltext).map_err(|f| vec![f])?;
    let haupt_ordner = pfad.and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
    if teil.importe.is_empty() && !hat_gheimes(&teil) {
        draussen_markieren(&mut teil, false, wb)?;
        let draussen = std::mem::take(&mut teil.draussen);
        linken_sammeln(&mut teil, &haupt_ordner, &draussen)?;
        return Ok(teil);
    }

    // ------------------------------------------------ 1. Alles laden, was dazugeholt wird.
    let mut geladen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    if let Some(pfad) = pfad {
        geladen.insert(kennung(pfad), 0);
    }
    let ordner = pfad.and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
    // Neben dem Programm, das übersetzt wird, liegen die Pakete (pakete/...): in `haupt_ordner`.
    // Was noch zu holen ist: wer es holt, das BRAUCH, der Ordner der Datei, in der es steht,
    // und die Stelle in der ersten Datei, über die es hereinkommt.
    let mut offen: std::collections::VecDeque<(usize, Import, PathBuf, Position)> =
        teil.importe.iter().map(|i| (0, i.clone(), ordner.clone(), i.pos)).collect();
    let mut dateien =
        vec![Geladen { nummer: 0, tokens, teil, bibliothek: false, stamm: String::new(), ueberall: true, raeume: Vec::new() }];
    // Die Bibliothek ist mit den Wörtern geschrieben, die beim Bauen des
    // Compilers galten, auch wenn hier ein eigenes Wörterbuch verwendet wird.
    let eingebaut = Woerterbuch::eingebaut();

    while let Some((wer, import, ordner, von)) = offen.pop_front() {
        let melde = |meldung: String| vec![Fehler::neu(import.pos, meldung)];
        let (wieder, name, text, stamm, naechster_ordner, englisch) = if import.bibliothek {
            let Some((teil, text)) = BIBLIOTHEK.iter().find(|(teil, _)| *teil == import.ziel) else {
                let namen: Vec<&str> = BIBLIOTHEK.iter().map(|(teil, _)| *teil).collect();
                return Err(melde(format!(
                    "A Bibliothek '{}' gibt's ned. Es gibt: {}. (A eigene Datei ghört in Anführungszeichn.)",
                    import.ziel,
                    namen.join(", ")
                )));
            };
            (format!("oida:{teil}"), format!("bibliothek/{teil}.oida"), text.to_string(), teil.to_string(), PathBuf::new(), false)
        } else {
            let datei = finde_brauch(&ordner, &import.ziel, &haupt_ordner);
            // In Meldungen überall derselbe Schrägstrich, egal wie der Pfad zusammengesetzt wurde.
            let anzeige = datei.display().to_string().replace('\\', "/");
            let bytes = fs::read(&datei).map_err(|e| {
                melde(match e.kind() {
                    // Nur ein Name, kein Pfad: Das könnte auch ein Paket sein, das noch nicht geholt ist.
                    std::io::ErrorKind::NotFound if !import.ziel.contains(['/', '\\', '.']) => format!(
                        "De Datei {anzeige} find i ned, und a ka Paket '{}' (in {}/{}). A Paket hoit ma mit: oida hol {} \
                         (aus'm Verzeichnis) oda oida hol wer/{}",
                        import.ziel,
                        crate::pakete::ORDNER,
                        import.ziel,
                        import.ziel,
                        import.ziel
                    ),
                    std::io::ErrorKind::NotFound => format!("De Datei {anzeige} find i ned."),
                    _ => format!("De Datei {anzeige} kaun i ned lesn: {e}"),
                })
            })?;
            let text = String::from_utf8(bytes)
                .map_err(|_| melde(format!("{anzeige} is ka UTF-8. Speicher de Datei im Editor ois UTF-8 o.")))?;
            let daneben = datei.parent().map(Path::to_path_buf).unwrap_or_default();
            // Als Namensraum heißt die Datei wie sie selbst; ein Paket mit paket.oida wie sein Ordner.
            let mut stamm = datei.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if stamm == "paket"
                && let Some(ordner_name) = daneben.file_name()
            {
                stamm = ordner_name.to_string_lossy().into_owned();
            }
            let englisch = crate::woerterbuch::is_englisch(&datei);
            (kennung(&datei), anzeige, text, stamm, daneben, englisch)
        };
        let stelle = match geladen.get(&wieder) {
            Some(stelle) => *stelle, // schon da: Jede Datei zählt nur einmal, auch im Kreis.
            None => {
                let nummer = quellen.len() as u16;
                quellen.push(Quelle { name, text: text.clone(), von });
                let woerter = if import.bibliothek {
                    &eingebaut
                } else if englisch {
                    Woerterbuch::englisch()
                } else {
                    basis
                };
                let hier = |mut f: Fehler| {
                    f.pos.datei = nummer;
                    vec![f]
                };
                let mut tokens = lexer::zerlegen(&text, woerter).map_err(hier)?;
                for token in &mut tokens {
                    token.pos.datei = nummer;
                    token.ende.datei = nummer;
                }
                let teil = parser::parsen(vorlaeufig(&tokens), woerter).map_err(hier)?;
                // (Die Tests einer dazugeholten Datei laufen nur, wenn man sie selbst testet.)
                if let Some(erste) = teil.haupt.first() {
                    use crate::woerterbuch::Schluessel as S;
                    return Err(vec![Fehler::neu(
                        erste.pos,
                        format!(
                            "In ana Datei, de mit {} dazuaghoit wird, derfn nur {}, {}, {} und {} stehn. \
                             Wos glei laufn soll, ghört in de Datei, de übersetzt wird.",
                            wb.wort(S::Import),
                            wb.wort(S::Function),
                            wb.wort(S::Class),
                            wb.wort(S::Struct),
                            wb.wort(S::Const)
                        ),
                    )]);
                }
                let stelle = dateien.len();
                for weiter in &teil.importe {
                    offen.push_back((stelle, weiter.clone(), naechster_ordner.clone(), von));
                }
                dateien.push(Geladen {
                    nummer,
                    tokens,
                    teil,
                    bibliothek: import.bibliothek,
                    stamm,
                    ueberall: false,
                    raeume: Vec::new(),
                });
                geladen.insert(wieder, stelle);
                stelle
            }
        };
        match &import.raum {
            // BRAUCH "x.oida" OIS x: Was von dort kommt, heißt hier x.name.
            Some(raum) => {
                if dateien[wer].raeume.iter().any(|(r, s)| r == raum && *s != stelle) {
                    return Err(melde(format!("Den Nom '{raum}' host do scho fia a aundare Datei gnumma.")));
                }
                if stelle == 0 {
                    return Err(melde("De Datei, de übersetzt wird, kaunst ned söwa dazuahoin.".to_string()));
                }
                dateien[wer].raeume.push((raum.clone(), stelle));
            }
            None => dateien[stelle].ueberall = true,
        }
    }

    // ------------------------------------- 2. Namensräume: Jeder braucht einen eigenen Namen.
    let mut vergeben: std::collections::HashSet<String> = std::collections::HashSet::new();
    for datei in dateien.iter_mut().filter(|d| !d.ueberall) {
        let mut stamm = datei.stamm.clone();
        let mut n = 2;
        while !vergeben.insert(stamm.clone()) {
            stamm = format!("{}{n}", datei.stamm);
            n += 1;
        }
        datei.stamm = stamm;
    }
    let kurz: Vec<(bool, String)> = dateien.iter().map(|d| (d.ueberall, d.stamm.clone())).collect();

    // ------------- 3. In jeder Datei die Namen einsetzen, unter denen etwas wirklich zu finden ist.
    let mut programm = Programm::default();
    for (stelle, datei) in dateien.into_iter().enumerate() {
        let Geladen { nummer, tokens, teil, bibliothek, stamm, ueberall, raeume } = datei;
        // Was in dieser Datei anders heißt, als es dasteht: GHEIM-Namen (gelten nur hier) und,
        // wenn die Datei nur als Namensraum dazugeholt wird, alle ihre Namen.
        let mut um: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let namen = teil
            .konstanten
            .iter()
            .map(|k| (&k.name, k.gheim))
            .chain(teil.strukturen.iter().map(|s| (&s.name, s.gheim)))
            .chain(teil.klassen.iter().map(|k| (&k.name, k.gheim)))
            .chain(teil.funktionen.iter().map(|f| (&f.name, f.gheim)));
        let datei_name = quellen[nummer as usize].name.rsplit('/').next().unwrap_or_default().to_string();
        for (name, gheim) in namen {
            let voll = if ueberall { name.clone() } else { format!("{stamm}.{name}") };
            if gheim {
                um.insert(name.clone(), gheimer_name(&voll, nummer));
                // Wer den Namen von außen verwendet: Es gibt ihn, aber nicht für andere.
                programm.hinweise.entry(voll).or_insert_with(|| {
                    format!("In {datei_name} gibt's '{name}', oba des is durt {}.", wb.wort(crate::woerterbuch::Schluessel::Private))
                });
            } else if !ueberall {
                um.insert(name.clone(), voll);
                // Wer den Namen ohne den Raum davor verwendet.
                programm.hinweise.entry(name.clone()).or_insert_with(|| {
                    format!(
                        "In {datei_name} gibt's '{name}'; de Datei is mit {} dazuaghoit, drum ghört der Nom von durt davua: x.{name}.",
                        wb.wort(crate::woerterbuch::Schluessel::As)
                    )
                });
            }
        }
        let teil = if um.is_empty() && raeume.is_empty() {
            teil
        } else {
            // Felder, Methoden und die Werte von Aufzählungen heißen weiter so, wie sie dastehen,
            // auch wenn es ganz außen etwas mit demselben Namen gibt: An sie kommt man über einen Punkt.
            let mut bleibt: Vec<Position> = Vec::new();
            for s in &teil.strukturen {
                bleibt.extend(s.felder.iter().map(|f| f.pos));
                bleibt.extend(s.werte.iter().map(|(_, pos)| *pos));
                bleibt.extend(s.daten.iter().flatten().map(|f| f.pos));
            }
            for k in &teil.klassen {
                bleibt.extend(k.felder.iter().map(|f| f.pos));
                for m in &k.methoden {
                    // Der Name der Methode steht gleich hinter dem Wort FUNKTIAUN.
                    if let Some(i) = tokens.iter().position(|t| t.pos == m.pos) {
                        bleibt.extend(tokens.get(i + 1).map(|t| t.pos));
                    }
                }
            }
            let mut neu: Vec<Token> = Vec::with_capacity(tokens.len());
            let mut i = 0;
            while i < tokens.len() {
                let token = &tokens[i];
                let nach_punkt = i > 0 && tokens[i - 1].art == TokenArt::Punkt;
                if let (TokenArt::Name(name), false) = (&token.art, nach_punkt) {
                    // raum.name: Das ist ein einziger Name aus der anderen Datei.
                    let raum = raeume.iter().find(|(r, _)| r == name).map(|(_, ziel)| *ziel);
                    if let (Some(ziel), Some(TokenArt::Punkt), Some(TokenArt::Name(innen))) =
                        (raum, tokens.get(i + 1).map(|t| &t.art), tokens.get(i + 2).map(|t| &t.art))
                    {
                        let (ziel_ueberall, ziel_stamm) = &kurz[ziel];
                        let voll = if *ziel_ueberall { innen.clone() } else { format!("{ziel_stamm}.{innen}") };
                        neu.push(Token { art: TokenArt::Name(voll), pos: token.pos, ende: tokens[i + 2].ende });
                        i += 3;
                        continue;
                    }
                    if let (Some(anders), false) = (um.get(name), bleibt.contains(&token.pos)) {
                        neu.push(Token { art: TokenArt::Name(anders.clone()), pos: token.pos, ende: token.ende });
                        i += 1;
                        continue;
                    }
                }
                neu.push(token.clone());
                i += 1;
            }
            let woerter = if bibliothek { &eingebaut } else { wb };
            parser::parsen_mit_text(neu, woerter, &quellen[nummer as usize].text).map_err(|f| vec![f])?
        };
        let mut teil = teil;
        draussen_markieren(&mut teil, bibliothek, wb)?;
        if stelle == 0 {
            programm.haupt = teil.haupt;
            // Nur die Tests der Datei, die übersetzt wird: Die aus dazugeholten Dateien fallen weg.
            programm.tests = teil.tests;
        }
        // Eine Datei daneben wird neben der Datei gesucht, in der die Zeile steht.
        let ordner = if stelle == 0 {
            haupt_ordner.clone()
        } else {
            Path::new(&quellen[nummer as usize].name).parent().map(Path::to_path_buf).unwrap_or_default()
        };
        linken_sammeln(&mut programm, &ordner, &teil.draussen)?;
        programm.konstanten.extend(teil.konstanten);
        programm.strukturen.extend(teil.strukturen);
        programm.klassen.extend(teil.klassen);
        programm.funktionen.extend(teil.funktionen);
    }
    Ok(programm)
}

/// Die Tokens einer Datei für den ersten Durchgang durch den Parser (der herausfindet, was die
/// Datei dazuholt und was in ihr steht): Aus `raum.name` wird schon hier ein einziger Name,
/// damit der Parser nicht über den Punkt stolpert (zum Beispiel in `x raum.Typ`). Welche Namen
/// Räume sind, steht in den BRAUCH-Zeilen: `BRAUCH ... OIS raum`.
fn vorlaeufig(tokens: &[Token]) -> Vec<Token> {
    use crate::woerterbuch::Schluessel as S;
    let raeume: Vec<&String> = tokens
        .windows(4)
        .filter_map(|t| match (&t[0].art, &t[2].art, &t[3].art) {
            (TokenArt::Schluessel(S::Import), TokenArt::Schluessel(S::As), TokenArt::Name(raum)) => Some(raum),
            _ => None,
        })
        .collect();
    if raeume.is_empty() {
        return tokens.to_vec();
    }
    let mut neu = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let nach_punkt = i > 0 && tokens[i - 1].art == TokenArt::Punkt;
        if let (TokenArt::Name(name), false, Some(TokenArt::Punkt), Some(TokenArt::Name(innen))) =
            (&tokens[i].art, nach_punkt, tokens.get(i + 1).map(|t| &t.art), tokens.get(i + 2).map(|t| &t.art))
            && raeume.contains(&name)
        {
            neu.push(Token { art: TokenArt::Name(format!("{name}.{innen}")), pos: tokens[i].pos, ende: tokens[i + 2].ende });
            i += 3;
            continue;
        }
        neu.push(tokens[i].clone());
        i += 1;
    }
    neu
}

/// Steht in der Datei etwas mit GHEIM ganz außen?
fn hat_gheimes(teil: &Programm) -> bool {
    teil.konstanten.iter().any(|k| k.gheim)
        || teil.strukturen.iter().any(|s| s.gheim)
        || teil.klassen.iter().any(|k| k.gheim)
        || teil.funktionen.iter().any(|f| f.gheim)
}

/// Lexer, Parser, Typprüfung und IR-Erzeugung hintereinander, samt allem,
/// was das Programm mit BRAUCH dazuholt. Gibt auch die Dateien zurück, aus
/// denen es besteht (für die Meldungen).
pub fn uebersetze(pfad: Option<&Path>, quelltext: &str, wb: &Woerterbuch) -> (Vec<Quelle>, Result<String, Vec<Fehler>>) {
    let (quellen, programm) = lade(pfad, quelltext, wb);
    let ir = programm.and_then(|mut programm| {
        typen::pruefen(&mut programm, wb)?;
        Ok(mit_linken(&programm, irgen::erzeugen(&programm, wb)))
    });
    (quellen, ir)
}

/// Wie [`uebersetze`], aber für den Debugger (`oida --debug`): Im IR steht dann auch, welcher
/// Befehl zu welcher Zeile gehört und wie die Variablen heißen (siehe [`crate::debug`]).
pub fn uebersetze_debug(pfad: Option<&Path>, quelltext: &str, wb: &Woerterbuch) -> (Vec<Quelle>, Result<String, Vec<Fehler>>) {
    let (quellen, programm) = lade(pfad, quelltext, wb);
    let ablagen: Vec<crate::debug::Ablage> = quellen.iter().map(ablage).collect();
    let ir = programm.and_then(|mut programm| {
        typen::pruefen(&mut programm, wb)?;
        Ok(mit_linken(&programm, irgen::erzeugen_debug(&programm, wb, &ablagen)))
    });
    (quellen, ir)
}

/// Wo eine Datei des Programms liegt: ihr Name und ihr Ordner, beide ganz ausgeschrieben, damit
/// der Debugger sie findet, egal von wo er gestartet wird. Was es nicht als Datei gibt (die
/// eingebaute Bibliothek, ein Programm von der Eingabe), hat keine Ablage.
fn ablage(quelle: &Quelle) -> crate::debug::Ablage {
    let pfad = std::path::absolute(&quelle.name).ok()?;
    if !pfad.is_file() {
        return None;
    }
    let name = pfad.file_name()?.to_string_lossy().into_owned();
    let ordner = pfad.parent()?.to_string_lossy().into_owned();
    Some((name, ordner))
}

/// Wie [`uebersetze`], aber für `oida test`: Das Programm lässt statt seines Hauptprogramms
/// seine Tests laufen. Dazu kommt zurück, wie viele es sind.
pub fn uebersetze_tests(
    pfad: Option<&Path>,
    quelltext: &str,
    wb: &Woerterbuch,
) -> (Vec<Quelle>, Result<(String, usize), Vec<Fehler>>) {
    let (quellen, programm) = lade(pfad, quelltext, wb);
    let ir = programm.and_then(|mut programm| {
        typen::pruefen(&mut programm, wb)?;
        Ok((mit_linken(&programm, irgen::erzeugen_tests(&programm, wb)), programm.test_laeufe.len()))
    });
    (quellen, ir)
}

/// Wie [`uebersetze`], für ein Programm, das in keiner Datei steht.
pub fn zu_ir(quelltext: &str, wb: &Woerterbuch) -> Result<String, Vec<Fehler>> {
    uebersetze(None, quelltext, wb).1
}

/// Sucht das Wörterbuch:
/// 1. die Datei, die mit `--woerterbuch` angegeben wurde,
/// 2. die Datei aus der Umgebungsvariable `OIDA_WOERTERBUCH`,
/// 3. `woerterbuch.txt` neben der `oida.exe` oder bis zu zwei Ordner darüber
///    (so findet `target/debug/oida.exe` die Datei im Projektordner),
/// 4. das eingebaute Wörterbuch.
pub fn lade_woerterbuch(angabe: Option<&Path>) -> Result<Woerterbuch, String> {
    let aus_umgebung = env::var_os("OIDA_WOERTERBUCH").filter(|w| !w.is_empty()).map(PathBuf::from);
    let datei = match angabe.map(Path::to_path_buf).or(aus_umgebung) {
        Some(datei) => Some(datei),
        None => neben_dem_compiler(),
    };
    let Some(datei) = datei else { return Ok(Woerterbuch::eingebaut()) };
    let name = datei.display().to_string();
    let inhalt = fs::read_to_string(&datei)
        .map_err(|e| format!("Des Wörterbuch {name} kaun i ned lesn: {e}"))?;
    Woerterbuch::laden(&inhalt, &name).map_err(|e| format!("Im Wörterbuch passt wos ned.\n{e}"))
}

fn neben_dem_compiler() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let mut ordner = exe.parent()?;
    for _ in 0..3 {
        let datei = ordner.join("woerterbuch.txt");
        if datei.is_file() {
            return Some(datei);
        }
        ordner = ordner.parent()?;
    }
    None
}

/// Sucht `clang`. Unter Windows das aus llvm-mingw:
/// 1. Umgebungsvariable `OIDA_CLANG`,
/// 2. `x86_64-w64-mingw32-clang` im PATH,
/// 3. `%LOCALAPPDATA%\Programs\llvm-mingw\bin\clang.exe` (dorthin legt es der Installer),
/// 4. `clang` im PATH.
#[cfg(windows)]
pub fn finde_clang() -> Result<PathBuf, String> {
    if let Some(pfad) = clang_aus_umgebung() {
        return pfad;
    }
    if let Some(pfad) = im_pfad("x86_64-w64-mingw32-clang.exe") {
        return Ok(pfad);
    }
    if let Some(lokal) = env::var_os("LOCALAPPDATA") {
        let pfad = PathBuf::from(lokal).join("Programs").join("llvm-mingw").join("bin").join("clang.exe");
        if pfad.is_file() {
            return Ok(pfad);
        }
    }
    if let Some(pfad) = im_pfad("clang.exe") {
        return Ok(pfad);
    }
    Err("I find ka clang. Installier llvm-mingw (https://github.com/mstorsjo/llvm-mingw/releases, \
         de Datei mit ucrt-x86_64) und gib den bin-Ordner in den PATH, \
         oda setz OIDA_CLANG auf de clang.exe."
        .to_string())
}

/// Sucht `clang`. Unter Linux das vom System:
/// 1. Umgebungsvariable `OIDA_CLANG`,
/// 2. `clang` im PATH,
/// 3. das neueste `clang-<nummer>` im PATH (manche Systeme haben nur so eines).
#[cfg(not(windows))]
pub fn finde_clang() -> Result<PathBuf, String> {
    if let Some(pfad) = clang_aus_umgebung() {
        return pfad;
    }
    if let Some(pfad) = im_pfad("clang") {
        return Ok(pfad);
    }
    let mut nummeriert: Vec<(u32, PathBuf)> = Vec::new();
    for ordner in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        for eintrag in fs::read_dir(ordner).into_iter().flatten().flatten() {
            let name = eintrag.file_name().to_string_lossy().into_owned();
            if let Some(nummer) = name.strip_prefix("clang-").and_then(|n| n.parse::<u32>().ok()) {
                nummeriert.push((nummer, eintrag.path()));
            }
        }
    }
    nummeriert.sort();
    if let Some((_, pfad)) = nummeriert.pop() {
        return Ok(pfad);
    }
    Err("I find ka clang. Installier's mit da Paketverwoitung, zum Beispü: sudo apt install clang \
         (Ubuntu, Debian), sudo dnf install clang (Fedora), sudo pacman -S clang (Arch). \
         Oda setz OIDA_CLANG auf des Programm."
        .to_string())
}

/// `OIDA_CLANG` geht vor allem anderen; zeigt es ins Leere, ist das ein Fehler.
fn clang_aus_umgebung() -> Option<Result<PathBuf, String>> {
    let pfad = PathBuf::from(env::var_os("OIDA_CLANG").filter(|w| !w.is_empty())?);
    Some(if pfad.is_file() { Ok(pfad) } else { Err(format!("OIDA_CLANG zagt auf {}, oba do is nix.", pfad.display())) })
}

fn im_pfad(name: &str) -> Option<PathBuf> {
    let pfad = env::var_os("PATH")?;
    env::split_paths(&pfad).map(|ordner| ordner.join(name)).find(|datei| datei.is_file())
}

/// Sucht `lldb-dap`: das Programm, über das ein Editor mit dem Debugger lldb redet
/// (`oida --debugger` gibt den Pfad aus; so findet ihn die VS-Code-Erweiterung).
/// 1. Umgebungsvariable `OIDA_LLDB_DAP`,
/// 2. neben `clang` (bei llvm-mingw liegt es dort; unter Linux auch dort, wohin `clang` zeigt),
/// 3. `lldb-dap` im PATH, dann das neueste `lldb-dap-<nummer>` im PATH.
pub fn finde_debugger() -> Result<PathBuf, String> {
    if let Some(gesetzt) = env::var_os("OIDA_LLDB_DAP").filter(|w| !w.is_empty()) {
        let pfad = PathBuf::from(gesetzt);
        return if pfad.is_file() { Ok(pfad) } else { Err(format!("OIDA_LLDB_DAP zagt auf {}, oba do is nix.", pfad.display())) };
    }
    let name = format!("lldb-dap{}", env::consts::EXE_SUFFIX);
    if let Ok(clang) = finde_clang() {
        // clang ist unter Linux oft nur ein Verweis (/usr/bin/clang -> /usr/lib/llvm-21/bin/clang).
        for ort in [Some(clang.clone()), fs::canonicalize(&clang).ok()].into_iter().flatten() {
            if let Some(pfad) = ort.parent().map(|ordner| ordner.join(&name)).filter(|p| p.is_file()) {
                return Ok(pfad);
            }
        }
    }
    if let Some(pfad) = im_pfad(&name) {
        return Ok(pfad);
    }
    let mut nummeriert: Vec<(u32, PathBuf)> = Vec::new();
    for ordner in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        for eintrag in fs::read_dir(ordner).into_iter().flatten().flatten() {
            let datei = eintrag.file_name().to_string_lossy().into_owned();
            if let Some(nummer) = datei.strip_prefix("lldb-dap-").and_then(|n| n.parse::<u32>().ok()) {
                nummeriert.push((nummer, eintrag.path()));
            }
        }
    }
    nummeriert.sort();
    if let Some((_, pfad)) = nummeriert.pop() {
        return Ok(pfad);
    }
    Err(if cfg!(windows) {
        "I find kan Debugger (lldb-dap.exe). Bei llvm-mingw is er dabei, im bin-Ordner neben clang.exe; \
         oda setz OIDA_LLDB_DAP auf de lldb-dap.exe."
            .to_string()
    } else {
        "I find kan Debugger (lldb-dap). Installier'n mit da Paketverwoitung, zum Beispü: sudo apt install lldb \
         (Ubuntu, Debian), sudo dnf install lldb (Fedora), sudo pacman -S lldb (Arch). \
         Oda setz OIDA_LLDB_DAP auf des Programm."
            .to_string()
    })
}

/// Wo der Compiler seine eigenen Dateien ablegt (die Laufzeitbibliothek, das IR
/// für clang). Unter Windows hat jeder seinen eigenen Temp-Ordner. Unter Linux
/// teilen sich alle `/tmp`; dort nimmt jeder Benutzer seinen eigenen Ordner,
/// damit keiner dem anderen im Weg steht.
fn arbeits_ablage() -> PathBuf {
    if cfg!(windows) {
        return env::temp_dir().join("oida");
    }
    let gesetzt = |name: &str| env::var_os(name).filter(|w| !w.is_empty()).map(PathBuf::from);
    match gesetzt("XDG_CACHE_HOME").or_else(|| gesetzt("HOME").map(|daheim| daheim.join(".cache"))) {
        Some(ablage) => ablage.join("oida"),
        None => env::temp_dir().join(format!("oida-{}", env::var("USER").unwrap_or_default())),
    }
}

/// Legt einen Teil der mitgelieferten Bibliothek als Datei ab (einmal pro Version) und gibt
/// zurück, wo er liegt: Dorthin springt ein Editor, wenn jemand wissen will, wo `summe` herkommt.
pub fn bibliothek_datei(teil: &str) -> Option<PathBuf> {
    let (_, text) = BIBLIOTHEK.iter().find(|(name, _)| *name == teil)?;
    let ordner = arbeits_ablage().join(format!("bibliothek-{}", env!("CARGO_PKG_VERSION")));
    let datei = ordner.join(format!("{teil}.oida"));
    if fs::read_to_string(&datei).is_ok_and(|da| da == *text) {
        return Some(datei);
    }
    fs::create_dir_all(&ordner).ok()?;
    let vorlaeufig = ordner.join(format!("{teil}.{}.tmp", eindeutig()));
    fs::write(&vorlaeufig, text).ok()?;
    if fs::rename(&vorlaeufig, &datei).is_err() {
        let _ = fs::remove_file(&vorlaeufig);
    }
    datei.is_file().then_some(datei)
}

/// Legt die eingebaute Laufzeitbibliothek als Datei ab (einmal pro Version)
/// und gibt zurück, wo sie liegt.
fn laufzeit_datei() -> Result<PathBuf, String> {
    let ordner = arbeits_ablage();
    let ziel = ordner.join(format!("oida-laufzeit-{LAUFZEIT_KENNUNG}.a"));
    if ziel.metadata().map(|m| m.len() == LAUFZEIT.len() as u64).unwrap_or(false) {
        return Ok(ziel);
    }
    let fehler = |e: std::io::Error| format!("I kaun de Laufzeitbibliothek ned oblegn ({}): {e}", ziel.display());
    fs::create_dir_all(&ordner).map_err(fehler)?;
    // Erst unter einem eigenen Namen schreiben und dann umbenennen, damit zwei
    // Compiler gleichzeitig einander keine halbe Datei unterschieben.
    let vorlaeufig = ordner.join(format!("oida-laufzeit-{LAUFZEIT_KENNUNG}.{}.tmp", eindeutig()));
    fs::write(&vorlaeufig, LAUFZEIT).map_err(fehler)?;
    if fs::rename(&vorlaeufig, &ziel).is_err() {
        let _ = fs::remove_file(&vorlaeufig);
        if !ziel.is_file() {
            return Err(format!("I kaun de Laufzeitbibliothek ned oblegn: {}", ziel.display()));
        }
    }
    Ok(ziel)
}

fn eindeutig() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{}-{nanos}", std::process::id())
}

/// Eine Bibliothek, die der Linker unter ihrem Namen nicht findet, die aber am System liegt:
///
///  - unter Windows eine DLL von Windows selbst (zum Beispiel `winsqlite3`), zu der `clang`
///    nichts zum Linken mitbringt: Dann nimmt der Linker die DLL selbst;
///  - unter Linux eine Bibliothek, von der nur die Fassung mit Nummer installiert ist
///    (`libsqlite3.so.0`, ohne das Paket für Entwickler): Dann die.
fn system_dll(clang: &Path, angabe: &str) -> String {
    let Some(name) = angabe.strip_prefix("-l") else { return angabe.to_string() };
    if cfg!(windows) {
        let bei_clang = clang.parent().and_then(Path::parent).map(|wurzel| wurzel.join("x86_64-w64-mingw32").join("lib"));
        let hat_clang = bei_clang.is_some_and(|ordner| {
            [format!("lib{name}.a"), format!("lib{name}.dll.a"), format!("{name}.lib")].iter().any(|datei| ordner.join(datei).is_file())
        });
        let dll = env::var_os("SystemRoot").map(|wurzel| PathBuf::from(wurzel).join("System32").join(format!("{name}.dll")));
        return match dll {
            Some(dll) if !hat_clang && dll.is_file() => dll.display().to_string(),
            _ => angabe.to_string(),
        };
    }
    // Unter macOS findet der Linker die Bibliotheken des Systems selbst (im SDK von Xcode).
    if cfg!(target_os = "macos") {
        return angabe.to_string();
    }
    let ordner = ["/usr/lib/x86_64-linux-gnu", "/lib/x86_64-linux-gnu", "/usr/lib64", "/usr/lib", "/usr/local/lib"];
    let da = |datei: &str| ordner.iter().any(|o| Path::new(o).join(datei).exists());
    if da(&format!("lib{name}.so")) || da(&format!("lib{name}.a")) {
        return angabe.to_string();
    }
    let vorn = format!("lib{name}.so.");
    let mut mit_nummer: Vec<PathBuf> = ordner
        .iter()
        .filter_map(|o| fs::read_dir(o).ok())
        .flat_map(|inhalt| inhalt.flatten().map(|eintrag| eintrag.path()))
        .filter(|pfad| pfad.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&vorn)))
        .collect();
    // Die kürzeste zuerst: libsqlite3.so.0 vor libsqlite3.so.0.8.6.
    mit_nummer.sort_by_key(|pfad| pfad.as_os_str().len());
    mit_nummer.first().map_or_else(|| angabe.to_string(), |pfad| pfad.display().to_string())
}

/// Übersetzt LLVM-IR mit `clang` und linkt die Laufzeitbibliothek dazu.
pub fn baue_exe(ir: &str, ausgabe: &Path, optimieren: bool) -> Result<(), String> {
    baue(ir, ausgabe, optimieren, false)
}

/// Wie [`baue_exe`], für den Debugger: ohne Optimierung (sonst passen Befehle und Zeilen nicht
/// mehr zusammen), und was der Debugger braucht, bleibt im Programm.
pub fn baue_exe_debug(ir: &str, ausgabe: &Path) -> Result<(), String> {
    baue(ir, ausgabe, false, true)
}

fn baue(ir: &str, ausgabe: &Path, optimieren: bool, debug: bool) -> Result<(), String> {
    // Sonst scheitert erst der Linker, und das sähe aus wie ein Fehler im Compiler.
    if let Some(ordner) = ausgabe.parent().filter(|o| !o.as_os_str().is_empty() && !o.is_dir()) {
        return Err(format!("Den Ordner {} gibt's ned: Durt kaun i des Programm ned hinlegn.", ordner.display()));
    }
    let clang = finde_clang()?;
    let laufzeit = laufzeit_datei()?;
    let uhr = Instant::now();
    let mut zeit = Bauzeit { teile: 1, ..Bauzeit::default() };

    // Was das Programm VON DRAUSSN dazubaut: Dateien (auch .c) und Bibliotheken für den Linker.
    let dazu: Vec<&str> = ir.lines().map_while(|zeile| zeile.strip_prefix(LINK_ZEILE)).collect();
    let mit_c = !dazu.is_empty();
    // Nur Bibliotheken (mit Namen angegeben), keine eigenen Dateien?
    let nur_bibliotheken = dazu.iter().all(|angabe| angabe.is_empty() || angabe.starts_with("-l"));
    let dazu: Vec<String> = dazu.iter().filter(|angabe| !angabe.is_empty()).map(|angabe| system_dll(&clang, angabe)).collect();
    let (dateien, bibliotheken): (Vec<&str>, Vec<&str>) = dazu.iter().map(String::as_str).partition(|angabe| !angabe.starts_with("-l"));
    let stufe = if optimieren { "-O2" } else { "-O0" };
    let kennung = clang_kennung(&clang);
    let merken = speicher_an();

    // Dasselbe Programm, derselbe clang, dieselbe Laufzeit: Dann liegt das Ergebnis schon da.
    // (Nicht, wenn Dateien von draußen dazukommen: Die können sich ändern, ohne dass man es am IR
    // sieht. Bibliotheken des Systems schon: Welche es sind, gehört zum Namen.)
    let fertiges = (merken && nur_bibliotheken).then(|| {
        let art = if debug { "debug" } else { "gewöhnlich" };
        let dazu = dazu.join(" ");
        speicher_ordner().join(format!("{}.prog", schluessel(&["programm", ir, stufe, art, &dazu, &kennung, LAUFZEIT_KENNUNG, irgen::ZIEL])))
    });
    if let Some(datei) = &fertiges {
        if datei.is_file() {
            match hinlegen(datei, ausgabe) {
                Ok(()) => {
                    beruehren(datei);
                    zeit.fertig_gefunden = true;
                    zeit.uebersetzen = uhr.elapsed();
                    *sperre_bauzeit() = Some(zeit);
                    return Ok(());
                }
                Err(fehler) => zeit.hinweis = Some(format!("des fertige Programm woa im Zwischnspeicha, losst si oba ned hinlegn: {fehler}")),
            }
        }
    }

    let kerne = std::thread::available_parallelism().map_or(1, |kerne| kerne.get());
    let gewuenscht = env::var("OIDA_TEILE").ok().and_then(|wert| wert.trim().parse::<usize>().ok());
    // Geteilt wird nur, wo optimiert wird: Ohne Optimierung ist clang ohnehin gleich fertig, und
    // der Debugger will das Programm in einem Stück.
    let stueck = if optimieren && !debug { teilen::stueck_fuer(ir, kerne, gewuenscht) } else { 0 };
    let zerlegt = teilen::zerlege(ir, stueck);
    let teile = zerlegt.len();
    zeit.teile = teile;
    let ablage = arbeits_ablage();
    let marke = eindeutig();
    // Was nach dem Bauen wieder wegkommt.
    let mut weg: Vec<PathBuf> = Vec::new();
    let aufgeregt = |fehler: &[u8]| {
        format!("clang hot si aufgregt. Des is a Fehler im OIDA-Compiler, ned in deim Programm:\n{}", String::from_utf8_lossy(fehler))
    };

    // Die Teile des Programms: als IR (ein Teil: clang übersetzt und linkt in einem Zug) oder als
    // fertig übersetzte Stücke, jedes von einem eigenen clang, alle zugleich.
    let mut stuecke: Vec<PathBuf> = Vec::new();
    let ergebnis = if teile <= 1 {
        let ir_datei = ablage.join(format!("oida-{marke}.ll"));
        fs::write(&ir_datei, ir).map_err(|e| format!("I kaun {} ned schreibn: {e}", ir_datei.display()))?;
        weg.push(ir_datei.clone());
        stuecke.push(ir_datei);
        Ok(())
    } else {
        let mut laufend = Vec::new();
        let mut gestartet = Ok(());
        for (nummer, text) in zerlegt.iter().enumerate() {
            let gemerkt = speicher_ordner().join(format!("{}.o", schluessel(&["teil", text, stufe, &kennung, irgen::ZIEL])));
            if merken && gemerkt.is_file() {
                beruehren(&gemerkt);
                zeit.teile_gefunden += 1;
                stuecke.push(gemerkt);
                continue;
            }
            let ir_datei = ablage.join(format!("oida-{marke}-{nummer}.ll"));
            let stueck = ablage.join(format!("oida-{marke}-{nummer}.o"));
            weg.push(ir_datei.clone());
            if let Err(e) = fs::write(&ir_datei, text) {
                gestartet = Err(format!("I kaun {} ned schreibn: {e}", ir_datei.display()));
                break;
            }
            match Command::new(&clang).arg(format!("--target={}", irgen::ZIEL)).arg(stufe).arg("-c").arg(&ir_datei).arg("-o").arg(&stueck).output_spaeter() {
                Ok(kind) => laufend.push((kind, stueck.clone(), gemerkt)),
                Err(e) => {
                    gestartet = Err(format!("I kaun {} ned startn: {e}", clang.display()));
                    break;
                }
            }
            stuecke.push(stueck);
        }
        // Auf alle warten, auch wenn einer scheitert: Sonst bleiben Prozesse und Dateien übrig.
        let mut ergebnis = gestartet;
        for (kind, stueck, gemerkt) in laufend {
            match kind.wait_with_output() {
                Ok(fertig) if fertig.status.success() => {
                    // In den Zwischenspeicher: erst fertig schreiben, dann umbenennen. Gelingt das
                    // nicht (ein zweiter Compiler war schneller), bleibt das Stück, wo es ist.
                    if merken && fs::create_dir_all(speicher_ordner()).is_ok() && fs::rename(&stueck, &gemerkt).is_ok() {
                        zeit.gemerkt = true;
                        for platz in stuecke.iter_mut().filter(|platz| **platz == stueck) {
                            *platz = gemerkt.clone();
                        }
                    } else {
                        weg.push(stueck);
                    }
                }
                Ok(fertig) => {
                    weg.push(stueck);
                    ergebnis = ergebnis.and(Err(aufgeregt(&fertig.stderr)));
                }
                Err(e) => {
                    weg.push(stueck);
                    ergebnis = ergebnis.and(Err(format!("I kaun {} ned startn: {e}", clang.display())));
                }
            }
        }
        ergebnis
    };
    zeit.uebersetzen = uhr.elapsed();
    let uhr = Instant::now();

    let ergebnis = ergebnis.and_then(|()| {
        Command::new(&clang)
            .arg(format!("--target={}", irgen::ZIEL))
            .arg(stufe)
            .args(&stuecke)
            .args(&dateien)
            .arg(&laufzeit)
            .arg("-o")
            .arg(ausgabe)
            // Unter Windows alles in die .exe hinein, damit sie ohne zusätzliche DLLs läuft.
            // Unter Linux bleibt die C-Bibliothek des Systems draußen, wie bei jedem anderen Programm.
            .args(if cfg!(windows) { &["-static"][..] } else { &[][..] })
            // Was vom Programm nicht gebraucht wird, fliegt raus (für den Debugger bleiben die Namen drin).
            // (Der Linker von macOS sagt dazu -dead_strip und kennt -s nicht.)
            .args(match (debug, cfg!(target_os = "macos")) {
                (true, false) => &["-g", "-Wl,--gc-sections"][..],
                (false, false) => &["-Wl,--gc-sections", "-Wl,-s"][..],
                (true, true) => &["-g", "-Wl,-dead_strip"][..],
                (false, true) => &["-Wl,-dead_strip"][..],
            })
            // Eine Bibliothek von draußen darf auch unter Windows eine DLL sein.
            .args(if cfg!(windows) && !bibliotheken.is_empty() { &["-Wl,-Bdynamic"][..] } else { &[][..] })
            .args(&bibliotheken)
            .args(if cfg!(windows) && !bibliotheken.is_empty() { &["-Wl,-Bstatic"][..] } else { &[][..] })
            .args(SYSTEM_BIBLIOTHEKEN)
            .output()
            .map_err(|e| format!("I kaun {} ned startn: {e}", clang.display()))
    });
    for datei in &weg {
        let _ = fs::remove_file(datei);
    }
    let ergebnis = ergebnis?;
    if !ergebnis.status.success() && mit_c {
        // Mit etwas von draußen kann es am Programm liegen: ein Name, den es dort nicht gibt,
        // eine Bibliothek, die fehlt, ein Fehler in der .c-Datei.
        return Err(format!(
            "Beim Zammbaun mit dem, wos VON DRAUSSN kummt, is wos schiefgaunga (a Nom, den's durt ned gibt, a Bibliothek, de föht, a Fehler in da .c-Datei?). Des sogt clang dazua:\n{}",
            String::from_utf8_lossy(&ergebnis.stderr)
        ));
    }
    if !ergebnis.status.success() {
        return Err(aufgeregt(&ergebnis.stderr));
    }
    if teile <= 1 {
        // Ein Teil: clang hat in einem Zug übersetzt und gelinkt.
        zeit.uebersetzen += uhr.elapsed();
    } else {
        zeit.linken = uhr.elapsed();
    }
    // Das fertige Programm merken: Beim nächsten Mal ohne Änderung ist es gleich da.
    if let Some(datei) = &fertiges {
        let vorlaeufig = datei.with_extension(format!("{marke}.tmp"));
        let gemerkt = fs::create_dir_all(speicher_ordner()).and_then(|()| fs::copy(ausgabe, &vorlaeufig)).and_then(|_| fs::rename(&vorlaeufig, datei));
        match gemerkt {
            Ok(()) => zeit.gemerkt = true,
            Err(fehler) => {
                let _ = fs::remove_file(&vorlaeufig);
                zeit.hinweis = Some(format!("des fertige Programm losst si ned in Zwischnspeicha legn: {fehler}"));
            }
        }
    }
    if zeit.gemerkt {
        speicher_aufraeumen();
    }
    *sperre_bauzeit() = Some(zeit);
    Ok(())
}

/// Ein gestarteter Prozess, dessen Ausgabe später abgeholt wird.
trait Spaeter {
    fn output_spaeter(&mut self) -> std::io::Result<std::process::Child>;
}

impl Spaeter for Command {
    fn output_spaeter(&mut self) -> std::io::Result<std::process::Child> {
        self.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
    }
}

// ------------------------------------------------------------- Zwischenspeicher
//
// Was clang einmal übersetzt hat, hebt der Compiler auf: jedes Stück eines geteilten Programms
// und jedes fertige Programm, unter einem Namen, der aus allem errechnet ist, wovon das Ergebnis
// abhängt (dem IR, der Stufe der Optimierung, dem clang, der Laufzeit). Ändert sich davon
// irgendetwas, ist es ein anderer Name. Ein falscher Treffer ist so nicht möglich; im
// schlimmsten Fall wird etwas noch einmal übersetzt.

/// Wie lang das letzte Bauen gedauert hat und was dabei aus dem Zwischenspeicher kam (für `--zeit`).
#[derive(Default, Clone, Debug)]
pub struct Bauzeit {
    /// In so viele Teile wurde das Programm zerlegt (1: gar nicht).
    pub teile: usize,
    /// So viele Teile davon lagen schon übersetzt da.
    pub teile_gefunden: usize,
    /// Das ganze Programm lag schon fertig da.
    pub fertig_gefunden: bool,
    /// Bei diesem Bauen ist etwas Neues in den Zwischenspeicher gekommen.
    pub gemerkt: bool,
    /// Was mit dem Zwischenspeicher nicht geklappt hat (das Programm ist trotzdem fertig).
    pub hinweis: Option<String>,
    pub uebersetzen: Duration,
    pub linken: Duration,
}

static BAUZEIT: Mutex<Option<Bauzeit>> = Mutex::new(None);
static OHNE_SPEICHER: AtomicBool = AtomicBool::new(false);

fn sperre_bauzeit() -> std::sync::MutexGuard<'static, Option<Bauzeit>> {
    BAUZEIT.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner())
}

/// Was beim letzten [`baue_exe`] geschehen ist.
pub fn bauzeit() -> Option<Bauzeit> {
    sperre_bauzeit().clone()
}

/// `--frisch`: nichts aus dem Zwischenspeicher nehmen und nichts hineinlegen.
pub fn ohne_zwischenspeicher() {
    OHNE_SPEICHER.store(true, Ordering::Relaxed);
}

fn speicher_an() -> bool {
    let aus = env::var("OIDA_ZWISCHENSPEICHER").is_ok_and(|wert| matches!(wert.trim().to_lowercase().as_str(), "aus" | "0" | "na"));
    !aus && !OHNE_SPEICHER.load(Ordering::Relaxed)
}

fn speicher_ordner() -> PathBuf {
    arbeits_ablage().join("zwischenspeicher")
}

/// Der Name für etwas, das von genau diesen Angaben abhängt.
fn schluessel(angaben: &[&str]) -> String {
    let mut summe = crate::sha256::Sha256::neu();
    for angabe in angaben {
        // Die Länge davor: So ergeben "ab" + "c" und "a" + "bc" nicht dasselbe.
        summe.dazu(&(angabe.len() as u64).to_le_bytes());
        summe.dazu(angabe.as_bytes());
    }
    summe.fertig()
}

/// Woran man einen clang wiedererkennt: wo er liegt, wie groß er ist, von wann er ist.
fn clang_kennung(clang: &Path) -> String {
    let angaben = fs::metadata(clang).ok();
    let groesse = angaben.as_ref().map_or(0, |a| a.len());
    let von = angaben.and_then(|a| a.modified().ok()).and_then(|zeit| zeit.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    format!("{}|{groesse}|{von}|{}", clang.display(), env!("CARGO_PKG_VERSION"))
}

/// Legt eine Datei aus dem Zwischenspeicher an ihren Platz: als neue Datei daneben, die dann den
/// Namen bekommt. Das geht auch, wenn dort ein Programm liegt, das gerade noch gelaufen ist (so
/// eine Datei lässt sich unter Linux nicht immer überschreiben: "Text file busy"). Geht das
/// Umbenennen nicht, wird doch überschrieben.
fn hinlegen(von: &Path, nach: &Path) -> std::io::Result<()> {
    let mut daneben = nach.as_os_str().to_owned();
    daneben.push(format!(".{}.tmp", eindeutig()));
    let daneben = PathBuf::from(daneben);
    let gelegt = fs::copy(von, &daneben).and_then(|_| fs::rename(&daneben, nach));
    if gelegt.is_err() {
        let _ = fs::remove_file(&daneben);
        return fs::copy(von, nach).map(|_| ());
    }
    gelegt
}

/// Merkt an einer Datei im Zwischenspeicher, dass sie gerade gebraucht wurde.
fn beruehren(datei: &Path) {
    if let Ok(offen) = fs::File::options().write(true).open(datei) {
        let _ = offen.set_modified(SystemTime::now());
    }
}

/// So groß darf der Zwischenspeicher werden; ist er größer, kommt weg, was am längsten nicht gebraucht wurde.
const SPEICHER_HOECHSTENS: u64 = 256 * 1024 * 1024;

fn speicher_aufraeumen() {
    let Ok(inhalt) = fs::read_dir(speicher_ordner()) else { return };
    let mut dateien: Vec<(SystemTime, u64, PathBuf)> = inhalt
        .flatten()
        .filter_map(|eintrag| {
            let angaben = eintrag.metadata().ok()?;
            angaben.is_file().then(|| (angaben.modified().unwrap_or(UNIX_EPOCH), angaben.len(), eintrag.path()))
        })
        .collect();
    let mut summe: u64 = dateien.iter().map(|datei| datei.1).sum();
    if summe <= SPEICHER_HOECHSTENS {
        return;
    }
    // Die ältesten zuerst, bis ein Viertel wieder frei ist.
    dateien.sort();
    for (_, groesse, datei) in dateien {
        if summe <= SPEICHER_HOECHSTENS / 4 * 3 {
            break;
        }
        if fs::remove_file(&datei).is_ok() {
            summe -= groesse;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_bibliothek_laesst_sich_ganz_uebersetzen() {
        // Jeder Teil für sich und alle zusammen: keine Fehler, keine doppelten Namen.
        let wb = Woerterbuch::eingebaut();
        let mut alle = String::new();
        for (teil, _) in BIBLIOTHEK {
            let quelltext = format!("BRAUCH {teil} OIDA\n");
            zu_ir(&quelltext, &wb).unwrap_or_else(|f| panic!("{teil}: {f:?}"));
            alle.push_str(&quelltext);
        }
        zu_ir(&alle, &wb).unwrap_or_else(|f| panic!("alle zusammen: {f:?}"));
    }

    #[test]
    fn die_bibliothek_geht_auch_mit_eigenem_woerterbuch() {
        // Wer WENN zu FOIS macht, kann die Bibliothek trotzdem verwenden: Sie
        // wird mit den Wörtern gelesen, mit denen sie geschrieben ist.
        let eigenes = crate::woerterbuch::EINGEBAUT.replace("IF        = WENN, WAUN", "IF        = FOIS");
        let wb = Woerterbuch::laden(&eigenes, "test").unwrap();
        let ir = zu_ir("BRAUCH listen OIDA\nFOIS summe([1, 2]) > 2 DAUN\n SCHREIB(1) OIDA\nPASST SCHO", &wb);
        assert!(ir.is_ok(), "{:?}", ir.err());
        assert!(zu_ir("WENN WOAHR DAUN\nPASST SCHO", &wb).is_err());
    }

    #[test]
    fn jede_datei_zaehlt_nur_einmal() {
        let wb = Woerterbuch::eingebaut();
        let (quellen, programm) = lade(None, "BRAUCH listen OIDA\nBRAUCH texte OIDA\nBRAUCH listen OIDA", &wb);
        assert!(programm.is_ok());
        let namen: Vec<&str> = quellen.iter().map(|q| q.name.as_str()).collect();
        assert_eq!(namen, vec!["<eingabe>", "bibliothek/listen.oida", "bibliothek/texte.oida"]);
        // Die Stellen aus der Bibliothek tragen die Nummer ihrer Datei.
        let programm = programm.unwrap();
        assert!(programm.funktionen.iter().any(|f| f.name == "summe" && f.pos.datei == 1));
        assert!(programm.funktionen.iter().any(|f| f.name == "verbind" && f.pos.datei == 2));
    }

    #[test]
    fn c_funktionen_im_eigenen_programm() {
        let wb = Woerterbuch::eingebaut();
        let ir = zu_ir(
            "BRAUCH VON DRAUSSN \"sqlite3\" OIDA\nBRAUCH VON DRAUSSN \"sqlite3\" OIDA\n\
             FUNKTIAUN c_abs(x ZOI32) GIBT ZRUCK ZOI32 VON DRAUSSN \"abs\" OIDA\n\
             FUNKTIAUN laung(t KETTN, wo ZEIGA, f KOMMAZOI32, j JONA) GIBT ZRUCK ZEIGA VON DRAUSSN \"c_laung\" OIDA\n\
             FUNKTIAUN umgebung(nam KETTN) GIBT ZRUCK VIELLEICHT KETTN VON DRAUSSN \"getenv\" OIDA\n\
             FUNKTIAUN nam() GIBT ZRUCK KETTN VON DRAUSSN \"c_nam\" OIDA\n\
             FUNKTIAUN winkl2(y KOMMAZOI, x KOMMAZOI) GIBT ZRUCK KOMMAZOI VON DRAUSSN \"atan2\" OIDA\n\
             SCHREIB(c_abs(-1), laung(\"a\", 0, 1.5, WOAHR), umgebung(\"X\") ODA HOID \"\", nam(), winkl2(1, 2)) OIDA",
            &wb,
        )
        .unwrap_or_else(|f| panic!("{f:?}"));
        // Was dazugebaut wird, steht ganz oben, jedes einmal.
        assert!(ir.starts_with("; oida-linken: -lsqlite3\n") && ir.matches("; oida-linken: ").count() == 1, "{}", &ir[..200]);
        // Die C-Funktionen mit den Typen von C; atan2 hat OIDA schon selbst angesagt.
        assert!(ir.contains("declare i32 @abs(i32)"), "{ir}");
        assert!(ir.contains("declare ptr @c_laung(ptr, ptr, float, i1 zeroext)"), "{ir}");
        assert!(ir.contains("declare ptr @getenv(ptr)") && ir.contains("declare ptr @c_nam()"), "{ir}");
        assert_eq!(ir.matches("declare double @atan2(double, double)").count(), 1, "{ir}");
        // Davor und danach wird umgewandelt; die Kopie eines Texts wird wieder freigegeben.
        let funktion = |name: &str| {
            // Die Stelle, an der die Funktion steht (nicht eine, an der sie aufgerufen wird).
            let anfang = ir
                .match_indices(&format!("@\"oida.f.{name}\"("))
                .map(|(stelle, _)| stelle)
                .find(|stelle| ir[..*stelle].rsplit('\n').next().is_some_and(|zeile| zeile.starts_with("define")))
                .unwrap_or_else(|| panic!("{name} fehlt:\n{ir}"));
            ir[anfang..anfang + ir[anfang..].find("\n}").unwrap()].to_string()
        };
        let c_abs = funktion("c_abs");
        assert!(c_abs.contains("%c0 = trunc i64 %p0 to i32") && c_abs.contains("%roh = call i32 @abs(i32 %c0)"), "{c_abs}");
        assert!(c_abs.contains("%r = sext i32 %roh to i64"), "{c_abs}");
        let laung = funktion("laung");
        assert!(laung.contains("%c0 = call ptr @oida_c_text(ptr %p0)") && laung.contains("%c1 = inttoptr i64 %p1 to ptr"), "{laung}");
        assert!(laung.contains("%c2 = fptrunc double %p2 to float") && laung.contains("i1 zeroext %p3"), "{laung}");
        assert!(laung.contains("%r = ptrtoint ptr %roh to i64") && laung.contains("call void @oida_c_frei(ptr %c0)"), "{laung}");
        assert!(funktion("umgebung").contains("%r = call ptr @oida_c_text_lesen(ptr %roh)"));
        assert!(funktion("nam").contains("%r = call ptr @oida_c_text_lesen_leer(ptr %roh)"));

        // Ohne eine Zeile BRAUCH VON DRAUSSN: Die leere Angabe sagt, dass C im Spiel ist.
        let ir = zu_ir("FUNKTIAUN c_abs(x ZOI32) GIBT ZRUCK ZOI32 VON DRAUSSN \"abs\" OIDA\nSCHREIB(c_abs(1)) OIDA", &wb).unwrap();
        assert!(ir.starts_with("; oida-linken: \n"), "{}", &ir[..60]);
        // Ein Programm ohne C hat oben nichts stehen.
        assert!(!zu_ir("SCHREIB(1) OIDA", &wb).unwrap().contains("oida-linken"));

        // Was nicht geht.
        let meldung = |quelle: &str| zu_ir(quelle, &wb).expect_err(quelle)[0].meldung.clone();
        for quelle in [
            "FUNKTIAUN a(l LISTN VON ZOI) VON DRAUSSN \"x\" OIDA",
            "FUNKTIAUN a(v VIELLEICHT KETTN) VON DRAUSSN \"x\" OIDA",
            "FUNKTIAUN a() GIBT ZRUCK VIELLEICHT ZOI VON DRAUSSN \"x\" OIDA",
            "STRUKTUR P\n x ZOI\nPASST SCHO\nFUNKTIAUN a(p P) VON DRAUSSN \"x\" OIDA",
        ] {
            assert!(meldung(quelle).starts_with("Zu ana C-Funktion (VON DRAUSSN) gehn nur ZOI, ZOI32, KOMMAZOI, KOMMAZOI32, JONA, KETTN und ZEIGA"), "{quelle}");
        }
        assert!(meldung("FUNKTIAUN a VON T(x ZOI) VON DRAUSSN \"x\" OIDA").contains("kaun ka Vurlog sei"));
        assert!(meldung("FUNKTIAUN a() VON DRAUSSN \"a-b\" OIDA").contains("kaun ka Nom von ana C-Funktion sei"));
        assert!(meldung("FUNKTIAUN a() VON DRAUSSN \"oida_text_frei\" OIDA").contains("ghörn da Laufzeit"));
        assert!(meldung("KLASSE K\n FUNKTIAUN m() VON DRAUSSN \"x\" OIDA\nPASST SCHO").starts_with("VON DRAUSSN geht ned bei ana Methode."));
        assert_eq!(meldung("BRAUCH VON DRAUSSN \"gibts_ned.c\" OIDA"), "De Datei gibts_ned.c find i ned.");
        assert!(meldung("BRAUCH VON DRAUSSN \"-Wl,x\" OIDA").contains("is ka Nom von ana Bibliothek"));
        // ZEIGA gibt es nur im Kopf einer C-Funktion. (ZOI32 ist seit v0.44 auch sonst ein Typ.)
        assert!(meldung("SOG AU x ZEIGA = 1 OIDA").contains("'ZEIGA' kenn i ned"));
    }

    #[test]
    fn was_dazugebaut_wird() {
        let nirgends = Position::default();
        let hier = SYSTEM;
        let dort = if cfg!(windows) { "linux" } else { "windows" };
        assert_eq!(link_angabe(Path::new(""), "sqlite3", nirgends).unwrap(), Some("-lsqlite3".to_string()));
        assert_eq!(link_angabe(Path::new(""), &format!("{hier}:m"), nirgends).unwrap(), Some("-lm".to_string()));
        assert_eq!(link_angabe(Path::new(""), &format!("{dort}:m"), nirgends).unwrap(), None);
        assert_eq!(link_angabe(Path::new(""), &format!("{dort}:gibts/ned.dll"), nirgends).unwrap(), None);
        // Auch macOS hat seinen Namen; unter Windows und Linux zählt so eine Zeile nicht.
        let mac = link_angabe(Path::new(""), "macos:sqlite3", nirgends).unwrap();
        assert_eq!(mac, if cfg!(target_os = "macos") { Some("-lsqlite3".to_string()) } else { None });
        // Eine Datei wird neben der Datei gesucht, in der die Zeile steht, und ganz ausgeschrieben.
        let ordner = env::temp_dir().join(format!("oida-link-{}", eindeutig()));
        fs::create_dir_all(&ordner).unwrap();
        fs::write(ordner.join("hüf.c"), "int x;").unwrap();
        let datei = link_angabe(&ordner, "hüf.c", nirgends).unwrap().unwrap();
        assert!(Path::new(&datei).is_absolute() && datei.ends_with("hüf.c"), "{datei}");
        assert!(link_angabe(&ordner, "aundas.so.3", nirgends).is_err());
        let _ = fs::remove_dir_all(&ordner);
        // Was der Linker unter dem Namen findet, bleibt ein Name.
        assert_eq!(system_dll(Path::new("clang"), "-lm"), "-lm");
        assert_eq!(system_dll(Path::new("clang"), "eine/datei.c"), "eine/datei.c");
    }
}
