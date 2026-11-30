//! Typprüfung mit Typerkennung (Inferenz).
//!
//! Geht einmal durch den Syntaxbaum und
//!  - löst die Typen auf, die im Quelltext stehen (Strukturen, Listen),
//!  - trägt bei jedem Ausdruck den Typ ein,
//!  - gibt jeder Variable eine Nummer (`id`), damit die IR-Erzeugung nicht
//!    mehr nach Namen suchen muss,
//!  - fügt die Umwandlung ZOI -> KOMMAZOI ein, wo eine ganze Zahl auf eine
//!    Kommazahl trifft,
//!  - sammelt alle Fehler ein, statt beim ersten aufzuhören.
//!
//! # Vorlagen (Generics)
//!
//! `FUNKTIAUN erster VON T(...)`, `KLASSE Stapel VON T` und `STRUKTUR Paar
//! VON A UND B` sind Vorlagen: Für sie selbst entsteht kein Code. Erst wenn
//! feststeht, was `T` ist (`Stapel VON ZOI`, ein Aufruf mit einer Liste von
//! Texten ...), wird die Vorlage kopiert und mit diesem Typ geprüft wie eine
//! gewöhnliche Funktion oder Klasse ([`Pruefer::typ_umgebung`] sagt dabei,
//! wofür `T` steht). Jede Fassung gibt es nur einmal. Ob der Rumpf mit einem
//! Typ funktioniert (etwa `a < b`), zeigt sich also erst beim Verwenden.
//!
//! # Was NIX sein kann
//!
//! Ein Wert vom Typ `VIELLEICHT T` kann fehlen. Verwenden kann man ihn erst,
//! wenn feststeht, dass er da ist. Bei einer Variable verfolgt die
//! Typprüfung das mit ([`Pruefer::sicher`]): Nach `WENN x != NIX DAUN` gilt
//! `x` im Block als `T`, ebenso nach `WENN x == NIX DAUN GIB ZRUCK ...`,
//! rechts von `x != NIX UND` und nach einer Zuweisung mit einem echten Wert.
//! Eine Zuweisung, die wieder NIX bringen kann, hebt das auf. Bei Feldern
//! und Listenstellen geht das nicht (jemand anderer könnte sie inzwischen
//! ändern); die holt man sich zuerst in eine Variable.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::fehler::{Fehler, Position};
use crate::woerterbuch::{Schluessel, Woerterbuch};

struct Signatur {
    parameter: Vec<Typ>,
    rueckgabe: Typ,
    /// Wie die Parameter heißen, und was sie bekommen, wenn der Aufruf nichts angibt.
    namen: Vec<String>,
    vorgaben: Vec<Option<Ausdruck>>,
}

impl Signatur {
    fn von(f: &Funktion) -> Signatur {
        Signatur {
            parameter: f.parameter.iter().map(|p| p.typ).collect(),
            rueckgabe: f.rueckgabe,
            namen: f.parameter.iter().map(|p| p.name.clone()).collect(),
            vorgaben: f.parameter.iter().map(|p| p.vorgabe.clone()).collect(),
        }
    }
}

struct Variable {
    id: usize,
    typ: Typ,
    pos: Position,
}

/// Was die Typprüfung über eine Funktion ohne Namen weiß, in der sie gerade steckt.
struct LambdaKontext {
    /// So viele Bereiche waren offen, als sie begonnen hat: Alles darunter liegt außerhalb.
    grenze: usize,
    /// Was sie von außen mitnimmt.
    fang: Vec<Fang>,
    /// Die Nummer, unter der sie SÖWA mitgenommen hat.
    selbst: Option<usize>,
    pos: Position,
}

struct Pruefer<'a> {
    wb: &'a Woerterbuch,
    fehler: Vec<Fehler>,
    signaturen: HashMap<String, Signatur>,
    /// Sichtbare Variablen, der innerste Block steht hinten.
    bereiche: Vec<HashMap<String, Variable>>,
    naechste_id: usize,
    /// Name und Rückgabetyp der Funktion, in der wir gerade sind.
    funktion: Option<(String, Typ)>,
    /// In wie vielen Schleifen wir gerade stecken (für HAU OB und WEIDA).
    schleifen: usize,
    /// Alle Strukturen und Listentypen des Programms.
    typen: Typen,
    /// Name einer Struktur -> ihre Nummer in `typen.strukturen`.
    struktur_nummern: HashMap<String, u32>,
    /// Name einer Klasse -> ihre Nummer in `typen.klassen`.
    klassen_nummern: HashMap<String, u32>,
    /// Die Klasse, deren Methoden gerade geprüft werden.
    methoden_klasse: Option<u32>,
    /// In einer Methode: die Klasse und die Nummer von SÖWA.
    selbst: Option<(u32, usize)>,
    /// Die `VIELLEICHT`-Variablen (ihre Nummern), von denen an dieser Stelle
    /// feststeht, dass sie nicht NIX sind. Auch Felder stehen hier, mit einer eigenen Nummer
    /// ab [`PFAD_BASIS`]: siehe `pfade`.
    sicher: HashSet<usize>,
    /// Felder, zu denen es schon eine Nummer für `sicher` gibt: `spüla.ziel.nam` ist die
    /// Variable (ihre Nummer; bei SÖWA [`PFAD_SELBST`]) und die Namen der Felder. Die Stelle in
    /// dieser Liste plus [`PFAD_BASIS`] ist die Nummer.
    ///
    /// Bei einem Feld gilt "nicht NIX" kürzer als bei einer Variable, weil es jemand anderer
    /// ändern kann: bis zur nächsten Zuweisung an ein Feld mit diesem Namen (egal an welchem
    /// Objekt: Zwei Variablen können dasselbe Objekt meinen), bis zum nächsten Aufruf einer
    /// Funktion oder Methode, und nie über den Anfang einer Schleife hinweg.
    pfade: Vec<(usize, Vec<String>)>,
    /// Was die Meldung zu einem unbekannten Namen dazusagt, wenn es ihn woanders gibt
    /// (siehe [`Programm::hinweise`]).
    hinweise: HashMap<String, String>,
    /// Darf der Ausdruck, der als nächster geprüft wird, mit PROBIER beginnen?
    /// Das geht nur ganz vorne in einer Anweisung: Dort hängt noch kein
    /// Zwischenwert in der Luft, wenn die Funktion mittendrin aufhört.
    probier_erlaubt: bool,
    /// Die Funktionen ohne Namen, in denen wir gerade stecken, die innerste hinten.
    lambdas: Vec<LambdaKontext>,
    naechste_lambda: usize,
    /// Die Vorlagen, wie sie im Programm stehen.
    struktur_vorlagen: HashMap<String, StrukturDef>,
    klassen_vorlagen: HashMap<String, KlassenDef>,
    funktions_vorlagen: HashMap<String, Funktion>,
    /// Wofür die Typnamen einer Vorlage gerade stehen (`T` -> `ZOI`).
    typ_umgebung: HashMap<String, Typ>,
    /// Die Fassungen, die es schon gibt: Vorlage und Typen -> Nummer oder Name.
    struktur_fassungen: HashMap<(String, Vec<Typ>), u32>,
    klassen_fassungen: HashMap<(String, Vec<Typ>), u32>,
    funktions_fassungen: HashMap<(String, Vec<Typ>), String>,
    /// Umgekehrt: aus welcher Vorlage und mit welchen Typen eine Struktur oder Klasse entstanden ist.
    struktur_aus: HashMap<u32, (String, Vec<Typ>)>,
    klasse_aus: HashMap<u32, (String, Vec<Typ>)>,
    /// Fassungen, deren Inhalt noch geprüft werden muss.
    offene_funktionen: Vec<(Funktion, HashMap<String, Typ>)>,
    offene_klassen: Vec<(u32, KlassenDef, HashMap<String, Typ>)>,
    fertige_funktionen: Vec<Funktion>,
    fertige_klassen: Vec<(u32, KlassenDef)>,
    /// Die Fassung, die gerade geprüft wird (für Meldungen).
    fassung: Option<String>,
    /// Die festen Werte (FIX), fertig geprüft, und die, die noch niemand gebraucht hat.
    konstanten: HashMap<String, Ausdruck>,
    konstanten_offen: HashMap<String, Konstante>,
    /// Die Funktionen, die aus Tests entstanden sind: ihr Name und wie der Test heißt.
    test_namen: HashMap<String, String>,
    /// Wird gerade ein Test geprüft? Dann sein Name (nur dort geht ERWOAT).
    test: Option<String>,
    /// Das nächste WENN stammt aus einem ERWOAT: In einer Meldung heißt es dann so.
    wenn_wort: Option<Schluessel>,
    konstanten_in_arbeit: Vec<(String, Position)>,
    /// Zu jeder Methode (die Klasse, in der sie steht, und ihr Name): wie ihre Parameter heißen
    /// und was sie bekommen, wenn der Aufruf nichts angibt.
    methoden_vorgaben: HashMap<(u32, String), (Vec<String>, Vec<Option<Ausdruck>>)>,
    /// Funktionen, die es in mehreren Fassungen gibt (gleicher Name, andere Werte): der Name, wie er
    /// im Programm steht -> die Namen der Fassungen (`zeig#01`, `zeig#02`), unter denen sie in `signaturen` stehen.
    ueberladen: HashMap<String, Vec<String>>,
    /// Eine Funktion mit VON, die so heißt wie feste Fassungen: ihr Name im Programm -> wie sie
    /// hier heißt (`name#00`). Passt bei einem Aufruf keine feste Fassung, ist sie gemeint.
    vorlage_neben: HashMap<String, String>,
    /// Die Tupel, die es schon gibt: ihre Typen -> die Nummer der Struktur dazu.
    tupel: HashMap<Vec<Typ>, u32>,
    /// Namen von Variablen, die in der Funktion, die gerade geprüft wird, als gemeinsamer Platz
    /// angelegt werden (siehe [`ZELLE`]), und die, bei denen sich das in diesem Durchgang gezeigt hat.
    geteilt: HashSet<String>,
    zu_teilen: HashSet<String>,
    /// Die Variablen (ihre Nummern), hinter denen so ein Platz steckt: Lesen und Schreiben geht über sein Feld.
    zellen: HashSet<usize>,
    /// Zählt herunter: Solange es nicht 0 ist, bleibt eine Variable, wie sie ist (so kommt man an den Platz selbst).
    roh: u8,
    /// Ein Fehler in einer Vorgabe, der beim Einsetzen aufgefallen ist. Gemeldet wird er dort, wo
    /// die Vorgabe steht; das hier ist nur das Netz darunter, falls das einmal nicht geschieht.
    vorgabe_fehler: Option<Fehler>,
}

/// Das Wort, unter dem eine eingebaute Funktion im Wörterbuch steht.
fn wort_von(funktion: Eingebaut) -> Schluessel {
    match funktion {
        Eingebaut::Lies => Schluessel::Read,
        Eingebaut::Laenge => Schluessel::Length,
        Eingebaut::Stueck => Schluessel::Substring,
        Eingebaut::Suche => Schluessel::Find,
        Eingebaut::Gross => Schluessel::Upper,
        Eingebaut::Klein => Schluessel::Lower,
        Eingebaut::Stutz => Schluessel::Trim,
        Eingebaut::Ersetz => Schluessel::Replace,
        Eingebaut::Wurzel => Schluessel::Sqrt,
        Eingebaut::Hoch => Schluessel::Pow,
        Eingebaut::Betrag => Schluessel::Abs,
        Eingebaut::Min => Schluessel::Min,
        Eingebaut::Max => Schluessel::Max,
        Eingebaut::Sinus => Schluessel::Sin,
        Eingebaut::Kosinus => Schluessel::Cos,
        Eingebaut::Winkel => Schluessel::Atan2,
        Eingebaut::Exp => Schluessel::Exp,
        Eingebaut::Abrunden => Schluessel::Floor,
        Eingebaut::Aufrunden => Schluessel::Ceil,
        Eingebaut::Runden => Schluessel::Round,
        Eingebaut::Zufall => Schluessel::Random,
        Eingebaut::Samen => Schluessel::Seed,
        Eingebaut::Dazu => Schluessel::Add,
        Eingebaut::Raus => Schluessel::Remove,
        Eingebaut::ZoiAus => Schluessel::ParseInt,
        Eingebaut::KommazoiAus => Schluessel::ParseFloat,
        Eingebaut::AufStellen => Schluessel::Fixed,
        Eingebaut::AlsJson => Schluessel::ToJson,
        Eingebaut::AlsJsonSchoen => Schluessel::ToJsonPretty,
    }
}

/// Welche Werte eine eingebaute Funktion nimmt und was sie zurückgibt.
/// Mehrere Zeilen heißt: Es gibt sie in mehreren Fassungen; die erste, die passt, gilt.
/// Wo KOMMAZOI verlangt ist, geht auch eine ZOI.
/// Die Funktionen für Listen stehen nicht hier, weil ihr Typ von der Liste abhängt.
fn fassungen(funktion: Eingebaut) -> &'static [(&'static [Typ], Typ)] {
    use Typ::{Kettn as T, Kommazoi as K, Nix, Zoi as Z};
    match funktion {
        Eingebaut::Lies => &[(&[], T), (&[T], T)],
        Eingebaut::Laenge => &[(&[T], Z)],
        Eingebaut::Stueck => &[(&[T, Z], T), (&[T, Z, Z], T)],
        Eingebaut::Suche => &[(&[T, T], Z)],
        Eingebaut::Gross | Eingebaut::Klein | Eingebaut::Stutz => &[(&[T], T)],
        Eingebaut::Ersetz => &[(&[T, T, T], T)],
        Eingebaut::Wurzel
        | Eingebaut::Sinus
        | Eingebaut::Kosinus
        | Eingebaut::Exp
        | Eingebaut::Abrunden
        | Eingebaut::Aufrunden
        | Eingebaut::Runden => &[(&[K], K)],
        Eingebaut::Hoch | Eingebaut::Winkel => &[(&[K, K], K)],
        Eingebaut::AufStellen => &[(&[K, Z], T)],
        Eingebaut::Betrag => &[(&[Z], Z), (&[K], K)],
        Eingebaut::Min | Eingebaut::Max => &[(&[Z, Z], Z), (&[K, K], K)],
        Eingebaut::Zufall => &[(&[], K), (&[Z, Z], Z)],
        Eingebaut::Samen => &[(&[Z], Nix)],
        Eingebaut::Dazu
        | Eingebaut::Raus
        | Eingebaut::ZoiAus
        | Eingebaut::KommazoiAus
        | Eingebaut::AlsJson
        | Eingebaut::AlsJsonSchoen => {
            unreachable!("werden eigens geprüft, weil ihr Typ nicht in dieser Tabelle stehen kann")
        }
    }
}

/// Was beim Rechnen oder Vergleichen von `l` und `r` herauskommt, wenn es geht.
/// (Dass aus einer ZOI neben einer KOMMAZOI eine KOMMAZOI wird, ist hier schon eingerechnet.)
fn binaer_ergebnis(op: BinaerOp, l: Typ, r: Typ) -> Option<Typ> {
    let zahl = |t: Typ| t == Typ::Zoi || t == Typ::Kommazoi;
    let zahlen =
        (zahl(l) && zahl(r)).then(|| if l == Typ::Kommazoi || r == Typ::Kommazoi { Typ::Kommazoi } else { Typ::Zoi });
    let einfach = matches!(l, Typ::Zoi | Typ::Kommazoi | Typ::Jona | Typ::Kettn);
    match op {
        BinaerOp::Plus => zahlen.or((l == Typ::Kettn && r == Typ::Kettn).then_some(Typ::Kettn)),
        BinaerOp::Minus | BinaerOp::Mal | BinaerOp::Durch | BinaerOp::Rest => zahlen,
        BinaerOp::Gleich | BinaerOp::Ungleich => (zahlen.is_some() || (l == r && einfach)).then_some(Typ::Jona),
        BinaerOp::Kleiner | BinaerOp::KleinerGleich | BinaerOp::Groesser | BinaerOp::GroesserGleich => {
            (zahlen.is_some() || (l == Typ::Kettn && r == Typ::Kettn)).then_some(Typ::Jona)
        }
        BinaerOp::Und | BinaerOp::Oda => (l == Typ::Jona && r == Typ::Jona).then_some(Typ::Jona),
    }
}

/// Prüft das Programm und ergänzt den Syntaxbaum um Typen und Variablennummern.
/// So fangen die Namen der Funktionen an, die aus Tests entstehen (dahinter eine Nummer). Das
/// `#` kann in einem Programm nicht in einem Namen stehen.
pub const TEST_VORSATZ: &str = "testfoi#";

/// Das gibt ein Test zurück, dessen Erwartung nicht gestimmt hat: Die Meldung dazu hat er da
/// schon selbst geschrieben. (Jeder andere Fehler wird beim Testlauf als FEHLA gemeldet.)
pub const TEST_GEMELDET: &str = "\u{1}oida: scho gmödt";

pub fn pruefen(programm: &mut Programm, wb: &Woerterbuch) -> Result<(), Vec<Fehler>> {
    let mut p = Pruefer {
        wb,
        test_namen: HashMap::new(),
        test: None,
        wenn_wort: None,
        fehler: Vec::new(),
        signaturen: HashMap::new(),
        bereiche: Vec::new(),
        naechste_id: 0,
        funktion: None,
        schleifen: 0,
        typen: Typen::default(),
        struktur_nummern: HashMap::new(),
        klassen_nummern: HashMap::new(),
        methoden_klasse: None,
        selbst: None,
        sicher: HashSet::new(),
        pfade: Vec::new(),
        hinweise: std::mem::take(&mut programm.hinweise),
        probier_erlaubt: false,
        lambdas: Vec::new(),
        naechste_lambda: 0,
        struktur_vorlagen: HashMap::new(),
        klassen_vorlagen: HashMap::new(),
        funktions_vorlagen: HashMap::new(),
        typ_umgebung: HashMap::new(),
        struktur_fassungen: HashMap::new(),
        klassen_fassungen: HashMap::new(),
        funktions_fassungen: HashMap::new(),
        struktur_aus: HashMap::new(),
        klasse_aus: HashMap::new(),
        offene_funktionen: Vec::new(),
        offene_klassen: Vec::new(),
        fertige_funktionen: Vec::new(),
        fertige_klassen: Vec::new(),
        fassung: None,
        konstanten: HashMap::new(),
        konstanten_offen: HashMap::new(),
        konstanten_in_arbeit: Vec::new(),
        methoden_vorgaben: HashMap::new(),
        ueberladen: HashMap::new(),
        vorlage_neben: HashMap::new(),
        tupel: HashMap::new(),
        geteilt: HashSet::new(),
        zu_teilen: HashSet::new(),
        zellen: HashSet::new(),
        roh: 0,
        vorgabe_fehler: None,
    };

    p.strukturen(&programm.strukturen, &programm.klassen);
    p.klassen(&mut programm.klassen);
    p.klassen_vorlagen.insert(ZELLE.to_string(), zellen_vorlage());

    // Die festen Werte. Geprüft wird jeder, wenn er zum ersten Mal gebraucht
    // wird: So ist die Reihenfolge egal, auch über Dateien hinweg.
    let namen: Vec<(String, Position)> = programm.konstanten.iter().map(|k| (k.name.clone(), k.pos)).collect();
    for k in std::mem::take(&mut programm.konstanten) {
        if p.konstanten_offen.contains_key(&k.name) {
            let meldung = format!("An festn Wert '{}' gibt's scho. Zwamoi geht ned.", k.name);
            p.melde(k.pos, meldung);
        } else {
            p.konstanten_offen.insert(k.name.clone(), k);
        }
    }

    // Aus jedem Test wird eine Funktion ohne Werte, die NIX ODA FEHLA zurückgibt: Kommt ein
    // Fehler heraus, ist der Test gescheitert. So gilt in einem Test alles, was in einer
    // Funktion gilt (auch PROBIER), und die Code-Erzeugung braucht dafür nichts Eigenes.
    for (nummer, test) in std::mem::take(&mut programm.tests).into_iter().enumerate() {
        let funktion = format!("{TEST_VORSATZ}{nummer}");
        p.test_namen.insert(funktion.clone(), test.name.clone());
        programm.test_laeufe.push(TestLauf { funktion: funktion.clone(), name: test.name });
        programm.funktionen.push(Funktion {
            name: funktion,
            parameter: Vec::new(),
            rueckgabe_angabe: Some(TypAngabe::OderFehler { wert: None, pos: test.pos }),
            rueckgabe: Typ::Nix,
            rumpf: test.rumpf,
            pos: test.pos,
            selbst_id: 0,
            typ_parameter: Vec::new(),
            typ_bedingungen: Vec::new(),
            aussen: None,
            gheim: false,
            per_zeiger: Vec::new(),
            c_typen: None,
        });
    }

    // Namen, die mehrere Funktionen tragen: Die sind Fassungen voneinander (nicht bei Vorlagen).
    let mut wie_oft: HashMap<String, usize> = HashMap::new();
    for f in programm.funktionen.iter().filter(|f| f.typ_parameter.is_empty()) {
        *wie_oft.entry(f.name.clone()).or_default() += 1;
    }
    let vorlagen_namen: HashSet<String> =
        programm.funktionen.iter().filter(|f| !f.typ_parameter.is_empty()).map(|f| f.name.clone()).collect();
    // Alle Funktionen kennenlernen, damit die Reihenfolge egal ist.
    for f in &mut programm.funktionen {
        if f.c_typen.is_some() {
            p.c_kopf(f);
        }
        let vorlage = !f.typ_parameter.is_empty();
        if !vorlage && f.c_typen.is_none() {
            for parameter in &mut f.parameter {
                parameter.typ = p.typ_aus(&parameter.angabe);
            }
            f.rueckgabe = f.rueckgabe_angabe.as_ref().map_or(Typ::Nix, |angabe| p.typ_aus(angabe));
        }
        let schon = if p.struktur_nummern.contains_key(&f.name) || p.struktur_vorlagen.contains_key(&f.name) {
            Some(Schluessel::Struct)
        } else if p.klassen_nummern.contains_key(&f.name) || p.klassen_vorlagen.contains_key(&f.name) {
            Some(Schluessel::Class)
        } else {
            None
        };
        if let Some(schon) = schon {
            let meldung = format!(
                "'{}' gibt's scho ois {}, des kaun ned a no a {} sei.",
                f.name,
                p.wort(schon),
                p.wort(Schluessel::Function)
            );
            p.melde(f.pos, meldung);
            continue;
        }
        if OPERATOR_NAMEN.contains(&f.name.as_str()) {
            p.operator_kopf(f);
        }
        if vorlage && wie_oft.contains_key(&f.name) && !OPERATOR_NAMEN.contains(&f.name.as_str()) {
            // Eine Vorlage neben festen Fassungen desselben Namens: Sie gilt, wenn keine feste passt.
            if p.vorlage_neben.contains_key(&f.name) {
                let meldung = format!(
                    "Von '{}' gibt's scho a {} mit {}. Nebn de festn Fassungen geht nur ane.",
                    f.name,
                    p.wort(Schluessel::Function),
                    p.wort(Schluessel::From)
                );
                p.melde(f.pos, meldung);
                f.typ_parameter.clear();
                continue;
            }
            let intern = format!("{}#00", f.name);
            p.vorlage_neben.insert(f.name.clone(), intern.clone());
            p.ueberladen.entry(f.name.clone()).or_default();
            f.name = intern.clone();
            p.funktions_vorlagen.insert(intern, f.clone());
            continue;
        }
        if !vorlage && (wie_oft.get(&f.name).copied().unwrap_or(0) > 1 || vorlagen_namen.contains(&f.name)) {
            // Eine von mehreren Fassungen: Sie bekommt einen eigenen Namen; welche ein Aufruf meint, entscheiden die Typen.
            let name = f.name.clone();
            let typen: Vec<Typ> = f.parameter.iter().map(|x| x.typ).collect();
            let fassungen = p.ueberladen.get(&name).cloned().unwrap_or_default();
            if fassungen.iter().any(|intern| p.signaturen[intern].parameter == typen) {
                let meldung = format!(
                    "De {} '{name}' gibt's scho mit genau de Werte. Zwa Fassungen miassn si in de Typen von ihre Werte unterscheidn.",
                    p.wort(Schluessel::Function)
                );
                p.melde(f.pos, meldung);
                continue;
            }
            let intern = format!("{name}#0{}", fassungen.len() + 1);
            p.ueberladen.entry(name).or_default().push(intern.clone());
            f.name = intern.clone();
            p.signaturen.insert(intern, Signatur::von(f));
            continue;
        }
        if p.signaturen.contains_key(&f.name) || p.funktions_vorlagen.contains_key(&f.name) {
            let meldung = format!("De {} '{}' gibt's scho. Zwamoi geht ned.", p.wort(Schluessel::Function), f.name);
            p.melde(f.pos, meldung);
            // Damit die zweite nicht als gewöhnliche Funktion geprüft wird.
            f.typ_parameter.clear();
            continue;
        }
        if vorlage {
            p.funktions_vorlagen.insert(f.name.clone(), f.clone());
            continue;
        }
        p.signaturen.insert(f.name.clone(), Signatur::von(f));
    }

    for f in &mut programm.funktionen {
        if !p.funktions_vorlagen.contains_key(&f.name) {
            p.funktion(f);
        }
    }
    for (nummer, k) in programm.klassen.iter_mut().enumerate() {
        // Eine doppelte Klasse ist schon gemeldet; ihr Inhalt wird nicht geprüft.
        if p.klassen_nummern.get(&k.name) == Some(&(nummer as u32)) {
            p.klassen_inhalt(nummer as u32, k);
        }
    }

    p.bereiche = vec![HashMap::new()];
    p.funktion = None;
    p.test = None;
    p.selbst = None;
    p.schleifen = 0;
    p.sicher.clear();
    p.bis_geteilt_feststeht(&mut programm.haupt, |p, haupt| {
        p.bereiche = vec![HashMap::new()];
        p.sicher.clear();
        for a in haupt.iter_mut() {
            p.anweisung(a);
        }
    });
    // Auch die festen Werte, die niemand gebraucht hat, sollen stimmen.
    for (name, _) in &namen {
        p.konstante(name);
    }

    // Jetzt die Fassungen der Vorlagen, die dabei gebraucht wurden. Beim
    // Prüfen können weitere dazukommen.
    loop {
        if let Some((mut f, umgebung)) = p.offene_funktionen.pop() {
            p.typ_umgebung = umgebung;
            p.fassung = Some(f.name.clone());
            p.methoden_klasse = None;
            p.selbst = None;
            p.funktion(&mut f);
            p.fertige_funktionen.push(f);
        } else if let Some((nummer, mut k, umgebung)) = p.offene_klassen.pop() {
            p.typ_umgebung = umgebung;
            p.fassung = Some(p.typen.klassen[nummer as usize].name.clone());
            p.klassen_inhalt(nummer, &mut k);
            p.fertige_klassen.push((nummer, k));
        } else {
            break;
        }
    }
    p.fassung = None;
    p.typ_umgebung.clear();

    // Die Vorlagen selbst fallen weg, ihre Fassungen kommen dazu. Die Klassen
    // müssen in der Reihenfolge ihrer Nummern stehen.
    programm.funktionen.retain(|f| f.typ_parameter.is_empty());
    programm.funktionen.append(&mut p.fertige_funktionen);
    p.fertige_klassen.sort_by_key(|(nummer, _)| *nummer);
    programm.klassen.extend(std::mem::take(&mut p.fertige_klassen).into_iter().map(|(_, k)| k));

    if p.fehler.is_empty()
        && let Some(fehler) = p.vorgabe_fehler.take()
    {
        p.fehler.push(fehler);
    }
    if p.fehler.is_empty() {
        programm.typen = p.typen;
        // Für die Suche nach Kreisen im Speicher: welche Klassen und Listen im Kreis zeigen können.
        programm.typen.kreise_berechnen();
        Ok(())
    } else {
        p.fehler.sort_by_key(|f| (f.pos.datei, f.pos.zeile, f.pos.spalte));
        // Namen, die nur in einer Datei gelten (GHEIM), tragen intern die Nummer der Datei: In Meldungen nicht.
        for f in &mut p.fehler {
            f.meldung = crate::treiber::ohne_marken(&f.meldung);
        }
        // Derselbe Fehler in mehreren Fassungen einer Vorlage wird nur einmal gezeigt.
        p.fehler.dedup_by(|a, b| a.pos == b.pos && a.meldung == b.meldung);
        Err(p.fehler)
    }
}

impl Pruefer<'_> {
    fn melde(&mut self, pos: Position, meldung: impl Into<String>) {
        let mut meldung: String = meldung.into();
        // In einer Vorlage dazusagen, mit welchen Typen es nicht geht.
        if let Some(fassung) = &self.fassung {
            meldung.push_str(&format!(" (bei '{fassung}')"));
        }
        self.fehler.push(Fehler::neu(pos, meldung));
    }

    /// Wie die Fassung einer Vorlage heißt: `Stapel VON ZOI`, `Paar VON ZOI UND KETTN`.
    fn fassungs_name(&self, name: &str, typen: &[Typ]) -> String {
        let typen: Vec<String> = typen.iter().map(|t| self.typ_wort(*t)).collect();
        let und = format!(" {} ", self.wort(Schluessel::And));
        format!("{name} {} {}", self.wort(Schluessel::From), typen.join(&und))
    }

    /// Passen so viele Typen zur Vorlage?
    fn typen_anzahl_passt(&mut self, name: &str, offen: &[String], gegeben: usize, pos: Position) -> bool {
        if offen.len() == gegeben {
            return true;
        }
        let meldung = format!(
            "'{name}' braucht {} ({}), du gibst {}.",
            if offen.len() == 1 { "an Typ".to_string() } else { format!("{} Typen", offen.len()) },
            offen.join(", "),
            if gegeben == 1 { "an".to_string() } else { gegeben.to_string() }
        );
        self.melde(pos, meldung);
        false
    }

    /// `VON T IS A Bella`: Wofür `T` an dieser Stelle steht, muss eine Klasse sein, die die
    /// Schnittstelle kann. Gemeldet wird dort, wo die Vorlage verwendet wird: So sieht man gleich,
    /// was nicht passt, und nicht erst an einer Zeile mitten in der Vorlage.
    fn bedingungen_passen(
        &mut self,
        vorlage: &str,
        parameter: &[String],
        bedingungen: &[Option<(String, Position)>],
        typen: &[Typ],
        pos: Position,
    ) -> bool {
        let mut passt = true;
        for ((offen, bedingung), typ) in parameter.iter().zip(bedingungen).zip(typen) {
            let Some((name, bedingung_pos)) = bedingung else { continue };
            let (ist, schnittstelle) = (self.wort(Schluessel::Is).to_string(), self.wort(Schluessel::Interface).to_string());
            // Drei Bedingungen kennt die Sprache selbst: Sie fragen nach einer Eigenschaft des Typs, nicht nach einer Schnittstelle.
            if !self.klassen_nummern.contains_key(name)
                && let Some(was) = eingebaute_bedingung(name)
            {
                let erfuellt = match name.as_str() {
                    "Rechnzoi" => matches!(typ, Typ::Zoi | Typ::Kommazoi),
                    "Vagleichboa" => {
                        matches!(typ, Typ::Zoi | Typ::Kommazoi | Typ::Kettn) || typ.breit().is_some() || self.hat_kleiner(*typ)
                    }
                    _ => !matches!(typ, Typ::Verzeichnis(_) | Typ::Nix) && self.json_hindernis(*typ, &mut Vec::new()).is_none(),
                };
                if !erfuellt && *typ != Typ::Fehler {
                    let meldung = format!(
                        "Bei '{}' muass {offen} {was} sei ({offen} {ist} {name}), oba {} is des ned.",
                        crate::treiber::ohne_marken(vorlage),
                        self.typ_name(*typ)
                    );
                    self.melde(pos, meldung);
                    passt = false;
                }
                continue;
            }
            let Some(s) = self.klassen_nummern.get(name).copied().filter(|s| self.typen.klassen[*s as usize].schnittstelle) else {
                let meldung = if self.klassen_nummern.contains_key(name) || self.struktur_nummern.contains_key(name) {
                    format!("'{name}' is ka {schnittstelle}, des kaun ma ned kenna.")
                } else {
                    format!("De {schnittstelle} '{name}' kenn i ned.{}", self.hinweis(name))
                };
                self.melde(*bedingung_pos, meldung);
                passt = false;
                continue;
            };
            let erfuellt = matches!(typ, Typ::Klasse(k) if *k == s || self.typen.erbt_von(*k, s));
            if !erfuellt && *typ != Typ::Fehler {
                let meldung = format!(
                    "Bei '{}' muass {offen} '{name}' kenna ({offen} {ist} {name}), oba {} kaun des ned.",
                    crate::treiber::ohne_marken(vorlage),
                    self.typ_name(*typ)
                );
                self.melde(pos, meldung);
                passt = false;
            }
        }
        passt
    }

    /// Die Klasse, die aus einer Vorlage mit diesen Typen entsteht.
    fn klassen_fassung(&mut self, name: &str, typen: Vec<Typ>, pos: Position) -> Typ {
        let schluessel = (name.to_string(), typen.clone());
        if let Some(nummer) = self.klassen_fassungen.get(&schluessel) {
            return Typ::Klasse(*nummer);
        }
        let mut k = self.klassen_vorlagen[name].clone();
        if !self.typen_anzahl_passt(name, &k.typ_parameter, typen.len(), pos)
            || !self.bedingungen_passen(name, &k.typ_parameter, &k.typ_bedingungen, &typen, pos)
        {
            return Typ::Fehler;
        }
        // Erst die Nummer vergeben: Die Klasse darf in ihren eigenen Feldern vorkommen.
        let nummer = self.typen.klassen.len() as u32;
        let voller_name = self.fassungs_name(name, &typen);
        self.typen.klassen.push(KlassenInfo { name: voller_name.clone(), ..KlassenInfo::default() });
        self.klassen_fassungen.insert(schluessel, nummer);
        self.klasse_aus.insert(nummer, (name.to_string(), typen.clone()));

        let umgebung: HashMap<String, Typ> = k.typ_parameter.iter().cloned().zip(typen).collect();
        let aussen = std::mem::replace(&mut self.typ_umgebung, umgebung.clone());
        let aussen_fassung = self.fassung.replace(voller_name.clone());
        let mut felder: Vec<KlassenFeldInfo> = Vec::new();
        for (stelle, feld) in k.felder.iter().enumerate() {
            let typ = self.typ_aus(&feld.angabe);
            if felder.iter().any(|f| f.name == feld.name) {
                let meldung = format!("Des Föd '{}' gibt's in '{name}' scho.", feld.name);
                self.melde(feld.pos, meldung);
                continue;
            }
            if feld.schwach && typ != Typ::Fehler && !matches!(self.typen.innen(typ), Some(Typ::Klasse(_))) {
                let meldung = format!(
                    "{} geht nur bei an Föd, des auf a Objekt von ana {} zeigt, des do is {}.",
                    self.wort(Schluessel::Weak),
                    self.wort(Schluessel::Class),
                    self.typ_name(self.typen.innen(typ).unwrap_or(typ))
                );
                self.melde(feld.pos, meldung);
            }
            felder.push(KlassenFeldInfo {
                name: feld.name.clone(),
                typ,
                klasse: nummer,
                stelle,
                hat_standard: feld.standard.is_some(),
                gheim: feld.gheim,
                schwach: feld.schwach,
            });
        }
        let mut methoden: Vec<MethodenInfo> = Vec::new();
        for m in &mut k.methoden {
            for parameter in &mut m.parameter {
                parameter.typ = self.typ_aus(&parameter.angabe);
            }
            m.rueckgabe = m.rueckgabe_angabe.as_ref().map_or(Typ::Nix, |angabe| self.typ_aus(angabe));
            if methoden.iter().any(|alt| alt.name == m.name) {
                let meldung = format!("De Methode '{}' gibt's in '{name}' scho. Zwamoi geht ned.", m.name);
                self.melde(m.pos, meldung);
                continue;
            }
            if felder.iter().any(|f| f.name == m.name) {
                let meldung = format!("'{}' is in '{name}' scho a Föd, des kaun ned a no a Methode sei.", m.name);
                self.melde(m.pos, meldung);
                continue;
            }
            self.methoden_vorgaben.insert(
                (nummer, m.name.clone()),
                (m.parameter.iter().map(|p| p.name.clone()).collect(), m.parameter.iter().map(|p| p.vorgabe.clone()).collect()),
            );
            methoden.push(MethodenInfo {
                name: m.name.clone(),
                parameter: m.parameter.iter().map(|p| p.typ).collect(),
                rueckgabe: m.rueckgabe,
                klasse: nummer,
                platz: None,
                gheim: m.gheim,
            });
        }
        self.typ_umgebung = aussen;
        self.fassung = aussen_fassung;
        self.typen.klassen[nummer as usize].felder = felder;
        self.typen.klassen[nummer as usize].methoden = methoden;
        // KLASSE Stapl VON T KAUN Bella: Für diese Fassung prüfen, ob sie wirklich alles hat.
        let kann = k.kann.clone();
        self.kann_pruefen(nummer as usize, &voller_name, &kann);
        k.name = voller_name;
        k.typ_parameter.clear();
        self.offene_klassen.push((nummer, k, umgebung));
        Typ::Klasse(nummer)
    }

    /// Die Struktur, die aus einer Vorlage mit diesen Typen entsteht.
    fn struktur_fassung(&mut self, name: &str, typen: Vec<Typ>, pos: Position) -> Typ {
        let schluessel = (name.to_string(), typen.clone());
        if let Some(nummer) = self.struktur_fassungen.get(&schluessel) {
            return Typ::Struktur(*nummer);
        }
        let s = self.struktur_vorlagen[name].clone();
        if !self.typen_anzahl_passt(name, &s.typ_parameter, typen.len(), pos)
            || !self.bedingungen_passen(name, &s.typ_parameter, &s.typ_bedingungen, &typen, pos)
        {
            return Typ::Fehler;
        }
        let nummer = self.typen.strukturen.len() as u32;
        let voller_name = self.fassungs_name(name, &typen);
        self.typen.strukturen.push(StrukturInfo { name: voller_name.clone(), ..StrukturInfo::default() });
        self.struktur_fassungen.insert(schluessel, nummer);
        self.struktur_aus.insert(nummer, (name.to_string(), typen.clone()));

        let umgebung: HashMap<String, Typ> = s.typ_parameter.iter().cloned().zip(typen).collect();
        let aussen = std::mem::replace(&mut self.typ_umgebung, umgebung);
        let aussen_fassung = self.fassung.replace(voller_name.clone());
        let mut felder: Vec<(String, Typ)> = Vec::new();
        for feld in &s.felder {
            let mut typ = self.typ_aus(&feld.angabe);
            if felder.iter().any(|(alt, _)| *alt == feld.name) {
                let meldung = format!("Des Föd '{}' gibt's in '{name}' scho.", feld.name);
                self.melde(feld.pos, meldung);
                continue;
            }
            if self.enthaelt(typ, nummer, 0) {
                let meldung = format!(
                    "De {} '{voller_name}' kaun si ned söwa enthoitn, de warat unendlich groß. Nimm a {} dafia.",
                    self.wort(Schluessel::Struct),
                    self.wort(Schluessel::List)
                );
                self.melde(feld.pos, meldung);
                typ = Typ::Fehler;
            }
            felder.push((feld.name.clone(), typ));
        }
        self.typ_umgebung = aussen;
        self.fassung = aussen_fassung;
        self.typen.strukturen[nummer as usize].felder = felder;
        Typ::Struktur(nummer)
    }

    /// Die Funktion, die aus einer Vorlage mit diesen Typen entsteht. Gibt ihren Namen zurück.
    fn funktions_fassung(&mut self, name: &str, typen: Vec<Typ>) -> String {
        let schluessel = (name.to_string(), typen.clone());
        if let Some(fertig) = self.funktions_fassungen.get(&schluessel) {
            return fertig.clone();
        }
        let mut f = self.funktions_vorlagen[name].clone();
        let voller_name = self.fassungs_name(name, &typen);
        self.funktions_fassungen.insert(schluessel, voller_name.clone());
        let umgebung: HashMap<String, Typ> = f.typ_parameter.iter().cloned().zip(typen).collect();
        let aussen = std::mem::replace(&mut self.typ_umgebung, umgebung.clone());
        let aussen_fassung = self.fassung.replace(voller_name.clone());
        for parameter in &mut f.parameter {
            parameter.typ = self.typ_aus(&parameter.angabe);
        }
        f.rueckgabe = f.rueckgabe_angabe.as_ref().map_or(Typ::Nix, |angabe| self.typ_aus(angabe));
        self.typ_umgebung = aussen;
        self.fassung = aussen_fassung;
        if f.aussen.is_some() {
            f.per_zeiger = Self::offene_stellen(&f);
        }
        f.name = voller_name.clone();
        f.typ_parameter.clear();
        self.signaturen.insert(voller_name.clone(), Signatur::von(&f));
        self.offene_funktionen.push((f, umgebung));
        voller_name
    }

    /// Bei einer Vorlage: für jeden Parameter und zuletzt für die Rückgabe, ob dort ein
    /// offener Typ vorkommt.
    fn offene_stellen(vorlage: &Funktion) -> Vec<bool> {
        let offen = &vorlage.typ_parameter;
        let mut stellen: Vec<bool> = vorlage.parameter.iter().map(|p| p.angabe.erwaehnt(offen)).collect();
        stellen.push(vorlage.rueckgabe_angabe.as_ref().is_some_and(|angabe| angabe.erwaehnt(offen)));
        stellen
    }

    /// Eine Vorlage `VON DRAUSSN` gibt Werte an die Laufzeit, die sie kopiert: in einen Kanal,
    /// zu einem anderen Thread. Das geht nicht mit jedem Typ; gemeldet wird dort, wo die
    /// Funktion aufgerufen wird.
    fn draussen_pruefen(&mut self, vorlage: &str, fassung: &str, pos: Position) {
        let Some(v) = self.funktions_vorlagen.get(vorlage) else { return };
        if v.aussen.is_none() {
            return;
        }
        let stellen = Self::offene_stellen(v);
        let Some(signatur) = self.signaturen.get(fassung) else { return };
        let typen: Vec<Typ> = signatur.parameter.iter().copied().chain([signatur.rueckgabe]).collect();
        for (typ, offen) in typen.into_iter().zip(stellen) {
            if offen && self.schick_verlangt(typ, pos, &format!("'{vorlage}'")) {
                return;
            }
        }
    }

    /// Der erste Typ in `typ`, der nicht von einem Thread zum anderen kann, oder `None`, wenn
    /// alles geht. Objekte und Funktionen gehen nicht: An ihnen hängen Werte, die dann zwei
    /// Threads gehören würden.
    fn schick_hindernis(&self, typ: Typ, gesehen: &mut Vec<Typ>) -> Option<Typ> {
        if gesehen.contains(&typ) {
            return None;
        }
        gesehen.push(typ);
        match typ {
            Typ::Zoi | Typ::Kommazoi | Typ::Jona | Typ::Kettn | Typ::Fehler => None,
            Typ::Struktur(_) => {
                let felder: Vec<Typ> = self.typen.struktur(typ).map(|s| s.felder.iter().map(|(_, t)| *t).collect())?;
                felder.into_iter().find_map(|feld| self.schick_hindernis(feld, gesehen))
            }
            Typ::Liste(_) => self.schick_hindernis(self.typen.element(typ)?, gesehen),
            Typ::Vielleicht { .. } => self.schick_hindernis(self.typen.innen(typ)?, gesehen),
            Typ::Verzeichnis(_) => self.schick_hindernis(self.typen.verzeichnis(typ)?.1, gesehen),
            _ => Some(typ),
        }
    }

    /// Meldet einen Fehler, wenn ein Wert dieses Typs nicht zu einem anderen Thread kann.
    /// `wobei` sagt, wo das verlangt ist. Gibt zurück, ob es einen Fehler gab.
    fn schick_verlangt(&mut self, typ: Typ, pos: Position, wobei: &str) -> bool {
        let Some(hindernis) = self.schick_hindernis(typ, &mut Vec::new()) else { return false };
        let wer = self.typ_name(typ).replacen("a ", "A ", 1);
        let anfang = if hindernis == typ {
            format!("{wer} kaun ned zu an aundan Thread (bei {wobei}).")
        } else {
            format!(
                "{wer} kaun ned zu an aundan Thread (bei {wobei}), weu do {} drinsteckt.",
                self.typ_name(hindernis)
            )
        };
        let rat = if matches!(hindernis, Typ::Klasse(_)) {
            format!(
                " Fia a {} schreibst da a {} mit dem, wos drübn braucht wird.",
                self.wort(Schluessel::Class),
                self.wort(Schluessel::Struct)
            )
        } else {
            String::new()
        };
        let meldung = format!(
            "{anfang} Zwa Threads teiln si nie an Wert, drum wird kopiert, und des geht mit {}, {}, {}, {}, ollem, wos mit {} oda {} augsogt is, {}, {} und {}.{rat}",
            self.wort(Schluessel::Int),
            self.wort(Schluessel::Float),
            self.wort(Schluessel::Boolean),
            self.wort(Schluessel::Text),
            self.wort(Schluessel::Struct),
            self.wort(Schluessel::Enum),
            self.wort(Schluessel::List),
            self.wort(Schluessel::Maybe),
            self.wort(Schluessel::Map)
        );
        self.melde(pos, meldung);
        true
    }

    /// Die Vorlage `Aufgab VON T` aus der Bibliothek `nebnbei`: Das ist der Typ von
    /// `NEBNBEI f()`. Mit `BRAUCH nebnbei OIS n` heißt sie `n.Aufgab`.
    fn aufgab_vorlage(&self) -> Option<String> {
        let passt = |name: &str| name == "Aufgab" || name.ends_with(".Aufgab");
        let ist = |s: &StrukturDef| s.typ_parameter.len() == 1 && s.felder.len() == 1 && s.felder[0].name == "numma";
        self.struktur_vorlagen.iter().find(|(name, s)| passt(name) && ist(s)).map(|(name, _)| name.clone())
    }

    /// Ist das der Typ einer Aufgabe? Dann kommt zurück, was ihre Funktion zurückgibt.
    fn aufgab_ergebnis(&self, typ: Typ) -> Option<Typ> {
        let Typ::Struktur(nummer) = typ else { return None };
        let (vorlage, typen) = self.struktur_aus.get(&nummer)?;
        (Some(vorlage) == self.aufgab_vorlage().as_ref()).then(|| typen[0])
    }

    /// Liest aus einem Typ, wie er hingeschrieben ist, und dem Typ eines
    /// Werts ab, wofür die offenen Namen stehen müssen: `LISTN VON T` und
    /// eine `LISTN VON ZOI` ergibt `T` = `ZOI`. Wer zuerst kommt, gilt.
    fn gleiche_ab(&self, angabe: &TypAngabe, typ: Typ, offen: &[String], gefunden: &mut HashMap<String, Typ>) {
        match angabe {
            TypAngabe::Name { name, .. } if offen.contains(name) => {
                if !matches!(typ, Typ::Nix | Typ::Fehler) && self.fertig(typ) {
                    gefunden.entry(name.clone()).or_insert(typ);
                }
            }
            TypAngabe::Liste(innen) => {
                if let Some(element) = self.typen.element(typ) {
                    self.gleiche_ab(innen, element, offen, gefunden);
                }
            }
            // Wo VIELLEICHT T verlangt ist, passt auch ein T selbst.
            TypAngabe::Vielleicht { innen, .. } => {
                self.gleiche_ab(innen, self.typen.innen(typ).unwrap_or(typ), offen, gefunden);
            }
            TypAngabe::OderFehler { wert: Some(wert), .. } => {
                self.gleiche_ab(wert, self.typen.wert_von(typ).unwrap_or(typ), offen, gefunden);
            }
            TypAngabe::Funktion { parameter, rueckgabe, .. } => {
                if let Some(f) = self.typen.funktions_typ(typ) {
                    for (a, t) in parameter.iter().zip(&f.parameter) {
                        self.gleiche_ab(a, *t, offen, gefunden);
                    }
                    if let Some(rueckgabe) = rueckgabe {
                        self.gleiche_ab(rueckgabe, f.rueckgabe, offen, gefunden);
                    }
                }
            }
            TypAngabe::Generisch { name, argumente, .. } => {
                let aus = match typ {
                    Typ::Klasse(n) => self.klasse_aus.get(&n),
                    Typ::Struktur(n) => self.struktur_aus.get(&n),
                    _ => None,
                };
                if let Some((vorlage, typen)) = aus
                    && vorlage == name
                {
                    for (a, t) in argumente.iter().zip(typen) {
                        // `Aufgab VON T` bei einer Funktion ohne Rückgabe: Dort steht T für "nichts".
                        if let (TypAngabe::Name { name, .. }, Typ::Nix) = (a, *t)
                            && offen.contains(name)
                        {
                            gefunden.entry(name.clone()).or_insert(Typ::Nix);
                        }
                        self.gleiche_ab(a, *t, offen, gefunden);
                    }
                }
            }
            TypAngabe::Tupel { teile, .. } => {
                if let Some(typen) = self.tupel_teile(typ).filter(|t| t.len() == teile.len()) {
                    for (teil, t) in teile.iter().zip(typen) {
                        self.gleiche_ab(teil, t, offen, gefunden);
                    }
                }
            }
            TypAngabe::Verzeichnis { schluessel, wert, .. } => {
                if let Some((k, v)) = self.typen.verzeichnis(typ) {
                    self.gleiche_ab(schluessel, k, offen, gefunden);
                    self.gleiche_ab(wert, v, offen, gefunden);
                }
            }
            _ => {}
        }
    }

    /// Bestimmt aus den Werten eines Aufrufs, wofür die offenen Typen einer
    /// Vorlage stehen. Meldet, wenn einer offen bleibt.
    fn typen_ablesen(
        &mut self,
        name: &str,
        offen: &[String],
        angaben: &[TypAngabe],
        typen: &[Typ],
        pos: Position,
    ) -> Option<Vec<Typ>> {
        let mut gefunden = HashMap::new();
        for (angabe, typ) in angaben.iter().zip(typen) {
            self.gleiche_ab(angabe, *typ, offen, &mut gefunden);
        }
        if let Some(fehlt) = offen.iter().find(|o| !gefunden.contains_key(*o)) {
            let meldung = format!(
                "Bei '{name}' waaß i ned, wos '{fehlt}' sei soll: Aus de Werte in da Klammer geht's ned hervua. Schreib's dazua: {name} {} ...(...)",
                self.wort(Schluessel::From)
            );
            self.melde(pos, meldung);
            return None;
        }
        Some(offen.iter().map(|o| gefunden[o]).collect())
    }

    /// `Stapel()` oder `Paar(1, "a")`, wo der Name eine Vorlage ist: Die Typen
    /// werden aus den Werten abgelesen.
    fn vorlage_bauen(&mut self, ausdruck: &mut Ausdruck) -> Typ {
        let pos = ausdruck.pos;
        let AusdruckArt::Aufruf { name, argumente } = &mut ausdruck.art else { unreachable!() };
        let name = name.clone();
        let feld_namen: Vec<String> = match (self.klassen_vorlagen.get(&name), self.struktur_vorlagen.get(&name)) {
            (Some(k), _) => k.felder.iter().filter(|f| f.standard.is_none()).map(|f| f.name.clone()).collect(),
            (_, Some(s)) => s.felder.iter().map(|f| f.name.clone()).collect(),
            _ => unreachable!("nur für Vorlagen aufgerufen"),
        };
        if !self.ordne(&name, "Föd", argumente, &feld_namen, &[], &[], pos) {
            return Typ::Fehler;
        }
        let typen: Vec<Typ> = argumente.iter_mut().map(|a| self.ausdruck(a)).collect();
        if typen.contains(&Typ::Fehler) {
            return Typ::Fehler;
        }
        // Was in der Klammer steht, sind die Felder der Reihe nach (bei Klassen die ohne eigenen Wert).
        let (offen, angaben) = match (self.klassen_vorlagen.get(&name), self.struktur_vorlagen.get(&name)) {
            (Some(k), _) => (
                k.typ_parameter.clone(),
                k.felder.iter().filter(|f| f.standard.is_none()).map(|f| f.angabe.clone()).collect::<Vec<_>>(),
            ),
            (_, Some(s)) => (s.typ_parameter.clone(), s.felder.iter().map(|f| f.angabe.clone()).collect()),
            _ => unreachable!("nur für Vorlagen aufgerufen"),
        };
        let mut gefunden = HashMap::new();
        for (angabe, typ) in angaben.iter().zip(&typen) {
            self.gleiche_ab(angabe, *typ, &offen, &mut gefunden);
        }
        if let Some(fehlt) = offen.iter().find(|o| !gefunden.contains_key(*o)) {
            let meldung = format!(
                "Bei '{name}' waaß i ned, wos '{fehlt}' sei soll. Schreib's dazua: {name} {} ...(...)",
                self.wort(Schluessel::From)
            );
            self.melde(pos, meldung);
            return Typ::Fehler;
        }
        let gewaehlt: Vec<Typ> = offen.iter().map(|o| gefunden[o]).collect();
        if self.klassen_vorlagen.contains_key(&name) {
            match self.klassen_fassung(&name, gewaehlt, pos) {
                Typ::Klasse(nummer) => self.neu(ausdruck, nummer, Some(typen)),
                _ => Typ::Fehler,
            }
        } else {
            match self.struktur_fassung(&name, gewaehlt, pos) {
                Typ::Struktur(nummer) => self.bau(ausdruck, nummer, Some(typen)),
                _ => Typ::Fehler,
            }
        }
    }

    fn ist_aufzaehlung(&self, typ: Typ) -> bool {
        self.typen.struktur(typ).is_some_and(|s| !s.werte.is_empty())
    }

    /// `Foab.ROT`: Steht da der Name einer Aufzählung mit einem ihrer Werte dahinter, wird daraus
    /// der Wert (im Speicher: die Struktur mit der Nummer seiner Stelle).
    fn aufzaehlungswert(&mut self, ausdruck: &mut Ausdruck) -> Option<Typ> {
        let AusdruckArt::Feld { objekt, name, .. } = &ausdruck.art else { return None };
        let AusdruckArt::Variable { name: typ_name, .. } = &objekt.art else { return None };
        if self.ist_variable(typ_name) {
            return None;
        }
        let nummer = *self.struktur_nummern.get(typ_name)?;
        let werte = self.typen.strukturen[nummer as usize].werte.clone();
        if werte.is_empty() {
            return None;
        }
        let (typ_name, name, pos) = (typ_name.clone(), name.clone(), ausdruck.pos);
        let Some(stelle) = werte.iter().position(|wert| *wert == name) else {
            self.melde(pos, format!("'{typ_name}' hot kan Wert '{name}'. Es gibt: {}.", werte.join(", ")));
            ausdruck.typ = Typ::Fehler;
            return Some(Typ::Fehler);
        };
        let dabei = self.daten_von(nummer, stelle);
        if !dabei.is_empty() {
            let namen: Vec<&str> = dabei.iter().map(|(name, _, _)| name.as_str()).collect();
            let meldung = format!(
                "'{typ_name}.{name}' hot Daten dabei, de ghörn in a Klammer dahinta: {typ_name}.{name}({}).",
                namen.join(", ")
            );
            self.melde(pos, meldung);
            ausdruck.typ = Typ::Fehler;
            return Some(Typ::Fehler);
        }
        ausdruck.art = self.aufzaehlungs_bau(nummer, stelle, Vec::new(), pos);
        ausdruck.typ = Typ::Struktur(nummer);
        Some(ausdruck.typ)
    }

    /// Eine Aufzählung, bei der mindestens ein Wert Daten trägt.
    fn hat_daten(&self, typ: Typ) -> bool {
        self.typen.struktur(typ).is_some_and(StrukturInfo::hat_daten)
    }

    /// Was der Wert an dieser Stelle der Aufzählung dabei hat: Name, Typ und in welchem Feld es liegt.
    fn daten_von(&self, nummer: u32, stelle: usize) -> Vec<(String, Typ, usize)> {
        self.typen.strukturen[nummer as usize].daten.get(stelle).cloned().unwrap_or_default()
    }

    /// Der Wert einer Aufzählung, wie er im Speicher liegt: die Nummer seiner Stelle und dahinter
    /// die Felder für die Daten. `gegeben` sind die Daten dieses Werts (schon geprüft und
    /// angepasst); in allen Feldern, die er nicht braucht, steht 0 oder `NIX`.
    fn aufzaehlungs_bau(&mut self, nummer: u32, stelle: usize, mut gegeben: Vec<Ausdruck>, pos: Position) -> AusdruckArt {
        let felder = self.typen.strukturen[nummer as usize].felder.clone();
        let dabei = self.daten_von(nummer, stelle);
        let fertig = |art: AusdruckArt, typ: Typ| Ausdruck { art, pos, typ };
        let mut argumente = vec![fertig(AusdruckArt::Zoi(stelle as i64), Typ::Zoi)];
        for (i, (_, platz_typ)) in felder.iter().enumerate().skip(1) {
            let wert = match dabei.iter().position(|(_, _, feld)| *feld == i) {
                Some(k) if k < gegeben.len() => {
                    let mut wert = std::mem::replace(&mut gegeben[k], Ausdruck::neu(AusdruckArt::Nix, pos));
                    if wert.typ != *platz_typ && wert.typ != Typ::Fehler && *platz_typ != Typ::Fehler {
                        einpacken(&mut wert, *platz_typ);
                    }
                    wert
                }
                _ => match platz_typ {
                    Typ::Zoi => fertig(AusdruckArt::Zoi(0), Typ::Zoi),
                    Typ::Kommazoi => fertig(AusdruckArt::Kommazoi(0.0), Typ::Kommazoi),
                    Typ::Jona => fertig(AusdruckArt::Jona(false), Typ::Jona),
                    Typ::Vielleicht { .. } => fertig(AusdruckArt::Nix, *platz_typ),
                    _ => fertig(AusdruckArt::Zoi(0), Typ::Fehler),
                },
            };
            argumente.push(wert);
        }
        AusdruckArt::Bau { struktur: nummer, argumente }
    }

    /// `Form.KREIS(2.5)`: ein Wert einer Aufzählung mit seinen Daten.
    fn aufzaehlungs_aufruf(&mut self, ausdruck: &mut Ausdruck) -> Option<Typ> {
        let AusdruckArt::Methode { objekt, name, .. } = &ausdruck.art else { return None };
        let AusdruckArt::Variable { name: typ_name, .. } = &objekt.art else { return None };
        if self.ist_variable(typ_name) {
            return None;
        }
        let nummer = *self.struktur_nummern.get(typ_name)?;
        let werte = self.typen.strukturen[nummer as usize].werte.clone();
        if werte.is_empty() {
            return None;
        }
        let (typ_name, name, pos) = (typ_name.clone(), name.clone(), ausdruck.pos);
        let AusdruckArt::Methode { mut argumente, .. } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) else {
            unreachable!()
        };
        ausdruck.typ = Typ::Fehler;
        if let Some(stelle) = werte.iter().position(|wert| *wert == name) {
            let namen: Vec<String> = self.daten_von(nummer, stelle).into_iter().map(|(feld, _, _)| feld).collect();
            if !namen.is_empty() && !self.ordne(&format!("{typ_name}.{name}"), "Wert", &mut argumente, &namen, &[], &[], pos) {
                return Some(Typ::Fehler);
            }
        }
        let typen: Vec<Typ> = argumente.iter_mut().map(|a| self.ausdruck(a)).collect();
        let Some(stelle) = werte.iter().position(|wert| *wert == name) else {
            self.melde(pos, format!("'{typ_name}' hot kan Wert '{name}'. Es gibt: {}.", werte.join(", ")));
            return Some(Typ::Fehler);
        };
        let dabei = self.daten_von(nummer, stelle);
        if dabei.is_empty() {
            self.melde(pos, format!("'{typ_name}.{name}' hot kane Daten dabei. Loss de Klammer weg."));
            return Some(Typ::Fehler);
        }
        if dabei.len() != argumente.len() {
            let namen: Vec<&str> = dabei.iter().map(|(name, _, _)| name.as_str()).collect();
            let meldung = format!(
                "'{typ_name}.{name}' hot {} dabei ({}), du gibst eam {}.",
                anzahl(dabei.len()),
                namen.join(", "),
                anzahl(argumente.len())
            );
            self.melde(pos, meldung);
            return Some(Typ::Fehler);
        }
        for (i, (argument, (feld, ziel, _))) in argumente.iter_mut().zip(&dabei).enumerate() {
            if !self.anpassen(argument, *ziel) {
                let meldung = format!(
                    "'{typ_name}.{name}' wü fia '{feld}' {}, du gibst eam {}.",
                    self.typ_name(*ziel),
                    self.typ_name(typen[i])
                );
                self.melde(argument.pos, meldung);
            }
        }
        ausdruck.art = self.aufzaehlungs_bau(nummer, stelle, argumente, pos);
        ausdruck.typ = Typ::Struktur(nummer);
        Some(ausdruck.typ)
    }

    /// `BEI Form.KREIS(r, _) DAUN`: Für jedes Stück in der Klammer wird nachgeschaut, was der Wert
    /// an dieser Stelle dabei hat. Ein Name wird im Fall zu einer Variable damit, `_` heißt
    /// "brauch ich nicht", alles andere ist wieder ein Muster (siehe [`Self::muster_innen`]).
    #[allow(clippy::too_many_arguments)]
    fn muster_daten(
        &mut self,
        nummer: u32,
        stelle: usize,
        wert_text: &str,
        stuecke: &[Ausdruck],
        quelle: &Ausdruck,
        pos: Position,
        bedingungen: &mut Vec<Ausdruck>,
        variablen: &mut Vec<Anweisung>,
    ) {
        let dabei = self.daten_von(nummer, stelle);
        if dabei.is_empty() {
            self.melde(pos, format!("'{wert_text}' hot kane Daten dabei. Loss de Klammer weg."));
            return;
        }
        if dabei.len() != stuecke.len() {
            let alle: Vec<&str> = dabei.iter().map(|(name, _, _)| name.as_str()).collect();
            let meldung = format!(
                "'{wert_text}' hot {} dabei ({}), in da Klammer {}. Fia des, wos d' ned brauchst, schreib _.",
                anzahl(dabei.len()),
                alle.join(", "),
                match stuecke.len() {
                    0 => "steht nix".to_string(),
                    1 => "steht ana".to_string(),
                    n => format!("stehn {n}"),
                }
            );
            self.melde(pos, meldung);
            return;
        }
        let felder = self.typen.strukturen[nummer as usize].felder.clone();
        for (stueck, (_, typ, feld)) in stuecke.iter().zip(&dabei) {
            if *typ == Typ::Fehler || matches!(&stueck.art, AusdruckArt::Variable { name, .. } if name == "_") {
                continue;
            }
            let (feld_name, platz_typ) = felder[*feld].clone();
            let mut wert =
                Ausdruck::neu(AusdruckArt::Feld { objekt: Box::new(quelle.clone()), name: feld_name, nummer: 0 }, stueck.pos);
            self.ausdruck(&mut wert);
            if platz_typ != *typ {
                // Im Feld liegt VIELLEICHT <typ>; bei diesem Wert der Aufzählung ist es sicher nicht NIX.
                wert = Ausdruck { art: AusdruckArt::Sicher { innen: Box::new(wert) }, pos: stueck.pos, typ: *typ };
            }
            self.muster_innen(wert, *typ, stueck, bedingungen, variablen);
        }
    }

    /// Ein Stück in einer Klammer hinter `BEI`. `quelle` liest, was an dieser Stelle steht (schon
    /// geprüft), `typ` ist der Typ davon.
    ///
    ///  - ein Name: Unter dem gibt es das im Fall als Variable; `_` heißt "brauch ich nicht";
    ///  - noch ein Wert einer Aufzählung mit Daten (`Form.KREIS(r)`) oder ein Tupel (`(a, 0)`):
    ///    Es wird weiter zerlegt;
    ///  - alles andere ist ein Wert: Was an der Stelle steht, muss gleich sein.
    fn muster_innen(
        &mut self,
        quelle: Ausdruck,
        typ: Typ,
        muster: &Ausdruck,
        bedingungen: &mut Vec<Ausdruck>,
        variablen: &mut Vec<Anweisung>,
    ) {
        let wo = muster.pos;
        if let AusdruckArt::Variable { name, .. } = &muster.art {
            if name != "_" {
                variablen.push(Anweisung {
                    art: AnweisungArt::Deklaration { name: name.clone(), angabe: None, wert: quelle, id: 0 },
                    pos: wo,
                });
            }
            return;
        }
        if !self.muster_zerlegen(&quelle, typ, muster, bedingungen, variablen) {
            bedingungen.push(Ausdruck::neu(
                AusdruckArt::Binaer { op: BinaerOp::Gleich, links: Box::new(quelle), rechts: Box::new(muster.clone()) },
                wo,
            ));
        }
    }

    /// Zerlegt, wenn das Muster eines zum Zerlegen ist: der Wert einer Aufzählung mit Daten
    /// (`Form.KREIS(r)`, auch `Form.PUNKT`) oder ein Tupel (`(a, 0)`). Sagt, ob es so eines war.
    fn muster_zerlegen(
        &mut self,
        quelle: &Ausdruck,
        typ: Typ,
        muster: &Ausdruck,
        bedingungen: &mut Vec<Ausdruck>,
        variablen: &mut Vec<Anweisung>,
    ) -> bool {
        let wo = muster.pos;
        let Typ::Struktur(nummer) = typ else { return false };
        if let AusdruckArt::Tupel { teile } = &muster.art {
            if !self.typen.strukturen[nummer as usize].tupel {
                return false;
            }
            let felder = self.typen.strukturen[nummer as usize].felder.clone();
            if felder.len() != teile.len() {
                let meldung = format!("Des Tupel hot {} Teile, in da Klammer stehn oba {}.", felder.len(), teile.len());
                self.melde(wo, meldung);
                return true;
            }
            for (teil, (feld_name, feld_typ)) in teile.iter().zip(felder) {
                if matches!(&teil.art, AusdruckArt::Variable { name, .. } if name == "_") {
                    continue;
                }
                let mut stueck =
                    Ausdruck::neu(AusdruckArt::Feld { objekt: Box::new(quelle.clone()), name: feld_name, nummer: 0 }, teil.pos);
                self.ausdruck(&mut stueck);
                self.muster_innen(stueck, feld_typ, teil, bedingungen, variablen);
            }
            return true;
        }
        if !self.hat_daten(typ) {
            return false;
        }
        let (typ_name, werte) = {
            let s = &self.typen.strukturen[nummer as usize];
            (s.name.clone(), s.werte.clone())
        };
        let Some((wert_name, klammer)) = fall_muster(muster, &typ_name) else { return false };
        let Some(stelle) = werte.iter().position(|w| w == wert_name) else { return false };
        // Welcher Wert der Aufzählung es ist, sagt seine Nummer.
        let welcher =
            Ausdruck::neu(AusdruckArt::Feld { objekt: Box::new(quelle.clone()), name: "#wert".to_string(), nummer: 0 }, wo);
        bedingungen.push(Ausdruck::neu(
            AusdruckArt::Binaer {
                op: BinaerOp::Gleich,
                links: Box::new(welcher),
                rechts: Box::new(Ausdruck::neu(AusdruckArt::Zoi(stelle as i64), wo)),
            },
            wo,
        ));
        if let Some(stuecke) = klammer {
            let wert_text = format!("{typ_name}.{wert_name}");
            self.muster_daten(nummer, stelle, &wert_text, stuecke, quelle, wo, bedingungen, variablen);
        }
        true
    }

    /// `BEI Gegner DAUN` und `BEI Gegner OIS g DAUN`, wenn hinter `JE NOCHDEM` ein Objekt steht:
    /// Welche Klasse (oder Schnittstelle) gemeint ist und unter welchem Namen das Objekt im Fall
    /// als diese Klasse da ist.
    fn muster_klasse(&self, muster: &Ausdruck) -> Option<(String, Option<(String, Position)>)> {
        let klasse = |a: &Ausdruck| match &a.art {
            AusdruckArt::Variable { name, .. } if !self.ist_variable(name) && self.klassen_nummern.contains_key(name) => {
                Some(name.clone())
            }
            _ => None,
        };
        match &muster.art {
            AusdruckArt::Als { objekt, angabe: TypAngabe::Name { name, pos }, .. } => {
                klasse(objekt).map(|k| (k, Some((name.clone(), *pos))))
            }
            _ => klasse(muster).map(|k| (k, None)),
        }
    }

    /// Nimmt das Muster alles, was an seiner Stelle stehen kann? (Ein Name, `_`, oder ein Tupel
    /// aus lauter solchen.)
    fn muster_nimmt_alles(muster: &Ausdruck) -> bool {
        match &muster.art {
            AusdruckArt::Variable { .. } => true,
            AusdruckArt::Tupel { teile } => teile.iter().all(Self::muster_nimmt_alles),
            _ => false,
        }
    }

    /// `JE NOCHDEM wert BEI ... DAUN ... [SUNST ...] PASST SCHO`. Daraus wird, was man sonst von
    /// Hand schriebe: der Wert einmal in eine eigene Variable, dann eine Kette aus WENN und
    /// SUNST WENN. So gilt dafür alles, was für WENN gilt, und die Code-Erzeugung braucht nichts
    /// Eigenes. Bei einer Aufzählung wird zusätzlich geprüft, dass kein Wert vergessen ist.
    ///
    /// Hinter `BEI` steht ein Wert zum Vergleichen, ein Bereich oder ein Muster: der Wert einer
    /// Aufzählung mit Daten (`Form.KREIS(r)`), ein Tupel (`(0, rest)`), eine Klasse (`Gegner`,
    /// `Gegner OIS g`). Muster dürfen ineinanderstecken.
    fn je_nachdem(&mut self, anweisung: &mut Anweisung) {
        let pos = anweisung.pos;
        let alt = std::mem::replace(&mut anweisung.art, AnweisungArt::Folge(Vec::new()));
        let AnweisungArt::JeNachdem { wert, faelle, sunst } = alt else { unreachable!() };
        // Der Name lässt sich im Programm nicht hinschreiben und ist für jede Stelle ein anderer.
        let name = format!("#je{}:{}", pos.zeile, pos.spalte);
        let mut deklaration =
            Anweisung { art: AnweisungArt::Deklaration { name: name.clone(), angabe: None, wert, id: 0 }, pos };
        self.anweisung(&mut deklaration);
        let typ = match &deklaration.art {
            AnweisungArt::Deklaration { wert, .. } => wert.typ,
            _ => Typ::Fehler,
        };

        // Bei einer Aufzählung: Welche Werte kommen vor, welche fehlen, welche doppelt?
        // Ein Fall zählt nur, wenn er den Wert mit allen Daten nimmt (nicht `Form.KREIS(0)`).
        let (typ_name, werte) =
            self.typen.struktur(typ).map(|s| (s.name.clone(), s.werte.clone())).unwrap_or_default();
        let mut alle_da = false;
        if !werte.is_empty() {
            let mut gesehen: Vec<String> = Vec::new();
            let mut doppelt: Vec<(Position, String)> = Vec::new();
            for fall in &faelle {
                for fall_wert in &fall.werte {
                    if let FallWert::Gleich(a) = fall_wert
                        && let Some((wert_name, klammer)) = fall_muster(a, &typ_name)
                        && werte.iter().any(|w| w == wert_name)
                        && klammer.is_none_or(|stuecke| stuecke.iter().all(Self::muster_nimmt_alles))
                    {
                        if gesehen.iter().any(|g| g == wert_name) {
                            doppelt.push((a.pos, wert_name.to_string()));
                        } else {
                            gesehen.push(wert_name.to_string());
                        }
                    }
                }
            }
            for (wo, wert_name) in doppelt {
                let meldung = format!("'{typ_name}.{wert_name}' kummt in dem {} zwamoi vua.", self.wort(Schluessel::Match));
                self.melde(wo, meldung);
            }
            let fehlt: Vec<String> =
                werte.iter().filter(|w| !gesehen.contains(w)).map(|w| format!("{typ_name}.{w}")).collect();
            alle_da = fehlt.is_empty();
            if !alle_da && sunst.is_none() {
                let meldung = format!(
                    "Bei dem {} fehlt no: {}. Schreib dafia an Foi mit {} oda {} fia ollas aundare.",
                    self.wort(Schluessel::Match),
                    fehlt.join(", "),
                    self.wort(Schluessel::Case),
                    self.wort(Schluessel::Else)
                );
                self.melde(pos, meldung);
            }
        }

        // Bei einem Objekt: Ein Fall, vor dem schon seine eigene Klasse oder eine steht, von der
        // sie erbt, kommt nie dran.
        if matches!(typ, Typ::Klasse(_)) {
            let mut davor: Vec<(u32, String)> = Vec::new();
            for fall in &faelle {
                let mut dieser: Vec<(u32, String)> = Vec::new();
                for fall_wert in &fall.werte {
                    let FallWert::Gleich(a) = fall_wert else { continue };
                    let Some((klasse, _)) = self.muster_klasse(a) else { continue };
                    let nummer = self.klassen_nummern[&klasse];
                    if let Some((_, vorher)) = davor.iter().find(|(eltern, _)| self.typen.erbt_von(nummer, *eltern)) {
                        let meldung = if *vorher == klasse {
                            format!("'{klasse}' kummt in dem {} zwamoi vua.", self.wort(Schluessel::Match))
                        } else {
                            format!(
                                "Der Foi '{klasse}' kummt nia drau: Davua steht scho '{vorher}', und a jeds '{klasse}' is a '{vorher}'. Schreib '{klasse}' weida obn hi."
                            )
                        };
                        self.melde(a.pos, meldung);
                    }
                    dieser.push((nummer, klasse));
                }
                davor.extend(dieser);
            }
        }

        // Die Kette von hinten aufbauen: Jeder Fall ist ein WENN, der Rest steht in seinem SUNST.
        let zwei = |op: BinaerOp, links: Ausdruck, rechts: Ausdruck, wo: Position| {
            Ausdruck::neu(AusdruckArt::Binaer { op, links: Box::new(links), rechts: Box::new(rechts) }, wo)
        };
        let variable = |wo: Position| Ausdruck::neu(AusdruckArt::Variable { name: name.clone(), id: 0 }, wo);
        let ohne_sunst = sunst.is_none();
        let mut rest: Vec<Anweisung> = sunst.unwrap_or_default();
        let anzahl = faelle.len();
        for (i, fall) in faelle.into_iter().enumerate().rev() {
            let mut bedingung: Option<Ausdruck> = None;
            // Was vor der Frage steht (ein Objekt als die Klasse, nach der gefragt wird) und was
            // der Fall an Variablen bekommt (`BEI Form.KREIS(r) DAUN`, `BEI Gegner OIS g DAUN`).
            let mut vorher: Vec<Anweisung> = Vec::new();
            let mut variablen: Vec<Anweisung> = Vec::new();
            let mehrere = fall.werte.len() > 1;
            // Ein Muster aus lauter Namen und _ nimmt alles, was kommen kann.
            let mut nimmt_alles = false;
            let mut gemeldet = false;
            for fall_wert in fall.werte {
                let (wo, eine) = match fall_wert {
                    FallWert::Gleich(a) => {
                        let wo = a.pos;
                        let mut teile: Vec<Ausdruck> = Vec::new();
                        let mut neue: Vec<Anweisung> = Vec::new();
                        let mut quelle = variable(wo);
                        self.ausdruck(&mut quelle);
                        if self.muster_zerlegen(&quelle, typ, &a, &mut teile, &mut neue) {
                            // Eine Aufzählung mit Daten oder ein Tupel: schon zerlegt.
                        } else if let (Typ::Klasse(_), Some((klasse, bindung))) = (typ, self.muster_klasse(&a)) {
                            let als = Ausdruck::neu(
                                AusdruckArt::Als {
                                    objekt: Box::new(variable(wo)),
                                    angabe: TypAngabe::Name { name: klasse, pos: wo },
                                    klasse: 0,
                                },
                                wo,
                            );
                            let nix = Ausdruck::neu(AusdruckArt::Nix, wo);
                            match bindung {
                                None => teile.push(zwei(BinaerOp::Ungleich, als, nix, wo)),
                                Some((neu, neu_pos)) => {
                                    // Wie von Hand: SOG AU x = w OIS Gegner OIDA, WENN x != NIX DAUN ...
                                    let versteckt = format!("#als{}:{}", neu_pos.zeile, neu_pos.spalte);
                                    let hier = |wo: Position| {
                                        Ausdruck::neu(AusdruckArt::Variable { name: versteckt.clone(), id: 0 }, wo)
                                    };
                                    vorher.push(Anweisung {
                                        art: AnweisungArt::Deklaration { name: versteckt.clone(), angabe: None, wert: als, id: 0 },
                                        pos: wo,
                                    });
                                    teile.push(zwei(BinaerOp::Ungleich, hier(wo), nix, wo));
                                    neue.push(Anweisung {
                                        art: AnweisungArt::Deklaration { name: neu, angabe: None, wert: hier(neu_pos), id: 0 },
                                        pos: neu_pos,
                                    });
                                }
                            }
                        } else {
                            teile.push(zwei(BinaerOp::Gleich, variable(wo), a.clone(), wo));
                        }
                        if mehrere && !neue.is_empty() {
                            if !gemeldet {
                                let meldung = format!(
                                    "Waun a Foi wos aussehoit (an Nom vagibt), geht nua a Wert je {}.",
                                    self.wort(Schluessel::Case)
                                );
                                self.melde(wo, meldung);
                            }
                            gemeldet = true;
                            neue.clear();
                        }
                        variablen.extend(neue);
                        nimmt_alles |= teile.is_empty();
                        // Alles muss zutreffen; ein Muster aus lauter Namen trifft immer zu.
                        let eine = teile
                            .into_iter()
                            .reduce(|bisher, dazu| zwei(BinaerOp::Und, bisher, dazu, wo))
                            .unwrap_or_else(|| Ausdruck::neu(AusdruckArt::Jona(true), wo));
                        (wo, eine)
                    }
                    FallWert::Bereich(von, bis) => {
                        let wo = von.pos;
                        let ab = zwei(BinaerOp::GroesserGleich, variable(wo), von, wo);
                        let hoechstens = zwei(BinaerOp::KleinerGleich, variable(wo), bis, wo);
                        (wo, zwei(BinaerOp::Und, ab, hoechstens, wo))
                    }
                };
                bedingung = Some(match bedingung {
                    None => eine,
                    Some(bisher) => zwei(BinaerOp::Oda, bisher, eine, wo),
                });
            }
            let mut bedingung = bedingung.expect("der Parser verlangt mindestens einen Wert je Fall");
            variablen.extend(fall.block);
            let block = variablen;
            let letzter = i == anzahl - 1 && ohne_sunst;
            if nimmt_alles && !letzter {
                let meldung = format!(
                    "Der Foi nimmt ollas, wos kumma kau: Wos dahinta steht, kummt nia drau. Schreib eam gaunz noch hintn (oda nimm {}).",
                    self.wort(Schluessel::Else)
                );
                self.melde(fall.pos, meldung);
            }
            if (alle_da && letzter) || nimmt_alles {
                // Alle Werte der Aufzählung kommen vor (oder der Fall nimmt ohnehin alles): Der
                // letzte Fall ist "alles andere". So weiß auch die Prüfung, ob jeder Weg etwas
                // zurückgibt, dass kein Fall fehlen kann.
                self.ausdruck(&mut bedingung);
                rest = vec![Anweisung { art: AnweisungArt::Block(block), pos: fall.pos }];
            } else {
                vorher.push(Anweisung { art: AnweisungArt::Wenn { bedingung, dann: block, sunst: rest }, pos: fall.pos });
                rest = vorher;
            }
        }
        for teil in &mut rest {
            self.anweisung(teil);
        }
        let mut teile = vec![deklaration];
        teile.extend(rest);
        anweisung.art = AnweisungArt::Folge(teile);
    }

    /// `ERWOAT(bedingung) OIDA` in einem Test. Daraus wird, was man sonst von Hand schriebe:
    ///
    /// ```text
    /// SOG AU links = ... OIDA                  # bei einem Vergleich: beide Seiten einmal ausrechnen
    /// SOG AU rechts = ... OIDA
    /// WENN links == rechts DAUN
    /// SUNST
    ///     SCHREIB("  FOISCH  <Test> (Zeile 12)") OIDA
    ///     SCHREIB("          erwoat: <die Bedingung, wie sie dasteht>") OIDA
    ///     SCHREIB("          woa:   ", links, "==", rechts) OIDA
    ///     GIB ZRUCK FEHLA(<schon gemeldet>) OIDA
    /// PASST SCHO
    /// ```
    ///
    /// Eine Variable und ein `NIX` bleiben stehen, wie sie sind: So weiß die Prüfung nach
    /// `ERWOAT(x != NIX)`, dass `x` da ist, genau wie nach einem `WENN` mit `GIB ZRUCK`.
    fn erwarte(&mut self, anweisung: &mut Anweisung) {
        let pos = anweisung.pos;
        let alt = std::mem::replace(&mut anweisung.art, AnweisungArt::Folge(Vec::new()));
        let AnweisungArt::Erwarte { mut bedingung, text } = alt else { unreachable!() };
        let test = match &self.test {
            Some(test) if self.lambdas.is_empty() => test.clone(),
            _ => {
                let meldung = format!(
                    "{} geht nur direkt in an {}, ned in ana {} und ned im Hauptprogramm.",
                    self.wort(Schluessel::Expect),
                    self.wort(Schluessel::Test),
                    self.wort(Schluessel::Function)
                );
                self.melde(pos, meldung);
                self.ausdruck(&mut bedingung);
                return;
            }
        };
        let text_wert = |inhalt: String, wo: Position| Ausdruck::neu(AusdruckArt::Text(inhalt), wo);
        let schreib = |argumente: Vec<Ausdruck>| Anweisung { art: AnweisungArt::Schreib { argumente }, pos };
        let mut teile: Vec<Anweisung> = Vec::new();
        // Was neben "woa:" steht: die Werte der beiden Seiten und das Zeichen dazwischen.
        let mut gewesen: Vec<Ausdruck> = Vec::new();

        let vergleich = matches!(
            &bedingung.art,
            AusdruckArt::Binaer {
                op: BinaerOp::Gleich
                    | BinaerOp::Ungleich
                    | BinaerOp::Kleiner
                    | BinaerOp::KleinerGleich
                    | BinaerOp::Groesser
                    | BinaerOp::GroesserGleich,
                ..
            }
        );
        let pruefung = if vergleich {
            let AusdruckArt::Binaer { op, links, rechts } = bedingung.art else { unreachable!() };
            // Bei NIX und [] steht der Typ erst durch die andere Seite fest: Die bleiben, wo sie sind.
            let offen = |a: &Ausdruck| match &a.art {
                AusdruckArt::Nix => true,
                AusdruckArt::ListenWert { elemente } => elemente.is_empty(),
                _ => false,
            };
            let mut seiten: Vec<Ausdruck> = Vec::new();
            let mut zeigen: Vec<Option<Ausdruck>> = Vec::new();
            for (nummer, seite) in [*links, *rechts].into_iter().enumerate() {
                let wo = seite.pos;
                if offen(&seite) {
                    seiten.push(seite);
                    zeigen.push(None);
                } else if matches!(seite.art, AusdruckArt::Variable { .. }) {
                    zeigen.push(Some(seite.clone()));
                    seiten.push(seite);
                } else {
                    // Der Name lässt sich im Programm nicht hinschreiben und ist für jede Stelle ein anderer.
                    let name = format!("#erwoat{}:{}:{nummer}", pos.zeile, pos.spalte);
                    let mut deklaration =
                        Anweisung { art: AnweisungArt::Deklaration { name: name.clone(), angabe: None, wert: seite, id: 0 }, pos };
                    self.anweisung(&mut deklaration);
                    teile.push(deklaration);
                    let variable = Ausdruck::neu(AusdruckArt::Variable { name, id: 0 }, wo);
                    zeigen.push(Some(variable.clone()));
                    seiten.push(variable);
                }
            }
            let zeichen = match op {
                BinaerOp::Gleich => "==",
                BinaerOp::Ungleich => "!=",
                BinaerOp::Kleiner => "<",
                BinaerOp::KleinerGleich => "<=",
                BinaerOp::Groesser => ">",
                _ => ">=",
            };
            // Ein Text bekommt Anführungszeichen, damit man auch einen leeren und Leerzeichen am Rand sieht.
            let zeig = |pruefer: &mut Self, wert: Ausdruck| {
                let ist_text = match &wert.art {
                    AusdruckArt::Variable { name, .. } => pruefer.finde_variable(name).is_some_and(|v| v.typ == Typ::Kettn),
                    _ => false,
                };
                if ist_text {
                    let wo = wert.pos;
                    let vorne = Ausdruck::neu(
                        AusdruckArt::Binaer { op: BinaerOp::Plus, links: Box::new(text_wert("\"".to_string(), wo)), rechts: Box::new(wert) },
                        wo,
                    );
                    Ausdruck::neu(
                        AusdruckArt::Binaer { op: BinaerOp::Plus, links: Box::new(vorne), rechts: Box::new(text_wert("\"".to_string(), wo)) },
                        wo,
                    )
                } else {
                    wert
                }
            };
            match (zeigen[0].take(), zeigen[1].take()) {
                (Some(l), Some(r)) => {
                    gewesen.push(zeig(self, l));
                    gewesen.push(text_wert(zeichen.to_string(), pos));
                    gewesen.push(zeig(self, r));
                }
                (Some(eine), None) | (None, Some(eine)) => gewesen.push(zeig(self, eine)),
                (None, None) => {}
            }
            let rechts = seiten.pop().expect("zwei Seiten");
            let links = seiten.pop().expect("zwei Seiten");
            Ausdruck::neu(AusdruckArt::Binaer { op, links: Box::new(links), rechts: Box::new(rechts) }, bedingung.pos)
        } else {
            bedingung
        };

        let mut sunst = vec![schreib(vec![text_wert(format!("  FOISCH  {test} (Zeile {})", pos.zeile), pos)])];
        if !text.is_empty() {
            sunst.push(schreib(vec![text_wert(format!("          erwoat: {text}"), pos)]));
        }
        if !gewesen.is_empty() {
            let mut argumente = vec![text_wert("          woa:   ".to_string(), pos)];
            argumente.extend(gewesen);
            sunst.push(schreib(argumente));
        }
        let gemeldet = Ausdruck::neu(
            AusdruckArt::Umwandlung { ziel: Typ::Fehla, innen: Box::new(text_wert(TEST_GEMELDET.to_string(), pos)) },
            pos,
        );
        sunst.push(Anweisung { art: AnweisungArt::GibZruck { wert: Some(gemeldet) }, pos });
        // Stimmt die Bedingung, geht es einfach weiter; sonst wird gemeldet und der Test hört auf.
        // (So gilt danach, was die Bedingung über NIX sagt, wie nach jedem WENN.)
        let mut wenn = Anweisung { art: AnweisungArt::Wenn { bedingung: pruefung, dann: Vec::new(), sunst }, pos };
        self.wenn_wort = Some(Schluessel::Expect);
        self.anweisung(&mut wenn);
        teile.push(wenn);
        anweisung.art = AnweisungArt::Folge(teile);
    }

    /// Der erste Typ in `typ`, bei dem man nicht sagen kann, ob zwei Werte gleich sind
    /// (Funktionen, ein Wert ODA FEHLA), oder `None`, wenn sich alles vergleichen lässt.
    /// Objekte gehen: Sie sind gleich, wenn es dasselbe Objekt ist.
    fn gleich_hindernis(&self, typ: Typ, gesehen: &mut Vec<Typ>) -> Option<Typ> {
        if gesehen.contains(&typ) {
            return None;
        }
        gesehen.push(typ);
        match typ {
            Typ::Zoi | Typ::Kommazoi | Typ::Jona | Typ::Kettn | Typ::Klasse(_) | Typ::Fehler => None,
            Typ::Byte | Typ::Zoi32 | Typ::Kommazoi32 => None,
            Typ::Struktur(_) => {
                let felder: Vec<Typ> = self.typen.struktur(typ).map(|s| s.felder.iter().map(|(_, t)| *t).collect())?;
                felder.into_iter().find_map(|feld| self.gleich_hindernis(feld, gesehen))
            }
            Typ::Liste(_) => self.gleich_hindernis(self.typen.element(typ)?, gesehen),
            Typ::Vielleicht { .. } => self.gleich_hindernis(self.typen.innen(typ)?, gesehen),
            Typ::Verzeichnis(_) => self.gleich_hindernis(self.typen.verzeichnis(typ)?.1, gesehen),
            _ => Some(typ),
        }
    }

    /// Der erste Typ in `typ`, der sich nicht als JSON schreiben und lesen lässt,
    /// oder `None`, wenn alles geht. `gesehen` verhindert, dass eine Struktur,
    /// die sich über eine Liste selbst enthält, ohne Ende geprüft wird.
    fn json_hindernis(&self, typ: Typ, gesehen: &mut Vec<Typ>) -> Option<Typ> {
        if gesehen.contains(&typ) {
            return None;
        }
        gesehen.push(typ);
        match typ {
            Typ::Zoi | Typ::Kommazoi | Typ::Jona | Typ::Kettn | Typ::Fehler => None,
            Typ::Byte | Typ::Zoi32 | Typ::Kommazoi32 => None,
            // Für eine Aufzählung mit Daten gibt es noch keine Schreibweise in JSON.
            Typ::Struktur(_) if self.hat_daten(typ) => Some(typ),
            Typ::Struktur(_) => {
                let felder: Vec<Typ> = self.typen.struktur(typ).map(|s| s.felder.iter().map(|(_, t)| *t).collect())?;
                felder.into_iter().find_map(|feld| self.json_hindernis(feld, gesehen))
            }
            Typ::Liste(_) => self.json_hindernis(self.typen.element(typ)?, gesehen),
            Typ::Vielleicht { .. } => self.json_hindernis(self.typen.innen(typ)?, gesehen),
            Typ::Verzeichnis(_) => {
                let (schluessel, wert) = self.typen.verzeichnis(typ)?;
                // Die Namen in einem JSON-Objekt sind immer Texte.
                if schluessel == Typ::Kettn { self.json_hindernis(wert, gesehen) } else { Some(typ) }
            }
            _ => Some(typ),
        }
    }

    /// Meldet einen Fehler, wenn sich ein Wert dieses Typs nicht als JSON schreiben und lesen lässt.
    fn json_verlangt(&mut self, typ: Typ, pos: Position) {
        let Some(hindernis) = self.json_hindernis(typ, &mut Vec::new()) else { return };
        // Steckt das Hindernis weiter innen (in einem Feld, in einer Liste), steht dabei, wo.
        let wer = self.typ_name(typ).replacen("a ", "A ", 1);
        let anfang = if hindernis == typ {
            format!("{wer} geht ned ois JSON.")
        } else {
            format!("{wer} geht ned ois JSON, weu do {} drinsteckt.", self.typ_name(hindernis))
        };
        let rat = if matches!(hindernis, Typ::Klasse(_)) {
            format!(
                " Fia a {} schreibst da a {} mit dem, wos ins JSON soll.",
                self.wort(Schluessel::Class),
                self.wort(Schluessel::Struct)
            )
        } else {
            String::new()
        };
        let meldung = format!(
            "{anfang} Es gehn {}, {}, {}, {}, wos mit {} augsogt is, {}, {} und {} mit {} ois Schlüssl.{rat}",
            self.wort(Schluessel::Int),
            self.wort(Schluessel::Float),
            self.wort(Schluessel::Boolean),
            self.wort(Schluessel::Text),
            self.wort(Schluessel::Struct),
            self.wort(Schluessel::List),
            self.wort(Schluessel::Maybe),
            self.wort(Schluessel::Map),
            self.wort(Schluessel::Text)
        );
        self.melde(pos, meldung);
    }

    /// `Stapel VON ZOI(...)`: ein neuer Wert, dessen Typ dabeisteht.
    fn erzeug(&mut self, ausdruck: &mut Ausdruck) -> Typ {
        let pos = ausdruck.pos;
        let AusdruckArt::Erzeug { mut angabe, mut argumente } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix)
        else {
            unreachable!()
        };
        // Eine Vorlage neben festen Fassungen heißt hier anders (siehe `vorlage_neben`).
        if let TypAngabe::Generisch { name, .. } = &mut angabe
            && let Some(intern) = self.vorlage_neben.get(name.as_str())
        {
            *name = intern.clone();
        }
        // `neicha_kanal VON ZOI()`: eine Funktion mit VON, bei der die Typen dabeistehen
        // (weil sie sich aus den Werten in der Klammer nicht ablesen lassen).
        if let TypAngabe::Generisch { name, argumente: angaben, .. } = &angabe
            && self.funktions_vorlagen.contains_key(name)
        {
            let gewaehlt: Vec<Typ> = angaben.iter().map(|a| self.typ_aus(a)).collect();
            if !self.ordne_funktion(name, &mut argumente, pos) {
                return Typ::Fehler;
            }
            let typen: Vec<Typ> = argumente.iter_mut().map(|a| self.ausdruck(a)).collect();
            let offen = self.funktions_vorlagen[name].typ_parameter.clone();
            if gewaehlt.contains(&Typ::Fehler)
                || typen.contains(&Typ::Fehler)
                || !self.typen_anzahl_passt(name, &offen, gewaehlt.len(), pos)
            {
                return Typ::Fehler;
            }
            let (parameter, bedingungen) = {
                let vorlage = &self.funktions_vorlagen[name];
                (vorlage.typ_parameter.clone(), vorlage.typ_bedingungen.clone())
            };
            if !self.bedingungen_passen(name, &parameter, &bedingungen, &gewaehlt, pos) {
                return Typ::Fehler;
            }
            let fassung = self.funktions_fassung(name, gewaehlt);
            self.draussen_pruefen(name, &fassung, pos);
            let typ = self.aufruf(&fassung, &mut argumente, &typen, pos);
            ausdruck.art = AusdruckArt::Aufruf { name: fassung, argumente };
            ausdruck.typ = typ;
            return typ;
        }
        let typ = self.typ_aus(&angabe);
        if !self.ordne_felder(typ, &mut argumente, pos) {
            return Typ::Fehler;
        }
        let typen: Vec<Typ> = argumente.iter_mut().map(|a| self.ausdruck(a)).collect();
        let name = self.typ_wort(typ);
        match typ {
            Typ::Klasse(nummer) => {
                ausdruck.art = AusdruckArt::Aufruf { name, argumente };
                self.neu(ausdruck, nummer, Some(typen))
            }
            Typ::Struktur(nummer) => {
                ausdruck.art = AusdruckArt::Aufruf { name, argumente };
                self.bau(ausdruck, nummer, Some(typen))
            }
            Typ::Verzeichnis(_) => {
                if !argumente.is_empty() {
                    let meldung = format!("A neichs {} is laa: In de Klammer ghört nix.", self.wort(Schluessel::Map));
                    self.melde(pos, meldung);
                }
                ausdruck.art = AusdruckArt::Erzeug { angabe, argumente: Vec::new() };
                ausdruck.typ = typ;
                typ
            }
            Typ::Fehler => Typ::Fehler,
            _ => {
                let meldung = format!("{} kaun ma so ned aulegn.", self.typ_name(typ).replacen("a ", "A ", 1));
                self.melde(pos, meldung);
                Typ::Fehler
            }
        }
    }

    fn wort(&self, schluessel: Schluessel) -> &str {
        self.wb.wort(schluessel)
    }

    /// Wie ein Typ heißt: "ZOI", "Punkt", "LISTN VON ZOI".
    fn typ_wort(&self, typ: Typ) -> String {
        match typ {
            Typ::Zoi => self.wort(Schluessel::Int).to_string(),
            Typ::Kommazoi => self.wort(Schluessel::Float).to_string(),
            Typ::Jona => self.wort(Schluessel::Boolean).to_string(),
            Typ::Byte => "BYTE".to_string(),
            Typ::Zoi32 => format!("{}32", self.wort(Schluessel::Int)),
            Typ::Kommazoi32 => format!("{}32", self.wort(Schluessel::Float)),
            Typ::Kettn => self.wort(Schluessel::Text).to_string(),
            Typ::Struktur(_) => self.typen.struktur(typ).map_or_else(String::new, |s| s.name.clone()),
            Typ::Klasse(_) => self.typen.klasse(typ).map_or_else(String::new, |k| k.name.clone()),
            Typ::Liste(_) => format!(
                "{} {} {}",
                self.wort(Schluessel::List),
                self.wort(Schluessel::From),
                self.typ_wort(self.typen.element(typ).unwrap_or(Typ::Fehler))
            ),
            Typ::LeereListe => format!("laare {}", self.wort(Schluessel::List)),
            Typ::Vielleicht { .. } => format!(
                "{} {}",
                self.wort(Schluessel::Maybe),
                self.typ_wort(self.typen.innen(typ).unwrap_or(Typ::Fehler))
            ),
            Typ::Ergebnis(_) => {
                let vorne = match self.typen.wert_von(typ) {
                    Some(Typ::Nix) | None => self.wort(Schluessel::Null).to_string(),
                    Some(wert) => self.typ_wort(wert),
                };
                format!("{vorne} {} {}", self.wort(Schluessel::Or), self.wort(Schluessel::Error))
            }
            Typ::Fehla => self.wort(Schluessel::Error).to_string(),
            Typ::NixWert => self.wort(Schluessel::Null).to_string(),
            Typ::Funktion(_) => {
                let Some(f) = self.typen.funktions_typ(typ) else { return self.wort(Schluessel::Function).to_string() };
                let parameter: Vec<String> = f.parameter.iter().map(|t| self.typ_wort(*t)).collect();
                let mut text = format!("{}({})", self.wort(Schluessel::Function), parameter.join(", "));
                if f.rueckgabe != Typ::Nix {
                    text.push_str(&format!(" {} {}", self.wort(Schluessel::Returns), self.typ_wort(f.rueckgabe)));
                }
                text
            }
            Typ::Verzeichnis(_) => {
                let (schluessel, wert) = self.typen.verzeichnis(typ).unwrap_or((Typ::Fehler, Typ::Fehler));
                format!(
                    "{} {} {} {} {}",
                    self.wort(Schluessel::Map),
                    self.wort(Schluessel::From),
                    self.typ_wort(schluessel),
                    self.wort(Schluessel::And),
                    self.typ_wort(wert)
                )
            }
            Typ::Nix | Typ::Fehler => "nix".to_string(),
        }
    }

    /// Wie ein Typ in einer Meldung heißt, mit Artikel: "a ZOI".
    fn typ_name(&self, typ: Typ) -> String {
        match typ {
            Typ::Nix | Typ::Fehler => "nix".to_string(),
            Typ::NixWert => self.wort(Schluessel::Null).to_string(),
            _ => format!("a {}", self.typ_wort(typ)),
        }
    }

    /// `BYTE`, `ZOI32`, `KOMMAZOI32`: die kleinen Zahlentypen. Sie sind keine Wörter der Sprache,
    /// sondern Namen; die mit 32 richten sich nach dem Wörterbuch (`INT32`, wenn `ZOI` dort `INT` heißt).
    fn kleiner_typ(&self, name: &str) -> Option<Typ> {
        if name == "BYTE" {
            Some(Typ::Byte)
        } else if name.strip_suffix("32") == Some(self.wort(Schluessel::Int)) {
            Some(Typ::Zoi32)
        } else if name.strip_suffix("32") == Some(self.wort(Schluessel::Float)) {
            Some(Typ::Kommazoi32)
        } else {
            None
        }
    }

    /// Macht aus einem Typ, wie er im Quelltext steht, den Typ selbst.
    fn typ_aus(&mut self, angabe: &TypAngabe) -> Typ {
        match angabe {
            TypAngabe::Einfach(typ) => *typ,
            TypAngabe::Name { name, pos } => {
                // In einer Vorlage: wofür der Name gerade steht.
                if let Some(typ) = self.typ_umgebung.get(name) {
                    return *typ;
                }
                if let Some(nummer) = self.struktur_nummern.get(name) {
                    return Typ::Struktur(*nummer);
                }
                if let Some(nummer) = self.klassen_nummern.get(name) {
                    return Typ::Klasse(*nummer);
                }
                if let Some(typ) = self.kleiner_typ(name) {
                    return typ;
                }
                let vorlage = self.klassen_vorlagen.contains_key(name) || self.struktur_vorlagen.contains_key(name);
                let meldung = match self.wb.festes_wort(name) {
                    Some(schluessel) => format!("Des haaßt {}, ned {}!", self.wort(schluessel), name),
                    None if vorlage => format!(
                        "'{name}' is a Vorlog, do ghört dazua, wovon: {name} {} ...",
                        self.wort(Schluessel::From)
                    ),
                    None => format!(
                        "An Typ '{name}' kenn i ned.{} Gibt's a {} oda a {} mit dem Nom?",
                        self.hinweis(name),
                        self.wort(Schluessel::Struct),
                        self.wort(Schluessel::Class)
                    ),
                };
                self.melde(*pos, meldung);
                Typ::Fehler
            }
            TypAngabe::Liste(innen) => match self.typ_aus(innen) {
                Typ::Fehler => Typ::Fehler,
                element => self.typen.liste_von(element),
            },
            TypAngabe::Vielleicht { innen, pos } => match self.typ_aus(innen) {
                Typ::Fehler => Typ::Fehler,
                Typ::Vielleicht { .. } => {
                    let meldung = format!("Zwamoi {} hintaranaund bringt nix.", self.wort(Schluessel::Maybe));
                    self.melde(*pos, meldung);
                    Typ::Fehler
                }
                wert => self.typen.vielleicht_von(wert),
            },
            TypAngabe::OderFehler { wert: None, .. } => self.typen.ergebnis_von(Typ::Nix),
            TypAngabe::OderFehler { wert: Some(innen), pos } => match self.typ_aus(innen) {
                Typ::Fehler => Typ::Fehler,
                Typ::Fehla => {
                    let meldung = format!(
                        "{f} {} {f}? Wos ka Wert hot, gibt {} {} {f} zruck.",
                        self.wort(Schluessel::Or),
                        self.wort(Schluessel::Null),
                        self.wort(Schluessel::Or),
                        f = self.wort(Schluessel::Error)
                    );
                    self.melde(*pos, meldung);
                    Typ::Fehler
                }
                wert => self.typen.ergebnis_von(wert),
            },
            TypAngabe::Funktion { parameter, rueckgabe, .. } => {
                let parameter: Vec<Typ> = parameter.iter().map(|a| self.typ_aus(a)).collect();
                let rueckgabe = rueckgabe.as_ref().map_or(Typ::Nix, |a| self.typ_aus(a));
                if parameter.contains(&Typ::Fehler) || rueckgabe == Typ::Fehler {
                    Typ::Fehler
                } else {
                    self.typen.funktion_von(parameter, rueckgabe)
                }
            }
            TypAngabe::Generisch { name, argumente, pos } => {
                let typen: Vec<Typ> = argumente.iter().map(|a| self.typ_aus(a)).collect();
                if typen.contains(&Typ::Fehler) {
                    Typ::Fehler
                } else if self.klassen_vorlagen.contains_key(name) {
                    self.klassen_fassung(name, typen, *pos)
                } else if self.struktur_vorlagen.contains_key(name) {
                    self.struktur_fassung(name, typen, *pos)
                } else {
                    let bekannt = self.struktur_nummern.contains_key(name) || self.klassen_nummern.contains_key(name);
                    let meldung = if bekannt {
                        format!(
                            "'{name}' is ka Vorlog, do ghört ka {} dahinta. (A Vorlog schaut so aus: {} {name} {} T)",
                            self.wort(Schluessel::From),
                            self.wort(Schluessel::Class),
                            self.wort(Schluessel::From)
                        )
                    } else {
                        format!("A Vorlog '{name}' kenn i ned.")
                    };
                    self.melde(*pos, meldung);
                    Typ::Fehler
                }
            }
            TypAngabe::Tupel { teile, pos } => {
                let typen: Vec<Typ> = teile.iter().map(|t| self.typ_aus(t)).collect();
                if typen.contains(&Typ::Nix) {
                    self.melde(*pos, "In an Tupel muass jeda Teil a Wert sei.");
                    Typ::Fehler
                } else {
                    self.tupel_typ(typen)
                }
            }
            TypAngabe::Verzeichnis { schluessel, wert, pos } => {
                let k = self.typ_aus(schluessel);
                let w = self.typ_aus(wert);
                if k == Typ::Fehler || w == Typ::Fehler {
                    Typ::Fehler
                } else if matches!(k, Typ::Verzeichnis(_) | Typ::Nix) || self.json_hindernis(k, &mut Vec::new()).is_some() {
                    // Ein Schlüssel muss ein Wert sein, der sich eindeutig hinschreiben lässt: keine Objekte,
                    // keine Funktionen, nichts, worin so etwas steckt.
                    let meldung = format!(
                        "Ois Schlissl in an {} geht a Wert, der fia si söwa steht: {}, {}, {}, {}, a {}, a Tupel, a {} ohne Daten oda a {} davon. {} geht ned.",
                        self.wort(Schluessel::Map),
                        self.wort(Schluessel::Int),
                        self.wort(Schluessel::Text),
                        self.wort(Schluessel::Float),
                        self.wort(Schluessel::Boolean),
                        self.wort(Schluessel::Struct),
                        self.wort(Schluessel::Enum),
                        self.wort(Schluessel::List),
                        self.typ_name(k).replacen("a ", "A ", 1)
                    );
                    self.melde(*pos, meldung);
                    Typ::Fehler
                } else if matches!(w, Typ::Vielleicht { .. }) {
                    let meldung = format!(
                        "Da Wert in an {m} kaun ned {} sei: Wos fehlt, steht afoch ned drin.",
                        self.wort(Schluessel::Maybe),
                        m = self.wort(Schluessel::Map)
                    );
                    self.melde(*pos, meldung);
                    Typ::Fehler
                } else {
                    self.typen.verzeichnis_von(k, w)
                }
            }
        }
    }

    /// Steht der Typ ganz fest? Bei `[]` ohne Angabe ist offen, wovon es eine
    /// Liste ist, bei `NIX` allein, was fehlen soll.
    fn fertig(&self, typ: Typ) -> bool {
        match typ {
            Typ::LeereListe | Typ::NixWert => false,
            Typ::Liste(_) => self.typen.element(typ).is_some_and(|e| self.fertig(e)),
            Typ::Vielleicht { .. } => self.typen.innen(typ).is_some_and(|t| self.fertig(t)),
            _ => true,
        }
    }

    /// Meldet eine Liste, von der nicht klar ist, was drin sein soll.
    fn fertig_verlangt(&mut self, ausdruck: &Ausdruck) -> bool {
        if self.fertig(ausdruck.typ) {
            return true;
        }
        if ausdruck.typ == Typ::NixWert {
            let meldung = format!(
                "Bei {nix} waaß i ned, wos do fehln soll. Sog's dazua, zum Beispü: {} x {} {} = {nix} {}",
                self.wort(Schluessel::Declare),
                self.wort(Schluessel::Maybe),
                self.wort(Schluessel::Int),
                self.wort(Schluessel::Oida),
                nix = self.wort(Schluessel::Null),
            );
            self.melde(ausdruck.pos, meldung);
            return false;
        }
        let meldung = format!(
            "Bei [] waaß i ned, wos fia a {liste} des sei soll. Sog's dazua, zum Beispü: {} x {liste} {} {} = [] {}",
            self.wort(Schluessel::Declare),
            self.wort(Schluessel::From),
            self.wort(Schluessel::Int),
            self.wort(Schluessel::Oida),
            liste = self.wort(Schluessel::List),
        );
        self.melde(ausdruck.pos, meldung);
        false
    }

    // -------------------------------------------------------- Strukturen

    /// Lernt alle Strukturen kennen: erst die Namen (damit die Reihenfolge
    /// egal ist), dann die Felder.
    fn strukturen(&mut self, definitionen: &[StrukturDef], klassen: &[KlassenDef]) {
        // Welche Definition zu welcher Nummer gehört (doppelte Namen fallen weg).
        let mut gueltig: Vec<&StrukturDef> = Vec::new();
        for s in definitionen {
            if self.struktur_nummern.contains_key(&s.name) || self.struktur_vorlagen.contains_key(&s.name) {
                let meldung = format!("De {} '{}' gibt's scho. Zwamoi geht ned.", self.wort(Schluessel::Struct), s.name);
                self.melde(s.pos, meldung);
                continue;
            }
            // Eine Vorlage bekommt selbst keine Nummer; erst ihre Fassungen.
            if !s.typ_parameter.is_empty() {
                self.struktur_vorlagen.insert(s.name.clone(), s.clone());
                continue;
            }
            self.struktur_nummern.insert(s.name.clone(), gueltig.len() as u32);
            let werte = s.werte.iter().map(|(wert, _)| wert.clone()).collect();
            self.typen.strukturen.push(StrukturInfo { name: s.name.clone(), werte, ..StrukturInfo::default() });
            gueltig.push(s);
        }
        // Auch die Namen der Klassen müssen bekannt sein, bevor Felder aufgelöst werden.
        self.klassen_namen(klassen);
        for (nummer, s) in gueltig.iter().enumerate() {
            let mut felder: Vec<(String, Typ)> = Vec::new();
            for feld in &s.felder {
                let typ = self.typ_aus(&feld.angabe);
                if felder.iter().any(|(name, _)| *name == feld.name) {
                    let meldung = format!("Des Föd '{}' gibt's in '{}' scho.", feld.name, s.name);
                    self.melde(feld.pos, meldung);
                    continue;
                }
                felder.push((feld.name.clone(), typ));
            }
            // Eine Aufzählung mit Daten: Hinter der Nummer des Werts kommen die Felder für die Daten.
            // Zwei Werte teilen sich ein Feld, wenn der Typ derselbe ist.
            if s.daten.iter().any(|dabei| !dabei.is_empty()) {
                let mut plaetze: Vec<Typ> = Vec::new();
                let mut daten = Vec::new();
                for dabei in &s.daten {
                    let mut belegt: Vec<usize> = Vec::new();
                    let mut eintraege = Vec::new();
                    for feld in dabei {
                        let typ = self.typ_aus(&feld.angabe);
                        let platz_typ = match typ {
                            Typ::Fehler | Typ::Zoi | Typ::Kommazoi | Typ::Jona | Typ::Vielleicht { .. } => typ,
                            Typ::Kettn
                            | Typ::Struktur(_)
                            | Typ::Liste(_)
                            | Typ::Klasse(_)
                            | Typ::Funktion(_)
                            | Typ::Verzeichnis(_) => self.typen.vielleicht_von(typ),
                            _ => {
                                let meldung = format!(
                                    "{} geht bei an Wert von ana {} ned ois Daten.",
                                    self.typ_name(typ).replacen("a ", "A ", 1),
                                    self.wort(Schluessel::Enum)
                                );
                                self.melde(feld.pos, meldung);
                                Typ::Fehler
                            }
                        };
                        let platz = match (0..plaetze.len()).find(|i| plaetze[*i] == platz_typ && !belegt.contains(i)) {
                            Some(platz) => platz,
                            None => {
                                plaetze.push(platz_typ);
                                plaetze.len() - 1
                            }
                        };
                        belegt.push(platz);
                        let typ = if platz_typ == Typ::Fehler { Typ::Fehler } else { typ };
                        eintraege.push((feld.name.clone(), typ, platz + 1));
                    }
                    daten.push(eintraege);
                }
                felder.extend(plaetze.iter().enumerate().map(|(i, typ)| (format!("#d{i}"), *typ)));
                self.typen.strukturen[nummer].daten = daten;
            }
            self.typen.strukturen[nummer].felder = felder;
        }
        // Eine Struktur, die sich selbst als Wert enthält, wäre unendlich groß.
        for (nummer, s) in gueltig.iter().enumerate() {
            for i in 0..self.typen.strukturen[nummer].felder.len() {
                let (name, typ) = self.typen.strukturen[nummer].felder[i].clone();
                // Bei einer Aufzählung mit Daten: der erste Wert, dessen Daten in diesem Feld liegen.
                let bei_daten = || {
                    let daten = &self.typen.strukturen[nummer].daten;
                    let (wert, stelle) = daten
                        .iter()
                        .enumerate()
                        .find_map(|(wert, d)| d.iter().position(|(_, _, feld)| *feld == i).map(|stelle| (wert, stelle)))?;
                    Some(s.daten[wert][stelle].pos)
                };
                let Some(feld_pos) = s.felder.iter().find(|f| f.name == name).map(|f| f.pos).or_else(bei_daten) else {
                    continue;
                };
                if self.enthaelt(typ, nummer as u32, 0) {
                    let meldung = format!(
                        "De {} '{}' kaun si ned söwa enthoitn, de warat unendlich groß. Nimm a {} dafia.",
                        self.wort(if s.werte.is_empty() { Schluessel::Struct } else { Schluessel::Enum }),
                        s.name,
                        self.wort(Schluessel::List)
                    );
                    self.melde(feld_pos, meldung);
                    // Den Kreis auftrennen, damit später nichts endlos läuft.
                    self.typen.strukturen[nummer].felder[i].1 = Typ::Fehler;
                }
            }
        }
    }

    /// Steckt in einem Wert vom Typ `typ` (direkt, nicht über eine Liste) die Struktur `gesucht`?
    fn enthaelt(&self, typ: Typ, gesucht: u32, tiefe: usize) -> bool {
        match typ {
            Typ::Struktur(n) if n == gesucht => true,
            // Die Tiefe begrenzt die Suche, falls anderswo ein Kreis steckt, der gerade gemeldet wird.
            Typ::Struktur(n) if tiefe < self.typen.strukturen.len() => {
                self.typen.strukturen[n as usize].felder.iter().any(|(_, t)| self.enthaelt(*t, gesucht, tiefe + 1))
            }
            // Auch VIELLEICHT Punkt und Punkt ODA FEHLA tragen den Punkt direkt in sich.
            Typ::Vielleicht { .. } => self.typen.innen(typ).is_some_and(|t| self.enthaelt(t, gesucht, tiefe)),
            Typ::Ergebnis(_) => self.typen.wert_von(typ).is_some_and(|t| self.enthaelt(t, gesucht, tiefe)),
            _ => false,
        }
    }

    // ----------------------------------------------------------- Klassen

    /// Trägt die Namen aller Klassen ein. Jede Klasse bekommt die Nummer, an
    /// der sie im Programm steht; eine doppelte bleibt leer und wird gemeldet.
    fn klassen_namen(&mut self, definitionen: &[KlassenDef]) {
        for (nummer, k) in definitionen.iter().enumerate() {
            let vorlage = !k.typ_parameter.is_empty();
            self.typen.klassen.push(KlassenInfo {
                name: k.name.clone(),
                vorlage,
                schnittstelle: k.schnittstelle,
                ..KlassenInfo::default()
            });
            if self.klassen_nummern.contains_key(&k.name) || self.klassen_vorlagen.contains_key(&k.name) {
                let meldung = format!("De {} '{}' gibt's scho. Zwamoi geht ned.", self.wort(Schluessel::Class), k.name);
                self.melde(k.pos, meldung);
            } else if self.struktur_nummern.contains_key(&k.name) || self.struktur_vorlagen.contains_key(&k.name) {
                let meldung = format!(
                    "'{}' gibt's scho ois {}, des kaun ned a no a {} sei.",
                    k.name,
                    self.wort(Schluessel::Struct),
                    self.wort(Schluessel::Class)
                );
                self.melde(k.pos, meldung);
            } else if vorlage {
                // Eine Vorlage erbt nicht und vererbt nicht: Jede Fassung steht für sich.
                if let Some((_, pos)) = &k.eltern {
                    let meldung = format!(
                        "A Vorlog ({} ... {} ...) kaun ned erbn.",
                        self.wort(Schluessel::Class),
                        self.wort(Schluessel::From)
                    );
                    self.melde(*pos, meldung);
                }
                self.klassen_vorlagen.insert(k.name.clone(), k.clone());
            } else {
                self.klassen_nummern.insert(k.name.clone(), nummer as u32);
            }
        }
    }

    /// Die oberste Klasse der Familie.
    fn wurzel(&self, klasse: u32) -> u32 {
        let mut aktuell = klasse;
        for _ in 0..self.typen.klassen.len() {
            match self.typen.klassen[aktuell as usize].eltern {
                Some(eltern) => aktuell = eltern,
                None => break,
            }
        }
        aktuell
    }

    /// Löst auf, wer von wem erbt, und baut für jede Klasse die Liste ihrer
    /// Felder und Methoden (die geerbten zuerst).
    fn klassen(&mut self, definitionen: &mut [KlassenDef]) {
        let gueltig: Vec<usize> = (0..definitionen.len())
            .filter(|n| self.klassen_nummern.get(&definitionen[*n].name) == Some(&(*n as u32)))
            .collect();

        // Wer erbt von wem?
        for &n in &gueltig {
            let k = &definitionen[n];
            let Some((eltern_name, pos)) = &k.eltern else { continue };
            match self.klassen_nummern.get(eltern_name).copied() {
                Some(eltern) if eltern as usize == n => {
                    let meldung =
                        format!("De {} '{}' kaun ned von si söwa erbn.", self.wort(Schluessel::Class), k.name);
                    self.melde(*pos, meldung);
                }
                Some(eltern) if self.typen.klassen[eltern as usize].schnittstelle => {
                    let meldung = format!(
                        "Von ana {} erbt ma ned, de kaun ma: {} {} {} {eltern_name}.",
                        self.wort(Schluessel::Interface),
                        self.wort(Schluessel::Class),
                        k.name,
                        self.wort(Schluessel::Implements)
                    );
                    self.melde(*pos, meldung);
                }
                Some(eltern) => self.typen.klassen[n].eltern = Some(eltern),
                None => {
                    let meldung = if self.klassen_vorlagen.contains_key(eltern_name) {
                        format!("Von ana Vorlog wia '{eltern_name}' kaun ma ned erbn.")
                    } else if self.struktur_nummern.contains_key(eltern_name) {
                        format!(
                            "'{eltern_name}' is a {}, erbn kaun ma nur von ana {}.",
                            self.wort(Schluessel::Struct),
                            self.wort(Schluessel::Class)
                        )
                    } else {
                        format!("De {} '{eltern_name}' kenn i ned.", self.wort(Schluessel::Class))
                    };
                    self.melde(*pos, meldung);
                }
            }
        }
        // Im Kreis erben geht nicht: A von B und B von A.
        for &n in &gueltig {
            let mut aktuell = self.typen.klassen[n].eltern;
            for _ in 0..definitionen.len() {
                match aktuell {
                    Some(e) if e as usize == n => {
                        let meldung = format!(
                            "De {} '{}' erbt im Kreis von si söwa.",
                            self.wort(Schluessel::Class),
                            definitionen[n].name
                        );
                        self.melde(definitionen[n].pos, meldung);
                        self.typen.klassen[n].eltern = None;
                        break;
                    }
                    Some(e) => aktuell = self.typen.klassen[e as usize].eltern,
                    None => break,
                }
            }
        }

        // Eltern vor den Kindern drannehmen, damit die geerbten Felder und Methoden schon feststehen.
        let tiefe = |typen: &Typen, n: usize| {
            let mut stufen = 0;
            let mut aktuell = typen.klassen[n].eltern;
            while let Some(e) = aktuell {
                stufen += 1;
                aktuell = typen.klassen[e as usize].eltern;
            }
            stufen
        };
        let mut reihenfolge = gueltig.clone();
        reihenfolge.sort_by_key(|n| tiefe(&self.typen, *n));

        // Methoden, die eine geerbte ersetzen: (Klasse, Name)
        let mut ueberschrieben: Vec<(u32, String)> = Vec::new();
        for n in reihenfolge {
            let klassen_name = definitionen[n].name.clone();
            let (mut felder, mut methoden) = match self.typen.klassen[n].eltern {
                Some(e) => {
                    let eltern = &self.typen.klassen[e as usize];
                    (eltern.felder.clone(), eltern.methoden.clone())
                }
                None => (Vec::new(), Vec::new()),
            };
            for (stelle, feld) in definitionen[n].felder.iter().enumerate() {
                let typ = self.typ_aus(&feld.angabe);
                if felder.iter().any(|f| f.name == feld.name) {
                    let meldung = format!("Des Föd '{}' gibt's in '{klassen_name}' scho.", feld.name);
                    self.melde(feld.pos, meldung);
                    continue;
                }
                if feld.schwach && typ != Typ::Fehler && !matches!(self.typen.innen(typ), Some(Typ::Klasse(_))) {
                    let meldung = format!(
                        "{} geht nur bei an Föd, des auf a Objekt von ana {} zeigt, des do is {}.",
                        self.wort(Schluessel::Weak),
                        self.wort(Schluessel::Class),
                        self.typ_name(self.typen.innen(typ).unwrap_or(typ))
                    );
                    self.melde(feld.pos, meldung);
                }
                felder.push(KlassenFeldInfo {
                    name: feld.name.clone(),
                    typ,
                    klasse: n as u32,
                    stelle,
                    hat_standard: feld.standard.is_some(),
                    gheim: feld.gheim,
                    schwach: feld.schwach,
                });
            }
            // Was von den Eltern kommt (Name hier, Typen der Werte, Klasse), und was diese Klasse selbst
            // schon hat (Name im Programm, Typen der Werte).
            let geerbt: Vec<(String, Vec<Typ>, u32)> = methoden.iter().map(|m| (m.name.clone(), m.parameter.clone(), m.klasse)).collect();
            let mut eigene: Vec<(String, Vec<Typ>)> = Vec::new();
            for m in &mut definitionen[n].methoden {
                for parameter in &mut m.parameter {
                    parameter.typ = self.typ_aus(&parameter.angabe);
                }
                m.rueckgabe = m.rueckgabe_angabe.as_ref().map_or(Typ::Nix, |angabe| self.typ_aus(angabe));
                // Mehrere Methoden mit demselben Namen sind Fassungen voneinander, wenn sie in
                // derselben Klasse stehen und andere Werte nehmen. Die erste heißt, wie sie dasteht,
                // jede weitere bekommt hier eine Nummer dazu (`name#02`). Eine Klasse, die erbt,
                // kann jede Fassung ersetzen (gleiche Werte), aber keine neue dazustellen: So bleibt
                // ein Tippfehler bei den Werten ein Fehler und wird nicht still zu einer neuen Fassung.
                let typen: Vec<Typ> = m.parameter.iter().map(|p| p.typ).collect();
                let sichtbar = m.name.clone();
                if eigene.iter().any(|(name, parameter)| *name == sichtbar && *parameter == typen) {
                    let meldung = format!("De Methode '{sichtbar}' gibt's in '{klassen_name}' scho. Zwamoi geht ned.");
                    self.melde(m.pos, meldung);
                    continue;
                }
                let von_den_eltern: Vec<&(String, Vec<Typ>, u32)> =
                    geerbt.iter().filter(|(name, _, _)| methoden_sichtbar(name) == sichtbar).collect();
                let schon_da = eigene.iter().filter(|(name, _)| *name == sichtbar).count();
                eigene.push((sichtbar.clone(), typen.clone()));
                match von_den_eltern.iter().find(|(_, parameter, _)| *parameter == typen) {
                    // Ersetzt eine geerbte Fassung: Sie heißt hier wie dort.
                    Some((intern, _, _)) => m.name = intern.clone(),
                    // Die Eltern haben die Methode, aber nicht mit diesen Werten: Dazustellen geht nicht.
                    None if !von_den_eltern.is_empty() => {
                        let meldung = format!(
                            "De Methode '{sichtbar}' in '{klassen_name}' passt ned zu der in '{}': \
                             Sie muass de gleichn Werte nehma und des Gleiche zruckgebn.",
                            self.typen.klassen[von_den_eltern[0].2 as usize].name
                        );
                        self.fehler.push(Fehler::neu(m.pos, meldung));
                        continue;
                    }
                    // Eine weitere Fassung in der Klasse, die die Methode als erste hat.
                    None if schon_da > 0 => m.name = format!("{sichtbar}#0{}", schon_da + 1),
                    None => {}
                }
                if felder.iter().any(|f| f.name == sichtbar) {
                    let meldung = format!(
                        "'{}' is in '{klassen_name}' scho a Föd, des kaun ned a no a Methode sei.",
                        m.name
                    );
                    self.melde(m.pos, meldung);
                    continue;
                }
                self.methoden_vorgaben.insert(
                    (n as u32, m.name.clone()),
                    (m.parameter.iter().map(|p| p.name.clone()).collect(), m.parameter.iter().map(|p| p.vorgabe.clone()).collect()),
                );
                let info = MethodenInfo {
                    name: m.name.clone(),
                    parameter: m.parameter.iter().map(|p| p.typ).collect(),
                    rueckgabe: m.rueckgabe,
                    klasse: n as u32,
                    platz: None,
                    gheim: m.gheim,
                };
                match methoden.iter_mut().find(|alt| alt.name == m.name) {
                    Some(alt) => {
                        // Überschreiben: Die neue Fassung muss genauso aufzurufen sein wie die alte.
                        if alt.parameter != info.parameter || alt.rueckgabe != info.rueckgabe {
                            let meldung = format!(
                                "De Methode '{}' in '{klassen_name}' passt ned zu der in '{}': \
                                 Sie muass de gleichn Werte nehma und des Gleiche zruckgebn.",
                                sichtbar, self.typen.klassen[alt.klasse as usize].name
                            );
                            self.fehler.push(Fehler::neu(m.pos, meldung));
                        }
                        ueberschrieben.push((n as u32, m.name.clone()));
                        *alt = info;
                    }
                    None => methoden.push(info),
                }
            }
            self.typen.klassen[n].felder = felder;
            self.typen.klassen[n].methoden = methoden;
        }

        // Sprungtabellen: Eine Methode, die irgendwo in der Familie überschrieben
        // wird, bekommt einen Platz; alle anderen werden direkt aufgerufen.
        let mut plaetze: HashMap<(u32, String), usize> = HashMap::new();
        let mut anzahl: HashMap<u32, usize> = HashMap::new();
        for (klasse, name) in ueberschrieben {
            let wurzel = self.wurzel(klasse);
            plaetze.entry((wurzel, name)).or_insert_with(|| {
                let naechster = anzahl.entry(wurzel).or_default();
                *naechster += 1;
                *naechster - 1
            });
        }
        for &n in &gueltig {
            let wurzel = self.wurzel(n as u32);
            for m in &mut self.typen.klassen[n].methoden {
                m.platz = plaetze.get(&(wurzel, m.name.clone())).copied();
            }
            self.typen.klassen[n].plaetze = anzahl.get(&wurzel).copied().unwrap_or(0);
        }

        // KAUN: Hat die Klasse wirklich jede Methode, die die Schnittstelle verlangt?
        for &n in &gueltig {
            let (klassen_name, kann) = (definitionen[n].name.clone(), definitionen[n].kann.clone());
            self.kann_pruefen(n, &klassen_name, &kann);
        }
    }

    /// KAUN: Hat die Klasse mit der Nummer `n` wirklich jede Methode, die die Schnittstellen verlangen?
    /// Für jede, die sie kann, wird das bei ihr eingetragen.
    fn kann_pruefen(&mut self, n: usize, klassen_name: &str, kann: &[(String, Position)]) {
        for (name, pos) in kann.iter().cloned() {
            let Some(s) = self.klassen_nummern.get(&name).copied().filter(|s| self.typen.klassen[*s as usize].schnittstelle)
            else {
                let meldung = if self.klassen_nummern.contains_key(&name) || self.struktur_nummern.contains_key(&name) {
                    format!("'{name}' is ka {}, des kaun ma ned kenna.", self.wort(Schluessel::Interface))
                } else {
                    format!("De {} '{name}' kenn i ned.{}", self.wort(Schluessel::Interface), self.hinweis(&name))
                };
                self.melde(pos, meldung);
                continue;
            };
            let verlangt = self.typen.klassen[s as usize].methoden.clone();
            let mut passt = true;
            for m in &verlangt {
                let gefunden = self.typen.klassen[n].methoden.iter().find(|eigene| eigene.name == m.name).cloned();
                let fassungen = self.typen.klassen[n].methoden.iter().filter(|eigene| methoden_sichtbar(&eigene.name) == m.name).count();
                let meldung = match gefunden {
                    Some(_) if fassungen > 1 => format!(
                        "'{klassen_name}' kaun '{name}' no ned: Von da Methode '{}' gibt's in '{klassen_name}' mehrere Fassungen, \
                         und wos a {} valaungt, derf nur ane hom.",
                        m.name,
                        self.wort(Schluessel::Interface)
                    ),
                    None => format!(
                        "'{klassen_name}' kaun '{name}' no ned: De Methode '{}' fehlt.",
                        m.name
                    ),
                    Some(eigene) if eigene.parameter != m.parameter || eigene.rueckgabe != m.rueckgabe => format!(
                        "'{klassen_name}' kaun '{name}' no ned: De Methode '{}' muass de gleichn Werte nehma \
                         und des Gleiche zruckgebn wia in da {}.",
                        m.name,
                        self.wort(Schluessel::Interface)
                    ),
                    Some(eigene) if eigene.gheim => format!(
                        "'{klassen_name}' kaun '{name}' no ned: De Methode '{}' is {}, de siecht kana.",
                        m.name,
                        self.wort(Schluessel::Private)
                    ),
                    Some(_) => continue,
                };
                self.melde(pos, meldung);
                passt = false;
            }
            if passt && !self.typen.klassen[n].kann.contains(&s) {
                self.typen.klassen[n].kann.push(s);
            }
        }
    }

    /// Prüft, was in einer Klasse steht: die Werte, mit denen Felder beginnen, und die Methoden.
    fn klassen_inhalt(&mut self, nummer: u32, k: &mut KlassenDef) {
        // In einer Schnittstelle stehen nur Köpfe: Da gibt es nur die Vorgaben zu prüfen.
        if k.schnittstelle {
            for m in &k.methoden {
                self.vorgaben_pruefen(m);
            }
            return;
        }
        for feld in &mut k.felder {
            let Some(standard) = &mut feld.standard else { continue };
            // Der Wert wird beim Anlegen des Objekts ausgerechnet: Da gibt es noch kein SÖWA.
            self.bereiche = vec![HashMap::new()];
            self.funktion = None;
            self.selbst = None;
            self.schleifen = 0;
            let typ = self.ausdruck(standard);
            let ziel = self.typen.klassen[nummer as usize]
                .felder
                .iter()
                .find(|f| f.klasse == nummer && f.name == feld.name)
                .map(|f| f.typ);
            let Some(ziel) = ziel else { continue };
            if typ == Typ::Nix {
                self.melde(standard.pos, "Des gibt nix zruck, des kaunst in ka Föd einetuan.");
            } else if !self.anpassen(standard, ziel) {
                let meldung = format!(
                    "Des Föd '{}' is {}, da Wert dahinta is oba {}.",
                    feld.name,
                    self.typ_name(ziel),
                    self.typ_name(typ)
                );
                self.melde(standard.pos, meldung);
            } else {
                self.fertig_verlangt(standard);
            }
        }
        self.methoden_klasse = Some(nummer);
        for m in &mut k.methoden {
            self.funktion(m);
        }
        self.methoden_klasse = None;
    }

    /// `Gegner("Hansi", 5)`: ein neues Objekt. Angegeben werden die Felder,
    /// die keinen eigenen Wert haben, der Reihe nach (die geerbten zuerst).
    fn neu(&mut self, ausdruck: &mut Ausdruck, nummer: u32, geprueft: Option<Vec<Typ>>) -> Typ {
        let AusdruckArt::Aufruf { name, argumente } = &mut ausdruck.art else { unreachable!() };
        let name = name.clone();
        if self.typen.klassen[nummer as usize].schnittstelle {
            let meldung = format!(
                "'{name}' is a {}, de kaun ma ned baun. Bau a {}, de '{name}' kaun.",
                self.wort(Schluessel::Interface),
                self.wort(Schluessel::Class)
            );
            self.melde(ausdruck.pos, meldung);
            return Typ::Fehler;
        }
        let mut argumente = std::mem::take(argumente);
        if geprueft.is_none() && !self.ordne_felder(Typ::Klasse(nummer), &mut argumente, ausdruck.pos) {
            ausdruck.typ = Typ::Fehler;
            return Typ::Fehler;
        }
        // Sind die Werte schon geprüft (bei Vorlagen), kein zweites Mal.
        let typen: Vec<Typ> = match geprueft {
            Some(typen) => typen,
            None => argumente.iter_mut().map(|a| self.ausdruck(a)).collect(),
        };
        let felder: Vec<KlassenFeldInfo> =
            self.typen.klassen[nummer as usize].felder.iter().filter(|f| !f.hat_standard).cloned().collect();
        if felder.len() != argumente.len() {
            let namen: Vec<&str> = felder.iter().map(|f| f.name.as_str()).collect();
            let braucht = match felder.len() {
                0 => "kane Werte".to_string(),
                1 => format!("an Wert ({})", namen[0]),
                n => format!("{n} Werte ({})", namen.join(", ")),
            };
            let meldung = format!("'{name}' braucht {braucht}, du gibst eam {}.", anzahl(argumente.len()));
            self.melde(ausdruck.pos, meldung);
        } else {
            for (i, (argument, feld)) in argumente.iter_mut().zip(&felder).enumerate() {
                if !self.anpassen(argument, feld.typ) {
                    let meldung = format!(
                        "'{name}' wü fia des Föd '{}' {}, du gibst eam {}.",
                        feld.name,
                        self.typ_name(feld.typ),
                        self.typ_name(typen[i])
                    );
                    self.melde(argument.pos, meldung);
                }
            }
        }
        ausdruck.art = AusdruckArt::Neu { klasse: nummer, argumente };
        ausdruck.typ = Typ::Klasse(nummer);
        ausdruck.typ
    }

    /// Prüft den Aufruf `objekt.name(argumente)`. Gibt die Stelle der
    /// Methode in der Klasse und ihren Rückgabetyp zurück.
    fn methode(
        &mut self,
        objekt_typ: Typ,
        name: &str,
        argumente: &mut [Ausdruck],
        typen: &[Typ],
        pos: Position,
    ) -> Option<(usize, Typ)> {
        if objekt_typ == Typ::Fehler {
            return None;
        }
        let Some(klasse) = self.typen.klasse(objekt_typ).cloned() else {
            let meldung = format!("{} hot kane Methodn.", self.typ_name(objekt_typ).replacen("a ", "A ", 1));
            self.melde(pos, meldung);
            return None;
        };
        let Some(stelle) = klasse.methoden.iter().position(|m| m.name == name) else {
            let meldung = if klasse.felder.iter().any(|f| f.name == name) {
                format!("'{name}' is in '{}' a Föd, ka Methode. Loss de Klammern weg.", klasse.name)
            } else if klasse.methoden.is_empty() {
                format!("A Methode '{name}' gibt's in '{}' ned, de hot gor kane.", klasse.name)
            } else {
                // (Was aus BEIM BAUN entsteht, kann man nicht aufrufen und sieht man hier nicht.)
                let namen: Vec<&str> = klasse.methoden.iter().map(|m| m.name.as_str()).filter(|n| !n.starts_with('#')).collect();
                format!("A Methode '{name}' gibt's in '{}' ned. Es gibt: {}.", klasse.name, namen.join(", "))
            };
            self.melde(pos, meldung);
            return None;
        };
        let methode = &klasse.methoden[stelle];
        if methode.gheim && !self.darf_geheimes(methode.klasse) {
            let meldung = format!(
                "De Methode '{name}' is {}: De kennan nur de Methodn von '{}' söwa aufruafn.",
                self.wort(Schluessel::Private),
                self.typen.klassen[methode.klasse as usize].name
            );
            self.melde(pos, meldung);
        }
        if typen.contains(&Typ::Fehler) {
            return Some((stelle, methode.rueckgabe));
        }
        if methode.parameter.len() != argumente.len() {
            let meldung = format!(
                "'{name}' wü {} hom, du gibst eam {}.",
                anzahl(methode.parameter.len()),
                anzahl(argumente.len())
            );
            self.melde(pos, meldung);
            return Some((stelle, methode.rueckgabe));
        }
        for (i, (argument, ziel)) in argumente.iter_mut().zip(&methode.parameter).enumerate() {
            if !self.anpassen(argument, *ziel) {
                let meldung = format!(
                    "'{name}' wü ois {}. Wert {}, du gibst eam {}.",
                    i + 1,
                    self.typ_name(*ziel),
                    self.typ_name(typen[i])
                );
                self.melde(argument.pos, meldung);
            }
        }
        Some((stelle, methode.rueckgabe))
    }

    /// Prüft `DE OIDN.name(argumente)`. Gibt die Klasse zurück, in der die
    /// aufgerufene Fassung steht, und ihren Rückgabetyp.
    fn eltern_aufruf(&mut self, name: &str, argumente: &mut [Ausdruck], geprueft: bool, pos: Position) -> Option<(u32, Typ)> {
        let typen: Vec<Typ> = argumente
            .iter_mut()
            .map(|a| if geprueft && !matches!(a.art, AusdruckArt::Vorgabe { .. }) { a.typ } else { self.ausdruck(a) })
            .collect();
        let Some((klasse, _)) = self.selbst else {
            let meldung = format!("{} gibt's nur in ana Methode.", self.wort(Schluessel::Super));
            self.melde(pos, meldung);
            return None;
        };
        if !self.lambdas.is_empty() {
            let meldung = format!(
                "{} geht ned in ana {} ohne Nom. Ruaf de Methode vorher auf und nimm des Ergebnis mit.",
                self.wort(Schluessel::Super),
                self.wort(Schluessel::Function)
            );
            self.melde(pos, meldung);
            return None;
        }
        let Some(eltern) = self.typen.klassen[klasse as usize].eltern else {
            let meldung = format!(
                "'{}' erbt von kana {}, do gibt's kane {}.",
                self.typen.klassen[klasse as usize].name,
                self.wort(Schluessel::Class),
                self.wort(Schluessel::Super)
            );
            self.melde(pos, meldung);
            return None;
        };
        let (stelle, rueckgabe) = self.methode(Typ::Klasse(eltern), name, argumente, &typen, pos)?;
        Some((self.typen.klassen[eltern as usize].methoden[stelle].klasse, rueckgabe))
    }

    // --------------------------------------------------------- Variablen

    fn neue_variable(&mut self, name: &str, typ: Typ, pos: Position) -> usize {
        let id = self.naechste_id;
        self.naechste_id += 1;
        let bereich = self.bereiche.last_mut().expect("es gibt immer einen Bereich");
        if let Some(alt) = bereich.get(name) {
            let zeile = alt.pos.zeile;
            self.melde(pos, format!("'{name}' gibt's do scho (Zeile {zeile}). Zwamoi ausogn geht ned."));
        } else {
            bereich.insert(name.to_string(), Variable { id, typ, pos });
        }
        id
    }

    fn finde_variable(&self, name: &str) -> Option<&Variable> {
        self.bereiche.iter().rev().find_map(|b| b.get(name))
    }

    /// Sucht eine Variable von der Stelle aus, an der `ebene` Funktionen ohne
    /// Namen offen sind. Liegt sie außerhalb der innersten, wird sie
    /// mitgenommen: Die Funktion bekommt eine eigene Kopie mit eigener Nummer.
    fn hol_variable(&mut self, name: &str, ebene: usize) -> Option<(usize, Typ)> {
        let oben = if ebene < self.lambdas.len() { self.lambdas[ebene].grenze } else { self.bereiche.len() };
        let unten = if ebene > 0 { self.lambdas[ebene - 1].grenze } else { 0 };
        if let Some(v) = self.bereiche[unten..oben].iter().rev().find_map(|b| b.get(name)) {
            return Some((v.id, v.typ));
        }
        if ebene == 0 {
            return None;
        }
        if let Some(f) = self.lambdas[ebene - 1].fang.iter().find(|f| f.name == name) {
            return Some((f.id, f.typ));
        }
        let (aussen, typ) = self.hol_variable(name, ebene - 1)?;
        let id = self.naechste_id;
        self.naechste_id += 1;
        let pos = self.lambdas[ebene - 1].pos;
        let wert = Ausdruck { art: AusdruckArt::Variable { name: name.to_string(), id: aussen }, pos, typ };
        self.lambdas[ebene - 1].fang.push(Fang { name: name.to_string(), wert, id, typ });
        if self.zellen.contains(&aussen) {
            self.zellen.insert(id);
        }
        Some((id, typ))
    }

    /// Wie [`Self::hol_variable`], für SÖWA.
    fn hol_selbst(&mut self, ebene: usize) -> Option<(u32, usize)> {
        let (klasse, basis) = self.selbst?;
        if ebene == 0 {
            return Some((klasse, basis));
        }
        if let Some(id) = self.lambdas[ebene - 1].selbst {
            return Some((klasse, id));
        }
        let (_, aussen) = self.hol_selbst(ebene - 1)?;
        let id = self.naechste_id;
        self.naechste_id += 1;
        let pos = self.lambdas[ebene - 1].pos;
        let typ = Typ::Klasse(klasse);
        let wert = Ausdruck { art: AusdruckArt::Selbst { id: aussen }, pos, typ };
        let name = self.wort(Schluessel::This).to_string();
        self.lambdas[ebene - 1].fang.push(Fang { name, wert, id, typ });
        self.lambdas[ebene - 1].selbst = Some(id);
        Some((klasse, id))
    }

    /// Würde die Zuweisung an `ziel` einen Wert ändern, den die Funktion ohne
    /// Namen von außen mitgenommen hat? Das ist nur eine Kopie; die Änderung ginge verloren.
    fn aendert_fang(&self, ziel: &Ausdruck) -> Option<String> {
        let kontext = self.lambdas.last()?;
        match &ziel.art {
            AusdruckArt::Variable { name, id } => kontext.fang.iter().any(|f| f.id == *id).then(|| name.clone()),
            AusdruckArt::Feld { objekt, .. } if matches!(objekt.typ, Typ::Struktur(_)) => self.aendert_fang(objekt),
            AusdruckArt::Sicher { innen } => self.aendert_fang(innen),
            _ => None,
        }
    }

    /// Prüft eine Funktion ohne Namen. Gibt ihren Typ zurück und was sie von außen mitnimmt.
    fn lambda(&mut self, f: &mut Funktion, kurz: bool, pos: Position) -> (Typ, Vec<Fang>) {
        for parameter in &mut f.parameter {
            parameter.typ = self.typ_aus(&parameter.angabe);
        }
        f.rueckgabe = f.rueckgabe_angabe.as_ref().map_or(Typ::Nix, |angabe| self.typ_aus(angabe));
        let name = "ohne Nom".to_string();

        // Was für die Funktion rundherum gilt, hat drinnen nichts verloren.
        let alt_funktion = self.funktion.take();
        let alt_schleifen = std::mem::replace(&mut self.schleifen, 0);
        let alt_sicher = std::mem::take(&mut self.sicher);
        self.lambdas.push(LambdaKontext { grenze: self.bereiche.len(), fang: Vec::new(), selbst: None, pos });
        self.bereiche.push(HashMap::new());
        for parameter in &mut f.parameter {
            parameter.id = self.neue_variable(&parameter.name, parameter.typ, parameter.pos);
        }
        if kurz {
            // FUNKTIAUN(x ZOI) => x * 2: Was der Ausdruck ergibt, gibt die Funktion zurück.
            let AnweisungArt::GibZruck { wert } = &mut f.rumpf[0].art else { unreachable!("so baut es der Parser") };
            let mut ausdruck = wert.take().expect("so baut es der Parser");
            self.funktion = Some((name, Typ::Fehler));
            let mut typ = self.ausdruck(&mut ausdruck);
            if typ == Typ::Nix {
                f.rumpf[0].art = AnweisungArt::Ausdruck(ausdruck);
            } else {
                if typ != Typ::Fehler && !self.fertig_verlangt(&ausdruck) {
                    typ = Typ::Fehler;
                }
                f.rumpf[0].art = AnweisungArt::GibZruck { wert: Some(ausdruck) };
            }
            f.rueckgabe = typ;
        } else {
            self.funktion = Some((name, f.rueckgabe));
            for a in &mut f.rumpf {
                self.anweisung(a);
            }
            let ohne_wert = f.rueckgabe == Typ::Nix || self.typen.wert_von(f.rueckgabe) == Some(Typ::Nix);
            if !ohne_wert && f.rueckgabe != Typ::Fehler && !gibt_sicher_zruck(&f.rumpf) {
                let meldung = format!(
                    "De {} muass {} zruckgebn, oba ned jeda Weg hört mit {} auf.",
                    self.wort(Schluessel::Function),
                    self.typ_name(f.rueckgabe),
                    self.wort(Schluessel::Return)
                );
                self.melde(pos, meldung);
            }
        }
        self.bereiche.pop();
        let kontext = self.lambdas.pop().expect("gerade angelegt");
        self.funktion = alt_funktion;
        self.schleifen = alt_schleifen;
        self.sicher = alt_sicher;

        let parameter: Vec<Typ> = f.parameter.iter().map(|p| p.typ).collect();
        let typ = if parameter.contains(&Typ::Fehler) || f.rueckgabe == Typ::Fehler {
            Typ::Fehler
        } else {
            self.typen.funktion_von(parameter, f.rueckgabe)
        };
        (typ, kontext.fang)
    }

    /// Prüft den Aufruf einer Funktion, die ein Wert ist.
    fn wert_aufruf(
        &mut self,
        funktion: &Ausdruck,
        f_typ: Typ,
        argumente: &mut [Ausdruck],
        typen: &[Typ],
        pos: Position,
    ) -> Typ {
        if f_typ == Typ::Fehler {
            return Typ::Fehler;
        }
        let Some(f) = self.typen.funktions_typ(f_typ).cloned() else {
            let meldung = self.nix_hinweis(funktion, f_typ).unwrap_or_else(|| {
                format!(
                    "{} kaun ma ned aufruafn, des is ka {}.",
                    self.typ_name(f_typ).replacen("a ", "A ", 1),
                    self.wort(Schluessel::Function)
                )
            });
            self.melde(funktion.pos, meldung);
            return Typ::Fehler;
        };
        let wer = match ziel_text(funktion).as_str() {
            "des" => format!("De {}", self.wort(Schluessel::Function)),
            name => format!("'{name}'"),
        };
        if typen.contains(&Typ::Fehler) {
            return f.rueckgabe;
        }
        if f.parameter.len() != argumente.len() {
            let meldung =
                format!("{wer} wü {} hom, du gibst eam {}.", anzahl(f.parameter.len()), anzahl(argumente.len()));
            self.melde(pos, meldung);
            return f.rueckgabe;
        }
        for (i, (argument, ziel)) in argumente.iter_mut().zip(&f.parameter).enumerate() {
            if !self.anpassen(argument, *ziel) {
                let meldung = format!(
                    "{wer} wü ois {}. Wert {}, du gibst eam {}.",
                    i + 1,
                    self.typ_name(*ziel),
                    self.typ_name(typen[i])
                );
                self.melde(argument.pos, meldung);
            }
        }
        f.rueckgabe
    }

    /// Der feste Wert mit diesem Namen (`FIX name = ...`), fertig geprüft.
    /// Wer ihn braucht, setzt eine Kopie davon an die Stelle des Namens.
    fn konstante(&mut self, name: &str) -> Option<Ausdruck> {
        if let Some(stelle) = self.konstanten_in_arbeit.iter().position(|(n, _)| n == name) {
            // Er wird gerade geprüft und braucht sich dabei selbst (vielleicht über andere).
            let (_, pos) = self.konstanten_in_arbeit[stelle];
            let meldung = format!(
                "Da feste Wert '{name}' braucht si söwa zum Ausrechnen. Des geht si nie aus."
            );
            if !self.fehler.iter().any(|f| f.pos == pos && f.meldung == meldung) {
                self.melde(pos, meldung);
            }
            return Some(Ausdruck { art: AusdruckArt::Nix, pos, typ: Typ::Fehler });
        }
        if let Some(wert) = self.konstanten.get(name) {
            return Some(wert.clone());
        }
        let mut k = self.konstanten_offen.remove(name)?;
        let pos = k.pos;
        self.konstanten_in_arbeit.push((name.to_string(), pos));
        // Ein fester Wert sieht nichts von dort, wo er gebraucht wird: keine Variablen, kein SÖWA.
        let bereiche = std::mem::replace(&mut self.bereiche, vec![HashMap::new()]);
        let lambdas = std::mem::take(&mut self.lambdas);
        let sicher = std::mem::take(&mut self.sicher);
        let typ_umgebung = std::mem::take(&mut self.typ_umgebung);
        let (funktion, selbst, methoden_klasse) = (self.funktion.take(), self.selbst.take(), self.methoden_klasse.take());
        let (fassung, probier_erlaubt) = (self.fassung.take(), std::mem::take(&mut self.probier_erlaubt));
        let vorher = self.fehler.len();

        let mut typ = self.ausdruck(&mut k.wert);
        if let Some(angabe) = &k.angabe {
            let ziel = self.typ_aus(angabe);
            if typ != Typ::Fehler && ziel != Typ::Fehler && !self.anpassen(&mut k.wert, ziel) {
                let meldung = format!(
                    "'{name}' soi {} sei, do steht oba {}.",
                    self.typ_name(ziel),
                    self.typ_name(typ)
                );
                self.melde(k.wert.pos, meldung);
            }
            typ = k.wert.typ;
        }
        let wort = self.wort(Schluessel::Const).to_string();
        if self.fehler.len() == vorher && typ != Typ::Fehler {
            if !matches!(typ, Typ::Zoi | Typ::Kommazoi | Typ::Jona | Typ::Kettn) {
                let meldung = format!(
                    "Mit {wort} geht nur {}, {}, {} oda {}. '{name}' warat {}.",
                    self.typ_name(Typ::Zoi),
                    self.typ_name(Typ::Kommazoi),
                    self.typ_name(Typ::Jona),
                    self.typ_name(Typ::Kettn),
                    self.typ_name(typ)
                );
                self.melde(pos, meldung);
            } else if let Some(stelle) = nicht_fest(&k.wert) {
                let meldung = format!(
                    "Wos mit {wort} augsogt wird, muaß scho beim Übersetzn feststehn: Zoin, Texte, Rechnen und aundare {wort}-Werte. Des do steht erst beim Laufn fest."
                );
                self.melde(stelle, meldung);
            }
        }
        if self.fehler.len() != vorher {
            k.wert.typ = Typ::Fehler;
        }

        self.bereiche = bereiche;
        self.lambdas = lambdas;
        self.sicher = sicher;
        self.typ_umgebung = typ_umgebung;
        (self.funktion, self.selbst, self.methoden_klasse) = (funktion, selbst, methoden_klasse);
        (self.fassung, self.probier_erlaubt) = (fassung, probier_erlaubt);
        self.konstanten_in_arbeit.pop();
        self.konstanten.insert(name.to_string(), k.wert.clone());
        Some(k.wert)
    }

    /// Gibt es an dieser Stelle eine Variable mit dem Namen (sie verdeckt einen festen Wert)?
    fn ist_variable(&self, name: &str) -> bool {
        self.bereiche.iter().any(|b| b.contains_key(name))
    }

    fn unbekannte_variable(&mut self, name: &str, pos: Position) {
        let meldung =
            match self.hinweise.get(name) {
                Some(hinweis) => format!("'{name}' kenn i ned. {hinweis}"),
                None => format!("'{name}' kenn i ned. Host des mit {} augsogt?", self.wort(Schluessel::Declare)),
            };
        self.melde(pos, meldung);
    }

    // -------------------------------------------------------- Funktionen

    fn funktion(&mut self, f: &mut Funktion) {
        self.bis_geteilt_feststeht(f, |p, f| p.funktion_einmal(f));
    }

    /// Darf die Stelle, die gerade geprüft wird, an das GHEIME dieser Klasse? Ihre Methoden dürfen
    /// es, und die Funktionen, die mit GMEINSAM in ihr stehen (sie heißen `Klasse.name`).
    fn darf_geheimes(&self, klasse: u32) -> bool {
        if self.methoden_klasse == Some(klasse) {
            return true;
        }
        let name = self.typen.klassen[klasse as usize].name.as_str();
        self.methoden_klasse.is_none()
            && self.funktion.as_ref().is_some_and(|(funktion, _)| funktion.strip_prefix(name).is_some_and(|rest| rest.starts_with('.')))
    }

    fn funktion_einmal(&mut self, f: &mut Funktion) {
        self.vorgaben_pruefen(f);
        if f.c_typen.is_some() {
            // Eine Funktion aus einer C-Bibliothek: Ihr Kopf ist schon geprüft (`c_kopf`).
            return;
        }
        if f.aussen.is_some() {
            // Kein Rumpf zu prüfen. Nur die Typen müssen welche sein, die die Laufzeit versteht.
            let einfach = |t: Typ| matches!(t, Typ::Zoi | Typ::Kommazoi | Typ::Jona | Typ::Kettn);
            // Listen von Zahlen oder Texten: Ihre Elemente liegen so im Speicher, wie die Laufzeit sie erwartet.
            let liste = |t: Typ| matches!(self.typen.element(t), Some(Typ::Zoi | Typ::Kommazoi | Typ::Kettn));
            // In der Fassung einer Vorlage reist, was dort ein offener Typ war, als Zeiger mit der
            // Beschreibung seines Typs: Ob das geht, ist beim Aufruf schon geprüft (`draussen_pruefen`).
            let per_zeiger = |stelle: usize| f.per_zeiger.get(stelle).copied().unwrap_or(false);
            let parameter_gut = f.parameter.iter().enumerate().all(|(i, p)| per_zeiger(i) || einfach(p.typ) || liste(p.typ));
            let rueckgabe_gut = f.rueckgabe == Typ::Nix
                || per_zeiger(f.parameter.len())
                || einfach(f.rueckgabe)
                || liste(f.rueckgabe)
                || self.typen.innen(f.rueckgabe).is_some_and(|innen| innen == Typ::Kettn || liste(innen));
            if !parameter_gut || !rueckgabe_gut || self.methoden_klasse.is_some() {
                let meldung = format!(
                    "Noch draußn gehn nur {}, {}, {}, {} und {} von Zoin oda Texten; zruck a no {} {} und {} {}. In ana {} geht's gor ned.",
                    self.wort(Schluessel::Int),
                    self.wort(Schluessel::Float),
                    self.wort(Schluessel::Boolean),
                    self.wort(Schluessel::Text),
                    self.wort(Schluessel::List),
                    self.wort(Schluessel::Maybe),
                    self.wort(Schluessel::Text),
                    self.wort(Schluessel::Maybe),
                    self.wort(Schluessel::List),
                    self.wort(Schluessel::Class)
                );
                self.melde(f.pos, meldung);
            }
            return;
        }
        self.bereiche = vec![HashMap::new()];
        self.schleifen = 0;
        self.sicher.clear();
        self.test = self.test_namen.get(&f.name).cloned();
        self.funktion = Some((f.name.clone(), f.rueckgabe));
        // In einer Methode gibt es SÖWA; es bekommt eine Nummer wie eine Variable.
        self.selbst = self.methoden_klasse.map(|klasse| {
            f.selbst_id = self.naechste_id;
            self.naechste_id += 1;
            (klasse, f.selbst_id)
        });
        for parameter in &mut f.parameter {
            parameter.id = self.neue_variable(&parameter.name, parameter.typ, parameter.pos);
        }
        for a in &mut f.rumpf {
            self.anweisung(a);
        }
        // NIX ODA FEHLA: Wer ohne GIB ZRUCK ans Ende kommt, hat es geschafft.
        let ohne_wert = f.rueckgabe == Typ::Nix || self.typen.wert_von(f.rueckgabe) == Some(Typ::Nix);
        if !ohne_wert && f.rueckgabe != Typ::Fehler && !gibt_sicher_zruck(&f.rumpf) {
            let meldung = format!(
                "De {} '{}' muass {} zruckgebn, oba ned jeda Weg hört mit {} auf.",
                self.wort(Schluessel::Function),
                f.name,
                self.typ_name(f.rueckgabe),
                self.wort(Schluessel::Return)
            );
            self.melde(f.pos, meldung);
        }
    }

    fn block(&mut self, anweisungen: &mut [Anweisung]) {
        self.bereiche.push(HashMap::new());
        for a in anweisungen {
            self.anweisung(a);
        }
        self.bereiche.pop();
    }

    // ------------------------------------------------------- Anweisungen

    fn anweisung(&mut self, anweisung: &mut Anweisung) {
        let pos = anweisung.pos;
        if matches!(anweisung.art, AnweisungArt::JeNachdem { .. }) {
            return self.je_nachdem(anweisung);
        }
        if matches!(anweisung.art, AnweisungArt::Erwarte { .. }) {
            return self.erwarte(anweisung);
        }
        if matches!(anweisung.art, AnweisungArt::Zerlegen { .. }) {
            return self.zerlegen(anweisung);
        }
        match &mut anweisung.art {
            AnweisungArt::Folge(teile) => {
                for teil in teile {
                    self.anweisung(teil);
                }
            }
            AnweisungArt::Block(teile) => self.block(teile),
            AnweisungArt::JeNachdem { .. } | AnweisungArt::Erwarte { .. } | AnweisungArt::Zerlegen { .. } => {
                unreachable!("gleich oben erledigt")
            }
            AnweisungArt::Deklaration { name, angabe, wert, id } => {
                self.probier_erlaubt = true;
                let wert_typ = self.ausdruck(wert);
                let verlangt = angabe.as_ref().map(|a| self.typ_aus(a));
                let mut var_typ = verlangt.unwrap_or(wert_typ);
                if wert_typ == Typ::Nix {
                    self.melde(wert.pos, "Des gibt nix zruck, des kaunst in ka Variable einetuan.");
                    var_typ = Typ::Fehler;
                } else if !self.anpassen(wert, var_typ) {
                    let meldung = format!(
                        "'{name}' soll {} sei, oba des do is {}.",
                        self.typ_name(var_typ),
                        self.typ_name(wert_typ)
                    );
                    self.melde(wert.pos, meldung);
                } else if var_typ != Typ::Fehler && !self.fertig_verlangt(wert) {
                    var_typ = Typ::Fehler;
                }
                // Ändert eine Funktion ohne Namen diese Variable, wird sie ein gemeinsamer Platz:
                // ein Objekt, in dessen Feld der Wert steht.
                if self.geteilt.contains(name.as_str()) && !matches!(var_typ, Typ::Fehler | Typ::Nix) {
                    if let Typ::Klasse(klasse) = self.klassen_fassung(ZELLE, vec![var_typ], pos) {
                        let inhalt = std::mem::replace(wert, Ausdruck::neu(AusdruckArt::Nix, pos));
                        *wert = Ausdruck { art: AusdruckArt::Neu { klasse, argumente: vec![inhalt] }, pos, typ: Typ::Klasse(klasse) };
                        *id = self.neue_variable(name, Typ::Klasse(klasse), pos);
                        self.zellen.insert(*id);
                        return;
                    }
                }
                // Erst jetzt eintragen: "SOG AU x = x" soll das äußere x meinen.
                *id = self.neue_variable(name, var_typ, pos);
                // Steht gleich ein echter Wert drin, ist die Variable fürs Erste nicht NIX.
                let echter_wert = !matches!(wert_typ, Typ::Vielleicht { .. } | Typ::NixWert | Typ::Fehler);
                if matches!(var_typ, Typ::Vielleicht { .. }) && echter_wert {
                    self.sicher.insert(*id);
                }
            }
            AnweisungArt::Zuweisung { ziel, op, wert } => {
                if let AusdruckArt::Variable { name, .. } = &ziel.art
                    && !self.ist_variable(name)
                    && (self.konstanten.contains_key(name)
                        || self.konstanten_offen.contains_key(name)
                        || self.konstanten_in_arbeit.iter().any(|(n, _)| n == name))
                {
                    let meldung = format!(
                        "'{name}' is {}, des bleibt, wia's is. Wos si ändern soi, sogst mit {} au.",
                        self.wort(Schluessel::Const),
                        self.wort(Schluessel::Declare)
                    );
                    self.melde(ziel.pos, meldung);
                    self.ausdruck(wert);
                    return;
                }
                self.probier_erlaubt = true;
                let wert_typ = self.ausdruck(wert);
                let mut ziel_typ = self.ausdruck(ziel);
                // Zuweisen darf man auch NIX: Hier zählt die Variable, nicht ihr sicherer Wert.
                if op.is_none() && matches!(ziel.art, AusdruckArt::Sicher { .. }) {
                    sicher_auspacken(ziel);
                    ziel_typ = ziel.typ;
                }
                // verzeichnis[schlüssel] = wert: Hinein kommt ein Wert, auch wenn beim
                // Lesen VIELLEICHT herauskommt (der Schlüssel könnte ja fehlen).
                if let AusdruckArt::Stelle { liste, .. } = &ziel.art
                    && matches!(liste.typ, Typ::Verzeichnis(_))
                    && ziel_typ != Typ::Fehler
                {
                    if op.is_some() {
                        let meldung = format!(
                            "Bei an {} geht nur '=': Da Schlissl kunnt jo fehln. Schreib zum Beispü: \
                             v[k] = (v[k] {} 0) + 1 {}",
                            self.wort(Schluessel::Map),
                            self.wort(Schluessel::OrElse),
                            self.wort(Schluessel::Oida)
                        );
                        self.melde(pos, meldung);
                        return;
                    }
                    ziel_typ = self.typen.innen(ziel_typ).unwrap_or(ziel_typ);
                }
                // Danach gilt für die Variable, was hineingekommen ist.
                if op.is_none()
                    && matches!(ziel_typ, Typ::Vielleicht { .. })
                    && let AusdruckArt::Variable { id, .. } = &ziel.art
                {
                    if matches!(wert_typ, Typ::Vielleicht { .. } | Typ::NixWert | Typ::Fehler) {
                        self.sicher.remove(id);
                    } else {
                        self.sicher.insert(*id);
                    }
                }
                // Was über Felder feststand, die hier (vielleicht über ein anderes Objekt) neu
                // beschrieben werden, steht nicht mehr fest.
                let wurzel = match &ziel.art {
                    AusdruckArt::Variable { id, .. } => Some(*id),
                    _ => None,
                };
                let feld = zugewiesenes_feld(ziel).map(str::to_string);
                self.vergiss_felder_mit(wurzel, feld.as_deref());
                if ziel_typ == Typ::Fehler || wert_typ == Typ::Fehler {
                    return;
                }
                if let Some(name) = self.aendert_fang(ziel) {
                    // Beim nächsten Durchgang wird die Variable ein gemeinsamer Platz; dann geht es.
                    if !self.geteilt.contains(&name) {
                        self.zu_teilen.insert(name);
                        return;
                    }
                    let meldung = format!(
                        "'{name}' kummt von außn und is ka Variable, de mit {} augsogt is (sondern a Parameter oda aus ana Schleifn): In ana {} ohne Nom host davon nur a Kopie, de kaunst lesn, oba ned ändern. \
                         Leg's vorher in a eigene Variable. (Wos in an Objekt oda ana {} steht, auf des '{name}' zeigt, kaunst scho ändern.)",
                        self.wort(Schluessel::Declare),
                        self.wort(Schluessel::Function),
                        self.wort(Schluessel::List)
                    );
                    self.melde(ziel.pos, meldung);
                    return;
                }
                if !ist_ziel(ziel) {
                    let meldung = format!(
                        "Do kaun ma nix zuaweisn. Links vom = ghört a Variable, a Föd oda a Stö in ana {}.",
                        self.wort(Schluessel::List)
                    );
                    self.melde(ziel.pos, meldung);
                    return;
                }
                // Gerechnet wird nie mit einem kleinen Zahlentyp: Der Wert rechts wird zur ZOI oder KOMMAZOI.
                let wert_typ = if op.is_some() { breit_machen(wert, wert_typ) } else { wert_typ };
                // Ist das Ziel so einer (`b += 1` bei einem BYTE), wird daraus `b = BYTE(b + 1)`: Das
                // Ergebnis muss wieder hineinpassen, sonst hört das Programm mit einer Meldung auf.
                // (Das Ziel wird dabei zweimal ausgerechnet: einmal zum Lesen, einmal zum Schreiben.)
                if let (Some(rechen_op), Some(breit)) = (*op, ziel_typ.breit())
                    && wert_typ != Typ::Fehler
                    && let Some(ergebnis) = binaer_ergebnis(rechen_op, breit, wert_typ)
                    && (ergebnis == breit || (ziel_typ == Typ::Kommazoi32 && ergebnis == Typ::Kommazoi))
                {
                    let mut links = ziel.clone();
                    einpacken(&mut links, breit);
                    let rechts = std::mem::replace(wert, Ausdruck::neu(AusdruckArt::Nix, pos));
                    let mut rechnung =
                        Ausdruck::neu(AusdruckArt::Binaer { op: rechen_op, links: Box::new(links), rechts: Box::new(rechts) }, pos);
                    self.ausdruck(&mut rechnung);
                    einpacken(&mut rechnung, ziel_typ);
                    *wert = rechnung;
                    *op = None;
                    return;
                }
                // Was am Ende im Ziel landen soll: der Wert selbst oder das Ergebnis der Rechnung.
                let ergebnis = match op {
                    None => Some(wert_typ),
                    Some(op) => binaer_ergebnis(*op, ziel_typ, wert_typ),
                };
                // `ziel += wert` mit einem Rechenzeichen, das für diese Typen als Funktion festgelegt ist:
                // Daraus wird `ziel = ziel + wert`.
                let mut ergebnis = ergebnis;
                if ergebnis.is_none()
                    && let Some(zeichen) = op.and_then(operator_von).filter(|(_, tausch, nein)| !tausch && !nein).map(|(zeichen, _, _)| zeichen)
                    && let Some(intern) = self.operator(zeichen, &[&*ziel, &*wert])
                {
                    let rechts = std::mem::replace(wert, Ausdruck::neu(AusdruckArt::Nix, pos));
                    let mut argumente = vec![ziel.clone(), rechts];
                    let typen: Vec<Typ> = argumente.iter().map(|w| w.typ).collect();
                    let typ = self.aufruf(&intern, &mut argumente, &typen, pos);
                    *wert = Ausdruck { art: AusdruckArt::Aufruf { name: intern, argumente }, pos, typ };
                    *op = None;
                    ergebnis = Some(typ);
                }
                let Some(ergebnis) = ergebnis else {
                    let meldung = format!(
                        "{} {}= {}? Des geht si ned aus.",
                        self.typ_name(ziel_typ).replacen("a ", "A ", 1),
                        op.map_or("", BinaerOp::zeichen),
                        self.typ_name(wert_typ)
                    );
                    self.melde(pos, meldung);
                    return;
                };
                let passt = match op {
                    None => self.anpassen(wert, ziel_typ),
                    // Bei der Rechnung muss wieder der Typ des Ziels herauskommen.
                    Some(_) if ergebnis == ziel_typ => {
                        self.anpassen(wert, ziel_typ);
                        true
                    }
                    Some(_) => false,
                };
                if !passt {
                    let wos = match ergebnis {
                        Typ::NixWert => format!("ka {}", self.wort(Schluessel::Null)),
                        _ => self.typ_name(ergebnis).replacen("a ", "ka ", 1),
                    };
                    let meldung = format!(
                        "'{}' is {}, do kaunst {wos} einetuan.",
                        ziel_text(ziel),
                        self.typ_name(ziel_typ)
                    );
                    self.melde(wert.pos, meldung);
                }
            }
            AnweisungArt::Wenn { bedingung, dann, sunst } => {
                let wort = self.wenn_wort.take().unwrap_or(Schluessel::If);
                self.bedingung(bedingung, wort);
                // Was die Bedingung über NIX sagt, gilt im jeweiligen Zweig.
                let (wahr, falsch) = self.fakten(bedingung);
                let vorher = self.sicher.clone();
                self.sicher.extend(wahr);
                self.block(dann);
                let nach_dann = std::mem::replace(&mut self.sicher, vorher);
                self.sicher.extend(falsch);
                self.block(sunst);
                let nach_sunst = std::mem::take(&mut self.sicher);
                self.sicher = nach_zweigen(nach_dann, verlaesst(dann), nach_sunst, verlaesst(sunst));
            }
            AnweisungArt::Solong { bedingung, rumpf } => {
                // Was im Rumpf neu zugewiesen wird, ist beim nächsten Durchlauf nicht mehr sicher.
                self.vergiss_zugewiesene(rumpf);
                self.vergiss_felder();
                self.bedingung(bedingung, Schluessel::While);
                let (wahr, _) = self.fakten(bedingung);
                let vorher = self.sicher.clone();
                self.sicher.extend(wahr);
                self.schleifen += 1;
                self.block(rumpf);
                self.schleifen -= 1;
                self.sicher = vorher;
            }
            AnweisungArt::Probier { name, id, wert, dann, fehler_name, fehler_id, sunst } => {
                let typ = self.ausdruck(wert);
                let mut wert_typ = Typ::Fehler;
                if typ != Typ::Fehler {
                    match self.typen.wert_von(typ) {
                        Some(t) => wert_typ = t,
                        None => {
                            let meldung = format!(
                                "Noch {} brauch i wos, des schiefgehn kaun (a {} mit ... {} {}), des do is oba {}.",
                                self.wort(Schluessel::Try),
                                self.wort(Schluessel::Function),
                                self.wort(Schluessel::Or),
                                self.wort(Schluessel::Error),
                                self.typ_name(typ)
                            );
                            self.melde(wert.pos, meldung);
                        }
                    }
                }
                if let (Some(name), Typ::Nix) = (&name, wert_typ) {
                    let meldung = format!("Do kummt ka Wert zruck. Loss '{name} =' weg.");
                    self.melde(pos, meldung);
                    wert_typ = Typ::Fehler;
                }
                let vorher = self.sicher.clone();
                // Hat es geklappt: der Wert, sicher da.
                self.bereiche.push(HashMap::new());
                if let Some(name) = name {
                    *id = self.neue_variable(name, wert_typ, pos);
                }
                self.block(dann);
                self.bereiche.pop();
                let nach_dann = std::mem::replace(&mut self.sicher, vorher);
                // Ist es schiefgegangen: der Fehler.
                self.bereiche.push(HashMap::new());
                if let Some(fehler_name) = fehler_name {
                    *fehler_id = self.neue_variable(fehler_name, Typ::Fehla, pos);
                }
                self.block(sunst);
                self.bereiche.pop();
                let nach_sunst = std::mem::take(&mut self.sicher);
                self.sicher = nach_zweigen(nach_dann, verlaesst(dann), nach_sunst, verlaesst(sunst));
            }
            AnweisungArt::Fia { name, id, von, bis, schritt, rumpf } => {
                self.zoi_verlangt(von, Schluessel::From);
                self.zoi_verlangt(bis, Schluessel::To);
                if let Some(schritt) = schritt {
                    self.zoi_verlangt(schritt, Schluessel::Step);
                    if matches!(schritt.art, AusdruckArt::Zoi(0)) {
                        let meldung =
                            format!("Mit {} 0 kummt de Schleifn nie weida.", self.wort(Schluessel::Step));
                        self.melde(schritt.pos, meldung);
                    }
                }
                // Die Zählvariable gilt nur in der Schleife.
                self.vergiss_zugewiesene(rumpf);
                self.vergiss_felder();
                let vorher = self.sicher.clone();
                self.bereiche.push(HashMap::new());
                *id = self.neue_variable(name, Typ::Zoi, pos);
                self.schleifen += 1;
                self.block(rumpf);
                self.schleifen -= 1;
                self.bereiche.pop();
                self.sicher = vorher;
            }
            AnweisungArt::FiaJede { name, id, liste, rumpf } => {
                let listen_typ = self.ausdruck(liste);
                let mut element = Typ::Fehler;
                if listen_typ != Typ::Fehler && self.fertig_verlangt(liste) {
                    // Bei einem Verzeichnis geht die Schleife über die Schlüssel.
                    let schluessel = self.typen.verzeichnis(listen_typ).map(|(k, _)| k);
                    if let Some(k) = schluessel {
                        // Die IR-Erzeugung holt die Schlüssel als Liste; den Typ dafür muss es geben.
                        self.typen.liste_von(k);
                    }
                    match self.typen.element(listen_typ).or(schluessel) {
                        Some(typ) => element = typ,
                        None => {
                            let meldung = format!(
                                "{} {} geht nur mit ana {}, des do is oba {}.",
                                self.wort(Schluessel::For),
                                self.wort(Schluessel::Each),
                                self.wort(Schluessel::List),
                                self.typ_name(listen_typ)
                            );
                            self.melde(liste.pos, meldung);
                        }
                    }
                }
                // Das Element gilt nur in der Schleife.
                self.vergiss_zugewiesene(rumpf);
                self.vergiss_felder();
                let vorher = self.sicher.clone();
                self.bereiche.push(HashMap::new());
                *id = self.neue_variable(name, element, pos);
                self.schleifen += 1;
                self.block(rumpf);
                self.schleifen -= 1;
                self.bereiche.pop();
                self.sicher = vorher;
            }
            AnweisungArt::HauOb => self.nur_in_schleife(Schluessel::Break, pos),
            AnweisungArt::Weida => self.nur_in_schleife(Schluessel::Continue, pos),
            AnweisungArt::GibZruck { wert } => {
                self.probier_erlaubt = wert.is_some();
                let wert_typ = wert.as_mut().map(|w| self.ausdruck(w));
                let Some((fname, rueckgabe)) = self.funktion.clone() else {
                    let meldung = format!(
                        "{} geht nur in ana {}.",
                        self.wort(Schluessel::Return),
                        self.wort(Schluessel::Function)
                    );
                    self.melde(pos, meldung);
                    return;
                };
                match (wert, rueckgabe) {
                    (None, Typ::Nix) => {}
                    // NIX ODA FEHLA: ohne Wert heißt "hat geklappt".
                    (None, _) if self.typen.wert_von(rueckgabe) == Some(Typ::Nix) => {}
                    (None, _) => {
                        let meldung = format!(
                            "De {} '{fname}' muass {} zruckgebn. Noch {} fehlt da Wert.",
                            self.wort(Schluessel::Function),
                            self.typ_name(rueckgabe),
                            self.wort(Schluessel::Return)
                        );
                        self.melde(pos, meldung);
                    }
                    (Some(wert), Typ::Nix) if fname == BAU_METHODE => {
                        let meldung = format!("In {} gibt's nix zum Zruckgebn: Do wird nur des neiche Objekt hergricht.", self.wort(Schluessel::Init));
                        self.melde(wert.pos, meldung);
                    }
                    (Some(wert), Typ::Nix) => {
                        let meldung = format!(
                            "De {} '{fname}' gibt nix zruck. Schreib {} {} dazua, wennst wos zruckgebn wüst.",
                            self.wort(Schluessel::Function),
                            self.wort(Schluessel::Returns),
                            self.typ_wort(wert_typ.unwrap())
                        );
                        self.melde(wert.pos, meldung);
                    }
                    (Some(wert), _) => {
                        if !self.anpassen(wert, rueckgabe) {
                            let meldung = if self.test.is_some() && self.lambdas.is_empty() {
                                format!(
                                    "A {t} gibt kan Wert zruck. {r} {o} allanig hört auf (der Test passt daun), {r} {f}(\"...\") {o} haaßt: Er is gscheitert.",
                                    t = self.wort(Schluessel::Test),
                                    r = self.wort(Schluessel::Return),
                                    o = self.wort(Schluessel::Oida),
                                    f = self.wort(Schluessel::Error)
                                )
                            } else {
                                format!(
                                    "De {} '{fname}' gibt {} zruck, ned {}.",
                                    self.wort(Schluessel::Function),
                                    self.typ_name(rueckgabe),
                                    self.typ_name(wert_typ.unwrap())
                                )
                            };
                            self.melde(wert.pos, meldung);
                        }
                    }
                }
            }
            AnweisungArt::Schreib { argumente } => {
                for argument in argumente {
                    let typ = self.ausdruck(argument);
                    if typ == Typ::Nix {
                        let meldung = format!(
                            "Des gibt nix zruck, do gibt's nix zum {}.",
                            self.wort(Schluessel::Print)
                        );
                        self.melde(argument.pos, meldung);
                    } else if typ != Typ::Fehler {
                        self.fertig_verlangt(argument);
                    }
                }
            }
            AnweisungArt::Ausdruck(ausdruck) => {
                self.probier_erlaubt = true;
                let typ = self.ausdruck(ausdruck);
                let aufruf = matches!(
                    ausdruck.art,
                    AusdruckArt::Aufruf { .. }
                        | AusdruckArt::Eingebaut { .. }
                        | AusdruckArt::Methode { .. }
                        | AusdruckArt::ElternAufruf { .. }
                        | AusdruckArt::Probier { .. }
                        | AusdruckArt::WertAufruf { .. }
                        | AusdruckArt::Nebenbei { .. }
                        | AusdruckArt::WartAuf { .. }
                );
                if matches!(typ, Typ::Ergebnis(_)) {
                    // Einen Fehler darf man nicht einfach übersehen.
                    let meldung = format!(
                        "Do kaun wos schiefgehn, des derfst ned afoch wegschmeißn. \
                         Schreib {p} davua (daun geht da {} weida) oda fang eam mit {p} ... {} auf.",
                        self.wort(Schluessel::Error),
                        self.wort(Schluessel::Catch),
                        p = self.wort(Schluessel::Try),
                    );
                    self.melde(ausdruck.pos, meldung);
                } else if !aufruf {
                    self.melde(ausdruck.pos, "Des rechnet wos aus und schmeißt's glei wieda weg. Wos soll des?");
                }
            }
        }
    }

    /// HAU OB und WEIDA brauchen eine Schleife um sich herum.
    fn nur_in_schleife(&mut self, wort: Schluessel, pos: Position) {
        if self.schleifen == 0 {
            let meldung = format!("{} geht nur in ana Schleifn.", self.wort(wort));
            self.melde(pos, meldung);
        }
    }

    /// VON, BIS und SCHRITT einer Zählschleife müssen ganze Zahlen sein.
    fn zoi_verlangt(&mut self, ausdruck: &mut Ausdruck, wort: Schluessel) {
        let typ = self.ausdruck(ausdruck);
        let typ = if typ == Typ::Kommazoi32 { typ } else { breit_machen(ausdruck, typ) };
        if typ != Typ::Zoi && typ != Typ::Fehler {
            let meldung = format!(
                "Noch {} brauch i {}, des do is oba {}.",
                self.wort(wort),
                self.typ_name(Typ::Zoi),
                self.typ_name(typ)
            );
            self.melde(ausdruck.pos, meldung);
        }
    }

    fn bedingung(&mut self, bedingung: &mut Ausdruck, wort: Schluessel) {
        let typ = self.ausdruck(bedingung);
        if typ != Typ::Jona && typ != Typ::Fehler {
            let meldung = format!(
                "Noch {} brauch i {} ({} oda {}), des do is oba {}.",
                self.wort(wort),
                self.typ_name(Typ::Jona),
                self.wort(Schluessel::True),
                self.wort(Schluessel::False),
                self.typ_name(typ)
            );
            self.melde(bedingung.pos, meldung);
        }
    }

    /// Vor einer Schleife: Variablen, denen im Rumpf etwas zugewiesen wird,
    /// gelten nicht mehr als sicher. Beim zweiten Durchlauf könnte NIX drinstehen.
    fn vergiss_zugewiesene(&mut self, rumpf: &[Anweisung]) {
        let mut namen = Vec::new();
        sammle_zugewiesene(rumpf, &mut namen);
        for name in namen {
            if let Some(id) = self.finde_variable(&name).map(|v| v.id) {
                self.sicher.remove(&id);
            }
        }
    }

    /// Der Hinweis, wenn jemand etwas verwenden will, das NIX oder ein Fehler sein könnte.
    fn nix_hinweis(&self, ausdruck: &Ausdruck, typ: Typ) -> Option<String> {
        let nix = self.wort(Schluessel::Null);
        match typ {
            Typ::Vielleicht { .. } => Some(match &ausdruck.art {
                AusdruckArt::Variable { name, .. } => format!(
                    "'{name}' kunnt {nix} sei. Schau z'erst noch: {} {name} != {nix} {} ... (oda nimm {}).",
                    self.wort(Schluessel::If),
                    self.wort(Schluessel::Then),
                    self.wort(Schluessel::OrElse)
                ),
                _ => format!(
                    "Des kunnt {nix} sei. Tua's z'erst in a Variable und schau noch: \
                     {} x = ... {}  {} x != {nix} {} ...",
                    self.wort(Schluessel::Declare),
                    self.wort(Schluessel::Oida),
                    self.wort(Schluessel::If),
                    self.wort(Schluessel::Then)
                ),
            }),
            Typ::Ergebnis(_) => Some(format!(
                "Do kunnt a {} drin sei. Nimm z'erst {} oda {}.",
                self.wort(Schluessel::Error),
                self.wort(Schluessel::Try),
                self.wort(Schluessel::OrElse)
            )),
            _ => None,
        }
    }

    /// `x == NIX` und `x != NIX`: Aus dem Vergleich wird die Frage, ob etwas da ist.
    fn ist_nix(&mut self, ausdruck: &mut Ausdruck) -> Typ {
        let pos = ausdruck.pos;
        let AusdruckArt::Binaer { op, links, rechts } = &mut ausdruck.art else { unreachable!() };
        let ist = *op == BinaerOp::Gleich;
        let anderes = if matches!(links.art, AusdruckArt::Nix) { rechts } else { links };
        let mut innen = std::mem::replace(&mut **anderes, Ausdruck::neu(AusdruckArt::Nix, pos));
        let mut typ = self.ausdruck(&mut innen);
        // Nachschauen darf man auch, wo es schon feststeht.
        if matches!(innen.art, AusdruckArt::Sicher { .. }) {
            sicher_auspacken(&mut innen);
            typ = innen.typ;
        }
        let ergebnis = match typ {
            Typ::Fehler => Typ::Fehler,
            Typ::Vielleicht { .. } => Typ::Jona,
            Typ::NixWert => {
                let meldung = format!("{nix} mit {nix} vergleichn bringt nix.", nix = self.wort(Schluessel::Null));
                self.melde(pos, meldung);
                Typ::Fehler
            }
            _ => {
                let meldung = format!(
                    "{} kaun ned {nix} sei, do gibt's nix zum Nochschaun. Des geht nur bei {} ...",
                    self.typ_name(typ).replacen("a ", "A ", 1),
                    self.wort(Schluessel::Maybe),
                    nix = self.wort(Schluessel::Null)
                );
                self.melde(innen.pos, meldung);
                Typ::Fehler
            }
        };
        ausdruck.art = AusdruckArt::IstNix { innen: Box::new(innen), ist };
        ausdruck.typ = ergebnis;
        ergebnis
    }

    /// Der Zusatz zur Meldung "kenn i ned", wenn es den Namen woanders gibt (mit Leerzeichen davor).
    fn hinweis(&self, name: &str) -> String {
        self.hinweise.get(name).map(|h| format!(" {h}")).unwrap_or_default()
    }

    // --------------------------------------------------------- Ausdrücke

    /// Passt der Ausdruck dorthin, wo `ziel` verlangt wird? Aus einer ZOI
    /// wird dabei von selbst eine KOMMAZOI, und eine Liste, die gerade
    /// hingeschrieben wird (`[]`, `[1, 2]`), richtet sich nach dem Ziel.
    fn anpassen(&mut self, ausdruck: &mut Ausdruck, ziel: Typ) -> bool {
        if ausdruck.typ == ziel || ausdruck.typ == Typ::Fehler || ziel == Typ::Fehler {
            return true;
        }
        // Ein hingeschriebenes Tupel passt, wenn jeder Teil passt: (1, 2) geht als (KOMMAZOI, KOMMAZOI).
        if let (Typ::Struktur(z), Some(ziel_teile), true) = (ziel, self.tupel_teile(ziel), self.tupel_teile(ausdruck.typ).is_some())
            && let AusdruckArt::Bau { struktur, argumente } = &mut ausdruck.art
            && argumente.len() == ziel_teile.len()
        {
            let mut probe = argumente.clone();
            if probe.iter_mut().zip(&ziel_teile).all(|(teil, t)| self.anpassen(teil, *t)) {
                *argumente = probe;
                *struktur = z;
                ausdruck.typ = ziel;
                return true;
            }
            return false;
        }
        if ausdruck.typ == Typ::Zoi && ziel == Typ::Kommazoi {
            einpacken(ausdruck, Typ::Kommazoi);
            return true;
        }
        // Ein kleiner Zahlentyp wird von selbst zur Zahl, mit der gerechnet wird: Das passt immer.
        if let Some(breit) = ausdruck.typ.breit() {
            let mut probe = ausdruck.clone();
            einpacken(&mut probe, breit);
            if self.anpassen(&mut probe, ziel) {
                *ausdruck = probe;
                return true;
            }
        }
        // Ein BYTE passt in jede Zahl mit 32 Bit.
        if ausdruck.typ == Typ::Byte && ziel == Typ::Zoi32 {
            einpacken(ausdruck, Typ::Zoi);
            einpacken(ausdruck, Typ::Zoi32);
            return true;
        }
        // Umgekehrt nur eine hingeschriebene Zahl, die hineinpasst: SOG AU b BYTE = 200 OIDA
        if ziel.breit().is_some() {
            let passt = match (ziel, feste_zahl(ausdruck)) {
                (Typ::Byte, Some(zahl)) => (0..=255).contains(&zahl),
                (Typ::Zoi32, Some(zahl)) => i32::try_from(zahl).is_ok(),
                (Typ::Kommazoi32, Some(_)) => true,
                (Typ::Kommazoi32, None) => feste_kommazahl(ausdruck),
                _ => false,
            };
            if !passt {
                return false;
            }
            if ziel == Typ::Kommazoi32 && ausdruck.typ == Typ::Zoi {
                einpacken(ausdruck, Typ::Kommazoi);
            }
            einpacken(ausdruck, ziel);
            return true;
        }
        // Wo etwas fehlen darf, passt NIX und jeder Wert, der dort sein darf.
        if let Some(innen) = self.typen.innen(ziel) {
            if ausdruck.typ == Typ::NixWert {
                ausdruck.typ = ziel;
                return true;
            }
            if let Some(von) = self.typen.innen(ausdruck.typ) {
                // VIELLEICHT Gegner passt, wo VIELLEICHT Wesen verlangt ist.
                if let (Typ::Klasse(a), Typ::Klasse(b)) = (von, innen)
                    && self.typen.erbt_von(a, b)
                {
                    einpacken(ausdruck, ziel);
                    return true;
                }
                return false;
            }
            if matches!(ausdruck.typ, Typ::Nix | Typ::Ergebnis(_)) || !self.anpassen(ausdruck, innen) {
                return false;
            }
            einpacken(ausdruck, ziel);
            return true;
        }
        // Wo ein Wert oder ein Fehler verlangt ist, passt beides.
        if let Some(wert) = self.typen.wert_von(ziel) {
            if ausdruck.typ == Typ::Fehla {
                einpacken(ausdruck, ziel);
                return true;
            }
            if matches!(ausdruck.typ, Typ::Nix | Typ::Ergebnis(_)) || wert == Typ::Nix || !self.anpassen(ausdruck, wert) {
                return false;
            }
            einpacken(ausdruck, ziel);
            return true;
        }
        // Ein Gegner ist auch ein Wesen: Wo die Elternklasse verlangt ist, passt jedes Kind.
        if let (Typ::Klasse(von), Typ::Klasse(nach)) = (ausdruck.typ, ziel)
            && self.typen.erbt_von(von, nach)
        {
            // Im Baum steht danach überall der Typ, als der der Wert verwendet wird.
            einpacken(ausdruck, ziel);
            return true;
        }
        if let Some(element) = self.typen.element(ziel)
            && let AusdruckArt::ListenWert { elemente } = &mut ausdruck.art
        {
            let mut alle = true;
            for e in elemente.iter_mut() {
                alle &= self.anpassen(e, element);
            }
            if alle {
                ausdruck.typ = ziel;
                return true;
            }
        }
        false
    }

    /// Bestimmt den Typ eines Ausdrucks und trägt ihn ein.
    fn ausdruck(&mut self, ausdruck: &mut Ausdruck) -> Typ {
        let war_aufruf = ist_aufruf(&ausdruck.art);
        let typ = self.ausdruck_innen(ausdruck);
        // Ein Aufruf kann jedes Feld ändern: Danach steht von keinem mehr fest, dass es nicht NIX ist.
        // (Die Argumente sind da schon geprüft, in der Reihenfolge, in der sie ausgerechnet werden.)
        if war_aufruf || ist_aufruf(&ausdruck.art) {
            self.vergiss_felder();
        }
        typ
    }

    fn ausdruck_innen(&mut self, ausdruck: &mut Ausdruck) -> Typ {
        let pos = ausdruck.pos;
        // BYTE(x), ZOI32(x), KOMMAZOI32(x): geschrieben wie ein Aufruf, gemeint ist eine Umwandlung
        // (außer das Programm hat selbst etwas, das so heißt).
        if let AusdruckArt::Aufruf { name, argumente } = &mut ausdruck.art
            && argumente.len() == 1
            && let Some(ziel) = self.kleiner_typ(name)
            && !self.signaturen.contains_key(name.as_str())
            && !self.ueberladen.contains_key(name.as_str())
            && !self.struktur_nummern.contains_key(name.as_str())
            && !self.klassen_nummern.contains_key(name.as_str())
        {
            let innen = Box::new(argumente.remove(0));
            ausdruck.art = AusdruckArt::Umwandlung { ziel, innen };
        }
        // Gilt nur für diesen einen Ausdruck, nicht für die darin.
        let probier_erlaubt = std::mem::take(&mut self.probier_erlaubt);
        if matches!(ausdruck.art, AusdruckArt::Vorgabe { .. }) {
            return self.vorgabe(ausdruck);
        }
        if matches!(ausdruck.art, AusdruckArt::Tupel { .. }) {
            return self.tupel(ausdruck);
        }
        // Eine Variable, die sich eine Funktion ohne Namen mit ihrer Umgebung teilt: Der Wert steht im Feld des Platzes.
        let roh = self.roh > 0;
        self.roh = self.roh.saturating_sub(1);
        if !roh
            && let AusdruckArt::Variable { name, .. } = &ausdruck.art
            && let Some((id, _)) = self.hol_variable(&name.clone(), self.lambdas.len())
            && self.zellen.contains(&id)
        {
            let AusdruckArt::Variable { name, .. } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) else { unreachable!() };
            let platz = Box::new(Ausdruck::neu(AusdruckArt::Variable { name, id: 0 }, pos));
            ausdruck.art = AusdruckArt::Feld { objekt: platz, name: ZELLEN_FELD.to_string(), nummer: 0 };
            // Das Feld und darin die Variable: Die bleibt diesmal, wie sie ist.
            self.roh = 2;
            self.probier_erlaubt = probier_erlaubt;
            return self.ausdruck_innen(ausdruck);
        }
        // Ein Wert mit Namen, wo es keine Namen gibt (sonst hätte ihn `ordne` schon ausgepackt).
        if matches!(ausdruck.art, AusdruckArt::Benannt { .. }) {
            let AusdruckArt::Benannt { name, wert } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) else {
                unreachable!()
            };
            let meldung = format!(
                "'{}:' geht do ned. An Wert mit Nom gibt's nur beim Aufruf von ana {} mit Nom oda ana Methode und beim Baun von an Wert.",
                nackter_name(&name),
                self.wort(Schluessel::Function)
            );
            self.melde(pos, meldung);
            *ausdruck = *wert;
            self.ausdruck(ausdruck);
            ausdruck.typ = Typ::Fehler;
            return Typ::Fehler;
        }
        if let AusdruckArt::Binaer { op: BinaerOp::Gleich | BinaerOp::Ungleich, links, rechts } = &ausdruck.art
            && (matches!(links.art, AusdruckArt::Nix) || matches!(rechts.art, AusdruckArt::Nix))
        {
            return self.ist_nix(ausdruck);
        }
        // `Foab.ROT`: ein Wert einer Aufzählung.
        if let Some(typ) = self.aufzaehlungswert(ausdruck) {
            return typ;
        }
        // `Gegner.GRENZE`, `Gegner.neich()`: was zur Klasse gehört.
        if let Some(typ) = self.klassen_teil(ausdruck) {
            return typ;
        }
        // `Form.KREIS(2.5)`: ein Wert einer Aufzählung mit seinen Daten.
        if let Some(typ) = self.aufzaehlungs_aufruf(ausdruck) {
            return typ;
        }
        // Ein fester Wert: Seine Rechnung kommt an die Stelle des Namens.
        if let AusdruckArt::Variable { name, .. } = &ausdruck.art
            && !self.ist_variable(name)
        {
            let name = name.clone();
            if let Some(wert) = self.konstante(&name) {
                *ausdruck = Ausdruck { pos, ..wert };
                return ausdruck.typ;
            }
        }
        // Heißt die "Funktion" wie eine Struktur oder Klasse, wird ein neuer Wert gebaut.
        if let AusdruckArt::Aufruf { name, .. } = &ausdruck.art {
            if let Some(&nummer) = self.struktur_nummern.get(name) {
                return self.bau(ausdruck, nummer, None);
            }
            if let Some(&nummer) = self.klassen_nummern.get(name) {
                return self.neu(ausdruck, nummer, None);
            }
            if self.klassen_vorlagen.contains_key(name) || self.struktur_vorlagen.contains_key(name) {
                return self.vorlage_bauen(ausdruck);
            }
            // Heißt so eine Variable, in der eine Funktion steckt, wird die aufgerufen.
            let name = name.clone();
            let variable = self.hol_variable(&name, self.lambdas.len());
            let ist_funktion = variable.is_some_and(|(_, typ)| {
                matches!(typ, Typ::Funktion(_)) || matches!(self.typen.innen(typ), Some(Typ::Funktion(_)))
            });
            let funktion_mit_nom = self.signaturen.contains_key(&name)
                || self.funktions_vorlagen.contains_key(&name)
                || self.ueberladen.contains_key(&name);
            if ist_funktion || (variable.is_some() && !funktion_mit_nom) {
                let AusdruckArt::Aufruf { name, argumente } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix)
                else {
                    unreachable!()
                };
                let funktion = Box::new(Ausdruck::neu(AusdruckArt::Variable { name, id: 0 }, pos));
                ausdruck.art = AusdruckArt::WertAufruf { funktion, argumente };
            }
        }
        if matches!(ausdruck.art, AusdruckArt::Erzeug { .. }) {
            return self.erzeug(ausdruck);
        }
        // Was erst nach dem Blick in den Ausdruck umgebaut werden kann.
        let mut ist_funktions_wert = false;
        // Ein Rechenzeichen, das für diese Typen als Funktion festgelegt ist: ihr Name, Seiten tauschen, Ergebnis umdrehen.
        let mut zeichen_aufruf: Option<(String, bool, bool)> = None;
        let mut schwaches_feld = false;
        let mut feld_aufruf: Option<(usize, Typ)> = None;
        // `wert IS A Form.KREIS`: die Stelle des Werts in seiner Aufzählung.
        let mut wert_frage: Option<usize> = None;
        let typ = match &mut ausdruck.art {
            AusdruckArt::Zoi(_) => Typ::Zoi,
            AusdruckArt::Kommazoi(_) => Typ::Kommazoi,
            AusdruckArt::Jona(_) => Typ::Jona,
            AusdruckArt::Text(_) => Typ::Kettn,
            AusdruckArt::Variable { name, id } => {
                let name = name.clone();
                match self.hol_variable(&name, self.lambdas.len()) {
                    Some((var_id, typ)) => {
                        *id = var_id;
                        typ
                    }
                    // Keine Variable, aber eine Funktion mit dem Namen: die Funktion als Wert.
                    None if self.signaturen.contains_key(&name) => {
                        ist_funktions_wert = true;
                        let signatur = &self.signaturen[&name];
                        let (parameter, rueckgabe) = (signatur.parameter.clone(), signatur.rueckgabe);
                        if parameter.contains(&Typ::Fehler) || rueckgabe == Typ::Fehler {
                            Typ::Fehler
                        } else {
                            self.typen.funktion_von(parameter, rueckgabe)
                        }
                    }
                    None if self.ueberladen.contains_key(&name) => {
                        let meldung = format!(
                            "'{name}' gibt's in mehreren Fassungen: Ois Wert geht des ned, weu ned feststeht, wöche gmant is. \
                             Pack den Aufruf in a {} ohne Nom.",
                            self.wort(Schluessel::Function)
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                    None if self.funktions_vorlagen.contains_key(&name) => {
                        let meldung = format!(
                            "'{name}' is a Vorlog: Ois Wert geht de ned, weu ned feststeht, mit wöchn Typen. \
                             Pack den Aufruf in a {} ohne Nom.",
                            self.wort(Schluessel::Function)
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                    None => {
                        self.unbekannte_variable(&name, pos);
                        Typ::Fehler
                    }
                }
            }
            AusdruckArt::Unaer { op, innen } => {
                let innen_typ = self.ausdruck(innen);
                let innen_typ = breit_machen(innen, innen_typ);
                match (*op, innen_typ) {
                    (_, Typ::Fehler) => Typ::Fehler,
                    (UnaerOp::Minus, Typ::Zoi | Typ::Kommazoi) => innen_typ,
                    (UnaerOp::Ned, Typ::Jona) => Typ::Jona,
                    (UnaerOp::Minus, _) if self.operator("-", &[&**innen]).is_some() => {
                        zeichen_aufruf = self.operator("-", &[&**innen]).map(|intern| (intern, false, false));
                        Typ::Fehler
                    }
                    (UnaerOp::Minus, _) => {
                        let meldung = format!(
                            "A Minus vua {}? Des geht nur bei Zoin (oda mit ana eigenen {} -(...) fia den Typ).",
                            self.typ_name(innen_typ),
                            self.wort(Schluessel::Function)
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                    (UnaerOp::Ned, _) => {
                        let meldung = format!(
                            "{} geht nur mit {}, des do is oba {}.",
                            self.wort(Schluessel::Not),
                            self.typ_name(Typ::Jona),
                            self.typ_name(innen_typ)
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                }
            }
            AusdruckArt::Binaer { op, links, rechts } => {
                let op = *op;
                let l = self.ausdruck(links);
                let l = breit_machen(links, l);
                // Rechts von UND gilt, was links nachgeschaut wurde (x != NIX UND x.lebt());
                // rechts von ODA das Gegenteil (x == NIX ODA x.lebt()).
                let (wahr, falsch) = self.fakten(links);
                let fakten = match op {
                    BinaerOp::Und => wahr,
                    BinaerOp::Oda => falsch,
                    _ => Vec::new(),
                };
                let dazu: Vec<usize> = fakten.into_iter().filter(|id| self.sicher.insert(*id)).collect();
                let r = self.ausdruck(rechts);
                let r = breit_machen(rechts, r);
                for id in dazu {
                    self.sicher.remove(&id);
                }
                if matches!(op, BinaerOp::Durch | BinaerOp::Rest) && l == Typ::Zoi && matches!(rechts.art, AusdruckArt::Zoi(0)) {
                    self.melde(rechts.pos, "Durch 0 teiln geht nie guat. Do steht oba a 0.".to_string());
                }
                // Kann die Sprache selbst damit nicht rechnen, gilt eine Funktion, die für diese Typen so heißt.
                let eigene = match operator_von(op) {
                    Some((zeichen, tausch, nein)) if l != Typ::Fehler && r != Typ::Fehler && binaer_ergebnis(op, l, r).is_none() => {
                        let werte: [&Ausdruck; 2] = if tausch { [&**rechts, &**links] } else { [&**links, &**rechts] };
                        self.operator(zeichen, &werte).map(|intern| (intern, tausch, nein))
                    }
                    _ => None,
                };
                match eigene {
                    Some(eigene) => {
                        zeichen_aufruf = Some(eigene);
                        Typ::Fehler
                    }
                    None => self.binaer(op, links, rechts, l, r, pos),
                }
            }
            AusdruckArt::Aufruf { name, argumente } if self.ueberladen.contains_key(name.as_str()) => {
                self.ueberladener_aufruf(name, argumente, pos)
            }
            AusdruckArt::Aufruf { name, argumente } => {
                let geordnet = {
                    let name = name.clone();
                    self.ordne_funktion(&name, argumente, pos)
                };
                let typen: Vec<Typ> = argumente.iter_mut().map(|a| self.ausdruck(a)).collect();
                // Eine Vorlage: Aus den Werten ergibt sich, welche Fassung gemeint ist.
                if !geordnet {
                    Typ::Fehler
                } else if self.funktions_vorlagen.contains_key(name.as_str()) {
                    self.vorlagen_aufruf(name, argumente, &typen, pos)
                } else {
                    let name = name.clone();
                    self.aufruf(&name, argumente, &typen, pos)
                }
            }
            AusdruckArt::Eingebaut { funktion, argumente } => {
                let funktion = *funktion;
                self.eingebaut(funktion, argumente, pos)
            }
            AusdruckArt::Als { objekt, angabe, klasse } => {
                let angabe = angabe.clone();
                let von = self.ausdruck(objekt);
                let ziel = self.typ_aus(&angabe);
                let wort = self.wort(Schluessel::As).to_string();
                match (von, ziel) {
                    (Typ::Fehler, _) | (_, Typ::Fehler) => Typ::Fehler,
                    // Nach oben oder nach unten in derselben Familie: Das kann zutreffen. Bei einer
                    // Schnittstelle immer: Was dahintersteckt, kann auch noch etwas anderes können.
                    (Typ::Klasse(a), Typ::Klasse(b))
                        if self.typen.erbt_von(b, a)
                            || self.typen.erbt_von(a, b)
                            || self.typen.klassen[a as usize].schnittstelle
                            || self.typen.klassen[b as usize].schnittstelle =>
                    {
                        *klasse = b;
                        self.typen.vielleicht_von(ziel)
                    }
                    (Typ::Klasse(_), Typ::Klasse(_)) => {
                        let meldung = format!(
                            "{} kaun nia {} sei: De zwa hom nix mitanaund z'tuan.",
                            self.typ_name(von).replacen("a ", "A ", 1),
                            self.typ_name(ziel)
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                    (Typ::Klasse(_), _) => {
                        let meldung =
                            format!("Noch {wort} ghört a {}, ned {}.", self.wort(Schluessel::Class), self.typ_name(ziel));
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                    // fehla OIS DateiFehla: die Art des Fehlers, wenn er eine aus dieser Aufzählung hat.
                    (Typ::Fehla, Typ::Struktur(n)) if self.ist_aufzaehlung(ziel) && !self.hat_daten(ziel) => {
                        *klasse = n;
                        self.typen.vielleicht_von(ziel)
                    }
                    (Typ::Fehla, _) => {
                        let meldung = format!(
                            "Bei an {} ghört noch {wort} a {}: de Oat, de er hom kunnt. Des do is {}.",
                            self.wort(Schluessel::Error),
                            self.wort(Schluessel::Enum),
                            self.typ_name(ziel)
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                    _ => {
                        let mut meldung = format!(
                            "{wort} geht nur mit an Objekt von ana {}, des do is oba {}.",
                            self.wort(Schluessel::Class),
                            self.typ_name(von)
                        );
                        if matches!(von, Typ::Vielleicht { .. }) {
                            meldung.push_str(&format!(
                                " Schau z'erst noch, ob's {nix} is ({} x != {nix} {} ...).",
                                self.wort(Schluessel::If),
                                self.wort(Schluessel::Then),
                                nix = self.wort(Schluessel::Null)
                            ));
                        }
                        self.melde(objekt.pos, meldung);
                        Typ::Fehler
                    }
                }
            }
            // Schon geprüft und umgebaut (ein Ausdruck kann zweimal angeschaut werden).
            AusdruckArt::SchwachLesen { feld } => feld.typ,
            AusdruckArt::FehlerMitArt { meldung, art } => {
                let (meldung_pos, art_pos) = (meldung.pos, art.pos);
                let m = self.ausdruck(meldung);
                let a = self.ausdruck(art);
                let fehla = self.wort(Schluessel::Error).to_string();
                if m != Typ::Fehler && m != Typ::Kettn {
                    let text = format!("De Mödung von an {fehla} is a {}, des do is {}.", self.wort(Schluessel::Text), self.typ_name(m));
                    self.melde(meldung_pos, text);
                }
                if a != Typ::Fehler && a != Typ::Fehla && (!self.ist_aufzaehlung(a) || self.hat_daten(a)) {
                    let text = format!(
                        "De Oat von an {fehla} is a Wert von ana {} (oda a aundara {fehla}, daun gült dem sei Oat). Des do is {}{}.",
                        self.wort(Schluessel::Enum),
                        self.typ_name(a),
                        if self.hat_daten(a) { ", und de hot Daten dabei: des geht do ned" } else { "" }
                    );
                    self.melde(art_pos, text);
                }
                Typ::Fehla
            }
            AusdruckArt::FehlerIst { fehler, angabe, wert, aufzaehlung, nummer } => {
                let (angabe, wert) = (angabe.clone(), wert.clone());
                let fehler_pos = fehler.pos;
                let von = self.ausdruck(fehler);
                let ziel = self.typ_aus(&angabe);
                let (fehla, ist) = (self.wort(Schluessel::Error).to_string(), self.wort(Schluessel::Is).to_string());
                match (von, ziel) {
                    (Typ::Fehler, _) | (_, Typ::Fehler) => {}
                    // form IS A Form.KREIS: Ist es dieser Wert (egal mit welchen Daten)?
                    (Typ::Struktur(m), Typ::Struktur(n)) if m == n && self.ist_aufzaehlung(ziel) => {
                        let werte = self.typen.strukturen[n as usize].werte.clone();
                        match werte.iter().position(|w| *w == wert) {
                            Some(stelle) => wert_frage = Some(stelle),
                            None => {
                                let name = self.typ_name(ziel);
                                let name = name.trim_start_matches("an ").trim_start_matches("a ");
                                let text = format!("An Wert '{wert}' hot {name} ned. Es gibt: {}.", werte.join(", "));
                                self.melde(pos, text);
                            }
                        }
                    }
                    (Typ::Fehla, Typ::Struktur(n)) if self.ist_aufzaehlung(ziel) && !self.hat_daten(ziel) => {
                        let werte = self.typen.strukturen[n as usize].werte.clone();
                        match werte.iter().position(|w| *w == wert) {
                            Some(stelle) => {
                                *aufzaehlung = n;
                                *nummer = stelle as i64;
                            }
                            None => {
                                let name = self.typ_name(ziel);
                                let name = name.trim_start_matches("an ").trim_start_matches("a ");
                                let text = format!("An Wert '{wert}' hot {name} ned. Es gibt: {}.", werte.join(", "));
                                self.melde(pos, text);
                            }
                        }
                    }
                    (Typ::Fehla, _) => {
                        let text = format!(
                            "Bei an {fehla} ghört noch {ist} a Wert von ana {}: de Oat, de er hom kunnt. Des do is {}.",
                            self.wort(Schluessel::Enum),
                            self.typ_name(ziel)
                        );
                        self.melde(pos, text);
                    }
                    _ => {
                        let text = format!(
                            "{ist} mit an Wert dahinta ({}.{wert}) geht nur bei an {fehla}, des do is oba {}.",
                            self.typ_name(ziel).trim_start_matches("a ").trim_start_matches("an "),
                            self.typ_name(von)
                        );
                        self.melde(fehler_pos, text);
                    }
                }
                Typ::Jona
            }
            AusdruckArt::Umwandlung { ziel, innen } => {
                let ziel = *ziel;
                let mut von = self.ausdruck(innen);
                // Aus einem kleinen Zahlentyp wird zuerst die Zahl, mit der gerechnet wird; von dort
                // geht es weiter wie von jeder ZOI oder KOMMAZOI.
                // (Eine KOMMAZOI32 wird direkt zum Text: so kurz, wie sie hingeschrieben wurde.)
                if von != ziel && (von, ziel) != (Typ::Kommazoi32, Typ::Kettn) {
                    von = breit_machen(innen, von);
                }
                if (von, ziel) == (Typ::Zoi, Typ::Kommazoi32) {
                    einpacken(innen, Typ::Kommazoi);
                    von = Typ::Kommazoi;
                }
                // Eine hingeschriebene Zahl, die nicht hineinpasst, fällt schon hier auf.
                if let Some(zahl) = feste_zahl(innen) {
                    let grenzen = match ziel {
                        Typ::Byte => Some((0, 255)),
                        Typ::Zoi32 => Some((i32::MIN as i64, i32::MAX as i64)),
                        _ => None,
                    };
                    if let Some((von_zahl, bis_zahl)) = grenzen
                        && !(von_zahl..=bis_zahl).contains(&zahl)
                    {
                        let meldung =
                            format!("{zahl} passt ned in {}: Do gehn nur {von_zahl} bis {bis_zahl} eine.", self.typ_name(ziel));
                        self.melde(pos, meldung);
                        return Typ::Fehler;
                    }
                }
                // Eine Aufzählung wird zum Namen ihres Werts (KETTN) oder zu seiner Nummer (ZOI).
                // Jeder andere Wert wird zu dem Text, den SCHREIB ausgeben würde.
                let als_text = ziel == Typ::Kettn
                    && matches!(
                        von,
                        Typ::Struktur(_) | Typ::Liste(_) | Typ::Klasse(_) | Typ::Funktion(_) | Typ::Verzeichnis(_) | Typ::Vielleicht { .. } | Typ::Ergebnis(_)
                    );
                let erlaubt = von == ziel
                    || als_text
                    || (self.ist_aufzaehlung(von) && (ziel == Typ::Zoi || (ziel == Typ::Kettn && !self.hat_daten(von))))
                    || matches!(
                        (von, ziel),
                        (Typ::Zoi, Typ::Kommazoi)
                            | (Typ::Kommazoi, Typ::Zoi)
                            | (Typ::Jona, Typ::Zoi)
                            | (Typ::Kettn, Typ::Zoi)
                            | (Typ::Kettn, Typ::Kommazoi)
                            | (Typ::Zoi, Typ::Kettn)
                            | (Typ::Kommazoi, Typ::Kettn)
                            | (Typ::Jona, Typ::Kettn)
                            | (Typ::Zoi, Typ::Byte)
                            | (Typ::Zoi, Typ::Zoi32)
                            | (Typ::Kommazoi, Typ::Kommazoi32)
                            | (Typ::Kommazoi32, Typ::Kettn)
                            // FEHLA("..."): Ein Fehler ist ein Text mit der Meldung.
                            | (Typ::Kettn, Typ::Fehla)
                            | (Typ::Fehla, Typ::Kettn)
                    );
                if von == Typ::Fehler {
                    Typ::Fehler
                } else if erlaubt {
                    ziel
                } else {
                    let meldung = format!(
                        "Aus {} kaun i {} mochn.",
                        self.typ_name(von).replacen("a ", "ana ", 1),
                        self.typ_name(ziel).replacen("a ", "ka ", 1)
                    );
                    self.melde(pos, meldung);
                    Typ::Fehler
                }
            }
            AusdruckArt::Feld { objekt, name, nummer } => {
                let objekt_typ = self.ausdruck(objekt);
                if objekt_typ == Typ::Fehler {
                    Typ::Fehler
                } else if let Some(klasse) = self.typen.klasse(objekt_typ).cloned() {
                    match klasse.felder.iter().position(|feld| feld.name == *name) {
                        Some(stelle) => {
                            *nummer = stelle;
                            let feld = &klasse.felder[stelle];
                            if feld.gheim && !self.darf_geheimes(feld.klasse) {
                                let meldung = format!(
                                    "Des Föd '{name}' is {}: Do kumman nur de Methodn von '{}' söwa dazua.",
                                    self.wort(Schluessel::Private),
                                    self.typen.klassen[feld.klasse as usize].name
                                );
                                self.melde(pos, meldung);
                            }
                            schwaches_feld = feld.schwach;
                            klasse.felder[stelle].typ
                        }
                        None => {
                            let meldung = if klasse.methoden.iter().any(|m| m.name == *name) {
                                format!("'{name}' is in '{}' a Methode: Schreib {name}(...).", klasse.name)
                            } else if klasse.felder.is_empty() {
                                format!("A Föd '{name}' gibt's in '{}' ned, de hot gor kane Föda.", klasse.name)
                            } else {
                                let namen: Vec<&str> = klasse.felder.iter().map(|f| f.name.as_str()).collect();
                                format!("A Föd '{name}' gibt's in '{}' ned. Es gibt: {}.", klasse.name, namen.join(", "))
                            };
                            self.melde(pos, meldung);
                            Typ::Fehler
                        }
                    }
                } else if let Some(struktur) = self.typen.struktur(objekt_typ).cloned() {
                    match struktur.felder.iter().position(|(feld, _)| feld == name) {
                        Some(stelle) => {
                            *nummer = stelle;
                            struktur.felder[stelle].1
                        }
                        None => {
                            let namen: Vec<&str> = struktur.felder.iter().map(|(feld, _)| feld.as_str()).collect();
                            let meldung = if namen.is_empty() {
                                format!("A Föd '{name}' gibt's in '{}' ned, de hot gor kane Föda.", struktur.name)
                            } else {
                                format!(
                                    "A Föd '{name}' gibt's in '{}' ned. Es gibt: {}.",
                                    struktur.name,
                                    namen.join(", ")
                                )
                            };
                            self.melde(pos, meldung);
                            Typ::Fehler
                        }
                    }
                } else if objekt_typ == Typ::Fehla {
                    // Ein Fehler hat genau ein Feld: seine Meldung.
                    if name == "meldung" {
                        *nummer = 0;
                        Typ::Kettn
                    } else {
                        let meldung = format!(
                            "A {} hot nur des Föd 'meldung', a Föd '{name}' gibt's do ned.",
                            self.wort(Schluessel::Error)
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                } else {
                    let meldung = self.nix_hinweis(objekt, objekt_typ).unwrap_or_else(|| {
                        format!("{} hot kane Föda.", self.typ_name(objekt_typ).replacen("a ", "A ", 1))
                    });
                    self.melde(pos, meldung);
                    Typ::Fehler
                }
            }
            AusdruckArt::Stelle { liste, index } => {
                let listen_typ = self.ausdruck(liste);
                let index_typ = self.ausdruck(index);
                let index_typ =
                    if self.typen.verzeichnis(listen_typ).is_none() { breit_machen(index, index_typ) } else { index_typ };
                if let Some((k, w)) = self.typen.verzeichnis(listen_typ) {
                    // verzeichnis[schlüssel]: der Wert, oder NIX, wenn es den Schlüssel nicht gibt.
                    if index_typ != Typ::Fehler && !self.anpassen(index, k) {
                        let meldung = format!(
                            "Da Schlissl von dem {} is {}, des do is oba {}.",
                            self.wort(Schluessel::Map),
                            self.typ_name(k),
                            self.typ_name(index_typ)
                        );
                        self.melde(index.pos, meldung);
                    }
                    self.typen.vielleicht_von(w)
                } else if index_typ != Typ::Zoi && index_typ != Typ::Fehler {
                    let meldung = format!(
                        "De Stö in ana {} muass {} sei, des do is oba {}.",
                        self.wort(Schluessel::List),
                        self.typ_name(Typ::Zoi),
                        self.typ_name(index_typ)
                    );
                    self.melde(index.pos, meldung);
                    Typ::Fehler
                } else if listen_typ == Typ::Fehler || !self.fertig_verlangt(liste) {
                    Typ::Fehler
                } else if let Some(element) = self.typen.element(listen_typ) {
                    element
                } else {
                    let mut meldung = format!(
                        "Mit [...] kummt ma nur in a {} eine, des do is oba {}.",
                        self.wort(Schluessel::List),
                        self.typ_name(listen_typ)
                    );
                    if listen_typ == Typ::Kettn {
                        meldung.push_str(&format!(" Fia Texte gibt's {}.", self.wort(Schluessel::Substring)));
                    }
                    self.melde(pos, meldung);
                    Typ::Fehler
                }
            }
            AusdruckArt::ListenWert { elemente } => self.listen_wert(elemente),
            AusdruckArt::Bau { struktur, .. } => Typ::Struktur(*struktur),
            AusdruckArt::Neu { klasse, .. } => Typ::Klasse(*klasse),
            AusdruckArt::Selbst { id } => match self.hol_selbst(self.lambdas.len()) {
                Some((klasse, selbst_id)) => {
                    *id = selbst_id;
                    Typ::Klasse(klasse)
                }
                None => {
                    let meldung = format!("{} gibt's nur in ana Methode.", self.wort(Schluessel::This));
                    self.melde(pos, meldung);
                    Typ::Fehler
                }
            },
            AusdruckArt::Methode { objekt, name, argumente, nummer } => {
                let mut objekt_typ = self.ausdruck(objekt);
                // Gibt es von der Methode mehrere Fassungen, entscheiden die Typen der Werte
                // (die sind danach schon geprüft).
                let gewaehlt = self.methoden_fassung(objekt_typ, name, argumente, pos);
                let name = name.clone();
                let geordnet = gewaehlt != Some(false) && self.ordne_methode(objekt_typ, &name, argumente, pos);
                let typen: Vec<Typ> = argumente
                    .iter_mut()
                    .map(|a| if gewaehlt.is_some() && !matches!(a.art, AusdruckArt::Vorgabe { .. }) { a.typ } else { self.ausdruck(a) })
                    .collect();
                if !geordnet {
                    objekt_typ = Typ::Fehler;
                }
                if let Some(meldung) = self.nix_hinweis(objekt, objekt_typ) {
                    self.melde(pos, meldung);
                    objekt_typ = Typ::Fehler;
                }
                // Keine Methode, aber ein Feld, in dem eine Funktion steckt: die wird aufgerufen.
                if let Some(klasse) = self.typen.klasse(objekt_typ)
                    && !klasse.methoden.iter().any(|m| m.name == name)
                    && let Some(stelle) = klasse.felder.iter().position(|f| f.name == name)
                    && matches!(klasse.felder[stelle].typ, Typ::Funktion(_))
                {
                    feld_aufruf = Some((stelle, klasse.felder[stelle].typ));
                }
                if let Some(struktur) = self.typen.struktur(objekt_typ)
                    && let Some(stelle) = struktur.felder.iter().position(|(feld, _)| *feld == name)
                    && matches!(struktur.felder[stelle].1, Typ::Funktion(_))
                {
                    feld_aufruf = Some((stelle, struktur.felder[stelle].1));
                }
                if feld_aufruf.is_some() {
                    objekt_typ = Typ::Fehler;
                }
                match self.methode(objekt_typ, &name, argumente, &typen, pos) {
                    Some((stelle, rueckgabe)) => {
                        *nummer = stelle;
                        rueckgabe
                    }
                    None => Typ::Fehler,
                }
            }
            AusdruckArt::ElternAufruf { name, argumente, klasse } => {
                let eltern = self.selbst.and_then(|(klasse, _)| self.typen.klassen[klasse as usize].eltern);
                let gewaehlt = eltern.and_then(|eltern| self.methoden_fassung(Typ::Klasse(eltern), name, argumente, pos));
                let name = name.clone();
                let geordnet = gewaehlt != Some(false)
                    && eltern.is_none_or(|eltern| self.ordne_methode(Typ::Klasse(eltern), &name, argumente, pos));
                match self.eltern_aufruf(&name, argumente, gewaehlt.is_some(), pos).filter(|_| geordnet) {
                    Some((in_klasse, rueckgabe)) => {
                        *klasse = in_klasse;
                        rueckgabe
                    }
                    None => Typ::Fehler,
                }
            }
            AusdruckArt::Nix => Typ::NixWert,
            // Die drei entstehen erst hier; ein zweites Mal kommt niemand vorbei.
            AusdruckArt::IstNix { .. } => Typ::Jona,
            AusdruckArt::Sicher { .. } | AusdruckArt::FunktionsWert { .. } => ausdruck.typ,
            AusdruckArt::Lambda { funktion, kurz, fang, nummer } => {
                let kurz = *kurz;
                let (typ, gefangen) = self.lambda(funktion, kurz, pos);
                *fang = gefangen;
                *nummer = self.naechste_lambda;
                self.naechste_lambda += 1;
                typ
            }
            AusdruckArt::WertAufruf { funktion, argumente } => {
                let f_typ = self.ausdruck(funktion);
                let typen: Vec<Typ> = argumente.iter_mut().map(|a| self.ausdruck(a)).collect();
                self.wert_aufruf(funktion, f_typ, argumente, &typen, pos)
            }
            AusdruckArt::Erzeug { .. } | AusdruckArt::Benannt { .. } | AusdruckArt::Vorgabe { .. } | AusdruckArt::Tupel { .. } => {
                unreachable!("oben erledigt")
            }
            AusdruckArt::Nebenbei { aufruf } => {
                let wort = self.wort(Schluessel::Spawn).to_string();
                let typ = self.ausdruck(aufruf);
                // Nach der Prüfung ist es nur dann noch ein Aufruf, wenn eine Funktion mit Namen gemeint war.
                let AusdruckArt::Aufruf { name, argumente } = &aufruf.art else {
                    if typ != Typ::Fehler {
                        let meldung = format!(
                            "Hinta {wort} ghört da Aufruf von ana {f} mit Nom, zum Beispü: {wort} rechne(1, 2). A Methode oda a {f} ohne Nom geht ned: An dena hängan Werte, de daun zwa Threads ghörn tatn.",
                            f = self.wort(Schluessel::Function)
                        );
                        self.melde(pos, meldung);
                    }
                    return Typ::Fehler;
                };
                let name = name.clone();
                let stellen: Vec<(Typ, Position)> = argumente.iter().map(|a| (a.typ, a.pos)).collect();
                if typ == Typ::Fehler {
                    return Typ::Fehler;
                }
                // Was die Funktion mitbekommt, wird für den neuen Thread kopiert.
                let parameter = self.signaturen.get(&name).map(|s| s.parameter.clone()).unwrap_or_default();
                let mut gut = true;
                for (ziel, (_, wo)) in parameter.into_iter().zip(stellen) {
                    gut &= !self.schick_verlangt(ziel, wo, &format!("{wort} {}", crate::treiber::ohne_marken(&name)));
                }
                if !gut {
                    return Typ::Fehler;
                }
                match self.aufgab_vorlage() {
                    Some(vorlage) => self.struktur_fassung(&vorlage, vec![typ], pos),
                    None => {
                        let meldung = format!(
                            "Fia {wort} brauchst de Bibliothek dazua. Schreib gaunz obn in de Datei: {} nebnbei {}",
                            self.wort(Schluessel::Import),
                            self.wort(Schluessel::Oida)
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                }
            }
            AusdruckArt::WartAuf { aufgabe } => {
                let typ = self.ausdruck(aufgabe);
                match self.aufgab_ergebnis(typ) {
                    Some(ergebnis) => ergebnis,
                    None if typ == Typ::Fehler => Typ::Fehler,
                    None => {
                        let meldung = format!(
                            "{} wü a Aufgab hom (des, wos {} zruckgibt), do steht oba {}.",
                            self.wort(Schluessel::Await),
                            self.wort(Schluessel::Spawn),
                            self.typ_name(typ)
                        );
                        self.melde(aufgabe.pos, meldung);
                        Typ::Fehler
                    }
                }
            }
            AusdruckArt::OdaHoid { links, rechts } => {
                let mut l = self.ausdruck(links);
                if matches!(links.art, AusdruckArt::Sicher { .. }) {
                    sicher_auspacken(links);
                    l = links.typ;
                }
                let r = self.ausdruck(rechts);
                // liste[i] ODA HOID ersatz und a / b ODA HOID ersatz (ganze Zahlen): Was sonst das
                // Programm abbricht (die Stelle gibt es nicht, durch 0 geteilt), ergibt den Ersatz.
                let rettet = match &links.art {
                    AusdruckArt::Stelle { liste, .. } => {
                        self.typen.verzeichnis(liste.typ).is_none() && self.typen.element(liste.typ).is_some()
                    }
                    AusdruckArt::Binaer { op: BinaerOp::Durch | BinaerOp::Rest, .. } => l == Typ::Zoi,
                    _ => false,
                };
                let ziel = match l {
                    Typ::Fehler => Typ::Fehler,
                    Typ::Vielleicht { .. } => self.typen.innen(l).unwrap_or(Typ::Fehler),
                    _ if rettet && !matches!(l, Typ::Ergebnis(_)) => l,
                    Typ::Ergebnis(_) if self.typen.wert_von(l) != Some(Typ::Nix) => {
                        self.typen.wert_von(l).unwrap_or(Typ::Fehler)
                    }
                    Typ::Ergebnis(_) => {
                        let meldung = format!(
                            "Do kummt ka Wert zruck, fia den ma an Ersotz bräucht. Nimm {} ... {}.",
                            self.wort(Schluessel::Try),
                            self.wort(Schluessel::Catch)
                        );
                        self.melde(links.pos, meldung);
                        Typ::Fehler
                    }
                    _ => {
                        let meldung = format!(
                            "Vua {} ghört wos, des {} oda a {} sei kunnt, a Stö in ana {} (liste[i]) oda a Teilung \
                             vo gaunze Zoin (a / b). Des do is oba {}.",
                            self.wort(Schluessel::OrElse),
                            self.wort(Schluessel::Null),
                            self.wort(Schluessel::Error),
                            self.wort(Schluessel::List),
                            self.typ_name(l)
                        );
                        self.melde(links.pos, meldung);
                        Typ::Fehler
                    }
                };
                if ziel == Typ::Fehler || r == Typ::Fehler {
                    Typ::Fehler
                } else if !self.anpassen(rechts, ziel) {
                    let meldung = format!(
                        "Noch {} brauch i {}, des do is oba {}.",
                        self.wort(Schluessel::OrElse),
                        self.typ_name(ziel),
                        self.typ_name(r)
                    );
                    self.melde(rechts.pos, meldung);
                    Typ::Fehler
                } else {
                    ziel
                }
            }
            AusdruckArt::AusJson { angabe, text } => {
                let angabe = angabe.clone();
                let (text_typ, text_pos) = (self.ausdruck(text), text.pos);
                let ziel = self.typ_aus(&angabe);
                if text_typ != Typ::Kettn && text_typ != Typ::Fehler {
                    let meldung = format!(
                        "'{}' wü in da Klammer {}, du gibst eam {}.",
                        self.wort(Schluessel::FromJson),
                        self.typ_name(Typ::Kettn),
                        self.typ_name(text_typ)
                    );
                    self.melde(text_pos, meldung);
                }
                if ziel == Typ::Fehler {
                    Typ::Fehler
                } else {
                    self.json_verlangt(ziel, pos);
                    self.typen.ergebnis_von(ziel)
                }
            }
            AusdruckArt::Probier { innen } => {
                let typ = self.ausdruck(innen);
                let probier = self.wort(Schluessel::Try).to_string();
                if !probier_erlaubt {
                    let meldung = format!(
                        "{probier} muass gaunz vuan stehn, zum Beispü: {} x = {probier} f() {}",
                        self.wort(Schluessel::Declare),
                        self.wort(Schluessel::Oida)
                    );
                    self.melde(pos, meldung);
                    Typ::Fehler
                } else if typ == Typ::Fehler {
                    Typ::Fehler
                } else if let Some(wert) = self.typen.wert_von(typ) {
                    let gibt_weiter = self.funktion.as_ref().is_some_and(|(_, r)| matches!(r, Typ::Ergebnis(_)));
                    if gibt_weiter {
                        wert
                    } else {
                        let meldung = format!(
                            "{probier} gibt an {f} weida. Des geht nur in ana {}, de söwa an {f} zruckgebn kaun \
                             ({} ... {} {f}). Sunst fang eam auf: {probier} ... {} ... {}",
                            self.wort(Schluessel::Function),
                            self.wort(Schluessel::Returns),
                            self.wort(Schluessel::Or),
                            self.wort(Schluessel::Catch),
                            self.wort(Schluessel::End),
                            f = self.wort(Schluessel::Error),
                        );
                        self.melde(pos, meldung);
                        Typ::Fehler
                    }
                } else {
                    let meldung = format!(
                        "{probier} braucht wos, des schiefgehn kaun (a {} mit ... {} {}), des do is oba {}.",
                        self.wort(Schluessel::Function),
                        self.wort(Schluessel::Or),
                        self.wort(Schluessel::Error),
                        self.typ_name(typ)
                    );
                    self.melde(innen.pos, meldung);
                    Typ::Fehler
                }
            }
        };
        ausdruck.typ = typ;
        if schwaches_feld {
            // Ein Feld mit SCHWOCH ist kein Platz, an dem das Objekt liegt: Was herauskommt, wird
            // jedes Mal frisch geholt (und kann inzwischen NIX sein).
            let feld = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix);
            ausdruck.art = AusdruckArt::SchwachLesen { feld: Box::new(Ausdruck { art: feld, pos, typ }) };
            return typ;
        }
        if let Some(stelle) = wert_frage {
            // Daraus wird der Vergleich der Nummer, die im Wert vorne steht.
            let AusdruckArt::FehlerIst { fehler, .. } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) else {
                unreachable!()
            };
            let welcher =
                Ausdruck { art: AusdruckArt::Feld { objekt: fehler, name: "#wert".to_string(), nummer: 0 }, pos, typ: Typ::Zoi };
            let zahl = Ausdruck { art: AusdruckArt::Zoi(stelle as i64), pos, typ: Typ::Zoi };
            ausdruck.art = AusdruckArt::Binaer { op: BinaerOp::Gleich, links: Box::new(welcher), rechts: Box::new(zahl) };
            ausdruck.typ = Typ::Jona;
            return Typ::Jona;
        }
        if let Some((intern, tausch, nein)) = zeichen_aufruf {
            // Aus der Rechnung wird der Aufruf der Funktion.
            let mut argumente = match std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) {
                AusdruckArt::Binaer { links, rechts, .. } if tausch => vec![*rechts, *links],
                AusdruckArt::Binaer { links, rechts, .. } => vec![*links, *rechts],
                AusdruckArt::Unaer { innen, .. } => vec![*innen],
                _ => unreachable!("nur bei Rechnungen gesetzt"),
            };
            let typen: Vec<Typ> = argumente.iter().map(|wert| wert.typ).collect();
            let mut typ = self.aufruf(&intern, &mut argumente, &typen, pos);
            ausdruck.art = AusdruckArt::Aufruf { name: intern, argumente };
            if nein {
                let innen = Ausdruck { art: std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix), pos, typ };
                ausdruck.art = AusdruckArt::Unaer { op: UnaerOp::Ned, innen: Box::new(innen) };
                typ = Typ::Jona;
            }
            ausdruck.typ = typ;
            return typ;
        }
        if ist_funktions_wert {
            let AusdruckArt::Variable { name, .. } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) else {
                unreachable!()
            };
            ausdruck.art = AusdruckArt::FunktionsWert { name };
            return typ;
        }
        if let Some((stelle, feld_typ)) = feld_aufruf {
            // objekt.feld(...): erst das Feld holen, dann die Funktion darin aufrufen.
            let AusdruckArt::Methode { objekt, name, mut argumente, .. } =
                std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix)
            else {
                unreachable!()
            };
            let typen: Vec<Typ> = argumente.iter().map(|a| a.typ).collect();
            let feld = Ausdruck { art: AusdruckArt::Feld { objekt, name, nummer: stelle }, pos, typ: feld_typ };
            let typ = self.wert_aufruf(&feld, feld_typ, &mut argumente, &typen, pos);
            ausdruck.art = AusdruckArt::WertAufruf { funktion: Box::new(feld), argumente };
            ausdruck.typ = typ;
            return typ;
        }
        // Ein Feld, von dem hier feststeht, dass es nicht NIX ist, zählt genauso als sein Wert.
        if matches!(ausdruck.art, AusdruckArt::Feld { .. })
            && matches!(typ, Typ::Vielleicht { .. })
            && self.feld_ist_sicher(ausdruck)
            && let Some(innen) = self.typen.innen(typ)
        {
            let alt = std::mem::replace(ausdruck, Ausdruck::neu(AusdruckArt::Nix, pos));
            *ausdruck = Ausdruck { art: AusdruckArt::Sicher { innen: Box::new(alt) }, pos, typ: innen };
            return innen;
        }
        // Eine Variable, von der hier feststeht, dass sie nicht NIX ist, zählt als ihr Wert.
        if let AusdruckArt::Variable { id, .. } = &ausdruck.art
            && self.sicher.contains(id)
            && let Some(innen) = self.typen.innen(typ)
        {
            let alt = std::mem::replace(ausdruck, Ausdruck::neu(AusdruckArt::Nix, pos));
            *ausdruck = Ausdruck { art: AusdruckArt::Sicher { innen: Box::new(alt) }, pos, typ: innen };
            return innen;
        }
        typ
    }

    /// `[a, b, c]`: Alle Elemente müssen denselben Typ haben.
    fn listen_wert(&mut self, elemente: &mut [Ausdruck]) -> Typ {
        let typen: Vec<Typ> = elemente.iter_mut().map(|e| self.ausdruck(e)).collect();
        if typen.contains(&Typ::Fehler) {
            return Typ::Fehler;
        }
        for (element, typ) in elemente.iter().zip(&typen) {
            if *typ == Typ::Nix {
                let meldung =
                    format!("Des gibt nix zruck, des kaunst in ka {} einetuan.", self.wort(Schluessel::List));
                self.melde(element.pos, meldung);
                return Typ::Fehler;
            }
        }
        // Der gemeinsame Typ: der erste, der feststeht; ZOI und KOMMAZOI gemischt ergibt KOMMAZOI.
        let Some(mut gemeinsam) = typen.iter().copied().find(|t| self.fertig(*t)) else {
            // Leer, oder nur Listen, von denen noch offen ist, was drin ist.
            return Typ::LeereListe;
        };
        if gemeinsam == Typ::Zoi && typen.contains(&Typ::Kommazoi) {
            gemeinsam = Typ::Kommazoi;
        }
        // Steht irgendwo NIX oder etwas, das NIX sein kann, darf in der ganzen Liste etwas fehlen.
        let fehlt_was = typen.iter().any(|t| matches!(t, Typ::NixWert | Typ::Vielleicht { .. }));
        if fehlt_was && !matches!(gemeinsam, Typ::Vielleicht { .. }) {
            gemeinsam = self.typen.vielleicht_von(gemeinsam);
        }
        // Objekte verschiedener Klassen: Es gilt die nächste Klasse, von der alle erben.
        for typ in &typen {
            if let (Typ::Klasse(a), Typ::Klasse(b)) = (gemeinsam, *typ) {
                let mut vorfahr = Some(a);
                while let Some(v) = vorfahr {
                    if self.typen.erbt_von(b, v) {
                        gemeinsam = Typ::Klasse(v);
                        break;
                    }
                    vorfahr = self.typen.klassen[v as usize].eltern;
                }
            }
        }
        // Objekte, die nicht verwandt sind, aber dasselbe können: Es gilt die Schnittstelle, die alle können.
        if let Typ::Klasse(a) = gemeinsam {
            let klassen: Vec<u32> = typen.iter().filter_map(|t| if let Typ::Klasse(k) = t { Some(*k) } else { None }).collect();
            if klassen.iter().any(|k| !self.typen.erbt_von(*k, a)) {
                let alle_kennan = (0..self.typen.klassen.len() as u32).find(|s| {
                    self.typen.klassen[*s as usize].schnittstelle && klassen.iter().all(|k| self.typen.erbt_von(*k, *s))
                });
                if let Some(s) = alle_kennan {
                    gemeinsam = Typ::Klasse(s);
                }
            }
        }
        for (i, element) in elemente.iter_mut().enumerate() {
            if !self.anpassen(element, gemeinsam) {
                let meldung = format!(
                    "In ana {} muass ollas vom gleichn Typ sei: do steht {}, davua oba {}.",
                    self.wort(Schluessel::List),
                    self.typ_name(typen[i]),
                    self.typ_name(gemeinsam)
                );
                self.melde(element.pos, meldung);
                return Typ::Fehler;
            }
        }
        self.typen.liste_von(gemeinsam)
    }

    /// `Punkt(1.5, 2.0)`: ein neuer Wert der Struktur, die Felder der Reihe nach.
    fn bau(&mut self, ausdruck: &mut Ausdruck, nummer: u32, geprueft: Option<Vec<Typ>>) -> Typ {
        let AusdruckArt::Aufruf { name, argumente } = &mut ausdruck.art else { unreachable!() };
        let name = name.clone();
        let mut argumente = std::mem::take(argumente);
        // Eine Aufzählung hat genau ihre Werte; bauen lässt sich keiner.
        let werte = self.typen.strukturen[nummer as usize].werte.clone();
        if !werte.is_empty() {
            let alle: Vec<String> = werte.iter().map(|wert| format!("{name}.{wert}")).collect();
            let meldung = format!(
                "'{name}' is a {}, do gibt's nix zum Baun. Nimm an von ihre Werte: {}.",
                self.wort(Schluessel::Enum),
                alle.join(", ")
            );
            self.melde(ausdruck.pos, meldung);
            ausdruck.typ = Typ::Fehler;
            return Typ::Fehler;
        }
        if geprueft.is_none() && !self.ordne_felder(Typ::Struktur(nummer), &mut argumente, ausdruck.pos) {
            ausdruck.typ = Typ::Fehler;
            return Typ::Fehler;
        }
        let typen: Vec<Typ> = match geprueft {
            Some(typen) => typen,
            None => argumente.iter_mut().map(|a| self.ausdruck(a)).collect(),
        };
        let felder = self.typen.strukturen[nummer as usize].felder.clone();
        if felder.len() != argumente.len() {
            let hat = match felder.len() {
                0 => "kane Föda".to_string(),
                1 => "a Föd".to_string(),
                n => format!("{n} Föda"),
            };
            let meldung = format!("'{name}' hot {hat}, du gibst eam {}.", anzahl(argumente.len()));
            self.melde(ausdruck.pos, meldung);
        } else {
            for (i, (argument, (feld, ziel))) in argumente.iter_mut().zip(&felder).enumerate() {
                if !self.anpassen(argument, *ziel) {
                    let meldung = format!(
                        "'{name}' wü fia des Föd '{feld}' {}, du gibst eam {}.",
                        self.typ_name(*ziel),
                        self.typ_name(typen[i])
                    );
                    self.melde(argument.pos, meldung);
                }
            }
        }
        ausdruck.art = AusdruckArt::Bau { struktur: nummer, argumente };
        ausdruck.typ = Typ::Struktur(nummer);
        ausdruck.typ
    }

    fn binaer(
        &mut self,
        op: BinaerOp,
        links: &mut Ausdruck,
        rechts: &mut Ausdruck,
        l: Typ,
        r: Typ,
        pos: Position,
    ) -> Typ {
        if l == Typ::Fehler || r == Typ::Fehler {
            return Typ::Fehler;
        }
        // `liste == []`: Die leere Liste nimmt den Typ der Liste an, mit der sie verglichen wird.
        let (l, r) = if !matches!(op, BinaerOp::Gleich | BinaerOp::Ungleich) {
            (l, r)
        } else if l == Typ::LeereListe && matches!(r, Typ::Liste(_)) && self.anpassen(links, r) {
            (r, r)
        } else if r == Typ::LeereListe && matches!(l, Typ::Liste(_)) && self.anpassen(rechts, l) {
            (l, l)
        } else if l != r && matches!((l, r), (Typ::Liste(_), Typ::Liste(_))) && self.anpassen(rechts, l) {
            // Eine hingeschriebene Liste passt sich an: bytes == [1, 2, 3] bei einer LISTN VON BYTE.
            (l, l)
        } else if l != r && matches!((l, r), (Typ::Liste(_), Typ::Liste(_))) && self.anpassen(links, r) {
            (r, r)
        } else {
            (l, r)
        };
        // Zwei Objekte vergleichen heißt fragen: Ist es dasselbe Objekt?
        // Das geht auch, wenn eines davon NIX sein kann.
        let kern = |t: Typ| self.typen.innen(t).unwrap_or(t);
        if let (Typ::Klasse(a), Typ::Klasse(b)) = (kern(l), kern(r))
            && matches!(op, BinaerOp::Gleich | BinaerOp::Ungleich)
            && (self.typen.erbt_von(a, b) || self.typen.erbt_von(b, a))
        {
            return Typ::Jona;
        }
        // Zwei Strukturen, Listen oder Verzeichnisse sind gleich, wenn alles darin gleich ist.
        if matches!(op, BinaerOp::Gleich | BinaerOp::Ungleich)
            && l == r
            && matches!(l, Typ::Struktur(_) | Typ::Liste(_) | Typ::Verzeichnis(_))
        {
            let Some(hindernis) = self.gleich_hindernis(l, &mut Vec::new()) else { return Typ::Jona };
            let meldung = format!(
                "{} {} {}? Des geht ned, weu do {} drinsteckt, und des kaun ma ned vergleichn.",
                self.typ_name(l).replacen("a ", "A ", 1),
                op.zeichen(),
                self.typ_name(r),
                self.typ_name(hindernis)
            );
            self.melde(pos, meldung);
            return Typ::Fehler;
        }
        if let Some(typ) = binaer_ergebnis(op, l, r) {
            // Zwei Zahlen: trifft ZOI auf KOMMAZOI, wird mit KOMMAZOI gerechnet.
            let zahl = |t: Typ| t == Typ::Zoi || t == Typ::Kommazoi;
            if zahl(l) && zahl(r) && (l == Typ::Kommazoi || r == Typ::Kommazoi) {
                self.anpassen(links, Typ::Kommazoi);
                self.anpassen(rechts, Typ::Kommazoi);
            }
            return typ;
        }

        let zeichen = match op {
            BinaerOp::Und => self.wort(Schluessel::And).to_string(),
            BinaerOp::Oda => self.wort(Schluessel::Or).to_string(),
            _ => op.zeichen().to_string(),
        };
        let mut meldung = format!(
            "{} {zeichen} {}? Des geht si ned aus.",
            self.typ_name(l).replacen("a ", "A ", 1),
            self.typ_name(r)
        );
        let text_und_wert = (l == Typ::Kettn) != (r == Typ::Kettn) && l != Typ::Nix && r != Typ::Nix;
        if op == BinaerOp::Plus && text_und_wert {
            meldung.push_str(&format!(" Nimm {}(...) zum Umwandln.", self.wort(Schluessel::Text)));
        }
        if matches!(l, Typ::Vielleicht { .. }) || matches!(r, Typ::Vielleicht { .. }) {
            meldung.push_str(&format!(
                " Wos {nix} sei kunnt, muasst z'erst nochschaun ({} x != {nix} {} ...) oda mit {} an Ersotz augebn.",
                self.wort(Schluessel::If),
                self.wort(Schluessel::Then),
                self.wort(Schluessel::OrElse),
                nix = self.wort(Schluessel::Null)
            ));
        }
        if matches!(l, Typ::Ergebnis(_)) || matches!(r, Typ::Ergebnis(_)) {
            meldung.push_str(&format!(
                " Do kunnt a {} drin sei: Nimm z'erst {} oda {}.",
                self.wort(Schluessel::Error),
                self.wort(Schluessel::Try),
                self.wort(Schluessel::OrElse)
            ));
        }
        self.melde(pos, meldung);
        Typ::Fehler
    }

    /// Prüft den Aufruf einer eingebauten Funktion und sucht die passende Fassung.
    fn eingebaut(&mut self, funktion: Eingebaut, argumente: &mut [Ausdruck], pos: Position) -> Typ {
        let typen: Vec<Typ> = argumente.iter_mut().map(|a| self.ausdruck(a)).collect();
        if typen.contains(&Typ::Fehler) {
            return Typ::Fehler;
        }
        let name = self.wort(wort_von(funktion)).to_string();
        // Die Funktionen für Listen: Ihr Typ hängt davon ab, was in der Liste ist.
        match funktion {
            Eingebaut::Dazu | Eingebaut::Raus => return self.listen_funktion(funktion, &name, argumente, &typen, pos),
            Eingebaut::Laenge if typen.len() == 1 && matches!(typen[0], Typ::Verzeichnis(_)) => return Typ::Zoi,
            Eingebaut::Laenge if typen.len() == 1 && matches!(typen[0], Typ::Liste(_) | Typ::LeereListe) => {
                self.fertig_verlangt(&argumente[0]);
                return Typ::Zoi;
            }
            // ZOI AUS(text), KOMMAZOI AUS(text): die Zahl oder ein Fehler.
            Eingebaut::ZoiAus | Eingebaut::KommazoiAus => {
                if typen.len() != 1 {
                    let meldung = format!("'{name}' wü an Wert hom, du gibst eam {}.", anzahl(typen.len()));
                    self.melde(pos, meldung);
                } else if typen[0] != Typ::Kettn {
                    let meldung = format!(
                        "'{name}' wü ois 1. Wert {}, du gibst eam {}.",
                        self.typ_name(Typ::Kettn),
                        self.typ_name(typen[0])
                    );
                    self.melde(argumente[0].pos, meldung);
                }
                let wert = if funktion == Eingebaut::ZoiAus { Typ::Zoi } else { Typ::Kommazoi };
                return self.typen.ergebnis_von(wert);
            }
            // OIS JSON(wert), OIS SCHEES JSON(wert): geht mit allem, was sich als JSON schreiben lässt.
            Eingebaut::AlsJson | Eingebaut::AlsJsonSchoen => {
                if typen.len() != 1 {
                    let meldung = format!("'{name}' wü an Wert hom, du gibst eam {}.", anzahl(typen.len()));
                    self.melde(pos, meldung);
                } else if self.fertig_verlangt(&argumente[0]) {
                    self.json_verlangt(typen[0], argumente[0].pos);
                }
                return Typ::Kettn;
            }
            _ => {}
        }
        let alle = fassungen(funktion);
        // (Ein kleiner Zahlentyp zählt hier als die Zahl, mit der gerechnet wird.)
        let passt = |von: Typ, ziel: Typ| {
            let von = von.breit().unwrap_or(von);
            von == ziel || (von == Typ::Zoi && ziel == Typ::Kommazoi)
        };

        let mit_anzahl: Vec<&(&[Typ], Typ)> = alle.iter().filter(|(p, _)| p.len() == typen.len()).collect();
        if mit_anzahl.is_empty() {
            // "kan oda an Wert", "2 oda 3 Werte"
            let mut anzahlen: Vec<usize> = alle.iter().map(|(p, _)| p.len()).collect();
            anzahlen.dedup();
            let woerter: Vec<String> = anzahlen
                .iter()
                .map(|n| match n {
                    0 => "kan".to_string(),
                    1 => "an".to_string(),
                    n => n.to_string(),
                })
                .collect();
            let einheit = if anzahlen.last() == Some(&1) { "Wert" } else { "Werte" };
            let meldung = format!(
                "'{name}' wü {} {einheit} hom, du gibst eam {}.",
                woerter.join(" oda "),
                anzahl(typen.len())
            );
            self.melde(pos, meldung);
            return alle[0].1;
        }
        let gefunden =
            mit_anzahl.iter().find(|(parameter, _)| parameter.iter().zip(&typen).all(|(ziel, von)| passt(*von, *ziel)));
        if let Some((parameter, ergebnis)) = gefunden {
            for (argument, ziel) in argumente.iter_mut().zip(parameter.iter()) {
                self.anpassen(argument, *ziel);
            }
            return *ergebnis;
        }
        // Keine Fassung passt: den ersten falschen Wert melden.
        let (parameter, ergebnis) = mit_anzahl[0];
        for (i, (ziel, von)) in parameter.iter().zip(&typen).enumerate() {
            if !passt(*von, *ziel) {
                let meldung = format!(
                    "'{name}' wü ois {}. Wert {}, du gibst eam {}.",
                    i + 1,
                    self.typ_name(*ziel),
                    self.typ_name(*von)
                );
                self.melde(argumente[i].pos, meldung);
                break;
            }
        }
        *ergebnis
    }

    /// `HAU EINE(liste, wert)` und `HAU AUSSE(liste, stelle)`.
    fn listen_funktion(
        &mut self,
        funktion: Eingebaut,
        name: &str,
        argumente: &mut [Ausdruck],
        typen: &[Typ],
        pos: Position,
    ) -> Typ {
        if argumente.len() != 2 {
            let meldung = format!("'{name}' wü 2 Werte hom, du gibst eam {}.", anzahl(argumente.len()));
            self.melde(pos, meldung);
            return Typ::Nix;
        }
        if !self.fertig_verlangt(&argumente[0]) {
            return Typ::Nix;
        }
        // HAU AUSSE(verzeichnis, schlüssel): den Eintrag entfernen (fehlt er, passiert nichts).
        if funktion == Eingebaut::Raus
            && let Some((k, _)) = self.typen.verzeichnis(typen[0])
        {
            if !self.anpassen(&mut argumente[1], k) {
                let meldung = format!(
                    "Da Schlissl von dem {} is {}, des do is oba {}.",
                    self.wort(Schluessel::Map),
                    self.typ_name(k),
                    self.typ_name(typen[1])
                );
                self.melde(argumente[1].pos, meldung);
            }
            return Typ::Nix;
        }
        let Some(element) = self.typen.element(typen[0]) else {
            let meldung = format!(
                "'{name}' wü ois 1. Wert a {}, du gibst eam {}.",
                self.wort(Schluessel::List),
                self.typ_name(typen[0])
            );
            self.melde(argumente[0].pos, meldung);
            return Typ::Nix;
        };
        if funktion == Eingebaut::Dazu {
            if !self.anpassen(&mut argumente[1], element) {
                let meldung = format!(
                    "In de {} ghört {} eine, du gibst oba {} her.",
                    self.wort(Schluessel::List),
                    self.typ_name(element),
                    self.typ_name(typen[1])
                );
                self.melde(argumente[1].pos, meldung);
            }
        } else if typen[1] != Typ::Zoi {
            let meldung = format!(
                "De Stö in ana {} muass {} sei, des do is oba {}.",
                self.wort(Schluessel::List),
                self.typ_name(Typ::Zoi),
                self.typ_name(typen[1])
            );
            self.melde(argumente[1].pos, meldung);
        }
        Typ::Nix
    }

    fn aufruf(&mut self, name: &str, argumente: &mut [Ausdruck], typen: &[Typ], pos: Position) -> Typ {
        let Some(signatur) = self.signaturen.get(name) else {
            let meldung = match self.wb.festes_wort(name) {
                Some(schluessel) => format!("Des haaßt {}, ned {}!", self.wort(schluessel), name),
                None => format!("De {} '{name}' kenn i ned.{}", self.wort(Schluessel::Function), self.hinweis(name)),
            };
            self.melde(pos, meldung);
            return Typ::Fehler;
        };
        let parameter = signatur.parameter.clone();
        let rueckgabe = signatur.rueckgabe;
        if parameter.len() != argumente.len() {
            let meldung = format!(
                "'{name}' wü {} hom, du gibst eam {}.",
                anzahl(parameter.len()),
                anzahl(argumente.len())
            );
            self.melde(pos, meldung);
            return rueckgabe;
        }
        for (i, (argument, ziel)) in argumente.iter_mut().zip(parameter).enumerate() {
            if !self.anpassen(argument, ziel) {
                let meldung = format!(
                    "'{name}' wü ois {}. Wert {}, du gibst eam {}.",
                    i + 1,
                    self.typ_name(ziel),
                    self.typ_name(typen[i])
                );
                self.melde(argument.pos, meldung);
            }
        }
        rueckgabe
    }
}

impl Pruefer<'_> {
    /// Der Kopf einer Funktion aus einer C-Bibliothek: Welche Typen dastehen dürfen und wie die
    /// Werte dorthin reisen. Trägt die Typen der Parameter, die Rückgabe und `c_typen` ein.
    fn c_kopf(&mut self, f: &mut Funktion) {
        let zoi32 = format!("{}32", self.wort(Schluessel::Int));
        let kommazoi32 = format!("{}32", self.wort(Schluessel::Float));
        let mut gut = true;
        let mut c_typen = Vec::new();
        let mut einer = |angabe: &TypAngabe, rueckgabe: bool| -> Option<(Typ, CTyp)> {
            match angabe {
                TypAngabe::Einfach(Typ::Zoi) => Some((Typ::Zoi, CTyp::I64)),
                TypAngabe::Einfach(Typ::Kommazoi) => Some((Typ::Kommazoi, CTyp::F64)),
                TypAngabe::Einfach(Typ::Jona) => Some((Typ::Jona, CTyp::Bool)),
                TypAngabe::Einfach(Typ::Kettn) => Some((Typ::Kettn, CTyp::Text)),
                TypAngabe::Name { name, .. } if *name == zoi32 => Some((Typ::Zoi, CTyp::I32)),
                TypAngabe::Name { name, .. } if *name == kommazoi32 => Some((Typ::Kommazoi, CTyp::F32)),
                TypAngabe::Name { name, .. } if name == "ZEIGA" => Some((Typ::Zoi, CTyp::Zeiger)),
                TypAngabe::Vielleicht { innen, .. } if rueckgabe && **innen == TypAngabe::Einfach(Typ::Kettn) => None,
                _ => {
                    gut = false;
                    Some((Typ::Fehler, CTyp::I64))
                }
            }
        };
        for parameter in &mut f.parameter {
            let (typ, c) = einer(&parameter.angabe, false).unwrap_or((Typ::Fehler, CTyp::I64));
            parameter.typ = typ;
            c_typen.push(c);
        }
        let rueckgabe = match &f.rueckgabe_angabe {
            None => Some((Typ::Nix, CTyp::Nix)),
            Some(angabe) => einer(angabe, true),
        };
        match rueckgabe {
            Some((typ, c)) => {
                f.rueckgabe = typ;
                c_typen.push(c);
            }
            // VIELLEICHT KETTN: Den Typ gibt es schon, er muss nur nachgeschlagen werden.
            None => {
                f.rueckgabe = f.rueckgabe_angabe.as_ref().map_or(Typ::Nix, |angabe| self.typ_aus(angabe));
                c_typen.push(CTyp::TextVielleicht);
            }
        }
        f.c_typen = Some(c_typen);
        let extern_wort = self.wort(Schluessel::Extern).to_string();
        if !gut {
            let meldung = format!(
                "Zu ana C-Funktion ({extern_wort}) gehn nur {zoi}, {zoi32}, {komma}, {kommazoi32}, {jona}, {kettn} und ZEIGA (a Adress, in OIDA a {zoi}); zruck a no {vielleicht} {kettn}.",
                zoi = self.wort(Schluessel::Int),
                komma = self.wort(Schluessel::Float),
                jona = self.wort(Schluessel::Boolean),
                kettn = self.wort(Schluessel::Text),
                vielleicht = self.wort(Schluessel::Maybe),
            );
            self.melde(f.pos, meldung);
        }
        if !f.typ_parameter.is_empty() {
            let meldung = format!("A C-Funktion ({extern_wort}) kaun ka Vurlog sei: In C steht da Typ fest.");
            self.melde(f.pos, meldung);
            f.typ_parameter.clear();
        }
        let symbol = f.aussen.as_deref().unwrap_or_default();
        let name_gut = symbol.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && symbol.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !name_gut {
            self.melde(f.pos, format!("\"{symbol}\" kaun ka Nom von ana C-Funktion sei: Do gehn nur Buchstobn, Ziffern und _."));
            f.aussen = Some("oida_kaputt".to_string());
        } else if symbol.starts_with("oida_") {
            self.melde(f.pos, format!("\"{symbol}\": Nomen, de mit oida_ aufaungan, ghörn da Laufzeit von OIDA."));
        }
    }
}

impl Pruefer<'_> {
    /// Der Typ eines Tupels aus diesen Typen. Im Speicher ist es eine Struktur ohne eigenen Namen;
    /// zu denselben Typen gehört immer dieselbe.
    fn tupel_typ(&mut self, teile: Vec<Typ>) -> Typ {
        if teile.contains(&Typ::Fehler) {
            return Typ::Fehler;
        }
        if let Some(nummer) = self.tupel.get(&teile) {
            return Typ::Struktur(*nummer);
        }
        let namen: Vec<String> = teile.iter().map(|t| self.typ_wort(*t)).collect();
        let nummer = self.typen.strukturen.len() as u32;
        self.typen.strukturen.push(StrukturInfo {
            name: format!("({})", namen.join(", ")),
            felder: teile.iter().enumerate().map(|(i, t)| (i.to_string(), *t)).collect(),
            tupel: true,
            ..StrukturInfo::default()
        });
        self.tupel.insert(teile, nummer);
        Typ::Struktur(nummer)
    }

    /// Die Typen der Werte eines Tupels, wenn `typ` eines ist.
    fn tupel_teile(&self, typ: Typ) -> Option<Vec<Typ>> {
        let s = self.typen.struktur(typ).filter(|s| s.tupel)?;
        Some(s.felder.iter().map(|(_, t)| *t).collect())
    }

    /// `(1, "a")`: Aus dem Tupel wird ein Wert der Struktur zu seinen Typen.
    fn tupel(&mut self, ausdruck: &mut Ausdruck) -> Typ {
        let AusdruckArt::Tupel { mut teile } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) else { unreachable!() };
        let typen: Vec<Typ> = teile.iter_mut().map(|t| self.ausdruck(t)).collect();
        ausdruck.typ = Typ::Fehler;
        let mut gut = !typen.contains(&Typ::Fehler);
        for (teil, typ) in teile.iter().zip(&typen) {
            match typ {
                Typ::Nix => {
                    self.melde(teil.pos, "Des gibt nix zruck, des kaunst in ka Tupel einetuan.");
                    gut = false;
                }
                Typ::NixWert | Typ::LeereListe => {
                    let was = if *typ == Typ::NixWert { self.wort(Schluessel::Null).to_string() } else { "[]".to_string() };
                    let meldung = format!(
                        "Bei {was} steht da Typ ned fest, so kaun des ned in a Tupel. Leg den Wert vorher in a Variable mit Typ: {} x {} ... = {was} {}",
                        self.wort(Schluessel::Declare),
                        if *typ == Typ::NixWert { self.wort(Schluessel::Maybe) } else { self.wort(Schluessel::List) },
                        self.wort(Schluessel::Oida)
                    );
                    self.melde(teil.pos, meldung);
                    gut = false;
                }
                _ => {}
            }
        }
        if !gut {
            return Typ::Fehler;
        }
        let typ = self.tupel_typ(typen);
        let Typ::Struktur(struktur) = typ else { return Typ::Fehler };
        ausdruck.art = AusdruckArt::Bau { struktur, argumente: teile };
        ausdruck.typ = typ;
        typ
    }

    /// `SOG AU (a, b) = wert OIDA` und `(a, b) = wert OIDA`: Der Wert kommt in eine eigene
    /// Variable, dann bekommt jedes Ziel seinen Teil. So gelten für jedes Ziel dieselben Regeln
    /// wie bei einer einzelnen Deklaration oder Zuweisung.
    fn zerlegen(&mut self, anweisung: &mut Anweisung) {
        let pos = anweisung.pos;
        let alt = std::mem::replace(&mut anweisung.art, AnweisungArt::Folge(Vec::new()));
        let AnweisungArt::Zerlegen { ziele, neu, wert } = alt else { unreachable!() };
        // Der Name lässt sich im Programm nicht hinschreiben und ist für jede Stelle ein anderer.
        let name = format!("#zerleg{}", self.naechste_id);
        let wert_pos = wert.pos;
        let mut erste = Anweisung { art: AnweisungArt::Deklaration { name: name.clone(), angabe: None, wert, id: 0 }, pos };
        self.anweisung(&mut erste);
        let typ = match &erste.art {
            AnweisungArt::Deklaration { wert, .. } => wert.typ,
            _ => Typ::Fehler,
        };
        let mut folge = vec![erste];
        let teile = self.tupel_teile(typ);
        match &teile {
            _ if typ == Typ::Fehler => {}
            None => {
                let meldung = format!(
                    "Zum Zerlegn brauchts a Tupel mit {} Werten, des do is {}.",
                    ziele.len(),
                    self.typ_name(typ)
                );
                self.melde(wert_pos, meldung);
            }
            Some(teile) if teile.len() != ziele.len() => {
                let meldung = format!("Des Tupel hot {} Werte, du wüst {} draus mochn.", teile.len(), ziele.len());
                self.melde(wert_pos, meldung);
            }
            Some(_) => {
                for (stelle, ziel) in ziele.into_iter().enumerate() {
                    let ziel_pos = ziel.pos;
                    let quelle = Ausdruck::neu(AusdruckArt::Variable { name: name.clone(), id: 0 }, ziel_pos);
                    let teil = Ausdruck::neu(
                        AusdruckArt::Feld { objekt: Box::new(quelle), name: stelle.to_string(), nummer: 0 },
                        ziel_pos,
                    );
                    let art = if neu {
                        let AusdruckArt::Variable { name: ziel_name, .. } = ziel.art else { unreachable!("der Parser liest nur Namen") };
                        if ziel_name == "_" {
                            continue;
                        }
                        AnweisungArt::Deklaration { name: ziel_name, angabe: None, wert: teil, id: 0 }
                    } else {
                        AnweisungArt::Zuweisung { ziel, op: None, wert: teil }
                    };
                    let mut einzeln = Anweisung { art, pos: ziel_pos };
                    self.anweisung(&mut einzeln);
                    folge.push(einzeln);
                }
            }
        }
        anweisung.art = AnweisungArt::Folge(folge);
    }
}

impl Pruefer<'_> {
    /// `Gegner.GRENZE` und `Gegner.neich(...)`: ein fester Wert oder eine Funktion, die zur
    /// Klasse gehört. Aus dem festen Wert wird sein Wert (dann kommt der Typ zurück), aus dem
    /// Aufruf ein gewöhnlicher Aufruf der Funktion `Gegner.neich` (geprüft wird er danach).
    fn klassen_teil(&mut self, ausdruck: &mut Ausdruck) -> Option<Typ> {
        let (objekt, name, aufruf) = match &ausdruck.art {
            AusdruckArt::Feld { objekt, name, .. } => (objekt, name, false),
            AusdruckArt::Methode { objekt, name, .. } => (objekt, name, true),
            _ => return None,
        };
        let AusdruckArt::Variable { name: klasse, .. } = &objekt.art else { return None };
        if self.ist_variable(klasse) || !(self.klassen_nummern.contains_key(klasse) || self.klassen_vorlagen.contains_key(klasse)) {
            return None;
        }
        let (klasse, name, pos) = (klasse.clone(), name.clone(), ausdruck.pos);
        let voll = format!("{klasse}.{name}");
        if aufruf {
            if self.signaturen.contains_key(&voll) || self.funktions_vorlagen.contains_key(&voll) || self.ueberladen.contains_key(&voll) {
                let AusdruckArt::Methode { argumente, .. } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) else {
                    unreachable!()
                };
                ausdruck.art = AusdruckArt::Aufruf { name: voll, argumente };
                return None;
            }
            let vorn = format!("{klasse}.");
            let mut gibt: Vec<&str> = self.signaturen.keys().filter_map(|n| n.strip_prefix(&vorn)).collect();
            gibt.sort_unstable();
            let dazu = if gibt.is_empty() { String::new() } else { format!(" Es gibt: {}.", gibt.join(", ")) };
            let meldung = format!(
                "'{klasse}' hot ka {} '{name}' mit {} davua.{dazu} (A Methode ruaft ma an an Objekt auf, ned an da {}.)",
                self.wort(Schluessel::Function),
                self.wort(Schluessel::Static),
                self.wort(Schluessel::Class)
            );
            self.melde(pos, meldung);
        } else if let Some(wert) = self.konstante(&voll) {
            *ausdruck = Ausdruck { pos, ..wert };
            return Some(ausdruck.typ);
        } else {
            let meldung = format!(
                "'{klasse}' hot kan festn Wert '{name}' ({} in da {}). A Föd lest ma an an Objekt, ned an da {}.",
                self.wort(Schluessel::Const),
                self.wort(Schluessel::Class),
                self.wort(Schluessel::Class)
            );
            self.melde(pos, meldung);
        }
        ausdruck.typ = Typ::Fehler;
        Some(Typ::Fehler)
    }
}

/// Die versteckte Vorlage hinter einer Variable, die eine Funktion ohne Namen ändert: ein Objekt
/// mit einem einzigen Feld. Die Variable außen und die Kopie in der Funktion zeigen auf dasselbe
/// Objekt; so sehen beide, was die andere hineinschreibt.
const ZELLE: &str = "#Zelle";
/// (Mit # davor: So kann kein Feld im Programm heißen, und Meldungen erkennen es daran.)
const ZELLEN_FELD: &str = "#wert";

fn zellen_vorlage() -> KlassenDef {
    let pos = Position::default();
    KlassenDef {
        name: ZELLE.to_string(),
        typ_parameter: vec!["T".to_string()],
        typ_bedingungen: vec![None],
        eltern: None,
        felder: vec![KlassenFeldDef {
            name: ZELLEN_FELD.to_string(),
            angabe: TypAngabe::Name { name: "T".to_string(), pos },
            standard: None,
            pos,
            gheim: false,
            schwach: false,
        }],
        methoden: Vec::new(),
        pos,
        gheim: false,
        schnittstelle: false,
        kann: Vec::new(),
        gemeinsam: Vec::new(),
        feste: Vec::new(),
    }
}

impl Pruefer<'_> {
    /// Prüft den Inhalt einer Funktion (oder des Hauptprogramms), bis feststeht, welche
    /// Variablen sich eine Funktion ohne Namen mit ihrer Umgebung teilen muss.
    ///
    /// Das zeigt sich erst beim Prüfen: wenn drinnen etwas zugewiesen wird, das von außen
    /// kommt. Dann wird der Inhalt (aus der Sicherung) noch einmal geprüft, und diesmal wird
    /// jede Variable mit so einem Namen gleich als gemeinsamer Platz angelegt.
    fn bis_geteilt_feststeht<T: Clone>(&mut self, inhalt: &mut T, mut pruefe: impl FnMut(&mut Self, &mut T)) {
        let sicherung = inhalt.clone();
        self.geteilt.clear();
        let davor = self.fehler.len();
        loop {
            self.zu_teilen.clear();
            let mitte = self.fehler.len();
            pruefe(self, inhalt);
            // Was ein früherer Durchgang an einer Stelle gemeldet hat, die auch dieser meldet, gilt in der neuen Fassung.
            let neue: Vec<Position> = self.fehler[mitte..].iter().map(|f| f.pos).collect();
            let mut stelle = 0;
            self.fehler.retain(|f| {
                stelle += 1;
                stelle <= davor || stelle > mitte || !neue.contains(&f.pos)
            });
            if self.zu_teilen.is_subset(&self.geteilt) {
                break;
            }
            let dazu: Vec<String> = self.zu_teilen.drain().collect();
            self.geteilt.extend(dazu);
            *inhalt = sicherung.clone();
        }
        self.geteilt.clear();
        self.zu_teilen.clear();
    }
}

/// Für welche Funktion ein Rechenzeichen steht, wenn es für eigene Typen festgelegt ist: ihr Name,
/// ob die Seiten dafür getauscht werden und ob das Ergebnis umgedreht wird. `a > b` ist `b < a`,
/// `a >= b` ist `NED (a < b)`, `a <= b` ist `NED (b < a)`.
fn operator_von(op: BinaerOp) -> Option<(&'static str, bool, bool)> {
    Some(match op {
        BinaerOp::Plus | BinaerOp::Minus | BinaerOp::Mal | BinaerOp::Durch | BinaerOp::Rest => (op.zeichen(), false, false),
        BinaerOp::Kleiner => ("<", false, false),
        BinaerOp::Groesser => ("<", true, false),
        BinaerOp::GroesserGleich => ("<", false, true),
        BinaerOp::KleinerGleich => ("<", true, true),
        // Aus `==` ergibt sich `!=`: das Gegenteil.
        BinaerOp::Gleich => ("==", false, false),
        BinaerOp::Ungleich => ("==", false, true),
        _ => return None,
    })
}

impl Pruefer<'_> {
    /// Eine Funktion, die wie ein Rechenzeichen heißt: Sie braucht genau die Werte, die links und
    /// rechts vom Zeichen stehen, und muss etwas zurückgeben.
    fn operator_kopf(&mut self, f: &Funktion) {
        let zeichen = f.name.clone();
        let erlaubt = if zeichen == "-" { 1..=2 } else { 2..=2 };
        let meldung = if !f.typ_parameter.is_empty() {
            Some(format!("A {} fia des Zeichn '{zeichen}' kaun ka Vurlog sei.", self.wort(Schluessel::Function)))
        } else if !erlaubt.contains(&f.parameter.len()) {
            Some(if zeichen == "-" {
                format!("'{zeichen}' braucht an Wert (des Minus davua: -a) oda zwa (a - b), ned {}.", f.parameter.len())
            } else {
                format!("'{zeichen}' braucht genau zwa Werte: den links und den rechts vom Zeichn.")
            })
        } else if f.parameter.iter().any(|p| p.vorgabe.is_some()) {
            Some(format!("Bei an Zeichn wia '{zeichen}' gibt's kane Vorgabn: Do stehn imma beide Werte do."))
        } else if zeichen == "<" && f.rueckgabe != Typ::Jona && f.rueckgabe != Typ::Fehler {
            Some(format!("'<' muass {} zruckgebn: Is da linke Wert klana?", self.typ_name(Typ::Jona)))
        } else if zeichen == "==" && f.rueckgabe != Typ::Jona && f.rueckgabe != Typ::Fehler {
            Some(format!("'==' muass {} zruckgebn: San de zwa Werte gleich?", self.typ_name(Typ::Jona)))
        } else if f.rueckgabe == Typ::Nix {
            Some(format!("'{zeichen}' muass wos zruckgebn: des Ergebnis von da Rechnung."))
        } else if f.parameter.len() == 2 && self.rechnet_selbst(&zeichen, f.parameter[0].typ, f.parameter[1].typ)
            || f.parameter.len() == 1 && matches!(f.parameter[0].typ, Typ::Zoi | Typ::Kommazoi)
        {
            Some(format!("Damit rechnet OIDA scho söwa: '{zeichen}' kaunst nur fia eigene Typen festlegn."))
        } else {
            None
        };
        if let Some(meldung) = meldung {
            self.melde(f.pos, meldung);
        }
    }

    /// Kann die Sprache mit diesen zwei Typen und diesem Zeichen selbst rechnen?
    fn rechnet_selbst(&self, zeichen: &str, links: Typ, rechts: Typ) -> bool {
        let op = match zeichen {
            "+" => BinaerOp::Plus,
            "-" => BinaerOp::Minus,
            "*" => BinaerOp::Mal,
            "/" => BinaerOp::Durch,
            "%" => BinaerOp::Rest,
            "==" => BinaerOp::Gleich,
            _ => BinaerOp::Kleiner,
        };
        binaer_ergebnis(op, links, rechts).is_some()
    }

    /// Die Fassungen einer Funktion, die zu diesen Werten passen: `ohne` der Reihe nach, `mit`
    /// unter ihrem Namen. Passt eine genau (jeder Typ stimmt), zählen nur die genauen; sonst
    /// die, bei denen sich jeder Wert anpassen lässt (ZOI zu KOMMAZOI, ein Wert zu VIELLEICHT ...).
    fn passende_fassungen(&mut self, name: &str, ohne: &[Ausdruck], mit: &[(String, Ausdruck)]) -> Vec<String> {
        let alle: Vec<String> = match self.ueberladen.get(name) {
            Some(fassungen) => fassungen.clone(),
            None if self.signaturen.contains_key(name) => vec![name.to_string()],
            None => Vec::new(),
        };
        let kandidaten: Vec<Kandidat> = alle
            .into_iter()
            .map(|intern| {
                let signatur = &self.signaturen[&intern];
                let hat_vorgabe: Vec<bool> = signatur.vorgaben.iter().map(Option::is_some).collect();
                (intern, signatur.parameter.clone(), signatur.namen.clone(), hat_vorgabe)
            })
            .collect();
        self.passende(kandidaten, ohne, mit)
    }

    /// Die Kandidaten (Name hier, Typen, Namen und "hat eine Vorgabe" je Parameter), die zu den Werten passen.
    fn passende(&mut self, kandidaten: Vec<Kandidat>, ohne: &[Ausdruck], mit: &[(String, Ausdruck)]) -> Vec<String> {
        let (mut genau, mut geht) = (Vec::new(), Vec::new());
        for (intern, parameter, namen, hat_vorgabe) in kandidaten {
            if ohne.len() + mit.len() > parameter.len() {
                continue;
            }
            let mut stellen: Vec<Option<&Ausdruck>> = vec![None; parameter.len()];
            for (stelle, wert) in ohne.iter().enumerate() {
                stellen[stelle] = Some(wert);
            }
            let mut gut = true;
            for (wie, wert) in mit {
                match namen.iter().position(|n| nackter_name(n) == wie) {
                    Some(stelle) if stellen[stelle].is_none() => stellen[stelle] = Some(wert),
                    _ => gut = false,
                }
            }
            if !gut || stellen.iter().zip(&hat_vorgabe).any(|(wert, vorgabe)| wert.is_none() && !vorgabe) {
                continue;
            }
            let paare: Vec<(&Ausdruck, Typ)> = stellen.iter().zip(&parameter).filter_map(|(wert, typ)| wert.map(|w| (w, *typ))).collect();
            if paare.iter().all(|(wert, typ)| wert.typ == *typ) {
                genau.push(intern);
            } else if paare.iter().all(|(wert, typ)| {
                let mut probe = (*wert).clone();
                self.anpassen(&mut probe, *typ)
            }) {
                geht.push(intern);
            }
        }
        if genau.is_empty() { geht } else { genau }
    }

    /// Gibt es von der Methode `name` an einem Objekt dieses Typs mehrere Fassungen, wird hier nach
    /// den Typen der Werte gewählt und `name` auf die gewählte gesetzt. `None`: Es gibt nur eine
    /// (dann ist nichts geprüft). Sonst sind die Werte geprüft, und es steht da, ob eine gefunden wurde.
    fn methoden_fassung(&mut self, objekt_typ: Typ, name: &mut String, argumente: &mut [Ausdruck], pos: Position) -> Option<bool> {
        let klasse = self.typen.klasse(objekt_typ)?;
        let fassungen: Vec<MethodenInfo> =
            klasse.methoden.iter().filter(|m| methoden_sichtbar(&m.name) == name.as_str()).cloned().collect();
        if fassungen.len() < 2 {
            return None;
        }
        let mut ohne: Vec<Ausdruck> = Vec::new();
        let mut mit: Vec<(String, Ausdruck)> = Vec::new();
        for argument in argumente.iter_mut() {
            match &mut argument.art {
                AusdruckArt::Benannt { name, wert } => {
                    self.ausdruck(wert);
                    mit.push((nackter_name(name).to_string(), (**wert).clone()));
                }
                _ => {
                    self.ausdruck(argument);
                    ohne.push(argument.clone());
                }
            }
        }
        if ohne.iter().chain(mit.iter().map(|(_, wert)| wert)).any(|wert| wert.typ == Typ::Fehler) {
            return Some(false);
        }
        let kandidaten: Vec<Kandidat> = fassungen
            .iter()
            .map(|m| {
                let (namen, vorgaben) = self.methoden_vorgaben.get(&(m.klasse, m.name.clone())).cloned().unwrap_or_default();
                (m.name.clone(), m.parameter.clone(), namen, vorgaben.iter().map(Option::is_some).collect())
            })
            .collect();
        let passend = self.passende(kandidaten, &ohne, &mit);
        if passend.len() == 1 {
            *name = passend[0].clone();
            return Some(true);
        }
        let text = |p: &Self, m: &MethodenInfo| {
            let typen: Vec<String> = m.parameter.iter().map(|t| p.typ_wort(*t)).collect();
            format!("{name}({})", typen.join(", "))
        };
        let mut gegeben: Vec<String> = ohne.iter().map(|wert| self.typ_wort(wert.typ)).collect();
        gegeben.extend(mit.iter().map(|(wie, wert)| format!("{wie}: {}", self.typ_wort(wert.typ))));
        let meldung = if passend.is_empty() {
            let alle: Vec<String> = fassungen.iter().map(|m| text(self, m)).collect();
            format!("Ka Fassung von da Methode '{name}' passt zu ({}). Es gibt: {}.", gegeben.join(", "), alle.join(", "))
        } else {
            let welche: Vec<String> = fassungen.iter().filter(|m| passend.contains(&m.name)).map(|m| text(self, m)).collect();
            format!(
                "Zu ({}) passn mehrere Fassungen von da Methode '{name}': {}. Sog genauer, wöche du manst (zum Beispü mit an Typ bei da Variable).",
                gegeben.join(", "),
                welche.join(", ")
            )
        };
        self.melde(pos, meldung);
        Some(false)
    }

    /// Wie eine Fassung in einer Meldung aussieht: `zeig(ZOI, KETTN)`.
    fn fassung_text(&self, name: &str, intern: &str) -> String {
        let typen: Vec<String> = self.signaturen[intern].parameter.iter().map(|t| self.typ_wort(*t)).collect();
        format!("{}({})", crate::treiber::ohne_marken(name), typen.join(", "))
    }

    /// Der Aufruf einer Funktion mit VON: Aus den Typen der Werte ergibt sich, wofür ihre offenen
    /// Typen stehen und damit, welche Fassung gemeint ist. Die Werte sind schon geprüft und geordnet.
    fn vorlagen_aufruf(&mut self, name: &mut String, argumente: &mut [Ausdruck], typen: &[Typ], pos: Position) -> Typ {
        let vorlagen_name = name.clone();
        let (offen, angaben, bedingungen) = {
            let vorlage = &self.funktions_vorlagen[&vorlagen_name];
            let angaben: Vec<TypAngabe> = vorlage.parameter.iter().map(|p| p.angabe.clone()).collect();
            (vorlage.typ_parameter.clone(), angaben, vorlage.typ_bedingungen.clone())
        };
        if typen.contains(&Typ::Fehler) {
            return Typ::Fehler;
        }
        if angaben.len() != typen.len() {
            let meldung = format!("'{vorlagen_name}' wü {} hom, du gibst eam {}.", anzahl(angaben.len()), anzahl(typen.len()));
            self.melde(pos, meldung);
            return Typ::Fehler;
        }
        let Some(gewaehlt) = self.typen_ablesen(&vorlagen_name, &offen, &angaben, typen, pos) else { return Typ::Fehler };
        if !self.bedingungen_passen(&vorlagen_name, &offen, &bedingungen, &gewaehlt, pos) {
            return Typ::Fehler;
        }
        let fassung = self.funktions_fassung(&vorlagen_name, gewaehlt);
        *name = fassung.clone();
        self.draussen_pruefen(&vorlagen_name, &fassung, pos);
        self.aufruf(&fassung, argumente, typen, pos)
    }

    /// Der Aufruf einer Funktion, die es in mehreren Fassungen gibt: Welche gemeint ist, ergibt
    /// sich aus den Typen der Werte.
    fn ueberladener_aufruf(&mut self, name: &mut String, argumente: &mut Vec<Ausdruck>, pos: Position) -> Typ {
        // Erst die Werte prüfen (bei einem Wert mit Namen den Wert dahinter): Von ihren Typen hängt alles ab.
        let mut ohne: Vec<Ausdruck> = Vec::new();
        let mut mit: Vec<(String, Ausdruck)> = Vec::new();
        for argument in argumente.iter_mut() {
            match &mut argument.art {
                AusdruckArt::Benannt { name, wert } => {
                    self.ausdruck(wert);
                    mit.push((nackter_name(name).to_string(), (**wert).clone()));
                }
                _ => {
                    self.ausdruck(argument);
                    ohne.push(argument.clone());
                }
            }
        }
        if ohne.iter().chain(mit.iter().map(|(_, wert)| wert)).any(|wert| wert.typ == Typ::Fehler) {
            return Typ::Fehler;
        }
        let passend = self.passende_fassungen(name, &ohne, &mit);
        // Passt keine feste Fassung und gibt es daneben eine mit VON, ist die gemeint.
        if passend.is_empty()
            && let Some(vorlage) = self.vorlage_neben.get(name.as_str()).cloned()
        {
            *name = vorlage.clone();
            if !self.ordne_funktion(&vorlage, argumente, pos) {
                return Typ::Fehler;
            }
            let typen: Vec<Typ> = argumente
                .iter_mut()
                .map(|wert| if matches!(wert.art, AusdruckArt::Vorgabe { .. }) { self.ausdruck(wert) } else { wert.typ })
                .collect();
            return self.vorlagen_aufruf(name, argumente, &typen, pos);
        }
        let alle = self.ueberladen[name.as_str()].clone();
        let texte = |p: &Self, fassungen: &[String]| fassungen.iter().map(|f| p.fassung_text(name, f)).collect::<Vec<_>>().join(", ");
        if passend.len() != 1 {
            let mut gegeben: Vec<String> = ohne.iter().map(|wert| self.typ_wort(wert.typ)).collect();
            gegeben.extend(mit.iter().map(|(wie, wert)| format!("{wie}: {}", self.typ_wort(wert.typ))));
            let meldung = if passend.is_empty() {
                format!("Ka Fassung von '{name}' passt zu ({}). Es gibt: {}.", gegeben.join(", "), texte(self, &alle))
            } else {
                format!(
                    "Zu ({}) passn mehrere Fassungen von '{name}': {}. Sog genauer, wöche du manst (zum Beispü mit an Typ bei da Variable).",
                    gegeben.join(", "),
                    texte(self, &passend)
                )
            };
            self.melde(pos, meldung);
            return Typ::Fehler;
        }
        let intern = passend[0].clone();
        *name = intern.clone();
        // Die Werte sind schon geprüft: jetzt nur noch an ihre Stelle, und was fehlt, bekommt seine Vorgabe.
        if !self.ordne_funktion(&intern, argumente, pos) {
            return Typ::Fehler;
        }
        let typen: Vec<Typ> = argumente
            .iter_mut()
            .map(|wert| if matches!(wert.art, AusdruckArt::Vorgabe { .. }) { self.ausdruck(wert) } else { wert.typ })
            .collect();
        self.aufruf(&intern, argumente, &typen, pos)
    }

    /// Die Funktion, die für dieses Rechenzeichen und diese Werte festgelegt ist, wenn es genau eine gibt.
    fn operator(&mut self, zeichen: &str, werte: &[&Ausdruck]) -> Option<String> {
        if !self.ueberladen.contains_key(zeichen) && !self.signaturen.contains_key(zeichen) {
            return None;
        }
        let werte: Vec<Ausdruck> = werte.iter().map(|wert| (*wert).clone()).collect();
        let mut passend = self.passende_fassungen(zeichen, &werte, &[]);
        if passend.len() == 1 { passend.pop() } else { None }
    }
}

/// Die Bedingungen an eine Vorlage, die die Sprache selbst kennt (`VON T IS A Vagleichboa`), und
/// wie eine Meldung sie beschreibt. Gibt es eine Schnittstelle mit so einem Namen, gilt die.
fn eingebaute_bedingung(name: &str) -> Option<&'static str> {
    match name {
        "Rechnzoi" => Some("a Zoi (ZOI oda KOMMAZOI)"),
        "Vagleichboa" => Some("wos, des si mit < vagleichn losst,"),
        "Schlissl" => Some("wos, des a Schlissl in an VAZEICHNIS sei kaun,"),
        _ => None,
    }
}

impl Pruefer<'_> {
    /// Ist für zwei Werte dieses Typs das Zeichen `<` als Funktion festgelegt?
    fn hat_kleiner(&mut self, typ: Typ) -> bool {
        let probe = Ausdruck { art: AusdruckArt::Nix, pos: Position::default(), typ };
        self.operator("<", &[&probe, &probe]).is_some()
    }
}

/// Was [`Pruefer::passende`] über eine Fassung wissen muss: wie sie hier heißt, die Typen ihrer
/// Parameter, deren Namen, und welche eine Vorgabe haben.
type Kandidat = (String, Vec<Typ>, Vec<String>, Vec<bool>);

/// Wie eine Methode im Programm heißt: ohne die Nummer, die eine weitere Fassung hier bekommt
/// (`zeig#02`). Was mit `#` anfängt (`#baun`), kann man im Programm gar nicht hinschreiben.
fn methoden_sichtbar(name: &str) -> &str {
    match name.find('#') {
        Some(stelle) if stelle > 0 => &name[..stelle],
        _ => name,
    }
}

/// Der Name, wie er im Programm steht: ohne die Marken, die er beim Zusammenführen der Dateien
/// bekommen haben kann (`raum.name`, `name#3`).
fn nackter_name(name: &str) -> &str {
    let name = name.rsplit('.').next().unwrap_or(name);
    name.split('#').next().unwrap_or(name)
}

/// Muss die Klammer eines Aufrufs erst geordnet werden? Ja, wenn ein Wert einen Namen trägt
/// oder nicht so viele Werte dastehen, wie es Parameter gibt.
fn muss_ordnen(argumente: &[Ausdruck], parameter: usize) -> bool {
    argumente.len() != parameter || argumente.iter().any(|a| matches!(a.art, AusdruckArt::Benannt { .. }))
}

impl Pruefer<'_> {
    /// Prüft einen Ausdruck so, als stünde er ganz außen: ohne die Variablen und ohne das SÖWA
    /// der Stelle, an der er eingesetzt wird. So gilt die Vorgabe eines Parameters überall gleich.
    fn ganz_aussen(&mut self, wert: &mut Ausdruck) -> Typ {
        let bereiche = std::mem::replace(&mut self.bereiche, vec![HashMap::new()]);
        let selbst = self.selbst.take();
        let lambdas = std::mem::take(&mut self.lambdas);
        let sicher = std::mem::take(&mut self.sicher);
        let typ = self.ausdruck(wert);
        self.bereiche = bereiche;
        self.selbst = selbst;
        self.lambdas = lambdas;
        self.sicher = sicher;
        typ
    }

    /// Die Vorgaben der Parameter einer Funktion: Jede muss für sich stimmen und zum Typ passen.
    fn vorgaben_pruefen(&mut self, f: &Funktion) {
        for p in &f.parameter {
            let Some(vorgabe) = &p.vorgabe else { continue };
            let mut probe = vorgabe.clone();
            let typ = self.ganz_aussen(&mut probe);
            if typ == Typ::Nix {
                self.melde(vorgabe.pos, "Des gibt nix zruck, des kaun ka Vorgab sei.");
            } else if !self.anpassen(&mut probe, p.typ) {
                let meldung = format!(
                    "Da Parameter '{}' is {}, sei Vorgab is oba {}.",
                    p.name,
                    self.typ_name(p.typ),
                    self.typ_name(typ)
                );
                self.melde(vorgabe.pos, meldung);
            }
        }
    }

    /// Eine eingesetzte Vorgabe prüfen. Was an ihr nicht stimmt, ist dort gemeldet, wo sie
    /// steht (`vorgaben_pruefen`), nicht bei jedem Aufruf noch einmal.
    fn vorgabe(&mut self, ausdruck: &mut Ausdruck) -> Typ {
        let AusdruckArt::Vorgabe { wert, ziel } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) else {
            unreachable!()
        };
        let mut wert = *wert;
        let vorher = self.fehler.len();
        let mut typ = self.ganz_aussen(&mut wert);
        if typ == Typ::Nix {
            typ = Typ::Fehler;
        }
        if let Some(ziel) = ziel
            && typ != Typ::Fehler
            && !self.anpassen(&mut wert, ziel)
        {
            typ = Typ::Fehler;
        }
        if self.fehler.len() > vorher {
            let erster = self.fehler[vorher].clone();
            self.fehler.truncate(vorher);
            self.vorgabe_fehler.get_or_insert(erster);
            typ = Typ::Fehler;
        }
        if typ == Typ::Fehler && self.vorgabe_fehler.is_none() {
            self.vorgabe_fehler = Some(Fehler::neu(wert.pos, "De Vorgab passt ned zu ihrm Parameter."));
        }
        *ausdruck = wert;
        if typ == Typ::Fehler {
            ausdruck.typ = Typ::Fehler;
        }
        ausdruck.typ
    }

    /// Bringt die Werte in der Klammer eines Aufrufs in die Reihenfolge der Parameter: die mit
    /// Namen (`foab: "rot"`) an ihre Stelle, für die fehlenden die Vorgabe. Die Werte sind noch
    /// nicht geprüft. Stimmt etwas nicht, ist es gemeldet und es kommt `false` zurück.
    ///
    /// `wort` ist, wie die Stellen heißen (Parameter, Föd); `vorgaben` und `typen` dürfen leer sein.
    #[allow(clippy::too_many_arguments)]
    fn ordne(
        &mut self,
        wer: &str,
        wort: &str,
        argumente: &mut Vec<Ausdruck>,
        namen: &[String],
        vorgaben: &[Option<Ausdruck>],
        typen: &[Typ],
        pos: Position,
    ) -> bool {
        let hat_namen = argumente.iter().any(|a| matches!(a.art, AusdruckArt::Benannt { .. }));
        let hat_vorgaben = vorgaben.iter().any(Option::is_some);
        // Nichts zu tun, oder ein Fehler, den die Prüfung dahinter ohnehin meldet.
        if !hat_namen && (argumente.len() == namen.len() || !hat_vorgaben) {
            return true;
        }
        let wer = crate::treiber::ohne_marken(wer);
        let wer = nackter_name(&wer).to_string();
        let gegeben = argumente.len();
        let mut plaetze: Vec<Option<Ausdruck>> = namen.iter().map(|_| None).collect();
        let mut gut = true;
        let mut ohne_namen = 0;
        let mut name_davor: Option<String> = None;
        for argument in std::mem::take(argumente) {
            let wo = argument.pos;
            match argument.art {
                AusdruckArt::Benannt { name, wert } => {
                    let name = nackter_name(&name).to_string();
                    match namen.iter().position(|n| nackter_name(n) == name) {
                        None => {
                            let alle: Vec<&str> = namen.iter().map(|n| nackter_name(n)).collect();
                            let meldung = if alle.is_empty() {
                                format!("'{wer}' hot kan {wort} '{name}': Do ghört gor nix in de Klammer.")
                            } else {
                                format!("'{wer}' hot kan {wort} '{name}'. Es gibt: {}.", alle.join(", "))
                            };
                            self.melde(wo, meldung);
                            gut = false;
                        }
                        Some(stelle) if plaetze[stelle].is_some() => {
                            self.melde(wo, format!("'{name}' kriagt bei '{wer}' zwamoi an Wert."));
                            gut = false;
                        }
                        Some(stelle) => plaetze[stelle] = Some(*wert),
                    }
                    name_davor = Some(name);
                }
                art => {
                    if let Some(davor) = &name_davor {
                        let meldung =
                            format!("Hinta an Wert mit Nom ('{davor}:') brauchn a olle weidan Werte ihrn Nom.");
                        self.melde(wo, meldung);
                        gut = false;
                    } else if ohne_namen < plaetze.len() {
                        plaetze[ohne_namen] = Some(Ausdruck { art, pos: wo, typ: argument.typ });
                    }
                    ohne_namen += 1;
                }
            }
        }
        if !gut {
            return false;
        }
        // Wie viele Werte es sein dürfen: so viele wie Parameter, mit Vorgaben auch weniger.
        let pflicht = (0..namen.len()).filter(|i| !vorgaben.get(*i).is_some_and(Option::is_some)).count();
        let wie_viele = if pflicht == namen.len() {
            anzahl(namen.len())
        } else {
            format!("{pflicht} bis {}", anzahl(namen.len()))
        };
        if ohne_namen > namen.len() {
            self.melde(pos, format!("'{wer}' wü {wie_viele} hom, du gibst eam {}.", anzahl(gegeben)));
            return false;
        }
        let mut fehlen: Vec<&str> = Vec::new();
        for (stelle, platz) in plaetze.iter_mut().enumerate() {
            if platz.is_some() {
                continue;
            }
            match vorgaben.get(stelle).and_then(Option::as_ref) {
                Some(vorgabe) => {
                    let art = AusdruckArt::Vorgabe { wert: Box::new(vorgabe.clone()), ziel: typen.get(stelle).copied() };
                    *platz = Some(Ausdruck::neu(art, pos));
                }
                None => fehlen.push(nackter_name(&namen[stelle])),
            }
        }
        if !fehlen.is_empty() {
            let meldung = if !hat_namen {
                format!("'{wer}' wü {wie_viele} hom, du gibst eam {}.", anzahl(gegeben))
            } else if fehlen.len() == 1 {
                format!("Bei '{wer}' föht da Wert fia '{}'.", fehlen[0])
            } else {
                format!("Bei '{wer}' föhn de Werte fia '{}'.", fehlen.join("', '"))
            };
            self.melde(pos, meldung);
            return false;
        }
        *argumente = plaetze.into_iter().flatten().collect();
        true
    }

    /// [`Pruefer::ordne`] für den Aufruf einer Funktion mit Namen (auch einer Vorlage).
    fn ordne_funktion(&mut self, name: &str, argumente: &mut Vec<Ausdruck>, pos: Position) -> bool {
        let (namen, vorgaben, typen) = if let Some(vorlage) = self.funktions_vorlagen.get(name) {
            if !muss_ordnen(argumente, vorlage.parameter.len()) {
                return true;
            }
            (
                vorlage.parameter.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
                vorlage.parameter.iter().map(|p| p.vorgabe.clone()).collect::<Vec<_>>(),
                Vec::new(),
            )
        } else if let Some(signatur) = self.signaturen.get(name) {
            if !muss_ordnen(argumente, signatur.parameter.len()) {
                return true;
            }
            (signatur.namen.clone(), signatur.vorgaben.clone(), signatur.parameter.clone())
        } else {
            return true;
        };
        self.ordne(name, "Parameter", argumente, &namen, &vorgaben, &typen, pos)
    }

    /// [`Pruefer::ordne`] für den Aufruf einer Methode an einem Objekt dieses Typs.
    fn ordne_methode(&mut self, objekt_typ: Typ, name: &str, argumente: &mut Vec<Ausdruck>, pos: Position) -> bool {
        let Some(klasse) = self.typen.klasse(objekt_typ) else { return true };
        let Some(methode) = klasse.methoden.iter().find(|m| m.name == name) else { return true };
        if !muss_ordnen(argumente, methode.parameter.len()) {
            return true;
        }
        let typen = methode.parameter.clone();
        let Some((namen, vorgaben)) = self.methoden_vorgaben.get(&(methode.klasse, name.to_string())).cloned() else {
            return true;
        };
        self.ordne(name, "Parameter", argumente, &namen, &vorgaben, &typen, pos)
    }

    /// [`Pruefer::ordne`] für das Bauen eines Werts: Die Namen sind die der Felder (bei einer
    /// Klasse der Felder ohne eigenen Wert), Vorgaben gibt es keine.
    fn ordne_felder(&mut self, typ: Typ, argumente: &mut Vec<Ausdruck>, pos: Position) -> bool {
        if !argumente.iter().any(|a| matches!(a.art, AusdruckArt::Benannt { .. })) {
            return true;
        }
        let (wer, namen): (String, Vec<String>) = match typ {
            Typ::Struktur(n) => {
                let s = &self.typen.strukturen[n as usize];
                (s.name.clone(), s.felder.iter().map(|(name, _)| name.clone()).collect())
            }
            Typ::Klasse(n) => {
                let k = &self.typen.klassen[n as usize];
                (k.name.clone(), k.felder.iter().filter(|f| !f.hat_standard).map(|f| f.name.clone()).collect())
            }
            _ => return true,
        };
        self.ordne(&wer, "Föd", argumente, &namen, &[], &[], pos)
    }
}

/// `Form.KREIS` oder `Form.KREIS(r)` hinter BEI: der Name des Werts und, wenn eine Klammer
/// dasteht, was darin steht.
fn fall_muster<'a>(ausdruck: &'a Ausdruck, typ_name: &str) -> Option<(&'a str, Option<&'a [Ausdruck]>)> {
    let ist_typ = |objekt: &Ausdruck| matches!(&objekt.art, AusdruckArt::Variable { name, .. } if name == typ_name);
    match &ausdruck.art {
        AusdruckArt::Feld { objekt, name, .. } if ist_typ(objekt) => Some((name, None)),
        AusdruckArt::Methode { objekt, name, argumente, .. } if ist_typ(objekt) => Some((name, Some(argumente))),
        _ => None,
    }
}

fn anzahl(n: usize) -> String {
    match n {
        0 => "kan Wert".to_string(),
        1 => "an Wert".to_string(),
        n => format!("{n} Werte"),
    }
}

/// Kann man dem Ausdruck etwas zuweisen? Das geht bei einer Variable, bei
/// einem Feld von so etwas und bei jeder Stelle in einer Liste.
fn ist_ziel(ausdruck: &Ausdruck) -> bool {
    match &ausdruck.art {
        AusdruckArt::Variable { .. } | AusdruckArt::Stelle { .. } => true,
        // Das Feld eines Objekts kann man immer ändern, egal woher das Objekt kommt.
        AusdruckArt::Feld { objekt, .. } => matches!(objekt.typ, Typ::Klasse(_)) || ist_ziel(objekt),
        AusdruckArt::Sicher { innen } => ist_ziel(innen),
        AusdruckArt::SchwachLesen { .. } => true,
        _ => false,
    }
}

/// Wie das Ziel einer Zuweisung in einer Meldung heißt: `x`, `p.x`, `liste[...]`.
fn ziel_text(ausdruck: &Ausdruck) -> String {
    match &ausdruck.art {
        AusdruckArt::Variable { name, .. } => name.clone(),
        // Eine Variable, die sich eine Funktion ohne Namen mit ihrer Umgebung teilt: Sie heißt wie die Variable.
        AusdruckArt::Feld { objekt, name, .. } if name == ZELLEN_FELD => ziel_text(objekt),
        AusdruckArt::Feld { objekt, name, .. } => format!("{}.{name}", ziel_text(objekt)),
        AusdruckArt::Stelle { liste, .. } => format!("{}[...]", ziel_text(liste)),
        AusdruckArt::Selbst { .. } => "SÖWA".to_string(),
        AusdruckArt::Sicher { innen } => ziel_text(innen),
        AusdruckArt::SchwachLesen { feld } => ziel_text(feld),
        _ => "des".to_string(),
    }
}

/// Packt einen Ausdruck in eine Umwandlung ein.
/// Die erste Stelle in einem festen Wert, die erst beim Laufen feststeht
/// (eine Eingabe, der Zufall, ein Aufruf ...), oder `None`.
fn nicht_fest(ausdruck: &Ausdruck) -> Option<Position> {
    match &ausdruck.art {
        AusdruckArt::Zoi(_) | AusdruckArt::Kommazoi(_) | AusdruckArt::Jona(_) | AusdruckArt::Text(_) => None,
        AusdruckArt::Unaer { innen, .. } | AusdruckArt::Umwandlung { innen, .. } => nicht_fest(innen),
        AusdruckArt::Binaer { links, rechts, .. } => nicht_fest(links).or_else(|| nicht_fest(rechts)),
        AusdruckArt::Eingebaut { funktion, argumente }
            if matches!(
                funktion,
                Eingebaut::Wurzel
                    | Eingebaut::Hoch
                    | Eingebaut::Betrag
                    | Eingebaut::Min
                    | Eingebaut::Max
                    | Eingebaut::Sinus
                    | Eingebaut::Kosinus
                    | Eingebaut::Winkel
                    | Eingebaut::Exp
                    | Eingebaut::Abrunden
                    | Eingebaut::Aufrunden
                    | Eingebaut::Runden
                    | Eingebaut::Laenge
            ) =>
        {
            argumente.iter().find_map(nicht_fest)
        }
        _ => Some(ausdruck.pos),
    }
}

/// Die Zahl, wenn hier eine ganze Zahl hingeschrieben ist (`200`, `-5`).
fn feste_zahl(ausdruck: &Ausdruck) -> Option<i64> {
    match &ausdruck.art {
        AusdruckArt::Zoi(zahl) => Some(*zahl),
        AusdruckArt::Unaer { op: UnaerOp::Minus, innen } => match innen.art {
            AusdruckArt::Zoi(zahl) => Some(-zahl),
            _ => None,
        },
        _ => None,
    }
}

/// Ist hier eine Kommazahl hingeschrieben (`2.5`, `-0.1`)?
fn feste_kommazahl(ausdruck: &Ausdruck) -> bool {
    match &ausdruck.art {
        AusdruckArt::Kommazoi(_) => true,
        AusdruckArt::Unaer { op: UnaerOp::Minus, innen } => matches!(innen.art, AusdruckArt::Kommazoi(_)),
        AusdruckArt::Umwandlung { ziel: Typ::Kommazoi, innen } => feste_zahl(innen).is_some(),
        _ => false,
    }
}

/// Wird mit einem kleinen Zahlentyp gerechnet oder verglichen, wird daraus zuerst die Zahl, mit
/// der gerechnet wird. Gibt den Typ zurück, der dann gilt.
fn breit_machen(ausdruck: &mut Ausdruck, typ: Typ) -> Typ {
    match typ.breit() {
        Some(breit) => {
            einpacken(ausdruck, breit);
            breit
        }
        None => typ,
    }
}

fn einpacken(ausdruck: &mut Ausdruck, ziel: Typ) {
    let pos = ausdruck.pos;
    let alt = std::mem::replace(ausdruck, Ausdruck::neu(AusdruckArt::Zoi(0), pos));
    *ausdruck = Ausdruck { art: AusdruckArt::Umwandlung { ziel, innen: Box::new(alt) }, pos, typ: ziel };
}

/// Nimmt die Hülle [`AusdruckArt::Sicher`] wieder ab: Übrig bleibt die Variable mit ihrem VIELLEICHT-Typ.
fn sicher_auspacken(ausdruck: &mut Ausdruck) {
    let pos = ausdruck.pos;
    if let AusdruckArt::Sicher { innen } = std::mem::replace(&mut ausdruck.art, AusdruckArt::Nix) {
        *ausdruck = *innen;
    } else {
        unreachable!("an {pos:?} steht keine sichere Variable");
    }
}

/// Ab dieser Nummer steht in `Pruefer::sicher` kein Variable mehr, sondern ein Feld (siehe `Pruefer::pfade`).
const PFAD_BASIS: usize = 1 << 48;
/// Die "Variable" am Anfang eines Pfads, der bei SÖWA beginnt.
const PFAD_SELBST: usize = usize::MAX;

/// `spüla.ziel.nam` als Pfad: die Variable, bei der es losgeht, und die Namen der Felder.
/// `None`, wenn der Ausdruck etwas anderes ist (eine Stelle in einer Liste, ein Aufruf, ein Feld
/// mit SCHWOCH: Das kann jederzeit NIX werden).
fn pfad_von(ausdruck: &Ausdruck) -> Option<(usize, Vec<String>)> {
    match &ausdruck.art {
        AusdruckArt::Variable { id, .. } => Some((*id, Vec::new())),
        AusdruckArt::Selbst { .. } => Some((PFAD_SELBST, Vec::new())),
        AusdruckArt::Sicher { innen } => pfad_von(innen),
        AusdruckArt::Feld { objekt, name, .. } if matches!(objekt.typ, Typ::Klasse(_) | Typ::Struktur(_)) => {
            let (wurzel, mut felder) = pfad_von(objekt)?;
            felder.push(name.clone());
            Some((wurzel, felder))
        }
        _ => None,
    }
}

/// Das Feld, in das eine Zuweisung schreibt: bei `a.b.c = x` ist es `c`.
fn zugewiesenes_feld(ziel: &Ausdruck) -> Option<&str> {
    match &ziel.art {
        AusdruckArt::Feld { name, .. } => Some(name),
        AusdruckArt::Sicher { innen } => zugewiesenes_feld(innen),
        AusdruckArt::SchwachLesen { feld } => zugewiesenes_feld(feld),
        _ => None,
    }
}

/// Führt dieser Ausdruck fremden Code aus (eine Funktion, eine Methode, ein neues Objekt mit
/// seinen Anfangswerten)? Danach kann in jedem Feld etwas anderes stehen.
fn ist_aufruf(art: &AusdruckArt) -> bool {
    matches!(
        art,
        AusdruckArt::Aufruf { .. }
            | AusdruckArt::Methode { .. }
            | AusdruckArt::WertAufruf { .. }
            | AusdruckArt::ElternAufruf { .. }
            | AusdruckArt::Erzeug { .. }
            | AusdruckArt::Nebenbei { .. }
            | AusdruckArt::WartAuf { .. }
    )
}

impl Pruefer<'_> {
    /// Was eine (schon geprüfte) Bedingung über NIX sagt: die Variablen und Felder, die
    /// sicher da sind, wenn sie stimmt, und die, die sicher da sind, wenn nicht.
    fn fakten(&mut self, bedingung: &Ausdruck) -> (Vec<usize>, Vec<usize>) {
        match &bedingung.art {
            AusdruckArt::IstNix { innen, ist } => {
                let nummer = match &innen.art {
                    AusdruckArt::Variable { id, .. } => Some(*id),
                    AusdruckArt::Feld { .. } => pfad_von(innen).map(|pfad| self.pfad_nummer(pfad)),
                    _ => None,
                };
                match nummer {
                    Some(nummer) if *ist => (Vec::new(), vec![nummer]),
                    Some(nummer) => (vec![nummer], Vec::new()),
                    None => (Vec::new(), Vec::new()),
                }
            }
            // a UND b stimmt: beide stimmen. Stimmt es nicht, weiß man nichts.
            AusdruckArt::Binaer { op: BinaerOp::Und, links, rechts } => {
                let (mut wahr, _) = self.fakten(links);
                wahr.extend(self.fakten(rechts).0);
                (wahr, Vec::new())
            }
            // a ODA b stimmt nicht: beide stimmen nicht.
            AusdruckArt::Binaer { op: BinaerOp::Oda, links, rechts } => {
                let (_, mut falsch) = self.fakten(links);
                falsch.extend(self.fakten(rechts).1);
                (Vec::new(), falsch)
            }
            AusdruckArt::Unaer { op: UnaerOp::Ned, innen } => {
                let (wahr, falsch) = self.fakten(innen);
                (falsch, wahr)
            }
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// Die Nummer eines Pfads für `sicher` (neu vergeben, wenn es noch keine gibt).
    fn pfad_nummer(&mut self, pfad: (usize, Vec<String>)) -> usize {
        let stelle = match self.pfade.iter().position(|p| *p == pfad) {
            Some(stelle) => stelle,
            None => {
                self.pfade.push(pfad);
                self.pfade.len() - 1
            }
        };
        PFAD_BASIS + stelle
    }

    /// Steht von diesem Feld gerade fest, dass es nicht NIX ist?
    fn feld_ist_sicher(&self, ausdruck: &Ausdruck) -> bool {
        let Some(pfad) = pfad_von(ausdruck) else { return false };
        self.pfade.iter().position(|p| *p == pfad).is_some_and(|stelle| self.sicher.contains(&(PFAD_BASIS + stelle)))
    }

    /// Nach einem Aufruf und vor einer Schleife: Von keinem Feld steht mehr fest, dass es nicht NIX ist.
    fn vergiss_felder(&mut self) {
        self.sicher.retain(|nummer| *nummer < PFAD_BASIS);
    }

    /// Nach einer Zuweisung: was mit dieser Variable beginnt (`nur_wurzel`) oder durch ein Feld
    /// mit diesem Namen geht, steht nicht mehr fest.
    fn vergiss_felder_mit(&mut self, wurzel: Option<usize>, feld: Option<&str>) {
        let pfade = &self.pfade;
        self.sicher.retain(|nummer| {
            let Some((anfang, felder)) = nummer.checked_sub(PFAD_BASIS).and_then(|stelle| pfade.get(stelle)) else { return true };
            Some(*anfang) != wurzel && !feld.is_some_and(|name| felder.iter().any(|f| f == name))
        });
    }
}

/// Was nach einer Verzweigung noch sicher ist: was in beiden Zweigen gilt.
/// Ein Zweig, aus dem es nicht weitergeht (GIB ZRUCK, HAU OB, WEIDA), zählt nicht mit.
fn nach_zweigen(
    nach_dann: HashSet<usize>,
    dann_weg: bool,
    nach_sunst: HashSet<usize>,
    sunst_weg: bool,
) -> HashSet<usize> {
    match (dann_weg, sunst_weg) {
        (true, false) => nach_sunst,
        (false, true) => nach_dann,
        _ => nach_dann.intersection(&nach_sunst).copied().collect(),
    }
}

/// Geht es nach diesem Block sicher nicht mit der nächsten Anweisung weiter?
fn verlaesst(block: &[Anweisung]) -> bool {
    block.iter().any(|a| match &a.art {
        AnweisungArt::GibZruck { .. } | AnweisungArt::HauOb | AnweisungArt::Weida => true,
        AnweisungArt::Wenn { dann, sunst, .. } | AnweisungArt::Probier { dann, sunst, .. } => {
            verlaesst(dann) && verlaesst(sunst)
        }
        AnweisungArt::Folge(teile) | AnweisungArt::Block(teile) => verlaesst(teile),
        _ => false,
    })
}

/// Die Namen der Variablen, denen in diesem Block (auch weiter innen) etwas zugewiesen wird.
fn sammle_zugewiesene(block: &[Anweisung], namen: &mut Vec<String>) {
    for a in block {
        match &a.art {
            AnweisungArt::Zuweisung { ziel, op: None, .. } => {
                if let AusdruckArt::Variable { name, .. } = &ziel.art {
                    namen.push(name.clone());
                }
            }
            AnweisungArt::Wenn { dann, sunst, .. } | AnweisungArt::Probier { dann, sunst, .. } => {
                sammle_zugewiesene(dann, namen);
                sammle_zugewiesene(sunst, namen);
            }
            AnweisungArt::Zerlegen { ziele, neu: false, .. } => {
                namen.extend(ziele.iter().filter_map(|z| match &z.art {
                    AusdruckArt::Variable { name, .. } => Some(name.clone()),
                    _ => None,
                }));
            }
            AnweisungArt::Folge(teile) | AnweisungArt::Block(teile) => sammle_zugewiesene(teile, namen),
            AnweisungArt::JeNachdem { faelle, sunst, .. } => {
                for fall in faelle {
                    sammle_zugewiesene(&fall.block, namen);
                }
                if let Some(sunst) = sunst {
                    sammle_zugewiesene(sunst, namen);
                }
            }
            AnweisungArt::Solong { rumpf, .. }
            | AnweisungArt::Fia { rumpf, .. }
            | AnweisungArt::FiaJede { rumpf, .. } => sammle_zugewiesene(rumpf, namen),
            _ => {}
        }
    }
}

/// Hört dieser Block auf jedem Weg mit GIB ZRUCK auf?
fn gibt_sicher_zruck(block: &[Anweisung]) -> bool {
    block.iter().any(|a| match &a.art {
        AnweisungArt::GibZruck { .. } => true,
        AnweisungArt::Wenn { dann, sunst, .. } | AnweisungArt::Probier { dann, sunst, .. } => {
            gibt_sicher_zruck(dann) && gibt_sicher_zruck(sunst)
        }
        AnweisungArt::Folge(teile) | AnweisungArt::Block(teile) => gibt_sicher_zruck(teile),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::zerlegen;
    use crate::parser::parsen;

    fn pruefe(quelltext: &str) -> Result<Programm, Vec<Fehler>> {
        let wb = Woerterbuch::eingebaut();
        let mut programm = parsen(zerlegen(quelltext, &wb).unwrap(), &wb).unwrap();
        pruefen(&mut programm, &wb).map(|_| programm)
    }

    /// Für Tests: der Typ "Liste von diesem Typ", wenn es ihn im Programm gibt.
    trait AlsListe {
        fn pipe_liste(self, typen: &Typen) -> Typ;
    }

    impl AlsListe for Typ {
        fn pipe_liste(self, typen: &Typen) -> Typ {
            let nummer = typen.listen.iter().position(|t| *t == self).expect("so eine Liste kommt im Programm vor");
            Typ::Liste(nummer as u32)
        }
    }

    fn ok(quelltext: &str) -> Programm {
        pruefe(quelltext).unwrap_or_else(|f| panic!("unerwartete Fehler: {f:?}"))
    }

    /// Genau ein Fehler wird erwartet.
    fn fehler(quelltext: &str) -> Fehler {
        let mut fehler = pruefe(quelltext).expect_err("hier sollte ein Fehler kommen");
        assert_eq!(fehler.len(), 1, "{fehler:?}");
        fehler.remove(0)
    }

    fn typ_von(quelltext: &str) -> Typ {
        let programm = ok(&format!("SOG AU ergebnis = {quelltext} OIDA"));
        match &programm.haupt.last().unwrap().art {
            AnweisungArt::Deklaration { wert, .. } => wert.typ,
            _ => unreachable!(),
        }
    }

    #[test]
    fn typen_werden_erkannt() {
        assert_eq!(typ_von("17"), Typ::Zoi);
        assert_eq!(typ_von("1.5"), Typ::Kommazoi);
        assert_eq!(typ_von("WOAHR"), Typ::Jona);
        assert_eq!(typ_von("\"Servas\""), Typ::Kettn);
        assert_eq!(typ_von("1 + 2 * 3"), Typ::Zoi);
        assert_eq!(typ_von("1 + 2.5"), Typ::Kommazoi);
        assert_eq!(typ_von("7 / 2"), Typ::Zoi);
        assert_eq!(typ_von("1 < 2 UND NED FOISCH"), Typ::Jona);
        assert_eq!(typ_von("\"a\" + \"b\""), Typ::Kettn);
        assert_eq!(typ_von("\"a\" < \"b\""), Typ::Jona);
        assert_eq!(typ_von("KETTN(3) + \"x\""), Typ::Kettn);
        assert_eq!(typ_von("ZOI(\"3\") + 1"), Typ::Zoi);
    }

    #[test]
    fn zoi_wird_von_selbst_zur_kommazoi() {
        let programm = ok("SOG AU x = 1 + 2.5 OIDA");
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        let AusdruckArt::Binaer { links, rechts, .. } = &wert.art else { panic!() };
        assert!(matches!(links.art, AusdruckArt::Umwandlung { ziel: Typ::Kommazoi, .. }));
        assert!(matches!(rechts.art, AusdruckArt::Kommazoi(_)));
    }

    #[test]
    fn typ_angabe_bei_der_deklaration() {
        ok("SOG AU x KOMMAZOI = 3 OIDA x = x + 1 OIDA");
        let f = fehler("SOG AU x ZOI = 3.5 OIDA");
        assert_eq!(f.meldung, "'x' soll a ZOI sei, oba des do is a KOMMAZOI.");
    }

    #[test]
    fn variablen_bekommen_nummern() {
        let programm = ok("SOG AU a = 1 OIDA SOG AU b = a OIDA b = a + b OIDA");
        let AnweisungArt::Deklaration { id: a, .. } = programm.haupt[0].art else { panic!() };
        let AnweisungArt::Deklaration { id: b, .. } = programm.haupt[1].art else { panic!() };
        let AnweisungArt::Zuweisung { ziel, .. } = &programm.haupt[2].art else { panic!() };
        let AusdruckArt::Variable { id: ziel, .. } = ziel.art else { panic!() };
        assert_ne!(a, b);
        assert_eq!(ziel, b);
    }

    #[test]
    fn falscher_typ_bei_zuweisung() {
        let f = fehler("SOG AU alter = 17 OIDA\nalter = \"siebzehn\" OIDA");
        assert_eq!(f.meldung, "'alter' is a ZOI, do kaunst ka KETTN einetuan.");
        assert_eq!(f.pos, Position::neu(2, 9));
    }

    #[test]
    fn text_plus_zahl() {
        let f = fehler("SOG AU x = \"Alter: \" + 17 OIDA");
        assert_eq!(f.meldung, "A KETTN + a ZOI? Des geht si ned aus. Nimm KETTN(...) zum Umwandln.");
    }

    #[test]
    fn unbekannte_variable() {
        let f = fehler("SCHREIB(wos) OIDA");
        assert_eq!(f.meldung, "'wos' kenn i ned. Host des mit SOG AU augsogt?");
        assert_eq!(f.pos, Position::neu(1, 9));
    }

    #[test]
    fn doppelte_variable() {
        let f = fehler("SOG AU x = 1 OIDA\nSOG AU x = 2 OIDA");
        assert!(f.meldung.contains("gibt's do scho (Zeile 1)"), "{}", f.meldung);
    }

    #[test]
    fn variable_gilt_nur_im_block() {
        ok("WENN WOAHR DAUN SOG AU x = 1 OIDA PASST SCHO\nWENN WOAHR DAUN SOG AU x = 2 OIDA PASST SCHO");
        let f = fehler("WENN WOAHR DAUN SOG AU x = 1 OIDA PASST SCHO\nSCHREIB(x) OIDA");
        assert!(f.meldung.contains("'x' kenn i ned"), "{}", f.meldung);
    }

    #[test]
    fn bedingung_muss_jona_sein() {
        let f = fehler("WENN 1 DAUN PASST SCHO");
        assert_eq!(f.meldung, "Noch WENN brauch i a JONA (WOAHR oda FOISCH), des do is oba a ZOI.");
        let f = fehler("SOLONG \"jo\" TUA PASST SCHO");
        assert!(f.meldung.starts_with("Noch SOLONG brauch i a JONA"), "{}", f.meldung);
    }

    #[test]
    fn funktionsaufrufe() {
        let quelle = "FUNKTIAUN hoch2(x KOMMAZOI) GIBT ZRUCK KOMMAZOI\n GIB ZRUCK x * x OIDA\nPASST SCHO\n";
        assert_eq!(typ_von(&format!("hoch2(3)\nOIDA\n{quelle}SOG AU y = hoch2(1.5)")), Typ::Kommazoi);
        let f = fehler(&format!("{quelle}SCHREIB(hoch2(\"drei\")) OIDA"));
        assert_eq!(f.meldung, "'hoch2' wü ois 1. Wert a KOMMAZOI, du gibst eam a KETTN.");
        let f = fehler(&format!("{quelle}SCHREIB(hoch2(1, 2)) OIDA"));
        assert_eq!(f.meldung, "'hoch2' wü an Wert hom, du gibst eam 2 Werte.");
        let f = fehler("SCHREIB(gibtsned(1)) OIDA");
        assert_eq!(f.meldung, "De FUNKTIAUN 'gibtsned' kenn i ned.");
    }

    #[test]
    fn funktion_darf_vor_der_definition_verwendet_werden() {
        ok("SCHREIB(eins()) OIDA\nFUNKTIAUN eins() GIBT ZRUCK ZOI\n GIB ZRUCK 1 OIDA\nPASST SCHO");
    }

    #[test]
    fn rueckgabe_wird_geprueft() {
        let f = fehler("FUNKTIAUN f() GIBT ZRUCK ZOI\n GIB ZRUCK \"na\" OIDA\nPASST SCHO");
        assert_eq!(f.meldung, "De FUNKTIAUN 'f' gibt a ZOI zruck, ned a KETTN.");
        let f = fehler("FUNKTIAUN f(x ZOI) GIBT ZRUCK ZOI\n WENN x > 0 DAUN GIB ZRUCK 1 OIDA PASST SCHO\nPASST SCHO");
        assert!(f.meldung.contains("ned jeda Weg hört mit GIB ZRUCK auf"), "{}", f.meldung);
        ok("FUNKTIAUN f(x ZOI) GIBT ZRUCK ZOI\n WENN x > 0 DAUN GIB ZRUCK 1 OIDA SUNST GIB ZRUCK 2 OIDA PASST SCHO\nPASST SCHO");
        let f = fehler("GIB ZRUCK 1 OIDA");
        assert_eq!(f.meldung, "GIB ZRUCK geht nur in ana FUNKTIAUN.");
        let f = fehler("FUNKTIAUN f()\n GIB ZRUCK 1 OIDA\nPASST SCHO");
        assert!(f.meldung.contains("gibt nix zruck. Schreib GIBT ZRUCK ZOI dazua"), "{}", f.meldung);
    }

    #[test]
    fn funktion_sieht_keine_variablen_vom_hauptprogramm() {
        let f = fehler("SOG AU x = 1 OIDA\nFUNKTIAUN f() GIBT ZRUCK ZOI\n GIB ZRUCK x OIDA\nPASST SCHO");
        assert!(f.meldung.contains("'x' kenn i ned"), "{}", f.meldung);
    }

    #[test]
    fn mehrere_fehler_auf_einmal() {
        let fehler = pruefe("SOG AU a = 1 + WOAHR OIDA\nSCHREIB(b) OIDA\nc = 3 OIDA").unwrap_err();
        assert_eq!(fehler.len(), 3, "{fehler:?}");
        assert_eq!(fehler.iter().map(|f| f.pos.zeile).collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn zaehlschleife() {
        let programm = ok("FIA i VON 1 BIS 3 TUA SCHREIB(i) OIDA PASST SCHO");
        let AnweisungArt::Fia { id, rumpf, .. } = &programm.haupt[0].art else { panic!() };
        let AnweisungArt::Schreib { argumente } = &rumpf[0].art else { panic!() };
        assert!(matches!(argumente[0].art, AusdruckArt::Variable { id: innen, .. } if innen == *id));
        assert_eq!(argumente[0].typ, Typ::Zoi);

        // Die Zählvariable gilt nur in der Schleife.
        let f = fehler("FIA i VON 1 BIS 3 TUA PASST SCHO\nSCHREIB(i) OIDA");
        assert!(f.meldung.contains("'i' kenn i ned"), "{}", f.meldung);
        let f = fehler("FIA i VON 1.5 BIS 3 TUA PASST SCHO");
        assert_eq!(f.meldung, "Noch VON brauch i a ZOI, des do is oba a KOMMAZOI.");
        let f = fehler("FIA i VON 1 BIS 3 SCHRITT 0 TUA PASST SCHO");
        assert_eq!(f.meldung, "Mit SCHRITT 0 kummt de Schleifn nie weida.");
    }

    #[test]
    fn hau_ob_nur_in_schleifen() {
        ok("SOLONG WOAHR TUA WENN WOAHR DAUN HAU OB OIDA PASST SCHO WEIDA OIDA PASST SCHO");
        ok("FIA i VON 1 BIS 3 TUA HAU OB OIDA PASST SCHO");
        assert_eq!(fehler("HAU OB OIDA").meldung, "HAU OB geht nur in ana Schleifn.");
        assert_eq!(fehler("WENN WOAHR DAUN WEIDA OIDA PASST SCHO").meldung, "WEIDA geht nur in ana Schleifn.");
        // Eine Schleife außen herum gilt nicht für die Funktion darin.
        let f = fehler("FUNKTIAUN f()\n HAU OB OIDA\nPASST SCHO\nSOLONG WOAHR TUA f() OIDA PASST SCHO");
        assert_eq!(f.meldung, "HAU OB geht nur in ana Schleifn.");
    }

    #[test]
    fn eingebaute_funktionen() {
        assert_eq!(typ_von("LÄNGN(\"abc\")"), Typ::Zoi);
        assert_eq!(typ_von("STICKL(\"abc\", 1)"), Typ::Kettn);
        assert_eq!(typ_von("STICKL(\"abc\", 1, 2)"), Typ::Kettn);
        assert_eq!(typ_von("SUACH(\"abc\", \"c\")"), Typ::Zoi);
        assert_eq!(typ_von("SCHREI(FLÜSTER(STUTZ(\" a \")))"), Typ::Kettn);
        assert_eq!(typ_von("ERSETZ(\"a\", \"a\", \"b\")"), Typ::Kettn);
        assert_eq!(typ_von("WURZL(2)"), Typ::Kommazoi);
        assert_eq!(typ_von("HOCH(2, 10)"), Typ::Kommazoi);
        assert_eq!(typ_von("BETROG(-3)"), Typ::Zoi);
        assert_eq!(typ_von("BETROG(-3.5)"), Typ::Kommazoi);
        assert_eq!(typ_von("KLANSTA(1, 2)"), Typ::Zoi);
        assert_eq!(typ_von("GRÖSSTA(1, 2.5)"), Typ::Kommazoi);
        assert_eq!(typ_von("SINUS(PI) + KOSINUS(0) + WINKL(1, 1) + E_HOCH(1)"), Typ::Kommazoi);
        assert_eq!(typ_von("OBRUNDN(2.5) + AUFRUNDN(2.5) + RUNDN(2.5)"), Typ::Kommazoi);
        assert_eq!(typ_von("ZUFOI()"), Typ::Kommazoi);
        assert_eq!(typ_von("ZUFOI(1, 6)"), Typ::Zoi);
        assert_eq!(typ_von("LIES()"), Typ::Kettn);
        assert_eq!(typ_von("LIES(\"Nom: \")"), Typ::Kettn);
        ok("SOMEN(42) OIDA\nLIES() OIDA");
    }

    #[test]
    fn zoi_wird_in_eingebauten_funktionen_zur_kommazoi() {
        let programm = ok("SOG AU x = WURZL(16) OIDA");
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        let AusdruckArt::Eingebaut { argumente, .. } = &wert.art else { panic!() };
        assert!(matches!(argumente[0].art, AusdruckArt::Umwandlung { ziel: Typ::Kommazoi, .. }));
    }

    #[test]
    fn eingebaute_funktionen_falsch_aufgerufen() {
        assert_eq!(fehler("SOG AU x = LÄNGN(5) OIDA").meldung, "'LÄNGN' wü ois 1. Wert a KETTN, du gibst eam a ZOI.");
        assert_eq!(fehler("SOG AU x = LÄNGN() OIDA").meldung, "'LÄNGN' wü an Wert hom, du gibst eam kan Wert.");
        assert_eq!(
            fehler("SOG AU x = STICKL(\"a\") OIDA").meldung,
            "'STICKL' wü 2 oda 3 Werte hom, du gibst eam an Wert."
        );
        assert_eq!(
            fehler("SOG AU x = ZUFOI(1) OIDA").meldung,
            "'ZUFOI' wü kan oda 2 Werte hom, du gibst eam an Wert."
        );
        assert_eq!(
            fehler("SOG AU x = WURZL(\"vier\") OIDA").meldung,
            "'WURZL' wü ois 1. Wert a KOMMAZOI, du gibst eam a KETTN."
        );
        assert_eq!(
            fehler("SOG AU x = SOMEN(1) OIDA").meldung,
            "Des gibt nix zruck, des kaunst in ka Variable einetuan."
        );
    }

    #[test]
    fn rechnen_und_zuweisen() {
        ok("SOG AU x = 1 OIDA x += 2 OIDA x *= 3 OIDA SOG AU s = \"a\" OIDA s += \"b\" OIDA");
        let f = fehler("SOG AU x = 1 OIDA\nx += 0.5 OIDA");
        assert_eq!(f.meldung, "'x' is a ZOI, do kaunst ka KOMMAZOI einetuan.");
    }

    #[test]
    fn sinnlose_anweisung() {
        let f = fehler("1 + 2 OIDA");
        assert!(f.meldung.contains("schmeißt's glei wieda weg"), "{}", f.meldung);
    }

    #[test]
    fn umwandlung_die_es_nicht_gibt() {
        let f = fehler("SOG AU x = JONA(3) OIDA");
        assert_eq!(f.meldung, "Aus ana ZOI kaun i ka JONA mochn.");
    }

    #[test]
    fn englisches_wort_als_funktion() {
        let f = fehler("PRINT(1) OIDA");
        assert_eq!(f.meldung, "Des haaßt SCHREIB, ned PRINT!");
    }

    // ------------------------------------------------ Strukturen und Listen

    const PUNKT: &str = "STRUKTUR Punkt\n x KOMMAZOI\n y KOMMAZOI\nPASST SCHO\n";

    #[test]
    fn struktur_bauen_und_felder_lesen() {
        let programm = ok(&format!("{PUNKT}SOG AU p = Punkt(1, 2.5) OIDA\nSOG AU summe = p.x + p.y OIDA"));
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert_eq!(wert.typ, Typ::Struktur(0));
        // Aus dem Aufruf ist ein Bau geworden, und die 1 eine KOMMAZOI.
        let AusdruckArt::Bau { struktur: 0, argumente } = &wert.art else { panic!("{:?}", wert.art) };
        assert!(matches!(argumente[0].art, AusdruckArt::Umwandlung { ziel: Typ::Kommazoi, .. }));
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[1].art else { panic!() };
        assert_eq!(wert.typ, Typ::Kommazoi);
        let AusdruckArt::Binaer { rechts, .. } = &wert.art else { panic!() };
        assert!(matches!(rechts.art, AusdruckArt::Feld { nummer: 1, .. }));
        assert_eq!(programm.typen.strukturen[0].name, "Punkt");
    }

    #[test]
    fn struktur_darf_weiter_unten_stehen_und_andere_enthalten() {
        ok("SOG AU g = Gegner(Punkt(0, 0), \"Hansi\") OIDA\nSCHREIB(g.pos.x, g.name) OIDA\n\
            STRUKTUR Gegner\n pos Punkt\n name KETTN\nPASST SCHO\nSTRUKTUR Punkt\n x KOMMAZOI\n y KOMMAZOI\nPASST SCHO");
    }

    #[test]
    fn struktur_falsch_gebaut() {
        let f = fehler(&format!("{PUNKT}SOG AU p = Punkt(1) OIDA"));
        assert_eq!(f.meldung, "'Punkt' hot 2 Föda, du gibst eam an Wert.");
        let f = fehler(&format!("{PUNKT}SOG AU p = Punkt(1, \"zwa\") OIDA"));
        assert_eq!(f.meldung, "'Punkt' wü fia des Föd 'y' a KOMMAZOI, du gibst eam a KETTN.");
    }

    #[test]
    fn felder_die_es_nicht_gibt() {
        let f = fehler(&format!("{PUNKT}SOG AU p = Punkt(1, 2) OIDA\nSCHREIB(p.z) OIDA"));
        assert_eq!(f.meldung, "A Föd 'z' gibt's in 'Punkt' ned. Es gibt: x, y.");
        assert_eq!(f.pos, Position::neu(6, 11));
        let f = fehler("SOG AU n = 5 OIDA\nSCHREIB(n.x) OIDA");
        assert_eq!(f.meldung, "A ZOI hot kane Föda.");
    }

    #[test]
    fn strukturen_mit_fehlern() {
        let f = fehler("STRUKTUR A\n x ZOI\n x ZOI\nPASST SCHO");
        assert_eq!(f.meldung, "Des Föd 'x' gibt's in 'A' scho.");
        let f = fehler("STRUKTUR A\nPASST SCHO\nSTRUKTUR A\nPASST SCHO");
        assert_eq!(f.meldung, "De STRUKTUR 'A' gibt's scho. Zwamoi geht ned.");
        let f = fehler("STRUKTUR A\n b Gibtsned\nPASST SCHO");
        assert_eq!(f.meldung, "An Typ 'Gibtsned' kenn i ned. Gibt's a STRUKTUR oda a KLASSE mit dem Nom?");
        let f = fehler("STRUKTUR A\nPASST SCHO\nFUNKTIAUN A()\nPASST SCHO");
        assert_eq!(f.meldung, "'A' gibt's scho ois STRUKTUR, des kaun ned a no a FUNKTIAUN sei.");
    }

    #[test]
    fn struktur_die_sich_selbst_enthaelt() {
        let f = fehler("STRUKTUR Knoten\n wert ZOI\n naechster Knoten\nPASST SCHO");
        assert!(f.meldung.contains("kaun si ned söwa enthoitn"), "{}", f.meldung);
        assert_eq!(f.pos, Position::neu(3, 2));
        // Im Kreis über eine zweite Struktur: Die erste Stelle wird gemeldet, damit ist der Kreis offen.
        let f = fehler("STRUKTUR A\n b B\nPASST SCHO\nSTRUKTUR B\n a A\nPASST SCHO");
        assert!(f.meldung.contains("'A' kaun si ned söwa enthoitn"), "{}", f.meldung);
        // Über eine Liste geht es: Die Liste liegt woanders.
        ok("STRUKTUR Knoten\n wert ZOI\n kinder LISTN VON Knoten\nPASST SCHO\nSOG AU k = Knoten(1, []) OIDA");
    }

    #[test]
    fn zuweisung_an_felder() {
        ok(&format!("{PUNKT}SOG AU p = Punkt(1, 2) OIDA\np.x = 5 OIDA\np.y += 0.5 OIDA\np = Punkt(0, 0) OIDA"));
        let f = fehler(&format!("{PUNKT}SOG AU p = Punkt(1, 2) OIDA\np.x = \"links\" OIDA"));
        assert_eq!(f.meldung, "'p.x' is a KOMMAZOI, do kaunst ka KETTN einetuan.");
        let f = fehler(&format!("{PUNKT}Punkt(1, 2).x = 5 OIDA"));
        assert!(f.meldung.starts_with("Do kaun ma nix zuaweisn."), "{}", f.meldung);
        let f = fehler("SOG AU s = \"a\" OIDA\ns -= \"b\" OIDA");
        assert_eq!(f.meldung, "A KETTN -= a KETTN? Des geht si ned aus.");
    }

    #[test]
    fn listen_werden_erkannt() {
        let programm = ok("SOG AU a = [1, 2, 3] OIDA\nSOG AU b = [1, 2.5] OIDA\nSOG AU c = [[\"x\"], []] OIDA\n\
                           SOG AU d = a[0] + LÄNGN(a) OIDA\nSOG AU e = c[0][0] OIDA");
        let typ = |n: usize| match &programm.haupt[n].art {
            AnweisungArt::Deklaration { wert, .. } => wert.typ,
            _ => unreachable!(),
        };
        let t = &programm.typen;
        assert_eq!(t.element(typ(0)), Some(Typ::Zoi));
        assert_eq!(t.element(typ(1)), Some(Typ::Kommazoi));
        assert_eq!(t.element(t.element(typ(2)).unwrap()), Some(Typ::Kettn));
        assert_eq!(typ(3), Typ::Zoi);
        assert_eq!(typ(4), Typ::Kettn);
    }

    #[test]
    fn leere_liste_braucht_einen_typ() {
        ok("SOG AU a LISTN VON ZOI = [] OIDA\nHAU EINE(a, 5) OIDA\na = [] OIDA");
        ok("FUNKTIAUN f(xs LISTN VON KOMMAZOI) GIBT ZRUCK LISTN VON KETTN\n GIB ZRUCK [] OIDA\nPASST SCHO\nSOG AU r = f([]) OIDA\nSOG AU s = f([1, 2]) OIDA");
        let f = fehler("SOG AU a = [] OIDA");
        assert!(f.meldung.starts_with("Bei [] waaß i ned, wos fia a LISTN des sei soll."), "{}", f.meldung);
        let f = fehler("SCHREIB(LÄNGN([])) OIDA");
        assert!(f.meldung.starts_with("Bei [] waaß i ned"), "{}", f.meldung);
    }

    #[test]
    fn listen_mit_fehlern() {
        let f = fehler("SOG AU a = [1, \"zwa\"] OIDA");
        assert_eq!(f.meldung, "In ana LISTN muass ollas vom gleichn Typ sei: do steht a KETTN, davua oba a ZOI.");
        let f = fehler("SOG AU a = [1, 2] OIDA\nSOG AU b = a[\"null\"] OIDA");
        assert_eq!(f.meldung, "De Stö in ana LISTN muass a ZOI sei, des do is oba a KETTN.");
        let f = fehler("SOG AU s = \"abc\" OIDA\nSOG AU b = s[0] OIDA");
        assert_eq!(f.meldung, "Mit [...] kummt ma nur in a LISTN eine, des do is oba a KETTN. Fia Texte gibt's STICKL.");
        let f = fehler("SOG AU a = [1, 2] OIDA\na[0] = \"x\" OIDA");
        assert_eq!(f.meldung, "'a[...]' is a ZOI, do kaunst ka KETTN einetuan.");
        let f = fehler("SOG AU a LISTN VON ZOI = [1.5] OIDA");
        assert_eq!(f.meldung, "'a' soll a LISTN VON ZOI sei, oba des do is a LISTN VON KOMMAZOI.");
    }

    #[test]
    fn listen_funktionen() {
        ok("SOG AU a = [1.5] OIDA\nHAU EINE(a, 2) OIDA\nDAZUA(a, 3.5) OIDA\nHAU AUSSE(a, 0) OIDA");
        let f = fehler("SOG AU a = [1] OIDA\nHAU EINE(a, \"zwa\") OIDA");
        assert_eq!(f.meldung, "In de LISTN ghört a ZOI eine, du gibst oba a KETTN her.");
        let f = fehler("HAU EINE(5, 1) OIDA");
        assert_eq!(f.meldung, "'HAU EINE' wü ois 1. Wert a LISTN, du gibst eam a ZOI.");
        let f = fehler("SOG AU a = [1] OIDA\nHAU AUSSE(a, 0.5) OIDA");
        assert_eq!(f.meldung, "De Stö in ana LISTN muass a ZOI sei, des do is oba a KOMMAZOI.");
        let f = fehler("SOG AU a = [1] OIDA\nHAU AUSSE(a) OIDA");
        assert_eq!(f.meldung, "'HAU AUSSE' wü 2 Werte hom, du gibst eam an Wert.");
    }

    #[test]
    fn fia_jede() {
        let programm = ok(&format!(
            "{PUNKT}SOG AU ps = [Punkt(1, 2)] OIDA\nFIA JEDE p IN ps TUA\n SCHREIB(p.x) OIDA\nPASST SCHO"
        ));
        let AnweisungArt::FiaJede { id, rumpf, .. } = &programm.haupt[1].art else { panic!() };
        let AnweisungArt::Schreib { argumente } = &rumpf[0].art else { panic!() };
        let AusdruckArt::Feld { objekt, .. } = &argumente[0].art else { panic!() };
        assert!(matches!(objekt.art, AusdruckArt::Variable { id: innen, .. } if innen == *id));
        assert_eq!(objekt.typ, Typ::Struktur(0));

        let f = fehler("FIA JEDE x IN 5 TUA PASST SCHO");
        assert_eq!(f.meldung, "FIA JEDE geht nur mit ana LISTN, des do is oba a ZOI.");
        let f = fehler("FIA JEDE x IN [1] TUA PASST SCHO\nSCHREIB(x) OIDA");
        assert!(f.meldung.contains("'x' kenn i ned"), "{}", f.meldung);
        ok("FIA JEDE x IN [1, 2] TUA WENN x = 1 DAUN WEIDA OIDA PASST SCHO HAU OB OIDA PASST SCHO");
    }

    #[test]
    fn strukturen_listen_und_verzeichnisse_vergleichen() {
        assert_eq!(typ_von("[1] == [1]"), Typ::Jona);
        assert_eq!(typ_von("[[\"a\"]] != [[\"b\"]]"), Typ::Jona);
        ok(&format!("{PUNKT}SOG AU a = Punkt(1, 2) = Punkt(1, 2) OIDA\nSOG AU b = [Punkt(1, 2)] != [Punkt(3, 4)] OIDA"));
        ok("SOG AU v = VAZEICHNIS VON ZOI UND KETTN() OIDA\nSOG AU g = v == v OIDA");
        // Die leere Liste nimmt den Typ der anderen Seite an, links wie rechts.
        ok("SOG AU l = [1] OIDA\nSOG AU a = l == [] OIDA\nSOG AU b = [] != l OIDA");
        // Objekte darin gehen (dasselbe Objekt oder nicht), Funktionen nicht.
        ok("KLASSE K\n x ZOI\nPASST SCHO\nSTRUKTUR S\n k K\nPASST SCHO\nSOG AU s = S(K(1)) OIDA\nSOG AU g = s == s OIDA");
        let f = fehler("STRUKTUR S\n f FUNKTIAUN() GIBT ZRUCK ZOI\nPASST SCHO\nFUNKTIAUN g(a S, b S) GIBT ZRUCK JONA\n GIB ZRUCK [a] == [b] OIDA\nPASST SCHO");
        assert_eq!(
            f.meldung,
            "A LISTN VON S == a LISTN VON S? Des geht ned, weu do a FUNKTIAUN() GIBT ZRUCK ZOI drinsteckt, und des kaun ma ned vergleichn."
        );
        // Verschiedene Typen und größer/kleiner gehen weiterhin nicht.
        let f = fehler("SOG AU a = [1] == [\"a\"] OIDA");
        assert_eq!(f.meldung, "A LISTN VON ZOI == a LISTN VON KETTN? Des geht si ned aus.");
        let f = fehler(&format!("{PUNKT}SOG AU a = Punkt(1, 2) < Punkt(1, 2) OIDA"));
        assert_eq!(f.meldung, "A Punkt < a Punkt? Des geht si ned aus.");
        // In einer Vorlage geht == jetzt auch mit einer Struktur.
        ok(&format!("{PUNKT}FUNKTIAUN gleich VON T(a T, b T) GIBT ZRUCK JONA\n GIB ZRUCK a == b OIDA\nPASST SCHO\nSCHREIB(gleich(Punkt(1, 2), Punkt(1, 2)), gleich([1], [1])) OIDA"));
    }

    #[test]
    fn zahl_auf_feste_kommastellen() {
        assert_eq!(typ_von("AUF STÖN(3.14159, 2)"), Typ::Kettn);
        // Wo eine KOMMAZOI verlangt ist, geht auch eine ZOI.
        assert_eq!(typ_von("AUF STÖN(7, 2)"), Typ::Kettn);
        assert_eq!(fehler("SCHREIB(AUF STÖN(\"x\", 2)) OIDA").meldung, "'AUF STÖN' wü ois 1. Wert a KOMMAZOI, du gibst eam a KETTN.");
        // Der Text mit eingesetzten Werten ist ein gewöhnlicher Text.
        assert_eq!(typ_von("$\"a {1 + 2} b {2.5:1} {WOAHR}\""), Typ::Kettn);
        assert_eq!(fehler("SCHREIB(ZOI([1])) OIDA").meldung, "Aus ana LISTN VON ZOI kaun i ka ZOI mochn.");
    }

    const WESEN: &str = "KLASSE Wesen\n name KETTN\n lebn ZOI = 100\n \
        FUNKTIAUN sog() GIBT ZRUCK KETTN\n  GIB ZRUCK SÖWA.name OIDA\n PASST SCHO\n \
        FUNKTIAUN lebt() GIBT ZRUCK JONA\n  GIB ZRUCK SÖWA.lebn > 0 OIDA\n PASST SCHO\nPASST SCHO\n\
        KLASSE Gegner ERBT VON Wesen\n staerke ZOI\n \
        FUNKTIAUN sog() GIBT ZRUCK KETTN\n  GIB ZRUCK DE OIDN.sog() + \"!\" OIDA\n PASST SCHO\nPASST SCHO\n";

    #[test]
    fn klassen_erben_felder_und_methoden() {
        let programm = ok(&format!(
            "{WESEN}SOG AU g = Gegner(\"Sepp\", 5) OIDA\nSCHREIB(g.name, g.lebn, g.staerke, g.lebt(), g.sog()) OIDA"
        ));
        let (wesen, gegner) = (&programm.typen.klassen[0], &programm.typen.klassen[1]);
        assert_eq!(gegner.eltern, Some(0));
        // Die geerbten Felder kommen zuerst; lebn hat einen eigenen Wert und wird nicht angegeben.
        let felder: Vec<(&str, bool)> = gegner.felder.iter().map(|f| (f.name.as_str(), f.hat_standard)).collect();
        assert_eq!(felder, vec![("name", false), ("lebn", true), ("staerke", false)]);
        // sog() ist überschrieben und braucht einen Platz in der Sprungtabelle, lebt() nicht.
        let methoden: Vec<(&str, u32, Option<usize>)> =
            gegner.methoden.iter().map(|m| (m.name.as_str(), m.klasse, m.platz)).collect();
        assert_eq!(methoden, vec![("sog", 1, Some(0)), ("lebt", 0, None)]);
        assert_eq!(wesen.methoden[0].platz, Some(0));
        assert_eq!((wesen.plaetze, gegner.plaetze), (1, 1));

        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert_eq!(wert.typ, Typ::Klasse(1));
        assert!(matches!(&wert.art, AusdruckArt::Neu { klasse: 1, argumente } if argumente.len() == 2));
        // In der Methode von Gegner ruft DE OIDN die Fassung von Wesen.
        let AnweisungArt::GibZruck { wert: Some(wert) } = &programm.klassen[1].methoden[0].rumpf[0].art else { panic!() };
        let AusdruckArt::Binaer { links, .. } = &wert.art else { panic!() };
        assert!(matches!(links.art, AusdruckArt::ElternAufruf { klasse: 0, .. }));
    }

    #[test]
    fn kind_passt_wo_die_eltern_verlangt_sind() {
        let programm = ok(&format!(
            "{WESEN}FUNKTIAUN zeig(w Wesen)\n SCHREIB(w.sog()) OIDA\nPASST SCHO\n\
             SOG AU w Wesen = Gegner(\"a\", 1) OIDA\nSOG AU olle = [Gegner(\"b\", 2), Wesen(\"c\")] OIDA\n\
             zeig(Gegner(\"d\", 3)) OIDA\nw = Gegner(\"e\", 4) OIDA\nSCHREIB(w == olle[0]) OIDA"
        ));
        // Im Baum steht der Typ, als der der Wert verwendet wird.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert_eq!(wert.typ, Typ::Klasse(0));
        assert!(matches!(&wert.art, AusdruckArt::Umwandlung { ziel: Typ::Klasse(0), innen } if innen.typ == Typ::Klasse(1)));
        // Verschiedene Klassen in einer Liste: Es gilt die nächste gemeinsame.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[1].art else { panic!() };
        assert_eq!(programm.typen.element(wert.typ), Some(Typ::Klasse(0)));

        // Umgekehrt geht es nicht, und eine Liste von Kindern ist keine Liste von Eltern.
        let f = fehler(&format!("{WESEN}SOG AU g Gegner = Wesen(\"a\") OIDA"));
        assert_eq!(f.meldung, "'g' soll a Gegner sei, oba des do is a Wesen.");
        let f = fehler(&format!("{WESEN}SOG AU gs = [Gegner(\"a\", 1)] OIDA\nSOG AU ws LISTN VON Wesen = gs OIDA"));
        assert!(f.meldung.contains("LISTN VON Wesen"), "{}", f.meldung);
        let f = fehler(&format!("{WESEN}SOG AU w Wesen = Gegner(\"a\", 1) OIDA\nSCHREIB(w.staerke) OIDA"));
        assert_eq!(f.meldung, "A Föd 'staerke' gibt's in 'Wesen' ned. Es gibt: name, lebn.");
    }

    #[test]
    fn methoden_ueberschreiben_nur_mit_gleichem_aufbau() {
        let f = fehler(
            "KLASSE A\n FUNKTIAUN f(x ZOI) GIBT ZRUCK ZOI\n  GIB ZRUCK x OIDA\n PASST SCHO\nPASST SCHO\n\
             KLASSE B ERBT VON A\n FUNKTIAUN f(x KOMMAZOI) GIBT ZRUCK ZOI\n  GIB ZRUCK 1 OIDA\n PASST SCHO\nPASST SCHO",
        );
        assert!(f.meldung.starts_with("De Methode 'f' in 'B' passt ned zu der in 'A'"), "{}", f.meldung);
        // Geschwister dürfen gleich heißende Methoden haben, die nichts miteinander zu tun haben.
        let programm = ok("KLASSE A\nPASST SCHO\n\
             KLASSE B ERBT VON A\n FUNKTIAUN f() GIBT ZRUCK ZOI\n  GIB ZRUCK 1 OIDA\n PASST SCHO\nPASST SCHO\n\
             KLASSE C ERBT VON A\n FUNKTIAUN f(x KETTN)\n PASST SCHO\nPASST SCHO");
        assert_eq!(programm.typen.klassen[1].methoden[0].platz, None);
        assert_eq!(programm.typen.klassen[0].plaetze, 0);
    }

    const SUCH: &str = "KLASSE Wesen\n name KETTN\n ziel VIELLEICHT Wesen = NIX\nPASST SCHO\n\
        FUNKTIAUN such(n ZOI) GIBT ZRUCK VIELLEICHT Wesen\n GIB ZRUCK NIX OIDA\nPASST SCHO\n\
        FUNKTIAUN teil(a ZOI, b ZOI) GIBT ZRUCK ZOI ODA FEHLA\n \
        WENN b == 0 DAUN\n  GIB ZRUCK FEHLA(\"na\") OIDA\n PASST SCHO\n GIB ZRUCK a / b OIDA\nPASST SCHO\n";

    /// Die Anweisung `SCHREIB(...)` an der Stelle und ihr erster Wert.
    fn geschrieben(anweisungen: &[Anweisung], stelle: usize) -> &Ausdruck {
        let AnweisungArt::Schreib { argumente } = &anweisungen[stelle].art else { panic!("{:?}", anweisungen[stelle]) };
        &argumente[0]
    }

    #[test]
    fn nach_draussen_gehen_nur_typen_die_die_laufzeit_versteht() {
        // Zahlen, Texte und Listen davon in beide Richtungen; zurück auch VIELLEICHT davon.
        ok("FUNKTIAUN a(x ZOI, t KETTN, l LISTN VON KETTN, z LISTN VON KOMMAZOI) GIBT ZRUCK LISTN VON KETTN VON DRAUSSN \"oida_a\" OIDA\n\
            FUNKTIAUN b(p KETTN) GIBT ZRUCK VIELLEICHT LISTN VON ZOI VON DRAUSSN \"oida_b\" OIDA\n\
            FUNKTIAUN c() GIBT ZRUCK VIELLEICHT KETTN VON DRAUSSN \"oida_c\" OIDA\n\
            FUNKTIAUN d(j JONA) GIBT ZRUCK LISTN VON ZOI VON DRAUSSN \"oida_d\" OIDA");
        for falsch in [
            "FUNKTIAUN a(l LISTN VON JONA) VON DRAUSSN \"oida_a\" OIDA",
            "FUNKTIAUN a(l LISTN VON LISTN VON ZOI) VON DRAUSSN \"oida_a\" OIDA",
            "FUNKTIAUN a() GIBT ZRUCK VIELLEICHT ZOI VON DRAUSSN \"oida_a\" OIDA",
            "FUNKTIAUN a(v VIELLEICHT KETTN) VON DRAUSSN \"oida_a\" OIDA",
            "FUNKTIAUN a() GIBT ZRUCK VIELLEICHT LISTN VON JONA VON DRAUSSN \"oida_a\" OIDA",
            "STRUKTUR P\n x ZOI\nPASST SCHO\nFUNKTIAUN a() GIBT ZRUCK P VON DRAUSSN \"oida_a\" OIDA",
        ] {
            let f = fehler(falsch);
            assert!(
                f.meldung.starts_with("Noch draußn gehn nur ZOI, KOMMAZOI, JONA, KETTN und LISTN von Zoin oda Texten; zruck a no VIELLEICHT KETTN und VIELLEICHT LISTN."),
                "{falsch}: {}",
                f.meldung
            );
        }
    }

    /// Ein paar Funktionen, die die Tests hier unten prüfen.
    const ZUM_TESTEN: &str = "FUNKTIAUN dopplt(n ZOI) GIBT ZRUCK ZOI\n GIB ZRUCK n * 2 OIDA\nPASST SCHO\n\
        FUNKTIAUN such(n ZOI) GIBT ZRUCK VIELLEICHT ZOI\n GIB ZRUCK n OIDA\nPASST SCHO\n\
        FUNKTIAUN heikl() GIBT ZRUCK ZOI ODA FEHLA\n GIB ZRUCK 1 OIDA\nPASST SCHO\n";

    #[test]
    fn aus_einem_test_wird_eine_funktion_die_einen_fehler_zurueckgeben_kann() {
        let programm = ok(&format!(
            "{ZUM_TESTEN}SOG AU draußn = 1 OIDA\n\
             TESTFOI \"da erste\"\n ERWOAT(dopplt(2) == 4) OIDA\n ERWOAT(dopplt(2) == 4) OIDA\n \
             SOG AU v = such(1) OIDA\n ERWOAT(v != NIX) OIDA\n SOG AU z ZOI = PROBIER heikl() OIDA\n \
             ERWOAT(v + z > 1 UND WOAHR) OIDA\n ERWOAT(\"a\" + \"b\" == \"ab\") OIDA\n GIB ZRUCK OIDA\nPASST SCHO\n\
             TESTFOI \"da zweite\"\nPASST SCHO"
        ));
        // Die Tests in der Reihenfolge, in der sie dastehen; jeder ist eine Funktion.
        let laeufe: Vec<(&str, &str)> = programm.test_laeufe.iter().map(|l| (l.funktion.as_str(), l.name.as_str())).collect();
        assert_eq!(laeufe, [("testfoi#0", "da erste"), ("testfoi#1", "da zweite")]);
        assert!(programm.tests.is_empty());
        let f = programm.funktionen.iter().find(|f| f.name == "testfoi#0").expect("der Test ist eine Funktion");
        // NIX ODA FEHLA: Darum geht PROBIER darin, und GIB ZRUCK ohne Wert heißt "passt".
        assert_eq!(programm.typen.wert_von(f.rueckgabe), Some(Typ::Nix));
        assert!(f.parameter.is_empty());

        // ERWOAT(dopplt(2) == 4): beide Seiten einmal in eine Variable, dann vergleichen; stimmt es
        // nicht, wird gemeldet (der Test, die Zeile, die zwei Werte) und der Test hört auf.
        let AnweisungArt::Folge(teile) = &f.rumpf[0].art else { panic!("{:?}", f.rumpf[0].art) };
        assert_eq!(teile.len(), 3);
        assert!(matches!(&teile[0].art, AnweisungArt::Deklaration { wert, .. } if wert.typ == Typ::Zoi));
        assert!(matches!(&teile[1].art, AnweisungArt::Deklaration { wert, .. } if matches!(wert.art, AusdruckArt::Zoi(4))));
        let AnweisungArt::Wenn { bedingung, dann, sunst } = &teile[2].art else { panic!() };
        assert!(matches!(&bedingung.art, AusdruckArt::Binaer { op: BinaerOp::Gleich, links, rechts }
            if matches!(links.art, AusdruckArt::Variable { .. }) && matches!(rechts.art, AusdruckArt::Variable { .. })));
        assert!(dann.is_empty());
        let geschrieben = |a: &Anweisung| -> Vec<String> {
            let AnweisungArt::Schreib { argumente } = &a.art else { panic!("{:?}", a.art) };
            argumente.iter().map(|w| if let AusdruckArt::Text(t) = &w.art { t.clone() } else { "<wert>".to_string() }).collect()
        };
        assert_eq!(geschrieben(&sunst[0]), ["  FOISCH  da erste (Zeile 12)"]);
        assert_eq!(geschrieben(&sunst[1]), ["          woa:   ", "<wert>", "==", "<wert>"]);
        let AnweisungArt::GibZruck { wert: Some(zruck) } = &sunst[2].art else { panic!() };
        assert_eq!(programm.typen.wert_von(zruck.typ), Some(Typ::Nix), "ein FEHLA, als NIX ODA FEHLA verpackt");

        // ERWOAT(v != NIX): Die Variable und das NIX bleiben stehen. Darum gilt v danach als da
        // (die Zeile mit "v + z" wäre sonst ein Fehler).
        let AnweisungArt::Folge(teile) = &f.rumpf[3].art else { panic!() };
        assert_eq!(teile.len(), 1);
        let AnweisungArt::Wenn { bedingung, sunst, .. } = &teile[0].art else { panic!() };
        assert!(matches!(bedingung.art, AusdruckArt::IstNix { ist: false, .. }));
        assert_eq!(geschrieben(&sunst[1]), ["          woa:   ", "<wert>"]);

        // Kein Vergleich: Dann gibt es keine zwei Werte zu zeigen.
        let AnweisungArt::Folge(teile) = &f.rumpf[5].art else { panic!() };
        let AnweisungArt::Wenn { sunst, .. } = &teile[0].art else { panic!() };
        assert_eq!(sunst.len(), 2);

        // Texte stehen in Anführungszeichen da (damit man Leerzeichen am Rand sieht).
        let AnweisungArt::Folge(teile) = &f.rumpf[6].art else { panic!() };
        let AnweisungArt::Wenn { sunst, .. } = &teile[2].art else { panic!() };
        let AnweisungArt::Schreib { argumente } = &sunst[1].art else { panic!() };
        assert!(matches!(&argumente[1].art, AusdruckArt::Binaer { op: BinaerOp::Plus, .. }) && argumente[1].typ == Typ::Kettn);
    }

    #[test]
    fn erwoat_geht_nur_direkt_in_einem_test() {
        const NUR_IM_TEST: &str = "ERWOAT geht nur direkt in an TESTFOI, ned in ana FUNKTIAUN und ned im Hauptprogramm.";
        assert_eq!(fehler("FUNKTIAUN f(x ZOI)\n ERWOAT(x > 0) OIDA\nPASST SCHO").meldung, NUR_IM_TEST);
        // Auch nach einem Test gilt im Hauptprogramm wieder: kein ERWOAT.
        assert_eq!(fehler("TESTFOI \"x\"\nPASST SCHO\nERWOAT(1 == 1) OIDA").meldung, NUR_IM_TEST);
        assert_eq!(fehler("KLASSE K\n FUNKTIAUN m()\n  ERWOAT(WOAHR) OIDA\n PASST SCHO\nPASST SCHO\nTESTFOI \"x\"\nPASST SCHO").meldung, NUR_IM_TEST);
        let f = fehler("TESTFOI \"x\"\n SOG AU f = FUNKTIAUN(a ZOI) GIBT ZRUCK ZOI\n  ERWOAT(a == 1) OIDA\n  GIB ZRUCK a OIDA\n PASST SCHO OIDA\nPASST SCHO");
        assert_eq!((f.meldung.as_str(), f.pos.zeile), (NUR_IM_TEST, 3));

        let f = fehler("TESTFOI \"x\"\n ERWOAT(5) OIDA\nPASST SCHO");
        assert_eq!(f.meldung, "Noch ERWOAT brauch i a JONA (WOAHR oda FOISCH), des do is oba a ZOI.");
        let f = fehler("TESTFOI \"x\"\n ERWOAT(1 == \"ans\") OIDA\nPASST SCHO");
        assert_eq!(f.meldung, "A ZOI == a KETTN? Des geht si ned aus.");
        // Ein Test sieht vom Hauptprogramm nichts (es läuft beim Testen ja nicht).
        let f = fehler("SOG AU draußn = 5 OIDA\nTESTFOI \"x\"\n ERWOAT(draußn == 5) OIDA\nPASST SCHO");
        assert_eq!(f.meldung, "'draußn' kenn i ned. Host des mit SOG AU augsogt?");
        let f = fehler("TESTFOI \"x\"\n GIB ZRUCK 5 OIDA\nPASST SCHO");
        assert!(f.meldung.starts_with("A TESTFOI gibt kan Wert zruck. GIB ZRUCK OIDA allanig hört auf"), "{}", f.meldung);
        // Was ein Test sonst falsch macht, wird gemeldet wie überall, auch ohne dass er läuft.
        let f = fehler("TESTFOI \"x\"\n SOG AU a ZOI = \"na\" OIDA\nPASST SCHO");
        assert_eq!(f.meldung, "'a' soll a ZOI sei, oba des do is a KETTN.");
        // Zwei Tests dürfen gleich heißen, und zwei ERWOAT im selben Block stören einander nicht.
        ok("TESTFOI \"x\"\n ERWOAT(1 + 1 == 2) OIDA\n ERWOAT(2 + 2 == 4) OIDA\nPASST SCHO\nTESTFOI \"x\"\nPASST SCHO");
    }

    /// Was die Bibliothek `nebnbei` für die Tests hier hergibt.
    const NEBNBEI: &str = "STRUKTUR Aufgab VON T\n numma ZOI\nPASST SCHO\n\
        STRUKTUR Kanal VON T\n numma ZOI\nPASST SCHO\n\
        FUNKTIAUN neicha_kanal VON T() GIBT ZRUCK Kanal VON T VON DRAUSSN \"oida_kanal_neu\" OIDA\n\
        FUNKTIAUN schick_eine VON T(kanal Kanal VON T, wert T) VON DRAUSSN \"oida_kanal_schicken\" OIDA\n\
        FUNKTIAUN hol_aussa VON T(kanal Kanal VON T) GIBT ZRUCK T VON DRAUSSN \"oida_kanal_holen\" OIDA\n\
        FUNKTIAUN aussa_bis VON T(kanal Kanal VON T, ms ZOI) GIBT ZRUCK VIELLEICHT T VON DRAUSSN \"oida_kanal_holen_bis\" OIDA\n\
        FUNKTIAUN is_fertig VON T(aufgab Aufgab VON T) GIBT ZRUCK JONA VON DRAUSSN \"oida_nebnbei_fertig\" OIDA\n\
        KLASSE Viech\n nam KETTN\n FUNKTIAUN sog() GIBT ZRUCK KETTN\n  GIB ZRUCK SÖWA.nam OIDA\n PASST SCHO\nPASST SCHO\n\
        STRUKTUR Stoi\n viecha LISTN VON Viech\nPASST SCHO\n\
        FUNKTIAUN rechne(a ZOI, t KETTN) GIBT ZRUCK KETTN\n GIB ZRUCK t OIDA\nPASST SCHO\n\
        FUNKTIAUN stü()\nPASST SCHO\n\
        FUNKTIAUN kaun_schiefgeh() GIBT ZRUCK ZOI ODA FEHLA\n GIB ZRUCK 1 OIDA\nPASST SCHO\n\
        FUNKTIAUN mach_viech() GIBT ZRUCK Viech\n GIB ZRUCK Viech(\"x\") OIDA\nPASST SCHO\n\
        FUNKTIAUN streichl(v Viech)\nPASST SCHO\n\
        FUNKTIAUN zöh(s Stoi, n ZOI)\nPASST SCHO\n\
        FUNKTIAUN ruaf(wos FUNKTIAUN() GIBT ZRUCK ZOI)\nPASST SCHO\n";

    #[test]
    fn nebenbei_gibt_eine_aufgabe_und_warten_ihr_ergebnis() {
        let programm = ok(&format!(
            "{NEBNBEI}SOG AU a = NEBNBEI rechne(1, \"x\") OIDA\nSOG AU t KETTN = WOAT AUF a OIDA\n\
             SOG AU olle LISTN VON Aufgab VON KETTN = [a, NEBNBEI rechne(2, \"y\")] OIDA\n\
             SOG AU s = NEBNBEI stü() OIDA\nWOAT AUF s OIDA\nNEBNBEI stü() OIDA\nSCHREIB(is_fertig(s), is_fertig(a)) OIDA\n\
             SOG AU z ZOI = WOAT AUF NEBNBEI kaun_schiefgeh() ODA HOID 0 OIDA\n\
             SOG AU v Viech = WOAT AUF NEBNBEI mach_viech() OIDA\n\
             SOG AU zwa = LÄNGN(WOAT AUF a + WOAT AUF olle[1]) OIDA"
        ));
        // Der Typ von NEBNBEI f() ist die Vorlage aus der Bibliothek, mit dem, was f zurückgibt.
        let namen: Vec<&str> = programm.typen.strukturen.iter().map(|s| s.name.as_str()).collect();
        for name in ["Aufgab VON KETTN", "Aufgab VON nix", "Aufgab VON ZOI ODA FEHLA", "Aufgab VON Viech"] {
            assert!(namen.contains(&name), "{name} fehlt in {namen:?}");
        }

        let f = fehler("FUNKTIAUN ans() GIBT ZRUCK ZOI\n GIB ZRUCK 1 OIDA\nPASST SCHO\nSOG AU a = NEBNBEI ans() OIDA");
        assert_eq!(f.meldung, "Fia NEBNBEI brauchst de Bibliothek dazua. Schreib gaunz obn in de Datei: BRAUCH nebnbei OIDA");
        // Einen Fehler darf man auch hier nicht einfach wegwerfen.
        let f = fehler(&format!("{NEBNBEI}SOG AU a = NEBNBEI kaun_schiefgeh() OIDA\nWOAT AUF a OIDA"));
        assert!(f.meldung.starts_with("Do kaun wos schiefgehn"), "{}", f.meldung);
        for falsch in ["WOAT AUF 5", "WOAT AUF rechne(1, \"x\")", "WOAT AUF [1]"] {
            let f = fehler(&format!("{NEBNBEI}SOG AU x = {falsch} OIDA"));
            assert!(f.meldung.starts_with("WOAT AUF wü a Aufgab hom (des, wos NEBNBEI zruckgibt), do steht oba"), "{}", f.meldung);
        }
        let f = fehler(&format!("{NEBNBEI}SOG AU x ZOI = WOAT AUF NEBNBEI rechne(1, \"x\") OIDA"));
        assert_eq!(f.meldung, "'x' soll a ZOI sei, oba des do is a KETTN.");
    }

    #[test]
    fn nebenbei_nimmt_nur_funktionen_mit_namen_und_werte_die_sich_kopieren_lassen() {
        for falsch in [
            "SOG AU v = Viech(\"x\") OIDA\nSOG AU a = NEBNBEI v.sog() OIDA",
            "SOG AU f = FUNKTIAUN(x ZOI) => x OIDA\nSOG AU a = NEBNBEI f(1) OIDA",
            "SOG AU a = NEBNBEI 5 OIDA",
            "SOG AU a = NEBNBEI Viech(\"x\") OIDA",
            "SOG AU a = NEBNBEI LÄNGN(\"x\") OIDA",
        ] {
            let f = fehler(&format!("{NEBNBEI}{falsch}"));
            assert!(f.meldung.starts_with("Hinta NEBNBEI ghört da Aufruf von ana FUNKTIAUN mit Nom"), "{falsch}: {}", f.meldung);
        }
        let f = fehler(&format!("{NEBNBEI}SOG AU a = NEBNBEI streichl(Viech(\"x\")) OIDA"));
        assert!(f.meldung.starts_with("A Viech kaun ned zu an aundan Thread (bei NEBNBEI streichl). Zwa Threads teiln si nie an Wert"), "{}", f.meldung);
        assert!(f.meldung.ends_with("Fia a KLASSE schreibst da a STRUKTUR mit dem, wos drübn braucht wird."), "{}", f.meldung);
        let f = fehler(&format!("{NEBNBEI}SOG AU a = NEBNBEI zöh(Stoi([]), 2) OIDA"));
        assert!(f.meldung.starts_with("A Stoi kaun ned zu an aundan Thread (bei NEBNBEI zöh), weu do a Viech drinsteckt."), "{}", f.meldung);
        let f = fehler(&format!("{NEBNBEI}FUNKTIAUN ans() GIBT ZRUCK ZOI\n GIB ZRUCK 1 OIDA\nPASST SCHO\nSOG AU a = NEBNBEI ruaf(ans) OIDA"));
        assert!(f.meldung.starts_with("A FUNKTIAUN() GIBT ZRUCK ZOI kaun ned zu an aundan Thread (bei NEBNBEI ruaf)."), "{}", f.meldung);
        // Die Werte werden geprüft wie bei jedem Aufruf.
        let f = fehler(&format!("{NEBNBEI}SOG AU a = NEBNBEI rechne(\"x\", \"y\") OIDA"));
        assert_eq!(f.meldung, "'rechne' wü ois 1. Wert a ZOI, du gibst eam a KETTN.");
        let f = fehler(&format!("{NEBNBEI}SOG AU a = NEBNBEI gibts_ned() OIDA"));
        assert_eq!(f.meldung, "De FUNKTIAUN 'gibts_ned' kenn i ned.");
    }

    #[test]
    fn vorlagen_von_draussen_nehmen_was_sich_kopieren_laesst() {
        let programm = ok(&format!(
            "{NEBNBEI}STRUKTUR P\n x ZOI\n l LISTN VON KETTN\nPASST SCHO\n\
             SOG AU k = neicha_kanal VON P() OIDA\nschick_eine(k, P(1, [])) OIDA\nSOG AU p P = hol_aussa(k) OIDA\n\
             SOG AU v VIELLEICHT P = aussa_bis(k, 5) OIDA\n\
             SOG AU kk = neicha_kanal VON Kanal VON P() OIDA\nschick_eine(kk, k) OIDA\n\
             SOG AU kv = neicha_kanal VON VAZEICHNIS VON ZOI UND P() OIDA"
        ));
        // In der Fassung steht, welche Werte als Zeiger mit Beschreibung reisen: was in der Vorlage ein offener Typ war.
        let fassung = |name: &str| programm.funktionen.iter().find(|f| f.name == name).unwrap_or_else(|| panic!("{name} fehlt"));
        assert_eq!(fassung("schick_eine VON P").per_zeiger, [true, true, false]);
        assert_eq!(fassung("aussa_bis VON P").per_zeiger, [true, false, true]);
        assert_eq!(fassung("neicha_kanal VON P").per_zeiger, [true]);

        let f = fehler(&format!("{NEBNBEI}SOG AU k = neicha_kanal VON Viech() OIDA\nschick_eine(k, Viech(\"x\")) OIDA"));
        assert!(f.meldung.starts_with("A Viech kaun ned zu an aundan Thread (bei 'schick_eine')."), "{}", f.meldung);
        assert_eq!(f.pos.zeile as usize, NEBNBEI.lines().count() + 2);
        let f = fehler(&format!("{NEBNBEI}SOG AU k = neicha_kanal VON Stoi() OIDA\nSOG AU s = hol_aussa(k) OIDA"));
        assert!(f.meldung.starts_with("A Stoi kaun ned zu an aundan Thread (bei 'hol_aussa'), weu do a Viech drinsteckt."), "{}", f.meldung);
        let f = fehler(&format!("{NEBNBEI}SOG AU k = neicha_kanal VON ZOI() OIDA\nschick_eine(k, \"x\") OIDA"));
        assert_eq!(f.meldung, "'schick_eine VON ZOI' wü ois 2. Wert a ZOI, du gibst eam a KETTN.");
        // Bei einer Funktion mit VON kann der Typ dabeistehen; lässt er sich nicht ablesen, muss er das.
        let f = fehler(&format!("{NEBNBEI}SOG AU k = neicha_kanal() OIDA"));
        assert_eq!(
            f.meldung,
            "Bei 'neicha_kanal' waaß i ned, wos 'T' sei soll: Aus de Werte in da Klammer geht's ned hervua. Schreib's dazua: neicha_kanal VON ...(...)"
        );
        let f = fehler(&format!("{NEBNBEI}SOG AU k = neicha_kanal VON ZOI UND KETTN() OIDA"));
        assert_eq!(f.meldung, "'neicha_kanal' braucht an Typ (T), du gibst 2.");
        let f = fehler(&format!("{NEBNBEI}SOG AU k = neicha_kanal VON ZOI(5) OIDA"));
        assert_eq!(f.meldung, "'neicha_kanal VON ZOI' wü kan Wert hom, du gibst eam an Wert.");
        // Auch bei einer gewöhnlichen Vorlage geht der Typ dazu.
        ok("FUNKTIAUN laar VON T() GIBT ZRUCK LISTN VON T\n SOG AU l LISTN VON T = [] OIDA\n GIB ZRUCK l OIDA\nPASST SCHO\n\
            SOG AU l LISTN VON KETTN = laar VON KETTN() OIDA");
        // Ohne offenen Typ bleibt es bei dem, was die Laufzeit direkt versteht.
        let f = fehler("STRUKTUR P\n x ZOI\nPASST SCHO\nFUNKTIAUN a VON T(p P, w T) VON DRAUSSN \"oida_a\" OIDA\na(P(1), 2) OIDA");
        assert!(f.meldung.starts_with("Noch draußn gehn nur"), "{}", f.meldung);
    }

    #[test]
    fn vielleicht_typen() {
        let programm = ok(&format!(
            "{SUCH}SOG AU w = such(1) OIDA\nSOG AU z VIELLEICHT ZOI = NIX OIDA\nSOG AU l = [1, NIX] OIDA\n\
             SOG AU t VIELLEICHT KETTN = \"do\" OIDA"
        ));
        let typ = |n: usize| match &programm.haupt[n].art {
            AnweisungArt::Deklaration { wert, .. } => wert.typ,
            _ => panic!(),
        };
        // Ein Objekt oder Text, der fehlen kann, bleibt ein Zeiger; eine Zahl bekommt einen Merker.
        assert!(matches!(typ(0), Typ::Vielleicht { zeiger: true, .. }));
        assert_eq!(programm.typen.innen(typ(0)), Some(Typ::Klasse(0)));
        assert!(matches!(typ(1), Typ::Vielleicht { zeiger: false, .. }));
        assert_eq!(programm.typen.innen(typ(1)), Some(Typ::Zoi));
        // NIX in einer Liste: Dann darf überall darin etwas fehlen.
        assert_eq!(programm.typen.element(typ(2)), Some(typ(1)));
        // Ein echter Wert wird eingepackt.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[3].art else { panic!() };
        assert!(matches!(&wert.art, AusdruckArt::Umwandlung { innen, .. } if innen.typ == Typ::Kettn));

        let f = fehler("SOG AU x = NIX OIDA");
        assert!(f.meldung.starts_with("Bei NIX waaß i ned, wos do fehln soll."), "{}", f.meldung);
        let f = fehler("SOG AU x ZOI = NIX OIDA");
        assert_eq!(f.meldung, "'x' soll a ZOI sei, oba des do is NIX.");
        let f = fehler("STRUKTUR Knoten\n naechster VIELLEICHT Knoten\nPASST SCHO");
        assert!(f.meldung.contains("kaun si ned söwa enthoitn"), "{}", f.meldung);
    }

    #[test]
    fn erst_nachschauen_dann_verwenden() {
        let f = fehler(&format!("{SUCH}SOG AU w = such(1) OIDA\nSCHREIB(w.name) OIDA"));
        assert_eq!(f.meldung, "'w' kunnt NIX sei. Schau z'erst noch: WENN w != NIX DAUN ... (oda nimm ODA HOID).");

        // Im Block nach der Frage ist w ein Wesen, danach wieder nicht.
        let programm = ok(&format!(
            "{SUCH}SOG AU w = such(1) OIDA\nWENN w != NIX DAUN\n SCHREIB(w.name) OIDA\nSUNST\n SCHREIB(w) OIDA\nPASST SCHO\nSCHREIB(w) OIDA"
        ));
        let AnweisungArt::Wenn { bedingung, dann, sunst } = &programm.haupt[1].art else { panic!() };
        assert!(matches!(&bedingung.art, AusdruckArt::IstNix { ist: false, .. }));
        let AusdruckArt::Feld { objekt, .. } = &geschrieben(dann, 0).art else { panic!() };
        assert!(matches!(objekt.art, AusdruckArt::Sicher { .. }));
        assert_eq!(objekt.typ, Typ::Klasse(0));
        assert!(matches!(geschrieben(sunst, 0).art, AusdruckArt::Variable { .. }));
        assert!(matches!(geschrieben(&programm.haupt, 2).art, AusdruckArt::Variable { .. }));

        // Wer bei NIX aufhört, hat danach sicher etwas.
        ok(&format!(
            "{SUCH}FUNKTIAUN f() GIBT ZRUCK KETTN\n SOG AU w = such(1) OIDA\n \
             WENN w == NIX DAUN\n  GIB ZRUCK \"\" OIDA\n PASST SCHO\n GIB ZRUCK w.name OIDA\nPASST SCHO"
        ));
        // Rechts von UND gilt, was links gefragt wurde; rechts von ODA das Gegenteil.
        ok(&format!("{SUCH}SOG AU w = such(1) OIDA\nSCHREIB(w != NIX UND w.name == \"a\", w == NIX ODA w.name == \"a\") OIDA"));
        let f = fehler(&format!("{SUCH}SOG AU w = such(1) OIDA\nSCHREIB(w != NIX ODA w.name == \"a\") OIDA"));
        assert!(f.meldung.starts_with("'w' kunnt NIX sei."), "{}", f.meldung);
        // In einer Schleife mit HAU OB und WEIDA.
        ok(&format!(
            "{SUCH}FIA i VON 1 BIS 3 TUA\n SOG AU w = such(i) OIDA\n WENN w == NIX DAUN\n  WEIDA OIDA\n PASST SCHO\n SCHREIB(w.name) OIDA\nPASST SCHO"
        ));
    }

    #[test]
    fn zuweisen_hebt_die_sicherheit_auf() {
        let f = fehler(&format!(
            "{SUCH}SOG AU w = such(1) OIDA\nWENN w != NIX DAUN\n w = such(2) OIDA\n SCHREIB(w.name) OIDA\nPASST SCHO"
        ));
        assert_eq!(f.pos.zeile, 17, "{f:?}");
        // Umgekehrt: Nach einem echten Wert steht fest, dass etwas da ist.
        ok(&format!("{SUCH}SOG AU w = such(1) OIDA\nw = Wesen(\"a\") OIDA\nSCHREIB(w.name) OIDA"));
        // In einer Schleife zählt auch, was weiter unten zugewiesen wird: Beim
        // zweiten Durchlauf könnte es schon NIX sein.
        let f = fehler(&format!(
            "{SUCH}SOG AU w = such(1) OIDA\nWENN w != NIX DAUN\n SOLONG WOAHR TUA\n  SCHREIB(w.name) OIDA\n  w = NIX OIDA\n PASST SCHO\nPASST SCHO"
        ));
        assert_eq!(f.pos.zeile, 17, "{f:?}");
        // Die Kette entlang: Die Bedingung der Schleife fragt jedes Mal neu.
        ok(&format!("{SUCH}SOG AU w = such(1) OIDA\nSOLONG w != NIX TUA\n SCHREIB(w.name) OIDA\n w = w.ziel OIDA\nPASST SCHO"));
    }

    #[test]
    fn auch_bei_feldern_steht_fest_dass_sie_nicht_nix_sind() {
        // Dasselbe Programm mit verschiedenen Zeilen zwischen dem Nachschauen und dem Verwenden.
        let mit = |dazwischen: &str| {
            format!(
                "{SUCH}FUNKTIAUN moch_wos()\n SCHREIB(1) OIDA\nPASST SCHO\nFUNKTIAUN ans() GIBT ZRUCK KETTN\n GIB ZRUCK \"1\" OIDA\nPASST SCHO\n\
                 SOG AU w = Wesen(\"a\") OIDA\nSOG AU v = Wesen(\"b\") OIDA\n\
                 WENN w.ziel != NIX DAUN\n{dazwischen} SCHREIB(w.ziel.name) OIDA\nPASST SCHO"
            )
        };
        let geht = |dazwischen: &str| drop(ok(&mit(dazwischen)));
        let geht_nicht = |dazwischen: &str| {
            let f = fehler(&mit(dazwischen));
            assert!(f.meldung.starts_with("Des kunnt NIX sei."), "{dazwischen}: {}", f.meldung);
        };
        // Gleich danach, nach einer Ausgabe, und nach einer Zuweisung an etwas ganz anderes.
        geht("");
        geht(" SCHREIB(w.ziel.name, w.name) OIDA\n");
        geht(" w.name = \"c\" OIDA\n SOG AU x = 3 OIDA\n x = 4 OIDA\n");
        // Ein Feld von dem, was sicher da ist, darf man ändern (es heißt anders als das, worauf es ankommt).
        geht(" w.ziel.name = \"neich\" OIDA\n");
        // Nach einem Aufruf (er könnte das Feld ändern) steht nichts mehr fest; auch nicht bei einer Methode
        // und nicht bei einem neuen Objekt.
        geht_nicht(" moch_wos() OIDA\n");
        geht_nicht(" SOG AU u = Wesen(\"c\") OIDA\n");
        // In einem Ausdruck zählt die Reihenfolge: erst lesen, dann rufen geht; umgekehrt nicht.
        ok(&mit(" SCHREIB(w.ziel.name + ans()) OIDA\n").replace("\n SCHREIB(w.ziel.name) OIDA\nPASST SCHO", "\nPASST SCHO"));
        geht_nicht(" SCHREIB(ans()) OIDA\n");
        let f = fehler(&mit(" SCHREIB(ans() + w.ziel.name) OIDA\n").replace("\n SCHREIB(w.ziel.name) OIDA\nPASST SCHO", "\nPASST SCHO"));
        assert!(f.meldung.starts_with("Des kunnt NIX sei."), "{}", f.meldung);
        // Eine Zuweisung an ein Feld mit demselben Namen, auch bei einem anderen Objekt (v könnte dasselbe sein wie w).
        geht_nicht(" v.ziel = NIX OIDA\n");
        geht_nicht(" w.ziel = NIX OIDA\n");
        geht_nicht(" w.ziel.ziel = NIX OIDA\n");
        // Die Variable selbst bekommt etwas anderes.
        geht_nicht(" w = v OIDA\n");
        // In einer Schleife steht es nicht fest (beim zweiten Durchlauf kann es anders sein), außer man schaut drinnen nach.
        let ohne_schluss = |dazwischen: &str| mit(dazwischen).replace("\n SCHREIB(w.ziel.name) OIDA\nPASST SCHO", "\nPASST SCHO");
        let f = fehler(&ohne_schluss(" SOLONG WOAHR TUA\n  SCHREIB(w.ziel.name) OIDA\n PASST SCHO\n"));
        assert!(f.meldung.starts_with("Des kunnt NIX sei."), "{}", f.meldung);
        ok(&ohne_schluss(" SOLONG w.ziel != NIX TUA\n  SCHREIB(w.ziel.name) OIDA\n  w.ziel = NIX OIDA\n PASST SCHO\n"));
        // Auch nach der Schleife steht es nicht mehr fest: Ihr Inhalt könnte das Feld geändert haben.
        geht_nicht(" SOLONG WOAHR TUA\n  SCHREIB(1) OIDA\n PASST SCHO\n");
        // Was in einem Zweig nachgeschaut wurde, gilt danach nicht.
        let f = fehler(&format!("{SUCH}SOG AU w = Wesen(\"a\") OIDA\nWENN w.ziel != NIX DAUN\n SCHREIB(1) OIDA\nPASST SCHO\nSCHREIB(w.ziel.name) OIDA"));
        assert!(f.meldung.starts_with("Des kunnt NIX sei."), "{}", f.meldung);
        // Wer bei NIX aufhört, hat danach sicher etwas; und in der Bedingung selbst gilt es rechts vom UND.
        ok(&format!("{SUCH}FUNKTIAUN f(w Wesen) GIBT ZRUCK KETTN\n WENN w.ziel == NIX DAUN\n  GIB ZRUCK \"\" OIDA\n PASST SCHO\n GIB ZRUCK w.ziel.name OIDA\nPASST SCHO"));
        ok(&format!("{SUCH}SOG AU w = Wesen(\"a\") OIDA\nSCHREIB(w.ziel != NIX UND w.ziel.name == \"b\") OIDA"));
        // Zwei Stück weit: jedes einzeln.
        ok(&format!("{SUCH}SOG AU w = Wesen(\"a\") OIDA\nWENN w.ziel != NIX UND w.ziel.ziel != NIX DAUN\n SCHREIB(w.ziel.ziel.name) OIDA\nPASST SCHO"));
        let f = fehler(&format!("{SUCH}SOG AU w = Wesen(\"a\") OIDA\nWENN w.ziel != NIX DAUN\n SCHREIB(w.ziel.ziel.name) OIDA\nPASST SCHO"));
        assert!(f.meldung.starts_with("Des kunnt NIX sei."), "{}", f.meldung);
        // Ein Feld mit SCHWOCH kann jederzeit NIX werden: Dort hilft Nachschauen nicht, nur eine Variable.
        let schwach = "KLASSE Knotn\n nam KETTN\n voda SCHWOCH Knotn\nPASST SCHO\nSOG AU k = Knotn(\"a\") OIDA\n";
        let f = fehler(&format!("{schwach}WENN k.voda != NIX DAUN\n SCHREIB(k.voda.nam) OIDA\nPASST SCHO"));
        assert!(f.meldung.starts_with("Des kunnt NIX sei."), "{}", f.meldung);
        ok(&format!("{schwach}SOG AU v = k.voda OIDA\nWENN v != NIX DAUN\n SCHREIB(v.nam) OIDA\nPASST SCHO"));
    }

    #[test]
    fn oda_hoid() {
        let programm = ok(&format!("{SUCH}SOG AU a = such(1) ODA HOID Wesen(\"neamd\") OIDA\nSOG AU b = teil(1, 0) ODA HOID 7 OIDA"));
        let typ = |n: usize| match &programm.haupt[n].art {
            AnweisungArt::Deklaration { wert, .. } => wert.typ,
            _ => panic!(),
        };
        assert_eq!((typ(0), typ(1)), (Typ::Klasse(0), Typ::Zoi));
        let f = fehler("SOG AU a = 5 ODA HOID 6 OIDA");
        assert_eq!(f.meldung, "Vua ODA HOID ghört wos, des NIX oda a FEHLA sei kunnt, a Stö in ana LISTN (liste[i]) oda a Teilung vo gaunze Zoin (a / b). Des do is oba a ZOI.");
        let f = fehler(&format!("{SUCH}SOG AU a = teil(1, 2) ODA HOID \"zwa\" OIDA"));
        assert_eq!(f.meldung, "Noch ODA HOID brauch i a ZOI, des do is oba a KETTN.");
    }

    #[test]
    fn fehler_muss_man_behandeln() {
        let f = fehler(&format!("{SUCH}teil(1, 2) OIDA"));
        assert!(f.meldung.starts_with("Do kaun wos schiefgehn, des derfst ned afoch wegschmeißn."), "{}", f.meldung);
        let f = fehler(&format!("{SUCH}SCHREIB(teil(1, 2) + 1) OIDA"));
        assert!(f.meldung.contains("Do kunnt a FEHLA drin sei"), "{}", f.meldung);
        // Auffangen, mit und ohne Namen.
        let programm = ok(&format!(
            "{SUCH}PROBIER q = teil(1, 2)\n SCHREIB(q + 1) OIDA\nWONNS SCHIEFGEHT f\n SCHREIB(f.meldung) OIDA\nPASST SCHO\n\
             PROBIER teil(1, 2)\nWONNS SCHIEFGEHT\nPASST SCHO"
        ));
        let AnweisungArt::Probier { id, fehler_id, dann, sunst, .. } = &programm.haupt[0].art else { panic!() };
        assert_ne!(id, fehler_id);
        assert_eq!(geschrieben(dann, 0).typ, Typ::Zoi);
        assert_eq!(geschrieben(sunst, 0).typ, Typ::Kettn);
        // q gilt nur im ersten Block, f nur im zweiten.
        let f = fehler(&format!(
            "{SUCH}PROBIER q = teil(1, 2)\n SCHREIB(q) OIDA\nWONNS SCHIEFGEHT f\n SCHREIB(q) OIDA\nPASST SCHO"
        ));
        assert!(f.meldung.starts_with("'q' kenn i ned"), "{}", f.meldung);
    }

    #[test]
    fn probier_gibt_den_fehler_weiter() {
        let programm = ok(&format!(
            "{SUCH}FUNKTIAUN f() GIBT ZRUCK KETTN ODA FEHLA\n SOG AU q = PROBIER teil(1, 2) OIDA\n GIB ZRUCK KETTN(q) OIDA\nPASST SCHO\n\
             FUNKTIAUN g() GIBT ZRUCK NIX ODA FEHLA\n PROBIER f() OIDA\n WENN WOAHR DAUN\n  GIB ZRUCK OIDA\n PASST SCHO\nPASST SCHO"
        ));
        let f = &programm.funktionen[2];
        let AnweisungArt::Deklaration { wert, .. } = &f.rumpf[0].art else { panic!() };
        assert!(matches!(wert.art, AusdruckArt::Probier { .. }));
        assert_eq!(wert.typ, Typ::Zoi);
        // Der Text wird beim Zurückgeben in "Wert oder Fehler" eingepackt.
        let AnweisungArt::GibZruck { wert: Some(wert) } = &f.rumpf[1].art else { panic!() };
        assert_eq!(wert.typ, f.rueckgabe);
        assert_eq!(programm.typen.wert_von(f.rueckgabe), Some(Typ::Kettn));
        assert_eq!(programm.typen.wert_von(programm.funktionen[3].rueckgabe), Some(Typ::Nix));

        let f = fehler(&format!("{SUCH}SOG AU q = PROBIER teil(1, 2) OIDA"));
        assert!(f.meldung.starts_with("PROBIER gibt an FEHLA weida. Des geht nur in ana FUNKTIAUN"), "{}", f.meldung);
        let f = fehler(&format!(
            "{SUCH}FUNKTIAUN f() GIBT ZRUCK ZOI ODA FEHLA\n GIB ZRUCK 1 OIDA\nPASST SCHO\nFUNKTIAUN g() GIBT ZRUCK ZOI ODA FEHLA\n SCHREIB(PROBIER f()) OIDA\n GIB ZRUCK 1 OIDA\nPASST SCHO"
        ));
        assert!(f.meldung.starts_with("PROBIER muass gaunz vuan stehn"), "{}", f.meldung);
        // Ein Wert ODA FEHLA braucht auf jedem Weg ein GIB ZRUCK, NIX ODA FEHLA nicht.
        let f = fehler("FUNKTIAUN f() GIBT ZRUCK ZOI ODA FEHLA\nPASST SCHO");
        assert!(f.meldung.contains("ned jeda Weg hört mit GIB ZRUCK auf"), "{}", f.meldung);
        ok("FUNKTIAUN f() GIBT ZRUCK NIX ODA FEHLA\nPASST SCHO");
    }

    #[test]
    fn funktionen_als_werte() {
        let programm = ok("FUNKTIAUN doppelt(x ZOI) GIBT ZRUCK ZOI\n GIB ZRUCK x * 2 OIDA\nPASST SCHO\n\
             SOG AU f = doppelt OIDA\nSOG AU a = 5 OIDA\nSOG AU t = \"x\" OIDA\n\
             SOG AU g = FUNKTIAUN(x ZOI) => x + a + LÄNGN(t) + a OIDA\nSOG AU h = FUNKTIAUN(x ZOI) => x OIDA\n\
             SCHREIB(f(1), g(2), h(3)) OIDA");
        let wert = |n: usize| match &programm.haupt[n].art {
            AnweisungArt::Deklaration { wert, .. } => wert,
            _ => panic!(),
        };
        // Eine Funktion mit Namen als Wert; alle drei haben denselben Typ.
        assert!(matches!(&wert(0).art, AusdruckArt::FunktionsWert { name } if name == "doppelt"));
        assert_eq!(wert(0).typ, wert(3).typ);
        assert_eq!(wert(3).typ, wert(4).typ);
        let f = programm.typen.funktions_typ(wert(0).typ).unwrap();
        assert_eq!((f.parameter.clone(), f.rueckgabe), (vec![Typ::Zoi], Typ::Zoi));
        // g nimmt a und t mit, jedes einmal; h nichts. Drinnen haben sie eigene Nummern.
        let AusdruckArt::Lambda { fang, nummer, funktion, .. } = &wert(3).art else { panic!() };
        let namen: Vec<(&str, Typ)> = fang.iter().map(|f| (f.name.as_str(), f.typ)).collect();
        assert_eq!(namen, vec![("a", Typ::Zoi), ("t", Typ::Kettn)]);
        let AusdruckArt::Variable { id: aussen, .. } = &fang[0].wert.art else { panic!() };
        assert_ne!(*aussen, fang[0].id);
        assert_eq!(funktion.rueckgabe, Typ::Zoi);
        let AusdruckArt::Lambda { fang: fang_h, nummer: nummer_h, .. } = &wert(4).art else { panic!() };
        assert!(fang_h.is_empty());
        assert_ne!(nummer, nummer_h);
        // Aufrufen: über die Variable.
        let AnweisungArt::Schreib { argumente } = &programm.haupt[5].art else { panic!() };
        assert!(matches!(&argumente[0].art, AusdruckArt::WertAufruf { funktion, .. } if matches!(funktion.art, AusdruckArt::Variable { .. })));

        // Einen Parameter von außen kann sie nicht ändern (eine Variable mit SOG AU schon: siehe geteilte_variablen).
        let f = fehler("FUNKTIAUN g(a ZOI)\n SOG AU f = FUNKTIAUN() => a += 1 OIDA\nPASST SCHO");
        assert!(f.meldung.starts_with("'a' kummt von außn und is ka Variable"), "{}", f.meldung);
        let f = fehler("SOG AU a = 1 OIDA\na(2) OIDA");
        assert_eq!(f.meldung, "A ZOI kaun ma ned aufruafn, des is ka FUNKTIAUN.");
    }

    #[test]
    fn vorlagen_werden_je_typ_einmal_gebaut() {
        let programm = ok("FUNKTIAUN erstes VON T(liste LISTN VON T) GIBT ZRUCK T\n GIB ZRUCK liste[0] OIDA\nPASST SCHO\n\
             KLASSE Stopl VON T\n drin LISTN VON T = []\n FUNKTIAUN drauf(wos T)\n  HAU EINE(SÖWA.drin, wos) OIDA\n PASST SCHO\nPASST SCHO\n\
             STRUKTUR Paar VON A UND B\n links A\n rechts B\nPASST SCHO\n\
             SCHREIB(erstes([1]), erstes([2, 3]), erstes([\"a\"])) OIDA\n\
             SOG AU s = Stopl VON ZOI() OIDA\nSOG AU t Stopl VON ZOI = Stopl VON ZOI() OIDA\nSOG AU u = Stopl VON KETTN() OIDA\n\
             SOG AU p = Paar(1, \"a\") OIDA\nSOG AU q = Paar VON ZOI UND KETTN(2, \"b\") OIDA");
        // Die Vorlage selbst fällt weg; je Typ gibt es eine Fassung.
        let namen: Vec<&str> = programm.funktionen.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(namen.len(), 2);
        assert!(namen.contains(&"erstes VON ZOI") && namen.contains(&"erstes VON KETTN"), "{namen:?}");
        let klassen: Vec<(&str, bool)> = programm.typen.klassen.iter().map(|k| (k.name.as_str(), k.vorlage)).collect();
        assert_eq!(klassen, vec![("Stopl", true), ("Stopl VON ZOI", false), ("Stopl VON KETTN", false)]);
        // Die Klassen stehen im Programm in der Reihenfolge ihrer Nummern.
        let im_programm: Vec<&str> = programm.klassen.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(im_programm, vec!["Stopl", "Stopl VON ZOI", "Stopl VON KETTN"]);
        assert_eq!(programm.typen.klassen[1].felder[0].typ, programm.typen.klassen[1].methoden[0].parameter[0].pipe_liste(&programm.typen));
        let strukturen: Vec<&str> = programm.typen.strukturen.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(strukturen, vec!["Paar VON ZOI UND KETTN"]);
        assert_eq!(programm.typen.strukturen[0].felder, vec![("links".to_string(), Typ::Zoi), ("rechts".to_string(), Typ::Kettn)]);

        // Ob der Rumpf zum Typ passt, zeigt sich erst beim Verwenden.
        let f = fehler("STRUKTUR P\n x ZOI\nPASST SCHO\nFUNKTIAUN klana VON T(a T, b T) GIBT ZRUCK JONA\n GIB ZRUCK a < b OIDA\nPASST SCHO\n\
             SCHREIB(klana(1, 2), klana(P(1), P(2))) OIDA");
        assert_eq!(f.meldung, "A P < a P? Des geht si ned aus. (bei 'klana VON P')");
        let f = fehler("FUNKTIAUN erstes VON T(liste LISTN VON T) GIBT ZRUCK T\n GIB ZRUCK liste[0] OIDA\nPASST SCHO\nSCHREIB(erstes(5)) OIDA");
        assert!(f.meldung.starts_with("Bei 'erstes' waaß i ned, wos 'T' sei soll"), "{}", f.meldung);
    }

    #[test]
    fn verzeichnis() {
        let programm = ok("SOG AU v = VAZEICHNIS VON KETTN UND ZOI() OIDA\nv[\"a\"] = 1 OIDA\nSOG AU x = v[\"a\"] OIDA\n\
             FIA JEDE k IN v TUA\n SCHREIB(k + \"!\") OIDA\nPASST SCHO\nHAU AUSSE(v, \"a\") OIDA\nSCHREIB(LÄNGN(v)) OIDA");
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert_eq!(programm.typen.verzeichnis(wert.typ), Some((Typ::Kettn, Typ::Zoi)));
        // Lesen gibt VIELLEICHT, weil der Schlüssel fehlen kann.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[2].art else { panic!() };
        assert_eq!(programm.typen.innen(wert.typ), Some(Typ::Zoi));
        let f = fehler("SOG AU v = VAZEICHNIS VON KETTN UND ZOI() OIDA\nSCHREIB(v[\"a\"] + 1) OIDA");
        assert!(f.meldung.starts_with("A VIELLEICHT ZOI + a ZOI?"), "{}", f.meldung);
        // Als Schlüssel geht, was für sich selbst steht: auch JONA, Strukturen, Tupel, Aufzählungen, Listen davon.
        ok("STRUKTUR P\n x ZOI\nPASST SCHO\nAUFZÖHLUNG F\n A\n B\nPASST SCHO\n\
            SOG AU a = VAZEICHNIS VON JONA UND ZOI() OIDA\nSOG AU b = VAZEICHNIS VON P UND ZOI() OIDA\n\
            SOG AU c = VAZEICHNIS VON (ZOI, KETTN) UND ZOI() OIDA\nSOG AU d = VAZEICHNIS VON F UND LISTN VON P() OIDA\n\
            SOG AU e = VAZEICHNIS VON LISTN VON KOMMAZOI UND ZOI() OIDA\nb[P(1)] = 2 OIDA\nSOG AU x = (b[P(1)] ODA HOID 0) + (c[(1, \"a\")] ODA HOID 0) OIDA");
        // Ein Objekt, eine Funktion, ein Verzeichnis oder etwas, worin eines steckt, nicht.
        for schluessel in ["K", "FUNKTIAUN(ZOI)", "VAZEICHNIS VON ZOI UND ZOI", "(ZOI, K)", "Form"] {
            let f = fehler(&format!("KLASSE K\n n ZOI\nPASST SCHO\nAUFZÖHLUNG Form\n KREIS(r ZOI)\n PUNKT\nPASST SCHO\nSOG AU v = VAZEICHNIS VON {schluessel} UND ZOI() OIDA"));
            assert!(f.meldung.starts_with("Ois Schlissl in an VAZEICHNIS geht a Wert, der fia si söwa steht") && f.meldung.ends_with(" geht ned."), "{schluessel}: {}", f.meldung);
        }
        let f = fehler("STRUKTUR P\n x ZOI\nPASST SCHO\nSOG AU b = VAZEICHNIS VON P UND ZOI() OIDA\nb[1] = 2 OIDA");
        assert!(f.meldung.contains("a P") && f.meldung.contains("a ZOI"), "{}", f.meldung);
    }

    #[test]
    fn soewa_gibt_es_nur_in_methoden() {
        let f = fehler("SCHREIB(SÖWA) OIDA");
        assert_eq!(f.meldung, "SÖWA gibt's nur in ana Methode.");
        let f = fehler("FUNKTIAUN f()\n DE OIDN.g() OIDA\nPASST SCHO");
        assert_eq!(f.meldung, "DE OIDN gibt's nur in ana Methode.");
        // Der Wert, mit dem ein Feld beginnt, wird ausgerechnet, bevor es das Objekt gibt.
        let f = fehler("KLASSE A\n x ZOI\n y ZOI = SÖWA.x\nPASST SCHO");
        assert_eq!(f.meldung, "SÖWA gibt's nur in ana Methode.");
    }

    #[test]
    fn json() {
        const P: &str = "STRUKTUR P\n x ZOI\n nam VIELLEICHT KETTN\nPASST SCHO\nKLASSE K\n x ZOI\nPASST SCHO\n";
        assert_eq!(typ_von("OIS JSON(5)"), Typ::Kettn);
        assert_eq!(typ_von("OIS SCHEES JSON([1, 2])"), Typ::Kettn);
        // Lesen kann schiefgehen: Heraus kommt der Typ ODA FEHLA.
        let programm =
            ok(&format!("{P}SOG AU p = AUS JSON VON P(\"\") OIDA\nSOG AU l = AUS JSON VON LISTN VON P(\"\") ODA HOID [] OIDA"));
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert_eq!(programm.typen.wert_von(wert.typ), Some(Typ::Struktur(0)));
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[1].art else { panic!() };
        assert_eq!(programm.typen.element(wert.typ), Some(Typ::Struktur(0)));
        let f = fehler("SOG AU x ZOI = AUS JSON VON ZOI(\"5\") OIDA");
        assert_eq!(f.meldung, "'x' soll a ZOI sei, oba des do is a ZOI ODA FEHLA.");
        let f = fehler("SOG AU x = AUS JSON VON ZOI(5) OIDA");
        assert_eq!(f.meldung, "'AUS JSON' wü in da Klammer a KETTN, du gibst eam a ZOI.");
        // Eine Struktur darf sich selbst enthalten.
        ok("STRUKTUR A\n n LISTN VON A\nPASST SCHO\nSOG AU a = AUS JSON VON A(\"\") OIDA");

        // Was nicht geht: Klassen, Funktionen und Verzeichnisse mit Zahlen als Schlüssel.
        let f = fehler(&format!("{P}SCHREIB(OIS JSON(K(1))) OIDA"));
        assert!(f.meldung.starts_with("A K geht ned ois JSON. Es gehn ZOI, KOMMAZOI, JONA, KETTN,"), "{}", f.meldung);
        assert!(f.meldung.ends_with("Fia a KLASSE schreibst da a STRUKTUR mit dem, wos ins JSON soll."), "{}", f.meldung);
        // Steckt es weiter innen, steht dabei, wo.
        let f = fehler(&format!("{P}SOG AU x = AUS JSON VON LISTN VON K(\"\") OIDA"));
        assert!(f.meldung.starts_with("A LISTN VON K geht ned ois JSON, weu do a K drinsteckt."), "{}", f.meldung);
        let f = fehler("STRUKTUR S\n f FUNKTIAUN() GIBT ZRUCK ZOI\nPASST SCHO\nSOG AU x = AUS JSON VON S(\"\") OIDA");
        assert!(f.meldung.starts_with("A S geht ned ois JSON, weu do a FUNKTIAUN() GIBT ZRUCK ZOI drinsteckt."), "{}", f.meldung);
        assert!(f.meldung.ends_with("mit KETTN ois Schlüssl."), "{}", f.meldung);
        let f = fehler("SOG AU x = AUS JSON VON VAZEICHNIS VON ZOI UND ZOI(\"\") OIDA");
        assert!(f.meldung.starts_with("A VAZEICHNIS VON ZOI UND ZOI geht ned ois JSON."), "{}", f.meldung);
        assert_eq!(fehler("SCHREIB(OIS JSON(1, 2)) OIDA").meldung, "'OIS JSON' wü an Wert hom, du gibst eam 2 Werte.");
        assert!(fehler("SCHREIB(OIS JSON([])) OIDA").meldung.starts_with("Bei [] waaß i ned"));

        // In einer Vorlage wird für jede Fassung geprüft.
        const J: &str = "FUNKTIAUN j VON T(w T) GIBT ZRUCK KETTN\n GIB ZRUCK OIS JSON(w) OIDA\nPASST SCHO\n";
        ok(&format!("{J}SCHREIB(j(1), j(\"a\")) OIDA"));
        let f = fehler(&format!("{P}{J}SCHREIB(j(K(1))) OIDA"));
        assert!(f.meldung.starts_with("A K geht ned ois JSON.") && f.meldung.ends_with("(bei 'j VON K')"), "{}", f.meldung);
    }

    const FOAB: &str = "AUFZÖHLUNG Foab\n ROT, GRÜN, BLAU\nPASST SCHO\n";

    #[test]
    fn aufzaehlungen() {
        let programm = ok(&format!("{FOAB}SOG AU f = Foab.GRÜN OIDA\nSOG AU g = f == Foab.ROT OIDA\nSOG AU t = KETTN(f) + $\"{{f}}\" OIDA\nSOG AU z = ZOI(f) + 1 OIDA"));
        // Der Wert ist die Struktur der Aufzählung mit der Nummer seiner Stelle.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert_eq!(wert.typ, Typ::Struktur(0));
        let AusdruckArt::Bau { argumente, .. } = &wert.art else { panic!("{:?}", wert.art) };
        assert!(matches!(argumente[0].art, AusdruckArt::Zoi(1)));
        assert_eq!(programm.typen.strukturen[0].werte, vec!["ROT", "GRÜN", "BLAU"]);
        assert_eq!(fehler(&format!("{FOAB}SOG AU f = Foab.LILA OIDA")).meldung, "'Foab' hot kan Wert 'LILA'. Es gibt: ROT, GRÜN, BLAU.");
        assert!(fehler(&format!("{FOAB}SOG AU f = Foab(0) OIDA")).meldung.starts_with("'Foab' is a AUFZÖHLUNG, do gibt's nix zum Baun."));
        assert_eq!(fehler(&format!("{FOAB}SOG AU g = Foab.ROT == 0 OIDA")).meldung, "A Foab == a ZOI? Des geht si ned aus.");
        assert_eq!(fehler(&format!("{FOAB}SOG AU g = Foab.ROT < Foab.BLAU OIDA")).meldung, "A Foab < a Foab? Des geht si ned aus.");
        // Eine Variable mit dem Namen der Aufzählung geht vor (ihr Feld wird gesucht, nicht der Wert).
        assert!(fehler(&format!("{FOAB}STRUKTUR P\n x ZOI\nPASST SCHO\nFUNKTIAUN f(Foab P) GIBT ZRUCK ZOI\n GIB ZRUCK Foab.ROT OIDA\nPASST SCHO")).meldung.contains("ROT"));
    }

    #[test]
    fn je_nachdem() {
        const NAM: &str = "FUNKTIAUN nam(f Foab) GIBT ZRUCK ZOI\n JE NOCHDEM f\n  BEI Foab.ROT DAUN\n   GIB ZRUCK 1 OIDA\n";
        // Kommt jeder Wert vor, gibt jeder Weg etwas zurück: Der letzte Fall ist "alles andere".
        let programm = ok(&format!("{FOAB}{NAM}  BEI Foab.GRÜN, Foab.BLAU DAUN\n   GIB ZRUCK 2 OIDA\n PASST SCHO\nPASST SCHO"));
        let AnweisungArt::Folge(teile) = &programm.funktionen[0].rumpf[0].art else { panic!() };
        assert!(matches!(teile[0].art, AnweisungArt::Deklaration { .. }));
        let AnweisungArt::Wenn { sunst, .. } = &teile[1].art else { panic!() };
        // Der letzte Fall hat seinen eigenen Block: Was er anlegt, gibt es dahinter nicht mehr.
        let AnweisungArt::Block(letzter) = &sunst[0].art else { panic!("{:?}", sunst[0].art) };
        assert!(matches!(letzter[0].art, AnweisungArt::GibZruck { .. }));
        assert!(fehler(&format!("{FOAB}SOG AU f = Foab.ROT OIDA\nJE NOCHDEM f\n BEI Foab.ROT, Foab.GRÜN DAUN\n BEI Foab.BLAU DAUN\n  SOG AU a = 1 OIDA\nPASST SCHO\nSCHREIB(a) OIDA")).meldung.contains("'a' kenn i ned"));
        // Fehlt einer, sagt die Meldung, welcher; mit SUNST fehlt nichts.
        let f = fehler(&format!("{FOAB}SOG AU f = Foab.ROT OIDA\nJE NOCHDEM f\n BEI Foab.BLAU DAUN\nPASST SCHO"));
        assert_eq!(f.meldung, "Bei dem JE NOCHDEM fehlt no: Foab.ROT, Foab.GRÜN. Schreib dafia an Foi mit BEI oda SUNST fia ollas aundare.");
        assert_eq!(f.pos, Position::neu(5, 1));
        ok(&format!("{FOAB}SOG AU f = Foab.ROT OIDA\nJE NOCHDEM f\n BEI Foab.BLAU DAUN\n SUNST\nPASST SCHO"));
        let f = fehler(&format!("{FOAB}SOG AU f = Foab.ROT OIDA\nJE NOCHDEM f\n BEI Foab.BLAU, Foab.ROT DAUN\n BEI Foab.GRÜN, Foab.BLAU DAUN\nPASST SCHO"));
        assert_eq!(f.meldung, "'Foab.BLAU' kummt in dem JE NOCHDEM zwamoi vua.");
        // Ohne SUNST und ohne alle Werte gibt nicht jeder Weg etwas zurück.
        let alle = pruefe(&format!("{FOAB}{NAM} PASST SCHO\nPASST SCHO")).unwrap_err();
        assert!(alle.iter().any(|f| f.meldung.contains("ned jeda Weg")), "{alle:?}");
        // Mit Zahlen und Texten, mit Bereichen; die Werte müssen zum Typ passen.
        ok("SOG AU x = 5 OIDA\nJE NOCHDEM x\n BEI 1, 2 DAUN\n BEI 3 BIS 9 DAUN\nPASST SCHO\nJE NOCHDEM \"a\"\n BEI \"a\" BIS \"f\" DAUN\nPASST SCHO");
        assert_eq!(fehler("JE NOCHDEM 5\n BEI \"a\" DAUN\nPASST SCHO").meldung, "A ZOI == a KETTN? Des geht si ned aus.");
        // Eine Variable aus einem Fall gibt es im nächsten nicht mehr.
        assert!(fehler("JE NOCHDEM 5\n BEI 1 DAUN\n  SOG AU a = 1 OIDA\n BEI 2 DAUN\n  SCHREIB(a) OIDA\nPASST SCHO").meldung.contains("'a' kenn i ned"));
    }

    #[test]
    fn mehr_vom_ueberladen() {
        // Eigenes ==: gilt für == und (verneint) für !=; mit eigenen Typen, und es gibt JONA zurück.
        const BRUCH: &str = "STRUKTUR Bruch\n obn ZOI\n untn ZOI\nPASST SCHO\nFUNKTIAUN ==(a Bruch, b Bruch) GIBT ZRUCK JONA\n GIB ZRUCK a.obn * b.untn == b.obn * a.untn OIDA\nPASST SCHO\n";
        let programm = ok(&format!("{BRUCH}SOG AU g = Bruch(1, 2) == Bruch(2, 4) OIDA\nSOG AU u = Bruch(1, 2) != Bruch(2, 4) OIDA"));
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert!(matches!(&wert.art, AusdruckArt::Aufruf { name, .. } if name == "=="), "{:?}", wert.art);
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[1].art else { panic!() };
        assert!(matches!(&wert.art, AusdruckArt::Unaer { op: UnaerOp::Ned, .. }), "{:?}", wert.art);
        for (quelle, meldung) in [
            ("FUNKTIAUN ==(a ZOI, b ZOI) GIBT ZRUCK JONA\n GIB ZRUCK WOAHR OIDA\nPASST SCHO", "Damit rechnet OIDA scho söwa: '==' kaunst nur fia eigene Typen festlegn."),
            ("STRUKTUR P\n x ZOI\nPASST SCHO\nFUNKTIAUN ==(a P, b P) GIBT ZRUCK ZOI\n GIB ZRUCK 1 OIDA\nPASST SCHO", "'==' muass a JONA zruckgebn: San de zwa Werte gleich?"),
        ] {
            assert_eq!(fehler(quelle).meldung, meldung, "{quelle}");
        }

        // Eine Funktion mit VON neben festen Fassungen: Passt eine feste, gilt die; sonst die mit VON.
        const ZEIG: &str = "FUNKTIAUN zeig VON T(w T) GIBT ZRUCK ZOI\n GIB ZRUCK 0 OIDA\nPASST SCHO\nFUNKTIAUN zeig(w ZOI) GIBT ZRUCK ZOI\n GIB ZRUCK 1 OIDA\nPASST SCHO\n";
        let programm = ok(&format!("{ZEIG}SOG AU a = zeig(5) OIDA\nSOG AU b = zeig(\"x\") OIDA\nSOG AU c = zeig VON JONA(WOAHR) OIDA"));
        let name_von = |i: usize| match &programm.haupt[i].art {
            AnweisungArt::Deklaration { wert, .. } => match &wert.art {
                AusdruckArt::Aufruf { name, .. } => name.clone(),
                andere => panic!("{andere:?}"),
            },
            _ => panic!(),
        };
        assert_eq!(name_von(0), "zeig#01");
        assert!(name_von(1).starts_with("zeig#00") && name_von(1) != "zeig#00", "{}", name_von(1));
        assert!(name_von(2).starts_with("zeig#00"), "{}", name_von(2));
        assert_eq!(
            fehler(&format!("{ZEIG}FUNKTIAUN zeig VON T(w T, v T)\nPASST SCHO")).meldung,
            "Von 'zeig' gibt's scho a FUNKTIAUN mit VON. Nebn de festn Fassungen geht nur ane."
        );

        // Mehrere Fassungen einer Methode: Die Werte entscheiden; wer erbt, ersetzt eine Fassung genau.
        const K: &str = "KLASSE K\n FUNKTIAUN f(a ZOI) GIBT ZRUCK ZOI\n  GIB ZRUCK 1 OIDA\n PASST SCHO\n FUNKTIAUN f(a KETTN, oft ZOI = 2) GIBT ZRUCK ZOI\n  GIB ZRUCK 2 OIDA\n PASST SCHO\nPASST SCHO\n";
        let programm = ok(&format!(
            "{K}KLASSE L ERBT VON K\n FUNKTIAUN f(a KETTN, oft ZOI = 2) GIBT ZRUCK ZOI\n  GIB ZRUCK DE OIDN.f(a, oft) + DE OIDN.f(1) OIDA\n PASST SCHO\nPASST SCHO\n\
             SOG AU a = K().f(1) OIDA\nSOG AU b = K().f(\"x\") OIDA\nSOG AU c = L().f(a: \"x\", oft: 3) OIDA"
        ));
        let namen: Vec<&str> = programm.typen.klassen[1].methoden.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(namen, ["f", "f#02"]);
        assert_eq!(programm.typen.klassen[1].methoden[1].klasse, 1);
        let methode_von = |i: usize| match &programm.haupt[i].art {
            AnweisungArt::Deklaration { wert, .. } => match &wert.art {
                AusdruckArt::Methode { name, nummer, argumente, .. } => (name.clone(), *nummer, argumente.len()),
                andere => panic!("{andere:?}"),
            },
            _ => panic!(),
        };
        assert_eq!(methode_von(0), ("f".to_string(), 0, 1));
        // Die Vorgabe ist eingesetzt.
        assert_eq!(methode_von(1), ("f#02".to_string(), 1, 2));
        assert_eq!(methode_von(2), ("f#02".to_string(), 1, 2));
        for (quelle, meldung) in [
            ("K().f(WOAHR) OIDA", "Ka Fassung von da Methode 'f' passt zu (JONA). Es gibt: f(ZOI), f(KETTN, ZOI)."),
            ("KLASSE L ERBT VON K\n FUNKTIAUN f(a JONA)\n PASST SCHO\nPASST SCHO", "De Methode 'f' in 'L' passt ned zu der in 'K': Sie muass de gleichn Werte nehma und des Gleiche zruckgebn."),
            // Auch nicht, nachdem sie eine geerbte Fassung ersetzt hat.
            (
                "KLASSE L ERBT VON K\n FUNKTIAUN f(a ZOI) GIBT ZRUCK ZOI\n  GIB ZRUCK 3 OIDA\n PASST SCHO\n FUNKTIAUN f(a JONA)\n PASST SCHO\nPASST SCHO",
                "De Methode 'f' in 'L' passt ned zu der in 'K': Sie muass de gleichn Werte nehma und des Gleiche zruckgebn.",
            ),
            ("KLASSE L ERBT VON K\n FUNKTIAUN f(a ZOI) GIBT ZRUCK KETTN\n  GIB ZRUCK \"\" OIDA\n PASST SCHO\nPASST SCHO", "De Methode 'f' in 'L' passt ned zu der in 'K': Sie muass de gleichn Werte nehma und des Gleiche zruckgebn."),
            ("SCHNITTSTÖ S\n FUNKTIAUN f(a ZOI) GIBT ZRUCK ZOI\nPASST SCHO\nKLASSE M ERBT VON K KAUN S\nPASST SCHO",
             "'M' kaun 'S' no ned: Von da Methode 'f' gibt's in 'M' mehrere Fassungen, und wos a SCHNITTSTÖ valaungt, derf nur ane hom."),
        ] {
            assert_eq!(fehler(&format!("{K}{quelle}")).meldung, meldung, "{quelle}");
        }
        assert_eq!(
            fehler("KLASSE K\n FUNKTIAUN f(a ZOI)\n PASST SCHO\n FUNKTIAUN f(b ZOI)\n PASST SCHO\nPASST SCHO").meldung,
            "De Methode 'f' gibt's in 'K' scho. Zwamoi geht ned."
        );
        // Haben die Eltern nur eine Fassung, bleibt es dabei: ersetzen ja, eine zweite dazustellen nein.
        assert_eq!(
            fehler("KLASSE A\n FUNKTIAUN f(a ZOI)\n PASST SCHO\nPASST SCHO\nKLASSE B ERBT VON A\n FUNKTIAUN f(a ZOI)\n PASST SCHO\n FUNKTIAUN f(a KETTN)\n PASST SCHO\nPASST SCHO").meldung,
            "De Methode 'f' in 'B' passt ned zu der in 'A': Sie muass de gleichn Werte nehma und des Gleiche zruckgebn."
        );
        let f = fehler("KLASSE K\n FUNKTIAUN f(a ZOI, b KOMMAZOI)\n PASST SCHO\n FUNKTIAUN f(a KOMMAZOI, b ZOI)\n PASST SCHO\nPASST SCHO\nK().f(1, 2) OIDA");
        assert!(f.meldung.starts_with("Zu (ZOI, ZOI) passn mehrere Fassungen von da Methode 'f': f(ZOI, KOMMAZOI), f(KOMMAZOI, ZOI)."), "{}", f.meldung);
    }

    #[test]
    fn kleine_zahlentypen() {
        // Zum Speichern: Eine hingeschriebene Zahl passt hinein; gerechnet wird mit ZOI und KOMMAZOI.
        let programm = ok(
            "SOG AU b BYTE = 200 OIDA\nSOG AU k ZOI32 = -5 OIDA\nSOG AU h KOMMAZOI32 = 1 OIDA\nSOG AU s = b + k OIDA\nSOG AU t = h * 2 OIDA\n\
             b += 1 OIDA\nb = BYTE(s) OIDA\nSOG AU z ZOI = b OIDA\nSOG AU weit ZOI32 = b OIDA\nSOG AU l LISTN VON BYTE = [1, 2] OIDA\nSOG AU g = l == [1, 2] UND l[b] > k OIDA",
        );
        let typ_von = |i: usize| match &programm.haupt[i].art {
            AnweisungArt::Deklaration { wert, .. } => wert.typ,
            _ => panic!(),
        };
        assert_eq!((typ_von(0), typ_von(1), typ_von(2), typ_von(3), typ_von(4)), (Typ::Byte, Typ::Zoi32, Typ::Kommazoi32, Typ::Zoi, Typ::Kommazoi));
        assert_eq!((typ_von(7), typ_von(8)), (Typ::Zoi, Typ::Zoi32));
        // b += 1 ist b = BYTE(b + 1): Das Ergebnis muss wieder hineinpassen.
        let AnweisungArt::Zuweisung { op, wert, .. } = &programm.haupt[5].art else { panic!() };
        assert!(op.is_none());
        assert!(matches!(&wert.art, AusdruckArt::Umwandlung { ziel: Typ::Byte, innen } if matches!(innen.art, AusdruckArt::Binaer { .. })), "{:?}", wert.art);
        for (quelle, meldung) in [
            ("SOG AU b BYTE = 256 OIDA", "'b' soll a BYTE sei, oba des do is a ZOI."),
            ("SOG AU z = 5 OIDA\nSOG AU b BYTE = z OIDA", "'b' soll a BYTE sei, oba des do is a ZOI."),
            ("SOG AU k ZOI32 = 1 OIDA\nSOG AU b BYTE = k OIDA", "'b' soll a BYTE sei, oba des do is a ZOI32."),
            ("SOG AU b = BYTE(300) OIDA", "300 passt ned in a BYTE: Do gehn nur 0 bis 255 eine."),
            ("SOG AU b = BYTE(-1) OIDA", "-1 passt ned in a BYTE: Do gehn nur 0 bis 255 eine."),
            ("SOG AU b = ZOI32(3000000000) OIDA", "3000000000 passt ned in a ZOI32: Do gehn nur -2147483648 bis 2147483647 eine."),
            ("SOG AU b = BYTE(\"a\") OIDA", "Aus ana KETTN kaun i ka BYTE mochn."),
            ("SOG AU b = BYTE(2.5) OIDA", "Aus ana KOMMAZOI kaun i ka BYTE mochn."),
            ("FUNKTIAUN f(x ZOI) GIBT ZRUCK BYTE\n GIB ZRUCK x OIDA\nPASST SCHO", "De FUNKTIAUN 'f' gibt a BYTE zruck, ned a ZOI."),
        ] {
            assert_eq!(fehler(quelle).meldung, meldung, "{quelle}");
        }
        // Wer selbst etwas hat, das BYTE heißt, behält es.
        ok("STRUKTUR BYTE\n wert ZOI\nPASST SCHO\nSOG AU b = BYTE(5) OIDA\nSCHREIB(b.wert) OIDA");
        // Als Zahl gelten sie überall, wo eine verlangt ist: eingebaute Funktionen, Stellen, Schleifen.
        ok("SOG AU h KOMMAZOI32 = 2 OIDA\nSOG AU b BYTE = 1 OIDA\nSCHREIB(WURZL(h), WURZL(b), [5, 6][b]) OIDA\nFIA i VON b BIS 3 TUA\nPASST SCHO");
    }

    #[test]
    fn je_nachdem_mit_mustern() {
        const VIECHA: &str = "KLASSE Viech\n nam KETTN\nPASST SCHO\nKLASSE Hund ERBT VON Viech\nPASST SCHO\nKLASSE Dackl ERBT VON Hund\nPASST SCHO\n\
             KLASSE Auto\n ps ZOI\nPASST SCHO\n";
        // Eine Klasse als Fall: h ist im Fall ein Hund. Vor der Frage steht das Objekt als Hund (oder NIX).
        let programm = ok(&format!(
            "{VIECHA}FUNKTIAUN f(v Viech) GIBT ZRUCK KETTN\n JE NOCHDEM v\n  BEI Dackl DAUN\n   GIB ZRUCK \"d\" OIDA\n  BEI Hund OIS h DAUN\n   GIB ZRUCK h.nam OIDA\n  \
             SUNST\n   GIB ZRUCK v.nam OIDA\n PASST SCHO\nPASST SCHO"
        ));
        let AnweisungArt::Folge(teile) = &programm.funktionen[0].rumpf[0].art else { panic!() };
        let AnweisungArt::Wenn { sunst, .. } = &teile[1].art else { panic!("{:?}", teile[1].art) };
        let AnweisungArt::Deklaration { wert, .. } = &sunst[0].art else { panic!("{:?}", sunst[0].art) };
        assert!(matches!(wert.art, AusdruckArt::Als { klasse: 1, .. }), "{:?}", wert.art);
        let AnweisungArt::Wenn { dann, .. } = &sunst[1].art else { panic!("{:?}", sunst[1].art) };
        let AnweisungArt::Deklaration { name, wert, .. } = &dann[0].art else { panic!("{:?}", dann[0].art) };
        assert_eq!((name.as_str(), wert.typ), ("h", Typ::Klasse(1)));
        let aussen = |quelle: &str| fehler(&format!("{VIECHA}SOG AU v = Viech(\"a\") OIDA\n{quelle}")).meldung;
        assert_eq!(
            aussen("JE NOCHDEM v\n BEI Hund DAUN\n BEI Dackl DAUN\nPASST SCHO"),
            "Der Foi 'Dackl' kummt nia drau: Davua steht scho 'Hund', und a jeds 'Dackl' is a 'Hund'. Schreib 'Dackl' weida obn hi."
        );
        assert_eq!(aussen("JE NOCHDEM v\n BEI Hund DAUN\n BEI Hund OIS h DAUN\nPASST SCHO"), "'Hund' kummt in dem JE NOCHDEM zwamoi vua.");
        assert!(aussen("JE NOCHDEM v\n BEI Auto DAUN\nPASST SCHO").contains("kaun nia"));
        assert_eq!(
            aussen("JE NOCHDEM v\n BEI Dackl OIS d, Hund OIS h DAUN\nPASST SCHO"),
            "Waun a Foi wos aussehoit (an Nom vagibt), geht nua a Wert je BEI."
        );
        // Im SUNST und danach gibt es den Namen aus dem Fall nicht.
        assert!(aussen("JE NOCHDEM v\n BEI Hund OIS h DAUN\n SUNST\n  SCHREIB(h.nam) OIDA\nPASST SCHO").contains("'h' kenn i ned"));

        // Tupel: Werte werden verglichen, Namen holen heraus, _ nimmt alles.
        ok("SOG AU p = (1, \"a\") OIDA\nJE NOCHDEM p\n BEI (0, _) DAUN\n BEI (n, \"a\") DAUN\n  SCHREIB(n + 1) OIDA\n BEI (n, t) DAUN\n  SCHREIB(t + \"!\", n) OIDA\nPASST SCHO");
        assert_eq!(
            fehler("SOG AU p = (1, 2) OIDA\nJE NOCHDEM p\n BEI (0, 0, 0) DAUN\nPASST SCHO").meldung,
            "Des Tupel hot 2 Teile, in da Klammer stehn oba 3."
        );
        assert_eq!(fehler("SOG AU p = (1, 2) OIDA\nJE NOCHDEM p\n BEI (0, \"a\") DAUN\nPASST SCHO").meldung, "A ZOI == a KETTN? Des geht si ned aus.");

        // Ein Tupel aus lauter Namen nimmt alles: Es ist "alles andere" und muss ganz hinten stehen.
        ok("FUNKTIAUN f(p (ZOI, ZOI)) GIBT ZRUCK ZOI\n JE NOCHDEM p\n  BEI (0, y) DAUN\n   GIB ZRUCK y OIDA\n  BEI (x, _) DAUN\n   GIB ZRUCK x OIDA\n PASST SCHO\nPASST SCHO");
        for quelle in ["BEI (x, y) DAUN\n BEI (0, 0) DAUN", "BEI (x, y) DAUN\n SUNST"] {
            assert_eq!(
                fehler(&format!("SOG AU p = (1, 2) OIDA\nJE NOCHDEM p\n {quelle}\nPASST SCHO")).meldung,
                "Der Foi nimmt ollas, wos kumma kau: Wos dahinta steht, kummt nia drau. Schreib eam gaunz noch hintn (oda nimm SUNST)."
            );
        }

        // Ineinander: ein Wert mit Daten in der Klammer eines anderen, ein Tupel, feste Werte.
        const AUFTROG: &str = "AUFZÖHLUNG Form\n KREIS(radius KOMMAZOI)\n PUNKT\nPASST SCHO\n\
             AUFZÖHLUNG Auftrog\n ZEICHN(form Form, plotz (ZOI, ZOI))\n RED(text KETTN)\n NIX_DO\nPASST SCHO\n";
        ok(&format!(
            "{AUFTROG}FUNKTIAUN f(a Auftrog) GIBT ZRUCK KOMMAZOI\n JE NOCHDEM a\n  BEI Auftrog.ZEICHN(Form.KREIS(r), (0, y)) DAUN\n   GIB ZRUCK r + y OIDA\n  \
             BEI Auftrog.ZEICHN(Form.PUNKT, _) DAUN\n   GIB ZRUCK 0.0 OIDA\n  BEI Auftrog.ZEICHN(form, (x, _)) DAUN\n   GIB ZRUCK KOMMAZOI(x) OIDA\n  \
             BEI Auftrog.RED(\"servas\") DAUN\n   GIB ZRUCK 1.0 OIDA\n  BEI Auftrog.RED(_), Auftrog.NIX_DO DAUN\n   GIB ZRUCK 2.0 OIDA\n PASST SCHO\nPASST SCHO"
        ));
        // Ein Fall mit einem festen Wert in der Klammer deckt den Wert der Aufzählung nicht ab.
        let f = fehler(&format!("{AUFTROG}SOG AU a = Auftrog.NIX_DO OIDA\nJE NOCHDEM a\n BEI Auftrog.RED(\"a\") DAUN\n BEI Auftrog.ZEICHN(Form.PUNKT, _) DAUN\n BEI Auftrog.NIX_DO DAUN\nPASST SCHO"));
        assert_eq!(f.meldung, "Bei dem JE NOCHDEM fehlt no: Auftrog.ZEICHN, Auftrog.RED. Schreib dafia an Foi mit BEI oda SUNST fia ollas aundare.");
        // Derselbe Wert zweimal ist nur dann doppelt, wenn beide Male alles genommen wird.
        ok(&format!("{AUFTROG}SOG AU a = Auftrog.NIX_DO OIDA\nJE NOCHDEM a\n BEI Auftrog.RED(\"a\") DAUN\n BEI Auftrog.RED(t) DAUN\n SUNST\nPASST SCHO"));
        let f = fehler(&format!("{AUFTROG}SOG AU a = Auftrog.NIX_DO OIDA\nJE NOCHDEM a\n BEI Auftrog.RED(t) DAUN\n BEI Auftrog.RED(_) DAUN\n SUNST\nPASST SCHO"));
        assert_eq!(f.meldung, "'Auftrog.RED' kummt in dem JE NOCHDEM zwamoi vua.");
        assert_eq!(
            fehler(&format!("{AUFTROG}SOG AU a = Auftrog.NIX_DO OIDA\nJE NOCHDEM a\n BEI Auftrog.RED(5) DAUN\n SUNST\nPASST SCHO")).meldung,
            "A KETTN == a ZOI? Des geht si ned aus."
        );
    }

    #[test]
    fn aufzaehlungen_mit_daten() {
        const FORM: &str = "AUFZÖHLUNG Form\n KREIS(radius KOMMAZOI)\n RECHTECK(breitn KOMMAZOI, hechn KOMMAZOI)\n SCHRIFT(text KETTN, greß ZOI)\n PUNKT\nPASST SCHO\n";
        let programm = ok(&format!(
            "{FORM}SOG AU f = Form.RECHTECK(2, 3) OIDA\nSOG AU p = Form.PUNKT OIDA\nSOG AU g = f == p ODA f IS A Form.KREIS OIDA\n\
             FUNKTIAUN wia_groß(f Form) GIBT ZRUCK KOMMAZOI\n JE NOCHDEM f\n  BEI Form.KREIS(r) DAUN\n   GIB ZRUCK r OIDA\n  \
             BEI Form.RECHTECK(b, _) DAUN\n   GIB ZRUCK b OIDA\n  BEI Form.SCHRIFT(t, g) DAUN\n   GIB ZRUCK KOMMAZOI(LÄNGN(t) * g) OIDA\n  \
             BEI Form.PUNKT DAUN\n   GIB ZRUCK 0.0 OIDA\n PASST SCHO\nPASST SCHO"
        ));
        // Im Speicher: die Nummer des Werts, dann die Felder für die Daten. KREIS und RECHTECK
        // teilen sich die erste KOMMAZOI; der Text liegt als VIELLEICHT KETTN da (NIX, wenn er fehlt).
        let form = &programm.typen.strukturen[0];
        let arten: Vec<Typ> = form.felder.iter().map(|(_, typ)| *typ).collect();
        assert_eq!(arten.len(), 5, "{arten:?}");
        assert_eq!(&arten[..3], &[Typ::Zoi, Typ::Kommazoi, Typ::Kommazoi]);
        assert_eq!(programm.typen.innen(arten[3]), Some(Typ::Kettn));
        assert_eq!(arten[4], Typ::Zoi);
        assert_eq!(form.daten[0], vec![("radius".to_string(), Typ::Kommazoi, 1)]);
        assert_eq!(form.daten[1][1], ("hechn".to_string(), Typ::Kommazoi, 2));
        assert!(form.daten[3].is_empty() && form.hat_daten());
        // Form.RECHTECK(2, 3): Nummer 1, die zwei Zahlen (aus ZOI wird KOMMAZOI), der Rest leer.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        let AusdruckArt::Bau { argumente, .. } = &wert.art else { panic!("{:?}", wert.art) };
        assert!(matches!(argumente[0].art, AusdruckArt::Zoi(1)));
        assert!(matches!(argumente[1].art, AusdruckArt::Umwandlung { ziel: Typ::Kommazoi, .. }));
        assert!(matches!(argumente[3].art, AusdruckArt::Nix) && matches!(argumente[4].art, AusdruckArt::Zoi(0)));
        // Was nicht geht.
        for (quelle, meldung) in [
            ("SOG AU f = Form.KREIS OIDA", "'Form.KREIS' hot Daten dabei, de ghörn in a Klammer dahinta: Form.KREIS(radius)."),
            ("SOG AU f = Form.PUNKT(1) OIDA", "'Form.PUNKT' hot kane Daten dabei. Loss de Klammer weg."),
            ("SOG AU f = Form.KREIS(1, 2) OIDA", "'Form.KREIS' hot an Wert dabei (radius), du gibst eam 2 Werte."),
            ("SOG AU f = Form.KREIS(\"a\") OIDA", "'Form.KREIS' wü fia 'radius' a KOMMAZOI, du gibst eam a KETTN."),
            ("SOG AU t = KOMMAZOI(Form.PUNKT) OIDA", "Aus ana Form kaun i ka KOMMAZOI mochn."),
            (
                "SOG AU f = Form.PUNKT OIDA\nJE NOCHDEM f\n BEI Form.KREIS(a, b) DAUN\n SUNST\nPASST SCHO",
                "'Form.KREIS' hot an Wert dabei (radius), in da Klammer stehn 2. Fia des, wos d' ned brauchst, schreib _.",
            ),
            (
                "SOG AU f = Form.PUNKT OIDA\nJE NOCHDEM f\n BEI Form.KREIS(r), Form.PUNKT DAUN\n SUNST\nPASST SCHO",
                "Waun a Foi wos aussehoit (an Nom vagibt), geht nua a Wert je BEI.",
            ),
            (
                "SOG AU f = Form.PUNKT OIDA\nJE NOCHDEM f\n BEI Form.KREIS(r) DAUN\nPASST SCHO",
                "Bei dem JE NOCHDEM fehlt no: Form.RECHTECK, Form.SCHRIFT, Form.PUNKT. Schreib dafia an Foi mit BEI oda SUNST fia ollas aundare.",
            ),
        ] {
            assert_eq!(fehler(&format!("{FORM}{quelle}")).meldung, meldung);
        }
        // Was ein Fall herausholt, gibt es nur in diesem Fall.
        let f = fehler(&format!("{FORM}SOG AU f = Form.PUNKT OIDA\nJE NOCHDEM f\n BEI Form.KREIS(r) DAUN\n SUNST\n  SCHREIB(r) OIDA\nPASST SCHO"));
        assert!(f.meldung.contains("'r' kenn i ned"), "{}", f.meldung);
        // Sich selbst enthalten geht nur über eine Liste.
        ok("AUFZÖHLUNG Baum\n BLATT(wert ZOI)\n ZWEIG(kinda LISTN VON Baum)\nPASST SCHO");
        let f = fehler("AUFZÖHLUNG Baum\n BLATT(wert ZOI)\n ZWEIG(links Baum)\nPASST SCHO");
        assert_eq!(f.meldung, "De AUFZÖHLUNG 'Baum' kaun si ned söwa enthoitn, de warat unendlich groß. Nimm a LISTN dafia.");
    }

    #[test]
    fn objekt_als_klasse() {
        const VIECHA: &str = "KLASSE Viech\n nam KETTN\nPASST SCHO\nKLASSE Hund ERBT VON Viech\nPASST SCHO\nKLASSE Auto\n ps ZOI\nPASST SCHO\n";
        let programm = ok(&format!("{VIECHA}SOG AU v = Viech(\"a\") OIDA\nSOG AU h = v OIS Hund OIDA\nSOG AU j = v IS A Hund OIDA\nSOG AU o = Hund(\"b\") OIS Viech OIDA"));
        // Heraus kommt VIELLEICHT Hund: Es kann ja auch keiner sein.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[1].art else { panic!() };
        assert_eq!(programm.typen.innen(wert.typ), Some(Typ::Klasse(1)));
        assert!(matches!(wert.art, AusdruckArt::Als { klasse: 1, .. }));
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[2].art else { panic!() };
        assert_eq!(wert.typ, Typ::Jona);
        assert_eq!(
            fehler(&format!("{VIECHA}SOG AU v = Viech(\"a\") OIDA\nSOG AU a = v OIS Auto OIDA")).meldung,
            "A Viech kaun nia a Auto sei: De zwa hom nix mitanaund z'tuan."
        );
        assert_eq!(fehler(&format!("{VIECHA}SOG AU a = 5 OIS Hund OIDA")).meldung, "OIS geht nur mit an Objekt von ana KLASSE, des do is oba a ZOI.");
        assert!(fehler(&format!("{VIECHA}SOG AU v = Viech(\"a\") OIDA\nSOG AU h Hund = v OIS Hund OIDA")).meldung.contains("VIELLEICHT Hund"));
    }

    #[test]
    fn vorgaben_und_werte_mit_namen() {
        const KOPF: &str = "FIX STANDARD = \"rot\" OIDA\nSTRUKTUR Punkt\n x ZOI\n y ZOI\nPASST SCHO\n\
             FUNKTIAUN zeichn(x ZOI, y KOMMAZOI, foab KETTN = STANDARD, dick KOMMAZOI = 1)\nPASST SCHO\n\
             KLASSE Hund\n nam KETTN\n oita ZOI = 3\n FUNKTIAUN bell(wia_oft ZOI = 1, wos KETTN = \"Wuff\")\n PASST SCHO\nPASST SCHO\n";
        let programm = ok(&format!(
            "{KOPF}zeichn(1, 2) OIDA\nzeichn(dick: 3, y: 2, x: 1) OIDA\nSOG AU p = Punkt(y: 2, x: 1) OIDA\n\
             SOG AU h = Hund(nam: \"Rex\") OIDA\nh.bell(wos: \"Grr\") OIDA\n\
             FUNKTIAUN innen(STANDARD ZOI)\n zeichn(STANDARD, 2) OIDA\nPASST SCHO"
        ));
        let aufruf = |stelle: usize| {
            let AnweisungArt::Ausdruck(a) = &programm.haupt[stelle].art else { panic!("{:?}", programm.haupt[stelle]) };
            match &a.art {
                AusdruckArt::Aufruf { argumente, .. } | AusdruckArt::Methode { argumente, .. } => argumente.clone(),
                anders => panic!("{anders:?}"),
            }
        };
        // zeichn(1, 2): Die Vorgaben stehen fertig geprüft dahinter, die 1 ist zur KOMMAZOI geworden.
        let werte = aufruf(0);
        assert_eq!(werte.len(), 4);
        assert!(matches!(&werte[2].art, AusdruckArt::Text(t) if t == "rot"), "{:?}", werte[2].art);
        assert!(matches!(werte[3].art, AusdruckArt::Umwandlung { ziel: Typ::Kommazoi, .. }), "{:?}", werte[3].art);
        // Mit Namen: in der Reihenfolge der Parameter, die Lücke gefüllt.
        let werte = aufruf(1);
        assert!(matches!(werte[0].art, AusdruckArt::Zoi(1)) && matches!(&werte[2].art, AusdruckArt::Text(t) if t == "rot"));
        assert!(matches!(&werte[3].art, AusdruckArt::Umwandlung { innen, .. } if matches!(innen.art, AusdruckArt::Zoi(3))));
        // Bauen mit Namen; bei der Methode steht die Vorgabe für den ersten Parameter davor.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[2].art else { panic!() };
        assert!(matches!(&wert.art, AusdruckArt::Bau { argumente, .. } if matches!(argumente[0].art, AusdruckArt::Zoi(1))));
        let werte = aufruf(4);
        assert!(matches!(werte[0].art, AusdruckArt::Zoi(1)) && matches!(&werte[1].art, AusdruckArt::Text(t) if t == "Grr"));
        // Die Vorgabe meint den festen Wert STANDARD, auch wo eine Variable so heißt.
        let innen = programm.funktionen.iter().find(|f| f.name == "innen").unwrap();
        let AnweisungArt::Ausdruck(a) = &innen.rumpf[0].art else { panic!() };
        let AusdruckArt::Aufruf { argumente, .. } = &a.art else { panic!() };
        assert!(matches!(argumente[0].art, AusdruckArt::Variable { .. }) && matches!(&argumente[2].art, AusdruckArt::Text(t) if t == "rot"));
        // Nirgends bleibt ein Name oder eine ungeprüfte Vorgabe stehen.
        let alles = format!("{:?}{:?}", programm.haupt, programm.funktionen);
        assert!(!alles.contains("Benannt") && !alles.contains("Vorgabe {"), "{alles}");

        // Was nicht geht.
        for (quelle, meldung) in [
            ("zeichn(1) OIDA", "'zeichn' wü 2 bis 4 Werte hom, du gibst eam an Wert."),
            ("zeichn(1, 2, \"a\", 4, 5) OIDA", "'zeichn' wü 2 bis 4 Werte hom, du gibst eam 5 Werte."),
            ("zeichn(1, 2, farb: \"a\") OIDA", "'zeichn' hot kan Parameter 'farb'. Es gibt: x, y, foab, dick."),
            ("zeichn(1, 2, x: 3) OIDA", "'x' kriagt bei 'zeichn' zwamoi an Wert."),
            ("zeichn(1, dick: 2) OIDA", "Bei 'zeichn' föht da Wert fia 'y'."),
            ("zeichn(foab: \"a\") OIDA", "Bei 'zeichn' föhn de Werte fia 'x', 'y'."),
            ("zeichn(1, y: 2, \"a\") OIDA", "Hinta an Wert mit Nom ('y:') brauchn a olle weidan Werte ihrn Nom."),
            ("zeichn(1, 2, dick: \"fett\") OIDA", "'zeichn' wü ois 4. Wert a KOMMAZOI, du gibst eam a KETTN."),
            ("SOG AU h = Hund(oita: 5, nam: \"a\") OIDA", "'Hund' hot kan Föd 'oita'. Es gibt: nam."),
            ("SOG AU p = Punkt(x: 1) OIDA", "Bei 'Punkt' föht da Wert fia 'y'."),
            ("SOG AU h = Hund(\"a\") OIDA\nh.bell(1, \"a\", 3) OIDA", "'bell' wü 0 bis 2 Werte hom, du gibst eam 3 Werte."),
            ("SOG AU f = zeichn OIDA\nf(1, 2) OIDA", "'f' wü 4 Werte hom, du gibst eam 2 Werte."),
        ] {
            assert_eq!(fehler(&format!("{KOPF}{quelle}")).meldung, meldung, "{quelle}");
        }
        assert!(fehler(&format!("{KOPF}SCHREIB(a: 1) OIDA")).meldung.starts_with("'a:' geht do ned."));
        // Eine falsche Vorgabe wird einmal gemeldet, dort wo sie steht, nicht bei jedem Aufruf.
        let f = fehler("FUNKTIAUN f(a ZOI = \"ans\")\nPASST SCHO\nf() OIDA\nf() OIDA");
        assert_eq!((f.pos.zeile, f.meldung.as_str()), (1, "Da Parameter 'a' is a ZOI, sei Vorgab is oba a KETTN."));
        // Andere Parameter und SÖWA gibt es in einer Vorgabe nicht.
        assert_eq!(fehler("FUNKTIAUN f(a ZOI, b ZOI = a)\nPASST SCHO\nf(1) OIDA").meldung, "'a' kenn i ned. Host des mit SOG AU augsogt?");
        let f = fehler("KLASSE K\n n ZOI\n FUNKTIAUN m(a ZOI = SÖWA.n)\n PASST SCHO\nPASST SCHO\nK(1).m() OIDA");
        assert_eq!(f.meldung, "SÖWA gibt's nur in ana Methode.");
    }

    #[test]
    fn tupel() {
        let programm = ok(
            "FUNKTIAUN zwa() GIBT ZRUCK (ZOI, KETTN)\n GIB ZRUCK (1, \"a\") OIDA\nPASST SCHO\n\
             SOG AU t = (2, \"b\") OIDA\nSOG AU k (KOMMAZOI, VIELLEICHT KETTN) = (1, \"x\") OIDA\n\
             SOG AU (z, _) = zwa() OIDA\nSOG AU a = t.0 + z OIDA\n(a, z) = (z, a) OIDA\nSOG AU gleich = t == zwa() OIDA",
        );
        // Dieselben Typen sind dasselbe Tupel; im Speicher ist es eine Struktur mit den Feldern 0 und 1.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert_eq!(wert.typ, programm.funktionen[0].rueckgabe);
        let s = programm.typen.struktur(wert.typ).unwrap();
        assert!(s.tupel && s.name == "(ZOI, KETTN)", "{s:?}");
        assert_eq!(s.felder, vec![("0".to_string(), Typ::Zoi), ("1".to_string(), Typ::Kettn)]);
        assert!(matches!(&wert.art, AusdruckArt::Bau { argumente, .. } if argumente.len() == 2));
        // Ein hingeschriebenes Tupel passt sich Teil für Teil an den verlangten Typ an.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[1].art else { panic!() };
        assert_eq!(programm.typen.struktur(wert.typ).unwrap().name, "(KOMMAZOI, VIELLEICHT KETTN)");
        let AusdruckArt::Bau { argumente, .. } = &wert.art else { panic!() };
        assert!(matches!(argumente[0].art, AusdruckArt::Umwandlung { ziel: Typ::Kommazoi, .. }));
        // Zerlegen: der Wert in einer eigenen Variable, dann je Ziel eine Anweisung; _ fällt weg.
        let AnweisungArt::Folge(teile) = &programm.haupt[2].art else { panic!("{:?}", programm.haupt[2].art) };
        assert_eq!(teile.len(), 2);
        assert!(matches!(&teile[1].art, AnweisungArt::Deklaration { name, wert, .. } if name == "z" && wert.typ == Typ::Zoi));
        let AnweisungArt::Folge(teile) = &programm.haupt[4].art else { panic!() };
        assert!(matches!(teile[1].art, AnweisungArt::Zuweisung { .. }) && matches!(teile[2].art, AnweisungArt::Zuweisung { .. }));

        for (quelle, meldung) in [
            ("SOG AU (a, b, c) = (1, 2) OIDA", "Des Tupel hot 2 Werte, du wüst 3 draus mochn."),
            ("SOG AU (a, b) = 5 OIDA", "Zum Zerlegn brauchts a Tupel mit 2 Werten, des do is a ZOI."),
            ("SOG AU t (ZOI, ZOI) = (1, \"zwa\") OIDA", "'t' soll a (ZOI, ZOI) sei, oba des do is a (ZOI, KETTN)."),
            ("SOG AU t = (1, 2) OIDA\nSCHREIB(t.2) OIDA", "A Föd '2' gibt's in '(ZOI, ZOI)' ned. Es gibt: 0, 1."),
            ("SOG AU a = 1 OIDA\n(a, 2) = (1, 2) OIDA", "Do kaun ma nix zuaweisn. Links vom = ghört a Variable, a Föd oda a Stö in ana LISTN."),
            ("SOG AU a = 1 OIDA\n(a, a) = (1, \"x\") OIDA", "'a' is a ZOI, do kaunst ka KETTN einetuan."),
        ] {
            assert_eq!(fehler(quelle).meldung, meldung, "{quelle}");
        }
        assert!(fehler("SOG AU u = (1, NIX) OIDA").meldung.starts_with("Bei NIX steht da Typ ned fest, so kaun des ned in a Tupel."));
        assert!(fehler("SOG AU u = (1, []) OIDA").meldung.starts_with("Bei [] steht da Typ ned fest"));
    }

    #[test]
    fn klasse_mit_bau_block_und_gemeinsamem() {
        const WESEN: &str = "KLASSE Wesen\n FIX GRENZE = 10 OIDA\n nam KETTN\n lebn ZOI = 0\n BEIM BAUN\n  SÖWA.lebn = Wesen.GRENZE OIDA\n PASST SCHO\n \
             GMEINSAM FUNKTIAUN neich(n KETTN = \"a\") GIBT ZRUCK Wesen\n  GIB ZRUCK Wesen(n) OIDA\n PASST SCHO\n \
             FUNKTIAUN sog() GIBT ZRUCK KETTN\n  GIB ZRUCK SÖWA.nam OIDA\n PASST SCHO\nPASST SCHO\n";
        let programm = ok(&format!("{WESEN}SOG AU w = Wesen.neich() OIDA\nSOG AU g = Wesen.GRENZE + 1 OIDA\nSOG AU x = Wesen.neich(n: \"b\").sog() OIDA"));
        // Wesen.neich() ist ein gewöhnlicher Aufruf (mit der Vorgabe), Wesen.GRENZE der Wert selbst.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        assert!(matches!(&wert.art, AusdruckArt::Aufruf { name, argumente } if name == "Wesen.neich" && argumente.len() == 1), "{:?}", wert.art);
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[1].art else { panic!() };
        assert!(matches!(&wert.art, AusdruckArt::Binaer { links, .. } if matches!(links.art, AusdruckArt::Zoi(10))), "{:?}", wert.art);
        // Der Block ist als Methode geprüft; in der Liste der Methoden für Meldungen kommt er nicht vor.
        assert!(programm.typen.klassen[0].methoden.iter().any(|m| m.name == BAU_METHODE));
        assert_eq!(fehler(&format!("{WESEN}Wesen(\"a\").gibts_ned() OIDA")).meldung, "A Methode 'gibts_ned' gibt's in 'Wesen' ned. Es gibt: sog.");
        for (quelle, meldung) in [
            ("SCHREIB(Wesen.gibts_ned()) OIDA", "'Wesen' hot ka FUNKTIAUN 'gibts_ned' mit GMEINSAM davua. Es gibt: neich. (A Methode ruaft ma an an Objekt auf, ned an da KLASSE.)"),
            ("SCHREIB(Wesen.NED_DO) OIDA", "'Wesen' hot kan festn Wert 'NED_DO' (FIX in da KLASSE). A Föd lest ma an an Objekt, ned an da KLASSE."),
            ("SCHREIB(Wesen.nam) OIDA", "'Wesen' hot kan festn Wert 'nam' (FIX in da KLASSE). A Föd lest ma an an Objekt, ned an da KLASSE."),
            ("SCHREIB(Wesen(\"a\").neich()) OIDA", "A Methode 'neich' gibt's in 'Wesen' ned. Es gibt: sog."),
            ("SCHREIB(Wesen.neich(1)) OIDA", "'Wesen.neich' wü ois 1. Wert a KETTN, du gibst eam a ZOI."),
        ] {
            assert_eq!(fehler(&format!("{WESEN}{quelle}")).meldung, meldung, "{quelle}");
        }
        // In einer Funktion der Klasse gibt es kein Objekt; aus dem Block kommt nichts zurück.
        assert_eq!(fehler("KLASSE K\n n ZOI\n GMEINSAM FUNKTIAUN f() GIBT ZRUCK ZOI\n  GIB ZRUCK SÖWA.n OIDA\n PASST SCHO\nPASST SCHO").meldung, "SÖWA gibt's nur in ana Methode.");
        assert!(fehler("KLASSE K\n BEIM BAUN\n  GIB ZRUCK 5 OIDA\n PASST SCHO\nPASST SCHO").meldung.starts_with("In BEIM BAUN gibt's nix zum Zruckgebn"));
    }

    #[test]
    fn gemeinsame_funktion_darf_an_geheimes() {
        const KONTO: &str = "KLASSE Konto\n GHEIM stand ZOI = 0\n GHEIM FUNKTIAUN doppelt() GIBT ZRUCK ZOI\n  GIB ZRUCK SÖWA.stand * 2 OIDA\n PASST SCHO\n \
             GMEINSAM FUNKTIAUN neich_mit(wia_vü ZOI) GIBT ZRUCK Konto\n  SOG AU k = Konto() OIDA\n  k.stand = wia_vü OIDA\n  k.stand = k.doppelt() OIDA\n  GIB ZRUCK k OIDA\n PASST SCHO\nPASST SCHO\n";
        ok(&format!("{KONTO}SOG AU k = Konto.neich_mit(5) OIDA"));
        // Von außen bleibt es zu, auch für die gemeinsame Funktion einer anderen Klasse.
        for quelle in [
            "SOG AU k = Konto.neich_mit(5) OIDA\nk.stand = 1 OIDA",
            "KLASSE Dieb\n GMEINSAM FUNKTIAUN nimm(k Konto) GIBT ZRUCK ZOI\n  GIB ZRUCK k.stand OIDA\n PASST SCHO\nPASST SCHO",
            "FUNKTIAUN nimm(k Konto) GIBT ZRUCK ZOI\n  GIB ZRUCK k.stand OIDA\nPASST SCHO",
        ] {
            let meldung = fehler(&format!("{KONTO}{quelle}")).meldung;
            assert_eq!(meldung, "Des Föd 'stand' is GHEIM: Do kumman nur de Methodn von 'Konto' söwa dazua.", "{quelle}");
        }
        let meldung = fehler(&format!("{KONTO}SOG AU d = Konto.neich_mit(5).doppelt() OIDA")).meldung;
        assert_eq!(meldung, "De Methode 'doppelt' is GHEIM: De kennan nur de Methodn von 'Konto' söwa aufruafn.");
    }

    #[test]
    fn geteilte_variablen() {
        let programm = ok("SOG AU zöhla = 0 OIDA\nSOG AU bleibt = 5 OIDA\nSOG AU mehr = FUNKTIAUN() => zöhla += bleibt OIDA\nmehr() OIDA\nzöhla = zöhla + 1 OIDA\nSCHREIB(zöhla) OIDA");
        // Die Variable, die drinnen geändert wird, ist ein Objekt der versteckten Vorlage; die andere bleibt, was sie war.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[0].art else { panic!() };
        let AusdruckArt::Neu { klasse, argumente } = &wert.art else { panic!("{:?}", wert.art) };
        assert_eq!(programm.typen.klassen[*klasse as usize].name, "#Zelle VON ZOI");
        assert!(matches!(argumente[0].art, AusdruckArt::Zoi(0)));
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[1].art else { panic!() };
        assert!(matches!(wert.art, AusdruckArt::Zoi(5)));
        // Drinnen: geschrieben wird ins Feld des mitgenommenen Platzes, gelesen wird die Kopie von `bleibt`.
        let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[2].art else { panic!() };
        let AusdruckArt::Lambda { funktion, fang, .. } = &wert.art else { panic!() };
        assert_eq!(fang.len(), 2);
        assert!(fang.iter().any(|f| f.name == "zöhla" && matches!(f.typ, Typ::Klasse(_))), "{fang:?}");
        assert!(fang.iter().any(|f| f.name == "bleibt" && f.typ == Typ::Zoi), "{fang:?}");
        let AnweisungArt::Zuweisung { ziel, wert, .. } = &funktion.rumpf[0].art else { panic!("{:?}", funktion.rumpf[0].art) };
        assert!(matches!(&ziel.art, AusdruckArt::Feld { objekt, name, .. } if name == "#wert" && matches!(objekt.art, AusdruckArt::Variable { .. })));
        assert!(matches!(wert.art, AusdruckArt::Variable { .. }));
        // Draußen genauso: lesen und schreiben über das Feld.
        let AnweisungArt::Zuweisung { ziel, wert, .. } = &programm.haupt[4].art else { panic!() };
        assert!(matches!(ziel.art, AusdruckArt::Feld { .. }) && ziel.typ == Typ::Zoi);
        assert!(matches!(&wert.art, AusdruckArt::Binaer { links, .. } if matches!(links.art, AusdruckArt::Feld { .. })));
        // Der Typ nach außen bleibt der des Werts: Meldungen reden von ZOI, nicht vom Platz.
        let f = fehler("SOG AU z = 0 OIDA\nSOG AU f = FUNKTIAUN() => z += 1 OIDA\nz = \"a\" OIDA");
        assert_eq!(f.meldung, "'z' is a ZOI, do kaunst ka KETTN einetuan.");
        // Was nicht mit SOG AU angesagt ist, bleibt eine Kopie: die Variable einer Schleife, ein Parameter.
        let f = fehler("FIA i VON 1 BIS 3 TUA\n SOG AU f = FUNKTIAUN() => i += 1 OIDA\nPASST SCHO");
        assert!(f.meldung.starts_with("'i' kummt von außn und is ka Variable, de mit SOG AU augsogt is"), "{}", f.meldung);
    }

    #[test]
    fn ueberladen_und_rechenzeichen() {
        const KOPF: &str = "STRUKTUR V\n x ZOI\nPASST SCHO\n\
             FUNKTIAUN zeig(z ZOI) GIBT ZRUCK ZOI\n GIB ZRUCK 1 OIDA\nPASST SCHO\n\
             FUNKTIAUN zeig(k KOMMAZOI) GIBT ZRUCK ZOI\n GIB ZRUCK 2 OIDA\nPASST SCHO\n\
             FUNKTIAUN zeig(t KETTN, dazua ZOI = 7) GIBT ZRUCK ZOI\n GIB ZRUCK 3 OIDA\nPASST SCHO\n\
             FUNKTIAUN +(a V, b V) GIBT ZRUCK V\n GIB ZRUCK V(a.x + b.x) OIDA\nPASST SCHO\n\
             FUNKTIAUN -(a V) GIBT ZRUCK V\n GIB ZRUCK V(-a.x) OIDA\nPASST SCHO\n\
             FUNKTIAUN <(a V, b V) GIBT ZRUCK JONA\n GIB ZRUCK a.x < b.x OIDA\nPASST SCHO\n";
        let programm = ok(&format!(
            "{KOPF}SOG AU a = zeig(1) OIDA\nSOG AU b = zeig(1.5) OIDA\nSOG AU c = zeig(\"x\") OIDA\nSOG AU d = zeig(dazua: 2, t: \"x\") OIDA\n\
             SOG AU v = V(1) + V(2) OIDA\nSOG AU m = -v OIDA\nSOG AU g = v >= m OIDA\nv += V(5) OIDA\nSOG AU zoin = 1 + 2 OIDA\nSOG AU gr = v > m OIDA"
        ));
        let wert = |stelle: usize| {
            let AnweisungArt::Deklaration { wert, .. } = &programm.haupt[stelle].art else { panic!("{:?}", programm.haupt[stelle]) };
            wert.clone()
        };
        let aufruf = |stelle: usize| match wert(stelle).art {
            AusdruckArt::Aufruf { name, argumente } => (name, argumente),
            anders => panic!("{anders:?}"),
        };
        // Jede Fassung hat ihren eigenen Namen; die Typen der Werte sagen, welche gemeint ist.
        assert_eq!((aufruf(0).0.as_str(), aufruf(1).0.as_str(), aufruf(2).0.as_str()), ("zeig#01", "zeig#02", "zeig#03"));
        assert_eq!(programm.funktionen.iter().filter(|f| f.name.starts_with("zeig#0")).count(), 3);
        // Mit Vorgabe und mit Namen: Die Werte stehen danach in der Reihenfolge der Parameter.
        assert!(matches!(aufruf(2).1[1].art, AusdruckArt::Zoi(7)));
        let (name, werte) = aufruf(3);
        assert!(name == "zeig#03" && matches!(werte[0].art, AusdruckArt::Text(_)) && matches!(werte[1].art, AusdruckArt::Zoi(2)));
        // Rechenzeichen: aus der Rechnung wird der Aufruf der Funktion mit diesem Namen.
        assert_eq!(aufruf(4).0, "+");
        assert_eq!(aufruf(5).0, "-");
        // v >= m ist NED (v < m).
        let AusdruckArt::Unaer { op: UnaerOp::Ned, innen } = wert(6).art else { panic!("{:?}", wert(6).art) };
        assert!(matches!(&innen.art, AusdruckArt::Aufruf { name, .. } if name == "<"));
        // v += w ist v = v + w.
        let AnweisungArt::Zuweisung { op: None, wert: summe, .. } = &programm.haupt[7].art else { panic!("{:?}", programm.haupt[7].art) };
        assert!(matches!(&summe.art, AusdruckArt::Aufruf { name, .. } if name == "+"));
        // Womit die Sprache selbst rechnen kann, bleibt, wie es ist.
        assert!(matches!(wert(8).art, AusdruckArt::Binaer { .. }));
        // v > m ist m < v: dieselbe Funktion, die Seiten getauscht.
        let (name, werte) = aufruf(9);
        assert!(name == "<" && matches!(&werte[0].art, AusdruckArt::Variable { name, .. } if name == "m"), "{werte:?}");
        assert_eq!(
            fehler(&format!("{KOPF}FUNKTIAUN *(a ZOI, b KOMMAZOI) GIBT ZRUCK ZOI\n GIB ZRUCK a OIDA\nPASST SCHO")).meldung,
            "Damit rechnet OIDA scho söwa: '*' kaunst nur fia eigene Typen festlegn."
        );

        for (quelle, meldung) in [
            ("zeig(WOAHR) OIDA", "Ka Fassung von 'zeig' passt zu (JONA). Es gibt: zeig(ZOI), zeig(KOMMAZOI), zeig(KETTN, ZOI)."),
            ("zeig() OIDA", "Ka Fassung von 'zeig' passt zu (). Es gibt: zeig(ZOI), zeig(KOMMAZOI), zeig(KETTN, ZOI)."),
            ("SOG AU f = zeig OIDA", "'zeig' gibt's in mehreren Fassungen: Ois Wert geht des ned, weu ned feststeht, wöche gmant is. Pack den Aufruf in a FUNKTIAUN ohne Nom."),
            ("SCHREIB(V(1) + 1) OIDA", "A V + a ZOI? Des geht si ned aus."),
            ("SCHREIB(V(1) * V(1)) OIDA", "A V * a V? Des geht si ned aus."),
            ("FUNKTIAUN zeig(nomoi ZOI) GIBT ZRUCK ZOI\n GIB ZRUCK 4 OIDA\nPASST SCHO", "De FUNKTIAUN 'zeig' gibt's scho mit genau de Werte. Zwa Fassungen miassn si in de Typen von ihre Werte unterscheidn."),
            ("FUNKTIAUN *(a V) GIBT ZRUCK V\n GIB ZRUCK a OIDA\nPASST SCHO", "'*' braucht genau zwa Werte: den links und den rechts vom Zeichn."),
            ("FUNKTIAUN /(a V, b V)\nPASST SCHO", "'/' muass wos zruckgebn: des Ergebnis von da Rechnung."),
        ] {
            assert_eq!(fehler(&format!("{KOPF}{quelle}")).meldung, meldung, "{quelle}");
        }
        // Passen zwei Fassungen gleich gut, muss man es genauer sagen.
        let f = fehler("FUNKTIAUN f(a KOMMAZOI, b ZOI)\nPASST SCHO\nFUNKTIAUN f(a ZOI, b KOMMAZOI)\nPASST SCHO\nf(1, 2) OIDA");
        assert!(f.meldung.starts_with("Zu (ZOI, ZOI) passn mehrere Fassungen von 'f': f(KOMMAZOI, ZOI), f(ZOI, KOMMAZOI)."), "{}", f.meldung);
    }

    #[test]
    fn bedingungen_die_die_sprache_kennt() {
        const KOPF: &str = "STRUKTUR P\n x ZOI\nPASST SCHO\nSTRUKTUR B\n x ZOI\nPASST SCHO\nKLASSE D\n n ZOI\nPASST SCHO\n\
             FUNKTIAUN <(a B, b B) GIBT ZRUCK JONA\n GIB ZRUCK a.x < b.x OIDA\nPASST SCHO\n\
             FUNKTIAUN gr VON T IS A Vagleichboa(a T, b T) GIBT ZRUCK T\n WENN a < b DAUN\n  GIB ZRUCK b OIDA\n PASST SCHO\n GIB ZRUCK a OIDA\nPASST SCHO\n\
             FUNKTIAUN dopplt VON T IS A Rechnzoi(a T) GIBT ZRUCK KOMMAZOI\n GIB ZRUCK a * 2.0 OIDA\nPASST SCHO\n\
             FUNKTIAUN schl VON T IS A Schlissl(a T) GIBT ZRUCK VAZEICHNIS VON T UND ZOI\n GIB ZRUCK VAZEICHNIS VON T UND ZOI() OIDA\nPASST SCHO\n";
        // Vergleichen: Zahlen, Texte und alles mit einem eigenen <. Zahl: ZOI und KOMMAZOI. Schlüssel: was für sich steht.
        ok(&format!(
            "{KOPF}SOG AU a = gr(1, 2) OIDA\nSOG AU b = gr(1.5, 2.5) OIDA\nSOG AU c = gr(\"a\", \"b\") OIDA\nSOG AU d = gr(B(1), B(2)) OIDA\n\
             SOG AU e = dopplt(1) + dopplt(1.5) OIDA\nSOG AU f = schl(P(1)) OIDA\nSOG AU g = schl((1, \"a\")) OIDA\nSOG AU h = schl(WOAHR) OIDA"
        ));
        for (quelle, meldung) in [
            ("gr(WOAHR, FOISCH) OIDA", "Bei 'gr' muass T wos, des si mit < vagleichn losst, sei (T IS A Vagleichboa), oba a JONA is des ned."),
            ("gr(P(1), P(2)) OIDA", "Bei 'gr' muass T wos, des si mit < vagleichn losst, sei (T IS A Vagleichboa), oba a P is des ned."),
            ("dopplt(\"a\") OIDA", "Bei 'dopplt' muass T a Zoi (ZOI oda KOMMAZOI) sei (T IS A Rechnzoi), oba a KETTN is des ned."),
            ("schl(D(1)) OIDA", "Bei 'schl' muass T wos, des a Schlissl in an VAZEICHNIS sei kaun, sei (T IS A Schlissl), oba a D is des ned."),
        ] {
            assert_eq!(fehler(&format!("{KOPF}{quelle}")).meldung, meldung, "{quelle}");
        }
        // Heißt eine Schnittstelle so, gilt die.
        let f = fehler("SCHNITTSTÖ Schlissl\n FUNKTIAUN sperr()\nPASST SCHO\nFUNKTIAUN f VON T IS A Schlissl(a T)\nPASST SCHO\nf(1) OIDA");
        assert_eq!(f.meldung, "Bei 'f' muass T 'Schlissl' kenna (T IS A Schlissl), oba a ZOI kaun des ned.");
    }

    #[test]
    fn vorlagen_koennen_schnittstellen() {
        const KOPF: &str = "SCHNITTSTÖ Zöhboa\n FUNKTIAUN wia_vü() GIBT ZRUCK ZOI\nPASST SCHO\n\
             KLASSE Stapl VON T KAUN Zöhboa\n drin LISTN VON T\n FUNKTIAUN wia_vü() GIBT ZRUCK ZOI\n  GIB ZRUCK LÄNGN(SÖWA.drin) OIDA\n PASST SCHO\nPASST SCHO\n";
        let programm = ok(&format!("{KOPF}SOG AU s = Stapl VON ZOI([1]) OIDA\nSOG AU z Zöhboa = s OIDA\nSOG AU n = z.wia_vü() OIDA\nSOG AU olle LISTN VON Zöhboa = [s, Stapl VON KETTN([])] OIDA"));
        // Jede Fassung trägt für sich ein, dass sie die Schnittstelle kann.
        let zoehbar = programm.typen.klassen.iter().position(|k| k.name == "Zöhboa").unwrap() as u32;
        for name in ["Stapl VON ZOI", "Stapl VON KETTN"] {
            let k = programm.typen.klassen.iter().find(|k| k.name == name).unwrap_or_else(|| panic!("{name} fehlt"));
            assert_eq!(k.kann, vec![zoehbar], "{name}");
        }
        // Stimmt eine Methode nicht oder fehlt sie, sagt es der Compiler bei der Fassung.
        let f = fehler("SCHNITTSTÖ Zöhboa\n FUNKTIAUN wia_vü() GIBT ZRUCK ZOI\nPASST SCHO\nKLASSE Sackl VON T KAUN Zöhboa\n drin T\nPASST SCHO\nSOG AU s = Sackl VON ZOI(1) OIDA");
        assert_eq!(f.meldung, "'Sackl VON ZOI' kaun 'Zöhboa' no ned: De Methode 'wia_vü' fehlt.");
    }
}
