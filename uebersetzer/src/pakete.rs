//! `oida hol`: Pakete holen, also Bibliotheken anderer Leute, die auf GitHub liegen.
//!
//! ```text
//! oida hol wuerfel               ein Paket aus dem Verzeichnis (siehe unten)
//! oida hol wer/wüafl             das Paket von github.com/wer/wüafl holen (die neueste Version)
//! oida hol wer/wüafl@^1.2        eine Version, die zu 1.2 passt (ab 1.2, unter 2.0)
//! oida hol wer/wüafl@v1.2        einen bestimmten Stand (Marke, Zweig oder Commit)
//! oida hol ../mei-paket          einen Ordner am eigenen Rechner als Paket nehmen
//! oida hol wer/wüafl --ois w     unter einem anderen Namen ablegen
//! oida hol                       alle Pakete aus pakete.txt wieder holen
//! oida hol --neich               ... und dabei die neueste passende Version nehmen
//! oida suach würfel              im Verzeichnis suchen
//! ```
//!
//! Ein Paket landet im Ordner `pakete/<name>` neben dem eigenen Programm und wird in
//! `pakete.txt` eingetragen, samt dem Stand, der geholt wurde, und einer Prüfsumme über seinen
//! Inhalt. Im Programm holt man es mit `BRAUCH "<name>" OIS <name> OIDA` dazu (siehe
//! [`crate::treiber::finde_brauch`]).
//!
//! Was ein Paket ist: ein Ordner, in dem `<name>.oida` oder `paket.oida` liegt. Von GitHub
//! kommt er als Archiv (`.tar.gz`); zum Laden und Auspacken werden `curl` und `tar` verwendet,
//! die bei Windows 10 und 11 und bei Linux dabei sind. Hat ein Paket selbst eine `pakete.txt`,
//! wird auch geholt, was es braucht.
//!
//! **Versionen** sind Marken (Git-Tags) wie `v1.2.0`. Welche es gibt, sagt GitHub über
//! `info/refs` (dasselbe, was `git` fragt; es braucht kein Konto und hat keine Grenze). Eine
//! Anforderung wie `^1.2` wird zur neuesten Marke, die passt; die steht dann in `pakete.txt`,
//! und `oida hol` holt beim nächsten Mal genau sie. Erst `oida hol --neich` sucht wieder die
//! neueste passende.
//!
//! **Das Verzeichnis** ist eine Liste von Paketen mit kurzen Namen, im öffentlichen Repository
//! `lelewithheart/oida-pakete` (Datei `verzeichnis.txt`). `oida hol wuerfel` schaut dort nach,
//! woher `wuerfel` kommt; in `pakete.txt` steht dann die ganze Adresse.
//!
//! Ganz oder gar nicht: Erst wird alles geholt, geprüft und bereitgelegt ([`holen`]), dann kommt
//! es an seinen Platz und in die Liste ([`einsetzen`]). Geht beim Holen etwas schief, bleibt
//! der Ordner `pakete` so, wie er war.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::sha256::Sha256;

/// Der Ordner neben dem Programm, in dem die Pakete liegen.
pub const ORDNER: &str = "pakete";
/// Die Liste der Pakete: je Zeile `name = woher [stand] sha256:prüfsumme`.
pub const LISTE: &str = "pakete.txt";
/// Wo das Verzeichnis der Pakete liegt (zum Testen: `OIDA_PAKET_VERZEICHNIS`).
pub const VERZEICHNIS: &str = "https://raw.githubusercontent.com/lelewithheart/oida-pakete/main/verzeichnis.txt";

/// Ein Eintrag in `pakete.txt`.
#[derive(Debug, Clone, PartialEq)]
struct Eintrag {
    /// Woher das Paket kommt, so wie es verlangt ist: `wer/wüafl@^1.2` oder ein Ordner.
    woher: String,
    /// Welcher Stand dazu geholt wurde (eine Marke), wenn das nicht schon in `woher` steht.
    stand: String,
    /// Die Prüfsumme über den Inhalt, als es zuletzt geholt wurde.
    summe: String,
}

/// Woher ein Paket kommt.
#[derive(Debug, Clone, PartialEq)]
enum Quelle {
    /// `wer/repo` auf GitHub, dazu der Stand oder die Version, wenn eine angegeben ist.
    Github { wer: String, repo: String, stand: Option<String> },
    /// Ein Ordner am eigenen Rechner.
    Ordner(PathBuf),
}

// -------------------------------------------------------------------- Versionen

/// Eine Version wie `1.2.3` oder `2.0.0-beta.1` (die Marke darf ein `v` davor haben).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    haupt: u64,
    neben: u64,
    flick: u64,
    /// Was hinter dem Bindestrich steht: eine Vorabversion.
    vorab: Option<String>,
}

impl Version {
    /// Liest `v1.2.3`, `1.2`, `1`, `1.2.3-beta.1`. Was keine Version ist, gibt `None`.
    fn lies(text: &str) -> Option<Version> {
        let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
        let (zahlen, vorab) = match text.split_once('-') {
            Some((zahlen, vorab)) if !vorab.is_empty() => (zahlen, Some(vorab.to_string())),
            Some(_) => return None,
            None => (text, None),
        };
        let teile: Vec<&str> = zahlen.split('.').collect();
        if teile.len() > 3 || teile.iter().any(|t| t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        let zahl = |i: usize| teile.get(i).map_or(Some(0), |t| t.parse().ok());
        Some(Version { haupt: zahl(0)?, neben: zahl(1)?, flick: zahl(2)?, vorab })
    }
}

impl Ord for Version {
    fn cmp(&self, andere: &Version) -> Ordering {
        (self.haupt, self.neben, self.flick).cmp(&(andere.haupt, andere.neben, andere.flick)).then_with(|| match (&self.vorab, &andere.vorab) {
            // Eine Vorabversion kommt vor der fertigen.
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => a.cmp(b),
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, andere: &Version) -> Option<Ordering> {
        Some(self.cmp(andere))
    }
}

/// Welche Versionen recht sind.
#[derive(Debug, Clone, PartialEq)]
enum Anforderung {
    /// `1.2.3`: genau diese.
    Genau(Version),
    /// `^1.2`: ab 1.2, bis unter 2.0 (bei `^0.3`: bis unter 0.4).
    Kompatibel(Version),
    /// `~1.2`: ab 1.2, bis unter 1.3.
    Ungefaehr(Version),
    /// `>=1.2`: ab 1.2, ganz egal wie neu.
    AbHier(Version),
    /// `*`: jede.
    Jede,
}

impl Anforderung {
    fn lies(text: &str) -> Option<Anforderung> {
        if text == "*" {
            return Some(Anforderung::Jede);
        }
        if let Some(rest) = text.strip_prefix(">=") {
            return Version::lies(rest).map(Anforderung::AbHier);
        }
        if let Some(rest) = text.strip_prefix('^') {
            return Version::lies(rest).map(Anforderung::Kompatibel);
        }
        if let Some(rest) = text.strip_prefix('~') {
            return Version::lies(rest).map(Anforderung::Ungefaehr);
        }
        Version::lies(text).map(Anforderung::Genau)
    }

    fn passt(&self, v: &Version) -> bool {
        let unten = match self {
            Anforderung::Jede => None,
            Anforderung::Genau(u) | Anforderung::Kompatibel(u) | Anforderung::Ungefaehr(u) | Anforderung::AbHier(u) => Some(u),
        };
        // Vorabversionen nur, wenn die Anforderung selbst eine nennt.
        if v.vorab.is_some() && unten.is_none_or(|u| u.vorab.is_none()) {
            return false;
        }
        match self {
            Anforderung::Jede => true,
            Anforderung::Genau(u) => v == u,
            Anforderung::AbHier(u) => v >= u,
            Anforderung::Ungefaehr(u) => v >= u && v.haupt == u.haupt && v.neben == u.neben,
            Anforderung::Kompatibel(u) => {
                v >= u
                    && if u.haupt > 0 {
                        v.haupt == u.haupt
                    } else if u.neben > 0 {
                        v.haupt == 0 && v.neben == u.neben
                    } else {
                        v.haupt == 0 && v.neben == 0 && v.flick == u.flick
                    }
            }
        }
    }
}

/// Die Namen der Marken aus der Antwort auf `info/refs` (oder einer Datei mit `<sha> refs/tags/<name>` je Zeile).
fn marken_aus(text: &str) -> Vec<String> {
    let mut aus: Vec<String> = Vec::new();
    for (stelle, _) in text.match_indices("refs/tags/") {
        let rest = &text[stelle + "refs/tags/".len()..];
        let ende = rest.find(|c: char| c.is_whitespace() || c == '\0').unwrap_or(rest.len());
        let name = rest[..ende].trim_end_matches("^{}");
        if !name.is_empty() && !aus.iter().any(|a| a == name) {
            aus.push(name.to_string());
        }
    }
    aus
}

/// Woher Archive und Marken kommen: GitHub, oder zum Testen was in `OIDA_PAKET_QUELLE` steht.
fn quelle_basis() -> Option<String> {
    std::env::var("OIDA_PAKET_QUELLE").ok().filter(|q| !q.is_empty())
}

/// Die Marken eines Repositorys auf GitHub.
fn marken(wer: &str, repo: &str, arbeit: &Path) -> Result<Vec<String>, String> {
    let basis = quelle_basis();
    let adresse = match &basis {
        Some(basis) => format!("{}/{wer}/{repo}.git/info/refs", basis.trim_end_matches('/')),
        None => format!("https://github.com/{wer}/{repo}.git/info/refs?service=git-upload-pack"),
    };
    let datei = arbeit.join("marken.txt");
    laden(&adresse, &datei, basis.is_some())?;
    let roh = fs::read(&datei).map_err(|e| format!("I kaun {} ned lesn: {e}", datei.display()))?;
    let _ = fs::remove_file(&datei);
    Ok(marken_aus(&String::from_utf8_lossy(&roh)))
}

/// Darf das in einer Adresse stehen (eine Marke, ein Zweig, ein Commit)?
fn stand_erlaubt(stand: &str) -> bool {
    !stand.is_empty() && !stand.contains("..") && stand.chars().all(|c| c.is_alphanumeric() || "-_./".contains(c))
}

/// Welcher Stand von `wer/repo` geholt wird. Gibt den Stand zurück (`None`: der neueste Commit)
/// und, wenn gar nichts verlangt war, die Anforderung, die in die Liste kommt (`^1.2`).
fn aufloesen(wer: &str, repo: &str, stand: Option<&str>, arbeit: &Path) -> Result<(Option<String>, Option<String>), String> {
    let versionen = |marken: Vec<String>| -> Vec<(Version, String)> {
        let mut aus: Vec<(Version, String)> =
            marken.into_iter().filter(|m| stand_erlaubt(m)).filter_map(|m| Version::lies(&m).map(|v| (v, m))).collect();
        aus.sort_by(|a, b| b.0.cmp(&a.0));
        aus
    };
    let Some(stand) = stand else {
        // Nichts verlangt: die neueste fertige Version, wenn es Versionen gibt, sonst der neueste Commit.
        let alle = versionen(marken(wer, repo, arbeit).unwrap_or_default());
        return Ok(match alle.into_iter().find(|(v, _)| v.vorab.is_none()) {
            Some((v, marke)) => (Some(marke), Some(format!("^{}.{}", v.haupt, v.neben))),
            None => (None, None),
        });
    };
    match Anforderung::lies(stand) {
        // Keine Version: eine Marke, ein Zweig oder ein Commit, so wie es dasteht.
        None => Ok((Some(stand.to_string()), None)),
        Some(Anforderung::Genau(gesucht)) => {
            // Eine genaue Version: die Marke dazu (v1.2 oder 1.2.0); gibt es keine, so wie es dasteht.
            let marke = marken(wer, repo, arbeit).ok().and_then(|m| versionen(m).into_iter().find(|(v, _)| *v == gesucht).map(|(_, m)| m));
            Ok((Some(marke.unwrap_or_else(|| stand.to_string())), None))
        }
        Some(anforderung) => {
            let alle = versionen(marken(wer, repo, arbeit)?);
            match alle.iter().find(|(v, _)| anforderung.passt(v)) {
                Some((_, marke)) => Ok((Some(marke.clone()), None)),
                None => {
                    let da: Vec<&str> = alle.iter().map(|(_, m)| m.as_str()).collect();
                    Err(if da.is_empty() {
                        format!("{wer}/{repo} hot no kane Versionen (Marken wia v1.0.0). Hoi's ohne @{stand}.")
                    } else {
                        format!("Zu @{stand} passt ka Version von {wer}/{repo}. Es gibt: {}.", da.join(", "))
                    })
                }
            }
        }
    }
}

// ------------------------------------------------------------------- Verzeichnis

/// Ein Paket im Verzeichnis: sein kurzer Name, woher es kommt (`wer/repo`), was es ist.
#[derive(Debug, Clone, PartialEq)]
struct ImVerzeichnis {
    name: String,
    woher: String,
    was: String,
}

/// Liest das Verzeichnis: je Zeile `name  wer/repo  Beschreibung`; `#` fängt einen Kommentar an.
fn verzeichnis_aus(text: &str) -> Vec<ImVerzeichnis> {
    text.lines()
        .filter_map(|zeile| {
            let zeile = zeile.trim();
            if zeile.is_empty() || zeile.starts_with('#') {
                return None;
            }
            let mut teile = zeile.split_whitespace();
            let (name, woher) = (teile.next()?, teile.next()?);
            let was = teile.collect::<Vec<&str>>().join(" ");
            (name_pruefen(name).is_ok() && woher.matches('/').count() == 1).then(|| ImVerzeichnis { name: name.to_string(), woher: woher.to_string(), was })
        })
        .collect()
}

/// Holt das Verzeichnis (aus dem Netz, oder zum Testen aus `OIDA_PAKET_VERZEICHNIS`: eine Datei oder Adresse).
fn verzeichnis() -> Result<Vec<ImVerzeichnis>, String> {
    let quelle = std::env::var("OIDA_PAKET_VERZEICHNIS").ok().filter(|q| !q.is_empty()).unwrap_or_else(|| VERZEICHNIS.to_string());
    let text = if quelle.contains("://") {
        let arbeit = arbeitsordner()?;
        let datei = arbeit.join("verzeichnis.txt");
        let geladen = laden(&quelle, &datei, quelle.starts_with("file:")).and_then(|()| {
            fs::read_to_string(&datei).map_err(|e| format!("I kaun des Verzeichnis ned lesn: {e}"))
        });
        let _ = fs::remove_dir_all(&arbeit);
        geladen.map_err(|e| format!("Des Verzeichnis vo de Pakete kriag i ned:\n{e}"))?
    } else {
        fs::read_to_string(&quelle).map_err(|e| format!("Des Verzeichnis {quelle} kaun i ned lesn: {e}"))?
    };
    Ok(verzeichnis_aus(&text))
}

/// Ist das ein kurzer Name (fürs Verzeichnis) und keine Adresse oder kein Ordner?
fn ist_kurzer_name(adresse: &str) -> bool {
    let name = adresse.split('@').next().unwrap_or("");
    !adresse.contains(['/', '\\', ':']) && name_pruefen(name).is_ok()
}

/// `oida suach [wort]`: zeigt, was im Verzeichnis steht (mit einem Wort: nur, was dazu passt).
pub fn suach(argumente: &[String]) -> Result<(), String> {
    let wort = argumente.join(" ").to_lowercase();
    let alle = verzeichnis()?;
    let treffer: Vec<&ImVerzeichnis> =
        alle.iter().filter(|p| wort.is_empty() || p.name.to_lowercase().contains(&wort) || p.was.to_lowercase().contains(&wort)).collect();
    if treffer.is_empty() {
        println!("Im Verzeichnis is nix zu \"{wort}\".");
        return Ok(());
    }
    let breite = treffer.iter().map(|p| p.name.chars().count()).max().unwrap_or(0);
    for p in &treffer {
        let luecke = " ".repeat(breite - p.name.chars().count());
        println!("{}{luecke}  {}  ({})", p.name, p.was, p.woher);
    }
    println!("\nHoin mit: oida hol {}", treffer[0].name);
    Ok(())
}

// ------------------------------------------------------------------------ Holen

/// Liest, was hinter `oida hol` steht, und erledigt es im Ordner, in dem man gerade ist.
pub fn hol(argumente: &[String]) -> Result<(), String> {
    let mut adresse: Option<&str> = None;
    let mut name: Option<String> = None;
    let mut neu = false;
    let mut i = 0;
    while i < argumente.len() {
        match argumente[i].as_str() {
            "--ois" => {
                i += 1;
                name = Some(argumente.get(i).ok_or("Noch --ois fehlt da Nom.")?.clone());
            }
            "--neich" => neu = true,
            a if a.starts_with("--") => return Err(format!("De Option {a} kenn i bei 'hol' ned. Es gibt: --ois <nom>, --neich.")),
            a if adresse.is_some() => return Err(format!("Ans noch'm aundan: I hoi nur a Paket auf amoi ('{a}' is z'vü).")),
            a => adresse = Some(a),
        }
        i += 1;
    }
    let hier = PathBuf::from(".");
    let mut liste = liste_lesen(&hier)?;
    match adresse {
        Some(adresse) => {
            // Ein kurzer Name: Im Verzeichnis steht, woher das Paket kommt.
            let (adresse, vom_verzeichnis) = if ist_kurzer_name(adresse) {
                let (kurz, stand) = match adresse.split_once('@') {
                    Some((kurz, stand)) => (kurz, format!("@{stand}")),
                    None => (adresse, String::new()),
                };
                let alle = verzeichnis()?;
                let gefunden = alle.iter().find(|p| p.name == kurz).ok_or_else(|| {
                    format!("'{kurz}' steht ned im Verzeichnis vo de Pakete. Schau mit: oida suach {kurz}   (oda gib de gaunze Adress au: oida hol wer/paket)")
                })?;
                (format!("{}{stand}", gefunden.woher), Some(kurz.to_string()))
            } else {
                (adresse.to_string(), None)
            };
            let (quelle, vorschlag) = quelle_lesen(&adresse)?;
            let name = name.or(vom_verzeichnis).unwrap_or(vorschlag);
            name_pruefen(&name)?;
            let mut bereit = Vec::new();
            let geholt = holen(&name, &adresse, &quelle, None, None, &liste, &mut bereit);
            let stand = bereit.first().filter(|b| b.name == name).map(|b| b.eintrag.stand.clone()).unwrap_or_default();
            einsetzen(&hier, geholt, bereit, &mut liste)?;
            liste_schreiben(&hier, &liste)?;
            // Hinter OIS steht ein Name, wie er im Programm geht: ohne Bindestrich.
            let raum = name.replace('-', "_");
            let welche = if stand.is_empty() { String::new() } else { format!(" ({stand})") };
            println!("Passt! '{name}'{welche} liegt in {ORDNER}/{name}. Im Programm: BRAUCH \"{name}\" OIS {raum} OIDA");
        }
        None => {
            if name.is_some() {
                return Err("--ois geht nur, wenn dabeisteht, wöchs Paket gmant is.".to_string());
            }
            if liste.is_empty() {
                return Err(format!(
                    "Wos soi i hoin? Schreib: oida hol wer/paket   (oda leg a {LISTE} au; do steht derweil nix drin)."
                ));
            }
            // Alles aus der Liste wieder holen. Ohne --neich muss dabei genau das herauskommen,
            // was zuletzt geholt wurde: derselbe Stand, dieselbe Prüfsumme. Sonst hat jemand das
            // Paket geändert. Mit --neich wird die neueste passende Version gesucht.
            let mut bereit: Vec<Bereit> = Vec::new();
            let mut ergebnis = Ok(());
            for (name, eintrag) in &liste {
                if bereit.iter().any(|b| b.name == *name) {
                    continue;
                }
                let (erwartet, fest) = if neu { (None, None) } else { (Some(eintrag.summe.as_str()), fest_von(eintrag)) };
                ergebnis = quelle_lesen(&eintrag.woher)
                    .and_then(|(quelle, _)| holen(name, &eintrag.woher, &quelle, fest, erwartet, &liste, &mut bereit));
                if ergebnis.is_err() {
                    break;
                }
            }
            let geholt = einsetzen(&hier, ergebnis, bereit, &mut liste)?;
            liste_schreiben(&hier, &liste)?;
            println!("Passt! {} da: {}.", if geholt.len() == 1 { "A Paket is" } else { "De Pakete san" }, geholt.join(", "));
        }
    }
    Ok(())
}

/// Macht aus einer Angabe wie `wer/wüafl@^1.2`, `https://github.com/wer/wüafl` oder `../ordner`
/// die Quelle und den Namen, den das Paket bekommt, wenn nichts anderes verlangt ist.
fn quelle_lesen(adresse: &str) -> Result<(Quelle, String), String> {
    let pfad = Path::new(adresse);
    let sieht_wie_pfad = adresse.starts_with('.') || adresse.starts_with('/') || adresse.contains('\\') || adresse.contains(':') && !adresse.contains("://");
    // Ein Ordner am eigenen Rechner fängt mit . oder / an (oder ist ein Windows-Pfad); alles andere ist wer/paket.
    if sieht_wie_pfad {
        if !pfad.is_dir() {
            return Err(format!("Den Ordner {adresse} find i ned."));
        }
        let voll = fs::canonicalize(pfad).unwrap_or_else(|_| pfad.to_path_buf());
        let name = voll.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok((Quelle::Ordner(pfad.to_path_buf()), name));
    }
    let ohne = adresse
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .trim_start_matches("github.com/")
        .trim_end_matches('/');
    let (ort, stand) = match ohne.split_once('@') {
        Some((ort, stand)) if !stand.is_empty() => (ort, Some(stand.to_string())),
        _ => (ohne, None),
    };
    let ort = ort.trim_end_matches(".git");
    let teile: Vec<&str> = ort.split('/').collect();
    let erlaubt = |t: &str| !t.is_empty() && t != "." && t != ".." && t.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
    let stand_ok = stand.as_deref().is_none_or(|s| stand_erlaubt(s) || Anforderung::lies(s).is_some());
    if teile.len() != 2 || !teile.iter().all(|t| erlaubt(t)) || !stand_ok {
        return Err(format!(
            "'{adresse}' vasteh i ned. So geht's: oida hol wer/paket   (des is github.com/wer/paket), \
             mit ana Version: wer/paket@^1.2, mit an bestimmtn Staund: wer/paket@v1.2, oda a Ordner: oida hol ../mei-paket"
        ));
    }
    Ok((Quelle::Github { wer: teile[0].to_string(), repo: teile[1].to_string(), stand }, teile[1].to_string()))
}

/// Ein Paketname wird ein Ordnername und steht im Programm hinter OIS: nur, was dort überall geht.
fn name_pruefen(name: &str) -> Result<(), String> {
    let passt = !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    if passt { Ok(()) } else { Err(format!("'{name}' geht ned ois Nom fia a Paket: nur Buchstobn, Ziffan, '_' und '-'.")) }
}

/// Der Stand, der zu einem Eintrag geholt wird, wenn nichts Neues verlangt ist: der eingetragene,
/// und ohne Stand und ohne Version der neueste Commit (so wie beim letzten Mal).
fn fest_von(eintrag: &Eintrag) -> Option<&str> {
    if !eintrag.stand.is_empty() {
        Some(eintrag.stand.as_str())
    } else if !eintrag.woher.contains('@') {
        Some("HEAD")
    } else {
        None
    }
}

/// Ein Paket, das geholt und geprüft ist und in einem Arbeitsordner bereitliegt. An seinen Platz
/// kommt es erst, wenn alles andere auch bereitliegt ([`einsetzen`]).
struct Bereit {
    name: String,
    /// Der Arbeitsordner; er wird am Schluss wieder weggeräumt.
    arbeit: PathBuf,
    /// Darin: das Paket, so wie es nach `pakete/<name>` kommt.
    inhalt: PathBuf,
    eintrag: Eintrag,
}

/// Holt ein Paket und legt es bereit, samt allem, was es selbst braucht. `fest` ist der Stand,
/// der schon in einer Liste steht (dann wird genau er geholt); steht `erwartet` da, muss der
/// Inhalt diese Prüfsumme haben. An dem, was schon da ist, ändert sich hier noch nichts.
fn holen(
    name: &str,
    woher: &str,
    quelle: &Quelle,
    fest: Option<&str>,
    erwartet: Option<&str>,
    liste: &BTreeMap<String, Eintrag>,
    bereit: &mut Vec<Bereit>,
) -> Result<(), String> {
    if bereit.len() > 200 {
        return Err("Des san z'vü Pakete, de si gegnseitig brauchn. Do stimmt wos ned.".to_string());
    }
    let arbeit = arbeitsordner()?;
    let geprueft = (|| {
        let mut eintrag = Eintrag { woher: woher.to_string(), stand: String::new(), summe: String::new() };
        let inhalt = match quelle {
            Quelle::Ordner(ordner) => ordner.clone(),
            Quelle::Github { wer, repo, stand } => {
                let (marke, anforderung) = match fest {
                    Some(fest) if stand_erlaubt(fest) => (Some(fest.to_string()), None),
                    _ => aufloesen(wer, repo, stand.as_deref(), &arbeit)?,
                };
                // Nichts verlangt, aber Versionen da: In die Liste kommt, was dazu passt (^1.2).
                if let Some(anforderung) = anforderung {
                    eintrag.woher = format!("{wer}/{repo}@{anforderung}");
                }
                // Der Stand kommt in die Liste, wenn er nicht schon in der Adresse steht.
                if let Some(marke) = &marke
                    && marke != "HEAD"
                    && stand.as_deref() != Some(marke.as_str())
                {
                    eintrag.stand = marke.clone();
                }
                let adresse = format!(
                    "{}/{wer}/{repo}/archive/{}.tar.gz",
                    quelle_basis().as_deref().unwrap_or("https://github.com").trim_end_matches('/'),
                    marke.as_deref().unwrap_or("HEAD")
                );
                let archiv = arbeit.join("paket.tar.gz");
                println!("Hoi {adresse} ...");
                // Nur https (und file, wenn zum Testen eine andere Quelle eingestellt ist).
                laden(&adresse, &archiv, quelle_basis().is_some())?;
                let ausgepackt = arbeit.join("aus");
                fs::create_dir_all(&ausgepackt).map_err(|e| format!("I kaun {} ned aulegn: {e}", ausgepackt.display()))?;
                auspacken(&archiv, &ausgepackt)?;
                // GitHub legt alles in einen Ordner "repo-stand": Der Inhalt davon ist das Paket.
                let drin: Vec<PathBuf> = fs::read_dir(&ausgepackt)
                    .map_err(|e| format!("I kaun {} ned lesn: {e}", ausgepackt.display()))?
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .collect();
                match drin.as_slice() {
                    [einer] if einer.is_dir() => einer.clone(),
                    _ => ausgepackt,
                }
            }
        };
        if eingang(&inhalt, name).is_none() {
            return Err(format!(
                "Des is ka Paket fia OIDA: Do drin gibt's ka '{name}.oida' und ka 'paket.oida'. (Gschaut hob i in {woher}.)"
            ));
        }
        // Nur was zum Paket gehört, kommt in den Ordner, der später an seinen Platz kopiert wird.
        let neu = arbeit.join("neu");
        kopier_ordner(&inhalt, &neu)?;
        eintrag.summe = pruefsumme(&neu)?;
        if let Some(erwartet) = erwartet
            && erwartet != eintrag.summe
        {
            return Err(format!(
                "Des Paket '{name}' is nimma desöwe wia beim letztn Moi: De Prüfsumme is aundas.\n  \
                 in {LISTE}:  {erwartet}\n  jetzt:         {}\n\
                 Wüst den neichn Staund hom, daun: oida hol --neich",
                eintrag.summe
            ));
        }
        Ok((neu, eintrag))
    })();
    let (inhalt, eintrag) = match geprueft {
        Ok(fertig) => fertig,
        Err(meldung) => {
            let _ = fs::remove_dir_all(&arbeit);
            return Err(meldung);
        }
    };
    // Ab hier liegt es bereit; wer es dann auch braucht (oder es selbst im Kreis), holt es nicht noch einmal.
    let eigene_liste = liste_lesen(&inhalt);
    bereit.push(Bereit { name: name.to_string(), arbeit, inhalt, eintrag });

    // Was das Paket selbst braucht: seine eigene Liste. Was es hier schon gibt, bleibt.
    for (innen_name, innen) in eigene_liste? {
        let schon = liste.get(&innen_name).or_else(|| bereit.iter().find(|b| b.name == innen_name).map(|b| &b.eintrag));
        if let Some(schon) = schon {
            // Passt die Version, die schon da ist, zu dem, was dieses Paket verlangt? Wenn nicht: sagen.
            let verlangt = innen.woher.split_once('@').and_then(|(_, s)| Anforderung::lies(s));
            let da = if schon.stand.is_empty() { schon.woher.split_once('@').map_or("", |(_, s)| s) } else { schon.stand.as_str() };
            if let (Some(verlangt), Some(version)) = (verlangt, Version::lies(da))
                && !verlangt.passt(&version)
            {
                let wunsch = innen.woher.split_once('@').map_or("", |(_, s)| s);
                println!("Obacht: '{name}' wü '{innen_name}' in {wunsch}, do is oba {da}. Es bleibt bei {da}.");
            }
            continue;
        }
        let (innen_quelle, _) = quelle_lesen(&innen.woher)?;
        // Ein Ordner in der Liste eines Pakets wäre ein Ordner auf dem Rechner von wem anderen.
        if matches!(innen_quelle, Quelle::Ordner(_)) {
            return Err(format!(
                "Des Paket '{name}' braucht '{innen_name}' aus an Ordner ({}), den's nur beim Schreiba gibt. Des kaun i ned hoin.",
                innen.woher
            ));
        }
        holen(&innen_name, &innen.woher, &innen_quelle, fest_von(&innen), Some(&innen.summe), liste, bereit)?;
    }
    Ok(())
}

/// Stellt alles, was bereitliegt, an seinen Platz in `<wo>/pakete` und trägt es in die Liste
/// ein; gibt die Namen zurück. Ist beim Holen etwas schiefgegangen (`geholt` ist ein Fehler),
/// wird nichts davon genommen: Dann bleibt alles so, wie es vorher war. Die Arbeitsordner
/// werden in jedem Fall weggeräumt.
fn einsetzen(
    wo: &Path,
    geholt: Result<(), String>,
    bereit: Vec<Bereit>,
    liste: &mut BTreeMap<String, Eintrag>,
) -> Result<Vec<String>, String> {
    let ergebnis = geholt.and_then(|()| {
        let mut namen = Vec::new();
        for paket in &bereit {
            let ziel = wo.join(ORDNER).join(&paket.name);
            if ziel.exists() {
                fs::remove_dir_all(&ziel).map_err(|e| format!("I kaun des oide {} ned wegtuan: {e}", ziel.display()))?;
            }
            kopier_ordner(&paket.inhalt, &ziel)?;
            liste.insert(paket.name.clone(), paket.eintrag.clone());
            namen.push(paket.name.clone());
        }
        Ok(namen)
    });
    for paket in &bereit {
        let _ = fs::remove_dir_all(&paket.arbeit);
    }
    ergebnis
}

/// Die Datei, mit der ein Paket anfängt: `<name>.oida`, sonst `paket.oida`.
pub fn eingang(ordner: &Path, name: &str) -> Option<PathBuf> {
    [format!("{name}.oida"), "paket.oida".to_string()].into_iter().map(|d| ordner.join(d)).find(|d| d.is_file())
}

fn arbeitsordner() -> Result<PathBuf, String> {
    let zeit = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let ordner = std::env::temp_dir().join("oida").join(format!("paket-{}-{zeit}", std::process::id()));
    fs::create_dir_all(&ordner).map_err(|e| format!("I kaun {} ned aulegn: {e}", ordner.display()))?;
    Ok(ordner)
}

/// Ein Programm des Systems. Unter Windows das aus System32 (nicht irgendeines aus dem PATH).
fn werkzeug(name: &str) -> Command {
    #[cfg(windows)]
    if let Some(wurzel) = std::env::var_os("SystemRoot") {
        let fest = PathBuf::from(wurzel).join("System32").join(format!("{name}.exe"));
        if fest.is_file() {
            return Command::new(fest);
        }
    }
    Command::new(name)
}

fn laden(adresse: &str, ziel: &Path, auch_datei: bool) -> Result<(), String> {
    let lauf = werkzeug("curl")
        .args(["--fail", "--silent", "--show-error", "--location", "--max-time", "300", "--max-filesize", "209715200"])
        .args(["--proto", if auch_datei { "=https,file" } else { "=https" }])
        .arg("--output")
        .arg(ziel)
        .arg(adresse)
        .output()
        .map_err(|e| format!("Zum Hoin brauch i 'curl', des find i oba ned: {e}"))?;
    if lauf.status.success() {
        return Ok(());
    }
    let grund = String::from_utf8_lossy(&lauf.stderr).trim().to_string();
    Err(if grund.contains("404") {
        format!("Des gibt's ned: {adresse}\nStimmt da Nom, und is des Paket öffentlich?")
    } else {
        format!("Des Hoin hot ned klappt: {adresse}\n{grund}")
    })
}

fn auspacken(archiv: &Path, ziel: &Path) -> Result<(), String> {
    let mut tar = werkzeug("tar");
    // In den Archiven von GitHub stehen die Namen als UTF-8, ohne dass das dabeisteht. Das tar von
    // Windows nimmt sonst die Zeichentabelle des Rechners an und macht aus "zöhn.oida" "z├Âhn.oida".
    if cfg!(windows) {
        tar.args(["--options", "hdrcharset=UTF-8"]);
    }
    let lauf = tar
        .arg("-xzf")
        .arg(archiv)
        .arg("-C")
        .arg(ziel)
        .output()
        .map_err(|e| format!("Zum Auspockn brauch i 'tar', des find i oba ned: {e}"))?;
    if lauf.status.success() {
        Ok(())
    } else {
        Err(format!("Des Paket lasst si ned auspockn: {}", String::from_utf8_lossy(&lauf.stderr).trim()))
    }
}

/// Alle Dateien eines Ordners (nicht die Verweise auf andere Dateien), mit dem Pfad ab dem
/// Ordner und `/` dazwischen, sortiert. Was nicht zum Paket gehört, bleibt draußen.
fn dateien(ordner: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    fn sammle(ordner: &Path, vorne: &str, aus: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
        for eintrag in fs::read_dir(ordner)? {
            let eintrag = eintrag?;
            let name = eintrag.file_name().to_string_lossy().into_owned();
            let art = eintrag.file_type()?;
            // Verweise (Symlinks) könnten aus dem Paket hinaus zeigen.
            if art.is_symlink() {
                continue;
            }
            if art.is_dir() {
                // Die Pakete eines Pakets werden selbst geholt, und was beim Bauen entsteht, gehört nicht dazu.
                if vorne.is_empty() && (name == ".git" || name == "target" || name == ORDNER) {
                    continue;
                }
                sammle(&eintrag.path(), &format!("{vorne}{name}/"), aus)?;
            } else if art.is_file() {
                aus.push((format!("{vorne}{name}"), eintrag.path()));
            }
        }
        Ok(())
    }
    let mut aus = Vec::new();
    sammle(ordner, "", &mut aus).map_err(|e| format!("I kaun {} ned lesn: {e}", ordner.display()))?;
    aus.sort();
    Ok(aus)
}

fn kopier_ordner(von: &Path, nach: &Path) -> Result<(), String> {
    for (name, quelle) in dateien(von)? {
        let ziel = nach.join(&name);
        let fehler = |e: std::io::Error| format!("I kaun {} ned schreibn: {e}", ziel.display());
        fs::create_dir_all(ziel.parent().unwrap_or(nach)).map_err(fehler)?;
        fs::copy(&quelle, &ziel).map_err(fehler)?;
    }
    Ok(())
}

/// Die Prüfsumme über ein Paket: die Namen und Inhalte aller Dateien, in fester Reihenfolge.
/// Zeilenenden zählen nicht mit (`\r\n` wie `\n`): So kommt unter Windows und Linux dasselbe heraus.
fn pruefsumme(ordner: &Path) -> Result<String, String> {
    let mut summe = Sha256::neu();
    for (name, datei) in dateien(ordner)? {
        let inhalt = fs::read(&datei).map_err(|e| format!("I kaun {} ned lesn: {e}", datei.display()))?;
        let inhalt: Vec<u8> = if inhalt.contains(&0) {
            inhalt // keine Textdatei: genau so, wie sie ist
        } else {
            let mut ohne = Vec::with_capacity(inhalt.len());
            for (i, b) in inhalt.iter().enumerate() {
                if !(*b == b'\r' && inhalt.get(i + 1) == Some(&b'\n')) {
                    ohne.push(*b);
                }
            }
            ohne
        };
        summe.dazu(name.as_bytes());
        summe.dazu(&[0]);
        summe.dazu(&(inhalt.len() as u64).to_le_bytes());
        summe.dazu(&inhalt);
    }
    Ok(summe.fertig())
}

fn liste_lesen(wo: &Path) -> Result<BTreeMap<String, Eintrag>, String> {
    let datei = wo.join(LISTE);
    let mut liste = BTreeMap::new();
    let text = match fs::read_to_string(&datei) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(liste),
        Err(e) => return Err(format!("I kaun {} ned lesn: {e}", datei.display())),
    };
    for (nummer, zeile) in text.lines().enumerate() {
        let zeile = zeile.split('#').next().unwrap_or("").trim();
        if zeile.is_empty() {
            continue;
        }
        let gelesen = zeile.split_once('=').and_then(|(name, rest)| {
            let mut teile = rest.split_whitespace();
            let woher = teile.next()?.to_string();
            let (mut stand, mut summe) = (String::new(), String::new());
            for teil in teile {
                match teil.strip_prefix("sha256:") {
                    Some(s) => summe = s.to_string(),
                    None if stand_erlaubt(teil) => stand = teil.to_string(),
                    None => return None,
                }
            }
            Some((name.trim().to_string(), Eintrag { woher, stand, summe }))
        });
        match gelesen {
            Some((name, eintrag)) if name_pruefen(&name).is_ok() => {
                liste.insert(name, eintrag);
            }
            _ => {
                return Err(format!(
                    "{}, Zeile {}: Des vasteh i ned. So schaut a Zeile aus: nom = wer/paket@^1.2 v1.2.0 sha256:...",
                    datei.display(),
                    nummer + 1
                ));
            }
        }
    }
    Ok(liste)
}

fn liste_schreiben(wo: &Path, liste: &BTreeMap<String, Eintrag>) -> Result<(), String> {
    let mut text = String::from(
        "# De Pakete, de des Programm braucht. De Listn schreibt \"oida hol\"; \"oida hol\" ohne wos\n\
         # dahinta hoit ollas wieda (zum Beispü auf an aundan Rechna). Hinter da Adress steht,\n\
         # wöcha Staund gholt wurde (\"oida hol --neich\" suacht an neichan), de Prüfsumme sogt,\n\
         # ob no desöwe drin is wia beim letztn Moi.\n",
    );
    for (name, eintrag) in liste {
        let stand = if eintrag.stand.is_empty() { String::new() } else { format!(" {}", eintrag.stand) };
        text.push_str(&format!("{name} = {}{stand} sha256:{}\n", eintrag.woher, eintrag.summe));
    }
    let datei = wo.join(LISTE);
    fs::write(&datei, text).map_err(|e| format!("I kaun {} ned schreibn: {e}", datei.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adressen_lesen() {
        let github = |wer: &str, repo: &str, stand: Option<&str>| Quelle::Github {
            wer: wer.to_string(),
            repo: repo.to_string(),
            stand: stand.map(str::to_string),
        };
        assert_eq!(quelle_lesen("franz/wüafl").unwrap(), (github("franz", "wüafl", None), "wüafl".to_string()));
        assert_eq!(quelle_lesen("franz/wüafl@v1.2").unwrap().0, github("franz", "wüafl", Some("v1.2")));
        assert_eq!(quelle_lesen("https://github.com/franz/wuerfel.git").unwrap().0, github("franz", "wuerfel", None));
        assert_eq!(quelle_lesen("github.com/franz/wuerfel/").unwrap().1, "wuerfel");
        assert_eq!(quelle_lesen("franz/wüafl@^1.2").unwrap().0, github("franz", "wüafl", Some("^1.2")));
        assert_eq!(quelle_lesen("franz/wüafl@>=0.3").unwrap().0, github("franz", "wüafl", Some(">=0.3")));
        assert_eq!(quelle_lesen("franz/wüafl@*").unwrap().0, github("franz", "wüafl", Some("*")));
        // Was kein "wer/paket" ist, wird nicht geraten; und nichts, was aus der Adresse hinausführt.
        for kaputt in ["wüafl", "a/b/c", "franz/", "/wüafl", "franz/..", "franz/wüafl@../x", "franz/wü afl", "franz/a?b=c", "franz/x@^a"] {
            assert!(quelle_lesen(kaputt).is_err(), "{kaputt}");
        }
        assert!(quelle_lesen("./gibts/sicha/ned").unwrap_err().contains("find i ned"));
    }

    #[test]
    fn namen_von_paketen() {
        for gut in ["wüafl", "mei_paket", "a-b", "x2"] {
            assert!(name_pruefen(gut).is_ok(), "{gut}");
        }
        for schlecht in ["", ".vasteckt", "a/b", "a b", "..", "a\\b", "a.b"] {
            assert!(name_pruefen(schlecht).is_err(), "{schlecht}");
        }
    }

    #[test]
    fn liste_lesen_und_schreiben() {
        let ordner = std::env::temp_dir().join(format!("oida-paket-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ordner);
        fs::create_dir_all(&ordner).unwrap();
        assert!(liste_lesen(&ordner).unwrap().is_empty());
        let mut liste = BTreeMap::new();
        let eintrag = |woher: &str, stand: &str, summe: &str| Eintrag { woher: woher.to_string(), stand: stand.to_string(), summe: summe.to_string() };
        liste.insert("wüafl".to_string(), eintrag("franz/wüafl@v1", "", "abc"));
        liste.insert("kortn".to_string(), eintrag("../kortn", "", "def"));
        liste.insert("neich".to_string(), eintrag("franz/neich@^1.2", "v1.4.0", "123"));
        liste_schreiben(&ordner, &liste).unwrap();
        assert_eq!(liste_lesen(&ordner).unwrap(), liste);
        let text = fs::read_to_string(ordner.join(LISTE)).unwrap();
        assert!(text.contains("kortn = ../kortn sha256:def\nneich = franz/neich@^1.2 v1.4.0 sha256:123\nwüafl = franz/wüafl@v1 sha256:abc\n"), "{text}");
        fs::write(ordner.join(LISTE), "wüafl franz/wüafl\n").unwrap();
        assert!(liste_lesen(&ordner).unwrap_err().contains("Zeile 1"));
        fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn versionen_und_anforderungen() {
        let v = |t: &str| Version::lies(t).unwrap_or_else(|| panic!("{t}"));
        assert_eq!(v("v1.2.3"), Version { haupt: 1, neben: 2, flick: 3, vorab: None });
        assert_eq!(v("1.2"), v("1.2.0"));
        assert_eq!(v("V2"), v("2.0.0"));
        assert_eq!(v("1.0.0-beta.2").vorab.as_deref(), Some("beta.2"));
        for keine in ["", "v", "main", "1.2.3.4", "1..2", "1.x", "v1.2-", "abc123"] {
            assert!(Version::lies(keine).is_none(), "{keine}");
        }
        // Reihenfolge: nach den Zahlen; eine Vorabversion vor der fertigen.
        let mut liste = vec![v("1.10.0"), v("1.2.0"), v("2.0.0-rc.1"), v("2.0.0"), v("0.9.9")];
        liste.sort();
        assert_eq!(liste, vec![v("0.9.9"), v("1.2.0"), v("1.10.0"), v("2.0.0-rc.1"), v("2.0.0")]);

        let passt = |a: &str, ver: &str| Anforderung::lies(a).unwrap_or_else(|| panic!("{a}")).passt(&v(ver));
        assert!(passt("^1.2", "1.2.0") && passt("^1.2", "1.9.7") && !passt("^1.2", "2.0.0") && !passt("^1.2", "1.1.9"));
        assert!(passt("^0.3", "0.3.5") && !passt("^0.3", "0.4.0"));
        assert!(passt("^0.0.4", "0.0.4") && !passt("^0.0.4", "0.0.5"));
        assert!(passt("~1.2", "1.2.9") && !passt("~1.2", "1.3.0"));
        assert!(passt(">=1.2", "7.0.0") && !passt(">=1.2", "1.1.0"));
        assert!(passt("1.2", "1.2.0") && !passt("1.2", "1.2.1") && passt("v1.2", "1.2.0"));
        assert!(passt("*", "0.0.1"));
        // Vorabversionen nur, wenn man sie verlangt.
        assert!(!passt("^2.0", "2.0.0-rc.1") && !passt("*", "3.0.0-beta") && passt("^2.0.0-rc.1", "2.0.0-rc.1"));
        for keine in ["^", "~x", ">=", "main", "^1.2.3.4"] {
            assert!(Anforderung::lies(keine).is_none(), "{keine}");
        }
    }

    #[test]
    fn marken_und_verzeichnis_lesen() {
        // So antwortet GitHub auf info/refs (in pkt-lines, die Längen vorne in Hex).
        let antwort = "001e# service=git-upload-pack\n0000015523ab HEAD\0multi_ack side-band-64k\n\
                       003f12ab refs/heads/main\n003f34cd refs/tags/v1.0\n004256ef refs/tags/v1.0^{}\n003f78aa refs/tags/v1.1.0\n0000";
        assert_eq!(marken_aus(antwort), vec!["v1.0", "v1.1.0"]);
        assert!(marken_aus("nix do").is_empty());
        let text = "# Das Verzeichnis\n\nwuerfel  lelewithheart/oida-wuerfel  Würfeln und Münzen werfen\n\
                    kaputt\nfoisch  a/b/c  zu viele Teile\nmei-tabelle   franz/tabelle\n";
        assert_eq!(
            verzeichnis_aus(text),
            vec![
                ImVerzeichnis { name: "wuerfel".into(), woher: "lelewithheart/oida-wuerfel".into(), was: "Würfeln und Münzen werfen".into() },
                ImVerzeichnis { name: "mei-tabelle".into(), woher: "franz/tabelle".into(), was: String::new() },
            ]
        );
        assert!(ist_kurzer_name("wuerfel") && ist_kurzer_name("wuerfel@^1") && ist_kurzer_name("mei-tabelle"));
        assert!(!ist_kurzer_name("franz/wuerfel") && !ist_kurzer_name("../ordner") && !ist_kurzer_name("C:\\x") && !ist_kurzer_name(".vasteckt"));
    }

    #[test]
    fn pruefsumme_haengt_am_inhalt_nicht_an_den_zeilenenden() {
        let ordner = std::env::temp_dir().join(format!("oida-paket-summe-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ordner);
        fs::create_dir_all(ordner.join("a").join("tiaf")).unwrap();
        fs::create_dir_all(ordner.join("b").join("tiaf")).unwrap();
        fs::create_dir_all(ordner.join("b").join(".git")).unwrap();
        fs::write(ordner.join("a").join("x.oida"), "ans\nzwa\n").unwrap();
        fs::write(ordner.join("a").join("tiaf").join("y.txt"), "drei").unwrap();
        fs::write(ordner.join("b").join("x.oida"), "ans\r\nzwa\r\n").unwrap();
        fs::write(ordner.join("b").join("tiaf").join("y.txt"), "drei").unwrap();
        // Was nicht zum Paket gehört, zählt nicht mit.
        fs::write(ordner.join("b").join(".git").join("HEAD"), "wos aundas").unwrap();
        let (a, b) = (pruefsumme(&ordner.join("a")).unwrap(), pruefsumme(&ordner.join("b")).unwrap());
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
        fs::write(ordner.join("b").join("tiaf").join("y.txt"), "vier").unwrap();
        assert_ne!(a, pruefsumme(&ordner.join("b")).unwrap());
        // Auch ein anderer Name ist ein anderer Inhalt.
        fs::write(ordner.join("b").join("tiaf").join("y.txt"), "drei").unwrap();
        fs::rename(ordner.join("b").join("tiaf").join("y.txt"), ordner.join("b").join("tiaf").join("z.txt")).unwrap();
        assert_ne!(a, pruefsumme(&ordner.join("b")).unwrap());
        fs::remove_dir_all(&ordner).unwrap();
    }
}
