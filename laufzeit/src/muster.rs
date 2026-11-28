//! Reguläre Ausdrücke (für `BRAUCH musta OIDA`).
//!
//! Ein Muster wird in ein kleines Programm übersetzt und von einer Maschine ausgeführt, die
//! alle Möglichkeiten gleichzeitig verfolgt (nach Pike und Thompson). Dadurch dauert die Suche
//! nie länger als Länge des Textes mal Größe des Musters: Ein Muster wie `(a+)+b`, an dem
//! Maschinen mit Zurückgehen bei langen Texten praktisch hängen bleiben, ist hier harmlos.
//! Der Preis: Rückverweise (`\1`) und Vor- und Rückschau (`(?=...)`) gibt es nicht.
//!
//! Was ein Muster kann:
//!
//! ```text
//! a   .   \d \w \s \D \W \S   [a-z_]  [^0-9]   ^  $  \b \B
//! (...)  (?:...)   a|b   a*  a+  a?  a{3}  a{2,}  a{2,5}   und sparsam: *? +? ?? {2,5}?
//! (?i) ganz vorne: Groß und Klein zählen gleich;  (?s): der Punkt passt auch auf ein
//! Zeilenende;  (?m): ^ und $ gelten an jeder Zeile
//! ```
//!
//! Gezählt wird in Zeichen, wie überall in OIDA.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::{ListenKopf, TextKopf, abbruch_ohne_zeile, bytes, liste_aus_texten, neuer_text, oida_liste_neu};

/// Größer wird das Programm zu einem Muster nicht (`a{1000}{1000}` wäre eine Million Schritte).
const GROESSTES_PROGRAMM: usize = 20_000;

// ------------------------------------------------------------------ der Baum

#[derive(Debug, Clone, PartialEq)]
enum Teil {
    Bereich(char, char),
    Ziffer(bool),
    Wort(bool),
    Leer(bool),
}

#[derive(Debug, Clone, PartialEq)]
struct Klasse {
    negiert: bool,
    teile: Vec<Teil>,
}

#[derive(Debug, Clone, PartialEq)]
enum Knoten {
    Zeichen(char),
    Irgendeins,
    Klasse(Klasse),
    Anfang,
    Ende,
    /// `\b` (falsch) oder `\B` (wahr: gerade keine Grenze)
    Wortgrenze(bool),
    Folge(Vec<Knoten>),
    Auswahl(Vec<Knoten>),
    /// Mit Nummer: eine Klammer, die sich merkt, was sie gefunden hat.
    Gruppe(Box<Knoten>, Option<usize>),
    Mehrmals { innen: Box<Knoten>, min: u32, max: Option<u32>, gierig: bool },
}

fn ist_wort(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Teil {
    fn passt(&self, c: char) -> bool {
        match self {
            Teil::Bereich(von, bis) => (*von..=*bis).contains(&c),
            Teil::Ziffer(nicht) => c.is_ascii_digit() != *nicht,
            Teil::Wort(nicht) => ist_wort(c) != *nicht,
            Teil::Leer(nicht) => c.is_whitespace() != *nicht,
        }
    }
}

/// Aus dem Text eines Musters wird der Baum.
struct Leser {
    zeichen: Vec<char>,
    i: usize,
    gruppen: usize,
}

impl Leser {
    fn schau(&self) -> Option<char> {
        self.zeichen.get(self.i).copied()
    }

    fn nimm(&mut self) -> Option<char> {
        let c = self.schau();
        self.i += 1;
        c
    }

    fn fehler<T>(&self, was: &str) -> Result<T, String> {
        Err(format!("{was} (an da Stö {})", self.i.min(self.zeichen.len())))
    }

    /// a|b|c
    fn auswahl(&mut self) -> Result<Knoten, String> {
        let mut zweige = vec![self.folge()?];
        while self.schau() == Some('|') {
            self.i += 1;
            zweige.push(self.folge()?);
        }
        Ok(if zweige.len() == 1 { zweige.pop().unwrap() } else { Knoten::Auswahl(zweige) })
    }

    fn folge(&mut self) -> Result<Knoten, String> {
        let mut teile = Vec::new();
        while let Some(c) = self.schau() {
            if c == '|' || c == ')' {
                break;
            }
            let stueck = self.stueck()?;
            teile.push(self.wiederholung(stueck)?);
        }
        Ok(Knoten::Folge(teile))
    }

    /// Hinter einem Stück: * + ? {n,m}, jeweils auch sparsam mit ? dahinter.
    fn wiederholung(&mut self, innen: Knoten) -> Result<Knoten, String> {
        let einfach = match self.schau() {
            Some('*') => Some((0, None)),
            Some('+') => Some((1, None)),
            Some('?') => Some((0, Some(1))),
            _ => None,
        };
        let (min, max) = match einfach {
            Some(grenzen) => {
                self.i += 1;
                grenzen
            }
            None if self.schau() == Some('{') => match self.grenzen() {
                Some(grenzen) => grenzen,
                // Keine Zahlen in der Klammer: Dann ist { ein gewöhnliches Zeichen (wie in den meisten Maschinen).
                None => return Ok(innen),
            },
            None => return Ok(innen),
        };
        if matches!(innen, Knoten::Anfang | Knoten::Ende | Knoten::Wortgrenze(_)) {
            return self.fehler("Des do kaun ma ned wiederhoin");
        }
        if max.is_some_and(|max| max < min) {
            return self.fehler("In da Klammer steht de größare Zoi vuan");
        }
        let gierig = if self.schau() == Some('?') {
            self.i += 1;
            false
        } else {
            true
        };
        if matches!(self.schau(), Some('*' | '+' | '?')) {
            return self.fehler("Zwa Wiederholungen hintaranaund gengan ned");
        }
        Ok(Knoten::Mehrmals { innen: Box::new(innen), min, max, gierig })
    }

    /// `{3}`, `{2,}`, `{2,5}`. Steht dort etwas anderes, bleibt die Stelle, wo sie war.
    fn grenzen(&mut self) -> Option<(u32, Option<u32>)> {
        let anfang = self.i;
        self.i += 1;
        let zahl = |l: &mut Leser| -> Option<u32> {
            let von = l.i;
            while l.schau().is_some_and(|c| c.is_ascii_digit()) {
                l.i += 1;
            }
            let text: String = l.zeichen[von..l.i].iter().collect();
            text.parse().ok().filter(|n| *n <= 1000)
        };
        let ergebnis = (|| {
            let min = zahl(self)?;
            match self.nimm()? {
                '}' => Some((min, Some(min))),
                ',' if self.schau() == Some('}') => {
                    self.i += 1;
                    Some((min, None))
                }
                ',' => {
                    let max = zahl(self)?;
                    (self.nimm()? == '}').then_some((min, Some(max)))
                }
                _ => None,
            }
        })();
        if ergebnis.is_none() {
            self.i = anfang;
        }
        ergebnis
    }

    fn stueck(&mut self) -> Result<Knoten, String> {
        match self.nimm().unwrap() {
            '.' => Ok(Knoten::Irgendeins),
            '^' => Ok(Knoten::Anfang),
            '$' => Ok(Knoten::Ende),
            '(' => {
                let nummer = if self.zeichen[self.i..].starts_with(&['?', ':']) {
                    self.i += 2;
                    None
                } else if self.schau() == Some('?') {
                    return self.fehler("Des noch (? kenn i ned. Es gibt (?:...) fia a Klammer, de si nix merkt");
                } else {
                    self.gruppen += 1;
                    Some(self.gruppen)
                };
                let innen = self.auswahl()?;
                if self.nimm() != Some(')') {
                    return self.fehler("Do fehlt a )");
                }
                Ok(Knoten::Gruppe(Box::new(innen), nummer))
            }
            '[' => self.klasse(),
            '\\' => self.flucht(),
            '*' | '+' | '?' => self.fehler("Vua dem Zeichn steht nix, wos ma wiederhoin kunnt"),
            c => Ok(Knoten::Zeichen(c)),
        }
    }

    /// Was hinter einem `\` steht, außerhalb von eckigen Klammern.
    fn flucht(&mut self) -> Result<Knoten, String> {
        let Some(c) = self.nimm() else { return self.fehler("Hintam \\ fehlt wos") };
        let klasse = |teil| Knoten::Klasse(Klasse { negiert: false, teile: vec![teil] });
        Ok(match c {
            'd' => klasse(Teil::Ziffer(false)),
            'D' => klasse(Teil::Ziffer(true)),
            'w' => klasse(Teil::Wort(false)),
            'W' => klasse(Teil::Wort(true)),
            's' => klasse(Teil::Leer(false)),
            'S' => klasse(Teil::Leer(true)),
            'b' => Knoten::Wortgrenze(false),
            'B' => Knoten::Wortgrenze(true),
            'n' => Knoten::Zeichen('\n'),
            't' => Knoten::Zeichen('\t'),
            'r' => Knoten::Zeichen('\r'),
            c if c.is_ascii_digit() => return self.fehler("Rückverweise wia \\1 gibt's ned"),
            c if c.is_alphanumeric() => return self.fehler(&format!("\\{c} kenn i ned")),
            // Jedes andere Zeichen steht für sich selbst: \. \( \\ \$
            c => Knoten::Zeichen(c),
        })
    }

    /// `[a-z_]`, `[^0-9]`, `[\d.]`
    fn klasse(&mut self) -> Result<Knoten, String> {
        let negiert = self.schau() == Some('^');
        if negiert {
            self.i += 1;
        }
        let mut teile = Vec::new();
        let mut erstes = true;
        loop {
            let Some(c) = self.nimm() else { return self.fehler("Do fehlt a ]") };
            if c == ']' && !erstes {
                break;
            }
            erstes = false;
            let von = if c == '\\' {
                let Some(d) = self.nimm() else { return self.fehler("Hintam \\ fehlt wos") };
                match d {
                    'd' | 'D' | 'w' | 'W' | 's' | 'S' => {
                        teile.push(match d {
                            'd' => Teil::Ziffer(false),
                            'D' => Teil::Ziffer(true),
                            'w' => Teil::Wort(false),
                            'W' => Teil::Wort(true),
                            's' => Teil::Leer(false),
                            _ => Teil::Leer(true),
                        });
                        continue;
                    }
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    d if d.is_alphanumeric() => return self.fehler(&format!("\\{d} kenn i ned")),
                    d => d,
                }
            } else {
                c
            };
            // a-z: ein Bereich. Ein - ganz hinten (vor der Klammer) ist ein gewöhnliches Zeichen.
            if self.schau() == Some('-') && self.zeichen.get(self.i + 1).is_some_and(|c| *c != ']') {
                self.i += 1;
                let mut bis = self.nimm().unwrap();
                if bis == '\\' {
                    let Some(d) = self.nimm() else { return self.fehler("Hintam \\ fehlt wos") };
                    bis = d;
                }
                if bis < von {
                    return self.fehler(&format!("Bei {von}-{bis} steht des größare Zeichn vuan"));
                }
                teile.push(Teil::Bereich(von, bis));
            } else {
                teile.push(Teil::Bereich(von, von));
            }
        }
        Ok(Knoten::Klasse(Klasse { negiert, teile }))
    }
}

// ------------------------------------------------------------- das Programm

#[derive(Debug, Clone)]
enum Befehl {
    Zeichen(char),
    Irgendeins,
    Klasse(usize),
    Anfang,
    Ende,
    Wortgrenze(bool),
    /// Zwei Wege; der erste hat Vorrang.
    Teilung(usize, usize),
    Sprung(usize),
    /// Die Stelle im Text in diesem Fach merken (Anfang und Ende jeder Klammer).
    Merk(usize),
    Treffer,
}

struct Programm {
    befehle: Vec<Befehl>,
    klassen: Vec<Klasse>,
    /// Fächer für die Stellen: zwei je Klammer, die ersten zwei für den ganzen Treffer.
    faecher: usize,
    gleich: bool,
    punkt_alles: bool,
    zeilenweise: bool,
}

struct Bauer {
    befehle: Vec<Befehl>,
    klassen: Vec<Klasse>,
}

impl Bauer {
    fn neu(&mut self, befehl: Befehl) -> Result<usize, String> {
        if self.befehle.len() >= GROESSTES_PROGRAMM {
            return Err("Des Musta is z'groß (z'vü Wiederholungen ineinaunda)".to_string());
        }
        self.befehle.push(befehl);
        Ok(self.befehle.len() - 1)
    }

    fn baue(&mut self, knoten: &Knoten) -> Result<(), String> {
        match knoten {
            Knoten::Zeichen(c) => drop(self.neu(Befehl::Zeichen(*c))?),
            Knoten::Irgendeins => drop(self.neu(Befehl::Irgendeins)?),
            Knoten::Klasse(klasse) => {
                self.klassen.push(klasse.clone());
                self.neu(Befehl::Klasse(self.klassen.len() - 1))?;
            }
            Knoten::Anfang => drop(self.neu(Befehl::Anfang)?),
            Knoten::Ende => drop(self.neu(Befehl::Ende)?),
            Knoten::Wortgrenze(nicht) => drop(self.neu(Befehl::Wortgrenze(*nicht))?),
            Knoten::Folge(teile) => {
                for teil in teile {
                    self.baue(teil)?;
                }
            }
            Knoten::Auswahl(zweige) => {
                // T(l1, x) l1: zweig1 S(ende) x: T(l2, y) l2: zweig2 S(ende) y: zweig3 ende:
                let mut spruenge = Vec::new();
                for (i, zweig) in zweige.iter().enumerate() {
                    if i + 1 < zweige.len() {
                        let teilung = self.neu(Befehl::Teilung(0, 0))?;
                        self.baue(zweig)?;
                        spruenge.push(self.neu(Befehl::Sprung(0))?);
                        self.befehle[teilung] = Befehl::Teilung(teilung + 1, self.befehle.len());
                    } else {
                        self.baue(zweig)?;
                    }
                }
                let ende = self.befehle.len();
                for sprung in spruenge {
                    self.befehle[sprung] = Befehl::Sprung(ende);
                }
            }
            Knoten::Gruppe(innen, nummer) => {
                if let Some(nummer) = nummer {
                    self.neu(Befehl::Merk(nummer * 2))?;
                }
                self.baue(innen)?;
                if let Some(nummer) = nummer {
                    self.neu(Befehl::Merk(nummer * 2 + 1))?;
                }
            }
            Knoten::Mehrmals { innen, min, max, gierig } => {
                for _ in 0..*min {
                    self.baue(innen)?;
                }
                // Die Wege einer Teilung: gierig zuerst hinein, sparsam zuerst vorbei.
                let wege = |hinein: usize, vorbei: usize| if *gierig { Befehl::Teilung(hinein, vorbei) } else { Befehl::Teilung(vorbei, hinein) };
                match max {
                    None => {
                        // l: T(hinein, ende) innen S(l) ende:
                        let teilung = self.neu(Befehl::Teilung(0, 0))?;
                        self.baue(innen)?;
                        self.neu(Befehl::Sprung(teilung))?;
                        self.befehle[teilung] = wege(teilung + 1, self.befehle.len());
                    }
                    Some(max) => {
                        // Für jedes Mal, das noch sein darf: T(hinein, ende) innen
                        let mut teilungen = Vec::new();
                        for _ in *min..*max {
                            teilungen.push(self.neu(Befehl::Teilung(0, 0))?);
                            self.baue(innen)?;
                        }
                        let ende = self.befehle.len();
                        for teilung in teilungen {
                            self.befehle[teilung] = wege(teilung + 1, ende);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

fn uebersetze(muster: &str) -> Result<Programm, String> {
    let mut zeichen: Vec<char> = muster.chars().collect();
    // Ganz vorne: (?i), (?s), (?m), auch zusammen: (?im)
    let (mut gleich, mut punkt_alles, mut zeilenweise) = (false, false, false);
    if zeichen.starts_with(&['(', '?']) {
        if let Some(zu) = zeichen.iter().position(|c| *c == ')') {
            let schalter = &zeichen[2..zu];
            if !schalter.is_empty() && schalter.iter().all(|c| "ism".contains(*c)) {
                gleich = schalter.contains(&'i');
                punkt_alles = schalter.contains(&'s');
                zeilenweise = schalter.contains(&'m');
                zeichen.drain(..=zu);
            }
        }
    }
    let mut leser = Leser { zeichen, i: 0, gruppen: 0 };
    let baum = leser.auswahl()?;
    if leser.i < leser.zeichen.len() {
        return leser.fehler("De ) do ghört zu kana Klammer");
    }
    let mut bauer = Bauer { befehle: Vec::new(), klassen: Vec::new() };
    bauer.neu(Befehl::Merk(0))?;
    bauer.baue(&baum)?;
    bauer.neu(Befehl::Merk(1))?;
    bauer.neu(Befehl::Treffer)?;
    Ok(Programm { befehle: bauer.befehle, klassen: bauer.klassen, faecher: (leser.gruppen + 1) * 2, gleich, punkt_alles, zeilenweise })
}

// ------------------------------------------------------------- die Maschine

/// Ein Weg durch das Muster, der gerade verfolgt wird: wo er im Programm steht und was er sich gemerkt hat.
#[derive(Clone)]
struct Weg {
    stelle: usize,
    faecher: Rc<Vec<i64>>,
}

/// Die Wege für eine Stelle im Text, in der Reihenfolge ihres Vorrangs; jeder Befehl höchstens einmal.
struct Wege {
    liste: Vec<Weg>,
    /// Welche Befehle für diese Stelle schon besucht sind (auch die, die kein Zeichen brauchen:
    /// So läuft eine Schleife, die nichts verbraucht, nicht ewig).
    drin: Vec<bool>,
    besucht: Vec<usize>,
}

impl Wege {
    fn neu(groesse: usize) -> Wege {
        Wege { liste: Vec::new(), drin: vec![false; groesse], besucht: Vec::new() }
    }

    fn leeren(&mut self) {
        for stelle in self.besucht.drain(..) {
            self.drin[stelle] = false;
        }
        self.liste.clear();
    }
}

fn gleiche_zeichen(a: char, b: char, gleich: bool) -> bool {
    a == b || (gleich && a.to_lowercase().eq(b.to_lowercase()))
}

impl Programm {
    fn passt_zeichen(&self, befehl: &Befehl, c: char) -> bool {
        match befehl {
            Befehl::Zeichen(d) => gleiche_zeichen(c, *d, self.gleich),
            Befehl::Irgendeins => self.punkt_alles || c != '\n',
            Befehl::Klasse(nummer) => {
                let klasse = &self.klassen[*nummer];
                let drin = klasse.teile.iter().any(|teil| {
                    teil.passt(c)
                        || (self.gleich && (c.to_lowercase().any(|k| teil.passt(k)) || c.to_uppercase().any(|g| teil.passt(g))))
                });
                drin != klasse.negiert
            }
            _ => false,
        }
    }

    /// Nimmt einen Weg auf und folgt gleich allem, was kein Zeichen braucht (Sprünge,
    /// Teilungen, Merken, Anfang und Ende).
    fn dazu(&self, wege: &mut Wege, text: &[char], wo: usize, stelle: usize, faecher: Rc<Vec<i64>>) {
        // Ohne Rekursion, damit ein großes Muster den Stapel nicht sprengt. Was zuletzt
        // daraufgelegt wird, kommt zuerst dran: Bei einer Teilung also der zweite Weg zuerst hinauf.
        let mut offen = vec![(stelle, faecher)];
        while let Some((stelle, faecher)) = offen.pop() {
            if wege.drin[stelle] {
                continue;
            }
            wege.drin[stelle] = true;
            wege.besucht.push(stelle);
            match &self.befehle[stelle] {
                Befehl::Sprung(ziel) => offen.push((*ziel, faecher)),
                Befehl::Teilung(erster, zweiter) => {
                    offen.push((*zweiter, faecher.clone()));
                    offen.push((*erster, faecher));
                }
                Befehl::Merk(fach) => {
                    let mut neu = (*faecher).clone();
                    neu[*fach] = wo as i64;
                    offen.push((stelle + 1, Rc::new(neu)));
                }
                Befehl::Anfang => {
                    if wo == 0 || (self.zeilenweise && text[wo - 1] == '\n') {
                        offen.push((stelle + 1, faecher));
                    }
                }
                Befehl::Ende => {
                    if wo == text.len() || (self.zeilenweise && text[wo] == '\n') {
                        offen.push((stelle + 1, faecher));
                    }
                }
                Befehl::Wortgrenze(nicht) => {
                    let davor = wo > 0 && ist_wort(text[wo - 1]);
                    let danach = wo < text.len() && ist_wort(text[wo]);
                    if (davor != danach) != *nicht {
                        offen.push((stelle + 1, faecher));
                    }
                }
                _ => wege.liste.push(Weg { stelle, faecher }),
            }
        }
    }

    /// Sucht ab der Stelle `ab` den ersten Treffer (den, der am weitesten links beginnt; bei
    /// mehreren Möglichkeiten die, die das Muster bevorzugt). `nur_ganz`: Es zählt nur ein
    /// Treffer, der bei `ab` beginnt und bis zum Ende des Textes geht.
    fn suche(&self, text: &[char], ab: usize, nur_ganz: bool) -> Option<Vec<i64>> {
        let mut jetzt = Wege::neu(self.befehle.len());
        let mut dann = Wege::neu(self.befehle.len());
        let leer = Rc::new(vec![-1i64; self.faecher]);
        let mut gefunden: Option<Rc<Vec<i64>>> = None;
        let mut wo = ab;
        loop {
            // Solange es noch keinen Treffer gibt, darf an jeder Stelle ein neuer Versuch
            // beginnen. Er kommt hinten dran: Was weiter links begonnen hat, geht vor.
            if gefunden.is_none() && (wo == ab || !nur_ganz) {
                self.dazu(&mut jetzt, text, wo, 0, leer.clone());
            }
            if jetzt.liste.is_empty() {
                // Kein Weg mehr offen. Ohne Treffer geht es an der nächsten Stelle neu los
                // (dort kann eine Wortgrenze oder ein Zeilenanfang sein, die es hier nicht gab).
                if gefunden.is_some() || nur_ganz || wo >= text.len() {
                    break;
                }
                jetzt.leeren();
                wo += 1;
                continue;
            }
            let zeichen = text.get(wo).copied();
            for i in 0..jetzt.liste.len() {
                let weg = jetzt.liste[i].clone();
                match &self.befehle[weg.stelle] {
                    Befehl::Treffer => {
                        if nur_ganz && wo != text.len() {
                            continue;
                        }
                        gefunden = Some(weg.faecher);
                        // Alles, was nach diesem Weg käme, hat weniger Vorrang und fällt weg.
                        break;
                    }
                    befehl => {
                        if zeichen.is_some_and(|c| self.passt_zeichen(befehl, c)) {
                            self.dazu(&mut dann, text, wo + 1, weg.stelle + 1, weg.faecher);
                        }
                    }
                }
            }
            jetzt.leeren();
            std::mem::swap(&mut jetzt, &mut dann);
            if zeichen.is_none() {
                break;
            }
            wo += 1;
        }
        gefunden.map(|faecher| (*faecher).clone())
    }
}

// ------------------------------------------------- für das Programm in OIDA

thread_local! {
    /// Die zuletzt gebrauchten Muster, fertig übersetzt: Wer in einer Schleife sucht, übersetzt nur einmal.
    static UEBERSETZT: RefCell<HashMap<String, Rc<Programm>>> = RefCell::new(HashMap::new());
}

fn programm(muster: &str) -> Result<Rc<Programm>, String> {
    UEBERSETZT.with(|alle| {
        let mut alle = alle.borrow_mut();
        if let Some(fertig) = alle.get(muster) {
            return Ok(fertig.clone());
        }
        let neu = Rc::new(uebersetze(muster)?);
        if alle.len() >= 64 {
            alle.clear();
        }
        alle.insert(muster.to_string(), neu.clone());
        Ok(neu)
    })
}

/// Ein Muster, das nicht stimmt, ist ein Fehler im Programm: Wer Muster von außen bekommt,
/// fragt vorher mit `musta_fehla`.
fn programm_oder_abbruch(muster: &str) -> Rc<Programm> {
    match programm(muster) {
        Ok(fertig) => fertig,
        Err(warum) => abbruch_ohne_zeile(&format!("Des Musta \"{muster}\" stimmt ned: {warum}. (Mit musta_fehla kaunst vuaher nochschaun.)")),
    }
}

/// # Safety
/// `text` muss ein gültiger Text sein.
unsafe fn als_text(text: *const TextKopf) -> String {
    String::from_utf8_lossy(unsafe { bytes(text) }).into_owned()
}

fn liste_aus_zahlen(zahlen: &[i64]) -> *mut ListenKopf {
    let liste = oida_liste_neu(8, zahlen.len() as i64);
    unsafe {
        std::ptr::copy_nonoverlapping(zahlen.as_ptr(), (*liste).daten as *mut i64, zahlen.len());
        (*liste).laenge = zahlen.len() as i64;
    }
    liste
}

/// Alle Treffer hintereinander, ohne dass sie sich überschneiden. Nach einem leeren Treffer
/// geht es ein Zeichen weiter (sonst käme derselbe immer wieder).
fn alle_treffer(programm: &Programm, text: &[char]) -> Vec<Vec<i64>> {
    let mut treffer = Vec::new();
    let mut ab = 0;
    while ab <= text.len() {
        let Some(faecher) = programm.suche(text, ab, false) else { break };
        let (von, bis) = (faecher[0] as usize, faecher[1] as usize);
        ab = if bis == von { bis + 1 } else { bis };
        treffer.push(faecher);
    }
    treffer
}

/// `musta_fehla(musta)`: null, wenn das Muster stimmt, sonst was daran falsch ist.
///
/// # Safety
/// `muster` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_muster_fehler(muster: *const TextKopf) -> *mut TextKopf {
    match programm(&unsafe { als_text(muster) }) {
        Ok(_) => std::ptr::null_mut(),
        Err(warum) => neuer_text(warum.as_bytes()),
    }
}

/// Passt das Muster auf den ganzen Text?
///
/// # Safety
/// Beide müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_muster_passt_ganz(text: *const TextKopf, muster: *const TextKopf) -> bool {
    let (text, muster) = unsafe { (als_text(text), als_text(muster)) };
    let zeichen: Vec<char> = text.chars().collect();
    programm_oder_abbruch(&muster).suche(&zeichen, 0, true).is_some()
}

/// Der erste Treffer ab der Stelle `ab`: die Stellen `[von, bis, von1, bis1, ...]` (der ganze
/// Treffer, dann jede Klammer; -1, wenn eine Klammer nicht dran war). Leer, wenn es keinen gibt.
///
/// # Safety
/// Beide müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_muster_suchen(text: *const TextKopf, muster: *const TextKopf, ab: i64) -> *mut ListenKopf {
    let (text, muster) = unsafe { (als_text(text), als_text(muster)) };
    let zeichen: Vec<char> = text.chars().collect();
    let ab = ab.clamp(0, zeichen.len() as i64) as usize;
    liste_aus_zahlen(&programm_oder_abbruch(&muster).suche(&zeichen, ab, false).unwrap_or_default())
}

/// Alle Treffer: vorne, wie viele Zahlen zu einem Treffer gehören, dann die Zahlen aller Treffer.
///
/// # Safety
/// Beide müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_muster_alle(text: *const TextKopf, muster: *const TextKopf) -> *mut ListenKopf {
    let (text, muster) = unsafe { (als_text(text), als_text(muster)) };
    let zeichen: Vec<char> = text.chars().collect();
    let programm = programm_oder_abbruch(&muster);
    let mut zahlen = vec![programm.faecher as i64];
    for treffer in alle_treffer(&programm, &zeichen) {
        zahlen.extend(treffer);
    }
    liste_aus_zahlen(&zahlen)
}

/// Was für einen Treffer eingesetzt wird: `$0` ist der ganze Treffer, `$1` bis `$9` die
/// Klammern, `$$` ein Dollarzeichen.
fn ersatz_fuer(ersatz: &[char], text: &[char], faecher: &[i64], aus: &mut String) {
    let mut i = 0;
    while i < ersatz.len() {
        match (ersatz[i], ersatz.get(i + 1)) {
            ('$', Some('$')) => {
                aus.push('$');
                i += 2;
            }
            ('$', Some(ziffer)) if ziffer.is_ascii_digit() => {
                let nummer = ziffer.to_digit(10).unwrap() as usize;
                if let (Some(von), Some(bis)) = (faecher.get(nummer * 2), faecher.get(nummer * 2 + 1)) {
                    if *von >= 0 && *bis >= *von {
                        aus.extend(&text[*von as usize..*bis as usize]);
                    }
                }
                i += 2;
            }
            (c, _) => {
                aus.push(c);
                i += 1;
            }
        }
    }
}

/// Ersetzt jeden Treffer.
///
/// # Safety
/// Alle drei müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_muster_ersetzen(text: *const TextKopf, muster: *const TextKopf, ersatz: *const TextKopf) -> *mut TextKopf {
    let (text, muster, ersatz) = unsafe { (als_text(text), als_text(muster), als_text(ersatz)) };
    let zeichen: Vec<char> = text.chars().collect();
    let ersatz: Vec<char> = ersatz.chars().collect();
    let programm = programm_oder_abbruch(&muster);
    let mut aus = String::with_capacity(text.len());
    let mut bisher = 0;
    for treffer in alle_treffer(&programm, &zeichen) {
        aus.extend(&zeichen[bisher..treffer[0] as usize]);
        ersatz_fuer(&ersatz, &zeichen, &treffer, &mut aus);
        bisher = treffer[1] as usize;
    }
    aus.extend(&zeichen[bisher..]);
    neuer_text(aus.as_bytes())
}

/// Zerlegt den Text an den Treffern: die Stücke dazwischen.
///
/// # Safety
/// Beide müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_muster_teilen(text: *const TextKopf, muster: *const TextKopf) -> *mut ListenKopf {
    let (text, muster) = unsafe { (als_text(text), als_text(muster)) };
    let zeichen: Vec<char> = text.chars().collect();
    let programm = programm_oder_abbruch(&muster);
    let mut stuecke = Vec::new();
    let mut bisher = 0;
    for treffer in alle_treffer(&programm, &zeichen) {
        let (von, bis) = (treffer[0] as usize, treffer[1] as usize);
        // Ein leerer Treffer ganz am Rand trennt nichts.
        if bis == von && (von == 0 || von == zeichen.len()) {
            continue;
        }
        stuecke.push(zeichen[bisher..von].iter().collect::<String>());
        bisher = bis;
    }
    stuecke.push(zeichen[bisher..].iter().collect());
    liste_aus_texten(&stuecke)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Der erste Treffer als Text, dazu die Klammern (`None`: war nicht dran).
    fn find(muster: &str, text: &str) -> Option<(String, Vec<Option<String>>)> {
        let zeichen: Vec<char> = text.chars().collect();
        let programm = uebersetze(muster).unwrap_or_else(|f| panic!("{muster}: {f}"));
        let faecher = programm.suche(&zeichen, 0, false)?;
        let stueck = |n: usize| (faecher[n * 2] >= 0).then(|| zeichen[faecher[n * 2] as usize..faecher[n * 2 + 1] as usize].iter().collect::<String>());
        Some((stueck(0).unwrap(), (1..faecher.len() / 2).map(stueck).collect()))
    }

    fn treffer(muster: &str, text: &str) -> Option<String> {
        find(muster, text).map(|(ganz, _)| ganz)
    }

    fn ganz(muster: &str, text: &str) -> bool {
        let zeichen: Vec<char> = text.chars().collect();
        uebersetze(muster).unwrap().suche(&zeichen, 0, true).is_some()
    }

    fn alle(muster: &str, text: &str) -> Vec<String> {
        let zeichen: Vec<char> = text.chars().collect();
        let programm = uebersetze(muster).unwrap();
        alle_treffer(&programm, &zeichen).iter().map(|f| zeichen[f[0] as usize..f[1] as usize].iter().collect()).collect()
    }

    #[test]
    fn zeichen_klassen_und_anker() {
        assert_eq!(treffer("oida", "heast oida!"), Some("oida".to_string()));
        assert_eq!(treffer("o.d", "heast oida!"), Some("oid".to_string()));
        assert_eq!(treffer("x", "heast"), None);
        assert_eq!(treffer(r"\d+", "Tel 0664 123"), Some("0664".to_string()));
        assert_eq!(treffer(r"\w+", "  grüß_di9 du"), Some("grüß_di9".to_string()));
        assert_eq!(treffer(r"\s+\S", "a  \tb"), Some("  \tb".to_string()));
        assert_eq!(treffer("[aeiou]+", "Schneeeule"), Some("eeeu".to_string()));
        assert_eq!(treffer("[^a-z ]+", "ab CD12 ef"), Some("CD12".to_string()));
        assert_eq!(treffer(r"[\d.,-]+", "x -1.234,5 y"), Some("-1.234,5".to_string()));
        assert_eq!(treffer("[]a]+", "b]a]"), Some("]a]".to_string()));
        assert_eq!(treffer(r"a\.b\\", r"axb a.b\"), Some(r"a.b\".to_string()));
        assert_eq!(treffer("^ab", "abab"), Some("ab".to_string()));
        assert_eq!(treffer("^b", "ab"), None);
        assert_eq!(treffer("b$", "abab"), Some("b".to_string()));
        assert_eq!(find("b$", "abab").map(|_| ()), Some(()));
        assert_eq!(treffer(r"\bda\b", "dada da"), Some("da".to_string()));
        assert_eq!(alle(r"\bda\b", "dada da, da"), vec!["da", "da"]);
        assert_eq!(alle(r"\Bda", "dada da"), vec!["da"]);
        // Der Punkt nimmt kein Zeilenende, außer mit (?s); ^ und $ gelten mit (?m) an jeder Zeile.
        assert_eq!(treffer("a.c", "a\nc"), None);
        assert_eq!(treffer("(?s)a.c", "a\nc"), Some("a\nc".to_string()));
        assert_eq!(alle("^\\w+$", "ans\nzwa"), Vec::<String>::new());
        assert_eq!(alle("(?m)^\\w+$", "ans\nzwa"), vec!["ans", "zwa"]);
        // Groß und Klein.
        assert_eq!(treffer("(?i)ÖSTERREICH", "in österreich"), Some("österreich".to_string()));
        assert_eq!(treffer("(?i)[a-c]+", "xBCAd"), Some("BCA".to_string()));
        assert_eq!(treffer("(?is)a.B", "A\nb"), Some("A\nb".to_string()));
    }

    #[test]
    fn wiederholungen_und_auswahl() {
        assert_eq!(treffer("ab*", "abbbc"), Some("abbb".to_string()));
        assert_eq!(treffer("ab*?", "abbbc"), Some("a".to_string()));
        assert_eq!(treffer("ab+?", "abbbc"), Some("ab".to_string()));
        assert_eq!(treffer("<.+>", "<a><b>"), Some("<a><b>".to_string()));
        assert_eq!(treffer("<.+?>", "<a><b>"), Some("<a>".to_string()));
        assert_eq!(treffer("colou?r", "color colour"), Some("color".to_string()));
        assert_eq!(treffer(r"\d{3}", "12 1234"), Some("123".to_string()));
        assert_eq!(treffer(r"\d{2,3}", "1 12345"), Some("123".to_string()));
        assert_eq!(treffer(r"\d{2,3}?", "1 12345"), Some("12".to_string()));
        assert_eq!(treffer(r"\d{2,}", "1 12345 6"), Some("12345".to_string()));
        assert_eq!(treffer(r"a{0}b", "ab"), Some("b".to_string()));
        // Keine Zahlen in der Klammer: gewöhnliche Zeichen.
        assert_eq!(treffer("a{x}", "a{x}"), Some("a{x}".to_string()));
        // Bei einer Auswahl gewinnt, was zuerst dasteht (nicht das Längste), aber am weitesten links.
        assert_eq!(treffer("a|ab", "ab"), Some("a".to_string()));
        assert_eq!(treffer("ab|a", "ab"), Some("ab".to_string()));
        assert_eq!(treffer("Hund|Katz", "a Katz und a Hund"), Some("Katz".to_string()));
        assert_eq!(treffer("(?:ab)+", "ababa"), Some("abab".to_string()));
        assert_eq!(treffer("x*", "aaa"), Some(String::new()));
        // Der ganze Text muss passen: Da zählt auch der zweite Zweig.
        assert!(ganz("a|ab", "ab") && ganz(r"\d{4}-\d\d-\d\d", "2026-11-28"));
        assert!(!ganz(r"\d{4}-\d\d-\d\d", "2026-11-28 ") && !ganz("a", "") && ganz("a*", ""));
    }

    #[test]
    fn klammern_merken_sich_ihren_teil() {
        let s = |t: &str| Some(t.to_string());
        assert_eq!(find(r"(\d+)-(\d+)", "von 10-25 bis"), Some(("10-25".to_string(), vec![s("10"), s("25")])));
        assert_eq!(find(r"(a)|(b)", "b"), Some(("b".to_string(), vec![None, s("b")])));
        assert_eq!(find(r"(a(b)?)c", "ac"), Some(("ac".to_string(), vec![s("a"), None])));
        // In einer Wiederholung zählt das letzte Mal.
        assert_eq!(find(r"(\w)+", "abc"), Some(("abc".to_string(), vec![s("c")])));
        assert_eq!(find(r"(?:x)(y)", "xy"), Some(("xy".to_string(), vec![s("y")])));
        assert_eq!(find(r"(\w+)@(\w+)\.(at|com)", "an hansi@beispiel.at schreibn"), Some(("hansi@beispiel.at".to_string(), vec![s("hansi"), s("beispiel"), s("at")])));
    }

    #[test]
    fn alle_treffer_ersetzen_und_teilen() {
        assert_eq!(alle(r"\d+", "1, 22 und 333"), vec!["1", "22", "333"]);
        assert_eq!(alle("a*", "baab"), vec!["", "aa", "", ""]);
        assert_eq!(alle("", "ab"), vec!["", "", ""]);
        let ersetz = |muster: &str, text: &str, ersatz: &str| {
            let (zeichen, ersatz): (Vec<char>, Vec<char>) = (text.chars().collect(), ersatz.chars().collect());
            let programm = uebersetze(muster).unwrap();
            let (mut aus, mut bisher) = (String::new(), 0);
            for t in alle_treffer(&programm, &zeichen) {
                aus.extend(&zeichen[bisher..t[0] as usize]);
                ersatz_fuer(&ersatz, &zeichen, &t, &mut aus);
                bisher = t[1] as usize;
            }
            aus.extend(&zeichen[bisher..]);
            aus
        };
        assert_eq!(ersetz(r"(\d+)\.(\d+)\.(\d+)", "am 28.11.2026 und 1.1.2027", "$3-$2-$1"), "am 2026-11-28 und 2027-1-1");
        assert_eq!(ersetz(r"\s+", "a  b \t c", " "), "a b c");
        assert_eq!(ersetz("x", "axb", "[$0$0] $$1 $9"), "a[xx] $1 b");
        assert_eq!(ersetz("", "ab", "-"), "-a-b-");
    }

    #[test]
    fn muster_die_nicht_stimmen() {
        for (muster, warum) in [
            ("(ab", "Do fehlt a )"),
            ("ab)", "ghört zu kana Klammer"),
            ("[ab", "Do fehlt a ]"),
            ("*a", "wos ma wiederhoin kunnt"),
            ("a**", "Zwa Wiederholungen"),
            ("a{5,2}", "de größare Zoi vuan"),
            ("[z-a]", "des größare Zeichn vuan"),
            (r"\1", "Rückverweise"),
            (r"\q", r"\q kenn i ned"),
            ("(?=a)", "Des noch (? kenn i ned"),
            ("^*", "kaun ma ned wiederhoin"),
            ("a\\", "Hintam \\ fehlt wos"),
            ("(a{1000}){1000}", "z'groß"),
        ] {
            let fehler = uebersetze(muster).err().unwrap_or_else(|| panic!("{muster} wurde angenommen"));
            assert!(fehler.contains(warum), "{muster}: {fehler}");
        }
    }

    /// Muster, an denen Maschinen mit Zurückgehen bei so langen Texten praktisch nie fertig werden.
    #[test]
    fn auch_boese_muster_sind_schnell() {
        let text = "a".repeat(5000);
        let anfang = std::time::Instant::now();
        assert_eq!(treffer("(a+)+b", &text), None);
        assert_eq!(treffer("(a|aa)+$", &format!("{text}b")), None);
        assert!(ganz("(a*)*", &text));
        assert_eq!(treffer("(x+x+)+y", &"x".repeat(5000)), None);
        assert!(anfang.elapsed().as_secs() < 20, "hat {:?} gebraucht", anfang.elapsed());
    }
}
