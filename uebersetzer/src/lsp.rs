//! Ein Language Server: `oida lsp`. Damit kennen auch andere Editoren als VS Code die Sprache
//! (Neovim, Helix, Zed, Emacs, Sublime Text, Kate ...): Fehler beim Tippen, Einfärben,
//! Vorschläge, Beschreibung beim Drüberfahren, Springen zur Stelle, an der etwas angelegt ist,
//! eine Gliederung der Datei und Zammramen.
//!
//! Der Editor startet `oida lsp` und redet mit ihm über die Ein- und Ausgabe, im Language Server
//! Protocol (JSON-RPC, jede Nachricht mit `Content-Length` davor). Was der Server weiß, kommt
//! aus derselben Quelle wie bei VS Code ([`editor::befund`]); was VS Code daraus in JavaScript
//! ausrechnet (welcher Name an einer Stelle gemeint ist, was hinter einem Punkt steht), steht hier
//! noch einmal in Rust.
//!
//! Spalten zählen wie im Protokoll vorgesehen in UTF-16-Einheiten.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use crate::editor::{self, Art, Befund, Eintrag};
use crate::woerterbuch::{Schluessel, Woerterbuch};
use crate::{format, treiber};

// ------------------------------------------------------------------------- JSON

/// Ein Wert in JSON.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Nix,
    Jona(bool),
    Zahl(f64),
    Text(String),
    Liste(Vec<Json>),
    Objekt(Vec<(String, Json)>),
}

static NIX: Json = Json::Nix;

impl Json {
    /// Liest einen Text als JSON.
    pub fn lies(text: &str) -> Result<Json, String> {
        let mut leser = Leser { zeichen: text.chars().collect(), i: 0 };
        let wert = leser.wert()?;
        leser.leer();
        if leser.i < leser.zeichen.len() {
            return Err(format!("Hinter dem JSON steht noch was (Stö {}).", leser.i));
        }
        Ok(wert)
    }

    /// Das Feld mit diesem Namen (oder `Nix`).
    pub fn feld(&self, name: &str) -> &Json {
        match self {
            Json::Objekt(felder) => felder.iter().find(|(n, _)| n == name).map_or(&NIX, |(_, w)| w),
            _ => &NIX,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn zahl(&self) -> Option<f64> {
        match self {
            Json::Zahl(zahl) => Some(*zahl),
            _ => None,
        }
    }

    pub fn liste(&self) -> &[Json] {
        match self {
            Json::Liste(liste) => liste,
            _ => &[],
        }
    }

    /// Schreibt den Wert als JSON-Text.
    pub fn schreib(&self, aus: &mut String) {
        match self {
            Json::Nix => aus.push_str("null"),
            Json::Jona(jo) => aus.push_str(if *jo { "true" } else { "false" }),
            Json::Zahl(zahl) => {
                if zahl.fract() == 0.0 && zahl.abs() < 1e15 {
                    let _ = write!(aus, "{}", *zahl as i64);
                } else {
                    let _ = write!(aus, "{zahl}");
                }
            }
            Json::Text(text) => {
                aus.push('"');
                for c in text.chars() {
                    match c {
                        '"' => aus.push_str("\\\""),
                        '\\' => aus.push_str("\\\\"),
                        '\n' => aus.push_str("\\n"),
                        '\r' => aus.push_str("\\r"),
                        '\t' => aus.push_str("\\t"),
                        c if (c as u32) < 0x20 => {
                            let _ = write!(aus, "\\u{:04x}", c as u32);
                        }
                        c => aus.push(c),
                    }
                }
                aus.push('"');
            }
            Json::Liste(liste) => {
                aus.push('[');
                for (i, wert) in liste.iter().enumerate() {
                    if i > 0 {
                        aus.push(',');
                    }
                    wert.schreib(aus);
                }
                aus.push(']');
            }
            Json::Objekt(felder) => {
                aus.push('{');
                for (i, (name, wert)) in felder.iter().enumerate() {
                    if i > 0 {
                        aus.push(',');
                    }
                    Json::Text(name.clone()).schreib(aus);
                    aus.push(':');
                    wert.schreib(aus);
                }
                aus.push('}');
            }
        }
    }

    pub fn als_text(&self) -> String {
        let mut aus = String::new();
        self.schreib(&mut aus);
        aus
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Json {
        Json::Text(text.to_string())
    }
}
impl From<String> for Json {
    fn from(text: String) -> Json {
        Json::Text(text)
    }
}
impl From<usize> for Json {
    fn from(zahl: usize) -> Json {
        Json::Zahl(zahl as f64)
    }
}
impl From<i64> for Json {
    fn from(zahl: i64) -> Json {
        Json::Zahl(zahl as f64)
    }
}
impl From<bool> for Json {
    fn from(jo: bool) -> Json {
        Json::Jona(jo)
    }
}
impl From<Vec<Json>> for Json {
    fn from(liste: Vec<Json>) -> Json {
        Json::Liste(liste)
    }
}

/// Ein Objekt aus Namen und Werten.
fn obj(felder: Vec<(&str, Json)>) -> Json {
    Json::Objekt(felder.into_iter().map(|(n, w)| (n.to_string(), w)).collect())
}

struct Leser {
    zeichen: Vec<char>,
    i: usize,
}

impl Leser {
    fn leer(&mut self) {
        while self.i < self.zeichen.len() && self.zeichen[self.i].is_whitespace() {
            self.i += 1;
        }
    }

    fn wert(&mut self) -> Result<Json, String> {
        self.leer();
        let Some(&c) = self.zeichen.get(self.i) else { return Err("Das JSON hört mitten drin auf.".to_string()) };
        match c {
            '{' => {
                self.i += 1;
                let mut felder = Vec::new();
                self.leer();
                if self.zeichen.get(self.i) == Some(&'}') {
                    self.i += 1;
                    return Ok(Json::Objekt(felder));
                }
                loop {
                    self.leer();
                    let Json::Text(name) = self.wert()? else { return Err("Im JSON fehlt ein Name.".to_string()) };
                    self.leer();
                    if self.zeichen.get(self.i) != Some(&':') {
                        return Err("Im JSON fehlt ein Doppelpunkt.".to_string());
                    }
                    self.i += 1;
                    felder.push((name, self.wert()?));
                    self.leer();
                    match self.zeichen.get(self.i) {
                        Some(',') => self.i += 1,
                        Some('}') => {
                            self.i += 1;
                            return Ok(Json::Objekt(felder));
                        }
                        _ => return Err("Im JSON fehlt ein Beistrich oder }.".to_string()),
                    }
                }
            }
            '[' => {
                self.i += 1;
                let mut liste = Vec::new();
                self.leer();
                if self.zeichen.get(self.i) == Some(&']') {
                    self.i += 1;
                    return Ok(Json::Liste(liste));
                }
                loop {
                    liste.push(self.wert()?);
                    self.leer();
                    match self.zeichen.get(self.i) {
                        Some(',') => self.i += 1,
                        Some(']') => {
                            self.i += 1;
                            return Ok(Json::Liste(liste));
                        }
                        _ => return Err("Im JSON fehlt ein Beistrich oder ].".to_string()),
                    }
                }
            }
            '"' => {
                self.i += 1;
                let mut text = String::new();
                loop {
                    let Some(&c) = self.zeichen.get(self.i) else { return Err("Ein Text im JSON hört nicht auf.".to_string()) };
                    self.i += 1;
                    match c {
                        '"' => return Ok(Json::Text(text)),
                        '\\' => {
                            let Some(&e) = self.zeichen.get(self.i) else { return Err("Ein Text im JSON hört nicht auf.".to_string()) };
                            self.i += 1;
                            match e {
                                'n' => text.push('\n'),
                                'r' => text.push('\r'),
                                't' => text.push('\t'),
                                'b' => text.push('\u{8}'),
                                'f' => text.push('\u{c}'),
                                'u' => {
                                    let einheit = |leser: &mut Leser| -> Result<u32, String> {
                                        let hex: String = leser.zeichen.get(leser.i..leser.i + 4).unwrap_or(&[]).iter().collect();
                                        leser.i += 4;
                                        u32::from_str_radix(&hex, 16).map_err(|_| "Ein \\u im JSON stimmt nicht.".to_string())
                                    };
                                    let erste = einheit(self)?;
                                    let zeichen = if (0xD800..0xDC00).contains(&erste) && self.zeichen.get(self.i) == Some(&'\\') {
                                        self.i += 2;
                                        let zweite = einheit(self)?;
                                        char::decode_utf16([erste as u16, zweite as u16]).next().and_then(Result::ok)
                                    } else {
                                        char::from_u32(erste)
                                    };
                                    text.push(zeichen.unwrap_or('\u{fffd}'));
                                }
                                anderes => text.push(anderes),
                            }
                        }
                        c => text.push(c),
                    }
                }
            }
            't' | 'f' | 'n' => {
                for (wort, wert) in [("true", Json::Jona(true)), ("false", Json::Jona(false)), ("null", Json::Nix)] {
                    let da: String = self.zeichen.get(self.i..self.i + wort.len()).unwrap_or(&[]).iter().collect();
                    if da == wort {
                        self.i += wort.len();
                        return Ok(wert);
                    }
                }
                Err(format!("Im JSON steht was Unbekanntes (Stö {}).", self.i))
            }
            _ => {
                let anfang = self.i;
                while self.i < self.zeichen.len() && matches!(self.zeichen[self.i], '0'..='9' | '-' | '+' | '.' | 'e' | 'E') {
                    self.i += 1;
                }
                let text: String = self.zeichen[anfang..self.i].iter().collect();
                text.parse().map(Json::Zahl).map_err(|_| format!("Im JSON steht was Unbekanntes (Stö {anfang})."))
            }
        }
    }
}

// --------------------------------------------------------------- Dateien und Adressen

fn hex(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|z| z as u8)
}

/// Aus `file:///C:/Users/x/a%20b.oida` wird `C:/Users/x/a b.oida`.
pub fn uri_zu_pfad(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut roh = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let (Some(hoch), Some(tief)) = (bytes.get(i + 1).and_then(|b| hex(*b)), bytes.get(i + 2).and_then(|b| hex(*b)))
        {
            roh.push(hoch * 16 + tief);
            i += 3;
            continue;
        }
        roh.push(bytes[i]);
        i += 1;
    }
    let pfad = String::from_utf8(roh).ok()?;
    // Unter Windows: "/C:/..." ohne den Schrägstrich vorne.
    let b = pfad.as_bytes();
    if cfg!(windows) && b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
        return Some(PathBuf::from(&pfad[1..]));
    }
    Some(PathBuf::from(pfad))
}

/// Die Adresse einer Datei, wie sie ein Editor schickt.
pub fn pfad_zu_uri(pfad: &Path) -> String {
    let ganz = std::path::absolute(pfad).unwrap_or_else(|_| pfad.to_path_buf());
    let text = ganz.to_string_lossy().replace('\\', "/");
    let mut aus = String::from("file://");
    if !text.starts_with('/') {
        aus.push('/');
    }
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/' | b':') {
            aus.push(byte as char);
        } else {
            let _ = write!(aus, "%{byte:02X}");
        }
    }
    aus
}

// ------------------------------------------------------------- Zählen in UTF-16

/// Wie viele UTF-16-Einheiten ein Text hat.
fn laenge16(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Das Stück eines Texts von der UTF-16-Stelle `von` bis vor `bis`.
fn stueck16(text: &str, von: usize, bis: usize) -> String {
    let mut stelle = 0;
    let mut aus = String::new();
    for c in text.chars() {
        if stelle >= von && stelle < bis {
            aus.push(c);
        }
        stelle += c.len_utf16();
    }
    aus
}

/// Die Byte-Stelle zu einer Position (Zeile, UTF-16-Spalte) in einem Text.
fn byte_stelle(text: &str, zeile: usize, spalte: usize) -> usize {
    let mut anfang = 0;
    for _ in 0..zeile {
        match text[anfang..].find('\n') {
            Some(n) => anfang += n + 1,
            None => return text.len(),
        }
    }
    let mut stelle = 0;
    for (i, c) in text[anfang..].char_indices() {
        if stelle >= spalte || c == '\n' {
            return anfang + i;
        }
        stelle += c.len_utf16();
    }
    text.len()
}

fn ist_wortzeichen(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn zeilen_von(text: &str) -> Vec<String> {
    text.split('\n').map(|z| z.strip_suffix('\r').unwrap_or(z).to_string()).collect()
}

fn position(zeile: usize, spalte: usize) -> Json {
    obj(vec![("line", zeile.into()), ("character", spalte.into())])
}

fn bereich(zeile: usize, von: usize, bis_zeile: usize, bis: usize) -> Json {
    obj(vec![("start", position(zeile, von)), ("end", position(bis_zeile, bis))])
}

// ------------------------------------------------- Was der Editor aus den Namen ausrechnet
//
// Wie in vscode/extension.js (dort ist es ausführlicher erklärt): Der Compiler meldet zu
// Feldern, Parametern und Funktionen den Typ in kurzer Schreibweise (`[?Punkt]`), zu Variablen
// ohne Typ, womit sie anfangen (eine Kette wie ["spü", "gegna", "[]"]). Daraus wird hier
// ausgerechnet, was an einer Stelle gemeint ist und was hinter einem Punkt steht.

/// Zum Nachschlagen: Typen, Felder, Methoden und Funktionen nach Namen.
struct Wissen<'a> {
    namen: &'a [Eintrag],
    typen: HashMap<&'a str, &'a Eintrag>,
    felder: HashMap<(&'a str, &'a str), &'a Eintrag>,
    methoden: HashMap<(&'a str, &'a str), &'a Eintrag>,
    funktionen: HashMap<(&'a str, &'a str), &'a Eintrag>,
    raeume: HashSet<&'a str>,
}

impl<'a> Wissen<'a> {
    fn aus(namen: &'a [Eintrag]) -> Wissen<'a> {
        let mut w = Wissen {
            namen,
            typen: HashMap::new(),
            felder: HashMap::new(),
            methoden: HashMap::new(),
            funktionen: HashMap::new(),
            raeume: HashSet::new(),
        };
        for n in namen {
            if !n.raum.is_empty() {
                w.raeume.insert(&n.raum);
            }
            match n.art {
                "typ" => {
                    w.typen.insert(&n.name, n);
                }
                "feld" => {
                    w.felder.insert((&n.zu, &n.name), n);
                }
                "methode" => {
                    w.methoden.insert((&n.zu, &n.name), n);
                }
                "funktion" => {
                    w.funktionen.insert((&n.raum, &n.name), n);
                }
                _ => {}
            }
        }
        w
    }

    /// Eine Klasse und alle, von denen sie erbt (sie selbst zuerst).
    fn ahnen(&self, name: &str) -> Vec<String> {
        let mut aus: Vec<String> = Vec::new();
        let mut jetzt = name.to_string();
        while !jetzt.is_empty() && !aus.contains(&jetzt) {
            let Some(typ) = self.typen.get(jetzt.as_str()) else { break };
            aus.push(jetzt.clone());
            jetzt = typ.eltern.clone();
        }
        aus
    }

    /// Die Funktion oder Methode dieser Datei, in der die Zeile liegt (ein TESTFOI zählt auch).
    fn funktion_um(&self, zeile: u32) -> Option<&'a Eintrag> {
        self.namen
            .iter()
            .find(|n| matches!(n.art, "funktion" | "methode" | "test") && n.aus.is_empty() && n.von <= zeile && zeile <= n.bis)
    }

    /// Die Variable mit diesem Namen, die in der Zeile gilt (die zuletzt angelegte).
    fn variable_hier(&self, name: &str, zeile: u32, ohne: Option<&Eintrag>) -> Option<&'a Eintrag> {
        let drin = self.funktion_um(zeile);
        let mut beste: Option<&'a Eintrag> = None;
        for n in self.namen {
            let nicht_die = ohne.is_none_or(|o| !std::ptr::eq(o, n));
            if n.art == "variable" && n.name == name && nicht_die && gilt_hier(n, zeile, drin.is_some()) && beste.is_none_or(|b| n.von >= b.von) {
                beste = Some(n);
            }
        }
        beste
    }

    fn typ_der_variable(&self, v: &Eintrag, tiefe: usize) -> Option<String> {
        if !v.typ.is_empty() {
            return Some(v.typ.clone());
        }
        let typ = self.typ_von_kette(&v.kette, v.von, tiefe + 1, Some(v));
        if v.jedes { typ.and_then(|t| element_von(&t)) } else { typ }
    }

    /// Der Typ einer Kette wie ["spü", "gegna", "[]", "nam"] in dieser Zeile.
    fn typ_von_kette(&self, kette: &[String], zeile: u32, tiefe: usize, ohne: Option<&Eintrag>) -> Option<String> {
        if kette.is_empty() || tiefe > 12 {
            return None;
        }
        let mut kette = kette;
        let mut raum = "";
        if kette.len() >= 2 && self.raeume.contains(kette[0].as_str()) && self.variable_hier(&kette[0], zeile, ohne).is_none() {
            raum = &kette[0];
            kette = &kette[1..];
        }
        let erstes = &kette[0];
        let mut typ = if erstes == "@" {
            // MEI: die Klasse der Methode, in der wir stehen.
            self.funktion_um(zeile).filter(|f| f.art == "methode").map(|f| f.zu.clone())
        } else if let Some(name) = erstes.strip_suffix("()") {
            if self.typen.contains_key(name) {
                Some(name.to_string())
            } else {
                self.funktionen.get(&(raum, name)).map(|f| f.typ.clone()).filter(|t| !t.is_empty())
            }
        } else {
            self.variable_hier(erstes, zeile, ohne).and_then(|v| self.typ_der_variable(v, tiefe))
        };
        for schritt in &kette[1..] {
            let t = typ.clone()?;
            if schritt == "?" {
                return None;
            }
            if schritt == "[]" {
                typ = element_von(&t);
                continue;
            }
            let (ruf, name) = match schritt.strip_suffix("()") {
                Some(name) => (true, name),
                None => (false, schritt.as_str()),
            };
            let mut gefunden = None;
            for klasse in self.ahnen(ohne_vielleicht(&t)) {
                let tabelle = if ruf { &self.methoden } else { &self.felder };
                if let Some(g) = tabelle.get(&(klasse.as_str(), name)) {
                    gefunden = Some(*g);
                    break;
                }
            }
            typ = gefunden.map(|g| g.typ.clone()).filter(|t| !t.is_empty());
        }
        typ
    }
}

/// Gilt die Variable in dieser Zeile? Eine aus einer Funktion nur dort, eine aus dem
/// Hauptprogramm nur außerhalb der Funktionen und erst, wenn sie angelegt ist.
fn gilt_hier(n: &Eintrag, zeile: u32, drin: bool) -> bool {
    if n.innen { n.von <= zeile && zeile <= n.bis } else { !drin && n.von <= zeile }
}

fn ohne_vielleicht(typ: &str) -> &str {
    typ.trim_start_matches('?')
}

/// Was in einer Liste oder einem Verzeichnis steckt: aus [T] wird T, aus {K:V} wird V.
fn element_von(typ: &str) -> Option<String> {
    let t = ohne_vielleicht(typ);
    if t.starts_with('[') && t.ends_with(']') && t.len() > 2 {
        return Some(t[1..t.len() - 1].to_string());
    }
    if t.starts_with('{') && t.ends_with('}') {
        let innen = &t[1..t.len() - 1];
        // Der Doppelpunkt auf der obersten Ebene trennt Schlüssel und Wert.
        let mut tiefe = 0;
        for (i, c) in innen.char_indices() {
            match c {
                '[' | '{' => tiefe += 1,
                ']' | '}' => tiefe -= 1,
                ':' if tiefe == 0 => return Some(innen[i + 1..].to_string()).filter(|v| !v.is_empty()),
                _ => {}
            }
        }
    }
    None
}

/// Jeder Name nur einmal; kommt er in mehreren Klassen vor, stehen alle dabei.
fn ohne_doppelte(namen: &[&Eintrag]) -> Vec<Eintrag> {
    let mut aus: Vec<Eintrag> = Vec::new();
    for n in namen {
        match aus.iter_mut().find(|a| a.art == n.art && a.name == n.name) {
            None => aus.push((*n).clone()),
            Some(schon) => {
                if !n.zu.is_empty() && !schon.zu.split(", ").any(|z| z == n.zu) {
                    schon.zu = format!("{}, {}", schon.zu, n.zu);
                }
            }
        }
    }
    aus
}

/// Liest den Text vor einem Punkt von hinten als Kette: "  spü.gegna[i].such(1)" wird zu
/// ["spü", "gegna", "[]", "such()"]. `selbst` sind die Wörter für MEI (groß geschrieben).
fn kette_vor_dem_punkt(text: &str, selbst: &[String]) -> Option<Vec<String>> {
    let z: Vec<char> = text.chars().collect();
    let mut kette: Vec<String> = Vec::new();
    let mut i = z.len();
    loop {
        while i > 0 && z[i - 1].is_whitespace() {
            i -= 1;
        }
        let mut hinten: Vec<&str> = Vec::new();
        while i > 0 && (z[i - 1] == ')' || z[i - 1] == ']') {
            let zu = z[i - 1];
            let auf = if zu == ')' { '(' } else { '[' };
            let mut tiefe = 0;
            let mut j = i;
            while j > 0 {
                j -= 1;
                if z[j] == ')' || z[j] == ']' {
                    tiefe += 1;
                } else if z[j] == '(' || z[j] == '[' {
                    tiefe -= 1;
                    if tiefe == 0 {
                        break;
                    }
                }
            }
            if tiefe != 0 || z[j] != auf {
                return None;
            }
            hinten.insert(0, if zu == ')' { "()" } else { "[]" });
            i = j;
            while i > 0 && z[i - 1].is_whitespace() {
                i -= 1;
            }
        }
        let ende = i;
        while i > 0 && ist_wortzeichen(z[i - 1]) {
            i -= 1;
        }
        if i == ende || z[i].is_numeric() {
            return None;
        }
        let name: String = z[i..ende].iter().collect();
        let mut teile = vec![if selbst.contains(&name.to_uppercase()) { "@".to_string() } else { name }];
        for h in hinten {
            if h == "[]" {
                teile.push("[]".to_string());
            } else if teile.len() == 1 && teile[0] != "@" {
                teile[0].push_str("()");
            } else {
                teile.push("?".to_string());
            }
        }
        teile.extend(kette);
        kette = teile;
        while i > 0 && z[i - 1].is_whitespace() {
            i -= 1;
        }
        if i > 0 && z[i - 1] == '.' {
            i -= 1;
            continue;
        }
        return Some(kette);
    }
}

/// Die Wörter des Wörterbuchs zu einem festen Wort ("THIS", "FUNCTION" ...).
fn woerter_fuer<'a>(wb: &'a Woerterbuch, fest: &str) -> &'a [String] {
    Schluessel::ALLE.iter().find(|(_, f)| *f == fest).map_or(&[], |(s, _)| wb.varianten(*s))
}

/// Das erste Wort des Wörterbuchs zu einem festen Wort.
fn wort(wb: &Woerterbuch, fest: &str) -> String {
    woerter_fuer(wb, fest).first().cloned().unwrap_or_else(|| fest.to_string())
}

/// Was hinter dem Punkt steht. `vor` ist der Text der Zeile bis vor den Punkt.
fn glieder_hinter_punkt(namen: &[Eintrag], wb: &Woerterbuch, vor: &str, zeile: u32) -> Vec<Eintrag> {
    let selbst: Vec<String> = woerter_fuer(wb, "THIS").iter().map(|w| w.to_uppercase()).collect();
    let Some(kette) = kette_vor_dem_punkt(vor, &selbst) else { return Vec::new() };
    let w = Wissen::aus(namen);
    let ist_raum = w.raeume.contains(kette[0].as_str()) && w.variable_hier(&kette[0], zeile, None).is_none();
    if kette.len() == 1 && ist_raum {
        return namen.iter().filter(|n| n.raum == kette[0] && matches!(n.art, "funktion" | "typ" | "fix")).cloned().collect();
    }
    if kette.len() == 2 && ist_raum {
        let werte: Vec<Eintrag> = namen.iter().filter(|n| n.art == "wert" && n.zu == kette[1] && n.raum == kette[0]).cloned().collect();
        if !werte.is_empty() {
            return werte;
        }
    }
    if kette.len() == 1 && w.variable_hier(&kette[0], zeile, None).is_none() {
        let werte: Vec<Eintrag> = namen.iter().filter(|n| n.art == "wert" && n.zu == kette[0] && n.raum.is_empty()).cloned().collect();
        if !werte.is_empty() {
            return werte;
        }
    }
    // Was GHEIM ist, gibt es nur in den Methoden der Klasse selbst.
    let hier = w.funktion_um(zeile).filter(|f| f.art == "methode").map_or("", |f| f.zu.as_str());
    let alle: Vec<&Eintrag> = namen.iter().filter(|n| matches!(n.art, "feld" | "methode") && (!n.gheim || n.zu == hier)).collect();
    let Some(typ) = w.typ_von_kette(&kette, zeile, 0, None) else {
        // Nicht auszurechnen: dann lieber alles als nichts.
        return ohne_doppelte(&alle);
    };
    let klasse = ohne_vielleicht(&typ);
    if klasse == "ERROR" {
        return vec![Eintrag {
            name: "meldung".to_string(),
            art: "feld",
            text: format!("meldung {}", wort(wb, "TEXT")),
            doku: "Was schiefgegangen ist.".to_string(),
            zu: wort(wb, "ERROR"),
            ..Eintrag::default()
        }];
    }
    let mut gefunden: Vec<Eintrag> = Vec::new();
    for k in w.ahnen(klasse) {
        for n in &alle {
            if n.zu == k && !gefunden.iter().any(|g| g.art == n.art && g.name == n.name) {
                gefunden.push((*n).clone());
            }
        }
    }
    gefunden
}

/// Ein Name an einer Stelle: der Name, wo er anfängt und aufhört (Spalten in UTF-16).
struct Wort {
    name: String,
    von: usize,
    bis: usize,
}

fn name_bei(zeilen: &[String], befund: &Befund, zeile: usize, spalte: usize) -> Option<Wort> {
    befund.tokens.iter().find_map(|&(z, s, l, art)| {
        let ist_name = matches!(art, Art::Typ | Art::Funktion | Art::Variable | Art::Feld);
        (z == zeile && s <= spalte && spalte <= s + l && ist_name).then(|| Wort { name: stueck16(&zeilen[z], s, s + l), von: s, bis: s + l })
    })
}

/// Was der Name an dieser Stelle meint: die Einträge dazu (meist einer).
fn dinge_bei(zeilen: &[String], befund: &Befund, wb: &Woerterbuch, zeile: usize, wort: &Wort) -> Vec<Eintrag> {
    let namen = &befund.namen;
    if let Some(hier) = namen.iter().find(|n| n.datei.is_empty() && n.zeile as usize == zeile && n.spalte as usize == wort.von && n.name == wort.name) {
        return vec![hier.clone()];
    }
    let davor = stueck16(&zeilen[zeile], 0, wort.von);
    let ohne_leer = davor.trim_end();
    if let Some(vor) = ohne_leer.strip_suffix('.') {
        return glieder_hinter_punkt(namen, wb, vor, zeile as u32).into_iter().filter(|n| n.name == wort.name).collect();
    }
    let w = Wissen::aus(namen);
    if let Some(v) = w.variable_hier(&wort.name, zeile as u32, None) {
        return vec![v.clone()];
    }
    namen
        .iter()
        .filter(|n| matches!(n.art, "funktion" | "typ" | "fix") && n.raum.is_empty() && n.name == wort.name)
        .take(1)
        .cloned()
        .collect()
}

/// Ein Typ aus der kurzen Schreibweise des Compilers (`[?Punkt]`) in den Wörtern der Sprache.
fn typ_in_worten(typ: &str, wb: &Woerterbuch) -> String {
    if typ.is_empty() {
        return String::new();
    }
    if let Some(rest) = typ.strip_prefix('?') {
        return format!("{} {}", wort(wb, "MAYBE"), typ_in_worten(rest, wb));
    }
    if typ.starts_with('[') && typ.ends_with(']') {
        return format!("{} {} {}", wort(wb, "LIST"), wort(wb, "FROM"), typ_in_worten(&typ[1..typ.len() - 1], wb));
    }
    if typ.starts_with('{') && typ.ends_with('}') {
        let innen = &typ[1..typ.len() - 1];
        let mut tiefe = 0;
        for (i, c) in innen.char_indices() {
            match c {
                '[' | '{' => tiefe += 1,
                ']' | '}' => tiefe -= 1,
                ':' if tiefe == 0 => {
                    return format!(
                        "{} {} {} {} {}",
                        wort(wb, "MAP"),
                        wort(wb, "FROM"),
                        typ_in_worten(&innen[..i], wb),
                        wort(wb, "AND"),
                        typ_in_worten(&innen[i + 1..], wb)
                    );
                }
                _ => {}
            }
        }
        return wort(wb, "MAP");
    }
    if matches!(typ, "INT" | "FLOAT" | "BOOLEAN" | "TEXT" | "ERROR") {
        return wort(wb, typ);
    }
    if typ == "FN" { wort(wb, "FUNCTION") } else { typ.to_string() }
}

/// Was beim Drüberfahren zu einem Ding dasteht (Markdown).
fn beschreibung(n: &Eintrag, namen: &[Eintrag], wb: &Woerterbuch) -> String {
    let w = Wissen::aus(namen);
    let block = |text: &str| format!("```oida\n{text}\n```\n");
    let mut aus;
    let mut dazu = String::new();
    match n.art {
        "funktion" | "methode" => {
            aus = block(&format!("{} {}", wort(wb, "FUNCTION"), n.text));
            if n.art == "methode" {
                dazu = format!("Methode von {}", n.zu);
            }
        }
        "typ" => {
            let kreis = w.ahnen(&n.name);
            let innen: Vec<&Eintrag> = namen
                .iter()
                .filter(|f| (f.art == "feld" && kreis.contains(&f.zu)) || (f.art == "wert" && f.zu == n.name))
                .collect();
            let mut zeilen = vec![n.text.clone()];
            zeilen.extend(innen.iter().take(12).map(|f| format!("    {}", if f.art == "wert" { &f.name } else { &f.text })));
            if innen.len() > 12 {
                zeilen.push("    ...".to_string());
            }
            aus = block(&zeilen.join("\n"));
        }
        "variable" => {
            let typ = typ_in_worten(&w.typ_der_variable(n, 0).unwrap_or_default(), wb);
            aus = block(&if typ.is_empty() { n.name.clone() } else { format!("{} {typ}", n.name) });
            dazu = if n.text.starts_with("Parameter") { n.text.clone() } else { format!("Variable, angelegt in Zeile {}: `{}`", n.zeile + 1, n.text) };
        }
        "feld" => {
            aus = block(&n.text);
            dazu = format!("Feld von {}", n.zu);
        }
        _ => {
            aus = block(&n.text);
            if n.art == "wert" {
                dazu = format!("Wert der Aufzählung {}", n.zu);
            }
        }
    }
    if !n.doku.is_empty() {
        aus.push_str(&n.doku);
        aus.push('\n');
    }
    let woher = if n.aus.is_empty() { String::new() } else { format!("aus {}", n.aus) };
    let unten: Vec<&str> = [dazu.as_str(), woher.as_str()].into_iter().filter(|t| !t.is_empty()).collect();
    if !unten.is_empty() {
        let _ = write!(aus, "\n*{}*", unten.join(", "));
    }
    aus
}

// --------------------------------------------------------------------- Der Server

/// Die Arten beim Einfärben, in der Reihenfolge von [`Art`].
const LEGENDE: [&str; 9] = ["keyword", "type", "function", "variable", "number", "string", "enumMember", "operator", "property"];

struct Dokument {
    text: String,
    version: i64,
    befund: Option<Befund>,
}

struct Server<W: Write> {
    wb: Woerterbuch,
    dokumente: HashMap<String, Dokument>,
    aus: W,
    /// `shutdown` ist gekommen: Danach kommt nur noch `exit`.
    beendet: bool,
    /// Der Editor kann Vorschläge mit Platzhaltern (für die Parameter einer Funktion).
    schnipsel: bool,
}

/// Liest eine Nachricht (ohne ihren Kopf). `None`: Die Eingabe ist zu Ende.
fn lies_nachricht(ein: &mut impl BufRead) -> Option<Option<String>> {
    let mut laenge: Option<usize> = None;
    loop {
        let mut zeile = String::new();
        if ein.read_line(&mut zeile).ok()? == 0 {
            return None;
        }
        let zeile = zeile.trim_end();
        if zeile.is_empty() {
            break;
        }
        if let Some((name, wert)) = zeile.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            laenge = wert.trim().parse().ok();
        }
    }
    let Some(laenge) = laenge else { return Some(None) };
    let mut puffer = vec![0u8; laenge];
    ein.read_exact(&mut puffer).ok()?;
    Some(String::from_utf8(puffer).ok())
}

impl<W: Write> Server<W> {
    fn schick(&mut self, nachricht: Json) {
        let text = nachricht.als_text();
        let _ = write!(self.aus, "Content-Length: {}\r\n\r\n{text}", text.len());
        let _ = self.aus.flush();
    }

    fn antworte(&mut self, id: &Json, ergebnis: Json) {
        self.schick(obj(vec![("jsonrpc", "2.0".into()), ("id", id.clone()), ("result", ergebnis)]));
    }

    fn fehler(&mut self, id: &Json, code: i64, meldung: &str) {
        let fehler = obj(vec![("code", code.into()), ("message", meldung.into())]);
        self.schick(obj(vec![("jsonrpc", "2.0".into()), ("id", id.clone()), ("error", fehler)]));
    }

    fn melde(&mut self, methode: &str, parameter: Json) {
        self.schick(obj(vec![("jsonrpc", "2.0".into()), ("method", methode.into()), ("params", parameter)]));
    }

    /// Der Text eines Dokuments: aus dem Editor, wenn er es offen hat, sonst von der Platte.
    fn text_von(&self, uri: &str) -> Option<String> {
        match self.dokumente.get(uri) {
            Some(dokument) => Some(dokument.text.clone()),
            None => std::fs::read_to_string(uri_zu_pfad(uri)?).ok(),
        }
    }

    /// Die Wörter für ein Dokument: bei einer .eoida-Datei die englischen.
    fn woerter(&self, uri: &str) -> Woerterbuch {
        self.wb.fuer_datei(uri_zu_pfad(uri).as_deref()).clone()
    }

    /// Der Befund zu einem Dokument (einmal ausgerechnet, bis es sich ändert).
    fn befund(&mut self, uri: &str) -> Option<(&Befund, Vec<String>)> {
        if !self.dokumente.contains_key(uri) {
            let text = std::fs::read_to_string(uri_zu_pfad(uri)?).ok()?;
            self.dokumente.insert(uri.to_string(), Dokument { text, version: 0, befund: None });
        }
        let pfad = uri_zu_pfad(uri);
        let dokument = self.dokumente.get_mut(uri)?;
        if dokument.befund.is_none() {
            dokument.befund = Some(editor::befund(&dokument.text, &self.wb, pfad.as_deref()));
        }
        let zeilen = zeilen_von(&dokument.text);
        Some((dokument.befund.as_ref()?, zeilen))
    }

    fn zeige_fehler(&mut self, uri: &str) {
        let Some((befund, _)) = self.befund(uri) else { return };
        let fehler: Vec<Json> = befund
            .fehler
            .iter()
            .map(|(zeile, spalte, laenge, meldung)| {
                obj(vec![
                    ("range", bereich(*zeile, *spalte, *zeile, spalte + laenge)),
                    ("severity", 1usize.into()),
                    ("source", "oida".into()),
                    ("message", meldung.as_str().into()),
                ])
            })
            .collect();
        let version = self.dokumente.get(uri).map_or(0, |d| d.version);
        self.melde("textDocument/publishDiagnostics", obj(vec![("uri", uri.into()), ("version", version.into()), ("diagnostics", fehler.into())]));
    }

    /// Bearbeitet eine Nachricht. Gibt einen Code zurück, wenn der Server aufhören soll.
    fn bearbeite(&mut self, nachricht: &Json) -> Option<i32> {
        let methode = nachricht.feld("method").text().unwrap_or("");
        let id = nachricht.feld("id");
        let ist_anfrage = *id != Json::Nix;
        let p = nachricht.feld("params");
        let uri = p.feld("textDocument").feld("uri").text().unwrap_or("").to_string();
        if self.beendet && ist_anfrage && methode != "exit" {
            self.fehler(id, -32600, "Der Server hört schon auf.");
            return None;
        }
        match methode {
            "initialize" => {
                self.schnipsel = p.feld("capabilities").feld("textDocument").feld("completion").feld("completionItem").feld("snippetSupport")
                    == &Json::Jona(true);
                let legende = obj(vec![("tokenTypes", LEGENDE.iter().map(|t| Json::from(*t)).collect::<Vec<_>>().into()), ("tokenModifiers", Json::Liste(Vec::new()))]);
                let faehig = obj(vec![
                    ("positionEncoding", "utf-16".into()),
                    (
                        "textDocumentSync",
                        obj(vec![("openClose", true.into()), ("change", 1usize.into()), ("save", obj(vec![("includeText", false.into())]))]),
                    ),
                    ("hoverProvider", true.into()),
                    ("definitionProvider", true.into()),
                    ("documentSymbolProvider", true.into()),
                    ("documentFormattingProvider", true.into()),
                    ("completionProvider", obj(vec![("triggerCharacters", vec![Json::from(".")].into())])),
                    ("semanticTokensProvider", obj(vec![("legend", legende), ("full", true.into())])),
                ]);
                let wer = obj(vec![("name", "oida".into()), ("version", env!("CARGO_PKG_VERSION").into())]);
                self.antworte(id, obj(vec![("capabilities", faehig), ("serverInfo", wer)]));
            }
            "shutdown" => {
                self.beendet = true;
                self.antworte(id, Json::Nix);
            }
            "exit" => return Some(if self.beendet { 0 } else { 1 }),
            "textDocument/didOpen" => {
                let dokument = p.feld("textDocument");
                let text = dokument.feld("text").text().unwrap_or("").to_string();
                let version = dokument.feld("version").zahl().unwrap_or(0.0) as i64;
                self.dokumente.insert(uri.clone(), Dokument { text, version, befund: None });
                self.zeige_fehler(&uri);
            }
            "textDocument/didChange" => {
                let version = p.feld("textDocument").feld("version").zahl().unwrap_or(0.0) as i64;
                let mut text = self.text_von(&uri).unwrap_or_default();
                for aenderung in p.feld("contentChanges").liste() {
                    let neu = aenderung.feld("text").text().unwrap_or("");
                    let r = aenderung.feld("range");
                    if *r == Json::Nix {
                        text = neu.to_string();
                    } else {
                        let stelle = |pos: &Json| {
                            let zeile = pos.feld("line").zahl().unwrap_or(0.0) as usize;
                            let spalte = pos.feld("character").zahl().unwrap_or(0.0) as usize;
                            byte_stelle(&text, zeile, spalte)
                        };
                        let (von, bis) = (stelle(r.feld("start")), stelle(r.feld("end")));
                        text.replace_range(von..bis.max(von), neu);
                    }
                }
                self.dokumente.insert(uri.clone(), Dokument { text, version, befund: None });
                self.zeige_fehler(&uri);
            }
            "textDocument/didSave" => {
                // Eine andere Datei, die diese dazuholt, kann sich geändert haben: alles neu.
                for dokument in self.dokumente.values_mut() {
                    dokument.befund = None;
                }
                let offen: Vec<String> = self.dokumente.keys().cloned().collect();
                for uri in offen {
                    self.zeige_fehler(&uri);
                }
            }
            "textDocument/didClose" => {
                self.dokumente.remove(&uri);
                self.melde("textDocument/publishDiagnostics", obj(vec![("uri", uri.as_str().into()), ("diagnostics", Json::Liste(Vec::new()))]));
            }
            "textDocument/semanticTokens/full" => {
                let ergebnis = match self.befund(&uri) {
                    Some((befund, _)) => {
                        let mut daten = Vec::new();
                        let (mut zeile, mut spalte) = (0, 0);
                        for &(z, s, l, art) in &befund.tokens {
                            let neu_spalte = if z == zeile { s - spalte.min(s) } else { s };
                            daten.extend([Json::from(z - zeile), neu_spalte.into(), l.into(), (art as usize).into(), 0usize.into()]);
                            (zeile, spalte) = (z, s);
                        }
                        obj(vec![("data", daten.into())])
                    }
                    None => Json::Nix,
                };
                self.antworte(id, ergebnis);
            }
            "textDocument/hover" => {
                let ergebnis = self.schwebe_text(&uri, p);
                self.antworte(id, ergebnis);
            }
            "textDocument/definition" => {
                let ergebnis = self.definition(&uri, p);
                self.antworte(id, ergebnis);
            }
            "textDocument/completion" => {
                let ergebnis = self.vorschlaege(&uri, p);
                self.antworte(id, ergebnis);
            }
            "textDocument/documentSymbol" => {
                let ergebnis = self.gliederung(&uri);
                self.antworte(id, ergebnis);
            }
            "textDocument/formatting" => {
                let ergebnis = self.zammramen(&uri);
                self.antworte(id, ergebnis);
            }
            _ if ist_anfrage => self.fehler(id, -32601, &format!("{methode} kann der OIDA-Server ned.")),
            // Andere Mitteilungen ($/cancelRequest, workspace/didChangeConfiguration ...) braucht er nicht.
            _ => {}
        }
        None
    }

    fn stelle(p: &Json) -> (usize, usize) {
        let pos = p.feld("position");
        (pos.feld("line").zahl().unwrap_or(0.0) as usize, pos.feld("character").zahl().unwrap_or(0.0) as usize)
    }

    fn schwebe_text(&mut self, uri: &str, p: &Json) -> Json {
        let (zeile, spalte) = Self::stelle(p);
        let wb = self.woerter(uri);
        let Some((befund, zeilen)) = self.befund(uri) else { return Json::Nix };
        if zeile >= zeilen.len() {
            return Json::Nix;
        }
        let Some(wort) = name_bei(&zeilen, befund, zeile, spalte) else { return Json::Nix };
        let dinge = dinge_bei(&zeilen, befund, &wb, zeile, &wort);
        if dinge.is_empty() {
            return Json::Nix;
        }
        let text: Vec<String> = dinge.iter().take(3).map(|n| beschreibung(n, &befund.namen, &wb)).collect();
        obj(vec![
            ("contents", obj(vec![("kind", "markdown".into()), ("value", text.join("\n---\n").into())])),
            ("range", bereich(zeile, wort.von, zeile, wort.bis)),
        ])
    }

    fn definition(&mut self, uri: &str, p: &Json) -> Json {
        let (zeile, spalte) = Self::stelle(p);
        let wb = self.woerter(uri);
        let Some((befund, zeilen)) = self.befund(uri) else { return Json::Nix };
        if zeile >= zeilen.len() {
            return Json::Nix;
        }
        let Some(wort) = name_bei(&zeilen, befund, zeile, spalte) else { return Json::Nix };
        let orte: Vec<Json> = dinge_bei(&zeilen, befund, &wb, zeile, &wort)
            .iter()
            .filter_map(|n| {
                let ziel = if n.datei.is_empty() {
                    uri.to_string()
                } else if let Some(teil) = n.datei.strip_prefix("oida:") {
                    pfad_zu_uri(&treiber::bibliothek_datei(teil)?)
                } else {
                    pfad_zu_uri(Path::new(&n.datei))
                };
                let (z, s) = (n.zeile as usize, n.spalte as usize);
                Some(obj(vec![("uri", ziel.into()), ("range", bereich(z, s, z, s + laenge16(&n.name)))]))
            })
            .collect();
        orte.into()
    }

    fn vorschlaege(&mut self, uri: &str, p: &Json) -> Json {
        const FUNKTION: usize = 3;
        const METHODE: usize = 2;
        const FELD: usize = 5;
        const VARIABLE: usize = 6;
        const KLASSE: usize = 7;
        const MODUL: usize = 9;
        const SCHLUESSELWORT: usize = 14;
        const WERT: usize = 20;
        const FEST: usize = 21;
        let (zeile, spalte) = Self::stelle(p);
        let wb = self.woerter(uri);
        let schnipsel = self.schnipsel;
        let Some((befund, zeilen)) = self.befund(uri) else { return Json::Liste(Vec::new()) };
        let Some(ganze_zeile) = zeilen.get(zeile) else { return Json::Liste(Vec::new()) };
        let davor = stueck16(ganze_zeile, 0, spalte);
        let klammer_da = stueck16(ganze_zeile, spalte, usize::MAX).starts_with('(');
        let als_vorschlag = |n: &Eintrag| -> Json {
            let woher = if n.zu.is_empty() { &n.aus } else { &n.zu };
            let art = match n.art {
                "funktion" => FUNKTION,
                "methode" => METHODE,
                "typ" => KLASSE,
                "wert" => WERT,
                "feld" => FELD,
                "variable" => VARIABLE,
                _ => FEST,
            };
            let mut doku = format!("```oida\n{}\n```\n", n.text);
            if !n.doku.is_empty() {
                doku.push_str(&n.doku);
                doku.push('\n');
            }
            if !n.aus.is_empty() {
                let _ = write!(doku, "\n*aus {}*", n.aus);
            }
            let mut felder = vec![
                ("label", Json::from(n.name.as_str())),
                ("kind", art.into()),
                ("detail", n.text.as_str().into()),
                ("documentation", obj(vec![("kind", "markdown".into()), ("value", doku.into())])),
            ];
            if !woher.is_empty() {
                felder.push(("labelDetails", obj(vec![("description", woher.as_str().into())])));
            }
            if matches!(n.art, "funktion" | "methode") && !klammer_da && schnipsel {
                let parameter: Vec<String> = n.parameter.iter().enumerate().map(|(i, p)| format!("${{{}:{p}}}", i + 1)).collect();
                felder.push(("insertText", format!("{}({})", n.name, parameter.join(", ")).into()));
                felder.push(("insertTextFormat", 2usize.into()));
            }
            obj(felder)
        };

        // Hinter einem Punkt gibt es nur, was zu dem gehört, was davor steht.
        let ohne_wort = davor.trim_end_matches(ist_wortzeichen);
        if let Some(vor) = ohne_wort.trim_end().strip_suffix('.') {
            return glieder_hinter_punkt(&befund.namen, &wb, vor, zeile as u32).iter().map(als_vorschlag).collect::<Vec<Json>>().into();
        }
        let namen = &befund.namen;
        let w = Wissen::aus(namen);
        let drin = w.funktion_um(zeile as u32).is_some();
        let hier: Vec<&Eintrag> = namen
            .iter()
            .filter(|n| (matches!(n.art, "funktion" | "typ" | "fix") && n.raum.is_empty()) || (n.art == "variable" && gilt_hier(n, zeile as u32, drin)))
            .collect();
        let mut liste: Vec<Json> = ohne_doppelte(&hier).iter().map(als_vorschlag).collect();
        let mut raeume: Vec<&str> = w.raeume.iter().copied().collect();
        raeume.sort();
        for raum in raeume {
            liste.push(obj(vec![
                ("label", raum.into()),
                ("kind", MODUL.into()),
                ("detail", format!("{raum}.name: was aus der Datei kommt, die mit OIS {raum} dazugeholt ist").into()),
            ]));
        }
        // Die Wörter der Sprache, klein geschrieben, wenn das angefangene Wort klein ist.
        let angefangen: String = davor.chars().rev().take_while(|c| ist_wortzeichen(*c)).collect::<Vec<char>>().into_iter().rev().collect();
        let klein = !angefangen.is_empty() && angefangen.chars().all(|c| !c.is_uppercase());
        let gross_davor = davor.to_uppercase();
        for (schluessel, fest) in Schluessel::ALLE {
            for variante in wb.varianten(schluessel) {
                let text = if klein { variante.to_lowercase() } else { variante.clone() };
                let detail = if fest == variante.as_str() { "OIDA".to_string() } else { format!("OIDA ({fest})") };
                let mut felder = vec![("label", Json::from(text.as_str())), ("kind", SCHLUESSELWORT.into()), ("detail", detail.into())];
                // "SOG A|" soll zu "SOG AU" werden und nicht zu "SOG SOG AU": Steht vor dem Cursor
                // schon der Anfang der Wortfolge, wird der ersetzt.
                let gross: Vec<char> = variante.to_uppercase().chars().collect();
                if let Some(leer) = gross.iter().position(|c| *c == ' ') {
                    for n in (leer + 1..gross.len()).rev() {
                        let anfang: String = gross[..n].iter().collect();
                        let vorher = gross_davor.strip_suffix(&anfang);
                        if vorher.is_some_and(|v| !v.ends_with(ist_wortzeichen)) {
                            let von = spalte.saturating_sub(laenge16(&anfang));
                            felder.push(("textEdit", obj(vec![("range", bereich(zeile, von, zeile, spalte)), ("newText", text.as_str().into())])));
                            felder.push(("filterText", format!("{}{}", stueck16(ganze_zeile, von, spalte), variante.chars().skip(n).collect::<String>()).into()));
                            break;
                        }
                    }
                }
                liste.push(obj(felder));
            }
        }
        liste.into()
    }

    fn gliederung(&mut self, uri: &str) -> Json {
        let wb = self.woerter(uri);
        let Some((befund, zeilen)) = self.befund(uri) else { return Json::Liste(Vec::new()) };
        let ende = |z: usize| laenge16(zeilen.get(z).map_or("", String::as_str));
        let art_von = |n: &Eintrag| -> usize {
            match n.art {
                "funktion" => 12,
                "methode" => 6,
                "feld" => 8,
                "wert" => 22,
                "fix" => 14,
                _ => {
                    let erstes = n.text.split_whitespace().next().unwrap_or("").to_uppercase();
                    let ist = |s: Schluessel| wb.varianten(s).iter().any(|v| v.split_whitespace().next().unwrap_or("").to_uppercase() == erstes);
                    if ist(Schluessel::Struct) {
                        23
                    } else if ist(Schluessel::Enum) {
                        10
                    } else if ist(Schluessel::Interface) {
                        11
                    } else {
                        5
                    }
                }
            }
        };
        let eigene: Vec<&Eintrag> = befund.namen.iter().filter(|n| n.datei.is_empty() && n.aus.is_empty() && !n.name.is_empty()).collect();
        let symbol = |n: &Eintrag, kinder: Vec<Json>, bis: usize| -> Json {
            let (z, s) = (n.zeile as usize, n.spalte as usize);
            let von = if matches!(n.art, "funktion" | "methode") && (n.von as usize) <= z { n.von as usize } else { z };
            let mut felder = vec![
                ("name", Json::from(n.name.as_str())),
                ("detail", n.text.as_str().into()),
                ("kind", art_von(n).into()),
                ("range", bereich(von, 0, bis.max(z), ende(bis.max(z)))),
                ("selectionRange", bereich(z, s, z, s + laenge16(&n.name))),
            ];
            if !kinder.is_empty() {
                felder.push(("children", kinder.into()));
            }
            obj(felder)
        };
        let bis_von = |n: &Eintrag| if matches!(n.art, "funktion" | "methode") { (n.bis as usize).max(n.zeile as usize) } else { n.zeile as usize };
        let mut liste = Vec::new();
        for n in &eigene {
            match n.art {
                "typ" => {
                    let innen: Vec<&&Eintrag> = eigene.iter().filter(|k| matches!(k.art, "feld" | "methode" | "wert") && k.zu == n.name).collect();
                    let bis = innen.iter().map(|k| bis_von(k)).max().unwrap_or(n.zeile as usize);
                    let kinder = innen.iter().map(|k| symbol(k, Vec::new(), bis_von(k))).collect();
                    liste.push(symbol(n, kinder, bis));
                }
                "funktion" | "fix" => liste.push(symbol(n, Vec::new(), bis_von(n))),
                _ => {}
            }
        }
        liste.into()
    }

    fn zammramen(&mut self, uri: &str) -> Json {
        let Some(text) = self.text_von(uri) else { return Json::Nix };
        match format::formatiere(&text, &self.woerter(uri)) {
            Ok(neu) if neu == text => Json::Liste(Vec::new()),
            Ok(neu) => {
                let zeilen = zeilen_von(&text);
                let letzte = zeilen.len().saturating_sub(1);
                let ende = laenge16(zeilen.last().map_or("", String::as_str));
                vec![obj(vec![("range", bereich(0, 0, letzte, ende)), ("newText", neu.into())])].into()
            }
            // Ein Fehler im Programm: Dann bleibt alles, wie es ist (der Fehler ist schon unterstrichen).
            Err(_) => Json::Nix,
        }
    }
}

/// `oida lsp`: redet über die Ein- und Ausgabe mit einem Editor, bis der `exit` schickt oder die
/// Eingabe zu Ende ist. Gibt den Code zurück, mit dem das Programm aufhört.
pub fn starte(wb: Woerterbuch) -> i32 {
    let ein = std::io::stdin();
    let mut ein = ein.lock();
    let mut server = Server { wb, dokumente: HashMap::new(), aus: std::io::stdout(), beendet: false, schnipsel: false };
    loop {
        let Some(nachricht) = lies_nachricht(&mut ein) else { return if server.beendet { 0 } else { 1 } };
        let Some(text) = nachricht else { continue };
        let json = match Json::lies(&text) {
            Ok(json) => json,
            Err(meldung) => {
                server.schick(obj(vec![
                    ("jsonrpc", "2.0".into()),
                    ("id", Json::Nix),
                    ("error", obj(vec![("code", (-32700i64).into()), ("message", meldung.into())])),
                ]));
                continue;
            }
        };
        if let Some(code) = server.bearbeite(&json) {
            return code;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_lesen_und_schreiben() {
        let text = r#"{"a":[1,2.5,-3e2,true,false,null],"b":"Gr\u00fc\u00df \"di\"\n\ud83c\udfc6","c":{}}"#;
        let json = Json::lies(text).unwrap();
        assert_eq!(json.feld("a").liste().len(), 6);
        assert_eq!(json.feld("a").liste()[2], Json::Zahl(-300.0));
        assert_eq!(json.feld("b").text(), Some("Grüß \"di\"\n🏆"));
        assert_eq!(json.feld("gibtsned"), &Json::Nix);
        assert_eq!(json.als_text(), r#"{"a":[1,2.5,-300,true,false,null],"b":"Grüß \"di\"\n🏆","c":{}}"#);
        assert!(Json::lies("{\"a\":}").is_err());
        assert!(Json::lies("[1,2").is_err());
        assert!(Json::lies("1 2").is_err());
    }

    #[test]
    fn adressen_und_pfade() {
        if cfg!(windows) {
            assert_eq!(uri_zu_pfad("file:///c%3A/Users/a%20b/gr%C3%BC%C3%9F.oida"), Some(PathBuf::from("c:/Users/a b/grüß.oida")));
            assert_eq!(uri_zu_pfad("file:///C:/x.oida"), Some(PathBuf::from("C:/x.oida")));
            assert_eq!(pfad_zu_uri(Path::new("C:\\a b\\grüß.oida")), "file:///C:/a%20b/gr%C3%BC%C3%9F.oida");
        } else {
            assert_eq!(uri_zu_pfad("file:///home/x/a%20b.oida"), Some(PathBuf::from("/home/x/a b.oida")));
            assert_eq!(pfad_zu_uri(Path::new("/home/x/grüß.oida")), "file:///home/x/gr%C3%BC%C3%9F.oida");
        }
        assert_eq!(uri_zu_pfad("untitled:Unbenannt-1"), None);
    }

    #[test]
    fn zaehlen_in_utf16() {
        assert_eq!(laenge16("a😀b"), 4);
        assert_eq!(stueck16("a😀bc", 3, 5), "bc");
        let text = "erste\nGrüß 😀 di\r\ndritte";
        assert_eq!(&text[byte_stelle(text, 1, 8)..byte_stelle(text, 1, 10)], "di");
        assert_eq!(byte_stelle(text, 9, 0), text.len());
        assert_eq!(&text[byte_stelle(text, 2, 0)..], "dritte");
    }

    #[test]
    fn kette_und_typen() {
        let selbst = vec!["MEI".to_string()];
        let kette = |t: &str| kette_vor_dem_punkt(t, &selbst);
        assert_eq!(kette("  spü.gegna[i].such(1)"), Some(vec!["spü".into(), "gegna".into(), "[]".into(), "such()".into()]));
        assert_eq!(kette("x = Punkt(1, 2)"), Some(vec!["Punkt()".into()]));
        assert_eq!(kette("mei.nam"), Some(vec!["@".into(), "nam".into()]));
        assert_eq!(kette("3"), None);
        assert_eq!(kette("f(1"), None);
        assert_eq!(element_von("[?Punkt]"), Some("?Punkt".to_string()));
        assert_eq!(element_von("{TEXT:[INT]}"), Some("[INT]".to_string()));
        assert_eq!(element_von("Punkt"), None);
    }
}
