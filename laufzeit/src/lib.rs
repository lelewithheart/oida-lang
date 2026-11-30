//! Laufzeitbibliothek von OIDA.
//!
//! Wird als statische Bibliothek gebaut und in jedes OIDA-Programm gelinkt.
//! Der Compiler ruft diese Funktionen aus dem erzeugten LLVM-IR auf; die
//! Namen und Parameter müssen daher zu `uebersetzer/src/irgen.rs` passen.
//!
//! # Threads
//!
//! Die meisten OIDA-Programme laufen in einem einzigen Thread, und dafür ist
//! die Laufzeit gebaut: Ausgabepuffer und Zufall kommen ohne Sperre aus.
//! Startet ein Programm mit `NEBNBEI` weitere Threads (siehe [`nebnbei`]),
//! bekommt jeder davon seinen eigenen Puffer und seinen eigenen Zufall
//! ([`zustand`]). Werte teilen sich zwei Threads nie; darum brauchen auch die
//! Zähler an Texten und Listen keine Sperre.
//!
//! # Texte
//!
//! Ein Text ist ein Zeiger auf einen [`TextKopf`], direkt dahinter stehen die
//! Bytes (UTF-8). Im Kopf steht ein Zähler: wie viele Stellen im Programm den
//! Text gerade brauchen (Referenzzählung). Hochzählen und Herunterzählen macht
//! der erzeugte Code selbst; fällt der Zähler auf 0, ruft er
//! [`oida_text_frei`]. Feste Texte aus dem Programm haben den Zähler -1 und
//! werden nie gezählt und nie freigegeben.
//!
//! # Listen
//!
//! Eine Liste ist ein Zeiger auf einen [`ListenKopf`]: Zähler (wie bei
//! Texten), Länge, Platz und ein Zeiger auf die Elemente. Die Elemente liegen
//! als Werte dicht hintereinander. Wie groß ein Element ist, weiß nur der
//! Compiler; er gibt die Größe bei jedem Aufruf mit. Lesen und Schreiben der
//! Elemente macht der erzeugte Code selbst.

mod dateien;
mod draussen;
mod fehlerart;
// Fenster und Ton reden direkt mit dem System: unter Windows mit Direct2D, DirectWrite und
// waveOut, unter Linux mit Cairo, X11 und ALSA. Für andere Systeme (macOS) gibt es sie noch
// nicht; dort stehen Ersatzfunktionen, die das sagen.
#[cfg(windows)]
mod fenster;
#[cfg(target_os = "linux")]
mod fenster_linux;
#[cfg(not(any(windows, target_os = "linux")))]
mod ohne_fenster;
mod json;
mod kreis;
mod muster;
mod nebnbei;
mod netz;
mod programm;
mod schwach;
mod tabelle;
mod testlauf;
mod zeit;
#[cfg(any(windows, target_os = "linux"))]
mod ton;

use std::alloc::{Layout, alloc, dealloc, handle_alloc_error};
use std::cell::{Cell, UnsafeCell};
use std::cmp::Ordering;
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering as Reihenfolge};

/// Kopf eines Textes. Direkt dahinter stehen `laenge` Bytes.
#[repr(C)]
pub struct TextKopf {
    zaehler: i64,
    laenge: i64,
}

const KOPF_GROESSE: usize = std::mem::size_of::<TextKopf>();

/// Zähler eines Textes, der im Prüfmodus "freigegeben" wurde.
/// Negativ, damit der erzeugte Code ihn wie einen festen Text in Ruhe lässt.
const TOT: i64 = -2;

/// Was ein Thread zwischen den Aufrufen im Kopf behält.
struct Zustand {
    /// Gesammelte Ausgabe, die noch nicht geschrieben ist.
    puffer: Vec<u8>,
    /// Stand des Zufallsgenerators. 0 heißt: noch nicht gestartet.
    zufall: u64,
    /// Wird gerade ein Wert zu einem Text (`KETTN(x)`, `$"{x}"`), geht die Ausgabe hierher statt
    /// hinaus. Ein Stapel, weil das ineinander vorkommen kann.
    fang: Vec<Vec<u8>>,
}

/// Erlaubt eine veränderliche globale Variable ohne Sperre.
struct Einzeln(UnsafeCell<Zustand>);

// SAFETY: Nur das Hauptprogramm verwendet diesen Zustand; jeder weitere
// Thread hat seinen eigenen (siehe `zustand`).
unsafe impl Sync for Einzeln {}

/// Der Zustand des Hauptprogramms.
static HAUPT: Einzeln = Einzeln(UnsafeCell::new(Zustand { puffer: Vec::new(), zufall: 0, fang: Vec::new() }));

/// Hat das Programm je einen weiteren Thread gestartet? Solange nicht, ist alles wie immer.
static MEHRERE: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// In einem Thread, der mit `NEBNBEI` gestartet wurde: sein eigener Zustand. Sonst null.
    static EIGENER: Cell<*mut Zustand> = const { Cell::new(std::ptr::null_mut()) };
}

/// Wird nach jeder Zeile wirklich geschrieben? Im Terminal ja; in eine Datei oder Pipe erst,
/// wenn der Puffer voll ist (das ist viel schneller). Mit mehreren Threads auch immer: So stehen
/// die Zeilen in der Reihenfolge da, in der sie geschrieben wurden, und keine wird zerrissen.
static ZEILENWEISE: AtomicBool = AtomicBool::new(false);

/// Prüfmodus (Umgebungsvariable `OIDA_TEXTE_PRUEFEN`): Texte und Listen
/// werden nicht wirklich freigegeben, sondern als tot markiert. Wird so
/// etwas noch verwendet, bricht das Programm ab; am Ende wird gemeldet,
/// wie viele übrig sind. Damit testet der Compiler seine Referenzzählung.
static PRUEFEN: AtomicBool = AtomicBool::new(false);

/// Im Prüfmodus: wie viele Texte, Listen und Objekte gerade am Heap leben.
static LEBENDE: AtomicI64 = AtomicI64::new(0);

const PUFFER_GROESSE: usize = 64 * 1024;

#[inline(always)]
fn zustand() -> &'static mut Zustand {
    // Der gewöhnliche Fall (nie ein Thread gestartet) bleibt so kurz wie möglich.
    if MEHRERE.load(Reihenfolge::Relaxed) {
        return zustand_mit_threads();
    }
    // SAFETY: Hierher kommt nur das Hauptprogramm, und keine Funktion hier behält
    // den Verweis über einen Aufruf hinaus, der wieder `zustand()` holt.
    unsafe { &mut *HAUPT.0.get() }
}

/// Der Zustand, wenn es mehrere Threads gibt: der eigene, im Hauptprogramm der gewöhnliche.
#[cold]
#[inline(never)]
fn zustand_mit_threads() -> &'static mut Zustand {
    let eigener = EIGENER.get();
    if eigener.is_null() {
        // SAFETY: wie oben, nur das Hauptprogramm hat keinen eigenen.
        unsafe { &mut *HAUPT.0.get() }
    } else {
        // SAFETY: Der Zeiger gehört diesem Thread allein (`thread_beginnt`).
        unsafe { &mut *eigener }
    }
}

#[inline]
fn pruefen() -> bool {
    PRUEFEN.load(Reihenfolge::Relaxed)
}

/// Ein Text, eine Liste oder ein Objekt ist dazugekommen (1) oder freigegeben worden (-1).
#[inline]
fn gezaehlt(um: i64) {
    if pruefen() {
        LEBENDE.fetch_add(um, Reihenfolge::Relaxed);
    }
}

/// Ab jetzt gibt es neben dem Hauptprogramm weitere Threads.
fn es_gibt_mehrere() {
    MEHRERE.store(true, Reihenfolge::SeqCst);
    ZEILENWEISE.store(true, Reihenfolge::SeqCst);
}

/// Am Anfang eines Threads, der mit `NEBNBEI` gestartet wurde: Er bekommt seinen
/// eigenen Ausgabepuffer und seinen eigenen Zufall.
fn thread_beginnt(samen: u64) {
    let eigener = Box::new(Zustand { puffer: Vec::with_capacity(4096), zufall: samen_mischen(samen), fang: Vec::new() });
    EIGENER.set(Box::into_raw(eigener));
}

/// Am Ende so eines Threads: Was er noch zu schreiben hat, kommt hinaus.
fn thread_endet() {
    leeren();
    let eigener = EIGENER.replace(std::ptr::null_mut());
    if !eigener.is_null() {
        // SAFETY: von `thread_beginnt` angelegt, und niemand sonst kennt den Zeiger.
        drop(unsafe { Box::from_raw(eigener) });
    }
}

// -------------------------------------------------------------------- Texte

/// Die Bytes eines Textes.
///
/// # Safety
/// `text` muss auf einen gültigen Text zeigen (vom Compiler oder von
/// [`neuer_text`] erzeugt).
unsafe fn bytes<'a>(text: *const TextKopf) -> &'a [u8] {
    unsafe {
        if (*text).zaehler <= TOT {
            abbruch_compiler("a Text wird no verwendet, obwohl er scho freigebn is");
        }
        let laenge = (*text).laenge as usize;
        std::slice::from_raw_parts((text as *const u8).add(KOPF_GROESSE), laenge)
    }
}

fn layout(laenge: usize) -> Layout {
    Layout::from_size_align(KOPF_GROESSE + laenge, std::mem::align_of::<TextKopf>()).expect("Text zu groß")
}

/// Legt Platz für einen neuen Text mit `laenge` Bytes an (Zähler 1) und gibt
/// den Text und den Anfang seiner Bytes zurück. Die Bytes muss der Aufrufer füllen.
fn neuer_platz(laenge: usize) -> (*mut TextKopf, *mut u8) {
    let layout = layout(laenge);
    unsafe {
        let zeiger = alloc(layout);
        if zeiger.is_null() {
            handle_alloc_error(layout);
        }
        let kopf = zeiger as *mut TextKopf;
        (*kopf).zaehler = 1;
        (*kopf).laenge = laenge as i64;
        gezaehlt(1);
        (kopf, zeiger.add(KOPF_GROESSE))
    }
}

/// Legt einen neuen Text am Heap an.
fn neuer_text(inhalt: &[u8]) -> *mut TextKopf {
    let (text, ziel) = neuer_platz(inhalt.len());
    unsafe { std::ptr::copy_nonoverlapping(inhalt.as_ptr(), ziel, inhalt.len()) };
    text
}

/// Gibt einen Text frei. Der erzeugte Code ruft das auf, sobald der Zähler
/// eines Textes auf 0 gefallen ist.
///
/// # Safety
/// `text` muss ein Text vom Heap sein, den niemand mehr braucht.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_frei(text: *mut TextKopf) {
    unsafe {
        if (*text).zaehler != 0 {
            abbruch_compiler("a Text wird freigebn, obwohl er no braucht wird");
        }
        gezaehlt(-1);
        // Hatte der Text als Fehler eine Art (FEHLA(meldung, art)), geht sie mit ihm.
        fehlerart::vergiss(text);
        if pruefen() {
            (*text).zaehler = TOT;
        } else {
            dealloc(text as *mut u8, layout((*text).laenge as usize));
        }
    }
}

/// Schreibt eine ganze Zahl als Ziffern ans Ende von `puffer` und gibt den
/// beschriebenen Teil zurück. 20 Bytes reichen für jede 64-Bit-Zahl.
fn ziffern(wert: i64, puffer: &mut [u8; 20]) -> &[u8] {
    let mut rest = wert.unsigned_abs();
    let mut i = puffer.len();
    loop {
        i -= 1;
        puffer[i] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    if wert < 0 {
        i -= 1;
        puffer[i] = b'-';
    }
    &puffer[i..]
}

/// Eine Kommazahl sieht immer wie eine aus: 3.0 und nicht 3.
fn kommazoi_als_text(wert: f64) -> String {
    format!("{wert:?}")
}

/// # Safety
/// Beide Zeiger müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_verbinden(a: *const TextKopf, b: *const TextKopf) -> *mut TextKopf {
    let (a, b) = unsafe { (bytes(a), bytes(b)) };
    let (text, ziel) = neuer_platz(a.len() + b.len());
    unsafe {
        std::ptr::copy_nonoverlapping(a.as_ptr(), ziel, a.len());
        std::ptr::copy_nonoverlapping(b.as_ptr(), ziel.add(a.len()), b.len());
    }
    text
}

/// Hängt mehrere Texte in einem Schritt zusammen (für `a + b + c + ...`).
///
/// # Safety
/// `teile` muss auf `anzahl` gültige Texte zeigen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_verbinden_viele(teile: *const *const TextKopf, anzahl: i64) -> *mut TextKopf {
    let teile = unsafe { std::slice::from_raw_parts(teile, anzahl as usize) };
    let laenge: usize = teile.iter().map(|t| unsafe { bytes(*t) }.len()).sum();
    let (text, mut ziel) = neuer_platz(laenge);
    for teil in teile {
        let inhalt = unsafe { bytes(*teil) };
        unsafe {
            std::ptr::copy_nonoverlapping(inhalt.as_ptr(), ziel, inhalt.len());
            ziel = ziel.add(inhalt.len());
        }
    }
    text
}

/// Vergleicht zwei Texte: -1 (a kommt vorher), 0 (gleich) oder 1.
///
/// # Safety
/// Beide Zeiger müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_vergleich(a: *const TextKopf, b: *const TextKopf) -> i32 {
    let (a, b) = unsafe { (bytes(a), bytes(b)) };
    match a.cmp(b) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_zoi_zu_text(wert: i64) -> *mut TextKopf {
    neuer_text(ziffern(wert, &mut [0; 20]))
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_kommazoi_zu_text(wert: f64) -> *mut TextKopf {
    neuer_text(kommazoi_als_text(wert).as_bytes())
}

/// `AUF STÖN(zahl, stellen)`: die Zahl mit genau so vielen Kommastellen, gerundet.
/// Weniger als 0 Stellen gibt es nicht, mehr als 30 auch nicht.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zahl_auf_stellen(wert: f64, stellen: i64) -> *mut TextKopf {
    neuer_text(auf_stellen(wert, stellen).as_bytes())
}

fn auf_stellen(wert: f64, stellen: i64) -> String {
    if !wert.is_finite() {
        return kommazoi_als_text(wert);
    }
    let stellen = stellen.clamp(0, 30) as usize;
    // Die Zahl mit viel mehr Stellen als verlangt, so genau, wie sie im Speicher steht.
    // Gerundet wird dann von Hand: ab der Hälfte weg von der Null, wie bei RUNDN
    // (die Standardbibliothek würde 2.5 auf null Stellen zu 2 machen).
    const MEHR: usize = 40;
    let genau = format!("{:.*}", stellen + MEHR, wert.abs());
    let (vorne, hinten) = genau.split_at(genau.len() - MEHR);
    let mut ziffern: Vec<u8> = vorne.trim_end_matches('.').bytes().collect();
    if hinten.as_bytes()[0] >= b'5' {
        let mut i = ziffern.len();
        loop {
            if i == 0 {
                ziffern.insert(0, b'1');
                break;
            }
            i -= 1;
            match ziffern[i] {
                b'.' => {}
                b'9' => ziffern[i] = b'0',
                ziffer => {
                    ziffern[i] = ziffer + 1;
                    break;
                }
            }
        }
    }
    // Aus -0.004 auf zwei Stellen würde "-0.00": Ein Minus vor lauter Nullen ist Unsinn.
    let nur_nullen = ziffern.iter().all(|b| *b == b'0' || *b == b'.');
    let text = String::from_utf8(ziffern).expect("nur Ziffern und ein Punkt");
    if wert < 0.0 && !nur_nullen { format!("-{text}") } else { text }
}

fn text_zu_zoi(inhalt: &[u8]) -> Option<i64> {
    std::str::from_utf8(inhalt).ok()?.trim().parse().ok()
}

fn text_zu_kommazoi(inhalt: &[u8]) -> Option<f64> {
    std::str::from_utf8(inhalt).ok()?.trim().parse().ok()
}

/// `BYTE(zoi)`: die Zahl als Byte, wenn sie von 0 bis 255 geht; sonst hört das Programm auf.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zu_byte(zahl: i64, zeile: i64) -> u8 {
    match u8::try_from(zahl) {
        Ok(byte) => byte,
        Err(_) => abbruch(zeile, &format!("{zahl} passt ned in a BYTE: Do gehn nur 0 bis 255 eine.")),
    }
}

/// Eine Kommazahl mit 32 Bit zum Ausgeben: die KOMMAZOI, die geschrieben so kurz aussieht wie sie
/// (0.1 statt 0.10000000149011612). Zum Rechnen ist das nichts: Dort gilt der genaue Wert.
#[unsafe(no_mangle)]
pub extern "C" fn oida_komma32_kurz(zahl: f32) -> f64 {
    zahl.to_string().parse().unwrap_or(zahl as f64)
}

/// `ZOI32(zoi)`: die Zahl mit 32 Bit, wenn sie hineinpasst; sonst hört das Programm auf.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zu_zoi32(zahl: i64, zeile: i64) -> i32 {
    match i32::try_from(zahl) {
        Ok(klein) => klein,
        Err(_) => abbruch(zeile, &format!("{zahl} passt ned in 32 Bit: Do gehn nur {} bis {} eine.", i32::MIN, i32::MAX)),
    }
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_zu_zoi(text: *const TextKopf, zeile: i64) -> i64 {
    let inhalt = unsafe { bytes(text) };
    match text_zu_zoi(inhalt) {
        Some(wert) => wert,
        None => abbruch(
            zeile,
            &format!("Aus \"{}\" kaun i ka gaunze Zoi mochn.", String::from_utf8_lossy(inhalt)),
        ),
    }
}

/// `ZOI AUS(text)`: Schreibt die Zahl nach `ziel`. Geht es nicht, kommt der
/// Fehler als neuer Text zurück (sonst null) und in `ziel` steht 0.
///
/// # Safety
/// `text` muss ein gültiger Text sein, `ziel` Platz für eine Zahl.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_als_zoi(text: *const TextKopf, ziel: *mut i64) -> *mut TextKopf {
    let inhalt = unsafe { bytes(text) };
    let wert = text_zu_zoi(inhalt);
    unsafe { *ziel = wert.unwrap_or(0) };
    match wert {
        Some(_) => std::ptr::null_mut(),
        None => neuer_text(
            format!("Aus \"{}\" kaun i ka gaunze Zoi mochn.", String::from_utf8_lossy(inhalt)).as_bytes(),
        ),
    }
}

/// `KOMMAZOI AUS(text)`: wie [`oida_text_als_zoi`], für Kommazahlen.
///
/// # Safety
/// `text` muss ein gültiger Text sein, `ziel` Platz für eine Zahl.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_als_kommazoi(text: *const TextKopf, ziel: *mut f64) -> *mut TextKopf {
    let inhalt = unsafe { bytes(text) };
    let wert = text_zu_kommazoi(inhalt);
    unsafe { *ziel = wert.unwrap_or(0.0) };
    match wert {
        Some(_) => std::ptr::null_mut(),
        None => neuer_text(
            format!("Aus \"{}\" kaun i ka Kommazoi mochn.", String::from_utf8_lossy(inhalt)).as_bytes(),
        ),
    }
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_zu_kommazoi(text: *const TextKopf, zeile: i64) -> f64 {
    let inhalt = unsafe { bytes(text) };
    match text_zu_kommazoi(inhalt) {
        Some(wert) => wert,
        None => abbruch(
            zeile,
            &format!("Aus \"{}\" kaun i ka Kommazoi mochn.", String::from_utf8_lossy(inhalt)),
        ),
    }
}

/// Ein Text als `&str`. Texte in OIDA sind immer gültiges UTF-8.
///
/// # Safety
/// `text` muss ein gültiger Text sein.
unsafe fn als_str<'a>(text: *const TextKopf) -> &'a str {
    std::str::from_utf8(unsafe { bytes(text) }).expect("Texte sind immer UTF-8")
}

/// Anzahl der Zeichen (nicht der Bytes: "Grüß" hat 4).
///
/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_laenge(text: *const TextKopf) -> i64 {
    unsafe { als_str(text) }.chars().count() as i64
}

/// Das Stück eines Textes ab dem Zeichen `von` (gezählt ab 0) mit `anzahl`
/// Zeichen. `anzahl` -1 heißt: bis zum Ende.
fn stueck(text: &str, von: i64, anzahl: i64) -> Result<&str, String> {
    let laenge = text.chars().count() as i64;
    if von < 0 || von > laenge {
        return Err(format!("Der Text hot {laenge} Zeichn, bei {von} kaun des Stickl ned aufaunga."));
    }
    let anzahl = if anzahl == -1 { laenge - von } else { anzahl };
    if anzahl < 0 {
        return Err(format!("A Stickl kaun ned {anzahl} Zeichn laung sei."));
    }
    if von + anzahl > laenge {
        return Err(format!(
            "Der Text hot {laenge} Zeichn, a Stickl ob {von} mit {anzahl} Zeichn geht drüba naus."
        ));
    }
    // Von der Zeichen-Nummer zur Stelle in den Bytes.
    let stelle = |zeichen: i64| text.char_indices().nth(zeichen as usize).map_or(text.len(), |(i, _)| i);
    Ok(&text[stelle(von)..stelle(von + anzahl)])
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_stueck(text: *const TextKopf, von: i64, anzahl: i64, zeile: i64) -> *mut TextKopf {
    match stueck(unsafe { als_str(text) }, von, anzahl) {
        Ok(teil) => neuer_text(teil.as_bytes()),
        Err(meldung) => abbruch(zeile, &meldung),
    }
}

/// Die Stelle (in Zeichen ab 0), an der `gesucht` zum ersten Mal vorkommt, oder -1.
fn suche(text: &str, gesucht: &str) -> i64 {
    match text.find(gesucht) {
        Some(stelle) => text[..stelle].chars().count() as i64,
        None => -1,
    }
}

/// # Safety
/// Beide Zeiger müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_suche(text: *const TextKopf, gesucht: *const TextKopf) -> i64 {
    unsafe { suche(als_str(text), als_str(gesucht)) }
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_gross(text: *const TextKopf) -> *mut TextKopf {
    neuer_text(unsafe { als_str(text) }.to_uppercase().as_bytes())
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_klein(text: *const TextKopf) -> *mut TextKopf {
    neuer_text(unsafe { als_str(text) }.to_lowercase().as_bytes())
}

/// Ohne Leerraum am Anfang und am Ende.
///
/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_gestutzt(text: *const TextKopf) -> *mut TextKopf {
    neuer_text(unsafe { als_str(text) }.trim().as_bytes())
}

/// # Safety
/// Alle drei Zeiger müssen gültige Texte sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_text_ersetzt(
    text: *const TextKopf,
    alt: *const TextKopf,
    neu: *const TextKopf,
    zeile: i64,
) -> *mut TextKopf {
    let (text, alt, neu) = unsafe { (als_str(text), als_str(alt), als_str(neu)) };
    if alt.is_empty() {
        abbruch(zeile, "Nix kaun ma ned ersetzn: Der Text, den i suachn soll, is laar.");
    }
    neuer_text(text.replace(alt, neu).as_bytes())
}

// ------------------------------------------------------------------- Listen

/// Kopf einer Liste. Die Reihenfolge muss zu `%oida.Liste` im erzeugten Code passen.
#[repr(C)]
pub struct ListenKopf {
    zaehler: i64,
    /// Wie viele Elemente drin sind.
    laenge: i64,
    /// Für wie viele Elemente Speicher da ist.
    platz: i64,
    daten: *mut u8,
}

/// Alle Elemente sind auf 8 Bytes ausgerichtet (mehr braucht kein Typ in OIDA).
const ELEMENT_AUSRICHTUNG: usize = 8;

fn daten_layout(platz: i64, groesse: i64) -> Layout {
    let bytes = (platz as usize).checked_mul(groesse as usize).expect("Liste zu groß");
    Layout::from_size_align(bytes, ELEMENT_AUSRICHTUNG).expect("Liste zu groß")
}

/// Speicher für `platz` Elemente. Braucht es keinen (leere Liste oder
/// Elemente ohne Größe), gibt es einen Zeiger, hinter dem nichts liegt.
fn neue_daten(platz: i64, groesse: i64) -> *mut u8 {
    let layout = daten_layout(platz, groesse);
    if layout.size() == 0 {
        return std::ptr::without_provenance_mut(ELEMENT_AUSRICHTUNG);
    }
    let daten = unsafe { alloc(layout) };
    if daten.is_null() {
        handle_alloc_error(layout);
    }
    daten
}

/// Prüft, dass die Liste noch lebt.
unsafe fn liste<'a>(liste: *mut ListenKopf) -> &'a mut ListenKopf {
    let liste = unsafe { &mut *liste };
    if liste.zaehler <= TOT {
        abbruch_compiler("a LISTN wird no verwendet, obwohl sie scho freigebn is");
    }
    liste
}

/// Eine neue, leere Liste mit Platz für `platz` Elemente zu je `groesse` Bytes.
#[unsafe(no_mangle)]
pub extern "C" fn oida_liste_neu(groesse: i64, platz: i64) -> *mut ListenKopf {
    gezaehlt(1);
    Box::into_raw(Box::new(ListenKopf { zaehler: 1, laenge: 0, platz, daten: neue_daten(platz, groesse) }))
}

/// Eine fertige Liste aus ganzen Zahlen: für Funktionen der Laufzeit, die eine
/// `LISTN VON ZOI` zurückgeben.
fn liste_aus_zahlen(zahlen: &[i64]) -> *mut ListenKopf {
    let liste = oida_liste_neu(8, zahlen.len() as i64);
    unsafe {
        std::ptr::copy_nonoverlapping(zahlen.as_ptr(), (*liste).daten as *mut i64, zahlen.len());
        (*liste).laenge = zahlen.len() as i64;
    }
    liste
}

/// Eine fertige Liste aus Texten (`LISTN VON KETTN`). Die Texte gehören der Liste.
fn liste_aus_texten(texte: &[String]) -> *mut ListenKopf {
    let zeiger: Vec<*mut TextKopf> = texte.iter().map(|t| neuer_text(t.as_bytes())).collect();
    let liste = oida_liste_neu(8, zeiger.len() as i64);
    unsafe {
        std::ptr::copy_nonoverlapping(zeiger.as_ptr(), (*liste).daten as *mut *mut TextKopf, zeiger.len());
        (*liste).laenge = zeiger.len() as i64;
    }
    liste
}

/// Macht hinten Platz für ein weiteres Element und gibt zurück, wo es
/// hinkommt. Die Liste ist danach um eins länger; hineinschreiben muss der Aufrufer.
///
/// # Safety
/// `liste` muss eine gültige Liste mit Elementen dieser Größe sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_liste_neuer_platz(liste_zeiger: *mut ListenKopf, groesse: i64) -> *mut u8 {
    let l = unsafe { liste(liste_zeiger) };
    if l.laenge == l.platz {
        // Voll: doppelt so viel Platz holen und alles umziehen.
        let neuer_platz = (l.platz * 2).max(4);
        let neu = neue_daten(neuer_platz, groesse);
        let alt = daten_layout(l.platz, groesse);
        unsafe {
            std::ptr::copy_nonoverlapping(l.daten, neu, (l.laenge * groesse) as usize);
            if alt.size() > 0 {
                dealloc(l.daten, alt);
            }
        }
        l.daten = neu;
        l.platz = neuer_platz;
    }
    let stelle = unsafe { l.daten.add((l.laenge * groesse) as usize) };
    l.laenge += 1;
    stelle
}

/// Nimmt das Element an der Stelle heraus und rückt die dahinter nach.
/// (Was an dem Element hängt, hat der Aufrufer vorher losgelassen.)
///
/// # Safety
/// `liste` muss eine gültige Liste mit Elementen dieser Größe sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_liste_raus(liste_zeiger: *mut ListenKopf, stelle: i64, groesse: i64, zeile: i64) {
    let l = unsafe { liste(liste_zeiger) };
    if stelle < 0 || stelle >= l.laenge {
        oida_fehler_stelle(stelle, l.laenge, zeile);
    }
    let dahinter = (l.laenge - stelle - 1) * groesse;
    unsafe {
        let hier = l.daten.add((stelle * groesse) as usize);
        std::ptr::copy(hier.add(groesse as usize), hier, dahinter as usize);
    }
    l.laenge -= 1;
}

/// Gibt eine Liste frei. Der erzeugte Code ruft das auf, sobald ihr Zähler auf
/// 0 gefallen ist und er die Elemente losgelassen hat.
///
/// # Safety
/// `liste` muss eine Liste sein, die niemand mehr braucht.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_liste_frei(liste_zeiger: *mut ListenKopf, groesse: i64) {
    let l = unsafe { &mut *liste_zeiger };
    if l.zaehler != 0 {
        abbruch_compiler("a LISTN wird freigebn, obwohl sie no braucht wird");
    }
    gezaehlt(-1);
    if pruefen() {
        // Als tot markieren und leeren: Jeder spätere Zugriff fällt dann auf.
        l.zaehler = TOT;
        l.laenge = 0;
        return;
    }
    let layout = daten_layout(l.platz, groesse);
    unsafe {
        if layout.size() > 0 {
            dealloc(l.daten, layout);
        }
        drop(Box::from_raw(liste_zeiger));
    }
}

// -------------------------------------------------------------- Verzeichnis

/// Ein Verzeichnis (Schlüssel -> Wert) am Heap. Die ersten vier Felder kennt
/// auch der erzeugte Code; Länge steht an derselben Stelle wie bei einer Liste.
#[repr(C)]
pub struct WbKopf {
    zaehler: i64,
    laenge: i64,
    /// Die Schlüssel in der Reihenfolge, in der sie dazugekommen sind:
    /// ganze Zahlen, oder Zeiger auf Texte (dann zählt das Verzeichnis die Texte mit).
    schluessel: *mut i64,
    /// Die Werte dazu, dicht hintereinander. Ihre Größe gibt der Compiler mit.
    werte: *mut u8,
    platz: i64,
    text: bool,
    /// Zum schnellen Finden (siehe [`WbIndex`]).
    index: *mut WbIndex,
    /// Wie viele Plätze vorne belegt sind, samt Löchern: Herausnehmen lässt ein Loch, statt alles
    /// dahinter nachrücken zu lassen (siehe [`wb_verdichten`]). Ohne Löcher ist das `laenge`.
    ende: i64,
    /// Wie groß ein Wert ist, in Bytes (das sagt der Compiler bei jedem Hinzufügen und Herausnehmen).
    wert_groesse: i64,
}

/// Der Index eines Verzeichnisses: eine Tabelle mit offener Adressierung. Jeder Platz hält die
/// Prüfsumme eines Schlüssels und seine Stelle in `schluessel` (um eins mehr; 0 heißt leer).
/// Gesucht wird ab dem Platz, den die Prüfsumme sagt, und dann der Reihe nach weiter. So braucht
/// ein Schlüssel keinen eigenen Speicher am Heap, und Suchen heißt meist: ein Platz, ein Vergleich.
#[derive(Default)]
struct WbIndex {
    plaetze: Vec<(u64, usize)>,
    belegt: usize,
    /// Für jeden belegten Platz vorne (bis `ende`): Ist dort ein Loch?
    tot: Vec<bool>,
    loecher: usize,
}

/// Räumt die Löcher weg: Danach liegen die `laenge` Einträge dicht vorne, in ihrer Reihenfolge.
/// Das geschieht, bevor jemand die Einträge der Reihe nach durchgeht (ausgeben, freigeben, die
/// Schlüssel holen, JSON, vergleichen, kopieren) und wenn mehr Löcher als Einträge da sind. Eine
/// Stelle, die `oida_wb_finde` geliefert hat, gilt danach nicht mehr; der erzeugte Code benutzt
/// sie aber immer sofort, bevor so etwas geschehen kann.
unsafe fn wb_verdichten(v: &mut WbKopf) {
    unsafe {
        let index = &mut *v.index;
        if index.loecher == 0 {
            return;
        }
        let g = v.wert_groesse as usize;
        let mut neu = vec![usize::MAX; v.ende as usize];
        let mut j = 0;
        for (i, platz) in neu.iter_mut().enumerate() {
            if !index.tot[i] {
                if i != j {
                    *v.schluessel.add(j) = *v.schluessel.add(i);
                    std::ptr::copy(v.werte.add(i * g), v.werte.add(j * g), g);
                }
                *platz = j;
                j += 1;
            }
        }
        for p in index.plaetze.iter_mut() {
            if p.1 != 0 {
                p.1 = neu[p.1 - 1] + 1;
            }
        }
        index.tot.clear();
        index.tot.resize(j, false);
        index.loecher = 0;
        v.ende = j as i64;
    }
}

/// [`wb_verdichten`] für den erzeugten Code und die anderen Teile der Laufzeit.
///
/// # Safety
/// `zeiger` muss ein Verzeichnis sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_wb_dicht(zeiger: *mut WbKopf) {
    unsafe { wb_verdichten(&mut *zeiger) }
}

impl WbIndex {
    /// Der Platz des Schlüssels mit dieser Prüfsumme, den `gleich` (mit seiner Stelle) erkennt.
    fn suche(&self, summe: u64, mut gleich: impl FnMut(usize) -> bool) -> Option<usize> {
        if self.plaetze.is_empty() {
            return None;
        }
        let maske = self.plaetze.len() - 1;
        let mut i = summe as usize & maske;
        loop {
            let (s, stelle) = self.plaetze[i];
            if stelle == 0 {
                return None;
            }
            if s == summe && gleich(stelle - 1) {
                return Some(i);
            }
            i = (i + 1) & maske;
        }
    }

    fn dazu(&mut self, summe: u64, stelle: usize) {
        // Höchstens drei Viertel voll, sonst werden die Wege beim Suchen lang.
        if (self.belegt + 1) * 4 > self.plaetze.len() * 3 {
            let groesse = (self.plaetze.len() * 2).max(8);
            let alt = std::mem::replace(&mut self.plaetze, vec![(0, 0); groesse]);
            for (s, st) in alt {
                if st != 0 {
                    self.setzen(s, st);
                }
            }
        }
        self.setzen(summe, stelle + 1);
        self.belegt += 1;
    }

    fn setzen(&mut self, summe: u64, stelle_plus_eins: usize) {
        let maske = self.plaetze.len() - 1;
        let mut i = summe as usize & maske;
        while self.plaetze[i].1 != 0 {
            i = (i + 1) & maske;
        }
        self.plaetze[i] = (summe, stelle_plus_eins);
    }

    /// Leert einen Platz. Wer dahinter nur deshalb weiter hinten steht, weil der Platz belegt
    /// war, rückt nach: So bleibt jeder auf seinem Weg zu finden, ohne Grabsteine.
    fn raus(&mut self, mut frei: usize) {
        let maske = self.plaetze.len() - 1;
        let mut j = frei;
        loop {
            j = (j + 1) & maske;
            let (s, st) = self.plaetze[j];
            if st == 0 {
                break;
            }
            let heim = s as usize & maske;
            // Liegt sein Heimplatz (im Kreis gezählt) zwischen dem freien Platz und ihm, bleibt er.
            let bleibt = if frei <= j { frei < heim && heim <= j } else { frei < heim || heim <= j };
            if !bleibt {
                self.plaetze[frei] = self.plaetze[j];
                frei = j;
            }
        }
        self.plaetze[frei] = (0, 0);
        self.belegt -= 1;
    }
}

/// Prüft, dass das Verzeichnis noch lebt.
unsafe fn verzeichnis<'a>(zeiger: *mut WbKopf) -> &'a mut WbKopf {
    let v = unsafe { &mut *zeiger };
    if v.zaehler <= TOT {
        abbruch_compiler("a VAZEICHNIS wird no verwendet, obwohl's scho freigebn is");
    }
    v
}

/// Die Prüfsumme eines Schlüssels. Texte zählen nach ihrem Inhalt (FNV-1a).
unsafe fn wb_summe(text: bool, schluessel: i64) -> u64 {
    if !text {
        // Gemischt, damit auch die unteren Bits taugen: Der Index nimmt die Summe mit einer Maske.
        let x = (schluessel as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        return x ^ (x >> 32);
    }
    let mut summe: u64 = 0xcbf2_9ce4_8422_2325;
    for b in unsafe { bytes(schluessel as *const TextKopf) } {
        summe = (summe ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    summe
}

unsafe fn wb_gleich(text: bool, a: i64, b: i64) -> bool {
    if text { unsafe { bytes(a as *const TextKopf) == bytes(b as *const TextKopf) } } else { a == b }
}

fn schluessel_layout(platz: i64) -> Layout {
    Layout::array::<i64>(platz as usize).expect("Verzeichnis zu groß")
}

/// Ein Text wird an einer weiteren Stelle gebraucht (feste Texte werden nicht gezählt).
unsafe fn text_behalten(text: *mut TextKopf) {
    unsafe {
        if (*text).zaehler >= 0 {
            (*text).zaehler += 1;
        }
    }
}

unsafe fn text_loslassen(text: *mut TextKopf) {
    unsafe {
        if (*text).zaehler > 0 {
            (*text).zaehler -= 1;
            if (*text).zaehler == 0 {
                oida_text_frei(text);
            }
        }
    }
}

/// Ein neues, leeres Verzeichnis. `text` sagt, ob die Schlüssel Texte sind (sonst ganze Zahlen).
#[unsafe(no_mangle)]
pub extern "C" fn oida_wb_neu(text: i64) -> *mut WbKopf {
    gezaehlt(1);
    Box::into_raw(Box::new(WbKopf {
        zaehler: 1,
        laenge: 0,
        schluessel: std::ptr::NonNull::dangling().as_ptr(),
        werte: std::ptr::without_provenance_mut(ELEMENT_AUSRICHTUNG),
        platz: 0,
        text: text != 0,
        index: Box::into_raw(Box::default()),
        ende: 0,
        wert_groesse: 0,
    }))
}

/// An welcher Stelle der Schlüssel steht, oder -1.
///
/// # Safety
/// `zeiger` muss ein gültiges Verzeichnis sein und `schluessel` zu seiner Art passen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_wb_finde(zeiger: *mut WbKopf, schluessel: i64) -> i64 {
    unsafe {
        let v = verzeichnis(zeiger);
        let summe = wb_summe(v.text, schluessel);
        let (text, alle) = (v.text, v.schluessel);
        let index = &*v.index;
        match index.suche(summe, |stelle| wb_gleich(text, *alle.add(stelle), schluessel)) {
            Some(platz) => (index.plaetze[platz].1 - 1) as i64,
            None => -1,
        }
    }
}

/// Hängt einen neuen Schlüssel an und gibt seine Stelle zurück. Den Wert
/// schreibt der Aufrufer dorthin. (Dass es den Schlüssel noch nicht gibt,
/// hat er vorher mit [`oida_wb_finde`] geprüft.)
///
/// # Safety
/// `zeiger` muss ein gültiges Verzeichnis mit Werten dieser Größe sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_wb_dazu(zeiger: *mut WbKopf, schluessel: i64, groesse: i64) -> i64 {
    unsafe {
        let v = verzeichnis(zeiger);
        v.wert_groesse = groesse;
        // Voll, aber ein Viertel sind Löcher: aufräumen statt wachsen.
        if v.ende == v.platz && (*v.index).loecher > 0 && (*v.index).loecher * 4 >= v.platz as usize {
            wb_verdichten(v);
        }
        if v.ende == v.platz {
            // Voll: doppelt so viel Platz holen und alles umziehen.
            let neuer_platz = (v.platz * 2).max(4);
            let schluessel_neu = alloc(schluessel_layout(neuer_platz)) as *mut i64;
            if schluessel_neu.is_null() {
                handle_alloc_error(schluessel_layout(neuer_platz));
            }
            let werte_neu = neue_daten(neuer_platz, groesse);
            std::ptr::copy_nonoverlapping(v.schluessel, schluessel_neu, v.ende as usize);
            std::ptr::copy_nonoverlapping(v.werte, werte_neu, (v.ende * groesse) as usize);
            if v.platz > 0 {
                dealloc(v.schluessel as *mut u8, schluessel_layout(v.platz));
                let alt = daten_layout(v.platz, groesse);
                if alt.size() > 0 {
                    dealloc(v.werte, alt);
                }
            }
            v.schluessel = schluessel_neu;
            v.werte = werte_neu;
            v.platz = neuer_platz;
        }
        let stelle = v.ende as usize;
        *v.schluessel.add(stelle) = schluessel;
        if v.text {
            text_behalten(schluessel as *mut TextKopf);
        }
        (*v.index).dazu(wb_summe(v.text, schluessel), stelle);
        (*v.index).tot.push(false);
        v.ende += 1;
        v.laenge += 1;
        stelle as i64
    }
}

/// Nimmt den Eintrag an der Stelle heraus. Er hinterlässt ein Loch; nachgerückt wird erst
/// gesammelt (siehe [`wb_verdichten`]). So kostet Herausnehmen nicht mehr, je größer das
/// Verzeichnis ist. (Was am Wert hängt, hat der Aufrufer vorher losgelassen.)
///
/// # Safety
/// `zeiger` muss ein gültiges Verzeichnis mit Werten dieser Größe sein, `stelle` eine Stelle darin.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_wb_raus(zeiger: *mut WbKopf, stelle: i64, groesse: i64) {
    unsafe {
        let v = verzeichnis(zeiger);
        v.wert_groesse = groesse;
        let stelle = stelle as usize;
        let schluessel = *v.schluessel.add(stelle);
        let summe = wb_summe(v.text, schluessel);
        let index = &mut *v.index;
        if let Some(platz) = index.suche(summe, |s| s == stelle) {
            index.raus(platz);
        }
        index.tot[stelle] = true;
        index.loecher += 1;
        v.laenge -= 1;
        if v.text {
            text_loslassen(schluessel as *mut TextKopf);
        }
        // Löcher ganz hinten braucht niemand.
        while v.ende > 0 && index.tot[(v.ende - 1) as usize] {
            index.tot.pop();
            index.loecher -= 1;
            v.ende -= 1;
        }
        // Mehr Löcher als Einträge: aufräumen. Weil das erst nach so vielen Herausnahmen
        // geschieht, wie Einträge übrig sind, kostet es im Mittel je Herausnahme wenig.
        if index.loecher > 16 && index.loecher > v.laenge as usize {
            wb_verdichten(v);
        }
    }
}

/// Die Schlüssel als neue Liste, in der Reihenfolge, in der sie dazugekommen sind.
///
/// # Safety
/// `zeiger` muss ein gültiges Verzeichnis sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_wb_schluessel(zeiger: *mut WbKopf) -> *mut ListenKopf {
    unsafe {
        let v = verzeichnis(zeiger);
        wb_verdichten(v);
        let liste = oida_liste_neu(8, v.laenge);
        std::ptr::copy_nonoverlapping(v.schluessel, (*liste).daten as *mut i64, v.laenge as usize);
        (*liste).laenge = v.laenge;
        if v.text {
            for i in 0..v.laenge as usize {
                text_behalten(*v.schluessel.add(i) as *mut TextKopf);
            }
        }
        liste
    }
}

/// Gibt ein Verzeichnis frei. Der erzeugte Code ruft das auf, sobald der
/// Zähler auf 0 gefallen ist und er die Werte losgelassen hat.
///
/// # Safety
/// `zeiger` muss ein Verzeichnis mit Werten dieser Größe sein, das niemand mehr braucht.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_wb_frei(zeiger: *mut WbKopf, groesse: i64) {
    unsafe {
        let v = &mut *zeiger;
        if v.zaehler != 0 {
            abbruch_compiler("a VAZEICHNIS wird freigebn, obwohl's no braucht wird");
        }
        v.wert_groesse = groesse;
        wb_verdichten(v);
        if v.text {
            for i in 0..v.laenge as usize {
                text_loslassen(*v.schluessel.add(i) as *mut TextKopf);
            }
        }
        gezaehlt(-1);
        if pruefen() {
            // Als tot markieren und leeren: Jeder spätere Zugriff fällt dann auf.
            v.zaehler = TOT;
            v.laenge = 0;
            return;
        }
        if v.platz > 0 {
            dealloc(v.schluessel as *mut u8, schluessel_layout(v.platz));
            let layout = daten_layout(v.platz, groesse);
            if layout.size() > 0 {
                dealloc(v.werte, layout);
            }
        }
        drop(Box::from_raw(v.index));
        drop(Box::from_raw(zeiger));
    }
}

// ------------------------------------------------------------------ Objekte

/// So beginnt jedes Objekt einer Klasse: Zähler, dann der Zeiger auf die
/// Angaben zur Klasse. Dahinter liegen die Felder; die kennt nur der Compiler.
#[repr(C)]
struct ObjektKopf {
    zaehler: i64,
    klasse: *const u8,
}

fn objekt_layout(groesse: i64) -> Layout {
    Layout::from_size_align(groesse as usize, std::mem::align_of::<ObjektKopf>()).expect("Objekt zu groß")
}

/// Legt Speicher für ein neues Objekt mit `groesse` Bytes an (Zähler 1). Die
/// Angaben zur Klasse und die Felder trägt der erzeugte Code ein.
#[unsafe(no_mangle)]
pub extern "C" fn oida_objekt_neu(groesse: i64) -> *mut u8 {
    // Haben sich genug Objekte angesammelt, die in einem Kreis hängen könnten, wird jetzt nachgeschaut.
    kreis::vielleicht_sammeln();
    let layout = objekt_layout(groesse);
    unsafe {
        let zeiger = alloc(layout);
        if zeiger.is_null() {
            handle_alloc_error(layout);
        }
        (*(zeiger as *mut ObjektKopf)).zaehler = 1;
        gezaehlt(1);
        zeiger
    }
}

/// Dorthin zeigt im Prüfmodus alles, was ein freigegebenes Objekt über seine
/// Klasse wusste (freigeben, ausgeben, Sprungtabelle).
extern "C" fn objekt_tot() {
    abbruch_compiler("a Objekt wird no verwendet, obwohl's scho freigebn is");
}

static TOTE_KLASSE: [extern "C" fn(); 256] = [objekt_tot; 256];

/// Gibt ein Objekt frei. Der erzeugte Code ruft das auf, sobald der Zähler auf
/// 0 gefallen ist und er losgelassen hat, was in den Feldern steckt.
///
/// # Safety
/// `objekt` muss ein Objekt dieser Größe sein, das niemand mehr braucht.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_objekt_frei(objekt: *mut u8, groesse: i64) {
    unsafe {
        let kopf = objekt as *mut ObjektKopf;
        if (*kopf).zaehler != 0 {
            abbruch_compiler("a Objekt wird freigebn, obwohl's no braucht wird");
        }
        gezaehlt(-1);
        // Zeigt ein Feld mit SCHWOCH auf das Objekt, liest es ab jetzt NIX.
        schwach::objekt_weg(objekt);
        if pruefen() {
            // Als tot markieren und die Felder überschreiben: Wer das Objekt
            // noch verwendet, fällt auf.
            (*kopf).zaehler = TOT;
            (*kopf).klasse = TOTE_KLASSE.as_ptr() as *const u8;
            let kopf_groesse = std::mem::size_of::<ObjektKopf>();
            std::ptr::write_bytes(objekt.add(kopf_groesse), 0xDD, groesse as usize - kopf_groesse);
        } else {
            dealloc(objekt, objekt_layout(groesse));
        }
    }
}

// ------------------------------------------------------------------- Zufall

/// Macht aus einem beliebigen Startwert einen guten, der nie 0 ist (SplitMix64).
fn samen_mischen(samen: u64) -> u64 {
    let mut z = samen.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)).max(1)
}

/// Die nächste Zufallszahl (xorshift64*). Ohne SOMEN startet die Folge bei
/// jedem Lauf anders.
fn zufallszahl() -> u64 {
    let z = zustand();
    if z.zufall == 0 {
        let zeit = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        z.zufall = samen_mischen(zeit ^ (u64::from(std::process::id()) << 32));
    }
    let mut x = z.zufall;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    z.zufall = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Eine Kommazahl von 0 bis unter 1.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zufall() -> f64 {
    (zufallszahl() >> 11) as f64 / (1u64 << 53) as f64
}

/// Eine ganze Zahl von `von` bis einschließlich `bis`.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zufall_zoi(von: i64, bis: i64, zeile: i64) -> i64 {
    if von > bis {
        abbruch(zeile, &format!("Zufoi von {von} bis {bis} geht ned: De erste Zoi is größa ois de zweite."));
    }
    let breite = (i128::from(bis) - i128::from(von) + 1) as u128;
    (i128::from(von) + (u128::from(zufallszahl()) % breite) as i128) as i64
}

/// Legt den Startwert fest: Danach kommt immer dieselbe Folge.
#[unsafe(no_mangle)]
pub extern "C" fn oida_zufall_samen(samen: i64) {
    zustand().zufall = samen_mischen(samen as u64);
}

// ------------------------------------------------------------------ Ausgabe

/// Schreibt den Puffer wirklich hinaus.
fn leeren() {
    puffer_leeren(&mut zustand().puffer);
}

/// Schreibt die fertigen Zeilen hinaus; eine angefangene bleibt im Puffer. Das passiert, bevor
/// ein Thread auf einen anderen wartet: Was er geschrieben hat, soll dastehen, aber eine Zeile,
/// an der er noch schreibt (`SCHREIB("do:", hol_aussa(k))`), soll kein anderer zerreißen.
fn zeilen_leeren() {
    let puffer = &mut zustand().puffer;
    let Some(ende) = puffer.iter().rposition(|b| *b == b'\n') else { return };
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(&puffer[..=ende]);
    let _ = stdout.flush();
    puffer.drain(..=ende);
}

fn puffer_leeren(puffer: &mut Vec<u8>) {
    if puffer.is_empty() {
        return;
    }
    let mut stdout = std::io::stdout().lock();
    // Ist die Ausgabe zu (zum Beispiel "| head"), gibt es nichts mehr zu tun.
    let _ = stdout.write_all(puffer);
    let _ = stdout.flush();
    puffer.clear();
}

fn schreib(inhalt: &[u8]) {
    let z = zustand();
    if let Some(fang) = z.fang.last_mut() {
        fang.extend_from_slice(inhalt);
        return;
    }
    let puffer = &mut z.puffer;
    if puffer.len() + inhalt.len() > PUFFER_GROESSE {
        puffer_leeren(puffer);
    }
    puffer.extend_from_slice(inhalt);
}

/// Wird am Anfang von jedem Programm aufgerufen.
#[unsafe(no_mangle)]
pub extern "C" fn oida_start() {
    let z = zustand();
    z.puffer.reserve(PUFFER_GROESSE);
    ZEILENWEISE.store(std::io::stdout().is_terminal(), Reihenfolge::Relaxed);
    PRUEFEN.store(std::env::var_os("OIDA_TEXTE_PRUEFEN").is_some_and(|w| !w.is_empty()), Reihenfolge::Relaxed);
    // Mit OIDA_SOMEN=<zahl> kommt bei jedem Lauf derselbe Zufall (für Tests).
    if let Some(samen) = std::env::var("OIDA_SOMEN").ok().and_then(|w| w.trim().parse::<i64>().ok()) {
        z.zufall = samen_mischen(samen as u64);
    }
}

/// Wird am Ende von jedem Programm aufgerufen.
#[unsafe(no_mangle)]
pub extern "C" fn oida_ende() {
    // Was noch in einem Topf liegt und was jetzt noch im Kreis aufeinander zeigt, braucht niemand mehr.
    nebnbei::toepfe_leeren();
    kreis::sammeln();
    leeren();
    netz::aufraeumen();
    // Dateien, die noch zum Schreiben offen sind, bekommen ihren Rest.
    dateien::alles_zu();
    if pruefen() {
        eprintln!("OIDA: {} Texte, Listen und Objekte übrig", LEBENDE.load(Reihenfolge::SeqCst));
    }
    #[cfg(any(windows, target_os = "linux"))]
    fenster_und_ton_berichten();
}

/// Was die Tests über Fenster und Ton wissen wollen (`OIDA_FENSTER_PRUEFEN`, `OIDA_TON_PRUEFEN`).
#[cfg(any(windows, target_os = "linux"))]
fn fenster_und_ton_berichten() {
    #[cfg(windows)]
    if std::env::var_os("OIDA_FENSTER_PRUEFEN").is_some_and(|w| !w.is_empty()) {
        use std::sync::atomic::Ordering;
        let bilder = fenster::GEZAEHLTE_BILDER.load(Ordering::Relaxed);
        let ms = |nanos: u64| nanos as f64 / 1e6;
        let mittel = |summe: u64| if bilder == 0 { 0.0 } else { ms(summe) / bilder as f64 };
        eprintln!(
            "OIDA: {bilder} Büda; Rechnen und Zeichnen im Schnitt {:.2} ms, am längsten {:.2} ms, {} moi üba 16 ms; Auzeign im Schnitt {:.2} ms",
            mittel(fenster::ARBEIT_SUMME.load(Ordering::Relaxed)),
            ms(fenster::ARBEIT_LAENGSTE.load(Ordering::Relaxed)),
            fenster::ARBEIT_UEBER.load(Ordering::Relaxed),
            mittel(fenster::ANZEIGEN_SUMME.load(Ordering::Relaxed)),
        );
        if std::env::var_os("OIDA_FENSTER_PRUEFEN").is_some_and(|w| w == "2") {
            eprintln!("OIDA: wo de Zeit beim Zeichnen bleibt:\n{}", fenster::uhren_bericht(bilder));
        }
    }
    if std::env::var_os("OIDA_TON_PRUEFEN").is_some_and(|w| !w.is_empty()) {
        use std::sync::atomic::Ordering;
        eprintln!(
            "OIDA: {} Tonstücke hot {} gnumma, {} davon mit Ton",
            ton::ANGENOMMEN.load(Ordering::Relaxed),
            if cfg!(windows) { "Windows" } else { "de Tonausgab" },
            ton::MIT_TON.load(Ordering::Relaxed)
        );
    }
}

/// Liest eine Zeile von der Eingabe (ohne den Zeilenumbruch). `frage` wird
/// vorher ausgegeben, wenn sie nicht null ist. Am Ende der Eingabe kommt ein
/// leerer Text.
///
/// # Safety
/// `frage` muss null oder ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_lies(frage: *const TextKopf) -> *mut TextKopf {
    if !frage.is_null() {
        schreib(unsafe { bytes(frage) });
    }
    // Was bisher geschrieben wurde, muss am Bildschirm stehen, bevor gewartet wird.
    leeren();
    let mut zeile = String::new();
    let _ = std::io::stdin().read_line(&mut zeile);
    neuer_text(zeile.trim_end_matches(['\n', '\r']).as_bytes())
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_schreib_zoi(wert: i64) {
    schreib(ziffern(wert, &mut [0; 20]));
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_schreib_kommazoi(wert: f64) {
    schreib(kommazoi_als_text(wert).as_bytes());
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_schreib_text(text: *const TextKopf) {
    schreib(unsafe { bytes(text) });
}

/// Ein Text in Anführungszeichen: So stehen Texte in Listen und Strukturen da.
///
/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_schreib_text_zitiert(text: *const TextKopf) {
    schreib(b"\"");
    schreib(unsafe { bytes(text) });
    schreib(b"\"");
}

/// Ab jetzt wird, was ausgegeben würde, zu einem Text gesammelt (für `KETTN(x)` bei Werten,
/// die keinen eigenen Weg zum Text haben: Strukturen, Listen, Objekte ...). Siehe [`oida_text_fangen_aus`].
#[unsafe(no_mangle)]
pub extern "C" fn oida_text_fangen_an() {
    zustand().fang.push(Vec::new());
}

/// Der Text, der seit [`oida_text_fangen_an`] gesammelt wurde; die Ausgabe geht wieder hinaus.
#[unsafe(no_mangle)]
pub extern "C" fn oida_text_fangen_aus() -> *mut TextKopf {
    let gesammelt = zustand().fang.pop().unwrap_or_default();
    neuer_text(&gesammelt)
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_schreib_leer() {
    schreib(b" ");
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_schreib_zeilenende() {
    schreib(b"\n");
    if ZEILENWEISE.load(Reihenfolge::Relaxed) {
        leeren();
    }
}

// ------------------------------------------------------------------- Fehler

/// Für den Debugger: Hier kommt jedes Programm vorbei, das wegen eines Fehlers aufhört, nachdem
/// die Meldung dasteht und bevor es endet. Schaut ein Debugger zu, hält das Programm an dieser
/// Stelle an (wie an einem Haltepunkt): Dann sieht man noch, wo es steht und was in den
/// Variablen ist. Ohne Debugger passiert hier nichts.
#[unsafe(no_mangle)]
#[inline(never)]
pub extern "C" fn oida_debug_abbruch() {
    if debugger_schaut_zu() {
        // Der Befehl, mit dem auch ein Debugger selbst ein Programm anhält. Er steht hier und
        // nicht in einer Funktion des Systems, damit im Aufrufstapel nichts Fremdes obenauf liegt.
        #[cfg(target_arch = "x86_64")]
        unsafe {
            std::arch::asm!("int3");
        }
    }
}

#[cfg(windows)]
fn debugger_schaut_zu() -> bool {
    unsafe extern "system" {
        fn IsDebuggerPresent() -> i32;
    }
    unsafe { IsDebuggerPresent() != 0 }
}

/// Unter Linux steht in `/proc/self/status`, welcher Prozess diesen hier beobachtet (0: keiner).
#[cfg(not(windows))]
fn debugger_schaut_zu() -> bool {
    let Ok(stand) = std::fs::read_to_string("/proc/self/status") else { return false };
    stand.lines().filter_map(|z| z.strip_prefix("TracerPid:")).any(|pid| pid.trim() != "0")
}

/// Bricht das Programm mit einer Meldung ab.
fn abbruch(zeile: i64, meldung: &str) -> ! {
    leeren();
    eprintln!("Heast! Zeile {zeile}: {meldung}");
    oida_debug_abbruch();
    netz::aufraeumen();
    std::process::exit(1);
}

/// Bricht mit einer Meldung ab, zu der es keine Zeile gibt (aus einer Funktion der Bibliothek).
fn abbruch_ohne_zeile(meldung: &str) -> ! {
    leeren();
    eprintln!("Heast! {meldung}");
    oida_debug_abbruch();
    netz::aufraeumen();
    std::process::exit(1);
}

/// Bricht ab, weil der Compiler falschen Code erzeugt hat (sollte nie vorkommen).
fn abbruch_compiler(meldung: &str) -> ! {
    leeren();
    eprintln!("Heast! Des is a Fehler im OIDA-Compiler, ned in deim Programm: {meldung}.");
    oida_debug_abbruch();
    std::process::exit(70);
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_fehler_durch_null(zeile: i64) -> ! {
    abbruch(zeile, "Durch nix kaun ma ned teilen.");
}

/// Eine ganze Zahl ist beim Rechnen größer oder kleiner geworden, als in 64 Bit passt.
#[unsafe(no_mangle)]
pub extern "C" fn oida_fehler_ueberlauf(zeile: i64) -> ! {
    abbruch(zeile, "De Zoi is z'groß wuan, de geht si in ana ZOI nimma aus (mehr ois 64 Bit).");
}

/// Zugriff auf eine Stelle, die es in der Liste nicht gibt.
#[unsafe(no_mangle)]
pub extern "C" fn oida_fehler_stelle(stelle: i64, laenge: i64, zeile: i64) -> ! {
    let meldung = match laenge {
        0 => format!("De LISTN is laar, a Stö {stelle} gibt's ned."),
        1 => format!("De LISTN hot nur a Element (de Stö 0), a Stö {stelle} gibt's ned."),
        n => format!("De LISTN hot {n} Elemente (Stön 0 bis {}), a Stö {stelle} gibt's ned.", n - 1),
    };
    abbruch(zeile, &meldung);
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_fehler_schritt_null(zeile: i64) -> ! {
    abbruch(zeile, "A Zöhschleifn mit Schritt 0 kummt nie weida.");
}

/// Tests, die Verbindungen aufmachen oder Programme starten, laufen einer nach dem anderen.
/// Zwei Gründe: Sonst schnappt sich einer den Port, den ein anderer gerade freigegeben hat und
/// für unbesetzt hält. Und unter Linux erbt ein Programm, das gerade gestartet wird, für einen
/// Augenblick alle offenen Verbindungen: Ein Horcher, der hier schon zu ist, nimmt dann dort
/// noch eine Verbindung an.
#[cfg(test)]
pub(crate) fn test_allein() -> std::sync::MutexGuard<'static, ()> {
    static NACHEINANDER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    NACHEINANDER.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kleine_zahlentypen() {
        assert_eq!((oida_zu_byte(0, 1), oida_zu_byte(255, 1)), (0, 255));
        assert_eq!((oida_zu_zoi32(-2_147_483_648, 1), oida_zu_zoi32(2_147_483_647, 1)), (i32::MIN, i32::MAX));
        // Zum Ausgeben so kurz wie hingeschrieben; was sich genau darstellen lässt, bleibt gleich.
        assert_eq!((oida_komma32_kurz(0.1), oida_komma32_kurz(0.5), oida_komma32_kurz(-3.25)), (0.1, 0.5, -3.25));
        assert!(oida_komma32_kurz(f32::NAN).is_nan() && oida_komma32_kurz(f32::INFINITY).is_infinite());
    }

    fn inhalt(text: *const TextKopf) -> String {
        String::from_utf8(unsafe { bytes(text) }.to_vec()).unwrap()
    }

    #[test]
    fn neuer_text_merkt_sich_den_inhalt() {
        let t = neuer_text("Grüß di".as_bytes());
        assert_eq!(inhalt(t), "Grüß di");
        assert_eq!(unsafe { (*t).laenge }, "Grüß di".len() as i64);
        assert_eq!(unsafe { (*t).zaehler }, 1);
    }

    #[test]
    fn leerer_text() {
        assert_eq!(inhalt(neuer_text(b"")), "");
    }

    #[test]
    fn verbinden() {
        let a = neuer_text(b"Servas ");
        let b = neuer_text(b"Oida");
        assert_eq!(inhalt(unsafe { oida_text_verbinden(a, b) }), "Servas Oida");
    }

    #[test]
    fn viele_verbinden() {
        let teile = [neuer_text(b"a") as *const TextKopf, neuer_text(b""), neuer_text(b"bc"), neuer_text(b"d")];
        assert_eq!(inhalt(unsafe { oida_text_verbinden_viele(teile.as_ptr(), 4) }), "abcd");
        assert_eq!(inhalt(unsafe { oida_text_verbinden_viele(teile.as_ptr(), 0) }), "");
    }

    #[test]
    fn vergleich() {
        let a = neuer_text(b"Apfel");
        let b = neuer_text(b"Birn");
        unsafe {
            assert_eq!(oida_text_vergleich(a, b), -1);
            assert_eq!(oida_text_vergleich(b, a), 1);
            assert_eq!(oida_text_vergleich(a, a), 0);
        }
    }

    #[test]
    fn zahlen_zu_text() {
        assert_eq!(inhalt(oida_zoi_zu_text(-42)), "-42");
        assert_eq!(inhalt(oida_zoi_zu_text(0)), "0");
        assert_eq!(inhalt(oida_zoi_zu_text(i64::MAX)), "9223372036854775807");
        assert_eq!(inhalt(oida_zoi_zu_text(i64::MIN)), "-9223372036854775808");
        assert_eq!(auf_stellen(3.14159, 2), "3.14");
        assert_eq!(auf_stellen(2.0, 2), "2.00");
        // Ab der Hälfte weg von der Null, wie RUNDN.
        assert_eq!(auf_stellen(2.5, 0), "3");
        assert_eq!(auf_stellen(3.5, 0), "4");
        assert_eq!(auf_stellen(-2.5, 0), "-3");
        assert_eq!(auf_stellen(0.125, 2), "0.13");
        assert_eq!(auf_stellen(0.4999, 0), "0");
        // Der Übertrag geht durch alle Neuner und über den Punkt.
        assert_eq!(auf_stellen(9.99, 1), "10.0");
        assert_eq!(auf_stellen(999.5, 0), "1000");
        // 1.005 steht im Speicher als 1.00499999...: Das wird ehrlich abgerundet.
        assert_eq!(auf_stellen(1.005, 2), "1.00");
        assert_eq!(auf_stellen(-1.005, 1), "-1.0");
        assert_eq!(auf_stellen(1234.5678, 1), "1234.6");
        // Kein Minus vor lauter Nullen, keine Stellen unter 0, nicht endlos viele.
        assert_eq!(auf_stellen(-0.004, 2), "0.00");
        assert_eq!(auf_stellen(7.9, -3), "8");
        assert_eq!(auf_stellen(1.0, 1000).len(), 32);
        assert_eq!(inhalt(oida_zahl_auf_stellen(0.1 + 0.2, 3)), "0.300");
        assert_eq!(inhalt(oida_kommazoi_zu_text(3.0)), "3.0");
        assert_eq!(inhalt(oida_kommazoi_zu_text(2.5)), "2.5");
    }

    #[test]
    fn ziffern_wie_die_standardbibliothek() {
        for wert in [0, 1, -1, 9, 10, 99, 100, 12345, -98765, i64::MAX, i64::MIN, i64::MIN + 1] {
            assert_eq!(ziffern(wert, &mut [0; 20]), wert.to_string().as_bytes());
        }
    }

    #[test]
    fn stueck_zaehlt_zeichen_nicht_bytes() {
        assert_eq!(stueck("Grüß di", 0, 4), Ok("Grüß"));
        assert_eq!(stueck("Grüß di", 2, -1), Ok("üß di"));
        assert_eq!(stueck("Grüß di", 7, -1), Ok(""));
        assert_eq!(stueck("abc", 1, 0), Ok(""));
        assert!(stueck("abc", 4, -1).unwrap_err().contains("hot 3 Zeichn"));
        assert!(stueck("abc", -1, 1).is_err());
        assert!(stueck("abc", 1, 3).unwrap_err().contains("geht drüba naus"));
        assert!(stueck("abc", 1, -2).is_err());
    }

    #[test]
    fn suche_zaehlt_zeichen() {
        assert_eq!(suche("Grüß di", "di"), 5);
        assert_eq!(suche("Grüß di", "G"), 0);
        assert_eq!(suche("Grüß di", "x"), -1);
        assert_eq!(suche("abc", ""), 0);
    }

    #[test]
    fn zufall_mit_samen_ist_immer_gleich() {
        oida_zufall_samen(42);
        let erste: Vec<i64> = (0..5).map(|_| oida_zufall_zoi(1, 6, 0)).collect();
        oida_zufall_samen(42);
        let zweite: Vec<i64> = (0..5).map(|_| oida_zufall_zoi(1, 6, 0)).collect();
        assert_eq!(erste, zweite);
        assert!(erste.iter().all(|w| (1..=6).contains(w)));
        for _ in 0..1000 {
            let k = oida_zufall();
            assert!((0.0..1.0).contains(&k));
        }
        // Auch der ganze Bereich der 64-Bit-Zahlen geht.
        let _ = oida_zufall_zoi(i64::MIN, i64::MAX, 0);
        assert_eq!(oida_zufall_zoi(7, 7, 0), 7);
    }

    #[test]
    fn liste_waechst_und_schrumpft() {
        // Eine Liste von i64 (8 Bytes je Element), so wie der erzeugte Code sie benutzt.
        let l = oida_liste_neu(8, 0);
        for wert in 0..100i64 {
            unsafe { *(oida_liste_neuer_platz(l, 8) as *mut i64) = wert * 10 };
        }
        let lesen = |stelle: usize| unsafe { *((*l).daten as *const i64).add(stelle) };
        assert_eq!(unsafe { (*l).laenge }, 100);
        assert_eq!((lesen(0), lesen(57), lesen(99)), (0, 570, 990));
        unsafe { oida_liste_raus(l, 0, 8, 0) };
        unsafe { oida_liste_raus(l, 98, 8, 0) };
        unsafe { oida_liste_raus(l, 10, 8, 0) };
        assert_eq!(unsafe { (*l).laenge }, 97);
        assert_eq!((lesen(0), lesen(9), lesen(10), lesen(96)), (10, 100, 120, 980));
        unsafe {
            (*l).zaehler = 0;
            oida_liste_frei(l, 8);
        }
    }

    #[test]
    fn liste_ohne_groesse() {
        // Eine Struktur ohne Felder braucht keinen Speicher je Element.
        let l = oida_liste_neu(0, 3);
        for _ in 0..10 {
            unsafe { oida_liste_neuer_platz(l, 0) };
        }
        unsafe { oida_liste_raus(l, 3, 0, 0) };
        assert_eq!(unsafe { (*l).laenge }, 9);
        unsafe {
            (*l).zaehler = 0;
            oida_liste_frei(l, 0);
        }
    }

    #[test]
    fn verzeichnis_mit_zahlen() {
        let v = oida_wb_neu(0);
        unsafe {
            // 100 Einträge: Schlüssel i * 7, Wert i * i (8 Bytes).
            for i in 0..100i64 {
                assert_eq!(oida_wb_finde(v, i * 7), -1);
                let stelle = oida_wb_dazu(v, i * 7, 8);
                *((*v).werte as *mut i64).add(stelle as usize) = i * i;
            }
            assert_eq!((*v).laenge, 100);
            let wert = |schluessel: i64| {
                let stelle = oida_wb_finde(v, schluessel);
                (stelle >= 0).then(|| *((*v).werte as *mut i64).add(stelle as usize))
            };
            assert_eq!((wert(0), wert(7 * 9), wert(7 * 99), wert(5)), (Some(0), Some(81), Some(9801), None));
            // Einen in der Mitte heraus: Die dahinter rücken nach, und jeder wird noch gefunden.
            oida_wb_raus(v, oida_wb_finde(v, 7 * 50), 8);
            assert_eq!((*v).laenge, 99);
            assert_eq!((wert(7 * 50), wert(7 * 49), wert(7 * 51), wert(7 * 99)), (None, Some(2401), Some(2601), Some(9801)));
            // Die Schlüssel kommen in der Reihenfolge, in der sie dazugekommen sind.
            let liste = oida_wb_schluessel(v);
            let schluessel = std::slice::from_raw_parts((*liste).daten as *const i64, (*liste).laenge as usize);
            assert_eq!((schluessel.len(), schluessel[0], schluessel[50], schluessel[98]), (99, 0, 7 * 51, 7 * 99));
            (*liste).zaehler = 0;
            oida_liste_frei(liste, 8);
            (*v).zaehler = 0;
            oida_wb_frei(v, 8);
        }
    }

    /// Viel Einfügen, Suchen und Herausnehmen, verglichen mit einer schlichten Liste. Die Schlüssel
    /// sind so gewählt, dass viele dieselben unteren Bits haben (Vielfache von 4096). Zwischendurch
    /// wird verdichtet, wie vor dem Ausgeben; dann müssen Stellen und Reihenfolge stimmen.
    #[test]
    fn verzeichnis_viel_hinein_und_heraus() {
        let v = oida_wb_neu(0);
        let mut soll: Vec<(i64, i64)> = Vec::new();
        let mut zufall: u64 = 12345;
        let mut naechste = || {
            zufall ^= zufall << 13;
            zufall ^= zufall >> 7;
            zufall ^= zufall << 17;
            zufall
        };
        unsafe {
            for runde in 0..20_000i64 {
                let schluessel = (naechste() % 3000) as i64 * if runde % 3 == 0 { 4096 } else { 1 };
                if runde % 997 == 0 {
                    oida_wb_dicht(v);
                    assert_eq!((*v).ende, (*v).laenge);
                }
                // Mit Löchern ist die Stelle nicht mehr die Nummer in der Reihe; der Schlüssel dort muss stimmen.
                let stelle = oida_wb_finde(v, schluessel);
                let erwartet = soll.iter().position(|(k, _)| *k == schluessel);
                assert_eq!(stelle >= 0, erwartet.is_some(), "Runde {runde}: {schluessel}");
                if stelle >= 0 {
                    assert_eq!(*(*v).schluessel.add(stelle as usize), schluessel);
                }
                let stelle = stelle.max(0) as usize;
                match erwartet {
                    // Ist er da, kommt er meistens heraus, sonst bekommt er einen neuen Wert.
                    Some(s) if naechste() % 4 != 0 => {
                        oida_wb_raus(v, stelle as i64, 8);
                        soll.remove(s);
                    }
                    Some(s) => {
                        *((*v).werte as *mut i64).add(stelle) = runde;
                        soll[s].1 = runde;
                    }
                    None => {
                        let neu = oida_wb_dazu(v, schluessel, 8);
                        *((*v).werte as *mut i64).add(neu as usize) = runde;
                        soll.push((schluessel, runde));
                    }
                }
            }
            assert!(soll.len() > 100);
            assert_eq!((*v).laenge as usize, soll.len());
            oida_wb_dicht(v);
            for (i, (k, w)) in soll.iter().enumerate() {
                assert_eq!(*(*v).schluessel.add(i), *k);
                assert_eq!(oida_wb_finde(v, *k), i as i64);
                assert_eq!(*((*v).werte as *mut i64).add(i), *w);
            }
            (*v).zaehler = 0;
            oida_wb_frei(v, 8);
        }
    }

    #[test]
    fn verzeichnis_mit_texten() {
        let v = oida_wb_neu(1);
        let (hansi, sepp, hansi2) = (neuer_text(b"Hansi"), neuer_text(b"Sepp"), neuer_text(b"Hansi"));
        unsafe {
            let a = oida_wb_dazu(v, hansi as i64, 0);
            let b = oida_wb_dazu(v, sepp as i64, 0);
            assert_eq!((a, b), (0, 1));
            // Das Verzeichnis braucht seine Schlüssel selbst.
            assert_eq!(((*hansi).zaehler, (*sepp).zaehler), (2, 2));
            // Gefunden wird nach dem Inhalt, nicht nach dem Zeiger.
            assert_eq!(oida_wb_finde(v, hansi2 as i64), 0);
            oida_wb_raus(v, 0, 0);
            // Herausnehmen lässt ein Loch: Sepp bleibt an seiner Stelle, bis aufgeräumt wird.
            assert_eq!(((*hansi).zaehler, oida_wb_finde(v, hansi2 as i64), oida_wb_finde(v, sepp as i64)), (1, -1, 1));
            oida_wb_dicht(v);
            assert_eq!(((*v).laenge, oida_wb_finde(v, sepp as i64)), (1, 0));
            (*v).zaehler = 0;
            oida_wb_frei(v, 0);
            assert_eq!((*sepp).zaehler, 1);
            for text in [hansi, sepp, hansi2] {
                (*text).zaehler = 0;
                oida_text_frei(text);
            }
        }
    }

    #[test]
    fn objekt_anlegen_und_freigeben() {
        let objekt = oida_objekt_neu(40);
        let kopf = objekt as *mut ObjektKopf;
        unsafe {
            assert_eq!((*kopf).zaehler, 1);
            // Der Platz hinter dem Kopf gehört den Feldern.
            std::ptr::write_bytes(objekt.add(std::mem::size_of::<ObjektKopf>()), 7, 24);
            (*kopf).zaehler = 0;
            oida_objekt_frei(objekt, 40);
        }
        // Auch ein Objekt ohne Felder braucht Platz für den Kopf.
        let leer = oida_objekt_neu(std::mem::size_of::<ObjektKopf>() as i64);
        unsafe {
            (*(leer as *mut ObjektKopf)).zaehler = 0;
            oida_objekt_frei(leer, std::mem::size_of::<ObjektKopf>() as i64);
        }
    }

    #[test]
    fn text_zu_zahlen() {
        assert_eq!(text_zu_zoi(b" 17 "), Some(17));
        assert_eq!(text_zu_zoi(b"siebzehn"), None);
        assert_eq!(text_zu_kommazoi(b"1.5"), Some(1.5));
        assert_eq!(text_zu_kommazoi(b""), None);
    }
}
