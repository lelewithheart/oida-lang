//! Was der Debugger über ein Programm wissen muss (für `oida --debug`).
//!
//! Der Debugger (lldb, in VS Code über `lldb-dap`) versteht ein Programm nur, wenn dabeisteht,
//! welche Stelle im Maschinencode zu welcher Zeile gehört, wie die Funktionen heißen, wo ihre
//! Variablen liegen und wie ein Wert jedes Typs im Speicher aussieht. Das steht im LLVM-IR als
//! "Metadaten": nummerierte Knoten am Ende der Datei (`!100 = !DISubprogram(...)`), auf die die
//! Befehle zeigen (`, !dbg !123`). clang macht daraus DWARF.
//!
//! Hier entstehen diese Knoten. Die Code-Erzeugung ([`crate::irgen`]) fragt nach Funktionen,
//! Blöcken, Orten und Variablen und bekommt die Nummer des Knotens zurück.
//!
//! # Typen
//!
//! Wie groß ein Wert ist und wo in einer Struktur ein Feld liegt, rechnet sonst LLVM aus. Für
//! den Debugger müssen die Zahlen dastehen; darum rechnet [`Debug::mass`] sie hier nach, mit
//! denselben Regeln (jedes Feld an der nächsten Stelle, die zu seiner Ausrichtung passt).
//!
//! Die eigenen Typen von OIDA heißen im Debugger so wie im Programm (`LISTN VON ZOI`). Was
//! dahintersteckt, trägt feste Namen, die mit `oida_` beginnen: Daran erkennt die Datei
//! `vscode/oida_lldb.py`, wie sie einen Text, eine Liste oder ein Verzeichnis herzeigen soll.
//! Wer hier am Aufbau etwas ändert, muss es dort auch ändern. Ob beide zusammenpassen, prüft der
//! Test `debugger_haelt_an_und_zeigt_die_variablen` mit dem echten Debugger.

use std::fmt::Write as _;

use crate::ast::{Typ, Typen};
use crate::fehler::Position;
use crate::woerterbuch::{Schluessel, Woerterbuch};

/// Die Nummern der Knoten beginnen hier (davor stehen die festen aus `irgen`).
const ERSTER: usize = 100;

/// Wo eine Datei des Programms liegt: ihr Name und ihr Ordner. Zu den Teilen der Bibliothek
/// gibt es keine Datei: Dort hält der Debugger nicht an.
pub type Ablage = Option<(String, String)>;

pub struct Debug<'t> {
    typen: &'t Typen,
    wb: &'t Woerterbuch,
    /// Die Knoten; ihre Stelle plus [`ERSTER`] ist ihre Nummer.
    knoten: Vec<String>,
    /// Der Knoten zu jeder Datei des Programms (wenn es sie als Datei gibt).
    dateien: Vec<Option<usize>>,
    einheit: usize,
    /// Der Typ "Funktion", für alle derselbe: Welche Werte sie nimmt, zeigen ihre Variablen.
    funktions_typ: usize,
    typ_knoten: Vec<(Typ, usize)>,
    orte: std::collections::HashMap<(u32, u32, usize), usize>,
    grund: std::collections::HashMap<&'static str, usize>,
    /// Der Aufbau jeder Klasse, die schon beschrieben ist (der Knoten "oida_klasse <name>").
    klassen: std::collections::HashMap<u32, usize>,
    /// Typen, die im Programm bleiben müssen, auch wenn keine Variable sie hat.
    behalten: Vec<usize>,
}

impl<'t> Debug<'t> {
    pub fn neu(typen: &'t Typen, wb: &'t Woerterbuch, ablagen: &[Ablage]) -> Debug<'t> {
        let mut d = Debug {
            typen,
            wb,
            knoten: Vec::new(),
            dateien: Vec::new(),
            einheit: 0,
            funktions_typ: 0,
            typ_knoten: Vec::new(),
            orte: std::collections::HashMap::new(),
            grund: std::collections::HashMap::new(),
            klassen: std::collections::HashMap::new(),
            behalten: Vec::new(),
        };
        for ablage in ablagen {
            let knoten = ablage.as_ref().map(|(name, ordner)| {
                d.neu_knoten(format!("!DIFile(filename: {}, directory: {})", text(name), text(ordner)))
            });
            d.dateien.push(knoten);
        }
        // Die Einheit braucht eine Datei; gibt es keine (Programm ohne Datei), eine gedachte.
        let erste = d.dateien.first().copied().flatten().unwrap_or_else(|| {
            d.neu_knoten("!DIFile(filename: \"<eingabe>\", directory: \".\")".to_string())
        });
        d.einheit = d.neu_knoten(format!(
            "distinct !DICompileUnit(language: DW_LANG_C99, file: !{erste}, producer: \"oida {}\", \
             isOptimized: false, runtimeVersion: 0, emissionKind: FullDebug)",
            env!("CARGO_PKG_VERSION")
        ));
        d.funktions_typ = d.neu_knoten("!DISubroutineType(types: !{null})".to_string());
        d
    }

    fn neu_knoten(&mut self, inhalt: String) -> usize {
        self.knoten.push(inhalt);
        ERSTER + self.knoten.len() - 1
    }

    /// Hält einen Platz frei: für Knoten, die sich selbst (über ihre Teile) wieder brauchen.
    fn platz(&mut self) -> usize {
        self.neu_knoten(String::new())
    }

    fn setze(&mut self, nummer: usize, inhalt: String) {
        self.knoten[nummer - ERSTER] = inhalt;
    }

    /// Eine Funktion des Programms. `None`, wenn sie in keiner Datei steht (Bibliothek):
    /// Dann bekommt sie nichts für den Debugger, und er geht über sie hinweg.
    pub fn funktion(&mut self, name: &str, pos: Position) -> Option<usize> {
        let datei = self.dateien.get(pos.datei as usize).copied().flatten()?;
        let einheit = self.einheit;
        let typ = self.funktions_typ;
        Some(self.neu_knoten(format!(
            "distinct !DISubprogram(name: {}, scope: !{datei}, file: !{datei}, line: {zeile}, type: !{typ}, \
             scopeLine: {zeile}, spFlags: DISPFlagDefinition, unit: !{einheit})",
            text(name),
            zeile = pos.zeile.max(1)
        )))
    }

    /// Ein Block in einer Funktion (WENN, eine Schleife): Was darin angesagt wird, gilt nur dort.
    pub fn block(&mut self, eltern: usize, pos: Position) -> usize {
        let datei = self.dateien.get(pos.datei as usize).copied().flatten().unwrap_or(self.einheit);
        self.neu_knoten(format!(
            "distinct !DILexicalBlock(scope: !{eltern}, file: !{datei}, line: {}, column: {})",
            pos.zeile.max(1),
            pos.spalte.max(1)
        ))
    }

    /// Eine Stelle im Programm, zu der Befehle gehören.
    pub fn ort(&mut self, pos: Position, bereich: usize) -> usize {
        let schluessel = (pos.zeile, pos.spalte, bereich);
        if let Some(n) = self.orte.get(&schluessel) {
            return *n;
        }
        let n = self.neu_knoten(format!("!DILocation(line: {}, column: {}, scope: !{bereich})", pos.zeile.max(1), pos.spalte.max(1)));
        self.orte.insert(schluessel, n);
        n
    }

    /// Eine Variable. `wievielte` sagt bei einem Parameter, der wievielte er ist (ab 1).
    pub fn variable(&mut self, name: &str, typ: Typ, bereich: usize, pos: Position, wievielte: Option<usize>) -> usize {
        let datei = self.dateien.get(pos.datei as usize).copied().flatten().unwrap_or(self.einheit);
        let typ = self.typ(typ);
        let arg = wievielte.map(|n| format!(", arg: {n}")).unwrap_or_default();
        self.neu_knoten(format!(
            "!DILocalVariable(name: {}{arg}, scope: !{bereich}, file: !{datei}, line: {}, type: !{typ})",
            text(name),
            pos.zeile.max(1)
        ))
    }

    // ------------------------------------------------------------- Typen

    /// Größe und Ausrichtung eines Werts im Speicher, in Bytes: so, wie LLVM es für den Typ
    /// aus [`crate::irgen`] auch ausrechnet.
    pub fn mass(&self, typ: Typ) -> (u64, u64) {
        match typ {
            Typ::Jona => (1, 1),
            Typ::Zoi | Typ::Kommazoi => (8, 8),
            Typ::Vielleicht { zeiger: false, .. } => {
                let innen = self.typen.innen(typ).unwrap_or(Typ::Zoi);
                let (groesse, ausrichtung, _) = self.verbund(&[Typ::Jona, innen]);
                (groesse, ausrichtung)
            }
            Typ::Ergebnis(_) => match self.typen.wert_von(typ) {
                Some(Typ::Nix) | None => (8, 8),
                Some(wert) => {
                    let (groesse, ausrichtung, _) = self.verbund(&[Typ::Fehla, wert]);
                    (groesse, ausrichtung)
                }
            },
            Typ::Struktur(_) => match self.typen.struktur(typ) {
                // Eine Aufzählung ist die Nummer ihres Werts.
                Some(info) if !info.werte.is_empty() && !info.hat_daten() => (8, 8),
                Some(info) => {
                    let felder: Vec<Typ> = info.felder.iter().map(|(_, t)| *t).collect();
                    let (groesse, ausrichtung, _) = self.verbund(&felder);
                    (groesse, ausrichtung)
                }
                None => (0, 1),
            },
            // Alles andere ist ein Zeiger.
            _ => (8, 8),
        }
    }

    /// Mehrere Werte hintereinander, wie in einer Struktur: Größe, Ausrichtung und wo jeder liegt.
    pub fn verbund(&self, felder: &[Typ]) -> (u64, u64, Vec<u64>) {
        let mut stelle = 0u64;
        let mut groesste = 1u64;
        let mut stellen = Vec::new();
        for feld in felder {
            let (groesse, ausrichtung) = self.mass(*feld);
            stelle = stelle.div_ceil(ausrichtung) * ausrichtung;
            stellen.push(stelle);
            stelle += groesse;
            groesste = groesste.max(ausrichtung);
        }
        (stelle.div_ceil(groesste) * groesste, groesste, stellen)
    }

    /// Wie ein Typ im Programm heißt: "ZOI", "LISTN VON Punkt", "VIELLEICHT KETTN".
    pub fn name(&self, typ: Typ) -> String {
        let w = |s: Schluessel| self.wb.wort(s);
        match typ {
            Typ::Zoi => w(Schluessel::Int).to_string(),
            Typ::Kommazoi => w(Schluessel::Float).to_string(),
            Typ::Jona => w(Schluessel::Boolean).to_string(),
            Typ::Byte => "BYTE".to_string(),
            Typ::Zoi32 => format!("{}32", w(Schluessel::Int)),
            Typ::Kommazoi32 => format!("{}32", w(Schluessel::Float)),
            Typ::Kettn => w(Schluessel::Text).to_string(),
            Typ::Fehla => w(Schluessel::Error).to_string(),
            Typ::Struktur(_) => self.typen.struktur(typ).map_or_else(String::new, |s| anzeige(&s.name)),
            Typ::Klasse(_) => self.typen.klasse(typ).map_or_else(String::new, |k| anzeige(&k.name)),
            Typ::Liste(_) => {
                format!("{} {} {}", w(Schluessel::List), w(Schluessel::From), self.name(self.typen.element(typ).unwrap_or(Typ::Nix)))
            }
            Typ::Vielleicht { .. } => format!("{} {}", w(Schluessel::Maybe), self.name(self.typen.innen(typ).unwrap_or(Typ::Nix))),
            Typ::Ergebnis(_) => {
                let vorne = match self.typen.wert_von(typ) {
                    Some(Typ::Nix) | None => w(Schluessel::Null).to_string(),
                    Some(wert) => self.name(wert),
                };
                format!("{vorne} {} {}", w(Schluessel::Or), w(Schluessel::Error))
            }
            Typ::Funktion(_) => {
                let Some(f) = self.typen.funktions_typ(typ) else { return w(Schluessel::Function).to_string() };
                let parameter: Vec<String> = f.parameter.iter().map(|t| self.name(*t)).collect();
                let mut name = format!("{}({})", w(Schluessel::Function), parameter.join(", "));
                if f.rueckgabe != Typ::Nix {
                    let _ = write!(name, " {} {}", w(Schluessel::Returns), self.name(f.rueckgabe));
                }
                name
            }
            Typ::Verzeichnis(_) => {
                let (schluessel, wert) = self.typen.verzeichnis(typ).unwrap_or((Typ::Nix, Typ::Nix));
                format!(
                    "{} {} {} {} {}",
                    w(Schluessel::Map),
                    w(Schluessel::From),
                    self.name(schluessel),
                    w(Schluessel::And),
                    self.name(wert)
                )
            }
            Typ::LeereListe | Typ::NixWert | Typ::Nix | Typ::Fehler => w(Schluessel::Null).to_string(),
        }
    }

    /// Ein Typ, den jeder Debugger kennt (darauf bauen die eigenen auf).
    fn grundtyp(&mut self, name: &'static str) -> usize {
        if let Some(n) = self.grund.get(name) {
            return *n;
        }
        let inhalt = match name {
            "long long" => "!DIBasicType(name: \"long long\", size: 64, encoding: DW_ATE_signed)".to_string(),
            "double" => "!DIBasicType(name: \"double\", size: 64, encoding: DW_ATE_float)".to_string(),
            "byte" => "!DIBasicType(name: \"byte\", size: 8, encoding: DW_ATE_unsigned)".to_string(),
            "int" => "!DIBasicType(name: \"int\", size: 32, encoding: DW_ATE_signed)".to_string(),
            "float" => "!DIBasicType(name: \"float\", size: 32, encoding: DW_ATE_float)".to_string(),
            "unsigned char" => "!DIBasicType(name: \"unsigned char\", size: 8, encoding: DW_ATE_unsigned_char)".to_string(),
            // Ein Text am Heap: der Zähler und die Länge; dahinter stehen die Bytes.
            "oida_text" => {
                let zahl = self.grundtyp("long long");
                let selbst = self.platz();
                let teile = vec![self.feld(selbst, "zaehler", zahl, 64, 0), self.feld(selbst, "laenge", zahl, 64, 64)];
                self.setze(selbst, verbund_knoten("oida_text", 128, &teile));
                return self.merke(name, selbst);
            }
            "oida_auf oida_text" => {
                let text = self.grundtyp("oida_text");
                let verweis = self.verweis("oida_text", text);
                return self.merke(name, verweis);
            }
            // Eine Funktion als Wert: Was dahintersteckt, zeigt der Debugger nicht her.
            "oida_funktion*" => "!DIDerivedType(tag: DW_TAG_pointer_type, baseType: null, size: 64)".to_string(),
            anderes => unreachable!("kein Grundtyp: {anderes}"),
        };
        let n = self.neu_knoten(inhalt);
        self.merke(name, n)
    }

    fn merke(&mut self, name: &'static str, knoten: usize) -> usize {
        self.grund.insert(name, knoten);
        knoten
    }

    fn feld(&mut self, verbund: usize, name: &str, typ: usize, bits: u64, stelle_bits: u64) -> usize {
        self.neu_knoten(format!(
            "!DIDerivedType(tag: DW_TAG_member, name: {}, scope: !{verbund}, baseType: !{typ}, size: {bits}, offset: {stelle_bits})",
            text(name)
        ))
    }

    fn zeiger_auf(&mut self, typ: usize) -> usize {
        self.neu_knoten(format!("!DIDerivedType(tag: DW_TAG_pointer_type, baseType: !{typ}, size: 64)"))
    }

    /// Ein Wert, der auf etwas am Heap zeigt (Text, Liste, Verzeichnis, Objekt). Für den Debugger
    /// ist das eine Struktur mit dem Zeiger als einzigem Feld und nicht der blanke Zeiger: Bei
    /// einem Zeiger schreibt er immer die Adresse hin, bei einer Struktur nur das, was
    /// `oida_lldb.py` daraus macht.
    fn verweis(&mut self, ziel_name: &str, ziel: usize) -> usize {
        let zeiger = self.zeiger_auf(ziel);
        let kopf = self.platz();
        let teile = vec![self.feld(kopf, "ziel", zeiger, 64, 0)];
        self.setze(kopf, verbund_knoten(&format!("oida_auf {ziel_name}"), 64, &teile));
        kopf
    }

    /// Ein Feld mit SCHWOCH: Dort steht ein Zeiger auf den Anker des Objekts (Zähler, dann der
    /// Zeiger auf das Objekt). `typ` ist, was beim Lesen herauskommt (VIELLEICHT Klasse).
    fn schwach(&mut self, typ: Typ) -> usize {
        let name = self.name(self.typen.innen(typ).unwrap_or(typ));
        let (zahl, ziel) = (self.grundtyp("long long"), self.typ(typ));
        let anker = self.platz();
        let teile = vec![self.feld(anker, "zaehler", zahl, 64, 0), self.feld(anker, "ziel", ziel, 64, 64)];
        self.setze(anker, verbund_knoten(&format!("oida_anker {name}"), 128, &teile));
        let zeiger = self.zeiger_auf(anker);
        let kopf = self.platz();
        let teile = vec![self.feld(kopf, "anker", zeiger, 64, 0)];
        self.setze(kopf, verbund_knoten(&format!("oida_schwach {name}"), 64, &teile));
        kopf
    }

    /// Der Knoten, der einen Typ beschreibt.
    pub fn typ(&mut self, typ: Typ) -> usize {
        if let Some((_, n)) = self.typ_knoten.iter().find(|(t, _)| *t == typ) {
            return *n;
        }
        // Die Nummer steht fest, bevor es an die Teile geht: Eine Klasse kann sich selbst enthalten.
        let selbst = self.platz();
        self.typ_knoten.push((typ, selbst));
        let name = self.name(typ);
        let wahr = self.wb.wort(Schluessel::True).to_string();
        let falsch = self.wb.wort(Schluessel::False).to_string();
        let inhalt = match typ {
            Typ::Zoi => {
                let zahl = self.grundtyp("long long");
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{zahl})", text(&name))
            }
            Typ::Kommazoi => {
                let zahl = self.grundtyp("double");
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{zahl})", text(&name))
            }
            Typ::Byte | Typ::Zoi32 | Typ::Kommazoi32 => {
                let zahl = self.grundtyp(match typ {
                    Typ::Byte => "byte",
                    Typ::Zoi32 => "int",
                    _ => "float",
                });
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{zahl})", text(&name))
            }
            // Ein Byte, 0 oder 1: als Aufzählung, damit der Debugger die Wörter der Sprache zeigt.
            Typ::Jona => {
                let byte = self.grundtyp("unsigned char");
                let nein = self.neu_knoten(format!("!DIEnumerator(name: {}, value: 0, isUnsigned: true)", text(&falsch)));
                let ja = self.neu_knoten(format!("!DIEnumerator(name: {}, value: 1, isUnsigned: true)", text(&wahr)));
                format!(
                    "!DICompositeType(tag: DW_TAG_enumeration_type, name: {}, baseType: !{byte}, size: 8, elements: !{{!{nein}, !{ja}}})",
                    text(&name)
                )
            }
            Typ::Kettn | Typ::Fehla => {
                let zeiger = self.grundtyp("oida_auf oida_text");
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{zeiger})", text(&name))
            }
            Typ::Liste(_) => {
                let element = self.typen.element(typ).unwrap_or(Typ::Zoi);
                let (zahl, element) = (self.grundtyp("long long"), self.typ(element));
                let daten = self.zeiger_auf(element);
                let kopf = self.platz();
                let teile = vec![
                    self.feld(kopf, "zaehler", zahl, 64, 0),
                    self.feld(kopf, "laenge", zahl, 64, 64),
                    self.feld(kopf, "platz", zahl, 64, 128),
                    self.feld(kopf, "daten", daten, 64, 192),
                ];
                self.setze(kopf, verbund_knoten(&format!("oida_listn {name}"), 256, &teile));
                let zeiger = self.verweis(&format!("oida_listn {name}"), kopf);
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{zeiger})", text(&name))
            }
            Typ::Verzeichnis(_) => {
                let (schluessel, wert) = self.typen.verzeichnis(typ).unwrap_or((Typ::Zoi, Typ::Zoi));
                let (zahl, schluessel, wert) = (self.grundtyp("long long"), self.typ(schluessel), self.typ(wert));
                let (schluessel, werte) = (self.zeiger_auf(schluessel), self.zeiger_auf(wert));
                let kopf = self.platz();
                let teile = vec![
                    self.feld(kopf, "zaehler", zahl, 64, 0),
                    self.feld(kopf, "laenge", zahl, 64, 64),
                    self.feld(kopf, "schluessel", schluessel, 64, 128),
                    self.feld(kopf, "werte", werte, 64, 192),
                ];
                self.setze(kopf, verbund_knoten(&format!("oida_wb {name}"), 448, &teile));
                let zeiger = self.verweis(&format!("oida_wb {name}"), kopf);
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{zeiger})", text(&name))
            }
            Typ::Struktur(_) => {
                let info = self.typen.struktur(typ).cloned();
                match info {
                    Some(info) if !info.werte.is_empty() && !info.hat_daten() => {
                        let zahl = self.grundtyp("long long");
                        let werte: Vec<String> = info
                            .werte
                            .iter()
                            .enumerate()
                            .map(|(i, wert)| format!("!{}", self.neu_knoten(format!("!DIEnumerator(name: {}, value: {i})", text(wert)))))
                            .collect();
                        format!(
                            "!DICompositeType(tag: DW_TAG_enumeration_type, name: {}, baseType: !{zahl}, size: 64, elements: !{{{}}})",
                            text(&name),
                            werte.join(", ")
                        )
                    }
                    // Eine Aufzählung mit Daten: vorne, welcher Wert es ist, dahinter für jeden Wert
                    // seine Daten unter `WERT.name` (mehrere können auf demselben Platz liegen). Die
                    // Anzeige (vscode/oida_lldb.py) zeigt davon nur die des Werts, der es gerade ist.
                    Some(info) if info.hat_daten() => {
                        let arten: Vec<Typ> = info.felder.iter().map(|(_, t)| *t).collect();
                        let (groesse, _, stellen) = self.verbund(&arten);
                        let kopf = self.platz();
                        let zahl = self.grundtyp("long long");
                        let werte: Vec<String> = info
                            .werte
                            .iter()
                            .enumerate()
                            .map(|(i, wert)| format!("!{}", self.neu_knoten(format!("!DIEnumerator(name: {}, value: {i})", text(wert)))))
                            .collect();
                        let welcher = self.neu_knoten(format!(
                            "!DICompositeType(tag: DW_TAG_enumeration_type, name: {}, baseType: !{zahl}, size: 64, elements: !{{{}}})",
                            text(&format!("{name}.wert")),
                            werte.join(", ")
                        ));
                        let mut teile = vec![self.feld(kopf, "wert", welcher, 64, 0)];
                        for (wert, dabei) in info.werte.iter().zip(&info.daten) {
                            for (feld, _, platz) in dabei {
                                let art = info.felder[*platz].1;
                                let knoten = self.typ(art);
                                let bits = self.mass(art).0 * 8;
                                teile.push(self.feld(kopf, &format!("{wert}.{feld}"), knoten, bits, stellen[*platz] * 8));
                            }
                        }
                        self.setze(kopf, verbund_knoten(&format!("oida_auswahl {name}"), groesse * 8, &teile));
                        format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{kopf})", text(&name))
                    }
                    Some(info) => {
                        let arten: Vec<Typ> = info.felder.iter().map(|(_, t)| *t).collect();
                        let (groesse, _, stellen) = self.verbund(&arten);
                        let kopf = self.platz();
                        let mut teile = Vec::new();
                        for ((feld, art), stelle) in info.felder.iter().zip(&stellen) {
                            let knoten = self.typ(*art);
                            let bits = self.mass(*art).0 * 8;
                            teile.push(self.feld(kopf, feld, knoten, bits, stelle * 8));
                        }
                        self.setze(kopf, verbund_knoten(&format!("oida_struktur {name}"), groesse * 8, &teile));
                        format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{kopf})", text(&name))
                    }
                    None => "!DIBasicType(name: \"?\", size: 8, encoding: DW_ATE_unsigned_char)".to_string(),
                }
            }
            // Ein Objekt: vorne der Zähler und der Zeiger auf seine Klasse, dahinter die Felder.
            Typ::Klasse(_) => {
                let felder = self.typen.klasse(typ).map(|k| k.felder.clone()).unwrap_or_default();
                let mut arten = vec![Typ::Zoi, Typ::Kettn];
                arten.extend(felder.iter().map(|f| f.typ));
                let (groesse, _, stellen) = self.verbund(&arten);
                let kopf = self.platz();
                let mut teile = Vec::new();
                for (feld, stelle) in felder.iter().zip(&stellen[2..]) {
                    let knoten = if feld.schwach { self.schwach(feld.typ) } else { self.typ(feld.typ) };
                    let bits = self.mass(feld.typ).0 * 8;
                    teile.push(self.feld(kopf, &feld.name, knoten, bits, stelle * 8));
                }
                self.setze(kopf, verbund_knoten(&format!("oida_klasse {name}"), groesse * 8, &teile));
                if let Typ::Klasse(nummer) = typ {
                    self.klassen.insert(nummer, kopf);
                }
                let zeiger = self.verweis(&format!("oida_klasse {name}"), kopf);
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{zeiger})", text(&name))
            }
            // NIX ist der Nullzeiger: derselbe Typ unter einem anderen Namen.
            Typ::Vielleicht { zeiger: true, .. } => {
                let innen = self.typen.innen(typ).unwrap_or(Typ::Kettn);
                let innen = self.typ(innen);
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{innen})", text(&name))
            }
            // Vorne der Merker "ist da", dahinter der Wert.
            Typ::Vielleicht { zeiger: false, .. } => {
                let innen = self.typen.innen(typ).unwrap_or(Typ::Zoi);
                let (groesse, _, stellen) = self.verbund(&[Typ::Jona, innen]);
                let (merker, wert) = (self.typ(Typ::Jona), self.typ(innen));
                let bits = self.mass(innen).0 * 8;
                let kopf = self.platz();
                let teile = vec![self.feld(kopf, "is_do", merker, 8, 0), self.feld(kopf, "wert", wert, bits, stellen[1] * 8)];
                self.setze(kopf, verbund_knoten(&format!("oida_vielleicht {name}"), groesse * 8, &teile));
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{kopf})", text(&name))
            }
            // Vorne der Fehler (null: keiner), dahinter der Wert.
            Typ::Ergebnis(_) => {
                let wert = self.typen.wert_von(typ).filter(|w| *w != Typ::Nix);
                let fehler = self.typ(Typ::Fehla);
                let kopf = self.platz();
                let mut teile = vec![self.feld(kopf, "fehla", fehler, 64, 0)];
                if let Some(wert) = wert {
                    let (_, _, stellen) = self.verbund(&[Typ::Fehla, wert]);
                    let knoten = self.typ(wert);
                    let bits = self.mass(wert).0 * 8;
                    teile.push(self.feld(kopf, "wert", knoten, bits, stellen[1] * 8));
                }
                let groesse = self.mass(typ).0;
                self.setze(kopf, verbund_knoten(&format!("oida_ergebnis {name}"), groesse * 8, &teile));
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{kopf})", text(&name))
            }
            Typ::Funktion(_) => {
                let zeiger = self.grundtyp("oida_funktion*");
                format!("!DIDerivedType(tag: DW_TAG_typedef, name: {}, baseType: !{zeiger})", text(&name))
            }
            Typ::LeereListe | Typ::NixWert | Typ::Nix | Typ::Fehler => {
                "!DIBasicType(name: \"?\", size: 8, encoding: DW_ATE_unsigned_char)".to_string()
            }
        };
        self.setze(selbst, inhalt);
        selbst
    }

    /// Eine Klasse, von der es Objekte geben kann; `nummer` ist die aus `@oida.klasse.<nummer>`.
    /// Ihr Aufbau bekommt einen zweiten Namen mit dieser Nummer. Im Kopf jedes Objekts steht,
    /// wo die Angaben zu seiner Klasse liegen; über die Nummer findet `oida_lldb.py` so heraus,
    /// was ein Objekt wirklich ist (ein Hund in einer Variable vom Typ Viech), und zeigt alle
    /// seine Felder.
    pub fn klasse(&mut self, nummer: u32) {
        self.typ(Typ::Klasse(nummer));
        let Some(kopf) = self.klassen.get(&nummer).copied() else { return };
        let knoten = self.neu_knoten(format!("!DIDerivedType(tag: DW_TAG_typedef, name: \"oida_klasse_nr {nummer}\", baseType: !{kopf})"));
        self.behalten.push(knoten);
    }

    /// Alle Knoten, wie sie ans Ende des IR kommen.
    pub fn fuss(&self) -> String {
        let mut aus = String::new();
        let _ = writeln!(aus, "\n!llvm.dbg.cu = !{{!{}}}", self.einheit);
        let version = ERSTER + self.knoten.len();
        let _ = writeln!(aus, "!llvm.module.flags = !{{!{version}, !{}}}", version + 1);
        let _ = writeln!(aus, "!{version} = !{{i32 2, !\"Dwarf Version\", i32 4}}");
        let _ = writeln!(aus, "!{} = !{{i32 2, !\"Debug Info Version\", i32 3}}", version + 1);
        let behalten: Vec<String> = self.behalten.iter().map(|n| format!("!{n}")).collect();
        let _ = writeln!(aus, "!{} = !{{{}}}", version + 2, behalten.join(", "));
        for (i, knoten) in self.knoten.iter().enumerate() {
            if ERSTER + i == self.einheit {
                // Erst jetzt steht fest, welche Typen die Einheit behalten muss.
                let ohne_klammer = knoten.strip_suffix(')').unwrap_or(knoten);
                let _ = writeln!(aus, "!{} = {ohne_klammer}, retainedTypes: !{})", ERSTER + i, version + 2);
            } else {
                let _ = writeln!(aus, "!{} = {knoten}", ERSTER + i);
            }
        }
        aus
    }
}

/// Der Name ohne den Namensraum davor und ohne die Marke für GHEIM.
fn anzeige(name: &str) -> String {
    let ohne = crate::treiber::ohne_marken(name);
    ohne.rsplit('.').next().unwrap_or(&ohne).to_string()
}

fn verbund_knoten(name: &str, bits: u64, teile: &[usize]) -> String {
    let teile: Vec<String> = teile.iter().map(|t| format!("!{t}")).collect();
    format!(
        "distinct !DICompositeType(tag: DW_TAG_structure_type, name: {}, size: {bits}, elements: !{{{}}})",
        text(name),
        teile.join(", ")
    )
}

/// Ein Text, wie er in den Metadaten von LLVM steht: in Anführungszeichen, was kein gewöhnliches
/// Zeichen ist, als `\XX`.
fn text(inhalt: &str) -> String {
    let mut aus = String::from("\"");
    for b in inhalt.bytes() {
        if (b' '..=b'~').contains(&b) && b != b'"' && b != b'\\' {
            aus.push(b as char);
        } else {
            let _ = write!(aus, "\\{b:02X}");
        }
    }
    aus.push('"');
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texte_fuer_die_metadaten() {
        assert_eq!(text("x"), "\"x\"");
        assert_eq!(text("größa \"x\"\\"), "\"gr\\C3\\B6\\C3\\9Fa \\22x\\22\\5C\"");
    }

    #[test]
    fn ohne_debug_steht_davon_nichts_im_ir() {
        let wb = Woerterbuch::eingebaut();
        let programm = "FUNKTIAUN dopplt(n ZOI) GIBT ZRUCK ZOI\n    GIB ZRUCK n * 2 OIDA\nPASST SCHO\nSOG AU zoin = [dopplt(1)] OIDA\nSCHREIB(zoin) OIDA\n";
        let ir = crate::treiber::zu_ir(programm, &wb).unwrap();
        for wort in ["!dbg", "DISubprogram", "dbg_declare", "llvm.dbg.cu", "DILocation"] {
            assert!(!ir.contains(wort), "{wort} steht im IR, obwohl niemand --debug gesagt hat");
        }
        // Mit --debug, aber ohne Datei (das Programm kommt von der Eingabe): Es gibt nichts, wo
        // der Debugger anhalten könnte, also bekommt auch keine Funktion etwas für ihn.
        let (_, ir) = crate::treiber::uebersetze_debug(None, programm, &wb);
        let ir = ir.unwrap();
        assert!(ir.contains("!llvm.dbg.cu") && !ir.contains("DISubprogram") && !ir.contains("!dbg"), "{ir}");
    }

    #[test]
    fn verweise_sind_strukturen_mit_einem_zeiger() {
        let mut typen = Typen::default();
        let wb = Woerterbuch::eingebaut();
        let texte = typen.liste_von(Typ::Kettn);
        let buch = typen.verzeichnis_von(Typ::Kettn, texte);
        let vielleicht = typen.vielleicht_von(texte);
        let mut d = Debug::neu(&typen, &wb, &[]);
        d.typ(buch);
        d.typ(vielleicht);
        let knoten = d.fuss();
        // Unter diesen Namen erkennt oida_lldb.py, was es vor sich hat.
        for (name, bits) in [
            ("oida_text", 128),
            ("oida_auf oida_text", 64),
            ("oida_listn LISTN VON KETTN", 256),
            ("oida_auf oida_listn LISTN VON KETTN", 64),
            ("oida_wb VAZEICHNIS VON KETTN UND LISTN VON KETTN", 448),
            ("oida_auf oida_wb VAZEICHNIS VON KETTN UND LISTN VON KETTN", 64),
        ] {
            let gesucht = format!("!DICompositeType(tag: DW_TAG_structure_type, name: \"{name}\", size: {bits},");
            assert_eq!(knoten.matches(&gesucht).count(), 1, "{name}:\n{knoten}");
        }
        // So heißen die Typen im Debugger: wie im Programm.
        for name in ["KETTN", "LISTN VON KETTN", "VAZEICHNIS VON KETTN UND LISTN VON KETTN", "VIELLEICHT LISTN VON KETTN"] {
            assert_eq!(knoten.matches(&format!("!DIDerivedType(tag: DW_TAG_typedef, name: \"{name}\",")).count(), 1, "{name}");
        }
        // Der Zeiger selbst heißt in jedem Verweis "ziel".
        assert_eq!(knoten.matches("name: \"ziel\"").count(), 3, "{knoten}");
    }

    #[test]
    fn felder_liegen_wie_bei_llvm() {
        let mut typen = Typen::default();
        let wb = Woerterbuch::eingebaut();
        let vielleicht_zoi = typen.vielleicht_von(Typ::Zoi);
        let vielleicht_text = typen.vielleicht_von(Typ::Kettn);
        let ergebnis = typen.ergebnis_von(Typ::Jona);
        let ohne_wert = typen.ergebnis_von(Typ::Nix);
        let d = Debug::neu(&typen, &wb, &[]);
        // { i1, i64 }: Der Merker braucht ein Byte, die Zahl beginnt beim nächsten Vielfachen von 8.
        assert_eq!(d.mass(vielleicht_zoi), (16, 8));
        assert_eq!(d.mass(vielleicht_text), (8, 8));
        // { ptr, i1 }: hinten auf 8 aufgefüllt.
        assert_eq!(d.mass(ergebnis), (16, 8));
        assert_eq!(d.mass(ohne_wert), (8, 8));
        // { double, i1, ptr, i1, i1 }
        let (groesse, ausrichtung, stellen) = d.verbund(&[Typ::Kommazoi, Typ::Jona, Typ::Kettn, Typ::Jona, Typ::Jona]);
        assert_eq!((groesse, ausrichtung, stellen), (32, 8, vec![0, 8, 16, 24, 25]));
        assert_eq!(d.verbund(&[Typ::Jona, Typ::Jona]), (2, 1, vec![0, 1]));
        assert_eq!(d.verbund(&[]), (0, 1, vec![]));
    }
}
