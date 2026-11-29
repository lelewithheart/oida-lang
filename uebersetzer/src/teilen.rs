//! Zerlegt das IR eines Programms in mehrere Teile, die `clang` gleichzeitig übersetzen kann.
//!
//! Bei einem großen Programm vergeht fast die ganze Zeit des Übersetzens in LLVM, beim
//! Optimieren. Das läuft in einem Kern, auch wenn der Rechner zwölf hat. Darum bekommt jeder
//! Kern seinen eigenen Teil:
//!
//! - Große Funktionen werden der Reihe nach auf die Teile verteilt. Wo ein Teil aufhört, hängt
//!   nur an den Funktionen in der Nähe (ihrer Größe und ihren Namen), nicht am ganzen Programm:
//!   Wer an einer Stelle etwas ändert, ändert so nur den Teil, in dem sie liegt, und ein Teil,
//!   an dem sich nichts geändert hat, muss nicht noch einmal übersetzt werden.
//! - Kleine Funktionen kommen als Kopie in jeden Teil, der sie aufruft: Dort kann LLVM sie an
//!   Ort und Stelle einsetzen, so wie im ungeteilten Programm. Eine Funktion, deren Adresse
//!   irgendwo genommen wird, gibt es dagegen nur einmal (zwei Kopien hätten zwei Adressen).
//! - Feste Texte und andere private Konstanten wandern mit, wohin sie gebraucht werden. Feste
//!   Texte heißen dabei nach ihrem Inhalt statt nach ihrer Nummer: Ein neuer Text im Programm
//!   verschiebt sonst die Nummern aller späteren. Alles andere an Daten liegt einmal im ersten Teil.
//! - Was in einem anderen Teil liegt, wird im eigenen nur angesagt (`declare`, `external`), und
//!   was ein anderer Teil braucht, wird nach außen sichtbar. Alle Namen im IR fangen mit `oida.`
//!   an (oder mit `.text.`): Mit Namen aus C kommen sie sich nicht in die Quere.
//!
//! Das Ganze arbeitet am Text des IR, so wie [`crate::irgen`] ihn schreibt: Was ganz außen
//! steht, fängt in der ersten Spalte an, eine Funktion hört mit `}` in der ersten Spalte auf,
//! und eine Angabe zu Daten steht in einer Zeile.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Funktionen mit höchstens so vielen Zeilen gelten als klein.
const KLEIN: usize = 30;

/// Ab so vielen Zeilen IR wird ein Programm geteilt (darunter lohnt es nicht).
const TEILEN_AB: usize = 10_000;

/// So viele Zeilen an großen Funktionen soll ein Teil ungefähr haben.
const STUECK: usize = 4000;

/// Wie groß die Teile eines Programms werden sollen, in Zeilen an großen Funktionen. 0 heißt:
/// nicht teilen (das Programm ist klein, oder der Rechner hat nur einen Kern). Mit `gewuenscht`
/// (so viele Teile sollen es ungefähr werden) richtet sich die Größe danach.
pub fn stueck_fuer(ir: &str, kerne: usize, gewuenscht: Option<usize>) -> usize {
    let zeilen = ir.bytes().filter(|b| *b == b'\n').count();
    match gewuenscht {
        Some(teile) if teile <= 1 => 0,
        // Ungefähr die Hälfte eines Programms sind große Funktionen.
        Some(teile) => (zeilen / 2 / teile).max(1),
        None if kerne <= 1 || zeilen < TEILEN_AB => 0,
        None => STUECK,
    }
}

/// Alle Namen (`@name` oder `@"name"`), die in einer Zeile vorkommen, samt der Angabe, ob gleich
/// dahinter eine Klammer aufgeht (dann ist es ein Aufruf oder der Kopf der Funktion selbst).
/// Was in einem Text (`c"..."`) steht, zählt nicht.
fn namen(zeile: &str) -> Vec<(&str, bool)> {
    let bytes = zeile.as_bytes();
    let mut aus = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            // Ein fester Text: bis zum schließenden Anführungszeichen überspringen.
            b'c' if bytes.get(i + 1) == Some(&b'"') && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) => {
                i += 2;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += 1;
                }
                i += 1;
            }
            b'@' => {
                let anfang = i;
                i += 1;
                if bytes.get(i) == Some(&b'"') {
                    i += 1;
                    while i < bytes.len() && bytes[i] != b'"' {
                        i += 1;
                    }
                    i += 1;
                } else {
                    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'.' | b'$' | b'-')) {
                        i += 1;
                    }
                }
                let ende = i.min(bytes.len());
                if ende > anfang + 1 {
                    aus.push((&zeile[anfang..ende], bytes.get(ende) == Some(&b'(')));
                }
            }
            _ => i += 1,
        }
    }
    aus
}

/// Der Typ am Anfang von `text` (dahinter steht der Wert).
fn typ_am_anfang(text: &str) -> &str {
    let text = text.trim_start();
    let bytes = text.as_bytes();
    if matches!(bytes.first(), Some(b'{' | b'[' | b'<')) {
        let mut tiefe = 0;
        for (i, b) in bytes.iter().enumerate() {
            match b {
                b'{' | b'[' | b'<' => tiefe += 1,
                b'}' | b']' | b'>' => {
                    tiefe -= 1;
                    if tiefe == 0 {
                        return &text[..=i];
                    }
                }
                _ => {}
            }
        }
    }
    text.split(' ').next().unwrap_or(text)
}

/// Eine Funktion im IR: ihre Zeilen, von `define` bis `}`.
struct Funktion<'a> {
    zeilen: &'a [&'a str],
}

impl Funktion<'_> {
    /// `declare ...` für einen Teil, in dem die Funktion nicht liegt.
    fn ansage(&self, name: &str) -> String {
        let kopf = self.zeilen[0];
        let innen = kopf.strip_prefix("define ").unwrap_or(kopf);
        let innen = innen.strip_prefix("internal ").unwrap_or(innen);
        // Bis zur Klammer, die die Parameter zumacht.
        let auf = innen.find(name).map_or(0, |stelle| stelle + name.len());
        let mut tiefe = 0;
        for (i, b) in innen.bytes().enumerate().skip(auf) {
            match b {
                b'(' => tiefe += 1,
                b')' => {
                    tiefe -= 1;
                    if tiefe == 0 {
                        return format!("declare {}", &innen[..=i]);
                    }
                }
                _ => {}
            }
        }
        format!("declare {innen}")
    }
}

/// `@name = external constant <typ>` für einen Teil, in dem die Daten nicht liegen.
fn daten_ansage(name: &str, zeile: &str) -> String {
    let rest = zeile.split_once(" = ").map_or("", |(_, rest)| rest);
    let mut worte = rest;
    loop {
        let (wort, danach) = worte.split_once(' ').unwrap_or((worte, ""));
        if wort == "constant" || wort == "global" {
            return format!("{name} = external {wort} {}", typ_am_anfang(danach));
        }
        if danach.is_empty() {
            return format!("{name} = external global ptr");
        }
        worte = danach;
    }
}

/// Eine Zahl aus einem Text, immer dieselbe für denselben Text (FNV-1a).
fn streu(text: &str) -> u64 {
    let mut wert: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        wert ^= byte as u64;
        wert = wert.wrapping_mul(0x0000_0100_0000_01b3);
    }
    wert
}

/// Die Zeile mit anderen Namen für das, was in `neu` steht.
fn umbenannt<'a>(zeile: &'a str, neu: &HashMap<&str, String>) -> std::borrow::Cow<'a, str> {
    if neu.is_empty() || !zeile.contains('@') {
        return zeile.into();
    }
    let mut aus = String::new();
    let mut bis = 0;
    for (name, _) in namen(zeile) {
        if let Some(anders) = neu.get(name) {
            let stelle = name.as_ptr() as usize - zeile.as_ptr() as usize;
            aus.push_str(&zeile[bis..stelle]);
            aus.push_str(anders);
            bis = stelle + name.len();
        }
    }
    if bis == 0 {
        return zeile.into();
    }
    aus.push_str(&zeile[bis..]);
    aus.into()
}

/// Zerlegt das IR in Teile mit ungefähr `stueck` Zeilen an großen Funktionen. Jeder ist für sich
/// ein ganzes Modul; zusammen gelinkt ergeben sie dasselbe Programm wie das ungeteilte IR. Mit
/// `stueck == 0` kommt das IR selbst zurück.
pub fn zerlege(ir: &str, stueck: usize) -> Vec<String> {
    if stueck == 0 {
        return vec![ir.to_string()];
    }
    let zeilen: Vec<&str> = ir.lines().collect();
    // Was in jeden Teil kommt: vorne Ziel, Typen und Kommentare, hinten Eigenschaften und Metadaten.
    let (mut kopf, mut schluss): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    // Funktionen der Laufzeit und von LLVM: Name -> `declare`-Zeile.
    let mut angesagt: HashMap<&str, &str> = HashMap::new();
    // Daten: Name -> Zeile.
    let mut daten: BTreeMap<&str, &str> = BTreeMap::new();
    let mut funktionen: HashMap<&str, Funktion> = HashMap::new();
    let mut reihenfolge: Vec<&str> = Vec::new();

    let mut i = 0;
    while i < zeilen.len() {
        let zeile = zeilen[i];
        if zeile.starts_with("define ") {
            let ende = (i..zeilen.len()).find(|z| zeilen[*z] == "}").unwrap_or(zeilen.len() - 1);
            if let Some((name, _)) = namen(zeile).first() {
                funktionen.insert(name, Funktion { zeilen: &zeilen[i..=ende] });
                reihenfolge.push(name);
            }
            i = ende + 1;
            continue;
        }
        if zeile.starts_with("declare ") {
            if let Some((name, _)) = namen(zeile).first() {
                angesagt.insert(name, zeile);
            }
        } else if zeile.starts_with('@') {
            if let Some((name, _)) = zeile.split_once(" = ") {
                daten.insert(name, zeile);
            }
        } else if zeile.starts_with("attributes ") || zeile.starts_with('!') {
            schluss.push(zeile);
        } else {
            kopf.push(zeile);
        }
        i += 1;
    }

    // Wessen Adresse wird irgendwo genommen? (Jede Erwähnung, die kein Aufruf ist.)
    let mut adresse_genommen: HashSet<&str> = HashSet::new();
    for (name, funktion) in &funktionen {
        for (nummer, zeile) in funktion.zeilen.iter().enumerate() {
            for (erwaehnt, aufruf) in namen(zeile) {
                if !aufruf && !(nummer == 0 && erwaehnt == *name) {
                    adresse_genommen.insert(erwaehnt);
                }
            }
        }
    }
    for zeile in daten.values() {
        for (erwaehnt, _) in namen(zeile).into_iter().skip(1) {
            adresse_genommen.insert(erwaehnt);
        }
    }

    let privat = |name: &str| daten.get(name).is_some_and(|zeile| zeile.contains(" = private "));
    let klein = |name: &str| {
        funktionen.get(name).is_some_and(|f| {
            name != "@main" && !adresse_genommen.contains(name) && (f.zeilen.len() <= KLEIN || f.zeilen[0].contains("alwaysinline"))
        })
    };
    // Die großen Funktionen der Reihe nach in Teile: Ein Teil hört auf, wenn er groß genug ist und
    // der Name der Funktion es so will (ungefähr bei jeder dritten), spätestens, wenn er zu groß wird.
    let mut platz: HashMap<&str, usize> = HashMap::new();
    let (mut teile, mut voll) = (1, 0);
    for name in reihenfolge.iter().filter(|name| !klein(name)) {
        if voll >= stueck * 13 / 10 || (voll >= stueck * 8 / 10 && streu(name) % 3 == 0) {
            teile += 1;
            voll = 0;
        }
        platz.insert(name, teile - 1);
        voll += funktionen[name].zeilen.len();
    }
    // Wo jede große Funktion und alles Gemeinsame an Daten liegt.
    let ort = |name: &str| -> Option<usize> {
        if let Some(teil) = platz.get(name) {
            return Some(*teil);
        }
        if daten.contains_key(name) && !privat(name) {
            return Some(0);
        }
        None
    };
    // Feste Texte (private Konstanten, die auf nichts anderes zeigen) heißen nach ihrem Inhalt.
    let anders: HashMap<&str, String> = daten
        .iter()
        .filter(|(name, zeile)| privat(name) && namen(zeile).len() == 1)
        .map(|(name, zeile)| (*name, format!("@.t.{:016x}", streu(zeile.split_once(" = ").map_or("", |(_, wert)| wert)))))
        .collect();

    // Für jeden Teil: was er selbst enthält, was er als Kopie bekommt, was er nur ansagt.
    struct Teil<'a> {
        eigene: Vec<&'a str>,
        kopien: Vec<&'a str>,
        konstanten: BTreeSet<&'a str>,
        von_draussen: BTreeSet<&'a str>,
    }
    let mut plan: Vec<Teil> = (0..teile)
        .map(|_| Teil { eigene: Vec::new(), kopien: Vec::new(), konstanten: BTreeSet::new(), von_draussen: BTreeSet::new() })
        .collect();
    for name in &reihenfolge {
        if let Some(teil) = ort(name) {
            plan[teil].eigene.push(name);
        }
    }
    // Was ein anderer Teil braucht, muss nach außen sichtbar sein.
    let mut sichtbar: HashSet<&str> = HashSet::new();
    for (nummer, teil) in plan.iter_mut().enumerate() {
        let mut gesehen: HashSet<&str> = teil.eigene.iter().copied().collect();
        let mut offen: Vec<&str> = teil.eigene.clone();
        if nummer == 0 {
            for name in daten.keys().filter(|name| !privat(name)) {
                gesehen.insert(name);
                offen.push(name);
            }
        }
        while let Some(name) = offen.pop() {
            let quelle: &[&str] = match funktionen.get(name) {
                Some(funktion) => funktion.zeilen,
                None => std::slice::from_ref(&daten[name]),
            };
            for zeile in quelle {
                for (erwaehnt, _) in namen(zeile) {
                    if !gesehen.insert(erwaehnt) {
                        continue;
                    }
                    if klein(erwaehnt) {
                        teil.kopien.push(erwaehnt);
                        offen.push(erwaehnt);
                    } else if privat(erwaehnt) {
                        teil.konstanten.insert(erwaehnt);
                        offen.push(erwaehnt);
                    } else if ort(erwaehnt).is_some() {
                        teil.von_draussen.insert(erwaehnt);
                        sichtbar.insert(erwaehnt);
                    } else if angesagt.contains_key(erwaehnt) {
                        teil.von_draussen.insert(erwaehnt);
                    }
                }
            }
        }
        // Die Kopien in der Reihenfolge des Programms: So hängt der Text eines Teils nicht davon ab,
        // in welcher Reihenfolge sie gefunden wurden.
        let dabei: HashSet<&str> = teil.kopien.iter().copied().collect();
        teil.kopien = reihenfolge.iter().copied().filter(|name| dabei.contains(name)).collect();
    }

    plan.iter()
        .enumerate()
        .map(|(nummer, teil)| {
            let mut aus = String::with_capacity(ir.len() / teile + 4096);
            let mut zeile = |text: &str| {
                aus.push_str(text);
                aus.push('\n');
            };
            for text in &kopf {
                zeile(text);
            }
            // Zwei Texte mit demselben Inhalt heißen jetzt gleich: Jeder steht nur einmal da.
            let konstanten: BTreeSet<String> = teil.konstanten.iter().map(|name| umbenannt(daten[name], &anders).into_owned()).collect();
            for text in &konstanten {
                zeile(text);
            }
            if nummer == 0 {
                for (name, text) in daten.iter().filter(|(name, _)| !privat(name)) {
                    let text = umbenannt(text, &anders);
                    if sichtbar.contains(name) {
                        zeile(&text.replacen(" = internal ", " = dso_local ", 1));
                    } else {
                        zeile(&text);
                    }
                }
            }
            for name in &teil.von_draussen {
                match (angesagt.get(name), funktionen.get(name), daten.get(name)) {
                    (Some(ansage), _, _) => zeile(ansage),
                    (_, Some(funktion), _) => zeile(&funktion.ansage(name)),
                    (_, _, Some(text)) => zeile(&daten_ansage(name, text)),
                    _ => {}
                }
            }
            for name in teil.kopien.iter().chain(&teil.eigene) {
                let funktion = &funktionen[name];
                if sichtbar.contains(name) {
                    zeile(&funktion.zeilen[0].replacen("define internal ", "define dso_local ", 1));
                } else {
                    zeile(funktion.zeilen[0]);
                }
                for text in &funktion.zeilen[1..] {
                    zeile(&umbenannt(text, &anders));
                }
            }
            for text in &schluss {
                zeile(text);
            }
            aus
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBE: &str = r#"; Erzeugt vom OIDA-Compiler.
target triple = "x86_64-w64-windows-gnu"
%s0 = type { i64, ptr }
declare void @oida_schreib(ptr)
declare ptr @oida_text_neu(ptr, i64)
@.text.0 = private unnamed_addr constant [7 x i8] c"Servas\00"
@.text.1 = private unnamed_addr constant [12 x i8] c"a @oida.f.x\00"
@oida.klasse.0 = internal constant { ptr, [1 x ptr] } { ptr @"oida.f.gross_a", [1 x ptr] [ptr @.text.0] }
@oida.zaehler = internal global i64 0
define internal i64 @oida.plus(i64 %a, i64 %b) alwaysinline {
  %c = add i64 %a, %b
  ret i64 %c
}
define internal i64 @oida.winzig(i64 %a) {
  ret i64 %a
}
define internal void @"oida.f.gross_a"(ptr %x) {
  call void @oida_schreib(ptr @.text.0)
  %w = call i64 @oida.winzig(i64 1)
  %n = call i64 @oida.plus(i64 1, i64 2)
  store i64 %n, ptr @oida.zaehler
  call void @"oida.f.gross_b"(ptr %x)
  ret void
}
define internal void @"oida.f.gross_b"(ptr %x) {
  call void @oida_schreib(ptr @.text.1)
  store ptr @oida.winzig, ptr %x
  %n = call i64 @oida.plus(i64 3, i64 4)
  %k = load ptr, ptr @oida.klasse.0
  ret void
}
define i32 @main() {
  call void @"oida.f.gross_a"(ptr null)
  ret i32 0
}
!0 = !{!"oida"}
"#;

    /// Die Probe mit so vielen Füllzeilen in den großen Funktionen, dass sie nicht als klein gelten.
    fn probe() -> String {
        let fuell: String = (0..40).map(|i| format!("  %f{i} = add i64 {i}, 1\n")).collect();
        PROBE.replace("  ret void\n", &format!("{fuell}  ret void\n"))
    }

    #[test]
    fn namen_in_einer_zeile() {
        assert_eq!(namen("  call void @\"oida.f.grüß di\"(ptr @.text.0)"), vec![("@\"oida.f.grüß di\"", true), ("@.text.0", false)]);
        assert_eq!(namen("@.t = private constant [4 x i8] c\"a@b\\00\""), vec![("@.t", false)]);
        assert_eq!(namen("  %x = call i64 @oida.plus(i64 1, i64 2)"), vec![("@oida.plus", true)]);
        assert!(namen("  ret void").is_empty());
    }

    #[test]
    fn typen_und_ansagen() {
        assert_eq!(typ_am_anfang("{ ptr, [1 x ptr] } { ptr null, [1 x ptr] zeroinitializer }"), "{ ptr, [1 x ptr] }");
        assert_eq!(typ_am_anfang("i64 0"), "i64");
        assert_eq!(typ_am_anfang("[7 x i8] c\"Servas\\00\""), "[7 x i8]");
        assert_eq!(daten_ansage("@x", "@x = internal constant { ptr, ptr } { ptr null, ptr null }"), "@x = external constant { ptr, ptr }");
        assert_eq!(daten_ansage("@z", "@z = internal global i64 0"), "@z = external global i64");
        let zeilen = ["define internal %s0 @\"oida.f.a\"(ptr %x, i64 %n) nounwind {", "}"];
        assert_eq!(Funktion { zeilen: &zeilen }.ansage("@\"oida.f.a\""), "declare %s0 @\"oida.f.a\"(ptr %x, i64 %n)");
    }

    #[test]
    fn ein_teil_ist_das_ganze() {
        assert_eq!(zerlege(PROBE, 0), vec![PROBE.to_string()]);
        assert_eq!(stueck_fuer(PROBE, 12, None), 0);
        let gross = "x\n".repeat(26_000);
        assert_eq!(stueck_fuer(&gross, 12, None), STUECK);
        assert_eq!(stueck_fuer(&gross, 1, None), 0);
        assert_eq!(stueck_fuer(&gross, 12, Some(1)), 0);
        assert_eq!(stueck_fuer(&gross, 1, Some(13)), 1000);
    }

    #[test]
    fn jedes_ding_genau_einmal() {
        let ir = probe();
        for (stueck, teile) in [(1000, 1), (60, 2), (30, 3)] {
            let aus = zerlege(&ir, stueck);
            assert_eq!(aus.len(), teile, "bei {stueck} Zeilen je Teil");
            let alle = aus.concat();
            // Jede große Funktion und alles Gemeinsame an Daten steht in genau einem Teil.
            for name in ["@\"oida.f.gross_a\"(", "@\"oida.f.gross_b\"(", "@main("] {
                let (ueberall, angesagt, gerufen) =
                    (alle.matches(&format!(" {name}")).count(), alle.matches(&format!("declare void {name}")).count(), alle.matches(&format!("call void {name}")).count());
                assert_eq!(ueberall - angesagt - gerufen, 1, "{name} bei {teile} Teilen");
            }
            assert_eq!(alle.matches("@oida.zaehler = ").count() - alle.matches("@oida.zaehler = external").count(), 1);
            assert_eq!(alle.matches("@oida.klasse.0 = ").count() - alle.matches("@oida.klasse.0 = external").count(), 1);
            for teil in &aus {
                // Jeder Teil ist ein ganzes Modul: Ziel, Typen, Metadaten.
                assert!(teil.contains("target triple") && teil.contains("%s0 = type") && teil.contains("!0 = !{"), "{teil}");
                // Was ein Teil erwähnt, hat er selbst oder sagt er an.
                for zeile in teil.lines() {
                    for (name, _) in namen(zeile) {
                        let da = teil.lines().any(|z| {
                            (z.starts_with("define ") || z.starts_with("declare ") || z.starts_with('@')) && namen(z).first().map(|n| n.0) == Some(name)
                        });
                        assert!(da, "{name} fehlt in einem Teil ({teile} Teile):\n{teil}");
                    }
                }
            }
        }
    }

    #[test]
    fn kleines_wird_kopiert_und_fremdes_angesagt() {
        let ir = probe();
        let aus = zerlege(&ir, 30);
        let mit_a = aus.iter().find(|t| t.contains("@\"oida.f.gross_a\"(ptr %x) {")).unwrap();
        let mit_b = aus.iter().find(|t| t.contains("@\"oida.f.gross_b\"(ptr %x) {")).unwrap();
        // Die kleine Funktion steht überall, wo sie aufgerufen wird, und bleibt dort für sich.
        assert!(mit_a.contains("define internal i64 @oida.plus(") && mit_b.contains("define internal i64 @oida.plus("));
        // Feste Texte wandern mit und heißen nach ihrem Inhalt; der Name in einem Text ist keine Erwähnung.
        assert!(!aus.concat().contains("@.text."), "{}", aus.concat());
        assert!(mit_a.contains(" = private unnamed_addr constant [7 x i8] c\"Servas\\00\""), "{mit_a}");
        assert!(mit_b.contains(" = private unnamed_addr constant [12 x i8] c\"a @oida.f.x\\00\""), "{mit_b}");
        assert!(!mit_a.contains("a @oida.f.x") && !aus.concat().contains("@oida.f.x ="));
        // gross_b liegt woanders: Dort ist es sichtbar, hier nur angesagt.
        assert!(!std::ptr::eq(mit_a, mit_b));
        assert!(mit_a.contains("declare void @\"oida.f.gross_b\"(ptr %x)"), "{mit_a}");
        assert!(mit_b.contains("define dso_local void @\"oida.f.gross_b\"(ptr %x) {"), "{mit_b}");
        // Die Klasse zeigt auf gross_a: Dessen Adresse wird genommen, es gibt es nur einmal.
        assert_eq!(aus.concat().matches("@\"oida.f.gross_a\"(ptr %x) {").count(), 1);
        // Auch eine winzige Funktion gibt es nur einmal, sobald irgendwo ihre Adresse genommen wird
        // (zwei Kopien hätten zwei Adressen); die anderen Teile sagen sie an.
        assert_eq!(aus.concat().matches("@oida.winzig(i64 %a) {").count(), 1, "{}", aus.concat());
        assert_eq!(aus.concat().matches("declare i64 @oida.winzig(i64 %a)").count(), 1, "{}", aus.concat());
        // Dasselbe Programm ergibt immer dieselben Teile.
        assert_eq!(aus, zerlege(&ir, 30));
        // Ein neuer Text weiter vorne verschiebt die Nummern der anderen: Den Teilen ist das egal.
        let mit_neuem = ir.replace("@.text.1", "@.text.2").replace("@.text.0", "@.text.1").replace(
            "@.text.1 = private",
            "@.text.0 = private unnamed_addr constant [5 x i8] c\"neu\\00\"\n@.text.1 = private",
        );
        assert_eq!(aus, zerlege(&mit_neuem, 30));
    }
}
