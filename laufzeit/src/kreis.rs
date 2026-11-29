//! Kreise im Speicher: Objekte und Listen, die nur noch aufeinander zeigen.
//!
//! OIDA zählt mit, wie oft etwas gebraucht wird, und gibt es frei, sobald der Zähler auf 0
//! fällt. Zeigen zwei Objekte aufeinander (das Kind auf den Vater, der Vater über seine Liste
//! auf das Kind), fällt keiner der beiden Zähler je auf 0, auch wenn sonst niemand mehr hinzeigt.
//! Hier wird so etwas gefunden und freigegeben, mit "Probelöschen" (Bacon und Rajan, 2001):
//!
//!  1. Wessen Zähler sinkt, aber nicht auf 0, der könnte zu so einem Kreis gehören: Er kommt
//!     in die Tabelle der Kandidaten ([`oida_kreis_merken`]). Wird er doch noch ganz
//!     freigegeben, fliegt er wieder hinaus ([`oida_kreis_vergessen`]).
//!  2. Von Zeit zu Zeit ([`vielleicht_sammeln`]) und am Ende ([`sammeln`]): Von jedem Kandidaten
//!     aus wird alles besucht, was er erreicht, und zur Probe jede Verbindung abgezogen, die von
//!     dort kommt. Bleibt bei einem etwas übrig, braucht ihn noch jemand von außen: Er und alles,
//!     was er erreicht, lebt weiter. Was sonst bei 0 steht, wird nur noch von seinesgleichen
//!     gebraucht und ist Abfall.
//!  3. Der Abfall wird freigegeben: Was er sonst noch festgehalten hat (Texte, Objekte, die
//!     weiterleben), wird ordentlich losgelassen; untereinander lässt er nichts mehr los.
//!
//! Gerechnet wird in Tabellen NEBEN den Objekten: An ihren Köpfen und Zählern ändert sich dabei
//! nichts, und Programme ohne solche Typen merken von alldem nichts. Welche Typen überhaupt im
//! Kreis zeigen können, weiß der Compiler; nur für die ruft der erzeugte Code hier herein. Wie
//! man durch ein Objekt oder eine Liste geht, weiß auch nur er: Er erzeugt je Typ eine Funktion
//! "besuch", die für alles, was mitgezählt darin steckt, einmal [`Wer`] aufruft.
//!
//! Nicht durchsucht werden Verzeichnisse und Funktionen mit mitgenommenen Werten: Was nur über
//! so etwas im Kreis zeigt, bleibt liegen wie bisher. (Für die Rechnung ist so eine Verbindung
//! eine "von außen"; das ist sicher, nur nicht vollständig.)
//!
//! Jeder Thread hat seine eigenen Objekte und darum seine eigene Tabelle.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

/// Lässt los, was an der Adresse liegt (die Funktion `oida.lass...` für seinen Typ).
type Lass = unsafe extern "C" fn(*mut u8);
/// Wird je Kind einmal aufgerufen: unsere Daten, das Kind, wie man es loslässt, und wie man
/// hineinschaut: null (gar nicht), [`OBJEKT`] (steht bei seiner Klasse) oder die Funktion selbst.
type Wer = unsafe extern "C" fn(*mut c_void, *mut u8, Lass, *const u8);
/// "besuch": geht durch einen Knoten und ruft für jedes Kind `wer` auf. Mit `weg` gibt sie den
/// Knoten danach frei (ohne noch etwas loszulassen).
type Besuch = unsafe extern "C" fn(*mut u8, Wer, *mut c_void, bool);

/// Statt einer Besuch-Funktion: Das Kind ist ein Objekt, wie man hineinschaut, steht bei seiner Klasse.
const OBJEKT: usize = 1;

/// Ab so vielen Kandidaten wird gesammelt (`OIDA_KREIS_SCHWELLE` stellt es für Tests anders ein).
const SCHWELLE: usize = 10_000;

struct Kreise {
    /// Knoten -> seine Besuch-Funktion.
    kandidaten: HashMap<usize, usize>,
    schwelle: usize,
    /// Läuft gerade eine Runde? (Dann beginnt keine zweite.)
    sammelt: bool,
}

thread_local! {
    static KREISE: RefCell<Kreise> = RefCell::new(Kreise {
        kandidaten: HashMap::new(),
        schwelle: std::env::var("OIDA_KREIS_SCHWELLE").ok().and_then(|w| w.trim().parse().ok()).unwrap_or(SCHWELLE),
        sammelt: false,
    });
}

/// Die Besuch-Funktion eines Objekts: Sie steht in den Angaben zu seiner Klasse an dritter Stelle
/// (null, wenn von dieser Klasse aus nichts im Kreis zeigen kann).
unsafe fn besuch_vom_objekt(objekt: *mut u8) -> usize {
    unsafe {
        let klasse = (objekt.add(8) as *const *const usize).read();
        klasse.add(2).read()
    }
}

/// Der Zähler von `knoten` ist gesunken, aber nicht auf 0: Er könnte zu einem Kreis gehören.
///
/// # Safety
/// `knoten` muss ein lebendes Objekt oder eine lebende Liste sein, `besuch` die Funktion dazu.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_kreis_merken(knoten: *mut u8, besuch: *const u8) {
    KREISE.with(|k| {
        k.borrow_mut().kandidaten.insert(knoten as usize, besuch as usize);
    });
}

/// Dasselbe für ein Objekt, von dem erst beim Laufen feststeht, von welcher Klasse es ist.
///
/// # Safety
/// `objekt` muss ein lebendes Objekt sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_kreis_merken_objekt(objekt: *mut u8) {
    let besuch = unsafe { besuch_vom_objekt(objekt) };
    if besuch != 0 {
        KREISE.with(|k| {
            k.borrow_mut().kandidaten.insert(objekt as usize, besuch);
        });
    }
}

/// `knoten` wird gleich freigegeben: Er ist kein Kandidat mehr.
#[unsafe(no_mangle)]
pub extern "C" fn oida_kreis_vergessen(knoten: *mut u8) {
    KREISE.with(|k| {
        k.borrow_mut().kandidaten.remove(&(knoten as usize));
    });
}

/// Sammelt, wenn sich genug Kandidaten angehäuft haben. Aufgerufen, wenn ein Objekt angelegt wird.
pub fn vielleicht_sammeln() {
    let faellig = KREISE.with(|k| {
        let k = k.borrow();
        !k.sammelt && k.kandidaten.len() >= k.schwelle
    });
    if faellig {
        sammeln();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Farbe {
    /// Besucht, die Verbindungen von innen sind abgezogen.
    Grau,
    /// Wird von außen gebraucht (oder von etwas, das von außen gebraucht wird).
    Schwarz,
    /// Abfall.
    Weiss,
}

struct Runde {
    farbe: HashMap<usize, Farbe>,
    /// Der Zähler zur Probe: der echte, weniger die Verbindungen von besuchten Knoten.
    zahl: HashMap<usize, i64>,
    besuch: HashMap<usize, usize>,
}

/// Was `besuch` an Kindern meldet, in die man hineinschauen kann.
unsafe extern "C" fn kind_merken(daten: *mut c_void, kind: *mut u8, _lass: Lass, wie: *const u8) {
    if kind.is_null() || wie.is_null() {
        return;
    }
    let besuch = if wie as usize == OBJEKT { unsafe { besuch_vom_objekt(kind) } } else { wie as usize };
    if besuch != 0 {
        unsafe { (*(daten as *mut Vec<(usize, usize)>)).push((kind as usize, besuch)) };
    }
}

impl Runde {
    fn kinder(&mut self, knoten: usize) -> Vec<(usize, usize)> {
        let mut kinder: Vec<(usize, usize)> = Vec::new();
        let besuch: Besuch = unsafe { std::mem::transmute::<usize, Besuch>(self.besuch[&knoten]) };
        unsafe { besuch(knoten as *mut u8, kind_merken, (&mut kinder as *mut Vec<(usize, usize)>).cast(), false) };
        for (kind, wie) in &kinder {
            self.besuch.entry(*kind).or_insert(*wie);
        }
        kinder
    }

    /// Der Zähler zur Probe; beim ersten Mal der echte (er steht ganz vorne im Knoten).
    fn zahl(&mut self, knoten: usize) -> &mut i64 {
        self.zahl.entry(knoten).or_insert_with(|| unsafe { (knoten as *const i64).read() })
    }

    /// Schritt 1: alles besuchen, was von `wurzel` aus zu erreichen ist, und jede Verbindung abziehen.
    fn grau_machen(&mut self, wurzel: usize) {
        let mut offen = vec![wurzel];
        self.zahl(wurzel);
        while let Some(knoten) = offen.pop() {
            if self.farbe.get(&knoten) == Some(&Farbe::Grau) {
                continue;
            }
            self.farbe.insert(knoten, Farbe::Grau);
            for (kind, _) in self.kinder(knoten) {
                *self.zahl(kind) -= 1;
                offen.push(kind);
            }
        }
    }

    /// Schritt 2: Wem zur Probe noch etwas bleibt, der lebt (samt allem, was er erreicht).
    fn pruefen(&mut self, wurzel: usize) {
        let mut offen = vec![wurzel];
        while let Some(knoten) = offen.pop() {
            if self.farbe.get(&knoten) != Some(&Farbe::Grau) {
                continue;
            }
            if *self.zahl(knoten) > 0 {
                self.schwarz_machen(knoten);
            } else {
                self.farbe.insert(knoten, Farbe::Weiss);
                for (kind, _) in self.kinder(knoten) {
                    offen.push(kind);
                }
            }
        }
    }

    /// `wurzel` wird gebraucht, und damit alles, was er erreicht (auch was schon als Abfall galt).
    /// Die abgezogenen Verbindungen muss hier niemand zurückgeben: Gerechnet wurde in der Tabelle,
    /// nicht an den Zählern selbst, und über einen schwarzen Knoten entscheidet nur noch seine Farbe.
    fn schwarz_machen(&mut self, wurzel: usize) {
        self.farbe.insert(wurzel, Farbe::Schwarz);
        let mut offen = vec![wurzel];
        while let Some(knoten) = offen.pop() {
            for (kind, _) in self.kinder(knoten) {
                if self.farbe.get(&kind) != Some(&Farbe::Schwarz) {
                    self.farbe.insert(kind, Farbe::Schwarz);
                    offen.push(kind);
                }
            }
        }
    }
}

/// Schritt 3, je Kind eines Knotens, der Abfall ist: loslassen, außer es ist selbst Abfall.
unsafe extern "C" fn kind_loslassen(daten: *mut c_void, kind: *mut u8, lass: Lass, wie: *const u8) {
    if kind.is_null() {
        return;
    }
    let abfall = unsafe { &*(daten as *const HashSet<usize>) };
    if !wie.is_null() && abfall.contains(&(kind as usize)) {
        return;
    }
    unsafe { lass(kind) };
}

/// Sucht von allen Kandidaten aus nach Kreisen und gibt frei, was nur noch sich selbst braucht.
/// Gibt zurück, wie viele Objekte und Listen das waren.
pub fn sammeln() -> usize {
    let wurzeln = KREISE.with(|k| {
        let mut k = k.borrow_mut();
        if k.sammelt {
            return HashMap::new();
        }
        k.sammelt = true;
        std::mem::take(&mut k.kandidaten)
    });
    if wurzeln.is_empty() {
        KREISE.with(|k| k.borrow_mut().sammelt = false);
        return 0;
    }
    let mut runde = Runde { farbe: HashMap::new(), zahl: HashMap::new(), besuch: wurzeln.clone() };
    for wurzel in wurzeln.keys() {
        runde.grau_machen(*wurzel);
    }
    for wurzel in wurzeln.keys() {
        runde.pruefen(*wurzel);
    }
    let abfall: HashSet<usize> =
        runde.farbe.iter().filter(|(_, farbe)| **farbe == Farbe::Weiss).map(|(knoten, _)| *knoten).collect();
    // Während hier freigegeben wird, kann der erzeugte Code wieder hereinrufen (was weiterlebt und
    // dabei einen Zähler verliert, wird Kandidat für die nächste Runde): Die Tabelle ist darum
    // schon wieder die leere, und geborgt ist hier nichts.
    for knoten in &abfall {
        let besuch: Besuch = unsafe { std::mem::transmute::<usize, Besuch>(runde.besuch[knoten]) };
        unsafe { besuch(*knoten as *mut u8, kind_loslassen, (&abfall as *const HashSet<usize>).cast_mut().cast(), true) };
    }
    KREISE.with(|k| {
        let mut k = k.borrow_mut();
        k.sammelt = false;
        // Bleiben viele Kandidaten übrig (lauter lebende Kreise), wird seltener gesammelt.
        let grund = std::env::var("OIDA_KREIS_SCHWELLE").ok().and_then(|w| w.trim().parse().ok()).unwrap_or(SCHWELLE);
        k.schwelle = grund.max(k.kandidaten.len() * 2);
    });
    abfall.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Ein Knoten wie im erzeugten Code: vorne der Zähler, dann die "Klasse", dann bis zu zwei Kinder.
    #[repr(C)]
    struct Knoten {
        zaehler: i64,
        klasse: *const usize,
        kinder: [*mut Knoten; 2],
    }

    static ANGABEN: [usize; 3] = [0, 0, 0];
    static FREI: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn lass(knoten: *mut u8) {
        let k = knoten as *mut Knoten;
        unsafe {
            (*k).zaehler -= 1;
            if (*k).zaehler == 0 {
                oida_kreis_vergessen(knoten);
                for kind in (*k).kinder {
                    if !kind.is_null() {
                        lass(kind.cast());
                    }
                }
                FREI.fetch_add(1, Ordering::SeqCst);
            } else {
                oida_kreis_merken(knoten, besuch as *const u8);
            }
        }
    }

    unsafe extern "C" fn besuch(knoten: *mut u8, wer: Wer, daten: *mut c_void, weg: bool) {
        let k = knoten as *mut Knoten;
        unsafe {
            for kind in (*k).kinder {
                wer(daten, kind.cast(), lass, besuch as *const u8);
            }
            if weg {
                (*k).zaehler = 0;
                FREI.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    fn neu() -> *mut Knoten {
        Box::into_raw(Box::new(Knoten { zaehler: 1, klasse: ANGABEN.as_ptr(), kinder: [std::ptr::null_mut(); 2] }))
    }

    unsafe fn zeig(von: *mut Knoten, platz: usize, auf: *mut Knoten) {
        unsafe {
            (*auf).zaehler += 1;
            (*von).kinder[platz] = auf;
        }
    }

    #[test]
    fn kreise_werden_gefunden_und_lebendes_bleibt() {
        let _allein = crate::test_allein();
        unsafe {
            FREI.store(0, Ordering::SeqCst);
            // a <-> b, dazu hängt an b noch c (kein Kreis, aber nur vom Abfall gehalten).
            let (a, b, c) = (neu(), neu(), neu());
            zeig(a, 0, b);
            zeig(b, 0, a);
            zeig(b, 1, c);
            lass(c.cast());
            // Ein zweiter Kreis d <-> e, den f von außen hält: Der muss bleiben.
            let (d, e, f) = (neu(), neu(), neu());
            zeig(d, 0, e);
            zeig(e, 0, d);
            zeig(f, 0, d);
            lass(d.cast());
            lass(e.cast());
            // Noch hält das "Programm" a und b: nichts ist Abfall.
            assert_eq!(sammeln(), 0);
            lass(a.cast());
            lass(b.cast());
            assert_eq!(FREI.load(Ordering::SeqCst), 0);
            // a und b sind Abfall, und c mit ihnen: Es wird nur noch vom Abfall gehalten.
            assert_eq!(sammeln(), 3);
            assert_eq!(FREI.load(Ordering::SeqCst), 3);
            assert_eq!(((*d).zaehler, (*e).zaehler, (*f).zaehler), (2, 1, 1));
            // Lässt das Programm auch f los, fällt d auf 1: d und e sind jetzt ein Kreis für sich.
            lass(f.cast());
            assert_eq!(FREI.load(Ordering::SeqCst), 4);
            assert_eq!(sammeln(), 2);
            assert_eq!(FREI.load(Ordering::SeqCst), 6);
            assert_eq!(sammeln(), 0);
            // g zeigt auf sich selbst und auf h, das auch das Programm noch hält: g ist Abfall,
            // h lebt weiter und verliert nur die Verbindung von g.
            let (g, h) = (neu(), neu());
            zeig(g, 0, g);
            zeig(g, 1, h);
            lass(g.cast());
            assert_eq!(sammeln(), 1);
            assert_eq!(((*h).zaehler, FREI.load(Ordering::SeqCst)), (1, 7));
            lass(h.cast());
            assert_eq!(FREI.load(Ordering::SeqCst), 8);
            assert_eq!(sammeln(), 0);
        }
    }

    #[test]
    fn ein_langer_ring_braucht_keinen_tiefen_stapel() {
        let _allein = crate::test_allein();
        unsafe {
            FREI.store(0, Ordering::SeqCst);
            let erster = neu();
            let mut letzter = erster;
            for _ in 0..200_000 {
                let naechster = neu();
                zeig(letzter, 0, naechster);
                lass(naechster.cast());
                letzter = naechster;
            }
            zeig(letzter, 0, erster);
            assert_eq!(sammeln(), 0);
            lass(erster.cast());
            assert_eq!(sammeln(), 200_001);
            assert_eq!(FREI.load(Ordering::SeqCst), 200_001);
        }
    }
}
