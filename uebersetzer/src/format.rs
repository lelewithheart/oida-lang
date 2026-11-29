//! `oida format`: bringt eine Datei in Form.
//!
//! Was sich ändert: die Einrückung (vier Leerzeichen je Block), die Abstände in einer Zeile
//! (einer hinter dem Beistrich, einer um `=`, `+`, `==` ..., keiner hinter `(` und vor `)`),
//! die Wörter der Sprache in Großbuchstaben, Leerraum am Zeilenende und mehr als zwei leere
//! Zeilen hintereinander. Was bleibt: die Zeilen selbst (nichts wird umgebrochen oder
//! zusammengezogen), Kommentare, Texte und alle Namen.
//!
//! Der Formatierer liest die Datei nicht wie der Compiler als Baum, sondern Zeile für Zeile als
//! Stücke (Wörter, Zahlen, Texte, Zeichen, Kommentare) und zählt mit, welche Blöcke offen sind.
//! Damit dabei nie ein Programm kaputtgeht, prüft er sich am Ende selbst: Der Lexer muss aus
//! dem Ergebnis genau dieselben Tokens lesen wie aus der Vorlage. Sonst bleibt die Datei, wie
//! sie ist.

use std::collections::HashMap;

use crate::lexer::{self, TokenArt};
use crate::woerterbuch::{Schluessel, Woerterbuch, wort_anfang, wort_zeichen};

const EINZUG: usize = 4;

#[derive(Debug, Clone, PartialEq)]
enum Art {
    Wort,
    /// Ein Wort der Sprache (auch aus mehreren Wörtern: `PASST SCHO`).
    Fest(Schluessel),
    Zahl,
    Text,
    Zeichen,
    Kommentar,
}

#[derive(Debug, Clone)]
struct Stueck {
    art: Art,
    text: String,
    /// Wo es in der Zeile anfängt (ab 1, in Zeichen gezählt wie beim Lexer).
    spalte: u32,
    /// Stand davor Leerraum?
    abstand: bool,
}

/// Die Blöcke, die offen sein können.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    Funktion,
    Wenn,
    Schleife,
    Typ,
    Schnittstelle,
    Auswahl,
    Fall,
    Probier,
}

/// Bringt den Quelltext in Form. Geht das nicht sicher (die Datei lässt sich nicht lesen, die
/// Blöcke gehen sich nicht aus), kommt eine Meldung zurück und nichts wird verändert.
pub fn formatiere(quelltext: &str, wb: &Woerterbuch) -> Result<String, String> {
    let (bom, text) = match quelltext.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", quelltext),
    };
    let zeilenende = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let (tokens, fehler) = lexer::zerlegen_nachsichtig(text, wb);
    if let Some(erster) = fehler.first() {
        return Err(format!("Zeile {}: {} (Erst wenn si de Datei lesn losst, kaun i s' zammrama.)", erster.pos.zeile, erster.meldung));
    }
    // Wo die Wörter der Sprache stehen: Zeile und Spalte -> welches Wort, und bis zu welcher Spalte es reicht.
    let mut feste: HashMap<(u32, u32), (Schluessel, u32)> = HashMap::new();
    for token in &tokens {
        if let TokenArt::Schluessel(schluessel) = token.art
            && token.pos != token.ende
            && token.pos.zeile == token.ende.zeile
        {
            feste.insert((token.pos.zeile, token.pos.spalte), (schluessel, token.ende.spalte));
        }
    }

    let mut aus: Vec<String> = Vec::new();
    let mut offen: Vec<(Block, i32)> = Vec::new();
    let mut klammern: i32 = 0;
    let mut im_kommentar = false;
    for (nummer, roh) in text.split('\n').enumerate() {
        let roh = roh.strip_suffix('\r').unwrap_or(roh);
        let zeile = nummer as u32 + 1;
        // Mitten in einem Kommentar über mehrere Zeilen: so lassen.
        if im_kommentar {
            im_kommentar = !roh.contains("*/");
            aus.push(roh.trim_end().to_string());
            continue;
        }
        let zeichen: Vec<char> = roh.chars().collect();
        let (mut stuecke, kommentar_offen) = zerlege(&zeichen);
        im_kommentar = kommentar_offen;
        feste_woerter(&mut stuecke, zeile, &feste);
        if stuecke.is_empty() {
            aus.push(String::new());
            continue;
        }
        let code: Vec<&Stueck> = stuecke.iter().filter(|s| s.art != Art::Kommentar).collect();

        // ---- Wie weit die Zeile eingerückt wird.
        let tiefe = offen.len() as i32;
        let oben = offen.last().map(|(block, _)| *block);
        let klammern_im_block = offen.last().map_or(0, |(_, k)| *k);
        let mut ebene = match code.first().map(|s| &s.art) {
            Some(Art::Fest(Schluessel::End)) => tiefe - if oben == Some(Block::Fall) { 2 } else { 1 },
            Some(Art::Fest(Schluessel::Else | Schluessel::Catch)) => tiefe - 1,
            Some(Art::Fest(Schluessel::Case)) if oben == Some(Block::Fall) => tiefe - 1,
            _ => tiefe,
        };
        // Eine Zeile mitten in einer offenen Klammer (eine lange Liste, ein langer Aufruf) steht eins weiter drin.
        let schliesst = code.first().is_some_and(|s| s.art == Art::Zeichen && (s.text == ")" || s.text == "]"));
        let beginnt_block = matches!(code.first().map(|s| &s.art), Some(Art::Fest(Schluessel::End | Schluessel::Else | Schluessel::Catch | Schluessel::Case)));
        if klammern > klammern_im_block && !schliesst && !beginnt_block {
            ebene += 1;
        }
        if ebene < 0 {
            return Err(format!("Zeile {zeile}: Do geht a Block zua, der nia aufgaunga is."));
        }

        // ---- Die Zeile selbst.
        let einzug_alt = zeichen.iter().take_while(|c| c.is_whitespace()).count();
        let einzug_neu = ebene as usize * EINZUG;
        let mut neu = " ".repeat(einzug_neu);
        for (stelle, stueck) in stuecke.iter().enumerate() {
            if stueck.art == Art::Kommentar {
                if stelle > 0 {
                    // Ein Kommentar hinter dem Code bleibt in seiner Spalte, wenn dort Platz ist
                    // (so bleiben Kommentare untereinander stehen); sonst zwei Leerzeichen Abstand.
                    let ziel = (stueck.spalte as usize - 1 + einzug_neu).saturating_sub(einzug_alt);
                    let laenge = neu.chars().count();
                    let luecke = if ziel >= laenge + 2 { ziel - laenge } else { 2 };
                    neu.push_str(&" ".repeat(luecke));
                }
                neu.push_str(&stueck.text);
                continue;
            }
            if stelle > 0 && abstand(&stuecke, stelle) {
                neu.push(' ');
            }
            neu.push_str(&stueck.text);
        }
        aus.push(neu.trim_end().to_string());

        // ---- Was die Zeile an Blöcken öffnet und schließt.
        let hat = |gesucht: Schluessel| code.iter().any(|s| s.art == Art::Fest(gesucht));
        let hat_pfeil = |ab: usize| code[ab..].iter().any(|s| s.art == Art::Zeichen && s.text == "=>");
        // Hinter GIBT ZRUCK und in der Klammer hinter FUNKTIAUN stehen Typen: Dort ist FUNKTIAUN(...) der Typ einer Funktion.
        let mut typ_bis_zeilenende = false;
        let mut typ_bis_klammer: Option<i32> = None;
        for (stelle, stueck) in code.iter().enumerate() {
            let davor = if stelle > 0 { Some(code[stelle - 1]) } else { None };
            match &stueck.art {
                Art::Zeichen if stueck.text == "(" || stueck.text == "[" => klammern += 1,
                Art::Zeichen if stueck.text == ")" || stueck.text == "]" => {
                    klammern -= 1;
                    if typ_bis_klammer == Some(klammern) {
                        typ_bis_klammer = None;
                    }
                }
                Art::Fest(Schluessel::Returns) => typ_bis_zeilenende = true,
                Art::Fest(Schluessel::End) => {
                    let Some((block, _)) = offen.pop() else {
                        return Err(format!("Zeile {zeile}: Do geht a Block zua, der nia aufgaunga is."));
                    };
                    if block == Block::Fall {
                        offen.pop();
                    }
                }
                Art::Fest(Schluessel::Else) if stelle == 0 && oben == Some(Block::Fall) => {
                    offen.pop();
                    offen.push((Block::Fall, klammern));
                }
                Art::Fest(Schluessel::Case) if stelle == 0 => {
                    if oben == Some(Block::Fall) {
                        offen.pop();
                    }
                    offen.push((Block::Fall, klammern));
                }
                Art::Fest(Schluessel::If) => {
                    if !davor.is_some_and(|d| d.art == Art::Fest(Schluessel::Else)) {
                        offen.push((Block::Wenn, klammern));
                    }
                }
                Art::Fest(Schluessel::While | Schluessel::For) => offen.push((Block::Schleife, klammern)),
                Art::Fest(Schluessel::Struct | Schluessel::Class | Schluessel::Enum | Schluessel::Test | Schluessel::Init) => {
                    offen.push((Block::Typ, klammern));
                }
                Art::Fest(Schluessel::Interface) => offen.push((Block::Schnittstelle, klammern)),
                Art::Fest(Schluessel::Match) => offen.push((Block::Auswahl, klammern)),
                Art::Fest(Schluessel::Try) if stelle == 0 && !hat(Schluessel::Oida) => offen.push((Block::Probier, klammern)),
                Art::Fest(Schluessel::Function) => {
                    let ist_typ = typ_bis_zeilenende
                        || typ_bis_klammer.is_some()
                        || davor.is_some_and(|d| {
                            d.art == Art::Wort
                                || matches!(d.art, Art::Fest(Schluessel::From | Schluessel::Maybe | Schluessel::And | Schluessel::List))
                        });
                    if ist_typ {
                        continue;
                    }
                    // Was in ihrer Klammer steht, sind Parameter mit ihren Typen.
                    typ_bis_klammer = Some(klammern);
                    let ohne_rumpf = hat(Schluessel::Extern) || offen.last().map(|(b, _)| *b) == Some(Block::Schnittstelle) || hat_pfeil(stelle);
                    if !ohne_rumpf {
                        offen.push((Block::Funktion, klammern));
                    }
                }
                _ => {}
            }
        }
    }
    if let Some((block, _)) = offen.last() {
        return Err(format!(
            "Am End is no a Block offn ({block:?}): Do föht a {}. (Erst wenn si de Datei übersetzn losst, kaun i s' zammrama.)",
            wb.wort(Schluessel::End)
        ));
    }

    // Höchstens zwei leere Zeilen hintereinander, keine am Ende, ein Zeilenende am Schluss.
    let mut fertig: Vec<String> = Vec::new();
    let mut leere = 0;
    for zeile in aus {
        leere = if zeile.is_empty() { leere + 1 } else { 0 };
        if leere <= 2 {
            fertig.push(zeile);
        }
    }
    while fertig.last().is_some_and(String::is_empty) {
        fertig.pop();
    }
    let mut ergebnis = format!("{bom}{}", fertig.join(zeilenende));
    if !fertig.is_empty() {
        ergebnis.push_str(zeilenende);
    }

    // Die Probe: Es müssen dieselben Tokens herauskommen.
    let (danach, fehler_danach) = lexer::zerlegen_nachsichtig(&ergebnis, wb);
    let gleich = fehler_danach.is_empty() && tokens.len() == danach.len() && tokens.iter().zip(&danach).all(|(a, b)| a.art == b.art);
    if !gleich {
        return Err("Des trau i mi ned: Noch'm Zammrama warat des a aunders Programm. De Datei bleibt, wia s' is. (Des is a Fehler im Formatierer.)".to_string());
    }
    Ok(ergebnis)
}

/// Kommt zwischen das Stück an dieser Stelle und das davor ein Leerzeichen?
fn abstand(stuecke: &[Stueck], stelle: usize) -> bool {
    let (a, b) = (&stuecke[stelle - 1], &stuecke[stelle]);
    let zeichen = |s: &Stueck, text: &str| s.art == Art::Zeichen && s.text == text;
    let eines_von = |s: &Stueck, texte: &[&str]| s.art == Art::Zeichen && texte.contains(&s.text.as_str());
    // Rechenzeichen, die immer zwischen zwei Werten stehen.
    const ZWISCHEN: [&str; 16] = ["=", "==", "!=", "<>", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "=>", "+", "*", "/", "%"];
    let vergleich = |s: &Stueck| eines_von(s, &["<", ">"]);
    if eines_von(b, &[",", ")", "]"]) || eines_von(a, &["(", "["]) || zeichen(a, ".") || zeichen(b, ".") || zeichen(b, ":") {
        return false;
    }
    if zeichen(a, ",") || zeichen(a, ":") {
        return true;
    }
    // Zwei Wörter, Zahlen oder Texte hintereinander brauchen immer einen Abstand, auch hinter einer Klammer: f(x) GIBT ZRUCK.
    let wortartig = |s: &Stueck| matches!(s.art, Art::Wort | Art::Fest(_) | Art::Zahl | Art::Text);
    if wortartig(b) && (wortartig(a) || eines_von(a, &[")", "]"])) {
        return true;
    }
    // FUNKTIAUN +(a Vektor, b Vektor): Das Zeichen ist hier der Name der Funktion.
    let name_einer_funktion = stelle >= 2 && stuecke[stelle - 2].art == Art::Fest(Schluessel::Function) && a.art == Art::Zeichen;
    if zeichen(b, "(") && name_einer_funktion {
        return false;
    }
    if a.art == Art::Fest(Schluessel::Function) && b.art == Art::Zeichen && !zeichen(b, "(") {
        return true;
    }
    if eines_von(a, &ZWISCHEN) || eines_von(b, &ZWISCHEN) || vergleich(a) || vergleich(b) {
        return true;
    }
    // Sonst bleibt es, wie es war: ein Abstand oder keiner (f(x), aber WENN (a + b) > 3; -x, aber a - b).
    b.abstand
}

/// Macht aus Wörtern, die der Lexer als Wort der Sprache gelesen hat, ein Stück in Großbuchstaben
/// (`passt  scho` -> `PASST SCHO`).
fn feste_woerter(stuecke: &mut Vec<Stueck>, zeile: u32, feste: &HashMap<(u32, u32), (Schluessel, u32)>) {
    let mut stelle = 0;
    while stelle < stuecke.len() {
        if stuecke[stelle].art == Art::Wort
            && let Some((schluessel, ende)) = feste.get(&(zeile, stuecke[stelle].spalte))
        {
            let mut woerter = vec![stuecke[stelle].text.to_uppercase()];
            while stelle + 1 < stuecke.len() && stuecke[stelle + 1].art == Art::Wort && stuecke[stelle + 1].spalte < *ende {
                woerter.push(stuecke.remove(stelle + 1).text.to_uppercase());
            }
            stuecke[stelle].text = woerter.join(" ");
            stuecke[stelle].art = Art::Fest(*schluessel);
        }
        stelle += 1;
    }
}

/// Zerlegt eine Zeile in Stücke. Dazu: Bleibt am Ende ein Kommentar `/* ...` offen?
fn zerlege(z: &[char]) -> (Vec<Stueck>, bool) {
    let mut stuecke: Vec<Stueck> = Vec::new();
    let mut i = 0;
    let mut abstand = false;
    let mut kommentar_offen = false;
    while i < z.len() {
        let c = z[i];
        if c.is_whitespace() {
            abstand = true;
            i += 1;
            continue;
        }
        let anfang = i;
        let naechstes = z.get(i + 1).copied();
        let art = if c == '#' {
            i = z.len();
            Art::Kommentar
        } else if c == '/' && naechstes == Some('*') {
            match (i + 2..z.len()).find(|j| z[*j] == '/' && z[*j - 1] == '*' && *j > i + 2) {
                Some(ende) => i = ende + 1,
                None => {
                    kommentar_offen = true;
                    i = z.len();
                }
            }
            Art::Kommentar
        } else if c == '"' || c == '\'' || (matches!(c, '$' | '@') && matches!(naechstes, Some('"' | '\''))) {
            i = text_ende(z, i);
            Art::Text
        } else if wort_anfang(c) {
            while i < z.len() && wort_zeichen(z[i]) {
                i += 1;
            }
            Art::Wort
        } else if c.is_ascii_digit() {
            let nach_punkt = stuecke.last().is_some_and(|s| s.art == Art::Zeichen && s.text == "." && !abstand);
            i = zahl_ende(z, i, nach_punkt);
            Art::Zahl
        } else {
            let zwei: String = z[i..(i + 2).min(z.len())].iter().collect();
            i += if ["==", "!=", "<>", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "=>"].contains(&zwei.as_str()) { 2 } else { 1 };
            Art::Zeichen
        };
        let text: String = z[anfang..i].iter().collect();
        let text = if art == Art::Kommentar { text.trim_end().to_string() } else { text };
        stuecke.push(Stueck { art, text, spalte: anfang as u32 + 1, abstand });
        abstand = false;
    }
    (stuecke, kommentar_offen)
}

/// Wo der Text aufhört, der bei `i` beginnt (hinter dem schließenden Anführungszeichen, oder am
/// Ende der Zeile). In einem Text mit `$` davor können in `{...}` wieder Texte stehen.
fn text_ende(z: &[char], mut i: usize) -> usize {
    let (bau, roh) = (z[i] == '$', z[i] == '@');
    if bau || roh {
        i += 1;
    }
    let anfuehrung = z[i];
    i += 1;
    while i < z.len() {
        let c = z[i];
        if c == anfuehrung {
            return i + 1;
        }
        if c == '\\' && !roh {
            i += 2;
            continue;
        }
        if bau && c == '{' {
            let mut tiefe = 1;
            i += 1;
            while i < z.len() && tiefe > 0 {
                match z[i] {
                    '{' => tiefe += 1,
                    '}' => tiefe -= 1,
                    '"' | '\'' => {
                        i = text_ende(z, i);
                        continue;
                    }
                    '$' | '@' if matches!(z.get(i + 1), Some('"' | '\'')) => {
                        i = text_ende(z, i);
                        continue;
                    }
                    _ => {}
                }
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    z.len()
}

/// Wo die Zahl aufhört, die bei `i` beginnt. Hinter einem Punkt (`t.0.1`) sind es nur Ziffern.
fn zahl_ende(z: &[char], mut i: usize, nach_punkt: bool) -> usize {
    let ziffern = |z: &[char], mut i: usize| {
        while i < z.len() && (z[i].is_ascii_digit() || z[i] == '_') {
            i += 1;
        }
        i
    };
    if z[i] == '0' && matches!(z.get(i + 1), Some('x' | 'X' | 'b' | 'B')) {
        i += 2;
        while i < z.len() && wort_zeichen(z[i]) {
            i += 1;
        }
        return i;
    }
    i = ziffern(z, i);
    if nach_punkt {
        return i;
    }
    if z.get(i) == Some(&'.') && z.get(i + 1).is_some_and(char::is_ascii_digit) {
        i = ziffern(z, i + 1);
    }
    if matches!(z.get(i), Some('e' | 'E')) {
        let vorzeichen = usize::from(matches!(z.get(i + 1), Some('+' | '-')));
        if z.get(i + 1 + vorzeichen).is_some_and(char::is_ascii_digit) {
            i = ziffern(z, i + 1 + vorzeichen);
        }
    }
    // Was noch dranhängt (5elemente), gehört für den Lexer auch dazu: Er meldet es selbst.
    while i < z.len() && wort_zeichen(z[i]) {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(quelltext: &str) -> String {
        formatiere(quelltext, &Woerterbuch::eingebaut()).unwrap_or_else(|f| panic!("{f}\n{quelltext}"))
    }

    #[test]
    fn einrueckung_nach_bloecken() {
        let wirr = "funktiaun  fakultaet( n zoi )gibt zruck ZOI\nwenn n<=1 daun\n  gib zruck 1 oida\n      passt scho\n gib zruck n*fakultaet(n-1) OIDA\npasst   scho\n";
        assert_eq!(
            form(wirr),
            "FUNKTIAUN fakultaet(n ZOI) GIBT ZRUCK ZOI\n    WENN n <= 1 DAUN\n        GIB ZRUCK 1 OIDA\n    PASST SCHO\n    GIB ZRUCK n * fakultaet(n-1) OIDA\nPASST SCHO\n"
        );
        // SUNST und SUNST WENN stehen so weit drin wie das WENN; alles in einer Zeile öffnet nichts.
        assert_eq!(
            form("WENN a DAUN\nx = 1 OIDA\nSUNST WENN b DAUN\nx = 2 OIDA\nSUNST\nx = 3 OIDA\nPASST SCHO\nWENN a DAUN x = 1 OIDA SUNST x = 2 OIDA PASST SCHO\ny = 0 OIDA\n"),
            "WENN a DAUN\n    x = 1 OIDA\nSUNST WENN b DAUN\n    x = 2 OIDA\nSUNST\n    x = 3 OIDA\nPASST SCHO\nWENN a DAUN x = 1 OIDA SUNST x = 2 OIDA PASST SCHO\ny = 0 OIDA\n"
        );
        // JE NOCHDEM: Die Fälle stehen eins drin, was in ihnen steht, zwei.
        assert_eq!(
            form("JE NOCHDEM f\nBEI Foab.ROT DAUN\nSCHREIB(1) OIDA\nBEI Foab.BLAU, Foab.GRÜN DAUN\nSCHREIB(2) OIDA\nSUNST\nSCHREIB(3) OIDA\nPASST SCHO\nSCHREIB(4) OIDA\n"),
            "JE NOCHDEM f\n    BEI Foab.ROT DAUN\n        SCHREIB(1) OIDA\n    BEI Foab.BLAU, Foab.GRÜN DAUN\n        SCHREIB(2) OIDA\n    SUNST\n        SCHREIB(3) OIDA\nPASST SCHO\nSCHREIB(4) OIDA\n"
        );
        // Klassen, Schnittstellen (Köpfe ohne Rumpf), BEIM BAUN, PROBIER, Schleifen.
        assert_eq!(
            form("SCHNITTSTÖ Laut\nFUNKTIAUN bell() GIBT ZRUCK KETTN\nPASST SCHO\nKLASSE Hund KAUN Laut\nnam KETTN\nBEIM BAUN\nSÖWA.nam = \"x\" OIDA\nPASST SCHO\nFUNKTIAUN bell() GIBT ZRUCK KETTN\nFIA i VON 1 BIS 3 TUA\nSOLONG WOAHR TUA\nHAU OB OIDA\nPASST SCHO\nPASST SCHO\nGIB ZRUCK \"Wuff\" OIDA\nPASST SCHO\nPASST SCHO\nPROBIER x = f()\nSCHREIB(x) OIDA\nWONNS SCHIEFGEHT wos\nSCHREIB(wos.meldung) OIDA\nPASST SCHO\nSOG AU y = PROBIER f() OIDA\n"),
            "SCHNITTSTÖ Laut\n    FUNKTIAUN bell() GIBT ZRUCK KETTN\nPASST SCHO\nKLASSE Hund KAUN Laut\n    nam KETTN\n    BEIM BAUN\n        SÖWA.nam = \"x\" OIDA\n    PASST SCHO\n    FUNKTIAUN bell() GIBT ZRUCK KETTN\n        FIA i VON 1 BIS 3 TUA\n            SOLONG WOAHR TUA\n                HAU OB OIDA\n            PASST SCHO\n        PASST SCHO\n        GIB ZRUCK \"Wuff\" OIDA\n    PASST SCHO\nPASST SCHO\nPROBIER x = f()\n    SCHREIB(x) OIDA\nWONNS SCHIEFGEHT wos\n    SCHREIB(wos.meldung) OIDA\nPASST SCHO\nSOG AU y = PROBIER f() OIDA\n"
        );
    }

    #[test]
    fn funktionen_ohne_namen_und_funktionen_als_typ() {
        // Mit Block: Was drin steht, rückt ein. Kurz mit =>: kein Block. Als Typ: kein Block.
        let quelle = "FUNKTIAUN konto() GIBT ZRUCK (FUNKTIAUN(ZOI), FUNKTIAUN() GIBT ZRUCK ZOI)\nSOG AU stand = 0 OIDA\nSOG AU eizoin = FUNKTIAUN(wia_vü ZOI)\nstand = stand + wia_vü OIDA\nPASST SCHO OIDA\nSOG AU schau = FUNKTIAUN() => stand OIDA\nGIB ZRUCK (eizoin, schau) OIDA\nPASST SCHO\nFUNKTIAUN fia_jedes(zoin LISTN VON ZOI, tua_wos FUNKTIAUN(ZOI))\nPASST SCHO\nfia_jedes([1, 2], FUNKTIAUN(z ZOI)\nSCHREIB(z) OIDA\nPASST SCHO) OIDA\nSOG AU f FUNKTIAUN(ZOI) GIBT ZRUCK ZOI = FUNKTIAUN(x ZOI) => x * 2 OIDA\n";
        assert_eq!(
            form(quelle),
            "FUNKTIAUN konto() GIBT ZRUCK (FUNKTIAUN(ZOI), FUNKTIAUN() GIBT ZRUCK ZOI)\n    SOG AU stand = 0 OIDA\n    SOG AU eizoin = FUNKTIAUN(wia_vü ZOI)\n        stand = stand + wia_vü OIDA\n    PASST SCHO OIDA\n    SOG AU schau = FUNKTIAUN() => stand OIDA\n    GIB ZRUCK (eizoin, schau) OIDA\nPASST SCHO\nFUNKTIAUN fia_jedes(zoin LISTN VON ZOI, tua_wos FUNKTIAUN(ZOI))\nPASST SCHO\nfia_jedes([1, 2], FUNKTIAUN(z ZOI)\n    SCHREIB(z) OIDA\nPASST SCHO) OIDA\nSOG AU f FUNKTIAUN(ZOI) GIBT ZRUCK ZOI = FUNKTIAUN(x ZOI) => x * 2 OIDA\n"
        );
        // Ein Rechenzeichen als Name, und Funktionen aus C ohne Rumpf.
        assert_eq!(
            form("FUNKTIAUN  +( a V,b V ) GIBT ZRUCK V\nGIB ZRUCK V(a.x+b.x) OIDA\nPASST SCHO\nFUNKTIAUN c_abs(x ZOI32) GIBT ZRUCK ZOI32 VON DRAUSSN \"abs\" OIDA\nSCHREIB(1) OIDA\n"),
            "FUNKTIAUN +(a V, b V) GIBT ZRUCK V\n    GIB ZRUCK V(a.x + b.x) OIDA\nPASST SCHO\nFUNKTIAUN c_abs(x ZOI32) GIBT ZRUCK ZOI32 VON DRAUSSN \"abs\" OIDA\nSCHREIB(1) OIDA\n"
        );
    }

    #[test]
    fn abstaende_kommentare_und_texte() {
        // Abstände: nach dem Beistrich, um Rechenzeichen; das Minus und der Abstand vor einer Klammer bleiben.
        assert_eq!(form("SOG AU x=f( 1,2 ,  -3 )+l[ 0 ]*2 OIDA\nWENN (a+b)>3 UND x!=-1 DAUN\nPASST SCHO\nzeichn(1,2,foab :\"rot\") OIDA\nSOG AU t=(1,\"a\").0 OIDA\n"),
            "SOG AU x = f(1, 2, -3) + l[0] * 2 OIDA\nWENN (a + b) > 3 UND x != -1 DAUN\nPASST SCHO\nzeichn(1, 2, foab: \"rot\") OIDA\nSOG AU t = (1, \"a\").0 OIDA\n");
        // Texte und Kommentare bleiben, wie sie sind; ein Kommentar hinter dem Code behält seine Spalte.
        let quelle = "# Ganz oben:   so  lassen\nSOG AU a = \"x  =  1,2\" OIDA   # hinten\n  SOG AU b = $\"{f( \"a\",1 )}  und {a:2}\" OIDA\n/* über\n      zwei Zeilen */\nSOG AU c = 1 OIDA /* dazwischen */\n";
        assert_eq!(
            form(quelle),
            "# Ganz oben:   so  lassen\nSOG AU a = \"x  =  1,2\" OIDA   # hinten\nSOG AU b = $\"{f( \"a\",1 )}  und {a:2}\" OIDA\n/* über\n      zwei Zeilen */\nSOG AU c = 1 OIDA  /* dazwischen */\n"
        );
        // Eine Liste über mehrere Zeilen steht eins weiter drin, die schließende Klammer nicht.
        assert_eq!(form("SOG AU l = [\n1,\n2\n] OIDA\nf(\na,\nb) OIDA\n"), "SOG AU l = [\n    1,\n    2\n] OIDA\nf(\n    a,\n    b) OIDA\n");
        // Leere Zeilen: höchstens zwei, keine am Ende; Zeilenenden bleiben, wie sie waren.
        assert_eq!(form("a = 1 OIDA\n\n\n\n\nb = 2 OIDA   \n\n\n"), "a = 1 OIDA\n\n\nb = 2 OIDA\n");
        assert_eq!(form("WENN a DAUN\r\nx = 1 OIDA\r\nPASST SCHO\r\n"), "WENN a DAUN\r\n    x = 1 OIDA\r\nPASST SCHO\r\n");
        // Was schon passt, bleibt genau so.
        let fertig = "FUNKTIAUN f(a ZOI = 1) GIBT ZRUCK ZOI\n    GIB ZRUCK a + 1 OIDA\nPASST SCHO\n";
        assert_eq!(form(fertig), fertig);
    }

    #[test]
    fn was_nicht_sicher_geht_bleibt_wie_es_ist() {
        let wb = Woerterbuch::eingebaut();
        assert!(formatiere("WENN a DAUN\nx = 1 OIDA\n", &wb).unwrap_err().contains("is no a Block offn"));
        assert!(formatiere("x = 1 OIDA\nPASST SCHO\n", &wb).unwrap_err().contains("der nia aufgaunga is"));
        assert!(formatiere("SOG AU a = \"offen OIDA\n", &wb).unwrap_err().contains("Zeile 1"));
    }

    #[test]
    fn alle_beispiele_und_die_bibliothek_bleiben_dasselbe_programm() {
        // Jede Datei des Projekts lässt sich in Form bringen (die Probe am Ende von `formatiere`
        // stellt sicher, dass dabei dieselben Tokens herauskommen), und zweimal gibt dasselbe wie einmal.
        let wb = Woerterbuch::eingebaut();
        let wurzel = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let mut ordner = vec![wurzel.join("beispiele"), wurzel.join("bibliothek"), wurzel.join("uebersetzer").join("tests").join("programme")];
        let mut anzahl = 0;
        while let Some(o) = ordner.pop() {
            for eintrag in std::fs::read_dir(&o).unwrap().flatten() {
                let pfad = eintrag.path();
                if pfad.is_dir() {
                    ordner.push(pfad);
                } else if pfad.extension().is_some_and(|e| e == "oida") {
                    let text = std::fs::read_to_string(&pfad).unwrap();
                    let einmal = formatiere(&text, &wb).unwrap_or_else(|f| panic!("{}: {f}", pfad.display()));
                    let zweimal = formatiere(&einmal, &wb).unwrap_or_else(|f| panic!("{} (zweites Mal): {f}", pfad.display()));
                    assert_eq!(einmal, zweimal, "{}", pfad.display());
                    anzahl += 1;
                }
            }
        }
        assert!(anzahl > 60, "nur {anzahl} Dateien gefunden");
    }
}
