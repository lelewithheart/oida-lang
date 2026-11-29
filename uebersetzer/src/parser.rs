//! Parser: macht aus den Tokens den Syntaxbaum.
//!
//! Grammatik (grob):
//!
//! ```text
//! programm   = { struktur | klasse | funktion | anweisung }
//! struktur   = STRUKTUR name { name typ [ OIDA ] } PASST SCHO [ OIDA ]
//! klasse     = KLASSE name [ ERBT VON name ]
//!              { name typ [ "=" ausdruck ] [ OIDA ] | funktion } PASST SCHO [ OIDA ]
//! funktion   = FUNKTIAUN name "(" [ name typ { "," name typ } ] ")" [ GIBT ZRUCK typ ]
//!              { anweisung } PASST SCHO [ OIDA ]
//! typ        = ZOI | KOMMAZOI | JONA | KETTN | name | LISTN VON typ
//! anweisung  = SOG AU name [ typ ] "=" ausdruck OIDA
//!            | ziel ( "=" | "+=" | "-=" | "*=" | "/=" | "%=" ) ausdruck OIDA
//!            | WENN ausdruck DAUN { anweisung } [ SUNST ( wenn | { anweisung } ) ] PASST SCHO [ OIDA ]
//!            | SOLONG ausdruck TUA { anweisung } PASST SCHO [ OIDA ]
//!            | FIA name VON ausdruck BIS ausdruck [ SCHRITT ausdruck ] TUA { anweisung } PASST SCHO [ OIDA ]
//!            | FIA JEDE name IN ausdruck TUA { anweisung } PASST SCHO [ OIDA ]
//!            | HAU OB OIDA
//!            | WEIDA OIDA
//!            | GIB ZRUCK [ ausdruck ] OIDA
//!            | SCHREIB "(" [ ausdruck { "," ausdruck } ] ")" OIDA
//!            | ausdruck OIDA
//! ausdruck   = und { ODA und }
//! und        = ned { UND ned }
//! ned        = NED ned | vergleich
//! vergleich  = summe [ ( "==" | "=" | "!=" | "<>" | "<" | "<=" | ">" | ">=" ) summe ]
//! summe      = produkt { ( "+" | "-" ) produkt }
//! produkt    = unaer { ( "*" | "/" | "%" ) unaer }
//! unaer      = "-" unaer | primaer
//! primaer    = atom { "." name [ "(" argumente ")" ] | "[" ausdruck "]" }
//! atom       = zahl | text | WOAHR | FOISCH | PI | name [ "(" argumente ")" ]
//!            | SÖWA | DE OIDN "." name "(" argumente ")"
//!            | eingebaute_funktion "(" argumente ")"
//!            | ( ZOI | KOMMAZOI | JONA | KETTN ) "(" ausdruck ")"
//!            | "[" [ ausdruck { "," ausdruck } ] "]" | "(" ausdruck ")"
//! ziel       = ( name | SÖWA ) { "." name | "[" ausdruck "]" }
//! ```

use crate::ast::*;
use crate::fehler::{Fehler, Position};
use crate::lexer::{Token, TokenArt};
use crate::woerterbuch::{Schluessel, Woerterbuch};

struct Parser<'a> {
    tokens: Vec<Token>,
    i: usize,
    wb: &'a Woerterbuch,
    /// Vor dem, was ganz außen als Nächstes kommt, stand GHEIM.
    gheim_als_naechstes: bool,
    /// Der Quelltext zu den Tokens (leer, wenn ihn niemand mitgegeben hat).
    quelltext: &'a str,
}

/// Macht aus den Tokens (von [`crate::lexer::zerlegen`]) den Syntaxbaum.
pub fn parsen(tokens: Vec<Token>, wb: &Woerterbuch) -> Result<Programm, Fehler> {
    parsen_mit_text(tokens, wb, "")
}

/// Wie [`parsen`], dazu der Quelltext, aus dem die Tokens stammen: Bei `ERWOAT(...)` merkt sich
/// der Parser daraus die Bedingung so, wie sie dasteht (für die Meldung, wenn sie nicht stimmt).
pub fn parsen_mit_text<'a>(tokens: Vec<Token>, wb: &'a Woerterbuch, quelltext: &'a str) -> Result<Programm, Fehler> {
    assert!(matches!(tokens.last().map(|t| &t.art), Some(TokenArt::DateiEnde)));
    Parser { tokens, i: 0, wb, gheim_als_naechstes: false, quelltext }.programm()
}

impl Parser<'_> {
    // ------------------------------------------------------------ Hilfen

    /// Der Quelltext von `von` bis vor `bis`, in einer Zeile (Zeilenumbrüche werden Leerzeichen).
    fn ausschnitt(&self, von: Position, bis: Position) -> String {
        let mut teile: Vec<String> = Vec::new();
        for (nummer, zeile) in self.quelltext.lines().enumerate() {
            let nummer = nummer as u32 + 1;
            if nummer < von.zeile || nummer > bis.zeile {
                continue;
            }
            let ab = if nummer == von.zeile { von.spalte.saturating_sub(1) as usize } else { 0 };
            let ende = if nummer == bis.zeile { bis.spalte.saturating_sub(1) as usize } else { usize::MAX };
            let stueck: String = zeile.chars().skip(ab).take(ende.saturating_sub(ab)).collect();
            // Ein Kommentar am Ende einer Zeile gehört nicht zur Bedingung.
            teile.push(stueck.trim().to_string());
        }
        teile.retain(|t| !t.is_empty());
        teile.join(" ")
    }

    fn aktuell(&self) -> &Token {
        &self.tokens[self.i]
    }

    fn naechstes(&self) -> &TokenArt {
        &self.tokens[(self.i + 1).min(self.tokens.len() - 1)].art
    }

    fn weiter(&mut self) -> Token {
        let token = self.tokens[self.i].clone();
        if self.i + 1 < self.tokens.len() {
            self.i += 1;
        }
        token
    }

    /// Die Stelle direkt hinter dem vorigen Token.
    fn hinter_vorigem(&self) -> Position {
        if self.i == 0 { self.aktuell().pos } else { self.tokens[self.i - 1].ende }
    }

    fn ist(&self, schluessel: Schluessel) -> bool {
        self.aktuell().art == TokenArt::Schluessel(schluessel)
    }

    fn nimm(&mut self, schluessel: Schluessel) -> bool {
        let passt = self.ist(schluessel);
        if passt {
            self.weiter();
        }
        passt
    }

    fn wort(&self, schluessel: Schluessel) -> &str {
        self.wb.wort(schluessel)
    }

    /// Wie ein Token in einer Meldung heißt.
    fn beschreib(&self, token: &Token) -> String {
        match &token.art {
            TokenArt::Schluessel(s) => self.wort(*s).to_string(),
            TokenArt::Name(n) => format!("'{n}'"),
            TokenArt::Zoi(z) => format!("de Zoi {z}"),
            TokenArt::Kommazoi(k) => format!("de Zoi {k:?}"),
            TokenArt::Text(_) => "a Text".to_string(),
            TokenArt::KlammerAuf => "'('".to_string(),
            TokenArt::KlammerZu => "')'".to_string(),
            TokenArt::EckigAuf => "'['".to_string(),
            TokenArt::EckigZu => "']'".to_string(),
            TokenArt::Punkt => "'.'".to_string(),
            TokenArt::Komma => "','".to_string(),
            TokenArt::Doppelpunkt => "':'".to_string(),
            TokenArt::Plus => "'+'".to_string(),
            TokenArt::Minus => "'-'".to_string(),
            TokenArt::Mal => "'*'".to_string(),
            TokenArt::Durch => "'/'".to_string(),
            TokenArt::Prozent => "'%'".to_string(),
            TokenArt::PlusGleich => "'+='".to_string(),
            TokenArt::MinusGleich => "'-='".to_string(),
            TokenArt::MalGleich => "'*='".to_string(),
            TokenArt::DurchGleich => "'/='".to_string(),
            TokenArt::ProzentGleich => "'%='".to_string(),
            TokenArt::Gleich => "'='".to_string(),
            TokenArt::GleichGleich => "'=='".to_string(),
            TokenArt::Pfeil => "'=>'".to_string(),
            TokenArt::Ungleich => "'!='".to_string(),
            TokenArt::Kleiner => "'<'".to_string(),
            TokenArt::KleinerGleich => "'<='".to_string(),
            TokenArt::Groesser => "'>'".to_string(),
            TokenArt::GroesserGleich => "'>='".to_string(),
            TokenArt::DateiEnde => "des End von da Datei".to_string(),
        }
    }

    /// Steht hier ein englisches Wort wie IF, das im Wörterbuch anders heißt?
    fn englisch(&self) -> Option<Fehler> {
        let token = self.aktuell();
        let TokenArt::Name(name) = &token.art else { return None };
        let schluessel = self.wb.festes_wort(name)?;
        Some(Fehler::neu(token.pos, format!("Des haaßt {}, ned {}!", self.wort(schluessel), name)))
    }

    /// Fehler "hier gehört X her, nicht das aktuelle Token".
    fn unerwartet(&self, erwartet: &str) -> Fehler {
        if let Some(fehler) = self.englisch() {
            return fehler;
        }
        let token = self.aktuell();
        Fehler::neu(token.pos, format!("Do ghört {erwartet} her, ned {}.", self.beschreib(token)))
    }

    fn erwarte(&mut self, art: TokenArt, erwartet: &str) -> Result<Token, Fehler> {
        if self.aktuell().art == art { Ok(self.weiter()) } else { Err(self.unerwartet(erwartet)) }
    }

    fn erwarte_schluessel(&mut self, schluessel: Schluessel) -> Result<Token, Fehler> {
        let erwartet = self.wort(schluessel).to_string();
        self.erwarte(TokenArt::Schluessel(schluessel), &erwartet)
    }

    /// Jede Anweisung hört mit OIDA auf. Der Fehler zeigt auf die Stelle,
    /// wo das OIDA hingehört (hinter das letzte Token der Anweisung).
    fn erwarte_oida(&mut self) -> Result<(), Fehler> {
        if self.nimm(Schluessel::Oida) {
            return Ok(());
        }
        if let Some(fehler) = self.englisch() {
            return Err(fehler);
        }
        Err(Fehler::neu(
            self.hinter_vorigem(),
            format!("Heast, wo is des {}?", self.wort(Schluessel::Oida)),
        ))
    }

    fn name(&mut self, wofuer: &str) -> Result<(String, Position), Fehler> {
        let token = self.aktuell().clone();
        match token.art {
            TokenArt::Name(name) => {
                self.weiter();
                Ok((name, token.pos))
            }
            TokenArt::Schluessel(s) => Err(Fehler::neu(
                token.pos,
                format!(
                    "Do ghört a Nom fia {wofuer} her. {} is scho a Wort von da Sproch, des kaunst ned nehma.",
                    self.wort(s)
                ),
            )),
            _ => Err(self.unerwartet(&format!("a Nom fia {wofuer}"))),
        }
    }

    fn typ_hier(&self) -> Option<Typ> {
        match self.aktuell().art {
            TokenArt::Schluessel(Schluessel::Int) => Some(Typ::Zoi),
            TokenArt::Schluessel(Schluessel::Float) => Some(Typ::Kommazoi),
            TokenArt::Schluessel(Schluessel::Boolean) => Some(Typ::Jona),
            TokenArt::Schluessel(Schluessel::Text) => Some(Typ::Kettn),
            TokenArt::Schluessel(Schluessel::Error) => Some(Typ::Fehla),
            _ => None,
        }
    }

    /// Ein Typ, wie man ihn hinschreibt. Am Ende darf `ODA FEHLA` stehen
    /// (statt eines Typs davor auch `NIX`): Dann ist es ein Wert oder ein Fehler.
    fn typ_angabe(&mut self) -> Result<TypAngabe, Fehler> {
        let pos = self.aktuell().pos;
        if self.nimm(Schluessel::Null) {
            self.erwarte_schluessel(Schluessel::Or)?;
            self.erwarte_schluessel(Schluessel::Error)?;
            return Ok(TypAngabe::OderFehler { wert: None, pos });
        }
        let kern = self.typ_kern()?;
        if self.ist(Schluessel::Or) && *self.naechstes() == TokenArt::Schluessel(Schluessel::Error) {
            self.weiter();
            self.weiter();
            return Ok(TypAngabe::OderFehler { wert: Some(Box::new(kern)), pos });
        }
        Ok(kern)
    }

    /// Ein Typ ohne `ODA FEHLA`: einer der einfachen, der Name einer Struktur
    /// oder Klasse, `LISTN VON <typ>` oder `VIELLEICHT <typ>`.
    fn typ_kern(&mut self) -> Result<TypAngabe, Fehler> {
        if let Some(typ) = self.typ_hier() {
            self.weiter();
            return Ok(TypAngabe::Einfach(typ));
        }
        let pos = self.aktuell().pos;
        if self.nimm(Schluessel::Maybe) {
            return Ok(TypAngabe::Vielleicht { innen: Box::new(self.typ_kern()?), pos });
        }
        // (ZOI, KETTN): ein Tupel
        if self.aktuell().art == TokenArt::KlammerAuf {
            self.weiter();
            let mut teile = vec![self.typ_angabe()?];
            while self.aktuell().art == TokenArt::Komma {
                self.weiter();
                teile.push(self.typ_angabe()?);
            }
            self.erwarte(TokenArt::KlammerZu, "a ',' oda a ')'")?;
            if teile.len() < 2 {
                return Err(Fehler::neu(pos, "A Tupel hot mindestens zwa Typen: (ZOI, KETTN). Fia an Typ loss de Klammer weg."));
            }
            return Ok(TypAngabe::Tupel { teile, pos });
        }
        // FUNKTIAUN(ZOI, KETTN) GIBT ZRUCK JONA: eine Funktion als Wert
        if self.ist(Schluessel::Function) && *self.naechstes() == TokenArt::KlammerAuf {
            self.weiter();
            self.weiter();
            let mut parameter = Vec::new();
            if self.aktuell().art != TokenArt::KlammerZu {
                loop {
                    parameter.push(self.typ_angabe()?);
                    if self.aktuell().art == TokenArt::Komma {
                        self.weiter();
                    } else {
                        break;
                    }
                }
            }
            self.erwarte(TokenArt::KlammerZu, "a ',' oda a ')'")?;
            let rueckgabe = if self.nimm(Schluessel::Returns) { Some(Box::new(self.typ_angabe()?)) } else { None };
            return Ok(TypAngabe::Funktion { parameter, rueckgabe, pos });
        }
        // VAZEICHNIS VON KETTN UND ZOI
        if self.nimm(Schluessel::Map) {
            self.erwarte_schluessel(Schluessel::From)?;
            let schluessel = Box::new(self.typ_kern()?);
            self.erwarte_schluessel(Schluessel::And)?;
            let wert = Box::new(self.typ_kern()?);
            return Ok(TypAngabe::Verzeichnis { schluessel, wert, pos });
        }
        if self.nimm(Schluessel::List) {
            self.erwarte_schluessel(Schluessel::From)?;
            return Ok(TypAngabe::Liste(Box::new(self.typ_kern()?)));
        }
        let token = self.aktuell().clone();
        if let TokenArt::Name(name) = token.art {
            self.weiter();
            // Stapel VON ZOI, Paar VON ZOI UND KETTN: eine Vorlage mit ihren Typen
            if self.nimm(Schluessel::From) {
                let mut argumente = vec![self.typ_kern()?];
                while self.nimm(Schluessel::And) {
                    argumente.push(self.typ_kern()?);
                }
                return Ok(TypAngabe::Generisch { name, argumente, pos: token.pos });
            }
            return Ok(TypAngabe::Name { name, pos: token.pos });
        }
        Err(self.unerwartet(&format!(
            "a Typ ({}, {}, {}, {}, {} {} ... oda a {})",
            self.wort(Schluessel::Int),
            self.wort(Schluessel::Float),
            self.wort(Schluessel::Boolean),
            self.wort(Schluessel::Text),
            self.wort(Schluessel::List),
            self.wort(Schluessel::From),
            self.wort(Schluessel::Struct)
        )))
    }

    /// `VON T` oder `VON A UND B` hinter dem Namen einer Funktion, Struktur
    /// oder Klasse: die Typen, die erst beim Verwenden feststehen.
    ///
    /// Hinter einem Namen kann stehen, was der Typ können muss: `VON T IS A Bella`. (Nicht mit
    /// KAUN: `KLASSE Kistn VON T KAUN Bella` heißt, dass die Klasse selbst Bella kann.)
    #[allow(clippy::type_complexity)]
    fn typ_parameter(&mut self) -> Result<(Vec<String>, Vec<Option<(String, Position)>>), Fehler> {
        let mut namen = Vec::new();
        let mut bedingungen = Vec::new();
        if self.nimm(Schluessel::From) {
            loop {
                namen.push(self.name("den Typ, der no offn is")?.0);
                bedingungen.push(if self.nimm(Schluessel::Is) {
                    let (schnittstelle, pos) = self.name("de Schnittstö, de da Typ kenna muass")?;
                    Some((schnittstelle, pos))
                } else {
                    None
                });
                if !self.nimm(Schluessel::And) {
                    break;
                }
            }
        }
        Ok((namen, bedingungen))
    }

    /// Die Parameter einer Funktion bis zur schließenden Klammer; die öffnende ist schon gelesen.
    /// Die Parameter bis zur schließenden Klammer. Mit `vorgaben` darf hinter einem `= wert` stehen:
    /// Den bekommt er, wenn der Aufruf nichts angibt.
    fn parameter(&mut self, vorgaben: bool) -> Result<Vec<Parameter>, Fehler> {
        let mut parameter: Vec<Parameter> = Vec::new();
        if self.aktuell().art != TokenArt::KlammerZu {
            loop {
                let (pname, ppos) = self.name("den Parameter")?;
                let angabe = self.typ_angabe()?;
                let typ = einfacher_typ(&angabe);
                let mut vorgabe = None;
                if self.aktuell().art == TokenArt::Gleich {
                    if !vorgaben {
                        let meldung = format!(
                            "A {} ohne Nom kaun kane Vorgabn hom: Wer de aufruaft, siecht nur ihrn Typ.",
                            self.wort(Schluessel::Function)
                        );
                        return Err(Fehler::neu(self.aktuell().pos, meldung));
                    }
                    self.weiter();
                    vorgabe = Some(self.ausdruck()?);
                } else if let Some(vorher) = parameter.iter().rev().find(|p| p.vorgabe.is_some()) {
                    let meldung = format!(
                        "'{}' hot a Vorgab, '{pname}' dahinta oba kane. De Parameter mit Vorgab ghörn olle ans End.",
                        vorher.name
                    );
                    return Err(Fehler::neu(ppos, meldung));
                }
                parameter.push(Parameter { name: pname, angabe, typ, pos: ppos, id: 0, vorgabe });
                if self.aktuell().art == TokenArt::Komma {
                    self.weiter();
                } else {
                    break;
                }
            }
        }
        self.erwarte(TokenArt::KlammerZu, "a ',' oda a ')'")?;
        Ok(parameter)
    }

    /// Eine Funktion ohne Namen; `FUNKTIAUN` und `(` sind schon gelesen.
    ///
    ///  - kurz: `FUNKTIAUN(x ZOI) => x * 2`
    ///  - mit Block: `FUNKTIAUN(x ZOI) GIBT ZRUCK ZOI ... PASST SCHO`
    fn lambda(&mut self, pos: Position) -> Result<Ausdruck, Fehler> {
        let parameter = self.parameter(false)?;
        let mut funktion = Funktion {
            name: String::new(),
            parameter,
            rueckgabe_angabe: None,
            rueckgabe: Typ::Nix,
            rumpf: Vec::new(),
            pos,
            selbst_id: 0,
            typ_parameter: Vec::new(),
            typ_bedingungen: Vec::new(),
            aussen: None,
            gheim: false,
            per_zeiger: Vec::new(),
            c_typen: None,
        };
        if self.aktuell().art == TokenArt::Pfeil {
            let pfeil = self.weiter().pos;
            // => SCHREIB(...): Ausgeben ist eine Anweisung, soll in der kurzen Form aber auch gehen.
            if self.nimm(Schluessel::Print) {
                self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                let argumente = self.argumente()?;
                funktion.rumpf.push(Anweisung { art: AnweisungArt::Schreib { argumente }, pos: pfeil });
                return Ok(Ausdruck::neu(
                    AusdruckArt::Lambda { funktion: Box::new(funktion), kurz: false, fang: Vec::new(), nummer: 0 },
                    pos,
                ));
            }
            // => ziel += wert: auch das ist eine Anweisung. (Ein einfaches = wäre hier ein Vergleich.)
            let anfang = self.i;
            if let Ok(ziel) = self.primaer()
                && let Some(op) = rechen_zuweisung(&self.aktuell().art)
            {
                self.weiter();
                let wert = self.ausdruck()?;
                let art = AnweisungArt::Zuweisung { ziel, op: Some(op), wert };
                funktion.rumpf.push(Anweisung { art, pos: pfeil });
                return Ok(Ausdruck::neu(
                    AusdruckArt::Lambda { funktion: Box::new(funktion), kurz: false, fang: Vec::new(), nummer: 0 },
                    pos,
                ));
            }
            self.i = anfang;
            let wert = self.ausdruck()?;
            // Vorerst als GIB ZRUCK; gibt der Ausdruck nichts zurück, macht die Typprüfung einen Aufruf daraus.
            funktion.rumpf.push(Anweisung { art: AnweisungArt::GibZruck { wert: Some(wert) }, pos: pfeil });
            return Ok(Ausdruck::neu(
                AusdruckArt::Lambda { funktion: Box::new(funktion), kurz: true, fang: Vec::new(), nummer: 0 },
                pos,
            ));
        }
        if self.nimm(Schluessel::Returns) {
            let angabe = self.typ_angabe()?;
            funktion.rueckgabe = einfacher_typ(&angabe);
            funktion.rueckgabe_angabe = Some(angabe);
        }
        funktion.rumpf = self.block()?;
        // Das OIDA danach gehört zur Anweisung rundherum, nicht zur Funktion.
        if !self.nimm(Schluessel::End) {
            return Err(Fehler::neu(
                pos,
                format!(
                    "De {} ohne Nom hört nimma auf. Do fehlt a {} (oda manst de kurze Form mit => ?).",
                    self.wort(Schluessel::Function),
                    self.wort(Schluessel::End)
                ),
            ));
        }
        Ok(Ausdruck::neu(
            AusdruckArt::Lambda { funktion: Box::new(funktion), kurz: false, fang: Vec::new(), nummer: 0 },
            pos,
        ))
    }

    // ---------------------------------------------------------- Programm

    fn programm(mut self) -> Result<Programm, Fehler> {
        let mut programm = Programm::default();
        loop {
            // GHEIM vor FUNKTIAUN, KLASSE, STRUKTUR, AUFZÖHLUNG oder FIX: gilt nur in dieser Datei.
            if self.ist(Schluessel::Private) {
                let pos = self.weiter().pos;
                let passt = matches!(
                    self.aktuell().art,
                    TokenArt::Schluessel(
                        Schluessel::Function
                            | Schluessel::Struct
                            | Schluessel::Enum
                            | Schluessel::Class
                            | Schluessel::Interface
                            | Schluessel::Const
                    )
                );
                if !passt {
                    return Err(Fehler::neu(
                        pos,
                        format!(
                            "{} ghört vua {}, {}, {}, {} oda {} (und in ana {} vua a Föd oda a {}).",
                            self.wort(Schluessel::Private),
                            self.wort(Schluessel::Function),
                            self.wort(Schluessel::Class),
                            self.wort(Schluessel::Struct),
                            self.wort(Schluessel::Enum),
                            self.wort(Schluessel::Const),
                            self.wort(Schluessel::Class),
                            self.wort(Schluessel::Function)
                        ),
                    ));
                }
                self.gheim_als_naechstes = true;
            }
            let token = self.aktuell();
            match token.art {
                TokenArt::DateiEnde => return Ok(programm),
                TokenArt::Schluessel(Schluessel::Import) => {
                    // BRAUCH listen OIDA (mitgeliefert) oder BRAUCH "datei.oida" OIDA
                    let pos = self.weiter().pos;
                    // BRAUCH VON DRAUSSN "sqlite3" OIDA: eine C-Bibliothek (oder eine .c-Datei), die dazugebaut wird.
                    if self.nimm(Schluessel::Extern) {
                        let token = self.aktuell().clone();
                        let TokenArt::Text(ziel) = token.art else {
                            return Err(self.unerwartet("da Nom von ana C-Bibliothek oda a Datei, in Anführungszeichn"));
                        };
                        self.weiter();
                        self.erwarte_oida()?;
                        programm.draussen.push((ziel, pos));
                        continue;
                    }
                    let token = self.aktuell().clone();
                    let (ziel, bibliothek) = match token.art {
                        TokenArt::Text(pfad) => (pfad, false),
                        TokenArt::Name(name) => (name, true),
                        // Die Bibliothek heißt wie das Wort der Sprache: BRAUCH nebnbei OIDA.
                        TokenArt::Schluessel(Schluessel::Spawn) => ("nebnbei".to_string(), true),
                        _ => {
                            return Err(self.unerwartet(
                                "da Nom von ana Bibliothek (zum Beispü listen) oda a Datei in Anführungszeichn",
                            ));
                        }
                    };
                    self.weiter();
                    // BRAUCH "wüafl.oida" OIS w: Was von dort kommt, heißt hier w.name.
                    let raum = if self.nimm(Schluessel::As) { Some(self.name("den Nom, unter dem des do haaßn soll")?.0) } else { None };
                    self.erwarte_oida()?;
                    programm.importe.push(Import { ziel, bibliothek, pos, raum });
                }
                TokenArt::Schluessel(Schluessel::Const) => {
                    // FIX name [typ] = wert OIDA
                    let pos = self.weiter().pos;
                    let (name, _) = self.name("den festn Wert")?;
                    let angabe = if self.aktuell().art != TokenArt::Gleich && self.kann_typ_anfangen() {
                        Some(self.typ_angabe()?)
                    } else {
                        None
                    };
                    self.erwarte(TokenArt::Gleich, "a '='")?;
                    let wert = self.ausdruck()?;
                    self.erwarte_oida()?;
                    let gheim = std::mem::take(&mut self.gheim_als_naechstes);
                    programm.konstanten.push(Konstante { name, angabe, wert, pos, gheim });
                }
                TokenArt::Schluessel(Schluessel::Function) => {
                    let gheim = std::mem::take(&mut self.gheim_als_naechstes);
                    let funktion = self.funktion()?;
                    programm.funktionen.push(Funktion { gheim, ..funktion });
                }
                TokenArt::Schluessel(Schluessel::Struct) => {
                    let gheim = std::mem::take(&mut self.gheim_als_naechstes);
                    let struktur = self.struktur()?;
                    programm.strukturen.push(StrukturDef { gheim, ..struktur });
                }
                TokenArt::Schluessel(Schluessel::Enum) => {
                    let gheim = std::mem::take(&mut self.gheim_als_naechstes);
                    let aufzaehlung = self.aufzaehlung()?;
                    programm.strukturen.push(StrukturDef { gheim, ..aufzaehlung });
                }
                TokenArt::Schluessel(Schluessel::Class) => {
                    let gheim = std::mem::take(&mut self.gheim_als_naechstes);
                    let mut klasse = self.klasse()?;
                    // Was zur Klasse gehört, ist eine Funktion oder ein fester Wert wie jeder andere, nur mit ihrem Namen davor.
                    programm.funktionen.append(&mut klasse.gemeinsam);
                    programm.konstanten.append(&mut klasse.feste);
                    programm.klassen.push(KlassenDef { gheim, ..klasse });
                }
                TokenArt::Schluessel(Schluessel::Interface) => {
                    let gheim = std::mem::take(&mut self.gheim_als_naechstes);
                    let schnittstelle = self.schnittstelle()?;
                    programm.klassen.push(KlassenDef { gheim, ..schnittstelle });
                }
                TokenArt::Schluessel(Schluessel::End) => {
                    return Err(Fehler::neu(
                        token.pos,
                        format!("Des {} ghört zu nix, do is nix offn.", self.wort(Schluessel::End)),
                    ));
                }
                TokenArt::Schluessel(Schluessel::Else) => return Err(self.sunst_ohne_wenn()),
                TokenArt::Schluessel(Schluessel::Test) => {
                    // TESTFOI "name" ... PASST SCHO
                    let pos = self.weiter().pos;
                    let token = self.aktuell().clone();
                    let TokenArt::Text(name) = token.art else {
                        return Err(self.unerwartet("da Nom vom Test, in Anführungszeichn"));
                    };
                    self.weiter();
                    let rumpf = self.block()?;
                    self.erwarte_end(pos, Schluessel::Test)?;
                    programm.tests.push(TestDef { name, rumpf, pos });
                }
                _ => {
                    let anweisung = self.anweisung()?;
                    programm.haupt.push(anweisung);
                }
            }
        }
    }

    fn sunst_ohne_wenn(&self) -> Fehler {
        Fehler::neu(
            self.aktuell().pos,
            format!(
                "A {} ohne {}? Des geht si ned aus.",
                self.wort(Schluessel::Else),
                self.wort(Schluessel::If)
            ),
        )
    }

    fn struktur(&mut self) -> Result<StrukturDef, Fehler> {
        let pos = self.weiter().pos; // STRUKTUR
        let wofuer = format!("de {}", self.wort(Schluessel::Struct));
        let (name, _) = self.name(&wofuer)?;
        let (typ_parameter, typ_bedingungen) = self.typ_parameter()?;
        let mut felder = Vec::new();
        while !self.ist(Schluessel::End) && self.aktuell().art != TokenArt::DateiEnde {
            let (feld, feld_pos) = self.name("des Föd")?;
            let angabe = self.typ_angabe()?;
            // Ein OIDA hinter dem Feld darf sein, muss aber nicht.
            self.nimm(Schluessel::Oida);
            felder.push(FeldDef { name: feld, angabe, pos: feld_pos });
        }
        self.erwarte_end(pos, Schluessel::Struct)?;
        Ok(StrukturDef { name, typ_parameter, typ_bedingungen, felder, werte: Vec::new(), daten: Vec::new(), pos, gheim: false })
    }

    /// `AUFZÖHLUNG Foab ROT, GRÜN, BLAU PASST SCHO`: ein eigener Typ mit genau diesen Werten.
    /// Die Werte stehen untereinander oder mit Beistrich dazwischen.
    fn aufzaehlung(&mut self) -> Result<StrukturDef, Fehler> {
        let pos = self.weiter().pos; // AUFZÖHLUNG
        let wort = self.wort(Schluessel::Enum).to_string();
        let (name, _) = self.name(&format!("de {wort}"))?;
        let mut werte: Vec<(String, Position)> = Vec::new();
        let mut daten: Vec<Vec<FeldDef>> = Vec::new();
        while !self.ist(Schluessel::End) && self.aktuell().art != TokenArt::DateiEnde {
            let (wert, wert_pos) = self.name("den Wert")?;
            if werte.iter().any(|(w, _)| *w == wert) {
                return Err(Fehler::neu(wert_pos, format!("Den Wert '{wert}' gibt's in '{name}' scho.")));
            }
            werte.push((wert.clone(), wert_pos));
            // KREIS(radius KOMMAZOI): Der Wert trägt Daten, geschrieben wie die Parameter einer Funktion.
            let mut dabei: Vec<FeldDef> = Vec::new();
            if self.aktuell().art == TokenArt::KlammerAuf {
                let auf = self.weiter().pos;
                while self.aktuell().art != TokenArt::KlammerZu {
                    let (feld, feld_pos) = self.name("wos da Wert dabei hot")?;
                    if dabei.iter().any(|f| f.name == feld) {
                        return Err(Fehler::neu(feld_pos, format!("'{feld}' gibt's bei '{wert}' scho.")));
                    }
                    let angabe = self.typ_angabe()?;
                    dabei.push(FeldDef { name: feld, angabe, pos: feld_pos });
                    if self.aktuell().art != TokenArt::Komma {
                        break;
                    }
                    self.weiter();
                }
                if self.aktuell().art != TokenArt::KlammerZu {
                    return Err(Fehler::neu(self.aktuell().pos, format!("Bei '{wert}' föht de Klammer zua: )")));
                }
                self.weiter();
                if dabei.is_empty() {
                    return Err(Fehler::neu(auf, format!("In da Klammer bei '{wert}' steht nix. Loss de Klammer weg oda schreib eine, wos dabei is.")));
                }
            }
            daten.push(dabei);
            // Ein Beistrich oder ein OIDA hinter dem Wert darf sein, muss aber nicht.
            if self.aktuell().art == TokenArt::Komma {
                self.weiter();
            } else {
                self.nimm(Schluessel::Oida);
            }
        }
        if werte.is_empty() {
            return Err(Fehler::neu(pos, format!("A {wort} braucht mindestens an Wert.")));
        }
        self.erwarte_end(pos, Schluessel::Enum)?;
        // Im Speicher ist ein Wert die Nummer seiner Stelle, verpackt in eine Struktur mit einem
        // Feld. Dessen Name lässt sich im Programm nicht hinschreiben.
        let felder = vec![FeldDef { name: "#wert".to_string(), angabe: TypAngabe::Einfach(Typ::Zoi), pos }];
        Ok(StrukturDef { name, typ_parameter: Vec::new(), typ_bedingungen: Vec::new(), felder, werte, daten, pos, gheim: false })
    }

    /// Das JE NOCHDEM ist schon gelesen:
    /// `JE NOCHDEM wert  BEI a, b DAUN ...  BEI c BIS d DAUN ...  [SUNST ...]  PASST SCHO`
    fn je_nachdem(&mut self, pos: Position) -> Result<Anweisung, Fehler> {
        let wert = self.ausdruck()?;
        let mut faelle = Vec::new();
        while self.ist(Schluessel::Case) {
            let fall_pos = self.weiter().pos;
            let mut werte = Vec::new();
            loop {
                let von = self.summe()?;
                werte.push(if self.nimm(Schluessel::To) { FallWert::Bereich(von, self.summe()?) } else { FallWert::Gleich(von) });
                if self.aktuell().art != TokenArt::Komma {
                    break;
                }
                self.weiter();
            }
            self.erwarte_schluessel(Schluessel::Then)?;
            let block = self.block()?;
            faelle.push(Fall { werte, block, pos: fall_pos });
        }
        if faelle.is_empty() {
            return Err(Fehler::neu(
                self.aktuell().pos,
                format!(
                    "Noch {} ghört mindestens a Foi: {} wert {} ...",
                    self.wort(Schluessel::Match),
                    self.wort(Schluessel::Case),
                    self.wort(Schluessel::Then)
                ),
            ));
        }
        let sunst = if self.nimm(Schluessel::Else) { Some(self.block()?) } else { None };
        if self.ist(Schluessel::Case) {
            return Err(Fehler::neu(
                self.aktuell().pos,
                format!("Noch {} kummt ka {} mehr: {} ghört gaunz noch hintn.", self.wort(Schluessel::Else), self.wort(Schluessel::Case), self.wort(Schluessel::Else)),
            ));
        }
        self.erwarte_end(pos, Schluessel::Match)?;
        Ok(Anweisung { art: AnweisungArt::JeNachdem { wert, faelle, sunst }, pos })
    }

    fn zeichen_in_klasse(&self, funktion: &Funktion) -> Fehler {
        let meldung = format!(
            "A {} fia des Zeichn '{}' ghört gaunz noch außn, ned in a {}: Do stehn beide Werte in da Klammer.",
            self.wort(Schluessel::Function),
            funktion.name,
            self.wort(Schluessel::Class)
        );
        Fehler::neu(funktion.pos, meldung)
    }

    fn klasse(&mut self) -> Result<KlassenDef, Fehler> {
        let pos = self.weiter().pos; // KLASSE
        let wofuer = format!("de {}", self.wort(Schluessel::Class));
        let (name, _) = self.name(&wofuer)?;
        let (typ_parameter, typ_bedingungen) = self.typ_parameter()?;
        let eltern = if self.nimm(Schluessel::Extends) {
            let wofuer = format!("de {}, von der '{name}' erbt", self.wort(Schluessel::Class));
            Some(self.name(&wofuer)?)
        } else {
            None
        };
        // KLASSE Hund KAUN Bella, Laufa: die Schnittstellen, die sie verspricht.
        let mut kann = Vec::new();
        if self.nimm(Schluessel::Implements) {
            loop {
                let wofuer = format!("de {}, de '{name}' kaun", self.wort(Schluessel::Interface));
                kann.push(self.name(&wofuer)?);
                if self.aktuell().art != TokenArt::Komma {
                    break;
                }
                self.weiter();
            }
        }
        let mut felder = Vec::new();
        let mut methoden = Vec::new();
        let mut gemeinsam = Vec::new();
        let mut feste = Vec::new();
        while !self.ist(Schluessel::End) && self.aktuell().art != TokenArt::DateiEnde {
            // GHEIM: nur die Methoden dieser Klasse kommen an das Feld oder die Methode.
            let gheim = self.nimm(Schluessel::Private);
            // BEIM BAUN ... PASST SCHO: läuft, sobald ein neues Objekt seine Felder hat.
            if self.ist(Schluessel::Init) {
                let b_pos = self.weiter().pos;
                if methoden.iter().any(|m: &Funktion| m.name == BAU_METHODE) {
                    let meldung = format!("{} gibt's in '{name}' scho. Ana reicht.", self.wort(Schluessel::Init));
                    return Err(Fehler::neu(b_pos, meldung));
                }
                let rumpf = self.block()?;
                self.erwarte_end(b_pos, Schluessel::Init)?;
                methoden.push(Funktion {
                    name: BAU_METHODE.to_string(),
                    parameter: Vec::new(),
                    rueckgabe_angabe: None,
                    rueckgabe: Typ::Nix,
                    rumpf,
                    pos: b_pos,
                    selbst_id: 0,
                    typ_parameter: Vec::new(),
                    typ_bedingungen: Vec::new(),
                    aussen: None,
                    gheim: false,
                    per_zeiger: Vec::new(),
                    c_typen: None,
                });
                continue;
            }
            // GMEINSAM FUNKTIAUN neich(...): gehört zur Klasse, nicht zu einem Objekt.
            if self.ist(Schluessel::Static) {
                let g_pos = self.weiter().pos;
                if !self.ist(Schluessel::Function) {
                    let meldung = format!(
                        "Noch {} ghört a {}. A Föd fia olle gibt's ned; an festn Wert schreibst mit {}.",
                        self.wort(Schluessel::Static),
                        self.wort(Schluessel::Function),
                        self.wort(Schluessel::Const)
                    );
                    return Err(Fehler::neu(g_pos, meldung));
                }
                if gheim || !typ_parameter.is_empty() {
                    let meldung = if gheim {
                        format!("{} und {} zamm gibt's no ned.", self.wort(Schluessel::Private), self.wort(Schluessel::Static))
                    } else {
                        format!("In ana Vurlog ({} ... {} T) gibt's no nix mit {}.", self.wort(Schluessel::Class), self.wort(Schluessel::From), self.wort(Schluessel::Static))
                    };
                    return Err(Fehler::neu(g_pos, meldung));
                }
                let funktion = self.funktion()?;
                if OPERATOR_NAMEN.contains(&funktion.name.as_str()) {
                    return Err(self.zeichen_in_klasse(&funktion));
                }
                gemeinsam.push(Funktion { name: format!("{name}.{}", funktion.name), ..funktion });
                continue;
            }
            // FIX GRENZE = 10 OIDA: ein fester Wert, der zur Klasse gehört (Klasse.GRENZE).
            if self.ist(Schluessel::Const) {
                let k_pos = self.weiter().pos;
                let (k_name, _) = self.name("den festn Wert")?;
                let angabe = if self.aktuell().art != TokenArt::Gleich && self.kann_typ_anfangen() { Some(self.typ_angabe()?) } else { None };
                self.erwarte(TokenArt::Gleich, "a '='")?;
                let wert = self.ausdruck()?;
                self.erwarte_oida()?;
                feste.push(Konstante { name: format!("{name}.{k_name}"), angabe, wert, pos: k_pos, gheim: false });
                continue;
            }
            if self.ist(Schluessel::Function) {
                let methode = self.funktion()?;
                if OPERATOR_NAMEN.contains(&methode.name.as_str()) {
                    return Err(self.zeichen_in_klasse(&methode));
                }
                methoden.push(Funktion { gheim, ..methode });
                continue;
            }
            let (feld, feld_pos) = self.name("des Föd")?;
            // voda SCHWOCH Knotn: ein Feld, das sein Objekt nicht festhält.
            let schwach = self.nimm(Schluessel::Weak);
            let mut angabe = self.typ_angabe()?;
            let mut standard = if self.aktuell().art == TokenArt::Gleich {
                let gleich_pos = self.aktuell().pos;
                self.weiter();
                let wert = self.ausdruck()?;
                if schwach {
                    return Err(Fehler::neu(
                        gleich_pos,
                        format!(
                            "A Föd mit {} fangt imma mit {} au, do ghört ka Wert dazua. Setz's späta: objekt.{feld} = ...",
                            self.wort(Schluessel::Weak),
                            self.wort(Schluessel::Null)
                        ),
                    ));
                }
                Some(wert)
            } else {
                None
            };
            if schwach {
                // Beim Lesen kommt das Objekt heraus oder NIX; am Anfang steht NIX drin.
                if !matches!(angabe, TypAngabe::Vielleicht { .. }) {
                    angabe = TypAngabe::Vielleicht { innen: Box::new(angabe), pos: feld_pos };
                }
                standard = Some(Ausdruck::neu(AusdruckArt::Nix, feld_pos));
            }
            // Ein OIDA hinter dem Feld darf sein, muss aber nicht.
            self.nimm(Schluessel::Oida);
            felder.push(KlassenFeldDef { name: feld, angabe, standard, pos: feld_pos, gheim, schwach });
        }
        self.erwarte_end(pos, Schluessel::Class)?;
        Ok(KlassenDef {
            name,
            typ_parameter,
            typ_bedingungen,
            eltern,
            felder,
            methoden,
            pos,
            gheim: false,
            schnittstelle: false,
            kann,
            gemeinsam,
            feste,
        })
    }

    /// `SCHNITTSTÖ Bella` und darunter die Köpfe der Methoden, ohne Inhalt, bis PASST SCHO.
    fn schnittstelle(&mut self) -> Result<KlassenDef, Fehler> {
        let pos = self.weiter().pos; // SCHNITTSTÖ
        let wofuer = format!("de {}", self.wort(Schluessel::Interface));
        let (name, _) = self.name(&wofuer)?;
        let mut methoden = Vec::new();
        while !self.ist(Schluessel::End) && self.aktuell().art != TokenArt::DateiEnde {
            if !self.ist(Schluessel::Function) {
                return Err(Fehler::neu(
                    self.aktuell().pos,
                    format!(
                        "In ana {} stehn nur de Köpf von Methodn ({} nam(...) {} ...), kane Föda und ka Inhoit.",
                        self.wort(Schluessel::Interface),
                        self.wort(Schluessel::Function),
                        self.wort(Schluessel::Returns)
                    ),
                ));
            }
            let m_pos = self.weiter().pos; // FUNKTIAUN
            let wofuer = format!("de {}", self.wort(Schluessel::Function));
            let (m_name, _) = self.name(&wofuer)?;
            self.erwarte(TokenArt::KlammerAuf, "a '('")?;
            let parameter = self.parameter(true)?;
            let rueckgabe_angabe = if self.nimm(Schluessel::Returns) { Some(self.typ_angabe()?) } else { None };
            let rueckgabe = rueckgabe_angabe.as_ref().map_or(Typ::Nix, einfacher_typ);
            // Ein OIDA hinter dem Kopf darf sein, muss aber nicht.
            self.nimm(Schluessel::Oida);
            methoden.push(Funktion {
                name: m_name,
                parameter,
                rueckgabe_angabe,
                rueckgabe,
                rumpf: Vec::new(),
                pos: m_pos,
                selbst_id: 0,
                typ_parameter: Vec::new(),
                typ_bedingungen: Vec::new(),
                aussen: None,
                gheim: false,
                per_zeiger: Vec::new(),
                c_typen: None,
            });
        }
        self.erwarte_end(pos, Schluessel::Interface)?;
        Ok(KlassenDef {
            name,
            typ_parameter: Vec::new(),
            typ_bedingungen: Vec::new(),
            eltern: None,
            felder: Vec::new(),
            methoden,
            pos,
            gheim: false,
            schnittstelle: true,
            gemeinsam: Vec::new(),
            feste: Vec::new(),
            kann: Vec::new(),
        })
    }

    fn funktion(&mut self) -> Result<Funktion, Fehler> {
        let pos = self.weiter().pos; // FUNKTIAUN
        let wofuer = format!("de {}", self.wort(Schluessel::Function));
        // FUNKTIAUN +(a Vektor, b Vektor): ein Rechenzeichen für eigene Typen. Die Funktion heißt wie das Zeichen.
        let zeichen = match self.aktuell().art {
            TokenArt::Plus => Some("+"),
            TokenArt::Minus => Some("-"),
            TokenArt::Mal => Some("*"),
            TokenArt::Durch => Some("/"),
            TokenArt::Prozent => Some("%"),
            TokenArt::Kleiner => Some("<"),
            TokenArt::GleichGleich => Some("=="),
            _ => None,
        };
        let name = match zeichen {
            Some(zeichen) => {
                self.weiter();
                zeichen.to_string()
            }
            None => self.name(&wofuer)?.0,
        };
        let (typ_parameter, typ_bedingungen) = self.typ_parameter()?;
        self.erwarte(TokenArt::KlammerAuf, "a '('")?;
        let parameter = self.parameter(true)?;
        let rueckgabe_angabe = if self.nimm(Schluessel::Returns) { Some(self.typ_angabe()?) } else { None };
        let rueckgabe = rueckgabe_angabe.as_ref().map_or(Typ::Nix, einfacher_typ);
        // ... VON DRAUSSN "oida_x" OIDA: kein Rumpf, die Funktion steckt in der Laufzeit.
        let mut aussen = None;
        let mut rumpf = Vec::new();
        if self.nimm(Schluessel::Extern) {
            let token = self.aktuell().clone();
            let TokenArt::Text(symbol) = token.art else {
                return Err(self.unerwartet("da Nom von da Funktion in da Laufzeit, in Anführungszeichn"));
            };
            self.weiter();
            self.erwarte_oida()?;
            aussen = Some(symbol);
        } else {
            rumpf = self.block()?;
            self.erwarte_end(pos, Schluessel::Function)?;
        }
        Ok(Funktion {
            name,
            parameter,
            rueckgabe_angabe,
            rueckgabe,
            rumpf,
            pos,
            selbst_id: 0,
            typ_parameter,
            typ_bedingungen,
            aussen,
            gheim: false,
            per_zeiger: Vec::new(),
            c_typen: None,
        })
    }

    /// Anweisungen bis PASST SCHO, SUNST oder zum Ende der Datei.
    fn block(&mut self) -> Result<Vec<Anweisung>, Fehler> {
        let mut anweisungen = Vec::new();
        loop {
            let token = self.aktuell();
            match token.art {
                TokenArt::DateiEnde
                | TokenArt::Schluessel(Schluessel::End)
                | TokenArt::Schluessel(Schluessel::Else)
                | TokenArt::Schluessel(Schluessel::Catch)
                | TokenArt::Schluessel(Schluessel::Case) => return Ok(anweisungen),
                TokenArt::Schluessel(
                    wort @ (Schluessel::Function
                    | Schluessel::Struct
                    | Schluessel::Class
                    | Schluessel::Enum
                    | Schluessel::Interface
                    | Schluessel::Test),
                ) => {
                    return Err(Fehler::neu(
                        token.pos,
                        format!("A {} kaunst ned in wos aundas einebaun, de ghört gaunz noch außn.", self.wort(wort)),
                    ));
                }
                TokenArt::Schluessel(Schluessel::Import) => {
                    return Err(Fehler::neu(
                        token.pos,
                        format!("{} ghört gaunz noch außn, am bestn gaunz obn in de Datei.", self.wort(Schluessel::Import)),
                    ));
                }
                TokenArt::Schluessel(Schluessel::Const) => {
                    return Err(Fehler::neu(
                        token.pos,
                        format!(
                            "{} ghört gaunz noch außn und güt daun überoi. Do herin nimmst {}.",
                            self.wort(Schluessel::Const),
                            self.wort(Schluessel::Declare)
                        ),
                    ));
                }
                _ => anweisungen.push(self.anweisung()?),
            }
        }
    }

    /// Erwartet das PASST SCHO zu dem Block, der bei `anfang` mit `wort` begonnen hat.
    /// Ein OIDA danach ist erlaubt, muss aber nicht sein.
    fn erwarte_end(&mut self, anfang: Position, wort: Schluessel) -> Result<(), Fehler> {
        if self.nimm(Schluessel::End) {
            self.nimm(Schluessel::Oida);
            return Ok(());
        }
        if self.ist(Schluessel::Else) {
            return Err(self.sunst_ohne_wenn());
        }
        if self.ist(Schluessel::Catch) {
            return Err(Fehler::neu(
                self.aktuell().pos,
                format!(
                    "{} ohne {}? Des ghört zu an {}.",
                    self.wort(Schluessel::Catch),
                    self.wort(Schluessel::Try),
                    self.wort(Schluessel::Try)
                ),
            ));
        }
        Err(Fehler::neu(
            anfang,
            format!(
                "Des {} hört nimma auf. Do fehlt a {}.",
                self.wort(wort),
                self.wort(Schluessel::End)
            ),
        ))
    }

    // ------------------------------------------------------- Anweisungen

    fn anweisung(&mut self) -> Result<Anweisung, Fehler> {
        let token = self.aktuell().clone();
        let pos = token.pos;
        let art = match token.art {
            TokenArt::Schluessel(Schluessel::Declare) if *self.naechstes() == TokenArt::KlammerAuf => {
                self.weiter();
                let ziele = self.zerleg_namen()?;
                self.erwarte(TokenArt::Gleich, "a '='")?;
                let wert = self.ausdruck()?;
                self.erwarte_oida()?;
                AnweisungArt::Zerlegen { ziele, neu: true, wert }
            }
            TokenArt::Schluessel(Schluessel::Declare) => {
                self.weiter();
                let (name, _) = self.name("de Variable")?;
                // Steht vor dem = noch etwas, ist es der Typ.
                let angabe = if self.aktuell().art != TokenArt::Gleich && self.kann_typ_anfangen() {
                    Some(self.typ_angabe()?)
                } else {
                    None
                };
                self.erwarte(TokenArt::Gleich, "a '='")?;
                let wert = self.ausdruck()?;
                self.erwarte_oida()?;
                AnweisungArt::Deklaration { name, angabe, wert, id: 0 }
            }
            TokenArt::Schluessel(Schluessel::If) => {
                self.weiter();
                return self.wenn(pos);
            }
            TokenArt::Schluessel(Schluessel::Match) => {
                self.weiter();
                return self.je_nachdem(pos);
            }
            TokenArt::Schluessel(Schluessel::While) => {
                self.weiter();
                let bedingung = self.ausdruck()?;
                self.erwarte_schluessel(Schluessel::Do)?;
                let rumpf = self.block()?;
                self.erwarte_end(pos, Schluessel::While)?;
                AnweisungArt::Solong { bedingung, rumpf }
            }
            TokenArt::Schluessel(Schluessel::For) if *self.naechstes() == TokenArt::Schluessel(Schluessel::Each) => {
                self.weiter();
                self.weiter();
                // FIA JEDE (nam, punkte) IN liste: Jedes Element ist ein Tupel und wird gleich zerlegt.
                let ziele = if self.aktuell().art == TokenArt::KlammerAuf { Some(self.zerleg_namen()?) } else { None };
                let name = match &ziele {
                    Some(_) => format!("#jedes{}:{}", pos.zeile, pos.spalte),
                    None => self.name("des Element")?.0,
                };
                self.erwarte_schluessel(Schluessel::In)?;
                let liste = self.ausdruck()?;
                self.erwarte_schluessel(Schluessel::Do)?;
                let mut rumpf = self.block()?;
                if let Some(ziele) = ziele {
                    let wert = Ausdruck::neu(AusdruckArt::Variable { name: name.clone(), id: 0 }, pos);
                    rumpf.insert(0, Anweisung { art: AnweisungArt::Zerlegen { ziele, neu: true, wert }, pos });
                }
                self.erwarte_end(pos, Schluessel::For)?;
                AnweisungArt::FiaJede { name, id: 0, liste, rumpf }
            }
            TokenArt::Schluessel(Schluessel::For) => {
                self.weiter();
                let (name, _) = self.name("de Zöhvariable")?;
                self.erwarte_schluessel(Schluessel::From)?;
                let von = self.ausdruck()?;
                self.erwarte_schluessel(Schluessel::To)?;
                let bis = self.ausdruck()?;
                let schritt = if self.nimm(Schluessel::Step) { Some(self.ausdruck()?) } else { None };
                self.erwarte_schluessel(Schluessel::Do)?;
                let rumpf = self.block()?;
                self.erwarte_end(pos, Schluessel::For)?;
                AnweisungArt::Fia { name, id: 0, von, bis, schritt, rumpf }
            }
            TokenArt::Schluessel(Schluessel::Break) => {
                self.weiter();
                self.erwarte_oida()?;
                AnweisungArt::HauOb
            }
            TokenArt::Schluessel(Schluessel::Continue) => {
                self.weiter();
                self.erwarte_oida()?;
                AnweisungArt::Weida
            }
            TokenArt::Schluessel(Schluessel::Return) => {
                self.weiter();
                let wert = if self.kann_ausdruck_anfangen() { Some(self.ausdruck()?) } else { None };
                self.erwarte_oida()?;
                AnweisungArt::GibZruck { wert }
            }
            TokenArt::Schluessel(Schluessel::Print) => {
                self.weiter();
                self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                let argumente = self.argumente()?;
                self.erwarte_oida()?;
                AnweisungArt::Schreib { argumente }
            }
            TokenArt::Schluessel(Schluessel::Expect) => {
                // ERWOAT(bedingung) OIDA
                self.weiter();
                self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                let von = self.aktuell().pos;
                let bedingung = self.ausdruck()?;
                let bis = self.aktuell().pos;
                self.erwarte(TokenArt::KlammerZu, "a ')'")?;
                self.erwarte_oida()?;
                AnweisungArt::Erwarte { bedingung, text: self.ausschnitt(von, bis) }
            }
            TokenArt::Schluessel(Schluessel::Try) => {
                self.weiter();
                return self.probier(pos);
            }
            // (a, b) = (b, a) OIDA: ein Tupel auf Ziele verteilen, die es schon gibt.
            TokenArt::KlammerAuf => {
                let anfang = self.i;
                if let Ok(Ausdruck { art: AusdruckArt::Tupel { teile }, .. }) = self.primaer()
                    && self.aktuell().art == TokenArt::Gleich
                {
                    self.weiter();
                    let wert = self.ausdruck()?;
                    self.erwarte_oida()?;
                    return Ok(Anweisung { art: AnweisungArt::Zerlegen { ziele: teile, neu: false, wert }, pos });
                }
                // Sonst ein Ausdruck, der mit einer Klammer beginnt: (a + b).methode() OIDA
                self.i = anfang;
                let ausdruck = self.ausdruck()?;
                self.erwarte_oida()?;
                AnweisungArt::Ausdruck(ausdruck)
            }
            _ => {
                // Zuweisung? Dann steht vorne ein Ziel (x, p.x, liste[i], SÖWA.x) und danach = oder +=.
                if matches!(token.art, TokenArt::Name(_) | TokenArt::Schluessel(Schluessel::This)) {
                    let anfang = self.i;
                    if let Ok(ziel) = self.primaer() {
                        let op = match &self.aktuell().art {
                            TokenArt::Gleich => Some(None),
                            anderes => rechen_zuweisung(anderes).map(Some),
                        };
                        if let Some(op) = op {
                            self.weiter();
                            let wert = self.ausdruck()?;
                            self.erwarte_oida()?;
                            return Ok(Anweisung { art: AnweisungArt::Zuweisung { ziel, op, wert }, pos });
                        }
                    }
                    // Doch keine Zuweisung: von vorne als Ausdruck lesen.
                    self.i = anfang;
                }
                // "IF x > 3 THEN": gleich sagen, wie es richtig heißt.
                if *self.naechstes() != TokenArt::KlammerAuf {
                    if let Some(fehler) = self.englisch() {
                        return Err(fehler);
                    }
                }
                let ausdruck = self.ausdruck()?;
                self.erwarte_oida()?;
                AnweisungArt::Ausdruck(ausdruck)
            }
        };
        Ok(Anweisung { art, pos })
    }

    /// Das WENN selbst ist schon gelesen.
    fn wenn(&mut self, pos: Position) -> Result<Anweisung, Fehler> {
        let bedingung = self.ausdruck()?;
        self.erwarte_schluessel(Schluessel::Then)?;
        let dann = self.block()?;
        let mut sunst = Vec::new();
        let sunst_zeile = self.aktuell().pos.zeile;
        if self.nimm(Schluessel::Else) {
            // Nur in derselben Zeile ist es ein SUNST WENN. Ein WENN in der
            // nächsten Zeile ist eine eigene Anweisung im SUNST-Teil.
            if self.ist(Schluessel::If) && self.aktuell().pos.zeile == sunst_zeile {
                // SUNST WENN ...: gehört zum selben PASST SCHO.
                let innen_pos = self.weiter().pos;
                sunst.push(self.wenn(innen_pos)?);
                return Ok(Anweisung { art: AnweisungArt::Wenn { bedingung, dann, sunst }, pos });
            }
            sunst = self.block()?;
            if self.ist(Schluessel::Else) {
                return Err(Fehler::neu(
                    self.aktuell().pos,
                    format!(
                        "Zwa {} hintaranaund geht ned. Manst vielleicht {} {}?",
                        self.wort(Schluessel::Else),
                        self.wort(Schluessel::Else),
                        self.wort(Schluessel::If)
                    ),
                ));
            }
        }
        self.erwarte_end(pos, Schluessel::If)?;
        Ok(Anweisung { art: AnweisungArt::Wenn { bedingung, dann, sunst }, pos })
    }

    /// Das PROBIER am Anfang einer Anweisung ist schon gelesen. Zwei Formen:
    ///
    ///  - `PROBIER ausdruck OIDA`: Geht es schief, gibt die Funktion den Fehler weiter.
    ///  - `PROBIER [name =] ausdruck ... WONNS SCHIEFGEHT [fehler] ... PASST SCHO`
    fn probier(&mut self, pos: Position) -> Result<Anweisung, Fehler> {
        let mut name = None;
        if let TokenArt::Name(wort) = &self.aktuell().art
            && *self.naechstes() == TokenArt::Gleich
        {
            name = Some(wort.clone());
            self.weiter();
            self.weiter();
        }
        let wert = self.ausdruck()?;
        if self.ist(Schluessel::Oida) {
            if let Some(name) = name {
                return Err(Fehler::neu(
                    pos,
                    format!(
                        "Manst {} {name} = {} ... {}? Oda es fehlt da Block bis {}.",
                        self.wort(Schluessel::Declare),
                        self.wort(Schluessel::Try),
                        self.wort(Schluessel::Oida),
                        self.wort(Schluessel::Catch)
                    ),
                ));
            }
            self.weiter();
            let innen = Ausdruck::neu(AusdruckArt::Probier { innen: Box::new(wert) }, pos);
            return Ok(Anweisung { art: AnweisungArt::Ausdruck(innen), pos });
        }
        let dann = self.block()?;
        if !self.nimm(Schluessel::Catch) {
            return Err(Fehler::neu(
                pos,
                format!(
                    "Noch {} ghört entweda glei a {} (daun geht da {} weida) oda a Block mit {}.",
                    self.wort(Schluessel::Try),
                    self.wort(Schluessel::Oida),
                    self.wort(Schluessel::Error),
                    self.wort(Schluessel::Catch)
                ),
            ));
        }
        let mut fehler_name = None;
        if let TokenArt::Name(wort) = &self.aktuell().art {
            // Ein Name gleich hinter WONNS SCHIEFGEHT ist der Fehler, außer es beginnt damit schon die erste Anweisung.
            let anweisung_beginnt = matches!(
                self.naechstes(),
                TokenArt::Gleich
                    | TokenArt::KlammerAuf
                    | TokenArt::Punkt
                    | TokenArt::EckigAuf
                    | TokenArt::PlusGleich
                    | TokenArt::MinusGleich
                    | TokenArt::MalGleich
                    | TokenArt::DurchGleich
                    | TokenArt::ProzentGleich
            );
            if !anweisung_beginnt {
                fehler_name = Some(wort.clone());
                self.weiter();
            }
        }
        let sunst = self.block()?;
        self.erwarte_end(pos, Schluessel::Try)?;
        Ok(Anweisung {
            art: AnweisungArt::Probier { name, id: 0, wert, dann, fehler_name, fehler_id: 0, sunst },
            pos,
        })
    }

    /// Die Argumente bis zur schließenden Klammer; die öffnende ist schon gelesen.
    fn argumente(&mut self) -> Result<Vec<Ausdruck>, Fehler> {
        let mut argumente = Vec::new();
        if self.aktuell().art == TokenArt::KlammerZu {
            self.weiter();
            return Ok(argumente);
        }
        loop {
            // `foab: "rot"`: der Wert für den Parameter mit diesem Namen.
            if let TokenArt::Name(name) = &self.aktuell().art
                && *self.naechstes() == TokenArt::Doppelpunkt
            {
                let name = name.clone();
                let pos = self.weiter().pos;
                self.weiter();
                let wert = Box::new(self.ausdruck()?);
                argumente.push(Ausdruck::neu(AusdruckArt::Benannt { name, wert }, pos));
            } else {
                argumente.push(self.ausdruck()?);
            }
            if self.aktuell().art == TokenArt::Komma {
                self.weiter();
            } else {
                self.erwarte(TokenArt::KlammerZu, "a ',' oda a ')'")?;
                return Ok(argumente);
            }
        }
    }

    // --------------------------------------------------------- Ausdrücke

    /// `(a, b, _)` hinter `SOG AU` oder `FIA JEDE`: die Namen, auf die ein Tupel verteilt wird.
    /// Die öffnende Klammer steht noch da.
    fn zerleg_namen(&mut self) -> Result<Vec<Ausdruck>, Fehler> {
        self.erwarte(TokenArt::KlammerAuf, "a '('")?;
        let mut ziele = Vec::new();
        loop {
            let (name, pos) = self.name("de Variable")?;
            ziele.push(Ausdruck::neu(AusdruckArt::Variable { name, id: 0 }, pos));
            if self.aktuell().art == TokenArt::Komma {
                self.weiter();
            } else {
                break;
            }
        }
        self.erwarte(TokenArt::KlammerZu, "a ',' oda a ')'")?;
        if ziele.len() < 2 {
            return Err(Fehler::neu(ziele[0].pos, "A Tupel hot mindestens zwa Werte: (a, b). Fia an Wert loss de Klammer weg."));
        }
        Ok(ziele)
    }

    fn kann_typ_anfangen(&self) -> bool {
        self.typ_hier().is_some()
            || self.ist(Schluessel::List)
            || self.ist(Schluessel::Maybe)
            || self.ist(Schluessel::Null)
            || self.ist(Schluessel::Map)
            || (self.ist(Schluessel::Function) && *self.naechstes() == TokenArt::KlammerAuf)
            || matches!(self.aktuell().art, TokenArt::Name(_) | TokenArt::KlammerAuf)
    }

    fn kann_ausdruck_anfangen(&self) -> bool {
        match &self.aktuell().art {
            TokenArt::Name(_)
            | TokenArt::Zoi(_)
            | TokenArt::Kommazoi(_)
            | TokenArt::Text(_)
            | TokenArt::KlammerAuf
            | TokenArt::EckigAuf
            | TokenArt::Minus => true,
            TokenArt::Schluessel(s) => {
                matches!(
                    s,
                    Schluessel::True
                        | Schluessel::False
                        | Schluessel::Not
                        | Schluessel::Pi
                        | Schluessel::This
                        | Schluessel::Super
                        | Schluessel::Null
                        | Schluessel::Try
                        | Schluessel::Map
                        | Schluessel::Function
                        | Schluessel::Spawn
                        | Schluessel::Await
                )
                    || s.ist_funktion()
                    || self.typ_hier().is_some()
            }
            _ => false,
        }
    }

    fn ausdruck(&mut self) -> Result<Ausdruck, Fehler> {
        // PROBIER f(): steht ganz vorne und gilt für alles dahinter.
        if self.ist(Schluessel::Try) {
            let pos = self.weiter().pos;
            let innen = self.ausdruck()?;
            return Ok(Ausdruck::neu(AusdruckArt::Probier { innen: Box::new(innen) }, pos));
        }
        // ODA HOID bindet am schwächsten: a ODA b ODA HOID c ist (a ODA b) ODA HOID c.
        let mut links = self.oda()?;
        while self.ist(Schluessel::OrElse) {
            let pos = self.weiter().pos;
            let rechts = self.oda()?;
            links = Ausdruck::neu(AusdruckArt::OdaHoid { links: Box::new(links), rechts: Box::new(rechts) }, pos);
        }
        Ok(links)
    }

    fn oda(&mut self) -> Result<Ausdruck, Fehler> {
        let mut links = self.und()?;
        while self.ist(Schluessel::Or) {
            let pos = self.weiter().pos;
            let rechts = self.und()?;
            links = binaer(BinaerOp::Oda, links, rechts, pos);
        }
        Ok(links)
    }

    fn und(&mut self) -> Result<Ausdruck, Fehler> {
        let mut links = self.ned()?;
        while self.ist(Schluessel::And) {
            let pos = self.weiter().pos;
            let rechts = self.ned()?;
            links = binaer(BinaerOp::Und, links, rechts, pos);
        }
        Ok(links)
    }

    fn ned(&mut self) -> Result<Ausdruck, Fehler> {
        if self.ist(Schluessel::Not) {
            let pos = self.weiter().pos;
            let innen = self.ned()?;
            return Ok(Ausdruck::neu(AusdruckArt::Unaer { op: UnaerOp::Ned, innen: Box::new(innen) }, pos));
        }
        self.vergleich()
    }

    fn vergleichs_op(&self) -> Option<BinaerOp> {
        Some(match self.aktuell().art {
            TokenArt::Gleich | TokenArt::GleichGleich => BinaerOp::Gleich,
            TokenArt::Ungleich => BinaerOp::Ungleich,
            TokenArt::Kleiner => BinaerOp::Kleiner,
            TokenArt::KleinerGleich => BinaerOp::KleinerGleich,
            TokenArt::Groesser => BinaerOp::Groesser,
            TokenArt::GroesserGleich => BinaerOp::GroesserGleich,
            _ => return None,
        })
    }

    fn vergleich(&mut self) -> Result<Ausdruck, Fehler> {
        let links = self.summe()?;
        let Some(op) = self.vergleichs_op() else { return Ok(links) };
        let pos = self.weiter().pos;
        let rechts = self.summe()?;
        if self.vergleichs_op().is_some() {
            return Err(Fehler::neu(
                self.aktuell().pos,
                format!(
                    "Vergleiche kaunst ned aneinaundahängen. Schreib {} dazwischn.",
                    self.wort(Schluessel::And)
                ),
            ));
        }
        Ok(binaer(op, links, rechts, pos))
    }

    fn summe(&mut self) -> Result<Ausdruck, Fehler> {
        let mut links = self.produkt()?;
        loop {
            let op = match self.aktuell().art {
                TokenArt::Plus => BinaerOp::Plus,
                TokenArt::Minus => BinaerOp::Minus,
                _ => return Ok(links),
            };
            let pos = self.weiter().pos;
            let rechts = self.produkt()?;
            links = binaer(op, links, rechts, pos);
        }
    }

    fn produkt(&mut self) -> Result<Ausdruck, Fehler> {
        let mut links = self.unaer()?;
        loop {
            let op = match self.aktuell().art {
                TokenArt::Mal => BinaerOp::Mal,
                TokenArt::Durch => BinaerOp::Durch,
                TokenArt::Prozent => BinaerOp::Rest,
                _ => return Ok(links),
            };
            let pos = self.weiter().pos;
            let rechts = self.unaer()?;
            links = binaer(op, links, rechts, pos);
        }
    }

    fn unaer(&mut self) -> Result<Ausdruck, Fehler> {
        if self.aktuell().art == TokenArt::Minus {
            let pos = self.weiter().pos;
            let innen = self.unaer()?;
            return Ok(Ausdruck::neu(AusdruckArt::Unaer { op: UnaerOp::Minus, innen: Box::new(innen) }, pos));
        }
        // NEBNBEI f(a, b): Die Funktion läuft in einem eigenen Thread; der Wert ist die Aufgabe.
        if self.ist(Schluessel::Spawn) {
            let pos = self.weiter().pos;
            let aufruf = self.primaer()?;
            return Ok(Ausdruck::neu(AusdruckArt::Nebenbei { aufruf: Box::new(aufruf) }, pos));
        }
        // WOAT AUF aufgab: was die Funktion zurückgegeben hat. Bindet wie ein Minus davor:
        // WOAT AUF a + WOAT AUF b zählt die zwei Ergebnisse zusammen.
        if self.ist(Schluessel::Await) {
            let pos = self.weiter().pos;
            let aufgabe = self.unaer()?;
            return Ok(Ausdruck::neu(AusdruckArt::WartAuf { aufgabe: Box::new(aufgabe) }, pos));
        }
        self.primaer()
    }

    /// Ein Wert und was direkt daran hängt: Felder (`.x`) und Stellen (`[i]`).
    fn primaer(&mut self) -> Result<Ausdruck, Fehler> {
        let mut ausdruck = self.atom()?;
        loop {
            match self.aktuell().art {
                TokenArt::Punkt => {
                    self.weiter();
                    // tupel.0, tupel.1: der Wert an dieser Stelle
                    if let TokenArt::Zoi(stelle) = self.aktuell().art {
                        let pos = self.weiter().pos;
                        ausdruck = Ausdruck::neu(AusdruckArt::Feld { objekt: Box::new(ausdruck), name: stelle.to_string(), nummer: 0 }, pos);
                        continue;
                    }
                    let (name, pos) = self.name("des Föd oda de Methode")?;
                    let objekt = Box::new(ausdruck);
                    ausdruck = if self.aktuell().art == TokenArt::KlammerAuf {
                        // objekt.name(...): eine Methode
                        self.weiter();
                        let argumente = self.argumente()?;
                        Ausdruck::neu(AusdruckArt::Methode { objekt, name, argumente, nummer: 0 }, pos)
                    } else {
                        Ausdruck::neu(AusdruckArt::Feld { objekt, name, nummer: 0 }, pos)
                    };
                }
                TokenArt::EckigAuf => {
                    let pos = self.weiter().pos;
                    let index = self.ausdruck()?;
                    self.erwarte(TokenArt::EckigZu, "a ']'")?;
                    ausdruck = Ausdruck::neu(
                        AusdruckArt::Stelle { liste: Box::new(ausdruck), index: Box::new(index) },
                        pos,
                    );
                }
                // wert(...): Was vorne steht, ist eine Funktion als Wert, etwa liste[0](x) oder mach()(x).
                TokenArt::KlammerAuf => {
                    let pos = self.weiter().pos;
                    let argumente = self.argumente()?;
                    ausdruck = Ausdruck::neu(AusdruckArt::WertAufruf { funktion: Box::new(ausdruck), argumente }, pos);
                }
                // objekt OIS Klasse: das Objekt als diese Klasse, oder NIX, wenn es keines davon ist.
                TokenArt::Schluessel(Schluessel::As) => {
                    let pos = self.weiter().pos;
                    let angabe = self.typ_kern()?;
                    ausdruck = Ausdruck::neu(AusdruckArt::Als { objekt: Box::new(ausdruck), angabe, klasse: 0 }, pos);
                }
                // objekt IS A Klasse: dasselbe als Frage, also (objekt OIS Klasse) != NIX.
                TokenArt::Schluessel(Schluessel::Is) => {
                    let pos = self.weiter().pos;
                    let angabe = self.typ_kern()?;
                    // fehla IS A DateiFehla.NED_DO: Hinter dem Typ steht noch ein Wert der Aufzählung.
                    if self.aktuell().art == TokenArt::Punkt {
                        if let TokenArt::Name(wert) = self.naechstes().clone() {
                            self.weiter();
                            self.weiter();
                            ausdruck = Ausdruck::neu(
                                AusdruckArt::FehlerIst { fehler: Box::new(ausdruck), angabe, wert, aufzaehlung: 0, nummer: 0 },
                                pos,
                            );
                            continue;
                        }
                    }
                    let als = Ausdruck::neu(AusdruckArt::Als { objekt: Box::new(ausdruck), angabe, klasse: 0 }, pos);
                    ausdruck = Ausdruck::neu(
                        AusdruckArt::Binaer {
                            op: BinaerOp::Ungleich,
                            links: Box::new(als),
                            rechts: Box::new(Ausdruck::neu(AusdruckArt::Nix, pos)),
                        },
                        pos,
                    );
                }
                _ => return Ok(ausdruck),
            }
        }
    }

    fn atom(&mut self) -> Result<Ausdruck, Fehler> {
        let token = self.aktuell().clone();
        let pos = token.pos;
        let art = match token.art {
            TokenArt::Zoi(wert) => {
                self.weiter();
                AusdruckArt::Zoi(wert)
            }
            TokenArt::Kommazoi(wert) => {
                self.weiter();
                AusdruckArt::Kommazoi(wert)
            }
            TokenArt::Text(inhalt) => {
                self.weiter();
                AusdruckArt::Text(inhalt)
            }
            TokenArt::Schluessel(Schluessel::True) => {
                self.weiter();
                AusdruckArt::Jona(true)
            }
            TokenArt::Schluessel(Schluessel::False) => {
                self.weiter();
                AusdruckArt::Jona(false)
            }
            TokenArt::Schluessel(Schluessel::Pi) => {
                self.weiter();
                AusdruckArt::Kommazoi(std::f64::consts::PI)
            }
            TokenArt::Schluessel(Schluessel::This) => {
                self.weiter();
                AusdruckArt::Selbst { id: 0 }
            }
            TokenArt::Schluessel(Schluessel::Super) => {
                // DE OIDN.name(...): die Fassung der Elternklasse
                self.weiter();
                self.erwarte(TokenArt::Punkt, "a '.'")?;
                let (name, name_pos) = self.name("de Methode")?;
                self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                let argumente = self.argumente()?;
                return Ok(Ausdruck::neu(AusdruckArt::ElternAufruf { name, argumente, klasse: 0 }, name_pos));
            }
            // AUS JSON VON Punkt(text): der Typ steht dabei, in der Klammer der Text.
            TokenArt::Schluessel(Schluessel::FromJson) => {
                self.weiter();
                self.erwarte_schluessel(Schluessel::From)?;
                let angabe = self.typ_kern()?;
                self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                let text = self.ausdruck()?;
                self.erwarte(TokenArt::KlammerZu, "a ')'")?;
                AusdruckArt::AusJson { angabe, text: Box::new(text) }
            }
            TokenArt::Schluessel(s) if eingebaut(s).is_some() => {
                // Der Lexer lässt so ein Wort nur durch, wenn die Klammer folgt.
                self.weiter();
                self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                AusdruckArt::Eingebaut { funktion: eingebaut(s).unwrap(), argumente: self.argumente()? }
            }
            TokenArt::Schluessel(Schluessel::Null) => {
                self.weiter();
                AusdruckArt::Nix
            }
            TokenArt::Schluessel(Schluessel::Function) if *self.naechstes() == TokenArt::KlammerAuf => {
                self.weiter();
                self.weiter();
                return self.lambda(pos);
            }
            // Stapel VON ZOI(...), VAZEICHNIS VON KETTN UND ZOI(): ein neuer Wert, der Typ steht dabei.
            TokenArt::Schluessel(Schluessel::Map) => {
                let angabe = self.typ_kern()?;
                self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                AusdruckArt::Erzeug { angabe, argumente: self.argumente()? }
            }
            TokenArt::Name(_) if *self.naechstes() == TokenArt::Schluessel(Schluessel::From) => {
                let angabe = self.typ_kern()?;
                self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                AusdruckArt::Erzeug { angabe, argumente: self.argumente()? }
            }
            TokenArt::Name(name) => {
                self.weiter();
                if self.aktuell().art == TokenArt::KlammerAuf {
                    self.weiter();
                    AusdruckArt::Aufruf { name, argumente: self.argumente()? }
                } else {
                    AusdruckArt::Variable { name, id: 0 }
                }
            }
            TokenArt::KlammerAuf => {
                self.weiter();
                let innen = self.ausdruck()?;
                // (a, b): ein Tupel
                if self.aktuell().art == TokenArt::Komma {
                    let mut teile = vec![innen];
                    while self.aktuell().art == TokenArt::Komma {
                        self.weiter();
                        teile.push(self.ausdruck()?);
                    }
                    self.erwarte(TokenArt::KlammerZu, "a ',' oda a ')'")?;
                    return Ok(Ausdruck::neu(AusdruckArt::Tupel { teile }, pos));
                }
                self.erwarte(TokenArt::KlammerZu, "a ')'")?;
                return Ok(innen);
            }
            TokenArt::EckigAuf => {
                // [a, b, c]: eine neue Liste
                self.weiter();
                let mut elemente = Vec::new();
                if self.aktuell().art != TokenArt::EckigZu {
                    loop {
                        elemente.push(self.ausdruck()?);
                        if self.aktuell().art == TokenArt::Komma {
                            self.weiter();
                        } else {
                            break;
                        }
                    }
                }
                self.erwarte(TokenArt::EckigZu, "a ',' oda a ']'")?;
                AusdruckArt::ListenWert { elemente }
            }
            _ => {
                if let Some(ziel) = self.typ_hier() {
                    // ZOI(x), KETTN(x) ...: Umwandlung
                    self.weiter();
                    self.erwarte(TokenArt::KlammerAuf, "a '('")?;
                    let innen = self.ausdruck()?;
                    // FEHLA(meldung, art): ein Fehler mit einer Art.
                    if ziel == Typ::Fehla && self.aktuell().art == TokenArt::Komma {
                        self.weiter();
                        let art = self.ausdruck()?;
                        self.erwarte(TokenArt::KlammerZu, "a ')'")?;
                        return Ok(Ausdruck::neu(AusdruckArt::FehlerMitArt { meldung: Box::new(innen), art: Box::new(art) }, pos));
                    }
                    self.erwarte(TokenArt::KlammerZu, "a ')'")?;
                    AusdruckArt::Umwandlung { ziel, innen: Box::new(innen) }
                } else if self.ist(Schluessel::Try) {
                    return Err(Fehler::neu(
                        pos,
                        format!(
                            "{p} muass gaunz vuan stehn, zum Beispü: {} x = {p} f() {}",
                            self.wort(Schluessel::Declare),
                            self.wort(Schluessel::Oida),
                            p = self.wort(Schluessel::Try)
                        ),
                    ));
                } else {
                    return Err(self.unerwartet("a Wert"));
                }
            }
        };
        Ok(Ausdruck::neu(art, pos))
    }
}

/// Bei den vier einfachen Typen steht der Typ schon beim Lesen fest. Strukturen
/// und Listen löst erst die Typprüfung auf.
fn einfacher_typ(angabe: &TypAngabe) -> Typ {
    match angabe {
        TypAngabe::Einfach(typ) => *typ,
        _ => Typ::Nix,
    }
}

/// `+=` und Verwandte: welche Rechnung dahintersteckt.
fn rechen_zuweisung(token: &TokenArt) -> Option<BinaerOp> {
    Some(match token {
        TokenArt::PlusGleich => BinaerOp::Plus,
        TokenArt::MinusGleich => BinaerOp::Minus,
        TokenArt::MalGleich => BinaerOp::Mal,
        TokenArt::DurchGleich => BinaerOp::Durch,
        TokenArt::ProzentGleich => BinaerOp::Rest,
        _ => return None,
    })
}

/// Welche eingebaute Funktion zu einem Wort gehört.
fn eingebaut(schluessel: Schluessel) -> Option<Eingebaut> {
    Some(match schluessel {
        Schluessel::Read => Eingebaut::Lies,
        Schluessel::Length => Eingebaut::Laenge,
        Schluessel::Substring => Eingebaut::Stueck,
        Schluessel::Find => Eingebaut::Suche,
        Schluessel::Upper => Eingebaut::Gross,
        Schluessel::Lower => Eingebaut::Klein,
        Schluessel::Trim => Eingebaut::Stutz,
        Schluessel::Replace => Eingebaut::Ersetz,
        Schluessel::Sqrt => Eingebaut::Wurzel,
        Schluessel::Pow => Eingebaut::Hoch,
        Schluessel::Abs => Eingebaut::Betrag,
        Schluessel::Min => Eingebaut::Min,
        Schluessel::Max => Eingebaut::Max,
        Schluessel::Sin => Eingebaut::Sinus,
        Schluessel::Cos => Eingebaut::Kosinus,
        Schluessel::Atan2 => Eingebaut::Winkel,
        Schluessel::Exp => Eingebaut::Exp,
        Schluessel::Floor => Eingebaut::Abrunden,
        Schluessel::Ceil => Eingebaut::Aufrunden,
        Schluessel::Round => Eingebaut::Runden,
        Schluessel::Random => Eingebaut::Zufall,
        Schluessel::Seed => Eingebaut::Samen,
        Schluessel::Add => Eingebaut::Dazu,
        Schluessel::Remove => Eingebaut::Raus,
        Schluessel::ParseInt => Eingebaut::ZoiAus,
        Schluessel::ParseFloat => Eingebaut::KommazoiAus,
        Schluessel::Fixed => Eingebaut::AufStellen,
        Schluessel::ToJson => Eingebaut::AlsJson,
        Schluessel::ToJsonPretty => Eingebaut::AlsJsonSchoen,
        _ => return None,
    })
}

fn binaer(op: BinaerOp, links: Ausdruck, rechts: Ausdruck, pos: Position) -> Ausdruck {
    Ausdruck::neu(AusdruckArt::Binaer { op, links: Box::new(links), rechts: Box::new(rechts) }, pos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::zerlegen;

    fn parse(quelltext: &str) -> Programm {
        let wb = Woerterbuch::eingebaut();
        parsen(zerlegen(quelltext, &wb).unwrap(), &wb).unwrap()
    }

    fn fehler(quelltext: &str) -> Fehler {
        let wb = Woerterbuch::eingebaut();
        parsen(zerlegen(quelltext, &wb).unwrap(), &wb).unwrap_err()
    }

    /// Schreibt einen Ausdruck voll geklammert hin, damit man die Rangfolge sieht.
    fn klammern(a: &Ausdruck) -> String {
        match &a.art {
            AusdruckArt::Zoi(z) => z.to_string(),
            AusdruckArt::Kommazoi(k) => format!("{k:?}"),
            AusdruckArt::Jona(j) => j.to_string(),
            AusdruckArt::Text(t) => format!("{t:?}"),
            AusdruckArt::Variable { name, .. } => name.clone(),
            AusdruckArt::Unaer { op, innen } => {
                format!("({}{})", if *op == UnaerOp::Minus { "-" } else { "NED " }, klammern(innen))
            }
            AusdruckArt::Binaer { op, links, rechts } => {
                format!("({} {} {})", klammern(links), op.zeichen(), klammern(rechts))
            }
            AusdruckArt::Aufruf { name, argumente } => {
                format!("{name}({})", argumente.iter().map(klammern).collect::<Vec<_>>().join(", "))
            }
            AusdruckArt::Eingebaut { funktion, argumente } => {
                format!("{funktion:?}({})", argumente.iter().map(klammern).collect::<Vec<_>>().join(", "))
            }
            AusdruckArt::Umwandlung { ziel, innen } => format!("{ziel:?}({})", klammern(innen)),
            AusdruckArt::Feld { objekt, name, .. } => format!("{}.{name}", klammern(objekt)),
            AusdruckArt::Stelle { liste, index } => format!("{}[{}]", klammern(liste), klammern(index)),
            AusdruckArt::ListenWert { elemente } => {
                format!("[{}]", elemente.iter().map(klammern).collect::<Vec<_>>().join(", "))
            }
            AusdruckArt::Selbst { .. } => "SÖWA".to_string(),
            AusdruckArt::Methode { objekt, name, argumente, .. } => format!(
                "{}.{name}({})",
                klammern(objekt),
                argumente.iter().map(klammern).collect::<Vec<_>>().join(", ")
            ),
            AusdruckArt::ElternAufruf { name, argumente, .. } => {
                format!("OIDN.{name}({})", argumente.iter().map(klammern).collect::<Vec<_>>().join(", "))
            }
            AusdruckArt::Nix => "NIX".to_string(),
            AusdruckArt::Lambda { funktion, kurz: true, .. } => {
                let AnweisungArt::GibZruck { wert: Some(wert) } = &funktion.rumpf[0].art else { panic!() };
                let namen: Vec<&str> = funktion.parameter.iter().map(|p| p.name.as_str()).collect();
                format!("FUNKTIAUN({}) => {}", namen.join(", "), klammern(wert))
            }
            AusdruckArt::Lambda { funktion, .. } => {
                let namen: Vec<&str> = funktion.parameter.iter().map(|p| p.name.as_str()).collect();
                format!("FUNKTIAUN({}) [{} Anweisungen]", namen.join(", "), funktion.rumpf.len())
            }
            AusdruckArt::WertAufruf { funktion, argumente } => {
                let argumente: Vec<String> = argumente.iter().map(klammern).collect();
                format!("{}({})", klammern(funktion), argumente.join(", "))
            }
            AusdruckArt::AusJson { angabe, text } => format!("AUS JSON VON {angabe:?}({})", klammern(text)),
            AusdruckArt::Als { objekt, angabe, .. } => match angabe {
                TypAngabe::Name { name, .. } => format!("({} OIS {name})", klammern(objekt)),
                _ => format!("({} OIS ?)", klammern(objekt)),
            },
            AusdruckArt::Erzeug { argumente, .. } => {
                let argumente: Vec<String> = argumente.iter().map(klammern).collect();
                format!("NEU({})", argumente.join(", "))
            }
            AusdruckArt::FunktionsWert { .. } => unreachable!("entsteht erst in der Typprüfung"),
            AusdruckArt::SchwachLesen { .. } => unreachable!("entsteht erst in der Typprüfung"),
            AusdruckArt::FehlerMitArt { meldung, art } => format!("FEHLA({}, {})", klammern(meldung), klammern(art)),
            AusdruckArt::FehlerIst { fehler, wert, .. } => format!("({} IS A ?.{wert})", klammern(fehler)),
            AusdruckArt::OdaHoid { links, rechts } => format!("({} ODA HOID {})", klammern(links), klammern(rechts)),
            AusdruckArt::Probier { innen } => format!("PROBIER {}", klammern(innen)),
            AusdruckArt::Nebenbei { aufruf } => format!("NEBNBEI {}", klammern(aufruf)),
            AusdruckArt::WartAuf { aufgabe } => format!("WOAT AUF {}", klammern(aufgabe)),
            AusdruckArt::Benannt { name, wert } => format!("{name}: {}", klammern(wert)),
            AusdruckArt::Vorgabe { wert, .. } => klammern(wert),
            AusdruckArt::Tupel { teile } => format!("({})", teile.iter().map(klammern).collect::<Vec<_>>().join(", ")),
            AusdruckArt::Bau { .. }
            | AusdruckArt::Neu { .. }
            | AusdruckArt::IstNix { .. }
            | AusdruckArt::Sicher { .. } => unreachable!("entsteht erst in der Typprüfung"),
        }
    }

    fn ausdruck(quelltext: &str) -> String {
        let programm = parse(&format!("x = {quelltext} OIDA"));
        match &programm.haupt[0].art {
            AnweisungArt::Zuweisung { wert, op: None, .. } => klammern(wert),
            anderes => panic!("keine Zuweisung: {anderes:?}"),
        }
    }

    #[test]
    fn rangfolge() {
        assert_eq!(ausdruck("1 + 2 * 3"), "(1 + (2 * 3))");
        assert_eq!(ausdruck("(1 + 2) * 3"), "((1 + 2) * 3)");
        assert_eq!(ausdruck("10 - 4 - 3"), "((10 - 4) - 3)");
        assert_eq!(ausdruck("-a * b"), "((-a) * b)");
        assert_eq!(ausdruck("a < b UND NED c ODA d"), "(((a < b) UND (NED c)) ODA d)");
        assert_eq!(ausdruck("a % 3 = 0"), "((a % 3) == 0)");
        assert_eq!(ausdruck("a <> b"), "(a != b)");
    }

    #[test]
    fn aufruf_und_umwandlung() {
        assert_eq!(ausdruck("f(1, g(), \"a\")"), "f(1, g(), \"a\")");
        assert_eq!(ausdruck("KETTN(3) + ZOI(2.5)"), "(Kettn(3) + Zoi(2.5))");
        assert_eq!(ausdruck("WOAHR ODA STIMMT NED"), "(true ODA false)");
    }

    #[test]
    fn feste_werte() {
        let p = parse("FIX A = 3 OIDA FIX B KOMMAZOI = A * 2 OIDA SCHREIB(B) OIDA");
        assert_eq!(p.konstanten.len(), 2);
        assert_eq!(p.konstanten[0].name, "A");
        assert!(matches!(p.konstanten[1].angabe, Some(TypAngabe::Einfach(Typ::Kommazoi))));
        assert_eq!(klammern(&p.konstanten[1].wert), "(A * 2)");
        assert_eq!(p.haupt.len(), 1);
        let f = fehler("WENN WOAHR DAUN FIX A = 3 OIDA PASST SCHO");
        assert_eq!(f.meldung, "FIX ghört gaunz noch außn und güt daun überoi. Do herin nimmst SOG AU.");
    }

    #[test]
    fn deklaration_mit_und_ohne_typ() {
        let p = parse("SOG AU a = 1 OIDA SOG AU b KOMMAZOI = 2 OIDA");
        assert!(matches!(&p.haupt[0].art, AnweisungArt::Deklaration { name, angabe: None, .. } if name == "a"));
        assert!(matches!(
            &p.haupt[1].art,
            AnweisungArt::Deklaration { name, angabe: Some(TypAngabe::Einfach(Typ::Kommazoi)), .. } if name == "b"
        ));
    }

    #[test]
    fn wenn_sunst_wenn() {
        let p = parse(
            "WENN a DAUN SCHREIB(1) OIDA SUNST WENN b DAUN SCHREIB(2) OIDA SUNST SCHREIB(3) OIDA PASST SCHO",
        );
        assert_eq!(p.haupt.len(), 1);
        let AnweisungArt::Wenn { dann, sunst, .. } = &p.haupt[0].art else { panic!() };
        assert_eq!(dann.len(), 1);
        assert_eq!(sunst.len(), 1);
        let AnweisungArt::Wenn { dann, sunst, .. } = &sunst[0].art else { panic!() };
        assert_eq!((dann.len(), sunst.len()), (1, 1));
    }

    #[test]
    fn sunst_und_wenn_in_der_naechsten_zeile() {
        // Das WENN steht in einer eigenen Zeile: Es ist eine Anweisung im SUNST-Teil
        // mit eigenem PASST SCHO, und danach kann noch etwas kommen.
        let p = parse("WENN a DAUN
SCHREIB(1) OIDA
SUNST
WENN b DAUN
SCHREIB(2) OIDA
PASST SCHO
SCHREIB(3) OIDA
PASST SCHO");
        assert_eq!(p.haupt.len(), 1);
        let AnweisungArt::Wenn { sunst, .. } = &p.haupt[0].art else { panic!() };
        assert_eq!(sunst.len(), 2);
        assert!(matches!(&sunst[0].art, AnweisungArt::Wenn { sunst, .. } if sunst.is_empty()));
    }

    #[test]
    fn schleife() {
        let p = parse("SOLONG i < 10 TUA i = i + 1 OIDA PASST SCHO OIDA");
        let AnweisungArt::Solong { rumpf, .. } = &p.haupt[0].art else { panic!() };
        assert!(matches!(&rumpf[0].art, AnweisungArt::Zuweisung { ziel, .. } if klammern(ziel) == "i"));
    }

    #[test]
    fn zaehlschleife() {
        let p = parse("FIA i VON 1 BIS n - 1 SCHRITT 2 TUA SCHREIB(i) OIDA PASST SCHO");
        let AnweisungArt::Fia { name, von, bis, schritt, rumpf, .. } = &p.haupt[0].art else { panic!() };
        assert_eq!(name, "i");
        assert_eq!(klammern(von), "1");
        assert_eq!(klammern(bis), "(n - 1)");
        assert_eq!(klammern(schritt.as_ref().unwrap()), "2");
        assert_eq!(rumpf.len(), 1);

        let p = parse("FIA i VON 0 BIS 9 TUA PASST SCHO OIDA");
        assert!(matches!(&p.haupt[0].art, AnweisungArt::Fia { schritt: None, .. }));
    }

    #[test]
    fn schleife_verlassen() {
        let p = parse("SOLONG WOAHR TUA WEIDA OIDA HAU OB OIDA PASST SCHO");
        let AnweisungArt::Solong { rumpf, .. } = &p.haupt[0].art else { panic!() };
        assert!(matches!(rumpf[0].art, AnweisungArt::Weida));
        assert!(matches!(rumpf[1].art, AnweisungArt::HauOb));
    }

    #[test]
    fn rechnen_und_zuweisen() {
        let p = parse("x += 2 * y OIDA x %= 3 OIDA");
        let AnweisungArt::Zuweisung { ziel, op, wert } = &p.haupt[0].art else { panic!() };
        assert_eq!((klammern(ziel), *op, klammern(wert)), ("x".to_string(), Some(BinaerOp::Plus), "(2 * y)".to_string()));
        let AnweisungArt::Zuweisung { op, wert, .. } = &p.haupt[1].art else { panic!() };
        assert_eq!((*op, klammern(wert)), (Some(BinaerOp::Rest), "3".to_string()));
    }

    #[test]
    fn eingebaute_funktionen() {
        assert_eq!(ausdruck("LÄNGN(s) + WURZL(2.0)"), "(Laenge(s) + Wurzel(2.0))");
        assert_eq!(ausdruck("STICKL(LIES(), 0, 3)"), "Stueck(Lies(), 0, 3)");
        assert_eq!(ausdruck("2 * PI"), format!("(2 * {:?})", std::f64::consts::PI));
        // Ohne Klammer ist es ein normaler Name.
        assert_eq!(ausdruck("winkl + hoch"), "(winkl + hoch)");
    }

    #[test]
    fn struktur_mit_feldern() {
        let p = parse("STRUKTUR Gegner\n  pos Punkt\n  lebn KOMMAZOI OIDA\n  beute LISTN VON LISTN VON ZOI\nPASST SCHO");
        let s = &p.strukturen[0];
        assert_eq!(s.name, "Gegner");
        assert_eq!(s.felder.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["pos", "lebn", "beute"]);
        assert!(matches!(&s.felder[0].angabe, TypAngabe::Name { name, .. } if name == "Punkt"));
        assert_eq!(s.felder[1].angabe, TypAngabe::Einfach(Typ::Kommazoi));
        assert_eq!(
            s.felder[2].angabe,
            TypAngabe::Liste(Box::new(TypAngabe::Liste(Box::new(TypAngabe::Einfach(Typ::Zoi)))))
        );
    }

    #[test]
    fn felder_stellen_und_listen() {
        assert_eq!(ausdruck("a.b.c + liste[i + 1].x"), "(a.b.c + liste[(i + 1)].x)");
        assert_eq!(ausdruck("[1, 2 * 3, f(x)][0]"), "[1, (2 * 3), f(x)][0]");
        assert_eq!(ausdruck("[]"), "[]");
        assert_eq!(ausdruck("Punkt(1, 2).x"), "Punkt(1, 2).x");
        assert_eq!(ausdruck("-p.x"), "(-p.x)");
    }

    #[test]
    fn zuweisung_an_feld_und_stelle() {
        let p = parse("p.x = 1 OIDA liste[i].pos.y += 2 OIDA liste[0] = [] OIDA");
        let ziele: Vec<String> = p
            .haupt
            .iter()
            .map(|a| match &a.art {
                AnweisungArt::Zuweisung { ziel, .. } => klammern(ziel),
                anderes => panic!("keine Zuweisung: {anderes:?}"),
            })
            .collect();
        assert_eq!(ziele, vec!["p.x", "liste[i].pos.y", "liste[0]"]);
        // Ein Vergleich am Anfang bleibt ein Vergleich.
        let p = parse("f(x) == 1 OIDA");
        assert!(matches!(&p.haupt[0].art, AnweisungArt::Ausdruck(_)));
    }

    #[test]
    fn typen_bei_variablen_und_funktionen() {
        let p = parse(
            "SOG AU xs LISTN VON Punkt = [] OIDA\nFUNKTIAUN f(p Punkt, xs LISTN VON ZOI) GIBT ZRUCK LISTN VON Punkt\nPASST SCHO",
        );
        let AnweisungArt::Deklaration { angabe: Some(TypAngabe::Liste(innen)), .. } = &p.haupt[0].art else { panic!() };
        assert!(matches!(&**innen, TypAngabe::Name { name, .. } if name == "Punkt"));
        let f = &p.funktionen[0];
        assert!(matches!(&f.parameter[0].angabe, TypAngabe::Name { .. }));
        assert_eq!(f.parameter[1].angabe, TypAngabe::Liste(Box::new(TypAngabe::Einfach(Typ::Zoi))));
        assert!(matches!(&f.rueckgabe_angabe, Some(TypAngabe::Liste(_))));
    }

    #[test]
    fn fia_jede() {
        let p = parse("FIA JEDE g IN gegner TUA SCHREIB(g) OIDA PASST SCHO");
        let AnweisungArt::FiaJede { name, liste, rumpf, .. } = &p.haupt[0].art else { panic!() };
        assert_eq!((name.as_str(), klammern(liste), rumpf.len()), ("g", "gegner".to_string(), 1));
        assert_eq!(fehler("FIA JEDE g gegner TUA PASST SCHO").meldung, "Do ghört IN her, ned 'gegner'.");
    }

    #[test]
    fn klasse_mit_feldern_und_methoden() {
        let p = parse(
            "KLASSE Gegner ERBT VON Wesen\n  staerke ZOI\n  lebn ZOI = 100 OIDA\n  beute LISTN VON KETTN = []\n\
             \n  FUNKTIAUN treffer(schaden ZOI) GIBT ZRUCK JONA\n    SÖWA.lebn -= schaden OIDA\n    GIB ZRUCK SÖWA.lebn <= 0 OIDA\n  PASST SCHO\n\
             \n  FUNKTIAUN beweg()\n    DE OIDN.beweg() OIDA\n  PASST SCHO\nPASST SCHO",
        );
        let k = &p.klassen[0];
        assert_eq!(k.name, "Gegner");
        assert_eq!(k.eltern.as_ref().map(|(n, _)| n.as_str()), Some("Wesen"));
        assert_eq!(k.felder.iter().map(|f| (f.name.as_str(), f.standard.is_some())).collect::<Vec<_>>(), vec![
            ("staerke", false),
            ("lebn", true),
            ("beute", true)
        ]);
        assert_eq!(k.methoden.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["treffer", "beweg"]);
        let AnweisungArt::Zuweisung { ziel, op: Some(BinaerOp::Minus), .. } = &k.methoden[0].rumpf[0].art else { panic!() };
        assert_eq!(klammern(ziel), "SÖWA.lebn");
        let AnweisungArt::Ausdruck(a) = &k.methoden[1].rumpf[0].art else { panic!() };
        assert_eq!(klammern(a), "OIDN.beweg()");
    }

    #[test]
    fn methoden_aufrufen() {
        assert_eq!(ausdruck("g.treffer(10) UND liste[0].pos.laenge() > 1"), "(g.treffer(10) UND (liste[0].pos.laenge() > 1))");
        assert_eq!(ausdruck("mach().name"), "mach().name");
        let p = parse("g.treffer(10) OIDA\nSÖWA.schritt() OIDA");
        assert!(matches!(&p.haupt[0].art, AnweisungArt::Ausdruck(a) if klammern(a) == "g.treffer(10)"));
        assert!(matches!(&p.haupt[1].art, AnweisungArt::Ausdruck(a) if klammern(a) == "SÖWA.schritt()"));
    }

    #[test]
    fn nix_und_oda_hoid() {
        // ODA HOID bindet schwächer als ODA; PROBIER steht ganz vorne und gilt für alles dahinter.
        assert_eq!(ausdruck("a ODA b ODA HOID c UND d"), "((a ODA b) ODA HOID (c UND d))");
        assert_eq!(ausdruck("x == NIX ODA y != NIX"), "((x == NIX) ODA (y != NIX))");
        assert_eq!(ausdruck("a ODA HOID b ODA HOID 3"), "((a ODA HOID b) ODA HOID 3)");
        assert_eq!(ausdruck("PROBIER f(1) ODA HOID 2"), "PROBIER (f(1) ODA HOID 2)");
        // "oda hoid" klein geschrieben ist dasselbe Wort.
        assert_eq!(ausdruck("a oda hoid 1"), "(a ODA HOID 1)");
    }

    #[test]
    fn typen_mit_vielleicht_und_fehla() {
        let p = parse(
            "FUNKTIAUN f(a VIELLEICHT ZOI, b LISTN VON VIELLEICHT Punkt) GIBT ZRUCK VIELLEICHT KETTN ODA FEHLA\nPASST SCHO\n\
             FUNKTIAUN g(f FEHLA) GIBT ZRUCK NIX ODA FEHLA\nPASST SCHO\nSOG AU x VIELLEICHT Wesen = NIX OIDA",
        );
        let f = &p.funktionen[0];
        assert!(matches!(&f.parameter[0].angabe, TypAngabe::Vielleicht { innen, .. } if **innen == TypAngabe::Einfach(Typ::Zoi)));
        let TypAngabe::Liste(element) = &f.parameter[1].angabe else { panic!() };
        assert!(matches!(&**element, TypAngabe::Vielleicht { .. }));
        // ODA FEHLA gilt für den ganzen Typ davor.
        let Some(TypAngabe::OderFehler { wert: Some(wert), .. }) = &f.rueckgabe_angabe else { panic!() };
        assert!(matches!(&**wert, TypAngabe::Vielleicht { .. }));
        let g = &p.funktionen[1];
        assert_eq!(g.parameter[0].angabe, TypAngabe::Einfach(Typ::Fehla));
        assert!(matches!(&g.rueckgabe_angabe, Some(TypAngabe::OderFehler { wert: None, .. })));
        let AnweisungArt::Deklaration { angabe: Some(TypAngabe::Vielleicht { .. }), wert, .. } = &p.haupt[0].art else { panic!() };
        assert_eq!(wert.art, AusdruckArt::Nix);
    }

    #[test]
    fn probier_in_beiden_formen() {
        let p = parse(
            "PROBIER x = f(1)\n SCHREIB(x) OIDA\nWONNS SCHIEFGEHT fehla_do\n SCHREIB(fehla_do.meldung) OIDA\nPASST SCHO\n\
             PROBIER g()\nWONNS SCHIEFGEHT\n h() OIDA\nPASST SCHO\nPROBIER g() OIDA\nSOG AU y = PROBIER f(2) OIDA",
        );
        let AnweisungArt::Probier { name, wert, dann, fehler_name, sunst, .. } = &p.haupt[0].art else { panic!() };
        assert_eq!((name.as_deref(), fehler_name.as_deref()), (Some("x"), Some("fehla_do")));
        assert_eq!((klammern(wert), dann.len(), sunst.len()), ("f(1)".to_string(), 1, 1));
        // Ohne Namen; der Aufruf h() ist schon die erste Anweisung, nicht der Name des Fehlers.
        let AnweisungArt::Probier { name: None, fehler_name: None, dann, sunst, .. } = &p.haupt[1].art else { panic!() };
        assert_eq!((dann.len(), sunst.len()), (0, 1));
        // Mit OIDA gleich dahinter: Der Fehler geht weiter.
        assert!(matches!(&p.haupt[2].art, AnweisungArt::Ausdruck(a) if klammern(a) == "PROBIER g()"));
        let AnweisungArt::Deklaration { wert, .. } = &p.haupt[3].art else { panic!() };
        assert_eq!(klammern(wert), "PROBIER f(2)");

        let f = fehler("PROBIER x = f(1) OIDA");
        assert!(f.meldung.starts_with("Manst SOG AU x = PROBIER ... OIDA?"), "{}", f.meldung);
        let f = fehler("PROBIER f(1)\nPASST SCHO");
        assert!(f.meldung.starts_with("Noch PROBIER ghört entweda glei a OIDA"), "{}", f.meldung);
    }

    #[test]
    fn funktionen_ohne_namen() {
        assert_eq!(ausdruck("FUNKTIAUN(x ZOI) => x * 2"), "FUNKTIAUN(x) => (x * 2)");
        assert_eq!(ausdruck("f(FUNKTIAUN(a ZOI, b KETTN) => a > 1 UND g(b))"), "f(FUNKTIAUN(a, b) => ((a > 1) UND g(b)))");
        // Was ein Aufruf zurückgibt oder was in einer Liste steht, kann man gleich wieder aufrufen.
        assert_eq!(ausdruck("mach(1)(2)(3)"), "mach(1)(2)(3)");
        assert_eq!(ausdruck("liste[0](x) + ding.feld(y)"), "(liste[0](x) + ding.feld(y))");
        // Mit Block; das OIDA dahinter gehört zur Anweisung rundherum.
        let p = parse(
            "SOG AU f = FUNKTIAUN(x ZOI) GIBT ZRUCK ZOI\n SOG AU y = x + 1 OIDA\n GIB ZRUCK y OIDA\nPASST SCHO OIDA\n\
             SOG AU g = FUNKTIAUN() => SCHREIB(1) OIDA\nSOG AU h = FUNKTIAUN(z Zöhla) => z.stand += 1 OIDA",
        );
        let AnweisungArt::Deklaration { wert, .. } = &p.haupt[0].art else { panic!() };
        let AusdruckArt::Lambda { funktion, kurz: false, .. } = &wert.art else { panic!() };
        assert_eq!((funktion.parameter.len(), funktion.rumpf.len(), funktion.rueckgabe), (1, 2, Typ::Zoi));
        // SCHREIB und += gehen auch in der kurzen Form.
        for n in [1, 2] {
            let AnweisungArt::Deklaration { wert, .. } = &p.haupt[n].art else { panic!() };
            let AusdruckArt::Lambda { funktion, kurz: false, .. } = &wert.art else { panic!() };
            assert_eq!(funktion.rumpf.len(), 1);
        }
        let f = fehler("SOG AU f = FUNKTIAUN(x ZOI)\n GIB ZRUCK x OIDA\n");
        assert!(f.meldung.starts_with("De FUNKTIAUN ohne Nom hört nimma auf."), "{}", f.meldung);
    }

    #[test]
    fn vorlagen_und_ihre_typen() {
        let p = parse(
            "FUNKTIAUN nur VON T(liste LISTN VON T, passt FUNKTIAUN(T) GIBT ZRUCK JONA) GIBT ZRUCK VAZEICHNIS VON KETTN UND T\nPASST SCHO\n\
             KLASSE Merka VON K UND W\n werte LISTN VON W\nPASST SCHO\nSTRUKTUR Paar VON A UND B\n links A\nPASST SCHO\n\
             SOG AU s Stapel VON Paar VON ZOI UND KETTN = Stapel VON ZOI() OIDA\nSOG AU v = VAZEICHNIS VON ZOI UND KETTN() OIDA",
        );
        let f = &p.funktionen[0];
        assert_eq!(f.typ_parameter, vec!["T"]);
        let TypAngabe::Funktion { parameter, rueckgabe: Some(rueckgabe), .. } = &f.parameter[1].angabe else { panic!() };
        assert!(matches!(&parameter[0], TypAngabe::Name { name, .. } if name == "T"));
        assert_eq!(**rueckgabe, TypAngabe::Einfach(Typ::Jona));
        assert!(matches!(&f.rueckgabe_angabe, Some(TypAngabe::Verzeichnis { .. })));
        assert_eq!(p.klassen[0].typ_parameter, vec!["K", "W"]);
        assert_eq!(p.strukturen[0].typ_parameter, vec!["A", "B"]);
        // Stapel VON (Paar VON ZOI UND KETTN): Das UND gehört zur inneren Vorlage.
        let AnweisungArt::Deklaration { angabe: Some(TypAngabe::Generisch { name, argumente, .. }), wert, .. } = &p.haupt[0].art
        else {
            panic!()
        };
        assert_eq!((name.as_str(), argumente.len()), ("Stapel", 1));
        assert!(matches!(&argumente[0], TypAngabe::Generisch { name, argumente, .. } if name == "Paar" && argumente.len() == 2));
        assert!(matches!(&wert.art, AusdruckArt::Erzeug { angabe: TypAngabe::Generisch { .. }, argumente } if argumente.is_empty()));
        let AnweisungArt::Deklaration { wert, .. } = &p.haupt[1].art else { panic!() };
        assert!(matches!(&wert.art, AusdruckArt::Erzeug { angabe: TypAngabe::Verzeichnis { .. }, .. }));
    }

    #[test]
    fn fia_ohne_von() {
        let f = fehler("FIA i BIS 3 TUA PASST SCHO");
        assert_eq!(f.meldung, "Do ghört VON her, ned BIS.");
    }

    #[test]
    fn funktion() {
        let p = parse(
            "FUNKTIAUN addier(a ZOI, b KOMMAZOI) GIBT ZRUCK KOMMAZOI\n  GIB ZRUCK a + b OIDA\nPASST SCHO\naddier(1, 2.0) OIDA",
        );
        let f = &p.funktionen[0];
        assert_eq!(f.name, "addier");
        assert_eq!(f.parameter.iter().map(|p| (p.name.as_str(), p.typ)).collect::<Vec<_>>(), vec![
            ("a", Typ::Zoi),
            ("b", Typ::Kommazoi)
        ]);
        assert_eq!(f.rueckgabe, Typ::Kommazoi);
        assert!(matches!(&f.rumpf[0].art, AnweisungArt::GibZruck { wert: Some(_) }));
        assert!(matches!(&p.haupt[0].art, AnweisungArt::Ausdruck(_)));
    }

    #[test]
    fn funktion_ohne_rueckgabe() {
        let p = parse("FUNKTIAUN servas()\n GIB ZRUCK OIDA\nPASST SCHO");
        assert_eq!(p.funktionen[0].rueckgabe, Typ::Nix);
        assert!(matches!(&p.funktionen[0].rumpf[0].art, AnweisungArt::GibZruck { wert: None }));
    }

    #[test]
    fn fehlendes_oida() {
        let f = fehler("SOG AU x = 5\nSCHREIB(x) OIDA");
        assert_eq!(f.meldung, "Heast, wo is des OIDA?");
        // Der Pfeil zeigt hinter die 5, nicht auf die nächste Zeile.
        assert_eq!(f.pos, Position::neu(1, 13));
    }

    #[test]
    fn fehlendes_oida_am_dateiende() {
        let f = fehler("SCHREIB(1)");
        assert_eq!(f.meldung, "Heast, wo is des OIDA?");
        assert_eq!(f.pos, Position::neu(1, 11));
    }

    #[test]
    fn fehlendes_passt_scho() {
        let f = fehler("SOG AU x = 1 OIDA\nWENN x > 0 DAUN\n  SCHREIB(x) OIDA\n");
        assert_eq!(f.pos, Position::neu(2, 1));
        assert!(f.meldung.contains("Do fehlt a PASST SCHO"), "{}", f.meldung);
    }

    #[test]
    fn fehlendes_daun() {
        let f = fehler("WENN x > 0\n  SCHREIB(x) OIDA PASST SCHO");
        assert_eq!(f.meldung, "Do ghört DAUN her, ned SCHREIB.");
        assert_eq!(f.pos, Position::neu(2, 3));
    }

    #[test]
    fn passt_scho_ohne_anfang() {
        let f = fehler("SCHREIB(1) OIDA PASST SCHO");
        assert!(f.meldung.contains("ghört zu nix"), "{}", f.meldung);
    }

    #[test]
    fn englisches_wort() {
        assert_eq!(fehler("IF x > 3 THEN").meldung, "Des haaßt WENN, ned IF!");
        assert_eq!(fehler("WENN a AND b DAUN").meldung, "Des haaßt UND, ned AND!");
    }

    #[test]
    fn schluesselwort_als_name() {
        let f = fehler("SOG AU WENN = 5 OIDA");
        assert!(f.meldung.contains("scho a Wort von da Sproch"), "{}", f.meldung);
    }

    #[test]
    fn verkettete_vergleiche() {
        let f = fehler("x = 1 < a < 3 OIDA");
        assert!(f.meldung.contains("Schreib UND dazwischn"), "{}", f.meldung);
    }

    #[test]
    fn funktion_in_funktion() {
        let f = fehler("FUNKTIAUN a()\nFUNKTIAUN b()\nPASST SCHO\nPASST SCHO");
        assert_eq!(f.pos, Position::neu(2, 1));
    }

    #[test]
    fn fehlender_wert() {
        let f = fehler("SOG AU x = OIDA");
        assert_eq!(f.meldung, "Do ghört a Wert her, ned OIDA.");
    }

    #[test]
    fn testfoi_und_erwoat() {
        let quelle = "TESTFOI \"Summe von drei Zoin\"\n    ERWOAT(summe([1, 2]) == 3) OIDA\n    \
                      ERWOAT(a <\n           b)   OIDA\nPASST SCHO\nSCHREIB(1) OIDA";
        let wb = Woerterbuch::eingebaut();
        let programm = parsen_mit_text(zerlegen(quelle, &wb).unwrap(), &wb, quelle).unwrap();
        // Der Test steht für sich, nicht im Hauptprogramm.
        assert_eq!((programm.tests.len(), programm.haupt.len()), (1, 1));
        let test = &programm.tests[0];
        assert_eq!((test.name.as_str(), test.pos), ("Summe von drei Zoin", Position::neu(1, 1)));
        // Die Bedingung, wie sie dasteht: für die Meldung. Über zwei Zeilen wird es eine.
        let texte = |programm: &Programm| -> Vec<String> {
            programm.tests[0]
                .rumpf
                .iter()
                .map(|a| match &a.art {
                    AnweisungArt::Erwarte { text, .. } => text.clone(),
                    anderes => panic!("kein ERWOAT: {anderes:?}"),
                })
                .collect()
        };
        assert_eq!(texte(&programm), ["summe([1, 2]) == 3", "a < b"]);
        // Wer den Quelltext nicht mitgibt, bekommt keinen Text (dann fehlt nur die Zeile in der Meldung).
        assert_eq!(texte(&parse(quelle)), ["", ""]);
        // Die anderen Wörter aus dem Wörterbuch, und klein geschrieben.
        assert_eq!(parse("testfall \"x\"\n erwart(WOAHR) oida\npasst scho").tests.len(), 1);
        // Ohne Klammer dahinter ist erwoat ein gewöhnlicher Name.
        assert_eq!(ausdruck("erwoat + 1"), "(erwoat + 1)");

        assert!(fehler("TESTFOI x\nPASST SCHO").meldung.starts_with("Do ghört da Nom vom Test, in Anführungszeichn her"));
        assert_eq!(
            fehler("FUNKTIAUN f()\nTESTFOI \"x\"\nPASST SCHO\nPASST SCHO").meldung,
            "A TESTFOI kaunst ned in wos aundas einebaun, de ghört gaunz noch außn."
        );
        assert!(fehler("GHEIM TESTFOI \"x\"\nPASST SCHO").meldung.starts_with("GHEIM ghört vua FUNKTIAUN"));
        assert_eq!(fehler("TESTFOI \"x\"\n ERWOAT(1 == 1 OIDA\nPASST SCHO").meldung, "Do ghört a ')' her, ned OIDA.");
        assert_eq!(fehler("TESTFOI \"x\"\n SCHREIB(1) OIDA").pos, Position::neu(1, 1));
    }

    #[test]
    fn nebenbei_und_warten() {
        let start = ausdruck("NEBNBEI f(1, a)");
        assert!(start.starts_with("NEBNBEI f"), "{start}");
        // WOAT AUF bindet wie ein Minus davor, also fester als Mal und Plus.
        assert_eq!(ausdruck("WOAT AUF a + WOAT AUF b * 2"), "(WOAT AUF a + (WOAT AUF b * 2))");
        assert_eq!(ausdruck("WOAT AUF a ODA HOID 0"), "(WOAT AUF a ODA HOID 0)");
        assert_eq!(ausdruck("WOAT AUF liste[0]"), "WOAT AUF liste[0]");
        let beides = ausdruck("WOAT AUF NEBNBEI f()");
        assert!(beides.starts_with("WOAT AUF NEBNBEI f"), "{beides}");
        assert_eq!(ausdruck("wart auf a"), "WOAT AUF a");
        // Auch allein als Anweisung.
        let programm = parse("NEBNBEI f() OIDA\nWOAT AUF a OIDA");
        assert!(matches!(&programm.haupt[0].art, AnweisungArt::Ausdruck(a) if matches!(a.art, AusdruckArt::Nebenbei { .. })));
        assert!(matches!(&programm.haupt[1].art, AnweisungArt::Ausdruck(a) if matches!(a.art, AusdruckArt::WartAuf { .. })));
        assert_eq!(fehler("x = NEBNBEI OIDA").meldung, "Do ghört a Wert her, ned OIDA.");
        assert_eq!(fehler("x = WOAT AUF OIDA").meldung, "Do ghört a Wert her, ned OIDA.");
        // Hinter BRAUCH ist nebnbei der Name der Bibliothek, nicht das Wort der Sprache.
        let programm = parse("BRAUCH nebnbei OIDA\nBRAUCH NEBNBEI OIS n OIDA");
        assert_eq!(programm.importe.len(), 2);
        assert!(programm.importe.iter().all(|i| i.ziel == "nebnbei" && i.bibliothek));
        assert_eq!(programm.importe[1].raum.as_deref(), Some("n"));
    }

    #[test]
    fn json_schreiben_und_lesen() {
        assert_eq!(ausdruck("OIS JSON(a + 1)"), "AlsJson((a + 1))");
        assert_eq!(ausdruck("OIS SCHEES JSON(a)"), "AlsJsonSchoen(a)");
        // Der Typ steht zwischen VON und der Klammer; er darf aus mehreren Wörtern bestehen.
        let lesen = ausdruck("AUS JSON VON Punkt(t) ODA HOID p");
        assert!(lesen.starts_with("(AUS JSON VON ") && lesen.ends_with("(t) ODA HOID p)"), "{lesen}");
        let lesen = ausdruck("AUS JSON VON VAZEICHNIS VON KETTN UND LISTN VON ZOI(a + b)");
        assert!(lesen.ends_with("((a + b))"), "{lesen}");
        assert_eq!(fehler("x = AUS JSON Punkt(t) OIDA").meldung, "Do ghört VON her, ned 'Punkt'.");
        assert_eq!(fehler("x = AUS JSON VON Punkt OIDA").meldung, "Do ghört a '(' her, ned OIDA.");
        assert_eq!(fehler("x = AUS JSON VON Punkt(t OIDA").meldung, "Do ghört a ')' her, ned OIDA.");
        // JSON und SCHEES allein sind ganz normale Namen (OIS ist seit OIS Klasse ein Wort der Sprache).
        assert_eq!(ausdruck("JSON + SCHEES"), "(JSON + SCHEES)");
    }

    #[test]
    fn aufzaehlung_je_nachdem_und_ois() {
        // Die Werte stehen untereinander oder mit Beistrich dazwischen; im Speicher ist es eine Struktur.
        let p = parse("AUFZÖHLUNG Foab\n ROT, GRÜN\n BLAU\nPASST SCHO");
        let namen: Vec<&str> = p.strukturen[0].werte.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!((p.strukturen[0].name.as_str(), namen), ("Foab", vec!["ROT", "GRÜN", "BLAU"]));
        assert_eq!(fehler("AUFZÖHLUNG Foab\nPASST SCHO").meldung, "A AUFZÖHLUNG braucht mindestens an Wert.");
        assert_eq!(fehler("AUFZÖHLUNG Foab\n ROT, BLAU, ROT\nPASST SCHO").meldung, "Den Wert 'ROT' gibt's in 'Foab' scho.");
        assert!(fehler("AUFZÖHLUNG Foab\n ROT\n").meldung.contains("PASST SCHO"));
        assert!(fehler("WENN WOAHR DAUN\n AUFZÖHLUNG F\n A\n PASST SCHO\nPASST SCHO").meldung.contains("ghört gaunz noch außn"));

        // JE NOCHDEM: Fälle mit einem oder mehreren Werten und mit Bereichen, SUNST ganz hinten.
        let p = parse("JE NOCHDEM x\n BEI 1, 2 DAUN\n  a = 1 OIDA\n BEI 3 BIS 5 DAUN\n SUNST\n  a = 2 OIDA\nPASST SCHO");
        let AnweisungArt::JeNachdem { faelle, sunst, .. } = &p.haupt[0].art else { panic!() };
        assert_eq!((faelle.len(), faelle[0].werte.len(), faelle[0].block.len(), sunst.as_ref().map(Vec::len)), (2, 2, 1, Some(1)));
        assert!(matches!(faelle[1].werte[0], FallWert::Bereich(..)));
        assert_eq!(fehler("JE NOCHDEM x\nPASST SCHO").meldung, "Noch JE NOCHDEM ghört mindestens a Foi: BEI wert DAUN ...");
        assert_eq!(
            fehler("JE NOCHDEM x\n BEI 1 DAUN\n SUNST\n BEI 2 DAUN\nPASST SCHO").meldung,
            "Noch SUNST kummt ka BEI mehr: SUNST ghört gaunz noch hintn."
        );
        assert!(fehler("JE NOCHDEM x\n BEI 1\nPASST SCHO").meldung.contains("DAUN"));
        assert!(fehler("JE NOCHDEM x\n BEI 1 DAUN\n").meldung.contains("PASST SCHO"));

        // OIS hängt direkt am Wert, wie ein Feld; IS A ist dasselbe als Frage.
        assert_eq!(ausdruck("a.b OIS Hund"), "(a.b OIS Hund)");
        assert_eq!(ausdruck("1 + a OIS Hund"), "(1 + (a OIS Hund))");
        let frage = ausdruck("a IS A Hund");
        assert!(frage.starts_with("((a OIS Hund) != "), "{frage}");
        // Ohne ein A dahinter ist "is" ein Name wie jeder andere.
        assert_eq!(ausdruck("is + 1"), "(is + 1)");
        // Fehler mit einer Art: FEHLA(meldung, art), und die Frage nach genau einer Art.
        assert_eq!(ausdruck("FEHLA(\"a\" + b, Foab.ROT)"), "FEHLA((\"a\" + b), Foab.ROT)");
        assert_eq!(ausdruck("f IS A Foab.ROT"), "(f IS A ?.ROT)");
        assert_eq!(ausdruck("NED f IS A Foab.ROT UND x"), "((NED (f IS A ?.ROT)) UND x)");
        assert!(ausdruck("FEHLA(\"a\")").starts_with("Fehla("), "{}", ausdruck("FEHLA(\"a\")"));
    }

    #[test]
    fn vorgaben_und_werte_mit_namen() {
        // Hinter dem Typ eines Parameters: `= wert`.
        let p = parse("FUNKTIAUN f(a ZOI, b KETTN = \"x\" + \"y\", c LISTN VON ZOI = [])\nPASST SCHO");
        let parameter = &p.funktionen[0].parameter;
        assert!(parameter[0].vorgabe.is_none());
        assert_eq!(klammern(parameter[1].vorgabe.as_ref().unwrap()), "(\"x\" + \"y\")");
        assert!(matches!(parameter[2].vorgabe.as_ref().unwrap().art, AusdruckArt::ListenWert { .. }));
        // Auch bei Methoden und in einer Schnittstelle.
        let p = parse("KLASSE K\n FUNKTIAUN m(a ZOI = 1)\n PASST SCHO\nPASST SCHO\nSCHNITTSTÖ S\n FUNKTIAUN m(a ZOI = 2)\nPASST SCHO");
        assert!(p.klassen.iter().all(|k| k.methoden[0].parameter[0].vorgabe.is_some()));
        assert_eq!(
            fehler("FUNKTIAUN f(a ZOI = 1, b ZOI)\nPASST SCHO").meldung,
            "'a' hot a Vorgab, 'b' dahinta oba kane. De Parameter mit Vorgab ghörn olle ans End."
        );
        assert!(fehler("SOG AU f = FUNKTIAUN(a ZOI = 1) => a OIDA").meldung.contains("ohne Nom kaun kane Vorgabn hom"));

        // Beim Aufruf: `name: wert`, überall wo Werte in einer Klammer stehen.
        assert_eq!(ausdruck("f(1, b: 2 + 3, c: g(d: 4))"), "f(1, b: (2 + 3), c: g(d: 4))");
        assert_eq!(ausdruck("a.m(x: 1)"), "a.m(x: 1)");
        // Ein Name ohne Doppelpunkt dahinter ist ein gewöhnlicher Wert.
        assert_eq!(ausdruck("f(b, c)"), "f(b, c)");
        // In einem Text mit $ gehört der Doppelpunkt in einer Klammer zum Aufruf, außerhalb zu den Kommastellen.
        let p = parse("SOG AU t = $\"{f(1, b: 2):3}\" OIDA");
        let AnweisungArt::Deklaration { wert, .. } = &p.haupt[0].art else { panic!() };
        let text = klammern(wert);
        assert!(text.contains("f(1, b: 2)") && text.contains(", 3)"), "{text}");
        assert!(fehler("f(a: ) OIDA").meldung.contains("Do ghört a Wert her"), "{}", fehler("f(a: ) OIDA").meldung);
    }

    #[test]
    fn tupel() {
        // Als Wert, als Typ und mit Stellen dahinter.
        assert_eq!(ausdruck("(1, a + 2, \"x\")"), "(1, (a + 2), \"x\")");
        assert_eq!(ausdruck("(1 + 2) * 3"), "((1 + 2) * 3)");
        assert_eq!(ausdruck("t.0.1 + t.2"), "(t.0.1 + t.2)");
        let p = parse("FUNKTIAUN f(a (ZOI, KETTN)) GIBT ZRUCK LISTN VON (ZOI, (JONA, KOMMAZOI))\nPASST SCHO\nSOG AU x (ZOI, ZOI) = (1, 2) OIDA");
        assert!(matches!(&p.funktionen[0].parameter[0].angabe, TypAngabe::Tupel { teile, .. } if teile.len() == 2));
        let Some(TypAngabe::Liste(innen)) = &p.funktionen[0].rueckgabe_angabe else { panic!() };
        assert!(matches!(&**innen, TypAngabe::Tupel { teile, .. } if matches!(&teile[1], TypAngabe::Tupel { .. })));
        assert!(matches!(&p.haupt[0].art, AnweisungArt::Deklaration { angabe: Some(TypAngabe::Tupel { .. }), .. }));
        // Zerlegen: neue Variablen, vorhandene Ziele, in der Schleife.
        let p = parse("SOG AU (a, _) = f() OIDA\n(a, p.x, l[0]) = (1, 2, 3) OIDA\nFIA JEDE (k, v) IN l TUA\n SCHREIB(k) OIDA\nPASST SCHO\n(a + 1).m() OIDA");
        assert!(matches!(&p.haupt[0].art, AnweisungArt::Zerlegen { ziele, neu: true, .. } if ziele.len() == 2));
        let AnweisungArt::Zerlegen { ziele, neu: false, wert } = &p.haupt[1].art else { panic!("{:?}", p.haupt[1].art) };
        assert!(matches!(ziele[1].art, AusdruckArt::Feld { .. }) && matches!(ziele[2].art, AusdruckArt::Stelle { .. }));
        assert!(matches!(&wert.art, AusdruckArt::Tupel { teile } if teile.len() == 3));
        let AnweisungArt::FiaJede { name, rumpf, .. } = &p.haupt[2].art else { panic!() };
        assert!(name.starts_with("#jedes") && rumpf.len() == 2);
        assert!(matches!(&rumpf[0].art, AnweisungArt::Zerlegen { neu: true, wert, .. } if matches!(&wert.art, AusdruckArt::Variable { name: n, .. } if n == name)));
        // Eine Anweisung, die mit einer Klammer beginnt, aber kein Tupel verteilt.
        assert!(matches!(&p.haupt[3].art, AnweisungArt::Ausdruck(a) if matches!(a.art, AusdruckArt::Methode { .. })));
        assert!(fehler("SOG AU (a) = 1 OIDA").meldung.starts_with("A Tupel hot mindestens zwa Werte"));
        assert!(fehler("SOG AU x (ZOI) = 1 OIDA").meldung.starts_with("A Tupel hot mindestens zwa Typen"));
    }

    #[test]
    fn klasse_mit_bau_block_und_gemeinsamem() {
        let p = parse(
            "KLASSE Wesen\n FIX GRENZE = 10 OIDA\n nam KETTN\n BEIM BAUN\n  SÖWA.nam = \"x\" OIDA\n PASST SCHO\n \
             GMEINSAM FUNKTIAUN neich(n KETTN = \"a\") GIBT ZRUCK Wesen\n  GIB ZRUCK Wesen(n) OIDA\n PASST SCHO\n \
             FUNKTIAUN sog()\n PASST SCHO\nPASST SCHO",
        );
        // Der Block ist eine Methode mit einem Namen, den man nicht hinschreiben kann.
        let namen: Vec<&str> = p.klassen[0].methoden.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(namen, vec![BAU_METHODE, "sog"]);
        assert_eq!(p.klassen[0].methoden[0].rumpf.len(), 1);
        // Was zur Klasse gehört, steht bei den Funktionen und festen Werten des Programms, mit ihrem Namen davor.
        assert_eq!(p.funktionen[0].name, "Wesen.neich");
        assert!(p.funktionen[0].parameter[0].vorgabe.is_some());
        assert_eq!(p.konstanten[0].name, "Wesen.GRENZE");
        assert!(p.klassen[0].gemeinsam.is_empty() && p.klassen[0].feste.is_empty());
        // Die zwei Wörter von BEIM BAUN sind einzeln gewöhnliche Namen.
        parse("SOG AU beim = 1 OIDA\nSOG AU baun = beim OIDA");
        assert_eq!(fehler("KLASSE K\n BEIM BAUN\n PASST SCHO\n BEIM BAUN\n PASST SCHO\nPASST SCHO").meldung, "BEIM BAUN gibt's in 'K' scho. Ana reicht.");
        assert!(fehler("KLASSE K\n GMEINSAM x ZOI = 1\nPASST SCHO").meldung.starts_with("Noch GMEINSAM ghört a FUNKTIAUN."));
        assert!(fehler("KLASSE K\n GHEIM GMEINSAM FUNKTIAUN f()\n PASST SCHO\nPASST SCHO").meldung.contains("zamm gibt's no ned"));
        assert!(fehler("KLASSE K VON T\n GMEINSAM FUNKTIAUN f()\n PASST SCHO\nPASST SCHO").meldung.contains("In ana Vurlog"));
        assert!(fehler("KLASSE K\n BEIM BAUN\n").meldung.contains("PASST SCHO"));
    }

    #[test]
    fn rechenzeichen_als_funktion() {
        let p = parse("FUNKTIAUN +(a V, b V) GIBT ZRUCK V\nPASST SCHO\nFUNKTIAUN -(a V) GIBT ZRUCK V\nPASST SCHO\nFUNKTIAUN <(a V, b V) GIBT ZRUCK JONA\nPASST SCHO");
        let namen: Vec<&str> = p.funktionen.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(namen, vec!["+", "-", "<"]);
        assert_eq!(p.funktionen[0].parameter.len(), 2);
        // In eine Klasse gehört so etwas nicht, auch nicht mit GMEINSAM davor.
        for quelle in ["KLASSE K\n FUNKTIAUN +(a K, b K)\n PASST SCHO\nPASST SCHO", "KLASSE K\n GMEINSAM FUNKTIAUN *(a K, b K)\n PASST SCHO\nPASST SCHO"] {
            assert!(fehler(quelle).meldung.contains("ghört gaunz noch außn, ned in a KLASSE"), "{quelle}");
        }
        // Andere Zeichen gehen nicht als Name.
        assert_eq!(parse("FUNKTIAUN ==(a V, b V) GIBT ZRUCK JONA\nPASST SCHO").funktionen[0].name, "==");
        assert!(fehler("FUNKTIAUN !=(a V, b V)\nPASST SCHO").meldung.contains("Do ghört a Nom fia de FUNKTIAUN her"));
    }
}
