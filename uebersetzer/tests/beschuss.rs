//! Den Compiler mit zufälligen Programmen beschießen.
//!
//! Zwei Arten:
//!
//! 1. **Erzeugte Programme mit bekannter Ausgabe.** Ein kleiner Erzeuger baut zufällige, aber
//!    richtige Programme (ganze Zahlen, Wahrheitswerte, Texte, Listen, Strukturen, Objekte,
//!    Funktionen auch mit Rekursion, Schleifen, Verzweigungen) und rechnet selbst aus, was sie
//!    ausgeben müssen. Jedes wird mit und ohne Optimierung und in Teilen übersetzt; alle müssen
//!    genau das ausgeben, und am Ende darf kein Text, keine Liste und kein Objekt übrig sein.
//! 2. **Verdorbene Programme.** Die Beispiele und Testprogramme, an zufälligen Stellen verdorben
//!    (ein Wort weg, eine Zeile doppelt oder weg, zwei Zeilen vertauscht, ein fremdes Wort oder
//!    Zeichen hinein, eine Zeile abgeschnitten). Dazu muss der Compiler eine Meldung bringen oder
//!    ein Programm bauen; abstürzen, hängen oder clang falschen Code geben darf er nie. Dasselbe
//!    gilt für die Editor-Schnittstelle (die läuft bei jedem Tastendruck) und fürs Zammramen.
//!
//! Normal läuft eine kleine Runde mit festem Samen. Eine große Runde:
//!
//! ```text
//! OIDA_BESCHUSS=300 OIDA_SAMEN=7 cargo test --release --test beschuss -- --ignored --nocapture
//! ```
//!
//! Was dabei schiefgeht, bleibt in `target/tmp/beschuss-*/` liegen (das Programm und was
//! herauskam), damit man es nachstellen kann.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// ------------------------------------------------------------------------ Zufall

/// Ein einfacher Zufall mit Samen (xorshift64*): Derselbe Samen gibt dieselben Programme.
struct Wuerfel(u64);

impl Wuerfel {
    fn neu(samen: u64) -> Wuerfel {
        Wuerfel(samen.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn zahl(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Eine Zahl von 0 bis unter `n`.
    fn bis(&mut self, n: usize) -> usize {
        (self.zahl() % n.max(1) as u64) as usize
    }

    fn zwischen(&mut self, von: i64, bis: i64) -> i64 {
        von + (self.zahl() % ((bis - von + 1) as u64)) as i64
    }

    /// Wahr in so vielen von hundert Fällen.
    fn oft(&mut self, prozent: u64) -> bool {
        self.zahl() % 100 < prozent
    }

    fn eins<'a, T>(&mut self, aus: &'a [T]) -> &'a T {
        &aus[self.bis(aus.len())]
    }
}

// ------------------------------------------------------------- Die Programme

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    Zoi,
    Jona,
    Kettn,
    Liste,
    Paar,
    Zaehla,
    /// VAZEICHNIS VON KETTN UND ZOI
    Vz,
}

/// Ein Stück eines Texts mit eingesetzten Werten (`$"a{x}b"`).
#[derive(Clone, Debug)]
enum Teil {
    Text(String),
    Wert(A),
}

/// Ein Ausdruck, so wie er im Programm steht.
#[derive(Clone, Debug)]
enum A {
    Zahl(i64),
    Wahr(bool),
    Text(String),
    Liste(Vec<A>),
    Var(String),
    /// Zwei Werte mit einem Rechenzeichen (so wie es im Programm steht: "+", "<", "UND" ...).
    Bin(&'static str, Box<A>, Box<A>),
    Ned(Box<A>),
    Laengn(Box<A>),
    Kettn(Box<A>),
    Betrog(Box<A>),
    Schrei(Box<A>),
    /// `STICKL(t, 0, BETROG(e) % (LÄNGN(t) + 1))`: ein Anfang des Texts (t ist eine Variable oder ein fester Text).
    Anfang(Box<A>, Box<A>),
    /// `l[BETROG(e) % LÄNGN(l)]` (l ist eine Variable; eine Liste ist nie leer).
    Stelle(String, Box<A>),
    Ruf(String, Vec<A>),
    Paar(Box<A>, Box<A>),
    Feld(Box<A>, &'static str),
    /// `z.stand`
    Stand(String),
    NeuZaehla,
    /// `$"..."` mit eingesetzten Werten.
    Einsetzen(Vec<Teil>),
    NeuVz,
    /// `(d[k] ODA HOID 0)`
    VzHol(String, Box<A>),
}

/// Eine Anweisung.
#[derive(Clone, Debug)]
enum S {
    Sog(String, A),
    Setz(String, A),
    PlusGleich(String, A),
    HauEine(String, A),
    Schreib(Vec<A>),
    Wenn(A, Vec<S>, Vec<S>),
    Fia(String, i64, i64, Vec<S>),
    /// `z.zua_zöhn(e)`
    ZuaZoehn(String, A),
    Gib(A),
    /// `SOG AU c = 0 OIDA` und `SOLONG c < grenze TUA ... c += 1 OIDA PASST SCHO`
    Solong(String, i64, Vec<S>),
    /// `d[k] = e OIDA`
    VzSetz(String, A, A),
}

/// Eine Funktion: nimmt ganze Zahlen und Listen, gibt eine ganze Zahl zurück.
struct F {
    name: String,
    parameter: Vec<(String, T)>,
    koerper: Vec<S>,
}

struct Programm {
    funktionen: Vec<F>,
    haupt: Vec<S>,
}

// ---------------------------------------------------------- Als Quelltext

fn text_lit(t: &str) -> String {
    format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))
}

fn quelltext_a(a: &A) -> String {
    match a {
        A::Zahl(z) if *z < 0 => format!("({z})"),
        A::Zahl(z) => z.to_string(),
        A::Wahr(w) => (if *w { "WOAHR" } else { "FOISCH" }).to_string(),
        A::Text(t) => text_lit(t),
        A::Liste(l) => format!("[{}]", l.iter().map(quelltext_a).collect::<Vec<_>>().join(", ")),
        A::Var(n) => n.clone(),
        A::Bin(op, l, r) => format!("({} {op} {})", quelltext_a(l), quelltext_a(r)),
        A::Ned(x) => format!("(NED {})", quelltext_a(x)),
        A::Laengn(x) => format!("LÄNGN({})", quelltext_a(x)),
        A::Kettn(x) => format!("KETTN({})", quelltext_a(x)),
        A::Betrog(x) => format!("BETROG({})", quelltext_a(x)),
        A::Schrei(x) => format!("SCHREI({})", quelltext_a(x)),
        A::Anfang(t, e) => {
            let t = quelltext_a(t);
            format!("STICKL({t}, 0, BETROG({}) % (LÄNGN({t}) + 1))", quelltext_a(e))
        }
        A::Stelle(l, e) => format!("{l}[BETROG({}) % LÄNGN({l})]", quelltext_a(e)),
        A::Ruf(f, args) => format!("{f}({})", args.iter().map(quelltext_a).collect::<Vec<_>>().join(", ")),
        A::Paar(l, r) => format!("Paar({}, {})", quelltext_a(l), quelltext_a(r)),
        A::Feld(p, f) => format!("{}.{f}", quelltext_a(p)),
        A::Stand(z) => format!("{z}.stand"),
        A::NeuZaehla => "Zaehla()".to_string(),
        A::Einsetzen(teile) => {
            let mut aus = String::from("$\"");
            for t in teile {
                match t {
                    Teil::Text(t) => aus.push_str(t),
                    Teil::Wert(a) => aus.push_str(&format!("{{{}}}", quelltext_a(a))),
                }
            }
            aus.push('"');
            aus
        }
        A::NeuVz => "VAZEICHNIS VON KETTN UND ZOI()".to_string(),
        A::VzHol(d, k) => format!("({d}[{}] ODA HOID 0)", quelltext_a(k)),
    }
}

fn quelltext_s(s: &S, tiefe: usize, aus: &mut String) {
    let ein = "    ".repeat(tiefe);
    match s {
        S::Sog(n, a) => aus.push_str(&format!("{ein}SOG AU {n} = {} OIDA\n", quelltext_a(a))),
        S::Setz(n, a) => aus.push_str(&format!("{ein}{n} = {} OIDA\n", quelltext_a(a))),
        S::PlusGleich(n, a) => aus.push_str(&format!("{ein}{n} += {} OIDA\n", quelltext_a(a))),
        S::HauEine(n, a) => aus.push_str(&format!("{ein}HAU EINE({n}, {}) OIDA\n", quelltext_a(a))),
        S::Schreib(l) => aus.push_str(&format!("{ein}SCHREIB({}) OIDA\n", l.iter().map(quelltext_a).collect::<Vec<_>>().join(", "))),
        S::Wenn(b, ja, na) => {
            aus.push_str(&format!("{ein}WENN {} DAUN\n", quelltext_a(b)));
            for s in ja {
                quelltext_s(s, tiefe + 1, aus);
            }
            if !na.is_empty() {
                aus.push_str(&format!("{ein}SUNST\n"));
                for s in na {
                    quelltext_s(s, tiefe + 1, aus);
                }
            }
            aus.push_str(&format!("{ein}PASST SCHO\n"));
        }
        S::Fia(n, von, bis, koerper) => {
            aus.push_str(&format!("{ein}FIA {n} VON {von} BIS {bis} TUA\n"));
            for s in koerper {
                quelltext_s(s, tiefe + 1, aus);
            }
            aus.push_str(&format!("{ein}PASST SCHO\n"));
        }
        S::ZuaZoehn(z, a) => aus.push_str(&format!("{ein}{z}.zua_zöhn({}) OIDA\n", quelltext_a(a))),
        S::Gib(a) => aus.push_str(&format!("{ein}GIB ZRUCK {} OIDA\n", quelltext_a(a))),
        S::Solong(c, grenze, koerper) => {
            aus.push_str(&format!("{ein}SOG AU {c} = 0 OIDA\n{ein}SOLONG {c} < {grenze} TUA\n"));
            for s in koerper {
                quelltext_s(s, tiefe + 1, aus);
            }
            aus.push_str(&format!("{ein}    {c} += 1 OIDA\n{ein}PASST SCHO\n"));
        }
        S::VzSetz(d, k, w) => aus.push_str(&format!("{ein}{d}[{}] = {} OIDA\n", quelltext_a(k), quelltext_a(w))),
    }
}

fn quelltext(p: &Programm, samen: u64) -> String {
    let mut aus = format!(
        "# Erzeugt von tests/beschuss.rs (Samen {samen}).\n\
         STRUKTUR Paar\n    links ZOI\n    rechts ZOI\nPASST SCHO\n\n\
         KLASSE Zaehla\n    stand ZOI = 0\n    FUNKTIAUN zua_zöhn(n ZOI)\n        MEI.stand += n OIDA\n    PASST SCHO\nPASST SCHO\n\n"
    );
    for f in &p.funktionen {
        let parameter: Vec<String> =
            f.parameter.iter().map(|(n, t)| format!("{n} {}", if *t == T::Liste { "LISTN VON ZOI" } else { "ZOI" })).collect();
        aus.push_str(&format!("FUNKTIAUN {}({}) GIBT ZRUCK ZOI\n", f.name, parameter.join(", ")));
        for s in &f.koerper {
            quelltext_s(s, 1, &mut aus);
        }
        aus.push_str("PASST SCHO\n\n");
    }
    for s in &p.haupt {
        quelltext_s(s, 0, &mut aus);
    }
    aus
}

// ------------------------------------------------------- Was herauskommen muss

#[derive(Clone, Debug, PartialEq)]
enum W {
    Zoi(i64),
    Jona(bool),
    Kettn(String),
    /// Eine Liste ist ein Verweis: die Stelle im Haufen.
    Liste(usize),
    Paar(i64, i64),
    /// Ein Objekt ist ein Verweis: die Stelle im Haufen.
    Zaehla(usize),
    /// Ein Verzeichnis ist ein Verweis: die Stelle im Haufen.
    Vz(usize),
}

/// Rechnet ein Programm so, wie OIDA es tun muss. `Err`: Das Programm taugt nicht (eine Zahl
/// würde zu groß, es liefe zu lang); dann wird ein anderes erzeugt.
struct Rechner<'a> {
    funktionen: &'a [F],
    listen: Vec<Vec<i64>>,
    zaehla: Vec<i64>,
    vz: Vec<Vec<(String, i64)>>,
    ausgabe: String,
    schritte: usize,
    tiefe: usize,
}

enum Weiter {
    Ja,
    Zruck(W),
}

const GRENZE: i64 = 1 << 40;

impl Rechner<'_> {
    fn zahl(&self, z: i64) -> Result<W, ()> {
        if z.abs() > GRENZE { Err(()) } else { Ok(W::Zoi(z)) }
    }

    fn zoi(&mut self, a: &A, env: &mut HashMap<String, W>) -> Result<i64, ()> {
        match self.wert(a, env)? {
            W::Zoi(z) => Ok(z),
            _ => panic!("kein ZOI: {a:?}"),
        }
    }

    fn kettn(&mut self, a: &A, env: &mut HashMap<String, W>) -> Result<String, ()> {
        match self.wert(a, env)? {
            W::Kettn(t) => Ok(t),
            _ => panic!("kein Text: {a:?}"),
        }
    }

    fn jona(&mut self, a: &A, env: &mut HashMap<String, W>) -> Result<bool, ()> {
        match self.wert(a, env)? {
            W::Jona(j) => Ok(j),
            _ => panic!("kein JONA: {a:?}"),
        }
    }

    fn wert(&mut self, a: &A, env: &mut HashMap<String, W>) -> Result<W, ()> {
        self.schritte += 1;
        if self.schritte > 50_000 {
            return Err(());
        }
        Ok(match a {
            A::Zahl(z) => W::Zoi(*z),
            A::Wahr(w) => W::Jona(*w),
            A::Text(t) => W::Kettn(t.clone()),
            A::Liste(elemente) => {
                let mut l = Vec::new();
                for e in elemente {
                    l.push(self.zoi(e, env)?);
                }
                self.listen.push(l);
                W::Liste(self.listen.len() - 1)
            }
            A::Var(n) => env.get(n).cloned().unwrap_or_else(|| panic!("{n} gibt's ned")),
            A::Bin(op, l, r) => {
                let (l, r) = (self.wert(l, env)?, self.wert(r, env)?);
                match (l, r) {
                    (W::Zoi(a), W::Zoi(b)) => match *op {
                        "+" => self.zahl(a + b)?,
                        "-" => self.zahl(a - b)?,
                        "*" => self.zahl(a.checked_mul(b).ok_or(())?)?,
                        "/" => self.zahl(a / b)?,
                        "%" => self.zahl(a % b)?,
                        "<" => W::Jona(a < b),
                        "<=" => W::Jona(a <= b),
                        ">" => W::Jona(a > b),
                        ">=" => W::Jona(a >= b),
                        "==" => W::Jona(a == b),
                        "!=" => W::Jona(a != b),
                        _ => panic!("{op} bei Zahlen"),
                    },
                    (W::Kettn(a), W::Kettn(b)) => match *op {
                        "+" => {
                            if a.chars().count() + b.chars().count() > 300 {
                                return Err(());
                            }
                            W::Kettn(a + &b)
                        }
                        "==" => W::Jona(a == b),
                        "!=" => W::Jona(a != b),
                        _ => panic!("{op} bei Texten"),
                    },
                    (W::Jona(a), W::Jona(b)) => match *op {
                        "UND" => W::Jona(a && b),
                        "ODA" => W::Jona(a || b),
                        _ => panic!("{op} bei JONA"),
                    },
                    _ => panic!("passt ned: {a:?}"),
                }
            }
            A::Ned(x) => W::Jona(!self.jona(x, env)?),
            A::Laengn(x) => match self.wert(x, env)? {
                W::Kettn(t) => W::Zoi(t.chars().count() as i64),
                W::Liste(l) => W::Zoi(self.listen[l].len() as i64),
                W::Vz(d) => W::Zoi(self.vz[d].len() as i64),
                _ => panic!("LÄNGN"),
            },
            A::Kettn(x) => W::Kettn(self.zoi(x, env)?.to_string()),
            A::Betrog(x) => W::Zoi(self.zoi(x, env)?.abs()),
            A::Schrei(x) => W::Kettn(self.kettn(x, env)?.to_uppercase()),
            A::Anfang(t, e) => {
                let t = self.kettn(t, env)?;
                let e = self.zoi(e, env)?.abs();
                let n = e % (t.chars().count() as i64 + 1);
                W::Kettn(t.chars().take(n as usize).collect())
            }
            A::Stelle(l, e) => {
                let W::Liste(l) = env[l] else { panic!("keine Liste") };
                let e = self.zoi(e, env)?.abs();
                let liste = &self.listen[l];
                W::Zoi(liste[(e % liste.len() as i64) as usize])
            }
            A::Ruf(f, args) => {
                let mut werte = Vec::new();
                for a in args {
                    werte.push(self.wert(a, env)?);
                }
                let funktion = self.funktionen.iter().find(|x| x.name == *f).unwrap_or_else(|| panic!("{f}"));
                let mut innen: HashMap<String, W> = funktion.parameter.iter().map(|(n, _)| n.clone()).zip(werte).collect();
                self.tiefe += 1;
                if self.tiefe > 60 {
                    return Err(());
                }
                let ergebnis = self.tu(&funktion.koerper, &mut innen)?;
                self.tiefe -= 1;
                match ergebnis {
                    Weiter::Zruck(w) => w,
                    Weiter::Ja => panic!("{f} gibt nix zurück"),
                }
            }
            A::Paar(l, r) => W::Paar(self.zoi(l, env)?, self.zoi(r, env)?),
            A::Feld(p, f) => match self.wert(p, env)? {
                W::Paar(l, r) => W::Zoi(if *f == "links" { l } else { r }),
                _ => panic!("kein Paar"),
            },
            A::Stand(z) => {
                let W::Zaehla(z) = env[z] else { panic!("kein Zaehla") };
                W::Zoi(self.zaehla[z])
            }
            A::NeuZaehla => {
                self.zaehla.push(0);
                W::Zaehla(self.zaehla.len() - 1)
            }
            A::Einsetzen(teile) => {
                let mut aus = String::new();
                for t in teile {
                    match t {
                        Teil::Text(t) => aus.push_str(t),
                        Teil::Wert(a) => {
                            let w = self.wert(a, env)?;
                            aus.push_str(&self.ausgabe_von(&w));
                        }
                    }
                }
                W::Kettn(aus)
            }
            A::NeuVz => {
                self.vz.push(Vec::new());
                W::Vz(self.vz.len() - 1)
            }
            A::VzHol(d, k) => {
                let W::Vz(d) = env[d] else { panic!("kein Verzeichnis") };
                let k = self.kettn(k, env)?;
                W::Zoi(self.vz[d].iter().find(|(kk, _)| *kk == k).map_or(0, |(_, v)| *v))
            }
        })
    }

    fn ausgabe_von(&self, w: &W) -> String {
        match w {
            W::Zoi(z) => z.to_string(),
            W::Jona(j) => (if *j { "WOAHR" } else { "FOISCH" }).to_string(),
            W::Kettn(t) => t.clone(),
            W::Liste(l) => format!("[{}]", self.listen[*l].iter().map(i64::to_string).collect::<Vec<_>>().join(", ")),
            W::Paar(l, r) => format!("Paar({l}, {r})"),
            W::Zaehla(z) => format!("Zaehla({})", self.zaehla[*z]),
            W::Vz(_) => panic!("ein Verzeichnis wird nicht ausgegeben"),
        }
    }

    fn tu(&mut self, koerper: &[S], env: &mut HashMap<String, W>) -> Result<Weiter, ()> {
        for s in koerper {
            self.schritte += 1;
            if self.schritte > 50_000 {
                return Err(());
            }
            match s {
                S::Sog(n, a) | S::Setz(n, a) => {
                    let w = self.wert(a, env)?;
                    env.insert(n.clone(), w);
                }
                S::PlusGleich(n, a) => {
                    let alt = match env[n] {
                        W::Zoi(z) => z,
                        _ => panic!("+= bei {n}"),
                    };
                    let dazu = self.zoi(a, env)?;
                    let neu = self.zahl(alt + dazu)?;
                    env.insert(n.clone(), neu);
                }
                S::HauEine(n, a) => {
                    let w = self.zoi(a, env)?;
                    let W::Liste(l) = env[n] else { panic!("HAU EINE bei {n}") };
                    if self.listen[l].len() >= 200 {
                        return Err(());
                    }
                    self.listen[l].push(w);
                }
                S::Schreib(liste) => {
                    let mut teile = Vec::new();
                    for a in liste {
                        let w = self.wert(a, env)?;
                        teile.push(self.ausgabe_von(&w));
                    }
                    self.ausgabe.push_str(&teile.join(" "));
                    self.ausgabe.push('\n');
                    if self.ausgabe.len() > 20_000 {
                        return Err(());
                    }
                }
                S::Wenn(b, ja, na) => {
                    let weiter = if self.jona(b, env)? { self.tu(ja, env)? } else { self.tu(na, env)? };
                    if let Weiter::Zruck(_) = weiter {
                        return Ok(weiter);
                    }
                }
                S::Fia(n, von, bis, inhalt) => {
                    for i in *von..=*bis {
                        env.insert(n.clone(), W::Zoi(i));
                        if let Weiter::Zruck(w) = self.tu(inhalt, env)? {
                            return Ok(Weiter::Zruck(w));
                        }
                    }
                }
                S::ZuaZoehn(z, a) => {
                    let dazu = self.zoi(a, env)?;
                    let W::Zaehla(z) = env[z] else { panic!("kein Zaehla") };
                    let neu = self.zaehla[z] + dazu;
                    if neu.abs() > GRENZE {
                        return Err(());
                    }
                    self.zaehla[z] = neu;
                }
                S::Gib(a) => return Ok(Weiter::Zruck(self.wert(a, env)?)),
                S::Solong(c, grenze, inhalt) => {
                    env.insert(c.clone(), W::Zoi(0));
                    loop {
                        let W::Zoi(stand) = env[c] else { panic!("Zähler") };
                        if stand >= *grenze {
                            break;
                        }
                        if let Weiter::Zruck(w) = self.tu(inhalt, env)? {
                            return Ok(Weiter::Zruck(w));
                        }
                        env.insert(c.clone(), W::Zoi(stand + 1));
                    }
                }
                S::VzSetz(d, k, w) => {
                    let k = self.kettn(k, env)?;
                    let w = self.zoi(w, env)?;
                    let W::Vz(d) = env[d] else { panic!("kein Verzeichnis") };
                    match self.vz[d].iter_mut().find(|(kk, _)| *kk == k) {
                        Some(eintrag) => eintrag.1 = w,
                        None => self.vz[d].push((k, w)),
                    }
                }
            }
        }
        Ok(Weiter::Ja)
    }
}

/// Was ein Programm ausgeben muss, oder `None`, wenn es nicht taugt.
fn erwartet(p: &Programm) -> Option<String> {
    let mut r = Rechner { funktionen: &p.funktionen, listen: Vec::new(), zaehla: Vec::new(), vz: Vec::new(), ausgabe: String::new(), schritte: 0, tiefe: 0 };
    let mut env = HashMap::new();
    r.tu(&p.haupt, &mut env).ok()?;
    Some(r.ausgabe)
}

// ------------------------------------------------------------- Der Erzeuger

const WOERTER: [&str; 9] = ["Servas", "oida", "Grüne", "Mädl", "Wean", "x", "", "a b", "Ölfass"];

/// Was an einer Stelle zu sehen ist: Variablen mit Typ, und welche man ändern darf.
#[derive(Clone, Default)]
struct Sicht {
    variablen: Vec<(String, T)>,
    fest: Vec<String>,
}

impl Sicht {
    fn von(&self, t: T) -> Vec<String> {
        self.variablen.iter().filter(|(_, vt)| *vt == t).map(|(n, _)| n.clone()).collect()
    }
}

struct Erzeuger {
    w: Wuerfel,
    naechste: usize,
    /// Die Funktionen, die es schon gibt: Name und Typen der Parameter.
    funktionen: Vec<(String, Vec<T>)>,
    /// Die Funktion, die gerade entsteht (sie darf sich nur selbst aufrufen, wenn sie rekursiv gebaut wird).
    in_funktion: bool,
}

impl Erzeuger {
    fn name(&mut self, vorne: &str) -> String {
        self.naechste += 1;
        format!("{vorne}{}", self.naechste)
    }

    fn zoi(&mut self, s: &Sicht, tiefe: usize) -> A {
        let vars = s.von(T::Zoi);
        if tiefe == 0 || self.w.oft(25) {
            return if !vars.is_empty() && self.w.oft(55) { A::Var(self.w.eins(&vars).clone()) } else { A::Zahl(self.w.zwischen(-20, 20)) };
        }
        let t = tiefe - 1;
        match self.w.bis(12) {
            0..=3 => {
                let op = *self.w.eins(&["+", "-", "*", "+", "-"]);
                A::Bin(op, Box::new(self.zoi(s, t)), Box::new(self.zoi(s, t)))
            }
            4 => {
                let op = *self.w.eins(&["/", "%"]);
                let mut teiler = self.w.zwischen(1, 9);
                if self.w.oft(30) {
                    teiler = -teiler;
                }
                A::Bin(op, Box::new(self.zoi(s, t)), Box::new(A::Zahl(teiler)))
            }
            5 => {
                let texte = s.von(T::Kettn);
                let listen = s.von(T::Liste);
                if !listen.is_empty() && self.w.oft(50) {
                    A::Laengn(Box::new(A::Var(self.w.eins(&listen).clone())))
                } else if !texte.is_empty() && self.w.oft(60) {
                    A::Laengn(Box::new(A::Var(self.w.eins(&texte).clone())))
                } else {
                    A::Laengn(Box::new(self.kettn(s, t)))
                }
            }
            6 => A::Betrog(Box::new(self.zoi(s, t))),
            7 => {
                let listen = s.von(T::Liste);
                if listen.is_empty() {
                    self.zoi(s, t)
                } else {
                    let l = self.w.eins(&listen).clone();
                    A::Stelle(l, Box::new(self.zoi(s, t)))
                }
            }
            8 => {
                let feld = *self.w.eins(&["links", "rechts"]);
                A::Feld(Box::new(self.paar(s, t)), feld)
            }
            9 => {
                let zaehla = s.von(T::Zaehla);
                if zaehla.is_empty() { self.zoi(s, t) } else { A::Stand(self.w.eins(&zaehla).clone()) }
            }
            10 => {
                let vz = s.von(T::Vz);
                if vz.is_empty() {
                    return self.zoi(s, t);
                }
                let d = self.w.eins(&vz).clone();
                if self.w.oft(30) { A::Laengn(Box::new(A::Var(d))) } else { A::VzHol(d, Box::new(self.kettn(s, t))) }
            }
            _ => {
                if self.funktionen.is_empty() || self.in_funktion {
                    return self.zoi(s, t);
                }
                let (f, typen) = self.w.eins(&self.funktionen.clone()).clone();
                let args = typen
                    .iter()
                    .map(|typ| if *typ == T::Liste { self.liste(s, t) } else { A::Bin("%", Box::new(self.zoi(s, t)), Box::new(A::Zahl(50))) })
                    .collect();
                A::Ruf(f, args)
            }
        }
    }

    fn jona(&mut self, s: &Sicht, tiefe: usize) -> A {
        let vars = s.von(T::Jona);
        if tiefe == 0 || self.w.oft(20) {
            return if !vars.is_empty() && self.w.oft(50) { A::Var(self.w.eins(&vars).clone()) } else { A::Wahr(self.w.oft(50)) };
        }
        let t = tiefe - 1;
        match self.w.bis(6) {
            0..=2 => {
                let op = *self.w.eins(&["<", "<=", ">", ">=", "==", "!="]);
                A::Bin(op, Box::new(self.zoi(s, t)), Box::new(self.zoi(s, t)))
            }
            3 => {
                let op = *self.w.eins(&["==", "!="]);
                A::Bin(op, Box::new(self.kettn(s, t)), Box::new(self.kettn(s, t)))
            }
            4 => {
                let op = *self.w.eins(&["UND", "ODA"]);
                A::Bin(op, Box::new(self.jona(s, t)), Box::new(self.jona(s, t)))
            }
            _ => A::Ned(Box::new(self.jona(s, t))),
        }
    }

    fn kettn(&mut self, s: &Sicht, tiefe: usize) -> A {
        let vars = s.von(T::Kettn);
        if tiefe == 0 || self.w.oft(25) {
            return if !vars.is_empty() && self.w.oft(50) {
                A::Var(self.w.eins(&vars).clone())
            } else {
                A::Text(self.w.eins(&WOERTER).to_string())
            };
        }
        let t = tiefe - 1;
        if self.w.oft(15) {
            return self.einsetzen(s);
        }
        match self.w.bis(5) {
            0 | 1 => A::Bin("+", Box::new(self.kettn(s, t)), Box::new(self.kettn(s, t))),
            2 => A::Kettn(Box::new(self.zoi(s, t))),
            3 => {
                let basis = if !vars.is_empty() && self.w.oft(60) { A::Var(self.w.eins(&vars).clone()) } else { A::Text(self.w.eins(&WOERTER).to_string()) };
                A::Anfang(Box::new(basis), Box::new(self.zoi(s, t)))
            }
            _ => A::Schrei(Box::new(self.kettn(s, t))),
        }
    }

    /// `$"..."`: Text mit eingesetzten Variablen und kleinen Rechnungen (darin kein Text in Anführungszeichen).
    fn einsetzen(&mut self, s: &Sicht) -> A {
        let mut teile = Vec::new();
        for _ in 0..self.w.zwischen(1, 4) {
            if self.w.oft(45) {
                teile.push(Teil::Text(self.w.eins(&["Servas ", "x", " = ", "Grüß", ": ", "ä", "(", ")", " - "]).to_string()));
            } else {
                let moeglich: Vec<String> = s.variablen.iter().filter(|(_, t)| *t != T::Vz).map(|(n, _)| n.clone()).collect();
                let wert = if !moeglich.is_empty() && self.w.oft(70) {
                    A::Var(self.w.eins(&moeglich).clone())
                } else {
                    A::Bin(*self.w.eins(&["+", "-", "*"]), Box::new(A::Zahl(self.w.zwischen(0, 30))), Box::new(A::Zahl(self.w.zwischen(0, 30))))
                };
                teile.push(Teil::Wert(wert));
            }
        }
        A::Einsetzen(teile)
    }

    fn liste(&mut self, s: &Sicht, tiefe: usize) -> A {
        let vars = s.von(T::Liste);
        if !vars.is_empty() && self.w.oft(40) {
            return A::Var(self.w.eins(&vars).clone());
        }
        let n = self.w.zwischen(1, 4) as usize;
        A::Liste((0..n).map(|_| self.zoi(s, tiefe.saturating_sub(1))).collect())
    }

    fn paar(&mut self, s: &Sicht, tiefe: usize) -> A {
        let vars = s.von(T::Paar);
        if !vars.is_empty() && self.w.oft(50) {
            return A::Var(self.w.eins(&vars).clone());
        }
        A::Paar(Box::new(self.zoi(s, tiefe.saturating_sub(1))), Box::new(self.zoi(s, tiefe.saturating_sub(1))))
    }

    fn ausdruck(&mut self, s: &Sicht, t: T, tiefe: usize) -> A {
        match t {
            T::Zoi => self.zoi(s, tiefe),
            T::Jona => self.jona(s, tiefe),
            T::Kettn => self.kettn(s, tiefe),
            T::Liste => self.liste(s, tiefe),
            T::Paar => self.paar(s, tiefe),
            T::Zaehla => {
                let vars = s.von(T::Zaehla);
                if !vars.is_empty() && self.w.oft(50) { A::Var(self.w.eins(&vars).clone()) } else { A::NeuZaehla }
            }
            T::Vz => {
                let vars = s.von(T::Vz);
                if !vars.is_empty() && self.w.oft(40) { A::Var(self.w.eins(&vars).clone()) } else { A::NeuVz }
            }
        }
    }

    /// Ein Block von Anweisungen. Was darin angelegt wird, gilt nur darin.
    fn block(&mut self, s: &Sicht, laenge: usize, tiefe: usize) -> Vec<S> {
        let mut sicht = s.clone();
        let mut aus = Vec::new();
        for _ in 0..laenge {
            let anweisung = self.anweisung(&mut sicht, tiefe);
            aus.push(anweisung);
        }
        aus
    }

    fn anweisung(&mut self, s: &mut Sicht, tiefe: usize) -> S {
        let aenderbar: Vec<(String, T)> = s.variablen.iter().filter(|(n, _)| !s.fest.contains(n)).cloned().collect();
        match self.w.bis(16) {
            0..=3 => {
                let t = *self.w.eins(&[T::Zoi, T::Zoi, T::Jona, T::Kettn, T::Kettn, T::Liste, T::Paar, T::Zaehla, T::Vz]);
                let a = self.ausdruck(s, t, 3);
                let n = self.name("v");
                s.variablen.push((n.clone(), t));
                S::Sog(n, a)
            }
            4 | 5 if !aenderbar.is_empty() => {
                let (n, t) = self.w.eins(&aenderbar).clone();
                let a = self.ausdruck(s, t, 3);
                S::Setz(n, a)
            }
            6 => {
                let zoi: Vec<String> = aenderbar.iter().filter(|(_, t)| *t == T::Zoi).map(|(n, _)| n.clone()).collect();
                if zoi.is_empty() {
                    return S::Schreib(vec![self.zoi(s, 2)]);
                }
                let n = self.w.eins(&zoi).clone();
                S::PlusGleich(n, self.zoi(s, 2))
            }
            7 => {
                let listen = s.von(T::Liste);
                if listen.is_empty() {
                    return S::Schreib(vec![self.kettn(s, 2)]);
                }
                let l = self.w.eins(&listen).clone();
                S::HauEine(l, self.zoi(s, 2))
            }
            8 => {
                let zaehla = s.von(T::Zaehla);
                if zaehla.is_empty() {
                    return S::Schreib(vec![self.jona(s, 2)]);
                }
                let z = self.w.eins(&zaehla).clone();
                S::ZuaZoehn(z, self.zoi(s, 2))
            }
            9 if tiefe < 2 => {
                let b = self.jona(s, 2);
                let (l1, l2) = (self.w.zwischen(1, 3) as usize, self.w.zwischen(0, 2) as usize);
                let ja = self.block(s, l1, tiefe + 1);
                let na = self.block(s, l2, tiefe + 1);
                S::Wenn(b, ja, na)
            }
            10 if tiefe < 2 => {
                let n = self.name("i");
                let von = self.w.zwischen(-1, 2);
                let bis = von + self.w.zwischen(-1, 4);
                let mut innen = s.clone();
                innen.variablen.push((n.clone(), T::Zoi));
                innen.fest.push(n.clone());
                let l = self.w.zwischen(1, 3) as usize;
                let koerper = self.block(&innen, l, tiefe + 1);
                S::Fia(n, von, bis, koerper)
            }
            11 if tiefe < 2 => {
                let c = self.name("c");
                let grenze = self.w.zwischen(0, 4);
                let mut innen = s.clone();
                innen.variablen.push((c.clone(), T::Zoi));
                innen.fest.push(c.clone());
                let l = self.w.zwischen(1, 3) as usize;
                let koerper = self.block(&innen, l, tiefe + 1);
                S::Solong(c, grenze, koerper)
            }
            12 => {
                let vz = s.von(T::Vz);
                if vz.is_empty() {
                    return S::Schreib(vec![self.zoi(s, 2)]);
                }
                let d = self.w.eins(&vz).clone();
                S::VzSetz(d, self.kettn(s, 1), self.zoi(s, 2))
            }
            _ => {
                let n = self.w.zwischen(1, 3) as usize;
                let alle = [T::Zoi, T::Jona, T::Kettn, T::Liste, T::Paar, T::Zaehla, T::Kettn];
                let werte = (0..n)
                    .map(|_| {
                        let t = *self.w.eins(&alle);
                        let vars = s.von(t);
                        if !vars.is_empty() && self.w.oft(50) { A::Var(self.w.eins(&vars).clone()) } else { self.ausdruck(s, if t == T::Zaehla { T::Zoi } else { t }, 2) }
                    })
                    .collect();
                S::Schreib(werte)
            }
        }
    }

    fn funktion(&mut self, rekursiv: bool) -> F {
        let name = self.name("f");
        let n = if rekursiv { 1 } else { self.w.zwischen(1, 3) as usize };
        let parameter: Vec<(String, T)> = (0..n)
            .map(|i| {
                let t = if !rekursiv && i > 0 && self.w.oft(35) { T::Liste } else { T::Zoi };
                (self.name("p"), t)
            })
            .collect();
        let mut sicht = Sicht::default();
        for (p, t) in &parameter {
            sicht.variablen.push((p.clone(), *t));
            sicht.fest.push(p.clone());
        }
        self.in_funktion = true;
        let mut koerper = Vec::new();
        if rekursiv {
            // WENN p <= 0 DAUN GIB ZRUCK c PASST SCHO; GIB ZRUCK f(p - 1) + e
            let p = parameter[0].0.clone();
            koerper.push(S::Wenn(A::Bin("<=", Box::new(A::Var(p.clone())), Box::new(A::Zahl(0))), vec![S::Gib(A::Zahl(self.w.zwischen(-5, 5)))], Vec::new()));
            let schritt = A::Bin("-", Box::new(A::Var(p.clone())), Box::new(A::Zahl(1)));
            let dazu = self.zoi(&sicht, 2);
            koerper.push(S::Gib(A::Bin("+", Box::new(A::Ruf(name.clone(), vec![schritt])), Box::new(dazu))));
        } else {
            for _ in 0..self.w.bis(3) {
                let anweisung = self.anweisung(&mut sicht, 1);
                // In einer Funktion wird nichts ausgegeben (sie wird auch in Ausdrücken gerufen, deren Reihenfolge offen ist).
                if !matches!(anweisung, S::Schreib(_) | S::Wenn(..) | S::Fia(..) | S::Solong(..)) {
                    koerper.push(anweisung);
                }
            }
            let ende = self.zoi(&sicht, 3);
            koerper.push(S::Gib(ende));
        }
        self.in_funktion = false;
        F { name, parameter, koerper }
    }

    fn programm(&mut self) -> Programm {
        let mut funktionen = Vec::new();
        for i in 0..self.w.bis(3) {
            let rekursiv = i == 0 && self.w.oft(50);
            let f = self.funktion(rekursiv);
            self.funktionen.push((f.name.clone(), f.parameter.iter().map(|(_, t)| *t).collect()));
            funktionen.push(f);
        }
        let sicht = Sicht::default();
        let laenge = self.w.zwischen(4, 14) as usize;
        let mut haupt = self.block(&sicht, laenge, 0);
        // Am Schluss alles ausgeben, was noch da ist (so zeigt sich jeder Wert, auch ein falscher).
        let namen: Vec<A> = haupt
            .iter()
            .filter_map(|s| match s {
                S::Sog(n, a) if !matches!(a, A::NeuVz) && !ist_vz(a, &haupt) => Some(A::Var(n.clone())),
                _ => None,
            })
            .collect();
        for stueck in namen.chunks(4) {
            haupt.push(S::Schreib(stueck.to_vec()));
        }
        Programm { funktionen, haupt }
    }
}

/// Ist das ein Verzeichnis (ein neues oder eine Variable, die eines ist)?
fn ist_vz(a: &A, haupt: &[S]) -> bool {
    match a {
        A::NeuVz => true,
        A::Var(n) => haupt.iter().any(|s| matches!(s, S::Sog(m, b) if m == n && ist_vz(b, haupt))),
        _ => false,
    }
}

/// Ein Programm zum Samen, das taugt (und was es ausgeben muss).
fn erzeuge(samen: u64) -> (String, String) {
    for versuch in 0..200u64 {
        let mut e = Erzeuger { w: Wuerfel::neu(samen.wrapping_mul(1000).wrapping_add(versuch)), naechste: 0, funktionen: Vec::new(), in_funktion: false };
        let p = e.programm();
        if let Some(ausgabe) = erwartet(&p) {
            return (quelltext(&p, samen), ausgabe);
        }
    }
    panic!("zum Samen {samen} taugt kein Programm");
}

// ------------------------------------------------------------- Übersetzen und Laufen

fn wurzel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn arbeitsordner(name: &str) -> PathBuf {
    let ordner = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&ordner);
    fs::create_dir_all(&ordner).unwrap();
    ordner
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

/// Führt einen Befehl aus; hängt er länger als `zeit`, wird er beendet. Gibt Code, Ausgabe und Fehlerausgabe zurück.
fn laufen(mut befehl: Command, eingabe: Option<&str>, zeit: Duration) -> (Option<i32>, String, String) {
    use std::io::{Read, Write};
    befehl.stdin(if eingabe.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut kind = befehl.spawn().unwrap();
    if let Some(eingabe) = eingabe {
        let mut ein = kind.stdin.take().unwrap();
        let text = eingabe.to_string();
        std::thread::spawn(move || {
            let _ = ein.write_all(text.as_bytes());
        });
    }
    let mut aus = kind.stdout.take().unwrap();
    let mut fehler = kind.stderr.take().unwrap();
    let leser = std::thread::spawn(move || {
        let mut t = Vec::new();
        let _ = aus.read_to_end(&mut t);
        t
    });
    let leser_fehler = std::thread::spawn(move || {
        let mut t = Vec::new();
        let _ = fehler.read_to_end(&mut t);
        t
    });
    let start = Instant::now();
    let code = loop {
        if let Some(status) = kind.try_wait().unwrap() {
            break status.code();
        }
        if start.elapsed() > zeit {
            let _ = kind.kill();
            let _ = kind.wait();
            break Some(-999);
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    (code, text(&leser.join().unwrap()), text(&leser_fehler.join().unwrap()))
}

fn oida() -> Command {
    let mut oida = Command::new(env!("CARGO_BIN_EXE_oida"));
    oida.env("OIDA_ZWISCHENSPEICHER", "aus");
    oida
}

/// Was beim Übersetzen nie vorkommen darf, egal wie kaputt das Programm ist.
fn absturz(code: Option<i32>, fehler: &str) -> Option<String> {
    if code == Some(-999) {
        return Some("hängt (über 60 Sekunden)".to_string());
    }
    for zeichen in ["panicked", "Fehler im OIDA-Compiler", "clang hot si aufgregt", "RUST_BACKTRACE", "stack overflow"] {
        if fehler.contains(zeichen) {
            return Some(format!("'{zeichen}' in der Meldung"));
        }
    }
    match code {
        Some(0..=2) => None,
        anders => Some(format!("Code {anders:?}")),
    }
}

/// Erzeugt Programme ab dem Samen, übersetzt jedes auf drei Arten und vergleicht. Gibt die Fehler zurück.
fn erzeugte_programme(anzahl: u64, samen: u64, ordner: &Path) -> Vec<String> {
    let mut fehler = Vec::new();
    for n in samen..samen + anzahl {
        let (quelle, erwartet) = erzeuge(n);
        let datei = ordner.join(format!("p{n}.oida"));
        fs::write(&datei, &quelle).unwrap();
        for (art, schalter, teile) in [("optimiert", "", "1"), ("ohne-optimierung", "--ohne-optimierung", "1"), ("in-teilen", "", "3")] {
            let exe = ordner.join(format!("p{n}-{art}{}", std::env::consts::EXE_SUFFIX));
            let mut befehl = oida();
            befehl.arg(&datei).arg("-o").arg(&exe).env("OIDA_TEILE", teile);
            if !schalter.is_empty() {
                befehl.arg(schalter);
            }
            let (code, _, meldung) = laufen(befehl, None, Duration::from_secs(60));
            if code != Some(0) {
                fehler.push(format!("Samen {n} ({art}): lässt sich nicht übersetzen (Code {code:?}):\n{meldung}"));
                continue;
            }
            let mut lauf = Command::new(&exe);
            lauf.env("OIDA_TEXTE_PRUEFEN", "1");
            let (code, ausgabe, meldung) = laufen(lauf, None, Duration::from_secs(30));
            let rest = meldung.trim_end() == "OIDA: 0 Texte, Listen und Objekte übrig";
            if code != Some(0) || ausgabe != erwartet || !rest {
                fs::write(ordner.join(format!("p{n}-{art}.bekommen")), &ausgabe).unwrap();
                fs::write(ordner.join(format!("p{n}.erwartet")), &erwartet).unwrap();
                fehler.push(format!("Samen {n} ({art}): Code {code:?}, Ausgabe {}, {meldung}", if ausgabe == erwartet { "passt" } else { "falsch" }));
            } else {
                let _ = fs::remove_file(&exe);
            }
        }
    }
    fehler
}

/// Alle .oida-Dateien in einem Ordner und darunter.
fn alle_oida(ordner: &Path, aus: &mut Vec<PathBuf>) {
    let Ok(inhalt) = fs::read_dir(ordner) else { return };
    let mut eintraege: Vec<PathBuf> = inhalt.flatten().map(|e| e.path()).collect();
    eintraege.sort();
    for pfad in eintraege {
        if pfad.is_dir() {
            alle_oida(&pfad, aus);
        } else if pfad.extension().is_some_and(|e| e == "oida") {
            aus.push(pfad);
        }
    }
}

/// Verdirbt einen Quelltext an einer zufälligen Stelle.
fn verderben(text: &str, w: &mut Wuerfel) -> String {
    let mut zeilen: Vec<String> = text.lines().map(String::from).collect();
    if zeilen.is_empty() {
        return "OIDA".to_string();
    }
    let fremd = [
        "OIDA", "PASST SCHO", "WENN", "DAUN", "SUNST", "FUNKTIAUN", "KLASSE", "STRUKTUR", "(", ")", "[", "]", "{", "}", ",", ".", "=", "+",
        "\"", "#", "GIB ZRUCK", "SOG AU", "FIA", "VON", "BIS", "TUA", "NIX", "PROBIER", "WONNS SCHIEFGEHT", "JE NOCHDEM", "BEI", "MEI", "1e999",
        "99999999999999999999", "0.", "@", "$\"{", "\\", "LISTN VON", "VAZEICHNIS VON", "ODA HOID", "NEBNBEI", "WOAT AUF", "x.y.z", "ÄÖÜ",
    ];
    let z = w.bis(zeilen.len());
    match w.bis(7) {
        // Ein Wort (oder Zeichen) weg.
        0 => {
            let teile: Vec<&str> = zeilen[z].split(' ').collect();
            if teile.len() > 1 {
                let weg = w.bis(teile.len());
                zeilen[z] = teile.iter().enumerate().filter(|(i, _)| *i != weg).map(|(_, t)| *t).collect::<Vec<_>>().join(" ");
            }
        }
        // Eine Zeile doppelt.
        1 => {
            let kopie = zeilen[z].clone();
            zeilen.insert(z, kopie);
        }
        // Eine Zeile weg.
        2 => {
            zeilen.remove(z);
        }
        // Zwei Zeilen vertauscht.
        3 => {
            let andere = w.bis(zeilen.len());
            zeilen.swap(z, andere);
        }
        // Ein fremdes Wort hinein.
        4 => {
            let teile: Vec<&str> = zeilen[z].split(' ').collect();
            let wo = w.bis(teile.len() + 1);
            let mut neu: Vec<&str> = teile.clone();
            neu.insert(wo.min(neu.len()), w.eins(&fremd));
            zeilen[z] = neu.join(" ");
        }
        // Die Zeile abgeschnitten (mitten im Wort, mitten im Text).
        5 => {
            let zeichen: Vec<char> = zeilen[z].chars().collect();
            if !zeichen.is_empty() {
                let bis = w.bis(zeichen.len());
                zeilen[z] = zeichen[..bis].iter().collect();
            }
        }
        // Ein Zeichen durch ein anderes ersetzt.
        _ => {
            let mut zeichen: Vec<char> = zeilen[z].chars().collect();
            if !zeichen.is_empty() {
                let wo = w.bis(zeichen.len());
                zeichen[wo] = *w.eins(&['(', ')', '"', ',', '.', '[', ']', '{', '}', 'x', '1', ' ', '=', '#', '$', '@', 'Ö']);
                zeilen[z] = zeichen.iter().collect();
            }
        }
    }
    zeilen.join("\n") + "\n"
}

/// Verdirbt die Beispiele und Testprogramme und schaut, ob der Compiler das aushält.
fn verdorbene_programme(anzahl: u64, samen: u64, ordner: &Path, auch_uebersetzen: bool) -> Vec<String> {
    let mut quellen = Vec::new();
    for teil in ["beispiele", "uebersetzer/tests/programme", "uebersetzer/tests/fehler", "uebersetzer/tests/laufzeitfehler", "bibliothek"] {
        alle_oida(&wurzel().join(teil), &mut quellen);
    }
    assert!(quellen.len() > 50, "{} Quellen", quellen.len());
    let mut w = Wuerfel::neu(samen ^ 0xDEAD_BEEF);
    let mut fehler = Vec::new();
    for n in 0..anzahl {
        let quelle = w.eins(&quellen).clone();
        let text = fs::read_to_string(&quelle).unwrap();
        // Ein- bis dreimal verdorben.
        let mut kaputt = text;
        for _ in 0..w.zwischen(1, 3) {
            kaputt = verderben(&kaputt, &mut w);
        }
        // Im Ordner der Quelle, damit BRAUCH "datei" dasselbe findet wie dort.
        let datei = quelle.with_file_name(format!("beschuss-{}-{n}.oida", std::process::id()));
        fs::write(&datei, &kaputt).unwrap();
        let mut probleme = Vec::new();
        // Die Editor-Schnittstelle (wie beim Tippen).
        let mut befehl = oida();
        befehl.arg("--editor").arg(&datei);
        let (code, ausgabe, meldung) = laufen(befehl, Some(&kaputt), Duration::from_secs(60));
        if let Some(was) = absturz(code, &meldung) {
            probleme.push(format!("--editor: {was}\n{meldung}"));
        } else if !ausgabe.starts_with('{') {
            probleme.push(format!("--editor gibt kein JSON: {}", ausgabe.chars().take(200).collect::<String>()));
        }
        // Zammramen.
        let mut befehl = oida();
        befehl.arg("--formatier");
        let (code, _, meldung) = laufen(befehl, Some(&kaputt), Duration::from_secs(60));
        if let Some(was) = absturz(code, &meldung) {
            probleme.push(format!("--formatier: {was}\n{meldung}"));
        }
        // Übersetzen (das ganze, bis zum Programm).
        if auch_uebersetzen {
            let exe = ordner.join(format!("v{n}{}", std::env::consts::EXE_SUFFIX));
            let mut befehl = oida();
            befehl.arg(&datei).arg("-o").arg(&exe).env("OIDA_TEILE", "2");
            let (code, _, meldung) = laufen(befehl, None, Duration::from_secs(60));
            if let Some(was) = absturz(code, &meldung) {
                probleme.push(format!("übersetzen: {was}\n{meldung}"));
            }
            let _ = fs::remove_file(&exe);
        }
        let _ = fs::remove_file(&datei);
        if !probleme.is_empty() {
            let bericht = ordner.join(format!("verdorben-{n}.oida"));
            fs::write(&bericht, &kaputt).unwrap();
            fehler.push(format!("{} (verdorben, liegt in {}):\n{}", quelle.display(), bericht.display(), probleme.join("\n")));
        }
    }
    fehler
}

fn bericht(fehler: &[String]) {
    assert!(fehler.is_empty(), "{} Mal schiefgegangen:\n\n{}", fehler.len(), fehler.join("\n\n"));
}

#[test]
fn erzeuger_rechnet_richtig() {
    // Der Erzeuger selbst: derselbe Samen gibt dasselbe Programm, und es taugt.
    let (a, aus_a) = erzeuge(1);
    let (b, aus_b) = erzeuge(1);
    assert_eq!((a.as_str(), aus_a.as_str()), (b.as_str(), aus_b.as_str()));
    assert_ne!(erzeuge(2).0, a);
    for samen in 0..200 {
        let (quelle, _) = erzeuge(samen);
        assert!(quelle.contains("SCHREIB("), "{quelle}");
    }
}

#[test]
fn beschuss_kleine_runde() {
    let ordner = arbeitsordner("beschuss-klein");
    let mut fehler = erzeugte_programme(12, 1000, &ordner);
    fehler.extend(verdorbene_programme(150, 1000, &ordner, false));
    fehler.extend(verdorbene_programme(25, 2000, &ordner, true));
    bericht(&fehler);
}

#[test]
#[ignore = "lang: OIDA_BESCHUSS=<anzahl> OIDA_SAMEN=<zahl> cargo test --release --test beschuss -- --ignored --nocapture"]
fn beschuss_grosse_runde() {
    let anzahl: u64 = std::env::var("OIDA_BESCHUSS").ok().and_then(|z| z.parse().ok()).unwrap_or(200);
    let samen: u64 = std::env::var("OIDA_SAMEN").ok().and_then(|z| z.parse().ok()).unwrap_or(7);
    let ordner = arbeitsordner("beschuss-gross");
    let start = Instant::now();
    let mut fehler = erzeugte_programme(anzahl, samen * 100_000, &ordner);
    fehler.extend(verdorbene_programme(anzahl * 10, samen, &ordner, true));
    println!("{anzahl} erzeugte und {} verdorbene Programme in {:.0} s", anzahl * 10, start.elapsed().as_secs_f64());
    bericht(&fehler);
}
