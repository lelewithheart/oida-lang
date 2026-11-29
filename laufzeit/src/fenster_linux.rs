//! Fenster, Zeichnen und Eingabe (für `BRAUCH fensta OIDA`) unter Linux.
//!
//! Gezeichnet wird mit Cairo, das Fenster kommt von X11 (unter Wayland über XWayland). Beide
//! Bibliotheken werden erst geladen, wenn ein Programm wirklich ein Fenster aufmacht: Ein
//! Programm ohne Fenster braucht sie nicht und läuft auch dort, wo es sie nicht gibt.
//!
//! Jedes Bild entsteht im Speicher und wird bei `fensta_offn()` als Ganzes ins Fenster gelegt.
//! Die Funktionen heißen wie in der Fassung für Windows (`fenster.rs`) und tun dasselbe; was am
//! Bildschirm herauskommt, ist nicht auf den Bildpunkt gleich (andere Schrift, andere Kanten).
//!
//! # Zum Testen: Bilder statt Fenster
//!
//! Wie unter Windows: Mit `OIDA_FENSTER_BILDER=<ordner>` geht kein Fenster auf, jedes fertige
//! Bild landet als `bild_<nummer>.bmp` im Ordner, und die Zeit läuft in festen Schritten von
//! 1/60 Sekunde. `OIDA_FENSTER_ENDE=<n>` schließt nach n Bildern, `OIDA_FENSTER_BILD_JEDES=<n>`
//! speichert nur jedes n-te, `OIDA_FENSTER_TASTEN=RECHTS@10-50,LAA@20,MAUS(480;350)@30,KLICK@31`
//! drückt Tasten und Maus nach Drehbuch.

use std::ffi::{CString, c_char, c_void};
use std::time::{Duration, Instant};

use super::{ListenKopf, TextKopf, bytes, neuer_text};

type Z = *mut c_void;

unsafe extern "C" {
    fn dlopen(name: *const c_char, art: i32) -> Z;
    fn dlsym(bibliothek: Z, name: *const c_char) -> Z;
}

/// Bricht das Programm mit einer Meldung ab.
fn stopp(meldung: &str) -> ! {
    super::leeren();
    eprintln!("Heast! {meldung}");
    super::oida_debug_abbruch();
    std::process::exit(1);
}

/// Eine Bibliothek des Systems mit den Funktionen, die gebraucht werden: Sie wird beim ersten
/// Mal geladen, jede Funktion wird unter ihrem Namen gesucht.
macro_rules! bibliothek {
    ($name:ident, $datei:expr, { $( fn $f:ident($($a:ty),*) $(-> $r:ty)?; )* }) => {
        #[allow(non_snake_case)]
        struct $name { $( $f: unsafe extern "C" fn($($a),*) $(-> $r)?, )* }
        impl $name {
            unsafe fn laden() -> Result<$name, String> {
                unsafe {
                    let b = dlopen(concat!($datei, "\0").as_ptr().cast(), 2);
                    if b.is_null() {
                        return Err(format!("De Bibliothek {} find i ned.", $datei));
                    }
                    Ok($name { $( $f: {
                        let z = dlsym(b, concat!(stringify!($f), "\0").as_ptr().cast());
                        if z.is_null() {
                            return Err(format!("In {} gibt's {} ned.", $datei, stringify!($f)));
                        }
                        std::mem::transmute::<Z, unsafe extern "C" fn($($a),*) $(-> $r)?>(z)
                    }, )* })
                }
            }
        }
    };
}

/// Eine Lage (Verschieben, Drehen, Vergrößern), wie Cairo sie ablegt.
#[repr(C)]
#[derive(Clone, Copy)]
struct Lage {
    xx: f64,
    yx: f64,
    xy: f64,
    yy: f64,
    x0: f64,
    y0: f64,
}

#[repr(C)]
#[derive(Default)]
struct TextMasse {
    x_rand: f64,
    y_rand: f64,
    breite: f64,
    hoehe: f64,
    x_weiter: f64,
    y_weiter: f64,
}

#[repr(C)]
#[derive(Default)]
struct SchriftMasse {
    aufstieg: f64,
    abstieg: f64,
    hoehe: f64,
    x_weiter_max: f64,
    y_weiter_max: f64,
}

bibliothek!(Cairo, "libcairo.so.2", {
    fn cairo_image_surface_create(i32, i32, i32) -> Z;
    fn cairo_image_surface_create_from_png(*const c_char) -> Z;
    fn cairo_image_surface_get_data(Z) -> *mut u8;
    fn cairo_image_surface_get_stride(Z) -> i32;
    fn cairo_image_surface_get_width(Z) -> i32;
    fn cairo_image_surface_get_height(Z) -> i32;
    fn cairo_surface_status(Z) -> i32;
    fn cairo_surface_flush(Z);
    fn cairo_surface_mark_dirty(Z);
    fn cairo_surface_destroy(Z);
    fn cairo_create(Z) -> Z;
    fn cairo_destroy(Z);
    fn cairo_set_source_rgba(Z, f64, f64, f64, f64);
    fn cairo_set_source(Z, Z);
    fn cairo_set_source_surface(Z, Z, f64, f64);
    fn cairo_get_source(Z) -> Z;
    fn cairo_pattern_set_filter(Z, i32);
    fn cairo_pattern_create_linear(f64, f64, f64, f64) -> Z;
    fn cairo_pattern_create_radial(f64, f64, f64, f64, f64, f64) -> Z;
    fn cairo_pattern_add_color_stop_rgba(Z, f64, f64, f64, f64, f64);
    fn cairo_pattern_destroy(Z);
    fn cairo_paint(Z);
    fn cairo_paint_with_alpha(Z, f64);
    fn cairo_fill(Z);
    fn cairo_stroke(Z);
    fn cairo_mask_surface(Z, Z, f64, f64);
    fn cairo_new_path(Z);
    fn cairo_new_sub_path(Z);
    fn cairo_move_to(Z, f64, f64);
    fn cairo_line_to(Z, f64, f64);
    fn cairo_curve_to(Z, f64, f64, f64, f64, f64, f64);
    fn cairo_arc(Z, f64, f64, f64, f64, f64);
    fn cairo_arc_negative(Z, f64, f64, f64, f64, f64);
    fn cairo_close_path(Z);
    fn cairo_rectangle(Z, f64, f64, f64, f64);
    fn cairo_set_line_width(Z, f64);
    fn cairo_set_line_cap(Z, i32);
    fn cairo_set_line_join(Z, i32);
    fn cairo_set_dash(Z, *const f64, i32, f64);
    fn cairo_set_operator(Z, i32);
    fn cairo_save(Z);
    fn cairo_restore(Z);
    fn cairo_translate(Z, f64, f64);
    fn cairo_rotate(Z, f64);
    fn cairo_scale(Z, f64, f64);
    fn cairo_identity_matrix(Z);
    fn cairo_get_matrix(Z, *mut Lage);
    fn cairo_set_matrix(Z, *const Lage);
    fn cairo_clip(Z);
    fn cairo_reset_clip(Z);
    fn cairo_select_font_face(Z, *const c_char, i32, i32);
    fn cairo_set_font_size(Z, f64);
    fn cairo_font_options_create() -> Z;
    fn cairo_font_options_set_antialias(Z, i32);
    fn cairo_font_options_destroy(Z);
    fn cairo_set_font_options(Z, Z);
    fn cairo_show_text(Z, *const c_char);
    fn cairo_text_extents(Z, *const c_char, *mut TextMasse);
    fn cairo_font_extents(Z, *mut SchriftMasse);
    fn cairo_xlib_surface_create(Z, u64, Z, i32, i32) -> Z;
    fn cairo_xlib_surface_set_size(Z, i32, i32);
});

bibliothek!(X11, "libX11.so.6", {
    fn XOpenDisplay(*const c_char) -> Z;
    fn XDefaultScreen(Z) -> i32;
    fn XRootWindow(Z, i32) -> u64;
    fn XDefaultVisual(Z, i32) -> Z;
    fn XBlackPixel(Z, i32) -> u64;
    fn XCreateSimpleWindow(Z, u64, i32, i32, u32, u32, u32, u64, u64) -> u64;
    fn XStoreName(Z, u64, *const c_char) -> i32;
    fn XChangeProperty(Z, u64, u64, u64, i32, i32, *const u8, i32) -> i32;
    fn XSelectInput(Z, u64, i64) -> i32;
    fn XMapWindow(Z, u64) -> i32;
    fn XInternAtom(Z, *const c_char, i32) -> u64;
    fn XSetWMProtocols(Z, u64, *mut u64, i32) -> i32;
    fn XPending(Z) -> i32;
    fn XNextEvent(Z, *mut [u64; 24]) -> i32;
    fn XLookupKeysym(*mut [u64; 24], i32) -> u64;
    fn XLookupString(*mut [u64; 24], *mut u8, i32, *mut u64, Z) -> i32;
    fn XSendEvent(Z, u64, i32, i64, *mut [u64; 24]) -> i32;
    fn XkbSetDetectableAutoRepeat(Z, i32, *mut i32) -> i32;
    fn XFlush(Z) -> i32;
});

// Bilder aus Dateien, die kein PNG sind (JPG, BMP, GIF), liest gdk-pixbuf, wenn es da ist.
bibliothek!(Pixbuf, "libgdk_pixbuf-2.0.so.0", {
    fn gdk_pixbuf_new_from_file(*const c_char, *mut Z) -> Z;
    fn gdk_pixbuf_get_width(Z) -> i32;
    fn gdk_pixbuf_get_height(Z) -> i32;
    fn gdk_pixbuf_get_rowstride(Z) -> i32;
    fn gdk_pixbuf_get_n_channels(Z) -> i32;
    fn gdk_pixbuf_get_pixels(Z) -> *const u8;
});

const BILD_MIT_DECKUNG: i32 = 0; // CAIRO_FORMAT_ARGB32
const MISCHEN_LEEREN: i32 = 0; // CAIRO_OPERATOR_CLEAR
const MISCHEN_ERSETZEN: i32 = 1; // CAIRO_OPERATOR_SOURCE
const MISCHEN_DRUEBER: i32 = 2; // CAIRO_OPERATOR_OVER
const MISCHEN_DAZU: i32 = 12; // CAIRO_OPERATOR_ADD
const FILTER_KAESTCHEN: i32 = 3; // CAIRO_FILTER_NEAREST
const FILTER_WEICH: i32 = 4; // CAIRO_FILTER_BILINEAR

/// Ein Bild: aus einer Datei, oder ein leeres zum Hineinzeichnen.
struct Bild {
    flaeche: Z,
    /// Zum Hineinzeichnen (null bei einem Bild aus einer Datei).
    stift: Z,
    breite: i32,
    hoehe: i32,
}

struct Verlauf {
    rund: bool,
    masse: [f64; 4],
    stufen: Vec<(f64, [f64; 4])>,
}

/// Ein Stück einer freien Form.
#[derive(Clone, Copy)]
enum Schritt {
    Geh(f64, f64),
    Linie(f64, f64),
    Kurve(f64, f64, f64, f64, f64, f64),
    Bogen(f64, f64, f64, f64, f64),
    Zu,
}

/// Ein Ausschnitt: die Lage, in der er gesetzt wurde, und seine Form.
struct Ausschnitt {
    lage: Lage,
    form: Vec<Schritt>,
}

/// Was das Drehbuch tun kann (`OIDA_FENSTER_TASTEN`).
#[derive(Clone, Copy)]
enum Eingabe {
    Taste(usize),
    Klick(usize),
    Maus(f64, f64),
    Rad(f64),
    /// Das wird im ersten der Bilder getippt.
    Text(&'static str),
}

struct Fenster {
    c: Cairo,
    /// Das Fenster am Bildschirm (fehlt, wenn nur in Bilder gezeichnet wird).
    x: Option<(X11, Z, u64, Z, u64)>,
    /// Das Bild im Speicher, in dem alles entsteht, und der Stift dafür.
    haupt: Z,
    haupt_stift: Z,
    /// Wohin gerade gezeichnet wird: ins Fenster oder in ein Bild.
    stift: Z,
    bild_ziel: Option<usize>,
    bilder: Vec<Option<Bild>>,
    bild_fehler: String,
    breite: i32,
    hoehe: i32,
    farbe: [f64; 4],
    deckung: f64,
    verlauf: Option<Verlauf>,
    strich: (f64, f64),
    runde_enden: bool,
    dazu: bool,
    leuchten: Option<(f64, [f64; 4])>,
    leucht_flaeche: Z,
    leucht_groesse: (i32, i32),
    gemerkt: Vec<Lage>,
    haupt_gemerkt: Vec<Lage>,
    haupt_lage: Lage,
    ausschnitte: Vec<Ausschnitt>,
    ausschnitte_unten: usize,
    form: Vec<Schritt>,
    schrift: (f64, bool),
    glatt: bool,
    im_bild: bool,
    zu: bool,
    gezeichnet: u64,
    ende_nach: Option<u64>,
    bilder_ordner: Option<String>,
    bild_jedes: u64,
    drehbuch: Vec<(Eingabe, u64, u64)>,
    tasten: [bool; 256],
    tasten_neu: [bool; 256],
    /// In diesem Bild gedrückt, oder wieder gemeldet, weil die Taste gehalten wird.
    tasten_wieder: [bool; 256],
    /// Was in diesem Bild getippt wurde.
    getippt: String,
    /// Füllt das Fenster den ganzen Bildschirm?
    vollbild: bool,
    maus: (f64, f64),
    maus_tasten: [bool; 4],
    maus_neu: [bool; 4],
    rad: f64,
    rad_neu: f64,
    anfang: Instant,
    letztes: Instant,
    zeit: f64,
    bild_zeit: f64,
}

static mut FENSTER: Option<Box<Fenster>> = None;

fn fenster<'a>() -> &'a mut Fenster {
    #[allow(static_mut_refs)]
    match unsafe { FENSTER.as_mut() } {
        Some(f) => f,
        None => stopp("Es gibt no ka Fensta. Ruaf z'erst fensta_auf(...) auf."),
    }
}

/// Wie [`fenster`], aber nur, während ein Bild gezeichnet wird.
fn zeichnen<'a>() -> &'a mut Fenster {
    let f = fenster();
    if !f.im_bild {
        stopp("Zeichnen geht nur in da Schleifn: SOLONG fensta_offn() TUA ... PASST SCHO");
    }
    f
}

const GERADE: Lage = Lage { xx: 1.0, yx: 0.0, xy: 0.0, yy: 1.0, x0: 0.0, y0: 0.0 };

fn farbe_aus_hex(roh: &[u8]) -> Option<[f64; 4]> {
    let ziffern = roh.strip_prefix(b"#").unwrap_or(roh);
    let wert = |z: u8| (z as char).to_digit(16).map(|w| w as u8);
    let alle: Option<Vec<u8>> = ziffern.iter().map(|z| wert(*z)).collect();
    let teile: Vec<u8> = match (alle, ziffern.len()) {
        (Some(z), 3 | 4) => z.iter().map(|w| w * 17).collect(),
        (Some(z), 6 | 8) => z.chunks(2).map(|p| p[0] * 16 + p[1]).collect(),
        _ => return None,
    };
    let teil = |i: usize| teile.get(i).map_or(1.0, |w| *w as f64 / 255.0);
    Some([teil(0), teil(1), teil(2), teil(3)])
}

fn farbe_oder_stopp(roh: &[u8]) -> [f64; 4] {
    farbe_aus_hex(roh).unwrap_or_else(|| {
        stopp(&format!(
            "De Foab \"{}\" versteh i ned. So schaut ane aus: \"#ff8800\" oda \"#f80\".",
            String::from_utf8_lossy(roh)
        ))
    })
}

fn c_text(roh: &[u8]) -> CString {
    let ohne_null: Vec<u8> = roh.iter().copied().filter(|b| *b != 0).collect();
    CString::new(ohne_null).unwrap_or_default()
}

// ------------------------------------------------------------- Fenster und Zeit

/// Die Nummer einer Taste, wie sie in `tasten` steht (dieselben Nummern wie unter Windows).
fn tasten_nummer(name: &[u8]) -> usize {
    let gross = String::from_utf8_lossy(name).to_uppercase();
    if let [zeichen] = gross.as_bytes()
        && zeichen.is_ascii_alphanumeric()
    {
        return *zeichen as usize;
    }
    match gross.as_str() {
        "LINKS" => 0x25,
        "AUFFE" | "OBN" => 0x26,
        "RECHTS" => 0x27,
        "OBE" | "UNTN" => 0x28,
        "LAA" | "LEER" => 0x20,
        "ENTER" => 0x0D,
        "ESC" => 0x1B,
        "SHIFT" => 0x10,
        "STRG" => 0x11,
        "ALT" => 0x12,
        "TAB" => 0x09,
        "ZRUCK" => 0x08,
        _ => {
            if let Some(nummer) = gross.strip_prefix('F').and_then(|n| n.parse::<usize>().ok())
                && (1..=12).contains(&nummer)
            {
                return 0x70 + nummer - 1;
            }
            stopp(&format!(
                "De Tastn \"{}\" kenn i ned. Es gibt: an Buchstobn oda a Ziffa, LINKS, RECHTS, AUFFE, OBE, \
                 LAA, ENTER, ESC, SHIFT, STRG, ALT, TAB, ZRUCK, F1 bis F12.",
                String::from_utf8_lossy(name)
            ));
        }
    }
}

/// Die Nummer zu dem, was X11 für eine Taste meldet.
fn taste_von_x(zeichen: u64) -> Option<usize> {
    Some(match zeichen {
        0x61..=0x7a => zeichen as usize - 0x20,
        0x41..=0x5a | 0x30..=0x39 | 0x20 => zeichen as usize,
        0xffb0..=0xffb9 => (zeichen - 0xffb0) as usize + 0x30, // Ziffernblock
        0xff51 => 0x25,
        0xff52 => 0x26,
        0xff53 => 0x27,
        0xff54 => 0x28,
        0xff0d | 0xff8d => 0x0D,
        0xff1b => 0x1B,
        0xffe1 | 0xffe2 => 0x10,
        0xffe3 | 0xffe4 => 0x11,
        0xffe9 | 0xffea | 0xfe03 => 0x12,
        0xff09 => 0x09,
        0xff08 => 0x08,
        0xffbe..=0xffc9 => (zeichen - 0xffbe) as usize + 0x70,
        _ => return None,
    })
}

fn eingabe_aus(name: &str) -> Option<Eingabe> {
    let gross = name.to_uppercase();
    if let Some(ort) = gross.strip_prefix("MAUS(").and_then(|rest| rest.strip_suffix(')')) {
        let (x, y) = ort.split_once(';')?;
        return Some(Eingabe::Maus(x.trim().parse().ok()?, y.trim().parse().ok()?));
    }
    // TEXT(servas): Das wird in diesem Bild getippt (ohne Beistrich und @ darin).
    if gross.starts_with("TEXT(") && name.ends_with(')') {
        let inhalt: &'static str = Box::leak(name[5..name.len() - 1].to_string().into_boxed_str());
        return Some(Eingabe::Text(inhalt));
    }
    Some(match gross.as_str() {
        "KLICK" | "KLICK1" => Eingabe::Klick(1),
        "KLICK2" => Eingabe::Klick(2),
        "KLICK3" => Eingabe::Klick(3),
        "RADL_OBE" => Eingabe::Rad(1.0),
        "RADL_AUFFE" => Eingabe::Rad(-1.0),
        _ => Eingabe::Taste(tasten_nummer(name.as_bytes())),
    })
}

fn drehbuch_lesen(text: &str) -> Vec<(Eingabe, u64, u64)> {
    let mut aus = Vec::new();
    for eintrag in text.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let gelesen = eintrag.split_once('@').and_then(|(name, bilder)| {
            let (von, bis) = bilder.split_once('-').unwrap_or((bilder, bilder));
            Some((eingabe_aus(name.trim())?, von.parse().ok()?, bis.parse().ok()?))
        });
        match gelesen {
            Some(eintrag) => aus.push(eintrag),
            None => stopp(&format!(
                "OIDA_FENSTER_TASTEN: \"{eintrag}\" versteh i ned. So geht's: RECHTS@10-50,LAA@20,MAUS(480;350)@30,KLICK@31"
            )),
        }
    }
    aus
}

/// Legt das Bild im Speicher (neu) an, in dem alles entsteht.
unsafe fn haupt_anlegen(f: &mut Fenster) {
    unsafe {
        if !f.haupt_stift.is_null() {
            (f.c.cairo_destroy)(f.haupt_stift);
            (f.c.cairo_surface_destroy)(f.haupt);
        }
        f.haupt = (f.c.cairo_image_surface_create)(BILD_MIT_DECKUNG, f.breite, f.hoehe);
        f.haupt_stift = (f.c.cairo_create)(f.haupt);
        if f.bild_ziel.is_none() {
            f.stift = f.haupt_stift;
        }
    }
}

/// `fensta_auf(titl, breite, höhe)`: macht das Fenster auf.
///
/// # Safety
/// `titel` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_auf(titel: *const TextKopf, breite: i64, hoehe: i64) {
    #[allow(static_mut_refs)]
    if unsafe { FENSTER.is_some() } {
        stopp("Des Fensta is scho offn. Mehr ois ans gibt's ned.");
    }
    if !(16..=16384).contains(&breite) || !(16..=16384).contains(&hoehe) {
        stopp(&format!("A Fensta mit {breite} moi {hoehe} Punkte? Des geht ned."));
    }
    let (breite, hoehe) = (breite as i32, hoehe as i32);
    let c = unsafe { Cairo::laden() }.unwrap_or_else(|fehler| {
        stopp(&format!(
            "{fehler} Zum Zeichnen brauch i Cairo. Installier's mit da Paketverwoitung, zum Beispü: sudo apt install libcairo2"
        ))
    });
    let umgebung = |name: &str| std::env::var(name).ok().filter(|w| !w.is_empty());
    let bilder_ordner = umgebung("OIDA_FENSTER_BILDER");
    let x = if bilder_ordner.is_some() {
        None
    } else {
        unsafe {
            let x = X11::laden().unwrap_or_else(|fehler| {
                stopp(&format!("{fehler} Fia a Fensta brauch i X11. Installier's mit da Paketverwoitung, zum Beispü: sudo apt install libx11-6"))
            });
            let anzeige = (x.XOpenDisplay)(std::ptr::null());
            if anzeige.is_null() {
                stopp("I find kan Büdschirm (DISPLAY is ned gsetzt oda do rennt ka X11). A Fensta geht nur mit ana Oberflächn.");
            }
            let schirm = (x.XDefaultScreen)(anzeige);
            let wurzel = (x.XRootWindow)(anzeige, schirm);
            let schwarz = (x.XBlackPixel)(anzeige, schirm);
            let fenster = (x.XCreateSimpleWindow)(anzeige, wurzel, 0, 0, breite as u32, hoehe as u32, 0, schwarz, schwarz);
            let name = c_text(bytes(titel));
            (x.XStoreName)(anzeige, fenster, name.as_ptr());
            // Der Titel noch einmal als UTF-8, damit Umlaute stimmen.
            let titel_art = (x.XInternAtom)(anzeige, c"_NET_WM_NAME".as_ptr(), 0);
            let utf8 = (x.XInternAtom)(anzeige, c"UTF8_STRING".as_ptr(), 0);
            (x.XChangeProperty)(anzeige, fenster, titel_art, utf8, 8, 0, name.as_ptr().cast(), name.as_bytes().len() as i32);
            // Tasten, Maus, Größe; und Bescheid, wenn jemand das Fenster zumacht.
            (x.XSelectInput)(anzeige, fenster, 1 | 2 | 4 | 8 | (1 << 6) | (1 << 17) | (1 << 21));
            let mut zumachen = (x.XInternAtom)(anzeige, c"WM_DELETE_WINDOW".as_ptr(), 0);
            (x.XSetWMProtocols)(anzeige, fenster, &mut zumachen, 1);
            (x.XkbSetDetectableAutoRepeat)(anzeige, 1, std::ptr::null_mut());
            (x.XMapWindow)(anzeige, fenster);
            let sichtbar = (x.XDefaultVisual)(anzeige, schirm);
            let flaeche = (c.cairo_xlib_surface_create)(anzeige, fenster, sichtbar, breite, hoehe);
            (x.XFlush)(anzeige);
            Some((x, anzeige, fenster, flaeche, zumachen))
        }
    };
    let jetzt = Instant::now();
    let mut f = Box::new(Fenster {
        c,
        x,
        haupt: std::ptr::null_mut(),
        haupt_stift: std::ptr::null_mut(),
        stift: std::ptr::null_mut(),
        bild_ziel: None,
        bilder: Vec::new(),
        bild_fehler: String::new(),
        breite,
        hoehe,
        farbe: [1.0, 1.0, 1.0, 1.0],
        deckung: 1.0,
        verlauf: None,
        strich: (0.0, 0.0),
        runde_enden: false,
        dazu: false,
        leuchten: None,
        leucht_flaeche: std::ptr::null_mut(),
        leucht_groesse: (0, 0),
        gemerkt: Vec::new(),
        haupt_gemerkt: Vec::new(),
        haupt_lage: GERADE,
        ausschnitte: Vec::new(),
        ausschnitte_unten: 0,
        form: Vec::new(),
        schrift: (16.0, false),
        glatt: true,
        im_bild: false,
        zu: false,
        gezeichnet: 0,
        ende_nach: umgebung("OIDA_FENSTER_ENDE").and_then(|w| w.parse().ok()),
        bilder_ordner,
        bild_jedes: umgebung("OIDA_FENSTER_BILD_JEDES").and_then(|w| w.parse().ok()).filter(|n| *n > 0).unwrap_or(1),
        drehbuch: umgebung("OIDA_FENSTER_TASTEN").map(|w| drehbuch_lesen(&w)).unwrap_or_default(),
        tasten: [false; 256],
        tasten_neu: [false; 256],
        tasten_wieder: [false; 256],
        getippt: String::new(),
        vollbild: false,
        maus: (0.0, 0.0),
        maus_tasten: [false; 4],
        maus_neu: [false; 4],
        rad: 0.0,
        rad_neu: 0.0,
        anfang: jetzt,
        letztes: jetzt,
        zeit: 0.0,
        bild_zeit: 0.0,
    });
    unsafe {
        haupt_anlegen(&mut f);
        FENSTER = Some(f);
    }
}

fn bild_speichern(f: &Fenster) {
    let Some(ordner) = &f.bilder_ordner else { return };
    let (breite, hoehe) = (f.breite as usize, f.hoehe as usize);
    unsafe {
        (f.c.cairo_surface_flush)(f.haupt);
        let daten = (f.c.cairo_image_surface_get_data)(f.haupt);
        let schritt = (f.c.cairo_image_surface_get_stride)(f.haupt) as usize;
        let mut datei = Vec::with_capacity(54 + breite * hoehe * 4);
        datei.extend_from_slice(b"BM");
        datei.extend_from_slice(&((54 + breite * hoehe * 4) as u32).to_le_bytes());
        datei.extend_from_slice(&[0; 4]);
        datei.extend_from_slice(&54u32.to_le_bytes());
        datei.extend_from_slice(&40u32.to_le_bytes());
        datei.extend_from_slice(&(breite as i32).to_le_bytes());
        // Positive Höhe heißt bei BMP: Die unterste Zeile steht zuerst in der Datei.
        datei.extend_from_slice(&(hoehe as i32).to_le_bytes());
        datei.extend_from_slice(&1u16.to_le_bytes());
        datei.extend_from_slice(&32u16.to_le_bytes());
        datei.extend_from_slice(&[0; 24]);
        for zeile in (0..hoehe).rev() {
            datei.extend_from_slice(std::slice::from_raw_parts(daten.add(zeile * schritt), breite * 4));
        }
        let pfad = format!("{ordner}/bild_{:03}.bmp", f.gezeichnet);
        if let Err(fehler) = std::fs::write(&pfad, datei) {
            stopp(&format!("I kaun {pfad} ned schreibn: {fehler}"));
        }
    }
}

/// Ein Tastendruck als Text: `latin1` ist, was X11 dazu liefert (ein Byte je Zeichen), `gemeint`
/// das Zeichen in der Zählung von X11. Steuerzeichen sind kein Text. (Zeichen, die erst aus zwei
/// Tasten entstehen, etwa ´ und e, setzt hier niemand zusammen.)
fn getippt_dazu(ziel: &mut String, latin1: &[u8], gemeint: u64) {
    if !latin1.is_empty() {
        ziel.extend(latin1.iter().map(|b| char::from(*b)).filter(|z| !z.is_control()));
    } else if gemeint & 0xff00_0000 == 0x0100_0000 {
        // Alles außerhalb von Latin-1 zählt X11 ab hier, mit der Nummer aus Unicode dahinter.
        ziel.extend(char::from_u32((gemeint & 0x00ff_ffff) as u32).filter(|z| !z.is_control()));
    } else if gemeint == 0x20ac {
        ziel.push('€');
    }
}

/// Holt, was das Fenster inzwischen gemeldet hat: Tasten, Maus, Größe, Zumachen.
unsafe fn nachrichten(f: &mut Fenster) {
    let Some((x, anzeige, _, flaeche, zumachen)) = &f.x else { return };
    let (anzeige, flaeche, zumachen) = (*anzeige, *flaeche, *zumachen);
    let mut neue_groesse = None;
    unsafe {
        while (x.XPending)(anzeige) > 0 {
            let mut ereignis = [0u64; 24];
            (x.XNextEvent)(anzeige, &mut ereignis);
            let roh = ereignis.as_ptr().cast::<u8>();
            let ganze = |versatz: usize| roh.add(versatz).cast::<i32>().read_unaligned();
            match ganze(0) {
                // Taste gedrückt (2) oder losgelassen (3)
                art @ (2 | 3) => {
                    let zeichen = (x.XLookupKeysym)(&mut ereignis, 0);
                    if let Some(taste) = taste_von_x(zeichen) {
                        if art == 2 && !f.tasten[taste] {
                            f.tasten_neu[taste] = true;
                        }
                        f.tasten[taste] = art == 2;
                        // Wird die Taste gehalten, kommt "gedrückt" immer wieder.
                        f.tasten_wieder[taste] |= art == 2;
                    }
                    if art == 2 {
                        // Was die Taste (mit Umschalt und AltGr) als Zeichen bedeutet.
                        let mut puffer = [0u8; 32];
                        let mut gemeint: u64 = 0;
                        let anzahl = (x.XLookupString)(&mut ereignis, puffer.as_mut_ptr(), 32, &mut gemeint, std::ptr::null_mut());
                        getippt_dazu(&mut f.getippt, &puffer[..anzahl.clamp(0, 32) as usize], gemeint);
                    }
                }
                // Mausknopf gedrückt (4) oder losgelassen (5); bei X11 ist 2 die Mitte und 3 rechts, das Rad 4 und 5.
                art @ (4 | 5) => {
                    f.maus = (ganze(64) as f64, ganze(68) as f64);
                    match ganze(84) {
                        knopf @ 1..=3 => {
                            let knopf = [0, 1, 3, 2][knopf as usize];
                            if art == 4 && !f.maus_tasten[knopf] {
                                f.maus_neu[knopf] = true;
                            }
                            f.maus_tasten[knopf] = art == 4;
                        }
                        4 if art == 4 => f.rad_neu -= 1.0,
                        5 if art == 4 => f.rad_neu += 1.0,
                        _ => {}
                    }
                }
                6 => f.maus = (ganze(64) as f64, ganze(68) as f64),
                // Das Fenster hat den Blick verloren: Keine Taste gilt mehr als gedrückt.
                10 => {
                    f.tasten = [false; 256];
                    f.maus_tasten = [false; 4];
                }
                22 => neue_groesse = Some((ganze(56), ganze(60))),
                33 if ereignis[7] == zumachen => f.zu = true,
                _ => {}
            }
        }
        if let Some((breite, hoehe)) = neue_groesse
            && (breite, hoehe) != (f.breite, f.hoehe)
            && breite > 0
            && hoehe > 0
        {
            f.breite = breite;
            f.hoehe = hoehe;
            (f.c.cairo_xlib_surface_set_size)(flaeche, breite, hoehe);
            haupt_anlegen(f);
        }
    }
}

/// `fensta_offn()`: zeigt, was seit dem letzten Aufruf gezeichnet wurde, schaut nach Tasten und
/// Maus und beginnt ein neues Bild. Gibt FOISCH zurück, sobald das Fenster zugemacht wurde.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_offen() -> bool {
    let f = fenster();
    unsafe {
        if f.im_bild {
            ins_fenster(f);
            f.ausschnitte.clear();
            (f.c.cairo_reset_clip)(f.haupt_stift);
            (f.c.cairo_surface_flush)(f.haupt);
            if let Some((x, anzeige, _, flaeche, _)) = &f.x {
                let stift = (f.c.cairo_create)(*flaeche);
                (f.c.cairo_set_operator)(stift, MISCHEN_ERSETZEN);
                (f.c.cairo_set_source_surface)(stift, f.haupt, 0.0, 0.0);
                (f.c.cairo_paint)(stift);
                (f.c.cairo_destroy)(stift);
                (x.XFlush)(*anzeige);
            }
            f.im_bild = false;
            f.gezeichnet += 1;
            if f.bilder_ordner.is_some() && f.gezeichnet % f.bild_jedes == 0 {
                bild_speichern(f);
            }
        }
        if f.ende_nach.is_some_and(|n| f.gezeichnet >= n) {
            f.zu = true;
        }
        // "Neu gedrückt" gilt für genau ein Bild.
        f.tasten_neu = [false; 256];
        f.tasten_wieder = [false; 256];
        f.getippt.clear();
        f.maus_neu = [false; 4];
        f.rad = std::mem::take(&mut f.rad_neu);
        nachrichten(f);
        // Tasten nach Drehbuch, für das Bild, das jetzt beginnt.
        let bild = f.gezeichnet + 1;
        for i in 0..f.drehbuch.len() {
            let (eingabe, von, bis) = f.drehbuch[i];
            let unten = (von..=bis).contains(&bild);
            match eingabe {
                Eingabe::Text(inhalt) => {
                    if bild == von {
                        f.getippt.push_str(inhalt);
                    }
                }
                Eingabe::Taste(taste) => {
                    if unten && !f.tasten[taste] {
                        f.tasten_neu[taste] = true;
                        f.tasten_wieder[taste] = true;
                    }
                    if unten || bild == bis + 1 {
                        f.tasten[taste] = unten;
                    }
                }
                Eingabe::Klick(knopf) => {
                    if unten && !f.maus_tasten[knopf] {
                        f.maus_neu[knopf] = true;
                    }
                    if unten || bild == bis + 1 {
                        f.maus_tasten[knopf] = unten;
                    }
                }
                Eingabe::Maus(x, y) if unten => f.maus = (x, y),
                Eingabe::Rad(rasten) if unten => f.rad += rasten,
                _ => {}
            }
        }
        if f.zu {
            return false;
        }
        // Die Zeit: beim Zeichnen in Bilder in festen Schritten, sonst wie sie wirklich vergeht.
        if f.bilder_ordner.is_some() {
            f.bild_zeit = if f.gezeichnet == 0 { 0.0 } else { 1.0 / 60.0 };
            f.zeit = f.gezeichnet as f64 / 60.0;
        } else {
            // Der Takt: 60 Bilder in der Sekunde. Wer schneller fertig ist, wartet den Rest ab.
            let ziel = f.letztes + Duration::from_micros(16_667);
            let jetzt = Instant::now();
            if f.gezeichnet > 0 && jetzt < ziel {
                std::thread::sleep(ziel - jetzt);
            }
            let jetzt = Instant::now();
            // Nach einer langen Pause (Fenster verschoben, Rechner hing) nicht alles auf einmal nachholen.
            f.bild_zeit = jetzt.duration_since(f.letztes).as_secs_f64().min(0.1);
            f.zeit = jetzt.duration_since(f.anfang).as_secs_f64();
            f.letztes = jetzt;
        }
        f.im_bild = true;
        f.gemerkt.clear();
        (f.c.cairo_identity_matrix)(f.haupt_stift);
        f.dazu = false;
        f.leuchten = None;
        (f.c.cairo_set_operator)(f.haupt_stift, MISCHEN_DRUEBER);
    }
    true
}

/// `fensta_zua()`: Das nächste `fensta_offn()` gibt FOISCH zurück.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_zu() {
    fenster().zu = true;
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_breite() -> i64 {
    fenster().breite as i64
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_hoehe() -> i64 {
    fenster().hoehe as i64
}

/// `zeit()`: Sekunden, seit das Fenster offen ist.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_zeit() -> f64 {
    fenster().zeit
}

/// `büd_zeit()`: Sekunden, die das letzte Bild gedauert hat.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_zeit() -> f64 {
    fenster().bild_zeit
}

// ------------------------------------------------------------- Farbe, Lage, Linien

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_farbe(rot: i64, gruen: i64, blau: i64) {
    let f = fenster();
    let teil = |w: i64| w.clamp(0, 255) as f64 / 255.0;
    f.farbe = [teil(rot), teil(gruen), teil(blau), 1.0];
    f.verlauf = None;
}

/// # Safety
/// `code` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_farbe_hex(code: *const TextKopf) {
    let f = fenster();
    f.farbe = farbe_oder_stopp(unsafe { bytes(code) });
    f.verlauf = None;
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_deckung(wert: f64) {
    fenster().deckung = wert.clamp(0.0, 1.0);
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_schieb(dx: f64, dy: f64) {
    let f = zeichnen();
    unsafe { (f.c.cairo_translate)(f.stift, dx, dy) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_dreh(winkel: f64) {
    let f = zeichnen();
    unsafe { (f.c.cairo_rotate)(f.stift, winkel) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_gross(faktor: f64) {
    let f = zeichnen();
    unsafe { (f.c.cairo_scale)(f.stift, faktor, faktor) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_lage_merken() {
    let f = zeichnen();
    let mut lage = GERADE;
    unsafe { (f.c.cairo_get_matrix)(f.stift, &mut lage) };
    f.gemerkt.push(lage);
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_lage_zurueck() {
    let f = zeichnen();
    match f.gemerkt.pop() {
        Some(lage) => unsafe { (f.c.cairo_set_matrix)(f.stift, &lage) },
        None => stopp("lage_zruck() ohne lage_merkn() davua."),
    }
}

/// `gstrichlt(strich, lückn)`: 0 und 0 heißt wieder durchgezogen.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_strich(strich: f64, luecke: f64) {
    fenster().strich = if strich > 0.0 && luecke > 0.0 { (strich, luecke) } else { (0.0, 0.0) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_linien_rund(rund: bool) {
    fenster().runde_enden = rund;
}

/// `mischn_dazua()` und `mischn_normal()`.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_mischen(dazu: bool) {
    let f = zeichnen();
    f.dazu = dazu;
    unsafe { (f.c.cairo_set_operator)(f.stift, if dazu { MISCHEN_DAZU } else { MISCHEN_DRUEBER }) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_verlauf_gerade(x1: f64, y1: f64, x2: f64, y2: f64) {
    fenster().verlauf = Some(Verlauf { rund: false, masse: [x1, y1, x2, y2], stufen: Vec::new() });
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_verlauf_rund(x: f64, y: f64, innen: f64, aussen: f64) {
    fenster().verlauf = Some(Verlauf { rund: true, masse: [x, y, innen.max(0.0), aussen.max(0.001)], stufen: Vec::new() });
}

/// # Safety
/// `code` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_verlauf_stufe(stelle: f64, code: *const TextKopf, deckung: f64) {
    let f = fenster();
    let mut farbe = farbe_oder_stopp(unsafe { bytes(code) });
    farbe[3] *= deckung.clamp(0.0, 1.0);
    let Some(verlauf) = &mut f.verlauf else {
        stopp("valauf_foab() geht erst noch valauf_grod() oda valauf_rund().");
    };
    verlauf.stufen.push((stelle.clamp(0.0, 1.0), farbe));
}

/// `leuchtn(weitn, foab, deckung)`; mit der Weite 0 ist es wieder aus.
///
/// # Safety
/// `code` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_leuchten(weite: f64, code: *const TextKopf, deckung: f64) {
    let f = zeichnen();
    if !(weite > 0.0) {
        f.leuchten = None;
        return;
    }
    let mut farbe = farbe_oder_stopp(unsafe { bytes(code) });
    farbe[3] *= deckung.clamp(0.0, 1.0);
    f.leuchten = Some((weite.min(500.0), farbe));
}

// ------------------------------------------------------------- Zeichnen

/// Womit gefüllt und gezogen wird: die eine Farbe oder der Verlauf, mit der Deckung.
unsafe fn quelle(f: &Fenster, stift: Z) {
    unsafe {
        match &f.verlauf {
            Some(verlauf) => {
                let [a, b, c, d] = verlauf.masse;
                let muster = if verlauf.rund {
                    (f.c.cairo_pattern_create_radial)(a, b, c, a, b, d)
                } else {
                    (f.c.cairo_pattern_create_linear)(a, b, c, d)
                };
                let mut stufen = verlauf.stufen.clone();
                stufen.sort_by(|x, y| x.0.total_cmp(&y.0));
                for (stelle, farbe) in stufen {
                    (f.c.cairo_pattern_add_color_stop_rgba)(muster, stelle, farbe[0], farbe[1], farbe[2], farbe[3] * f.deckung);
                }
                (f.c.cairo_set_source)(stift, muster);
                (f.c.cairo_pattern_destroy)(muster);
            }
            None => (f.c.cairo_set_source_rgba)(stift, f.farbe[0], f.farbe[1], f.farbe[2], f.farbe[3] * f.deckung),
        }
    }
}

/// Stellt Dicke, Enden und Strichelung für eine Linie ein.
unsafe fn linie_einstellen(f: &Fenster, stift: Z, dicke: f64) {
    unsafe {
        (f.c.cairo_set_line_width)(stift, dicke.max(0.0));
        (f.c.cairo_set_line_cap)(stift, i32::from(f.runde_enden));
        (f.c.cairo_set_line_join)(stift, i32::from(f.runde_enden));
        if f.strich.0 > 0.0 {
            let muster = [f.strich.0, f.strich.1];
            (f.c.cairo_set_dash)(stift, muster.as_ptr(), 2, 0.0);
        } else {
            (f.c.cairo_set_dash)(stift, std::ptr::null(), 0, 0.0);
        }
    }
}

/// Macht einen Bereich im Speicher weich (dreimal über Kästchen gemittelt: fast wie Gauß).
/// Bearbeitet nur die Deckung (das vierte Byte jedes Bildpunkts).
fn weich_machen(daten: &mut [u8], schritt: usize, bereich: (usize, usize, usize, usize), radius: usize) {
    let (x1, y1, x2, y2) = bereich;
    if radius == 0 || x2 <= x1 || y2 <= y1 {
        return;
    }
    let (breite, hoehe) = (x2 - x1, y2 - y1);
    let mut zeile = vec![0u32; breite.max(hoehe)];
    for _ in 0..3 {
        // Quer
        for y in y1..y2 {
            let anfang = y * schritt + x1 * 4 + 3;
            for (i, wert) in zeile[..breite].iter_mut().enumerate() {
                *wert = daten[anfang + i * 4] as u32;
            }
            let mut summe: u32 = zeile[..radius.min(breite)].iter().sum();
            for i in 0..breite {
                if i + radius < breite {
                    summe += zeile[i + radius];
                }
                if i > radius {
                    summe -= zeile[i - radius - 1];
                }
                daten[anfang + i * 4] = (summe / (2 * radius as u32 + 1)) as u8;
            }
        }
        // Hoch
        for x in x1..x2 {
            let anfang = y1 * schritt + x * 4 + 3;
            for (i, wert) in zeile[..hoehe].iter_mut().enumerate() {
                *wert = daten[anfang + i * schritt] as u32;
            }
            let mut summe: u32 = zeile[..radius.min(hoehe)].iter().sum();
            for i in 0..hoehe {
                if i + radius < hoehe {
                    summe += zeile[i + radius];
                }
                if i > radius {
                    summe -= zeile[i - radius - 1];
                }
                daten[anfang + i * schritt] = (summe / (2 * radius as u32 + 1)) as u8;
            }
        }
    }
}

/// Zeichnet etwas dorthin, wo gerade gezeichnet wird. Soll es leuchten, entsteht es zuerst in
/// einem eigenen Bild; dessen Umriss wird weich gemacht und in der Farbe des Scheins darunter gelegt.
unsafe fn zeichne(f: &mut Fenster, aktion: &dyn Fn(&Fenster, Z)) {
    unsafe {
        if let Some((weite, farbe)) = f.leuchten {
            let ziel = match f.bild_ziel.and_then(|n| f.bilder[n].as_ref()) {
                Some(bild) => (bild.breite, bild.hoehe),
                None => (f.breite, f.hoehe),
            };
            if f.leucht_groesse != ziel || f.leucht_flaeche.is_null() {
                if !f.leucht_flaeche.is_null() {
                    (f.c.cairo_surface_destroy)(f.leucht_flaeche);
                }
                f.leucht_flaeche = (f.c.cairo_image_surface_create)(BILD_MIT_DECKUNG, ziel.0, ziel.1);
                f.leucht_groesse = ziel;
            }
            let flaeche = f.leucht_flaeche;
            let stift = (f.c.cairo_create)(flaeche);
            (f.c.cairo_set_operator)(stift, MISCHEN_LEEREN);
            (f.c.cairo_paint)(stift);
            (f.c.cairo_set_operator)(stift, MISCHEN_DRUEBER);
            let mut lage = GERADE;
            (f.c.cairo_get_matrix)(f.stift, &mut lage);
            (f.c.cairo_set_matrix)(stift, &lage);
            aktion(f, stift);
            (f.c.cairo_destroy)(stift);
            (f.c.cairo_surface_flush)(flaeche);
            let schritt = (f.c.cairo_image_surface_get_stride)(flaeche) as usize;
            let (breite, hoehe) = (ziel.0 as usize, ziel.1 as usize);
            let daten = std::slice::from_raw_parts_mut((f.c.cairo_image_surface_get_data)(flaeche), schritt * hoehe);
            // Wo überhaupt etwas ist: Nur dort (und so weit der Schein reicht) wird gerechnet.
            let (mut x1, mut y1, mut x2, mut y2) = (breite, hoehe, 0, 0);
            for y in 0..hoehe {
                let zeile = &daten[y * schritt..y * schritt + breite * 4];
                if let Some(erster) = zeile.iter().skip(3).step_by(4).position(|a| *a != 0) {
                    let letzter = breite - 1 - zeile.iter().skip(3).step_by(4).rev().position(|a| *a != 0).unwrap_or(0);
                    x1 = x1.min(erster);
                    x2 = x2.max(letzter + 1);
                    y1 = y1.min(y);
                    y2 = y2.max(y + 1);
                }
            }
            if x2 > x1 {
                // Die Weite ist im Maß des Programms; am Bildschirm gilt, wie stark gerade vergrößert ist.
                let massstab = (lage.xx * lage.xx + lage.yx * lage.yx).sqrt().max(0.01);
                let weich = weite / 2.0 * massstab;
                let radius = (((4.0 * weich * weich + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize;
                let rand = radius * 3 + 1;
                let bereich = (x1.saturating_sub(rand), y1.saturating_sub(rand), (x2 + rand).min(breite), (y2 + rand).min(hoehe));
                weich_machen(daten, schritt, bereich, radius);
                (f.c.cairo_surface_mark_dirty)(flaeche);
                (f.c.cairo_save)(f.stift);
                (f.c.cairo_identity_matrix)(f.stift);
                (f.c.cairo_set_source_rgba)(f.stift, farbe[0], farbe[1], farbe[2], farbe[3]);
                (f.c.cairo_mask_surface)(f.stift, flaeche, 0.0, 0.0);
                (f.c.cairo_restore)(f.stift);
            }
        }
        aktion(f, f.stift);
    }
}

unsafe fn fuellen(f: &mut Fenster, weg: &dyn Fn(&Fenster, Z)) {
    unsafe {
        zeichne(f, &|f, stift| {
            (f.c.cairo_new_path)(stift);
            weg(f, stift);
            quelle(f, stift);
            (f.c.cairo_fill)(stift);
        });
    }
}

unsafe fn ziehen(f: &mut Fenster, dicke: f64, weg: &dyn Fn(&Fenster, Z)) {
    unsafe {
        zeichne(f, &|f, stift| {
            (f.c.cairo_new_path)(stift);
            weg(f, stift);
            quelle(f, stift);
            linie_einstellen(f, stift, dicke);
            (f.c.cairo_stroke)(stift);
        });
    }
}

/// Ein Rechteck mit runden Ecken als Weg.
unsafe fn rund_weg(f: &Fenster, stift: Z, x: f64, y: f64, breite: f64, hoehe: f64, radius: f64) {
    let r = radius.max(0.0).min(breite.abs() / 2.0).min(hoehe.abs() / 2.0);
    let halb = std::f64::consts::FRAC_PI_2;
    unsafe {
        if r <= 0.0 {
            (f.c.cairo_rectangle)(stift, x, y, breite, hoehe);
            return;
        }
        (f.c.cairo_new_sub_path)(stift);
        (f.c.cairo_arc)(stift, x + breite - r, y + r, r, -halb, 0.0);
        (f.c.cairo_arc)(stift, x + breite - r, y + hoehe - r, r, 0.0, halb);
        (f.c.cairo_arc)(stift, x + r, y + hoehe - r, r, halb, 2.0 * halb);
        (f.c.cairo_arc)(stift, x + r, y + r, r, 2.0 * halb, 3.0 * halb);
        (f.c.cairo_close_path)(stift);
    }
}

/// `hintagrund()`: füllt alles.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_hintergrund() {
    let f = zeichnen();
    unsafe {
        (f.c.cairo_save)(f.stift);
        (f.c.cairo_identity_matrix)(f.stift);
        quelle(f, f.stift);
        (f.c.cairo_paint)(f.stift);
        (f.c.cairo_restore)(f.stift);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_rechteck(x: f64, y: f64, breite: f64, hoehe: f64) {
    unsafe { fuellen(zeichnen(), &|f, s| (f.c.cairo_rectangle)(s, x, y, breite, hoehe)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_rechteck_rand(x: f64, y: f64, breite: f64, hoehe: f64, dicke: f64) {
    unsafe { ziehen(zeichnen(), dicke, &|f, s| (f.c.cairo_rectangle)(s, x, y, breite, hoehe)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_rechteck_rund(x: f64, y: f64, breite: f64, hoehe: f64, radius: f64) {
    unsafe { fuellen(zeichnen(), &|f, s| rund_weg(f, s, x, y, breite, hoehe, radius)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_rechteck_rund_rand(x: f64, y: f64, breite: f64, hoehe: f64, radius: f64, dicke: f64) {
    unsafe { ziehen(zeichnen(), dicke, &|f, s| rund_weg(f, s, x, y, breite, hoehe, radius)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_ellipse(x: f64, y: f64, radius_x: f64, radius_y: f64) {
    if !(radius_x > 0.0 && radius_y > 0.0) {
        return;
    }
    unsafe {
        fuellen(zeichnen(), &|f, s| {
            (f.c.cairo_save)(s);
            (f.c.cairo_translate)(s, x, y);
            (f.c.cairo_scale)(s, radius_x, radius_y);
            (f.c.cairo_arc)(s, 0.0, 0.0, 1.0, 0.0, std::f64::consts::TAU);
            (f.c.cairo_restore)(s);
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_kreis_rand(x: f64, y: f64, radius: f64, dicke: f64) {
    if !(radius > 0.0) {
        return;
    }
    unsafe { ziehen(zeichnen(), dicke, &|f, s| (f.c.cairo_arc)(s, x, y, radius, 0.0, std::f64::consts::TAU)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_linie(x1: f64, y1: f64, x2: f64, y2: f64, dicke: f64) {
    unsafe {
        ziehen(zeichnen(), dicke, &|f, s| {
            (f.c.cairo_move_to)(s, x1, y1);
            (f.c.cairo_line_to)(s, x2, y2);
        });
    }
}

/// Die Punkte aus einer Liste `[x, y, x, y, ...]`.
unsafe fn punkte_aus(liste: *const ListenKopf) -> Vec<(f64, f64)> {
    unsafe {
        let anzahl = (*liste).laenge as usize;
        let zahlen = std::slice::from_raw_parts((*liste).daten as *const f64, anzahl);
        zahlen.chunks_exact(2).map(|p| (p[0], p[1])).collect()
    }
}

unsafe fn punkte_weg(f: &Fenster, stift: Z, punkte: &[(f64, f64)], zu: bool) {
    unsafe {
        for (i, (x, y)) in punkte.iter().enumerate() {
            if i == 0 {
                (f.c.cairo_move_to)(stift, *x, *y);
            } else {
                (f.c.cairo_line_to)(stift, *x, *y);
            }
        }
        if zu {
            (f.c.cairo_close_path)(stift);
        }
    }
}

/// # Safety
/// `punkte` muss eine gültige Liste von KOMMAZOI sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_vieleck(punkte: *const ListenKopf) {
    let punkte = unsafe { punkte_aus(punkte) };
    if punkte.len() >= 3 {
        unsafe { fuellen(zeichnen(), &|f, s| punkte_weg(f, s, &punkte, true)) };
    }
}

/// # Safety
/// `punkte` muss eine gültige Liste von KOMMAZOI sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_linienzug(punkte: *const ListenKopf, dicke: f64, zu: bool) {
    let punkte = unsafe { punkte_aus(punkte) };
    if punkte.len() >= 2 {
        unsafe { ziehen(zeichnen(), dicke, &|f, s| punkte_weg(f, s, &punkte, zu)) };
    }
}

unsafe fn bogen_weg(f: &Fenster, stift: Z, x: f64, y: f64, radius: f64, von: f64, bis: f64) {
    unsafe {
        if bis >= von {
            (f.c.cairo_arc)(stift, x, y, radius, von, bis);
        } else {
            (f.c.cairo_arc_negative)(stift, x, y, radius, von, bis);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bogen(x: f64, y: f64, radius: f64, von: f64, bis: f64, dicke: f64) {
    if !(radius > 0.0) {
        return;
    }
    unsafe { ziehen(zeichnen(), dicke, &|f, s| bogen_weg(f, s, x, y, radius, von, bis)) };
}

// ------------------------------------------------------------- freie Formen und Ausschnitte

unsafe fn form_weg(f: &Fenster, stift: Z, form: &[Schritt]) {
    unsafe {
        for schritt in form {
            match *schritt {
                Schritt::Geh(x, y) => (f.c.cairo_move_to)(stift, x, y),
                Schritt::Linie(x, y) => (f.c.cairo_line_to)(stift, x, y),
                Schritt::Kurve(a, b, c, d, x, y) => (f.c.cairo_curve_to)(stift, a, b, c, d, x, y),
                Schritt::Bogen(x, y, r, von, bis) => bogen_weg(f, stift, x, y, r, von, bis),
                Schritt::Zu => (f.c.cairo_close_path)(stift),
            }
        }
    }
}

/// Wo die Form gerade aufhört (für Kurven, die von dort weitergehen).
fn form_ende(form: &[Schritt]) -> (f64, f64) {
    for schritt in form.iter().rev() {
        match *schritt {
            Schritt::Geh(x, y) | Schritt::Linie(x, y) | Schritt::Kurve(_, _, _, _, x, y) => return (x, y),
            Schritt::Bogen(x, y, r, _, bis) => return (x + r * bis.cos(), y + r * bis.sin()),
            Schritt::Zu => {}
        }
    }
    (0.0, 0.0)
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_anfang() {
    fenster().form.clear();
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_geh(x: f64, y: f64) {
    fenster().form.push(Schritt::Geh(x, y));
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_linie(x: f64, y: f64) {
    fenster().form.push(Schritt::Linie(x, y));
}

/// Eine Kurve mit einem Punkt, zu dem sie sich biegt.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_kurve(zx: f64, zy: f64, x: f64, y: f64) {
    let f = fenster();
    let (ax, ay) = form_ende(&f.form);
    let dritt = 2.0 / 3.0;
    f.form.push(Schritt::Kurve(ax + dritt * (zx - ax), ay + dritt * (zy - ay), x + dritt * (zx - x), y + dritt * (zy - y), x, y));
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_kurve3(z1x: f64, z1y: f64, z2x: f64, z2y: f64, x: f64, y: f64) {
    fenster().form.push(Schritt::Kurve(z1x, z1y, z2x, z2y, x, y));
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_bogen(x: f64, y: f64, radius: f64, von: f64, bis: f64) {
    if radius > 0.0 {
        fenster().form.push(Schritt::Bogen(x, y, radius, von, bis));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_zu() {
    fenster().form.push(Schritt::Zu);
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_fuellen() {
    let f = zeichnen();
    let form = f.form.clone();
    unsafe { fuellen(f, &|f, s| form_weg(f, s, &form)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_form_rand(dicke: f64) {
    let f = zeichnen();
    let form = f.form.clone();
    unsafe { ziehen(f, dicke, &|f, s| form_weg(f, s, &form)) };
}

/// Setzt einen Ausschnitt: Ab jetzt wird nur in dieser Form gezeichnet.
unsafe fn ausschnitt(f: &mut Fenster, form: Vec<Schritt>) {
    unsafe {
        let mut lage = GERADE;
        (f.c.cairo_get_matrix)(f.stift, &mut lage);
        (f.c.cairo_new_path)(f.stift);
        form_weg(f, f.stift, &form);
        (f.c.cairo_clip)(f.stift);
        f.ausschnitte.push(Ausschnitt { lage, form });
    }
}

/// Ein Rechteck (mit runden Ecken) als Schritte einer Form.
fn rund_form(x: f64, y: f64, breite: f64, hoehe: f64, radius: f64) -> Vec<Schritt> {
    let r = radius.max(0.0).min(breite.abs() / 2.0).min(hoehe.abs() / 2.0);
    let halb = std::f64::consts::FRAC_PI_2;
    if r <= 0.0 {
        return vec![Schritt::Geh(x, y), Schritt::Linie(x + breite, y), Schritt::Linie(x + breite, y + hoehe), Schritt::Linie(x, y + hoehe), Schritt::Zu];
    }
    vec![
        Schritt::Geh(x + breite - r, y),
        Schritt::Bogen(x + breite - r, y + r, r, -halb, 0.0),
        Schritt::Bogen(x + breite - r, y + hoehe - r, r, 0.0, halb),
        Schritt::Bogen(x + r, y + hoehe - r, r, halb, 2.0 * halb),
        Schritt::Bogen(x + r, y + r, r, 2.0 * halb, 3.0 * halb),
        Schritt::Zu,
    ]
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_ausschnitt_rechteck(x: f64, y: f64, breite: f64, hoehe: f64) {
    unsafe { ausschnitt(zeichnen(), rund_form(x, y, breite, hoehe, 0.0)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_ausschnitt_rund(x: f64, y: f64, breite: f64, hoehe: f64, radius: f64) {
    unsafe { ausschnitt(zeichnen(), rund_form(x, y, breite, hoehe, radius)) };
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_ausschnitt_kreis(x: f64, y: f64, radius: f64) {
    let r = radius.max(0.0);
    unsafe { ausschnitt(zeichnen(), vec![Schritt::Geh(x + r, y), Schritt::Bogen(x, y, r, 0.0, std::f64::consts::TAU), Schritt::Zu]) };
}

/// Setzt alle Ausschnitte, die für das Ziel gerade gelten, neu (nachdem einer weggefallen ist).
unsafe fn ausschnitte_neu(f: &mut Fenster) {
    unsafe {
        let mut jetzt = GERADE;
        (f.c.cairo_get_matrix)(f.stift, &mut jetzt);
        (f.c.cairo_reset_clip)(f.stift);
        for i in f.ausschnitte_unten..f.ausschnitte.len() {
            (f.c.cairo_set_matrix)(f.stift, &f.ausschnitte[i].lage);
            (f.c.cairo_new_path)(f.stift);
            form_weg(f, f.stift, &f.ausschnitte[i].form);
            (f.c.cairo_clip)(f.stift);
        }
        (f.c.cairo_set_matrix)(f.stift, &jetzt);
    }
}

/// `ausschnitt_aus()`: Der zuletzt gesetzte Ausschnitt gilt nicht mehr.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_ausschnitt_aus() {
    let f = zeichnen();
    if f.ausschnitte.len() <= f.ausschnitte_unten {
        stopp("ausschnitt_aus() ohne an Ausschnitt davua.");
    }
    f.ausschnitte.pop();
    unsafe { ausschnitte_neu(f) };
}

// ------------------------------------------------------------- Text

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_schrift(groesse: f64, fett: bool) {
    fenster().schrift = (groesse.clamp(1.0, 2000.0), fett);
}

/// `CAIRO_ANTIALIAS_GRAY`
const GLATT_IN_GRAU: i32 = 2;

unsafe fn schrift_einstellen(f: &Fenster, stift: Z) {
    unsafe {
        (f.c.cairo_select_font_face)(stift, c"sans-serif".as_ptr(), 0, i32::from(f.schrift.1));
        (f.c.cairo_set_font_size)(stift, f.schrift.0);
        // Kanten in Grau glätten, nicht in Farbe: Farbsäume passen nur auf manche Bildschirme und
        // stören beim Leuchten und in gespeicherten Bildern.
        let wahl = (f.c.cairo_font_options_create)();
        (f.c.cairo_font_options_set_antialias)(wahl, GLATT_IN_GRAU);
        (f.c.cairo_set_font_options)(stift, wahl);
        (f.c.cairo_font_options_destroy)(wahl);
    }
}

/// Wo ein Text hingehört: welcher Punkt von ihm an (x, y) liegt (Anteil quer und hoch).
fn ausrichtung_teile(ausrichtung: i64) -> (f64, f64) {
    match ausrichtung {
        1 => (0.5, 0.5),
        2 => (1.0, 0.0),
        3 => (0.0, 0.5),
        4 => (1.0, 0.5),
        5 => (0.5, 1.0),
        6 => (0.5, 0.0),
        _ => (0.0, 0.0),
    }
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_text(x: f64, y: f64, text: *const TextKopf, ausrichtung: i64) {
    let inhalt = c_text(unsafe { bytes(text) });
    let (quer, hoch) = ausrichtung_teile(ausrichtung);
    unsafe {
        zeichne(zeichnen(), &|f, s| {
            schrift_einstellen(f, s);
            let mut masse = TextMasse::default();
            let mut schrift = SchriftMasse::default();
            (f.c.cairo_text_extents)(s, inhalt.as_ptr(), &mut masse);
            (f.c.cairo_font_extents)(s, &mut schrift);
            let zeile = schrift.aufstieg + schrift.abstieg;
            quelle(f, s);
            (f.c.cairo_new_path)(s);
            (f.c.cairo_move_to)(s, x - quer * masse.x_weiter, y - hoch * zeile + schrift.aufstieg);
            (f.c.cairo_show_text)(s, inhalt.as_ptr());
        });
    }
}

/// # Safety
/// `text` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_text_breite(text: *const TextKopf) -> f64 {
    let f = fenster();
    let inhalt = c_text(unsafe { bytes(text) });
    unsafe {
        schrift_einstellen(f, f.stift);
        let mut masse = TextMasse::default();
        (f.c.cairo_text_extents)(f.stift, inhalt.as_ptr(), &mut masse);
        masse.x_weiter
    }
}

// ------------------------------------------------------------- Bilder

fn hol_bild(f: &Fenster, nummer: i64) -> &Bild {
    match usize::try_from(nummer).ok().and_then(|n| f.bilder.get(n)).and_then(Option::as_ref) {
        Some(bild) => bild,
        None => stopp(&format!("A Büd mit da Numma {nummer} gibt's ned (oda nimma).")),
    }
}

fn bild_ablegen(f: &mut Fenster, bild: Bild) -> i64 {
    match f.bilder.iter().position(Option::is_none) {
        Some(frei) => {
            f.bilder[frei] = Some(bild);
            frei as i64
        }
        None => {
            f.bilder.push(Some(bild));
            f.bilder.len() as i64 - 1
        }
    }
}

/// Liest ein Bild, das kein PNG ist, mit gdk-pixbuf, und macht daraus eines für Cairo.
unsafe fn bild_mit_pixbuf(f: &Fenster, pfad: &CString) -> Result<Z, String> {
    unsafe {
        let p = Pixbuf::laden().map_err(|_| "Des is ka PNG-Büd (fia JPG, BMP und GIF braucht's unta Linux gdk-pixbuf).".to_string())?;
        let mut fehler: Z = std::ptr::null_mut();
        let quelle = (p.gdk_pixbuf_new_from_file)(pfad.as_ptr(), &mut fehler);
        if quelle.is_null() {
            return Err("Des is ka Büd, des i lesn kaun.".to_string());
        }
        let (breite, hoehe) = ((p.gdk_pixbuf_get_width)(quelle), (p.gdk_pixbuf_get_height)(quelle));
        let (zeile, kanaele) = ((p.gdk_pixbuf_get_rowstride)(quelle) as usize, (p.gdk_pixbuf_get_n_channels)(quelle) as usize);
        let punkte = (p.gdk_pixbuf_get_pixels)(quelle);
        let flaeche = (f.c.cairo_image_surface_create)(BILD_MIT_DECKUNG, breite, hoehe);
        let schritt = (f.c.cairo_image_surface_get_stride)(flaeche) as usize;
        let ziel = (f.c.cairo_image_surface_get_data)(flaeche);
        for y in 0..hoehe as usize {
            for x in 0..breite as usize {
                let von = punkte.add(y * zeile + x * kanaele);
                let (r, g, b) = (*von as u32, *von.add(1) as u32, *von.add(2) as u32);
                let a = if kanaele >= 4 { *von.add(3) as u32 } else { 255 };
                // Cairo will die Farben schon mit der Deckung malgenommen: blau, grün, rot, Deckung.
                let nach = ziel.add(y * schritt + x * 4);
                *nach = (b * a / 255) as u8;
                *nach.add(1) = (g * a / 255) as u8;
                *nach.add(2) = (r * a / 255) as u8;
                *nach.add(3) = a as u8;
            }
        }
        (f.c.cairo_surface_mark_dirty)(flaeche);
        Ok(flaeche)
    }
}

/// `lod_büd(pfad)`: die Nummer des Bildes, oder -1 (dann sagt `büd_roh_fehla()`, warum).
///
/// # Safety
/// `pfad` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_bild_laden(pfad: *const TextKopf) -> i64 {
    let f = fenster();
    let roh = unsafe { bytes(pfad) };
    let name = String::from_utf8_lossy(roh).into_owned();
    let c_pfad = c_text(roh);
    unsafe {
        let mut flaeche = (f.c.cairo_image_surface_create_from_png)(c_pfad.as_ptr());
        if (f.c.cairo_surface_status)(flaeche) != 0 {
            (f.c.cairo_surface_destroy)(flaeche);
            if !std::path::Path::new(&name).is_file() {
                f.bild_fehler = "De gibt's ned.".to_string();
                return -1;
            }
            match bild_mit_pixbuf(f, &c_pfad) {
                Ok(andere) => flaeche = andere,
                Err(warum) => {
                    f.bild_fehler = warum;
                    return -1;
                }
            }
        }
        let (breite, hoehe) = ((f.c.cairo_image_surface_get_width)(flaeche), (f.c.cairo_image_surface_get_height)(flaeche));
        bild_ablegen(f, Bild { flaeche, stift: std::ptr::null_mut(), breite, hoehe })
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_fehler() -> *mut TextKopf {
    neuer_text(fenster().bild_fehler.as_bytes())
}

/// `neichs_büd(breite, höhe)`: ein leeres, durchsichtiges Bild zum Hineinzeichnen.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_neu(breite: i64, hoehe: i64) -> i64 {
    let f = fenster();
    if !(1..=16384).contains(&breite) || !(1..=16384).contains(&hoehe) {
        stopp(&format!("A Büd mit {breite} moi {hoehe} Punkte? Des geht ned."));
    }
    let (breite, hoehe) = (breite as i32, hoehe as i32);
    unsafe {
        let flaeche = (f.c.cairo_image_surface_create)(BILD_MIT_DECKUNG, breite, hoehe);
        let stift = (f.c.cairo_create)(flaeche);
        bild_ablegen(f, Bild { flaeche, stift, breite, hoehe })
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_breite(nummer: i64) -> i64 {
    hol_bild(fenster(), nummer).breite as i64
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_hoehe(nummer: i64) -> i64 {
    hol_bild(fenster(), nummer).hoehe as i64
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_weg(nummer: i64) {
    let f = fenster();
    if f.bild_ziel == usize::try_from(nummer).ok() {
        unsafe { ins_fenster(f) };
    }
    if let Some(bild) = usize::try_from(nummer).ok().and_then(|n| f.bilder.get_mut(n)).and_then(Option::take) {
        unsafe {
            if !bild.stift.is_null() {
                (f.c.cairo_destroy)(bild.stift);
            }
            (f.c.cairo_surface_destroy)(bild.flaeche);
        }
    }
}

/// `büd_glott(jo)`: vergrößerte Bilder weich oder mit sichtbaren Kästchen.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_glatt(glatt: bool) {
    fenster().glatt = glatt;
}

/// Ein Stück vom Bild in ein Rechteck.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_teil(nummer: i64, qx: f64, qy: f64, qb: f64, qh: f64, x: f64, y: f64, breite: f64, hoehe: f64) {
    let f = zeichnen();
    if f.bild_ziel == Some(nummer.max(0) as usize) {
        stopp("A Büd kaun ma ned in si söwa einezeichnen.");
    }
    let flaeche = hol_bild(f, nummer).flaeche;
    if !(qb > 0.0 && qh > 0.0) || breite == 0.0 || hoehe == 0.0 {
        return;
    }
    unsafe {
        (f.c.cairo_surface_flush)(flaeche);
        zeichne(f, &|f, s| {
            (f.c.cairo_save)(s);
            (f.c.cairo_translate)(s, x, y);
            (f.c.cairo_scale)(s, breite / qb, hoehe / qh);
            (f.c.cairo_translate)(s, -qx, -qy);
            (f.c.cairo_new_path)(s);
            (f.c.cairo_rectangle)(s, qx, qy, qb, qh);
            (f.c.cairo_clip)(s);
            (f.c.cairo_set_source_surface)(s, flaeche, 0.0, 0.0);
            (f.c.cairo_pattern_set_filter)((f.c.cairo_get_source)(s), if f.glatt { FILTER_WEICH } else { FILTER_KAESTCHEN });
            (f.c.cairo_paint_with_alpha)(s, f.deckung);
            (f.c.cairo_restore)(s);
        });
        // Der Ausschnitt für das Stück ist mit dem Zurückstellen weg; die des Programms gelten weiter.
    }
}

/// Das ganze Bild in ein Rechteck.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild(nummer: i64, x: f64, y: f64, breite: f64, hoehe: f64) {
    let (b, h) = {
        let bild = hol_bild(fenster(), nummer);
        (bild.breite as f64, bild.hoehe as f64)
    };
    oida_g_bild_teil(nummer, 0.0, 0.0, b, h, x, y, breite, hoehe);
}

/// Zurück ins Fenster: Lage und Ausschnitte von dort gelten wieder.
unsafe fn ins_fenster(f: &mut Fenster) {
    if f.bild_ziel.take().is_none() {
        return;
    }
    unsafe {
        (f.c.cairo_reset_clip)(f.stift);
        f.ausschnitte.truncate(f.ausschnitte_unten);
        f.ausschnitte_unten = 0;
        f.stift = f.haupt_stift;
        f.gemerkt = std::mem::take(&mut f.haupt_gemerkt);
        (f.c.cairo_set_matrix)(f.stift, &f.haupt_lage);
        (f.c.cairo_set_operator)(f.stift, if f.dazu { MISCHEN_DAZU } else { MISCHEN_DRUEBER });
    }
}

/// `moi_in(büd)` und (mit -1) `moi_ins_fensta()`: wohin ab jetzt gezeichnet wird.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_ziel(nummer: i64) {
    let f = zeichnen();
    unsafe { ins_fenster(f) };
    if nummer < 0 {
        return;
    }
    let stift = hol_bild(f, nummer).stift;
    if stift.is_null() {
        stopp("In a Büd aus ana Datei kaun ma ned einezeichnen. Leg ans mit neichs_büd() au und zeichn des aundare eine.");
    }
    unsafe {
        (f.c.cairo_get_matrix)(f.stift, &mut f.haupt_lage);
        f.haupt_gemerkt = std::mem::take(&mut f.gemerkt);
        f.ausschnitte_unten = f.ausschnitte.len();
        f.stift = stift;
        f.bild_ziel = Some(nummer as usize);
        (f.c.cairo_identity_matrix)(stift);
        (f.c.cairo_set_operator)(stift, if f.dazu { MISCHEN_DAZU } else { MISCHEN_DRUEBER });
    }
}

/// `büd_laar(büd)`: macht ein Bild zum Hineinzeichnen wieder ganz durchsichtig.
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_bild_leeren(nummer: i64) {
    let f = zeichnen();
    let stift = hol_bild(f, nummer).stift;
    if stift.is_null() {
        stopp("A Büd aus ana Datei kaun ma ned laar mochn.");
    }
    unsafe {
        (f.c.cairo_save)(stift);
        (f.c.cairo_reset_clip)(stift);
        (f.c.cairo_set_operator)(stift, MISCHEN_LEEREN);
        (f.c.cairo_paint)(stift);
        (f.c.cairo_restore)(stift);
        if f.bild_ziel == Some(nummer as usize) {
            ausschnitte_neu(f);
        }
    }
}

// ------------------------------------------------------------- Tasten und Maus

/// # Safety
/// `name` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_taste(name: *const TextKopf) -> bool {
    fenster().tasten[tasten_nummer(unsafe { bytes(name) })]
}

/// # Safety
/// `name` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_taste_neu(name: *const TextKopf) -> bool {
    fenster().tasten_neu[tasten_nummer(unsafe { bytes(name) })]
}

/// `taste_wieda(name)`: wie `taste_neich`, aber auch immer wieder, solange die Taste gehalten wird.
///
/// # Safety
/// `name` muss ein gültiger Text sein.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oida_g_taste_wieder(name: *const TextKopf) -> bool {
    fenster().tasten_wieder[tasten_nummer(unsafe { bytes(name) })]
}

/// `eingabe_text()`: was seit dem letzten Bild getippt wurde, als Text (meist leer oder ein Zeichen).
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_getippt() -> *mut TextKopf {
    neuer_text(fenster().getippt.as_bytes())
}

/// `voibüd(jo)`: bittet den Fensterverwalter, das Fenster über den ganzen Bildschirm zu legen
/// (oder wieder zurück).
#[unsafe(no_mangle)]
pub extern "C" fn oida_g_vollbild(an: bool) {
    let f = fenster();
    if f.vollbild == an {
        return;
    }
    f.vollbild = an;
    let Some((x, anzeige, fenster_nummer, _, _)) = &f.x else { return };
    unsafe {
        let zustand = (x.XInternAtom)(*anzeige, c"_NET_WM_STATE".as_ptr(), 0);
        let ganz = (x.XInternAtom)(*anzeige, c"_NET_WM_STATE_FULLSCREEN".as_ptr(), 0);
        // Eine Nachricht an den Fensterverwalter (ClientMessage, 33): Art, ..., Anzeige, Fenster,
        // "_NET_WM_STATE", 32 Bit je Wert, dann: dazu (1) oder weg (0), was, nichts, "von einem Programm".
        let mut ereignis = [0u64; 24];
        ereignis[0] = 33;
        ereignis[3] = *anzeige as u64;
        ereignis[4] = *fenster_nummer;
        ereignis[5] = zustand;
        ereignis[6] = 32;
        ereignis[7] = u64::from(an);
        ereignis[8] = ganz;
        ereignis[10] = 1;
        let wurzel = (x.XRootWindow)(*anzeige, (x.XDefaultScreen)(*anzeige));
        (x.XSendEvent)(*anzeige, wurzel, 0, (1 << 19) | (1 << 20), &mut ereignis);
        (x.XFlush)(*anzeige);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_ist_vollbild() -> bool {
    fenster().vollbild
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_maus_x() -> f64 {
    fenster().maus.0
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_maus_y() -> f64 {
    fenster().maus.1
}

fn maus_knopf(knopf: i64) -> usize {
    if !(1..=3).contains(&knopf) {
        stopp(&format!("An Mausknopf {knopf} gibt's ned. 1 is links, 2 rechts, 3 de Mittn."));
    }
    knopf as usize
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_maus_rad() -> f64 {
    fenster().rad
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_maus(knopf: i64) -> bool {
    fenster().maus_tasten[maus_knopf(knopf)]
}

#[unsafe(no_mangle)]
pub extern "C" fn oida_g_maus_neu(knopf: i64) -> bool {
    fenster().maus_neu[maus_knopf(knopf)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farben_tasten_und_drehbuch() {
        assert_eq!(farbe_aus_hex(b"#ff8000"), Some([1.0, 128.0 / 255.0, 0.0, 1.0]));
        assert_eq!(farbe_aus_hex(b"f80"), Some([1.0, 136.0 / 255.0, 0.0, 1.0]));
        assert_eq!(farbe_aus_hex(b"#00000080").map(|f| (f[3] * 255.0).round()), Some(128.0));
        assert_eq!(farbe_aus_hex(b"#12"), None);
        assert_eq!((tasten_nummer(b"a"), tasten_nummer(b"LAA"), tasten_nummer(b"F12"), tasten_nummer(b"obe")), (0x41, 0x20, 0x7B, 0x28));
        // Was X11 meldet, landet bei denselben Nummern.
        assert_eq!((taste_von_x(0x61), taste_von_x(0xff51), taste_von_x(0xffc9), taste_von_x(0xff0d)), (Some(0x41), Some(0x25), Some(0x7B), Some(0x0D)));
        assert_eq!(taste_von_x(0x1234), None);
        let buch = drehbuch_lesen("RECHTS@10-50, LAA@20,MAUS(480;350)@30,KLICK2@31,RADL_OBE@40-42");
        assert_eq!(buch.len(), 5);
        assert!(matches!(buch[0], (Eingabe::Taste(0x27), 10, 50)) && matches!(buch[3], (Eingabe::Klick(2), 31, 31)));
        assert!(matches!(buch[2].0, Eingabe::Maus(x, y) if x == 480.0 && y == 350.0));
    }

    #[test]
    fn weich_machen_verteilt_die_deckung() {
        // Ein einzelner deckender Punkt in der Mitte: Danach ist er blasser, und rundherum ist etwas.
        let (breite, hoehe) = (21, 21);
        let mut daten = vec![0u8; breite * hoehe * 4];
        daten[(10 * breite + 10) * 4 + 3] = 255;
        weich_machen(&mut daten, breite * 4, (0, 0, breite, hoehe), 2);
        let deckung = |x: usize, y: usize| daten[(y * breite + x) * 4 + 3];
        assert!(deckung(10, 10) < 255 && deckung(10, 10) > 0);
        assert!(deckung(12, 10) > 0 && deckung(10, 12) > 0);
        assert_eq!(deckung(0, 0), 0);
        // Links und rechts von der Mitte gleich viel.
        assert_eq!(deckung(8, 10), deckung(12, 10));
    }
}
