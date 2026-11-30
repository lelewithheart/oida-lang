//! Tests von Anfang bis Ende: `.oida`-Datei -> `oida` -> Programm -> Ausgabe.
//!
//! Diese Tests brauchen `clang` (unter Windows das aus llvm-mingw, siehe README).
//! Sie laufen unter Windows und unter Linux. Fenster zeichnen dabei in Bilder im Speicher
//! (ein echtes Fenster geht nur in einem einzigen Test auf). Für die Musik aus MP3-Dateien
//! braucht es unter Linux die Bibliothek libmpg123.
//!
//! - `beispiele/*.oida` und `tests/programme/*.oida`: müssen sich übersetzen
//!   lassen und genau das ausgeben, was in der `.erwartet`-Datei daneben steht.
//! - `tests/fehler/*.oida`: dürfen sich NICHT übersetzen lassen; jede Zeile
//!   der `.erwartet`-Datei muss in der Fehlermeldung vorkommen.
//! - `tests/laufzeitfehler/*.oida`: lassen sich übersetzen, brechen aber beim
//!   Laufen ab; `.erwartet` ist die Ausgabe davor, `.fehler` die Meldung.
//! - `tests/zoinpruefung/*.oida`: brechen nur ab, wenn mit `--mit-zoinprüfung`
//!   übersetzt wird (eine ganze Zahl wird zu groß); sonst laufen sie durch.
//!
//! Liegt neben einem Programm eine `.eingabe`-Datei, bekommt es deren Inhalt
//! als Eingabe (für `LIES`). Der Zufall startet in allen Tests mit demselben
//! Wert (`OIDA_SOMEN`), damit immer dasselbe herauskommt.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use oida_uebersetzer::lsp::Json;

fn oida() -> Command {
    let mut oida = Command::new(env!("CARGO_BIN_EXE_oida"));
    // Die Tests sollen wirklich übersetzen: nichts aus dem Zwischenspeicher. (Wie der arbeitet,
    // prüft ein eigener Test.)
    oida.env("OIDA_ZWISCHENSPEICHER", "aus");
    oida
}

/// Der Projektordner (dort liegen `beispiele/` und `woerterbuch.txt`).
fn wurzel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// Ein leerer Ordner für die Dateien eines Tests.
fn arbeitsordner(name: &str) -> PathBuf {
    let ordner = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&ordner);
    fs::create_dir_all(&ordner).unwrap();
    ordner
}

fn oida_dateien(ordner: &Path) -> Vec<PathBuf> {
    let mut dateien: Vec<PathBuf> = fs::read_dir(ordner)
        .unwrap_or_else(|e| panic!("{}: {e}", ordner.display()))
        .map(|eintrag| eintrag.unwrap().path())
        .filter(|pfad| pfad.extension().is_some_and(|e| e == "oida"))
        .collect();
    dateien.sort();
    assert!(!dateien.is_empty(), "keine .oida-Dateien in {}", ordner.display());
    dateien
}

fn name(datei: &Path) -> String {
    datei.file_stem().unwrap().to_string_lossy().into_owned()
}

/// Ausgabe als Text, Zeilenenden vereinheitlicht.
fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("Ausgabe ist kein UTF-8").replace("\r\n", "\n")
}

fn lies(datei: &Path) -> String {
    fs::read_to_string(datei).unwrap_or_else(|e| panic!("{}: {e}", datei.display())).replace("\r\n", "\n")
}

/// Übersetzt eine Datei und prüft, dass das geklappt hat.
fn uebersetze(quelle: &Path, exe: &Path, optionen: &[&str]) {
    let ergebnis = oida().arg(quelle).arg("-o").arg(exe).args(optionen).output().unwrap();
    assert!(
        ergebnis.status.success(),
        "{} lässt sich nicht übersetzen:\n{}",
        quelle.display(),
        text(&ergebnis.stderr)
    );
    assert!(exe.is_file(), "{} wurde nicht erzeugt", exe.display());
}

/// Der Befehl, um ein übersetztes Programm zu starten. `quelle` ist die
/// `.oida`-Datei dazu; liegt daneben eine `.eingabe`-Datei, ist das die Eingabe.
fn befehl(exe: &Path, quelle: Option<&Path>) -> Command {
    let mut befehl = Command::new(exe);
    befehl.env("OIDA_SOMEN", "1");
    // Auch die Uhr steht fest: Samstag, 28.11.2026, 22:15:03,250, eine Stunde vor der Weltzeit.
    befehl.env("OIDA_ZEIT_JETZT", "1795900503250").env("OIDA_ZEIT_VERSATZ", "60");
    // Programme mit Tönen bleiben im Test stumm.
    befehl.env("OIDA_TON_AUS", "1");
    // Programme, die Dateien schreiben, tun das im Arbeitsordner des Tests, nicht im Projekt.
    // Auch der Temp-Ordner ist für sie der Arbeitsordner des Tests: Zwei Tests lassen dasselbe
    // Programm zur selben Zeit laufen, und im echten Temp-Ordner würden sie sich die Dateien
    // gegenseitig überschreiben und löschen.
    if let Some(ordner) = exe.parent() {
        befehl.current_dir(ordner);
        for name in ["TMPDIR", "TMP", "TEMP"] {
            befehl.env(name, ordner);
        }
    }
    match quelle.map(|q| q.with_extension("eingabe")).filter(|e| e.is_file()) {
        Some(eingabe) => befehl.stdin(fs::File::open(eingabe).unwrap()),
        None => befehl.stdin(Stdio::null()),
    };
    befehl
}

fn starte(exe: &Path) -> Output {
    befehl(exe, None).output().unwrap_or_else(|e| panic!("{}: {e}", exe.display()))
}

/// Übersetzt alle Programme in einem Ordner (mit und ohne Optimierung)
/// und vergleicht die Ausgabe mit der `.erwartet`-Datei.
fn pruefe_programme(ordner: &Path, arbeitsname: &str) {
    let arbeit = arbeitsordner(arbeitsname);
    for quelle in oida_dateien(ordner) {
        let erwartet_datei = quelle.with_extension("erwartet");
        assert!(erwartet_datei.is_file(), "zu {} fehlt die .erwartet-Datei", quelle.display());
        let erwartet = lies(&erwartet_datei);
        for (art, optionen) in [("optimiert", &[][..]), ("ohne-optimierung", &["--ohne-optimierung"][..])] {
            let exe = arbeit.join(format!("{}-{art}.exe", name(&quelle)));
            uebersetze(&quelle, &exe, optionen);
            let lauf = befehl(&exe, Some(&quelle)).output().unwrap();
            assert!(lauf.status.success(), "{} ({art}) ist abgestürzt:\n{}", quelle.display(), text(&lauf.stderr));
            assert_eq!(text(&lauf.stdout), erwartet, "falsche Ausgabe von {} ({art})", quelle.display());
            assert_eq!(text(&lauf.stderr), "", "{} ({art}) schreibt Fehler", quelle.display());
        }
    }
}

#[test]
fn beispiele_geben_das_richtige_aus() {
    pruefe_programme(&wurzel().join("beispiele"), "beispiele");
}

#[test]
fn beispiele_fuers_netz_lassen_sich_uebersetzen() {
    // Sie reden mit dem Internet oder warten auf Gäste: Hier wird nur geprüft, dass sie stimmen.
    let arbeit = arbeitsordner("beispiele-netz");
    for quelle in oida_dateien(&wurzel().join("beispiele").join("netz")) {
        uebersetze(&quelle, &arbeit.join(format!("{}.exe", name(&quelle))), &[]);
    }
}

/// Die Einführung zum Lernen (einfuehrung/README.md): Jedes Programm darin läuft und gibt genau
/// das aus, was dort steht, und Programm und Ausgabe stehen wörtlich im Text.
#[test]
fn einfuehrung_stimmt() {
    let ordner = wurzel().join("einfuehrung");
    pruefe_programme(&ordner, "einfuehrung");
    pruefe_programme(&ordner.join("loesungen"), "einfuehrung-loesungen");
    let text = lies(&ordner.join("README.md"));
    for quelle in oida_dateien(&ordner) {
        let programm = lies(&quelle);
        assert!(text.contains(&format!("```\n{programm}```")), "{} steht nicht wörtlich in der Einführung", quelle.display());
        let ausgabe = lies(&quelle.with_extension("erwartet"));
        assert!(text.contains(&format!("```\n{ausgabe}```")), "Die Ausgabe von {} steht nicht wörtlich in der Einführung", quelle.display());
    }
    // Jede Lösung, auf die der Text zeigt, gibt es.
    for (stelle, _) in text.match_indices("](loesungen/") {
        let rest = &text[stelle + 2..];
        let datei = &rest[..rest.find(')').unwrap()];
        assert!(ordner.join(datei).is_file(), "{datei} fehlt");
    }
}

#[test]
fn testprogramme_geben_das_richtige_aus() {
    pruefe_programme(&tests().join("programme"), "programme");
}

/// Große Programme zerlegt der Compiler in Teile, die clang gleichzeitig übersetzt. Hier werden
/// alle Programme so gebaut, auch die kleinen (`OIDA_TEILE`): Sie müssen dasselbe ausgeben wie
/// in einem Stück, und es darf nichts übrig bleiben.
#[test]
fn in_teilen_uebersetzt_laeuft_alles_gleich() {
    let arbeit = arbeitsordner("in-teilen");
    let mut quellen = oida_dateien(&wurzel().join("beispiele"));
    quellen.extend(oida_dateien(&tests().join("programme")));
    for quelle in quellen {
        let exe = arbeit.join(format!("{}.exe", name(&quelle)));
        let ergebnis = oida().env("OIDA_TEILE", "4").arg(&quelle).arg("-o").arg(&exe).arg("--zeit").output().unwrap();
        assert!(ergebnis.status.success(), "{} lässt sich in Teilen nicht übersetzen:\n{}", quelle.display(), text(&ergebnis.stderr));
        let lauf = befehl(&exe, Some(&quelle)).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
        assert!(lauf.status.success(), "{}:\n{}", quelle.display(), text(&lauf.stderr));
        assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")), "{}", quelle.display());
        assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n", "{}", quelle.display());
    }
    // Und es waren wirklich Teile: Das Programm mit dem Wirt ist groß genug für mehrere.
    let ergebnis = oida()
        .env("OIDA_TEILE", "4")
        .arg(tests().join("programme").join("wirt.oida"))
        .arg("-o")
        .arg(arbeit.join("wirt2.exe"))
        .arg("--zeit")
        .output()
        .unwrap();
    let zeit = text(&ergebnis.stderr);
    let teile: usize = zeit.split(" Teile auf amoi").next().and_then(|vorn| vorn.rsplit('(').next()).and_then(|zahl| zahl.parse().ok()).unwrap_or(0);
    assert!((3..=8).contains(&teile), "{zeit}");
}

/// Der Zwischenspeicher: Was schon einmal übersetzt wurde, wird nicht noch einmal übersetzt,
/// und was sich geändert hat, schon.
#[test]
fn zwischenspeicher_merkt_sich_was_schon_uebersetzt_ist() {
    let arbeit = arbeitsordner("zwischenspeicher");
    let quelle = arbeit.join("probe.oida");
    let exe = arbeit.join("probe.exe");
    // Ein Programm, das groß genug ist, um in Teilen übersetzt zu werden.
    let wirt = lies(&tests().join("programme").join("wirt.oida"));
    fs::write(&quelle, &wirt).unwrap();
    // Der Zwischenspeicher dieses Tests liegt in seinem eigenen Ordner.
    let baue = |schalter: &[&str]| {
        let mut befehl = Command::new(env!("CARGO_BIN_EXE_oida"));
        for name in ["TEMP", "TMP", "TMPDIR", "XDG_CACHE_HOME"] {
            befehl.env(name, &arbeit);
        }
        let ergebnis = befehl.env("OIDA_TEILE", "4").arg(&quelle).arg("-o").arg(&exe).arg("--zeit").args(schalter).output().unwrap();
        assert!(ergebnis.status.success(), "{}", text(&ergebnis.stderr));
        text(&ergebnis.stderr)
    };
    let aus_dem_speicher = |zeit: &str| -> usize {
        zeit.split(" davo aus'm Zwischnspeicha").next().and_then(|vorn| vorn.rsplit(' ').next()).and_then(|zahl| zahl.parse().ok()).unwrap_or(usize::MAX)
    };
    let laeuft = || {
        let lauf = befehl(&exe, None).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
        assert!(lauf.status.success(), "{}", text(&lauf.stderr));
        text(&lauf.stdout)
    };

    // Das erste Mal: alles neu.
    let erstes = baue(&[]);
    assert_eq!(aus_dem_speicher(&erstes), 0, "{erstes}");
    let ausgabe = laeuft();
    assert_eq!(ausgabe, lies(&tests().join("programme").join("wirt.erwartet")));
    // Noch einmal dasselbe: Das fertige Programm liegt schon da.
    let zweites = baue(&[]);
    assert!(zweites.contains("des fertige Programm aus'm Zwischnspeicha"), "{zweites}");
    assert_eq!(laeuft(), ausgabe);
    // Mit --frisch wird trotzdem alles neu übersetzt.
    let frisch = baue(&["--frisch"]);
    assert_eq!(aus_dem_speicher(&frisch), 0, "{frisch}");
    // Ein Text im Programm ändert sich: Neu übersetzt wird nur, was ihn enthält, und das
    // Programm sagt jetzt den neuen.
    assert!(wirt.contains("\"Servas!\""));
    fs::write(&quelle, wirt.replace("\"Servas!\"", "\"Griaß eich!\"")).unwrap();
    let drittes = baue(&[]);
    assert!(!drittes.contains("des fertige Programm"), "{drittes}");
    let gefunden = aus_dem_speicher(&drittes);
    assert!(gefunden >= 1 && gefunden != usize::MAX, "{drittes}");
    assert_eq!(laeuft(), ausgabe.replace("Servas!", "Griaß eich!"));
    // Im Ordner liegen die Stücke und die fertigen Programme.
    let ordner = arbeit.join("oida").join("zwischenspeicher");
    let dateien: Vec<String> = fs::read_dir(&ordner).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(dateien.iter().any(|n| n.ends_with(".o")) && dateien.iter().filter(|n| n.ends_with(".prog")).count() == 2, "{dateien:?}");
}

/// Im Prüfmodus der Laufzeit (`OIDA_TEXTE_PRUEFEN`) wird am Ende gemeldet,
/// wie viele Texte nicht freigegeben wurden, und das Programm bricht ab,
/// wenn ein Text nach dem Freigeben noch verwendet wird. So prüft sich die
/// Referenzzählung des Compilers an allen Programmen selbst.
#[test]
fn texte_werden_alle_freigegeben() {
    let arbeit = arbeitsordner("texte-pruefen");
    let mut quellen = oida_dateien(&wurzel().join("beispiele"));
    quellen.extend(oida_dateien(&tests().join("programme")));
    for quelle in quellen {
        let erwartet = lies(&quelle.with_extension("erwartet"));
        for (art, optionen) in [("optimiert", &[][..]), ("ohne-optimierung", &["--ohne-optimierung"][..])] {
            let exe = arbeit.join(format!("{}-{art}.exe", name(&quelle)));
            uebersetze(&quelle, &exe, optionen);
            let lauf = befehl(&exe, Some(&quelle)).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
            assert!(lauf.status.success(), "{} ({art}):\n{}", quelle.display(), text(&lauf.stderr));
            assert_eq!(text(&lauf.stdout), erwartet, "{} ({art})", quelle.display());
            assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n", "{} ({art})", quelle.display());
        }
    }
}

#[test]
fn format_und_doku() {
    use std::io::Write;
    let arbeit = arbeitsordner("format");
    let datei = arbeit.join("wirr.oida");
    let wirr = "funktiaun f( a ZOI )gibt zruck ZOI\nwenn a>1 daun\ngib zruck a*2 oida\npasst scho\n  gib zruck 0 OIDA\npasst scho\n";
    let schoen = "FUNKTIAUN f(a ZOI) GIBT ZRUCK ZOI\n    WENN a > 1 DAUN\n        GIB ZRUCK a * 2 OIDA\n    PASST SCHO\n    GIB ZRUCK 0 OIDA\nPASST SCHO\n";
    fs::write(&datei, wirr).unwrap();

    // --schau sagt nur, was sich ändern würde (Code 1), und schreibt nichts.
    let schau = oida().arg("format").arg(&datei).arg("--schau").output().unwrap();
    assert_eq!(schau.status.code(), Some(1), "{}", text(&schau.stderr));
    assert!(text(&schau.stdout).contains("ghört zammgramt"));
    assert_eq!(lies(&datei), wirr);

    // Ein Ordner: alle .oida-Dateien darin. Danach ist nichts mehr zu tun.
    let lauf = oida().arg("format").arg(&arbeit).output().unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(text(&lauf.stdout).contains("zammgramt"));
    assert_eq!(lies(&datei), schoen);
    let schau = oida().arg("format").arg(&datei).arg("--schau").output().unwrap();
    assert_eq!(schau.status.code(), Some(0));
    assert!(text(&schau.stdout).contains("passt scho"));

    // Was sich nicht sicher in Form bringen lässt, bleibt, wie es ist.
    let kaputt = arbeit.join("kaputt.oida");
    fs::write(&kaputt, "WENN a DAUN\nx = 1 OIDA\n").unwrap();
    let lauf = oida().arg("format").arg(&kaputt).output().unwrap();
    assert_eq!(lauf.status.code(), Some(1));
    assert!(text(&lauf.stderr).contains("is no a Block offn"), "{}", text(&lauf.stderr));
    assert_eq!(lies(&kaputt), "WENN a DAUN\nx = 1 OIDA\n");

    // Für Editoren: von der Eingabe lesen, in Form ausgeben.
    let mut prozess = oida().arg("--formatier").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    prozess.stdin.take().unwrap().write_all(wirr.as_bytes()).unwrap();
    let ergebnis = prozess.wait_with_output().unwrap();
    assert!(ergebnis.status.success(), "{}", text(&ergebnis.stderr));
    assert_eq!(text(&ergebnis.stdout), schoen);

    // Jedes Beispiel bleibt nach dem Formatieren dasselbe Programm: gleiche Ausgabe.
    let beispiel = arbeit.join("heiriga.oida");
    fs::copy(wurzel().join("beispiele").join("heiriga.oida"), &beispiel).unwrap();
    // (Alle Einrückung weg: Der Formatierer muss sie genau so wieder herstellen.)
    let wirr_gemacht: String = lies(&beispiel).lines().map(|zeile| format!("{}
", zeile.trim_start())).collect();
    fs::write(&beispiel, wirr_gemacht).unwrap();
    assert!(oida().arg("format").arg(&beispiel).output().unwrap().status.success());
    assert_eq!(lies(&beispiel), lies(&wurzel().join("beispiele").join("heiriga.oida")));

    // oida doku: eine Beschreibung aus den Kommentaren, auf die Ausgabe oder in eine Datei.
    let mengen = wurzel().join("bibliothek").join("mengen.oida");
    let doku = oida().arg("doku").arg(&mengen).output().unwrap();
    assert!(doku.status.success(), "{}", text(&doku.stderr));
    let seite = text(&doku.stdout);
    assert!(seite.starts_with("# mengen.oida\n"), "{seite}");
    assert!(seite.contains("### `KLASSE Menge VON T IS A Schlissl`") && seite.contains("- `hot(wert T) GIBT ZRUCK JONA`: Ist der Wert dabei?"), "{seite}");
    let ziel = arbeit.join("mengen.md");
    let doku = oida().arg("doku").arg(&mengen).arg("-o").arg(&ziel).output().unwrap();
    assert!(doku.status.success(), "{}", text(&doku.stderr));
    assert_eq!(lies(&ziel), seite);
}

#[test]
fn fehler_im_programm_werden_gemeldet() {
    let arbeit = arbeitsordner("fehler");
    for quelle in oida_dateien(&tests().join("fehler")) {
        let exe = arbeit.join(format!("{}.exe", name(&quelle)));
        let ergebnis = oida().arg(&quelle).arg("-o").arg(&exe).output().unwrap();
        let meldung = text(&ergebnis.stderr);
        assert_eq!(ergebnis.status.code(), Some(1), "{}:\n{meldung}", quelle.display());
        assert!(!exe.exists(), "{}: trotz Fehler wurde eine .exe erzeugt", quelle.display());
        let datei = quelle.display().to_string();
        for zeile in lies(&quelle.with_extension("erwartet")).lines().filter(|z| !z.is_empty()) {
            // Zeilen mit ":zeile:spalte:" vorne müssen direkt hinter dem Dateinamen stehen.
            let gesucht = if zeile.starts_with(':') { format!("{datei}{zeile}") } else { zeile.to_string() };
            assert!(meldung.contains(&gesucht), "{}: erwartet war\n  {gesucht}\nbekommen:\n{meldung}", quelle.display());
        }
    }
}

#[test]
fn fehlermeldung_zeigt_die_stelle() {
    let quelle = tests().join("fehler").join("fehlendes_oida.oida");
    let ergebnis = oida().arg(&quelle).arg("-o").arg(arbeitsordner("stelle").join("x.exe")).output().unwrap();
    let meldung = text(&ergebnis.stderr);
    let erwartet = " 3 | SOG AU name = \"Franz\"\n   |                      ^\n";
    assert!(meldung.contains(erwartet), "{meldung}");
}

#[test]
fn zu_grosse_zahlen_laufen_still_ueber_und_melden_sich_nur_mit_schalter() {
    let arbeit = arbeitsordner("zoinpruefung");
    for quelle in oida_dateien(&tests().join("zoinpruefung")) {
        // Mit dem Schalter: eine Meldung samt Zeile, und was davor geschrieben wurde, ist da.
        for schalter in ["--mit-zoinprüfung", "--mit-zoinpruefung"] {
            for (art, optionen) in [("optimiert", vec![schalter]), ("ohne-optimierung", vec![schalter, "--ohne-optimierung"])] {
                let exe = arbeit.join(format!("{}-{art}.exe", name(&quelle)));
                uebersetze(&quelle, &exe, &optionen);
                let lauf = befehl(&exe, Some(&quelle)).output().unwrap();
                assert_eq!(lauf.status.code(), Some(1), "{} ({art})", quelle.display());
                assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")), "{} ({art})", quelle.display());
                assert_eq!(text(&lauf.stderr), lies(&quelle.with_extension("fehler")), "{} ({art})", quelle.display());
            }
        }
        // Ohne Schalter (die Vorgabe): Das Programm läuft durch und rechnet mit der übergelaufenen Zahl weiter.
        let exe = arbeit.join(format!("{}-ohne.exe", name(&quelle)));
        uebersetze(&quelle, &exe, &[]);
        let lauf = starte(&exe);
        assert_eq!(lauf.status.code(), Some(0), "{}: {}", quelle.display(), text(&lauf.stderr));
        assert!(text(&lauf.stdout).ends_with("nachher\n"), "{}: {}", quelle.display(), text(&lauf.stdout));
    }
    // Was dabei herauskommt: die größte Zahl plus 1 ist die kleinste.
    let exe = arbeit.join("plus.exe");
    uebersetze(&tests().join("zoinpruefung").join("ueberlauf_plus.oida"), &exe, &[]);
    assert_eq!(text(&starte(&exe).stdout), "vorher\n-9223372036854775808\nnachher\n");
    // Teilen durch 0 wird immer gemeldet, mit und ohne Schalter.
    for optionen in [&[][..], &["--mit-zoinprüfung"][..]] {
        let exe = arbeit.join("durch_null.exe");
        uebersetze(&tests().join("laufzeitfehler").join("durch_null.oida"), &exe, optionen);
        let lauf = starte(&exe);
        assert_eq!(lauf.status.code(), Some(1));
        assert_eq!(text(&lauf.stderr), "Heast! Zeile 3: Durch nix kaun ma ned teilen.\n");
    }
}

/// Ein `.tar.gz`, Byte für Byte selbst gebaut, so wie GitHub es ausliefert: Die Namen stehen als
/// rohes UTF-8 im Kopf jeder Datei (ohne Angabe der Zeichentabelle). Genau daran ist das
/// Auspacken unter Windows zuerst gescheitert: Aus `zöhn.oida` wurde `z├Âhn.oida`.
/// Gepackt wird nicht wirklich ("stored"): Das versteht jedes gzip.
fn tar_gz(dateien: &[(String, &str)]) -> Vec<u8> {
    let mut tar: Vec<u8> = Vec::new();
    for (name, inhalt) in dateien {
        let mut kopf = [0u8; 512];
        assert!(name.len() <= 100, "{name} ist für diesen einfachen Kopf zu lang");
        kopf[..name.len()].copy_from_slice(name.as_bytes());
        kopf[100..108].copy_from_slice(b"0000644\0");
        kopf[108..116].copy_from_slice(b"0000000\0");
        kopf[116..124].copy_from_slice(b"0000000\0");
        kopf[124..136].copy_from_slice(format!("{:011o}\0", inhalt.len()).as_bytes());
        kopf[136..148].copy_from_slice(b"00000000000\0");
        kopf[148..156].copy_from_slice(b"        "); // die Prüfsumme zählt hier als Leerzeichen
        kopf[156] = b'0';
        kopf[257..265].copy_from_slice(b"ustar\x0000");
        let summe: u32 = kopf.iter().map(|b| u32::from(*b)).sum();
        kopf[148..156].copy_from_slice(format!("{summe:06o}\0 ").as_bytes());
        tar.extend_from_slice(&kopf);
        tar.extend_from_slice(inhalt.as_bytes());
        tar.resize(tar.len().div_ceil(512) * 512, 0);
    }
    tar.resize(tar.len() + 1024, 0);

    let mut gz = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
    let stuecke: Vec<&[u8]> = tar.chunks(65535).collect();
    for (i, stueck) in stuecke.iter().enumerate() {
        gz.push(u8::from(i == stuecke.len() - 1));
        gz.extend_from_slice(&(stueck.len() as u16).to_le_bytes());
        gz.extend_from_slice(&(!(stueck.len() as u16)).to_le_bytes());
        gz.extend_from_slice(stueck);
    }
    let mut crc = 0xffff_ffffu32;
    for byte in &tar {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    gz.extend_from_slice(&(!crc).to_le_bytes());
    gz.extend_from_slice(&(tar.len() as u32).to_le_bytes());
    gz
}

/// Legt ein Paket so ab, wie GitHub es ausliefert: `<basis>/<wer>/<repo>/archive/<stand>.tar.gz`,
/// darin ein Ordner `<repo>-<stand>` mit den Dateien.
/// Die Marken (Versionen) eines Repositorys, so wie GitHub sie über info/refs nennt.
fn marken_ablegen(basis: &Path, wer: &str, repo: &str, marken: &[&str]) {
    let ziel = basis.join(wer).join(format!("{repo}.git")).join("info");
    fs::create_dir_all(&ziel).unwrap();
    let text: String = marken.iter().map(|m| format!("0123abcd refs/tags/{m}\n")).collect();
    fs::write(ziel.join("refs"), format!("001e# service=git-upload-pack\n0000ffff HEAD\n{text}0000")).unwrap();
}

fn paket_ablegen(basis: &Path, wer: &str, repo: &str, stand: &str, dateien: &[(&str, &str)]) {
    let mit_ordner: Vec<(String, &str)> = dateien.iter().map(|(name, inhalt)| (format!("{repo}-{stand}/{name}"), *inhalt)).collect();
    let ziel = basis.join(wer).join(repo).join("archive");
    fs::create_dir_all(&ziel).unwrap();
    fs::write(ziel.join(format!("{stand}.tar.gz")), tar_gz(&mit_ordner)).unwrap();
}

#[test]
fn pakete_mit_versionen_und_verzeichnis() {
    let arbeit = arbeitsordner("pakete-versionen");
    let (basis, projekt) = (arbeit.join("netz"), arbeit.join("projekt"));
    fs::create_dir_all(&projekt).unwrap();
    let zwischen = arbeit.join("zwischen");
    fs::create_dir_all(&zwischen).unwrap();
    let paket = |text: &str| format!("FUNKTIAUN wia() GIBT ZRUCK KETTN\n    GIB ZRUCK \"{text}\" OIDA\nPASST SCHO\n");
    // "Das Netz": tabelle hat vier Versionen (eine davon vorab) und den neuesten Commit (HEAD).
    for (stand, text) in [("v1.0.0", "1.0.0"), ("v1.2.0", "1.2.0"), ("v1.3.1", "1.3.1"), ("v2.0.0-beta", "2 vorab"), ("HEAD", "kopf")] {
        paket_ablegen(&basis, "franz", "tabelle", stand, &[("paket.oida", &paket(text))]);
    }
    marken_ablegen(&basis, "franz", "tabelle", &["v1.0.0", "v1.2.0", "v1.3.1", "v2.0.0-beta", "zwischendurch"]);
    fs::write(
        arbeit.join("verzeichnis.txt"),
        "# Pakete fia OIDA\ntabelle  franz/tabelle  Tabelln schee ausgebn\nwuerfel  franz/wuerfel  Würfeln und Münzen\n",
    )
    .unwrap();
    let oida_hier = |befehl: &str, argumente: &[&str]| {
        let quelle = format!("file:///{}", basis.display().to_string().replace('\\', "/").trim_start_matches('/'));
        oida()
            .arg(befehl)
            .args(argumente)
            .current_dir(&projekt)
            .env("OIDA_PAKET_QUELLE", quelle)
            .env("OIDA_PAKET_VERZEICHNIS", arbeit.join("verzeichnis.txt"))
            .envs([("TMP", &zwischen), ("TEMP", &zwischen), ("TMPDIR", &zwischen)])
            .output()
            .unwrap()
    };
    let hol = |argumente: &[&str]| oida_hier("hol", argumente);
    let drin = || lies(&projekt.join("pakete/tabelle/paket.oida"));
    let zeile = || lies(&projekt.join("pakete.txt")).lines().find(|z| z.starts_with("tabelle = ")).unwrap_or("").to_string();

    // Suchen im Verzeichnis.
    let suach = oida_hier("suach", &["tabel"]);
    assert!(suach.status.success(), "{}", text(&suach.stderr));
    assert_eq!(text(&suach.stdout), "tabelle  Tabelln schee ausgebn  (franz/tabelle)\n\nHoin mit: oida hol tabelle\n");
    let olle = text(&oida_hier("suach", &[]).stdout);
    assert!(olle.contains("tabelle  Tabelln schee ausgebn") && olle.contains("wuerfel  Würfeln und Münzen"), "{olle}");
    assert!(text(&oida_hier("suach", &["gibtsned"]).stdout).contains("Im Verzeichnis is nix zu \"gibtsned\"."));

    // Ein kurzer Name aus dem Verzeichnis, ohne Version: die neueste fertige (nicht die vorab).
    let lauf = hol(&["tabelle"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(text(&lauf.stdout).contains("Passt! 'tabelle' (v1.3.1) liegt in pakete/tabelle."), "{}", text(&lauf.stdout));
    assert!(drin().contains("1.3.1"));
    assert!(zeile().starts_with("tabelle = franz/tabelle@^1.3 v1.3.1 sha256:"), "{}", zeile());

    // Eine Anforderung: die neueste Version, die passt.
    let lauf = hol(&["franz/tabelle@~1.2"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(drin().contains("1.2.0") && zeile().starts_with("tabelle = franz/tabelle@~1.2 v1.2.0 sha256:"), "{}", zeile());
    let lauf = hol(&["tabelle@^1.0"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(drin().contains("1.3.1") && zeile().starts_with("tabelle = franz/tabelle@^1.0 v1.3.1 sha256:"), "{}", zeile());
    // Eine genaue Version, auch ohne "v"; und eine Vorabversion nur, wenn man sie verlangt.
    let lauf = hol(&["franz/tabelle@1.0.0"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(drin().contains("1.0.0") && zeile().starts_with("tabelle = franz/tabelle@1.0.0 v1.0.0 sha256:"), "{}", zeile());
    let lauf = hol(&["franz/tabelle@^2.0.0-beta"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(drin().contains("2 vorab"));
    // Was nicht passt, sagt, welche es gibt.
    let lauf = hol(&["franz/tabelle@^3"]);
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).contains("Zu @^3 passt ka Version von franz/tabelle. Es gibt: v2.0.0-beta, v1.3.1, v1.2.0, v1.0.0."), "{}", text(&lauf.stderr));
    assert!(drin().contains("2 vorab"), "das Paket von vorher bleibt");

    // Wieder holen bleibt beim eingetragenen Stand, auch wenn es inzwischen einen neueren gibt;
    // erst --neich nimmt den neuesten, der passt.
    let lauf = hol(&["franz/tabelle@^1.2"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    let liste = lies(&projekt.join("pakete.txt"));
    paket_ablegen(&basis, "franz", "tabelle", "v1.4.0", &[("paket.oida", &paket("1.4.0"))]);
    marken_ablegen(&basis, "franz", "tabelle", &["v1.0.0", "v1.2.0", "v1.3.1", "v1.4.0", "v2.0.0-beta"]);
    fs::remove_dir_all(projekt.join("pakete")).unwrap();
    let lauf = hol(&[]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(drin().contains("1.3.1"));
    assert_eq!(lies(&projekt.join("pakete.txt")), liste);
    let lauf = hol(&["--neich"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(drin().contains("1.4.0") && zeile().starts_with("tabelle = franz/tabelle@^1.2 v1.4.0 sha256:"), "{}", zeile());

    // Ein Paket, das eine andere Version verlangt, als schon da ist: Es bleibt die vorhandene, mit einem Hinweis.
    let zeile_tabelle = zeile().replace("@^1.2 v1.4.0", "@^1.0 v1.4.0");
    paket_ablegen(&basis, "franz", "bericht", "HEAD", &[("paket.oida", "FUNKTIAUN nix_do()\nPASST SCHO\n"), ("pakete.txt", &zeile_tabelle.replace("@^1.0", "@^2.0.0-beta").replace("v1.4.0", "v2.0.0-beta"))]);
    let lauf = hol(&["franz/bericht"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(text(&lauf.stdout).contains("Obacht: 'bericht' wü 'tabelle' in ^2.0.0-beta, do is oba v1.4.0. Es bleibt bei v1.4.0."), "{}", text(&lauf.stdout));
    assert!(drin().contains("1.4.0"));

    // Was nicht im Verzeichnis steht.
    let lauf = hol(&["gibtsned"]);
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).contains("'gibtsned' steht ned im Verzeichnis vo de Pakete. Schau mit: oida suach gibtsned"), "{}", text(&lauf.stderr));
    // Im Programm: mit dem Namen aus dem Verzeichnis.
    fs::write(projekt.join("tab.oida"), "BRAUCH \"tabelle\" OIS t OIDA\nSCHREIB(t.wia()) OIDA\n").unwrap();
    let exe = projekt.join("tab.exe");
    uebersetze(&projekt.join("tab.oida"), &exe, &[]);
    assert_eq!(text(&starte(&exe).stdout), "1.4.0\n");
    // Zwischendateien bleiben keine liegen.
    let rest: Vec<_> = fs::read_dir(zwischen.join("oida")).map(|d| d.flatten().map(|e| e.file_name()).collect()).unwrap_or_default();
    assert!(rest.is_empty(), "{rest:?}");
}

#[test]
fn pakete_holen_und_brauchen() {
    let arbeit = arbeitsordner("pakete");
    let (basis, projekt) = (arbeit.join("netz"), arbeit.join("projekt"));
    fs::create_dir_all(&projekt).unwrap();
    // "Das Netz": zwei Pakete. wuerfel braucht selbst kortn (seine eigene pakete.txt).
    paket_ablegen(&basis, "franz", "kortn", "HEAD", &[("paket.oida", "FUNKTIAUN ziag() GIBT ZRUCK KETTN\n    GIB ZRUCK \"Herz Ass\" OIDA\nPASST SCHO\n")]);
    // Erst einmal ohne die Liste holen, um die Prüfsumme von kortn zu erfahren.
    // Zwischendateien kommen in einen eigenen Ordner: Am Ende darf dort nichts mehr liegen.
    let zwischen = arbeit.join("zwischen");
    fs::create_dir_all(&zwischen).unwrap();
    let hol = |argumente: &[&str]| {
        let quelle = format!("file:///{}", basis.display().to_string().replace('\\', "/").trim_start_matches('/'));
        oida()
            .arg("hol")
            .args(argumente)
            .current_dir(&projekt)
            .env("OIDA_PAKET_QUELLE", quelle)
            .env("OIDA_PAKET_VERZEICHNIS", arbeit.join("verzeichnis.txt"))
            .envs([("TMP", &zwischen), ("TEMP", &zwischen), ("TMPDIR", &zwischen)])
            .output()
            .unwrap()
    };
    let lauf = hol(&["franz/kortn"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    let liste = lies(&projekt.join("pakete.txt"));
    let zeile_kortn = liste.lines().find(|z| z.starts_with("kortn = ")).expect("kortn steht in der Liste").to_string();
    assert!(zeile_kortn.starts_with("kortn = franz/kortn sha256:") && zeile_kortn.len() == "kortn = franz/kortn sha256:".len() + 64, "{liste}");
    fs::remove_dir_all(projekt.join("pakete")).unwrap();
    fs::remove_file(projekt.join("pakete.txt")).unwrap();

    paket_ablegen(
        &basis,
        "franz",
        "wuerfel",
        "HEAD",
        &[
            ("wuerfel.oida", "BRAUCH \"teile/hüfe.oida\" OIDA\nBRAUCH \"kortn\" OIS k OIDA\nFUNKTIAUN wuaf() GIBT ZRUCK KETTN\n    GIB ZRUCK rahmen(\"6\") + \" \" + k.ziag() OIDA\nPASST SCHO\n"),
            ("teile/hüfe.oida", "FUNKTIAUN rahmen(t KETTN) GIBT ZRUCK KETTN\n    GIB ZRUCK \"[\" + t + \"]\" OIDA\nPASST SCHO\n"),
            ("pakete.txt", &format!("# was dieses Paket braucht\n{zeile_kortn}\n")),
        ],
    );

    // Holen: das Paket und was es selbst braucht.
    let lauf = hol(&["franz/wuerfel"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(text(&lauf.stdout).contains("Passt! 'wuerfel' liegt in pakete/wuerfel. Im Programm: BRAUCH \"wuerfel\" OIS wuerfel OIDA"), "{}", text(&lauf.stdout));
    // (Eine Datei mit Umlaut im Namen: Die muss auch unter Windows richtig ankommen.)
    for datei in ["pakete/wuerfel/wuerfel.oida", "pakete/wuerfel/teile/hüfe.oida", "pakete/kortn/paket.oida"] {
        assert!(projekt.join(datei).is_file(), "{datei} fehlt");
    }
    let liste = lies(&projekt.join("pakete.txt"));
    assert!(liste.contains(&zeile_kortn) && liste.contains("wuerfel = franz/wuerfel sha256:"), "{liste}");

    // Brauchen: nur der Name, mit OIS. Das Paket holt seine eigenen Dateien und sein eigenes Paket.
    fs::write(projekt.join("spui.oida"), "BRAUCH \"wuerfel\" OIS w OIDA\nBRAUCH \"kortn\" OIS kortn OIDA\nSCHREIB(w.wuaf(), kortn.ziag()) OIDA\n").unwrap();
    let exe = projekt.join("spui.exe");
    uebersetze(&projekt.join("spui.oida"), &exe, &[]);
    assert_eq!(text(&starte(&exe).stdout), "[6] Herz Ass Herz Ass\n");

    // Ein Paket, das es (noch) nicht gibt: Die Meldung sagt, wie man es holt.
    fs::write(projekt.join("fehlt.oida"), "BRAUCH \"gibtsned\" OIS g OIDA\n").unwrap();
    let ergebnis = oida().arg(projekt.join("fehlt.oida")).output().unwrap();
    assert!(
        text(&ergebnis.stderr).contains("und a ka Paket 'gibtsned' (in pakete/gibtsned). A Paket hoit ma mit: oida hol gibtsned (aus'm Verzeichnis) oda oida hol wer/gibtsned"),
        "{}",
        text(&ergebnis.stderr)
    );

    // Alles wieder holen (wie auf einem anderen Rechner): Es kommt dasselbe.
    fs::remove_dir_all(projekt.join("pakete")).unwrap();
    let lauf = hol(&[]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(projekt.join("pakete/wuerfel/wuerfel.oida").is_file() && projekt.join("pakete/kortn/paket.oida").is_file());
    assert_eq!(lies(&projekt.join("pakete.txt")), liste);

    // Jemand hat das Paket geändert: Ohne --neich wird es nicht genommen, und das alte bleibt liegen.
    paket_ablegen(&basis, "franz", "kortn", "HEAD", &[("paket.oida", "FUNKTIAUN ziag() GIBT ZRUCK KETTN\n    GIB ZRUCK \"Pik Bua\" OIDA\nPASST SCHO\n")]);
    let lauf = hol(&[]);
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).contains("Des Paket 'kortn' is nimma desöwe wia beim letztn Moi"), "{}", text(&lauf.stderr));
    assert!(lies(&projekt.join("pakete/kortn/paket.oida")).contains("Herz Ass"));
    assert_eq!(lies(&projekt.join("pakete.txt")), liste);
    let lauf = hol(&["--neich"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(lies(&projekt.join("pakete/kortn/paket.oida")).contains("Pik Bua"));
    assert_ne!(lies(&projekt.join("pakete.txt")), liste);

    // Ein bestimmter Stand, unter einem anderen Namen.
    paket_ablegen(&basis, "franz", "kortn", "v1", &[("kortn.oida", "FUNKTIAUN ziag() GIBT ZRUCK KETTN\n    GIB ZRUCK \"oide Kortn\" OIDA\nPASST SCHO\n")]);
    let lauf = hol(&["franz/kortn@v1", "--ois", "oide"]);
    assert_eq!(lauf.status.code(), Some(2), "kortn.oida passt nicht zum Namen 'oide'");
    assert!(text(&lauf.stderr).contains("Do drin gibt's ka 'oide.oida' und ka 'paket.oida'"), "{}", text(&lauf.stderr));
    paket_ablegen(&basis, "franz", "kortn", "v1", &[("paket.oida", "FUNKTIAUN ziag() GIBT ZRUCK KETTN\n    GIB ZRUCK \"oide Kortn\" OIDA\nPASST SCHO\n")]);
    let lauf = hol(&["franz/kortn@v1", "--ois", "oide"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(lies(&projekt.join("pakete.txt")).contains("oide = franz/kortn@v1 sha256:"));

    // Ein Ordner am eigenen Rechner als Paket.
    let lokal = arbeit.join("mei-paket");
    fs::create_dir_all(lokal.join(".git")).unwrap();
    fs::write(lokal.join("paket.oida"), "FUNKTIAUN servas() GIBT ZRUCK KETTN\n    GIB ZRUCK \"vo daham\" OIDA\nPASST SCHO\n").unwrap();
    fs::write(lokal.join(".git").join("HEAD"), "gehört nicht zum Paket").unwrap();
    let lauf = hol(&["../mei-paket"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(text(&lauf.stdout).contains("Im Programm: BRAUCH \"mei-paket\" OIS mei_paket OIDA"), "{}", text(&lauf.stdout));
    let lauf = hol(&["../mei-paket", "--ois", "daham"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(projekt.join("pakete/daham/paket.oida").is_file() && !projekt.join("pakete/daham/.git").exists());
    fs::write(projekt.join("zwa.oida"), "BRAUCH \"daham\" OIS d OIDA\nBRAUCH \"oide\" OIS o OIDA\nSCHREIB(d.servas(), o.ziag()) OIDA\n").unwrap();
    let exe = projekt.join("zwa.exe");
    uebersetze(&projekt.join("zwa.oida"), &exe, &[]);
    assert_eq!(text(&starte(&exe).stdout), "vo daham oide Kortn\n");

    // Was es nicht gibt, und was keine Adresse ist.
    let lauf = hol(&["franz/gibtsned"]);
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).contains("franz/gibtsned/archive/HEAD.tar.gz"), "{}", text(&lauf.stderr));
    let lauf = hol(&["franz/x@^kaputt"]);
    assert!(text(&lauf.stderr).contains("'franz/x@^kaputt' vasteh i ned. So geht's: oida hol wer/paket"), "{}", text(&lauf.stderr));

    // Zwei Pakete auf einmal und eine Option, die es nicht gibt.
    let lauf = hol(&["franz/kortn", "franz/wuerfel"]);
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).contains("I hoi nur a Paket auf amoi ('franz/wuerfel' is z'vü)."), "{}", text(&lauf.stderr));
    let lauf = hol(&["franz/kortn", "--schnö"]);
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).contains("De Option --schnö kenn i bei 'hol' ned."), "{}", text(&lauf.stderr));

    // Ein neuer Stand ersetzt den alten ganz: Was es im neuen nicht mehr gibt, bleibt nicht liegen.
    paket_ablegen(&basis, "franz", "kortn", "v2", &[("oide.oida", "FUNKTIAUN ziag() GIBT ZRUCK KETTN\n    GIB ZRUCK \"neiche Kortn\" OIDA\nPASST SCHO\n")]);
    assert!(projekt.join("pakete/oide/paket.oida").is_file());
    let lauf = hol(&["franz/kortn@v2", "--ois", "oide"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(projekt.join("pakete/oide/oide.oida").is_file());
    assert!(!projekt.join("pakete/oide/paket.oida").exists(), "die Datei aus dem alten Stand liegt noch da");
    assert!(lies(&projekt.join("pakete.txt")).contains("oide = franz/kortn@v2 sha256:"));

    // Ein Paket, das selbst etwas aus einem Ordner braucht: Den gibt es nur bei dem, der es geschrieben hat.
    // (Hier gibt es den Ordner zufällig; geholt wird er trotzdem nicht.)
    paket_ablegen(
        &basis,
        "franz",
        "schlecht",
        "HEAD",
        &[("paket.oida", "FUNKTIAUN nix_do()\nPASST SCHO\n"), ("pakete.txt", "fremd = ../mei-paket sha256:00\n")],
    );
    let lauf = hol(&["franz/schlecht"]);
    assert_eq!(lauf.status.code(), Some(2));
    assert!(
        text(&lauf.stderr).contains("Des Paket 'schlecht' braucht 'fremd' aus an Ordner (../mei-paket), den's nur beim Schreiba gibt."),
        "{}",
        text(&lauf.stderr)
    );
    assert!(!projekt.join("pakete/fremd").exists());
    // Geht etwas schief, bleibt alles, wie es war: Auch das Paket selbst liegt dann nicht halb da.
    assert!(!projekt.join("pakete/schlecht").exists(), "das Paket liegt da, obwohl das Holen gescheitert ist");

    // Dasselbe, wenn erst das zweite von zwei Paketen scheitert, die ein Paket braucht: Auch das
    // erste, das schon geholt und geprüft war, kommt dann nicht an seinen Platz. (Geholt wird
    // nach dem Alphabet: Darum heißt das gute "ans" und das, das es nicht gibt, "zwa".)
    let liste = lies(&projekt.join("pakete.txt"));
    let summe_kortn = liste.lines().find_map(|z| z.strip_prefix("kortn = franz/kortn ")).expect("kortn steht in der Liste").to_string();
    paket_ablegen(
        &basis,
        "franz",
        "hoib",
        "HEAD",
        &[
            ("paket.oida", "FUNKTIAUN nix_do()\nPASST SCHO\n"),
            ("pakete.txt", &format!("zwa = franz/gibtsned sha256:00\nans = franz/kortn {summe_kortn}\n")),
        ],
    );
    let lauf = hol(&["franz/hoib"]);
    assert_eq!(lauf.status.code(), Some(2));
    let ausgabe = text(&lauf.stdout);
    let (kortn, gibtsned) = (ausgabe.find("franz/kortn/archive/HEAD.tar.gz"), ausgabe.find("franz/gibtsned/archive/HEAD.tar.gz"));
    assert!(matches!((kortn, gibtsned), (Some(a), Some(b)) if a < b), "erst das gute, dann das, das es nicht gibt:\n{ausgabe}");
    assert!(text(&lauf.stderr).contains("franz/gibtsned/archive/HEAD.tar.gz"), "{}", text(&lauf.stderr));
    for ordner in ["pakete/hoib", "pakete/ans", "pakete/zwa"] {
        assert!(!projekt.join(ordner).exists(), "{ordner} liegt da, obwohl das Holen gescheitert ist");
    }
    assert_eq!(lies(&projekt.join("pakete.txt")), liste);
    // Ohne das, das es nicht gibt, geht es, und dann ist alles da und in der Liste.
    paket_ablegen(
        &basis,
        "franz",
        "hoib",
        "HEAD",
        &[("paket.oida", "FUNKTIAUN nix_do()\nPASST SCHO\n"), ("pakete.txt", &format!("ans = franz/kortn {summe_kortn}\n"))],
    );
    let lauf = hol(&["franz/hoib"]);
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(projekt.join("pakete/hoib/paket.oida").is_file() && projekt.join("pakete/ans/paket.oida").is_file());
    let liste = lies(&projekt.join("pakete.txt"));
    assert!(liste.contains("hoib = franz/hoib sha256:") && liste.contains(&format!("ans = franz/kortn {summe_kortn}")), "{liste}");
    // Von alldem bleibt nichts im Ordner für Zwischendateien liegen, auch nicht nach den Fehlern.
    let reste: Vec<String> = fs::read_dir(zwischen.join("oida"))
        .map(|ordner| ordner.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    assert!(reste.is_empty(), "liegen geblieben: {reste:?}");
}

#[test]
fn fehler_beim_laufen_werden_gemeldet() {
    let arbeit = arbeitsordner("laufzeitfehler");
    for quelle in oida_dateien(&tests().join("laufzeitfehler")) {
        for (art, optionen) in [("optimiert", &[][..]), ("ohne-optimierung", &["--ohne-optimierung"][..])] {
            let exe = arbeit.join(format!("{}-{art}.exe", name(&quelle)));
            uebersetze(&quelle, &exe, optionen);
            let lauf = befehl(&exe, Some(&quelle)).output().unwrap();
            assert_eq!(lauf.status.code(), Some(1), "{} ({art})", quelle.display());
            // Was vor dem Fehler geschrieben wurde, darf nicht verloren gehen.
            assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")), "{} ({art})", quelle.display());
            assert_eq!(text(&lauf.stderr), lies(&quelle.with_extension("fehler")), "{} ({art})", quelle.display());
        }
    }
}

#[test]
fn programm_kennt_seine_argumente_und_hoert_mit_code_auf() {
    // Ein Werkzeug für die Kommandozeile: Argumente (auch mit Leerzeichen und
    // Umlauten), eine Meldung auf der Fehlerausgabe, ein eigener Code am Ende.
    let arbeit = arbeitsordner("werkzeug");
    let exe = arbeit.join("aufhean.exe");
    uebersetze(&tests().join("werkzeug").join("aufhean.oida"), &exe, &[]);
    let datei = arbeit.join("aufhean.txt");

    let lauf = befehl(&exe, None).args(["--aus", "zwa Wörter", "", "a\"b"]).output().unwrap();
    assert_eq!(lauf.status.code(), Some(3));
    assert_eq!(text(&lauf.stdout), "4 [\"--aus\", \"zwa Wörter\", \"\", \"a\"b\"]\n[--aus]\n[zwa Wörter]\n[]\n[a\"b]\nglei is aus\n");
    assert_eq!(text(&lauf.stderr), "I hea auf, wäu du des so wüst.\n");
    // Was vor dem Aufhören in die offene Datei ging, steht drin.
    assert_eq!(lies(&datei), "no gschwind gschriebn\n");

    // Ohne Argumente läuft es bis zum Ende und endet mit 0; auch dann wird die Datei fertig.
    fs::remove_file(&datei).unwrap();
    let lauf = befehl(&exe, None).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
    assert_eq!(lauf.status.code(), Some(0));
    assert_eq!(text(&lauf.stdout), "0 []\nbis zum End\n");
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
    assert_eq!(lies(&datei), "no gschwind gschriebn\n");
}

/// Ein kleiner HTTP-Server für den Test darunter. Gibt den Port zurück, auf dem er horcht.
fn probe_server() -> u16 {
    use std::io::{BufRead, BufReader, Read, Write};
    let horcher = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = horcher.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut strom in horcher.incoming().flatten() {
            let mut leser = BufReader::new(strom.try_clone().unwrap());
            let mut kopf = Vec::new();
            loop {
                let mut zeile = String::new();
                if leser.read_line(&mut zeile).unwrap_or(0) == 0 || zeile == "\r\n" {
                    break;
                }
                kopf.push(zeile.trim_end().to_string());
            }
            let wert = |name: &str| {
                kopf.iter().find_map(|z| z.to_ascii_lowercase().strip_prefix(&format!("{name}:")).map(|w| w.trim().to_string())).unwrap_or_default()
            };
            let mut inhalt = vec![0; wert("content-length").parse().unwrap_or(0)];
            let _ = leser.read_exact(&mut inhalt);
            let inhalt = String::from_utf8_lossy(&inhalt).into_owned();
            let erste: Vec<&str> = kopf.first().map(|z| z.split_whitespace().collect()).unwrap_or_default();
            let (methode, pfad) = (erste.first().copied().unwrap_or(""), erste.get(1).copied().unwrap_or(""));
            let fertig = |code: &str, koepfe: &str, inhalt: &[u8]| {
                let mut antwort = format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\n{koepfe}\r\n", inhalt.len()).into_bytes();
                antwort.extend_from_slice(inhalt);
                antwort
            };
            let antwort = match pfad.split('?').next().unwrap_or("") {
                "/servas" => fertig(
                    "200 OK",
                    "Content-Type: text/plain; charset=utf-8\r\nSet-Cookie: a=1\r\nSet-Cookie: b=2\r\n",
                    format!("Servas vom Server! ({pfad})").as_bytes(),
                ),
                "/echo" => fertig("200 OK", "", format!("{methode} {pfad}|{}|{}|{inhalt}", wert("x-probe"), wert("content-type")).as_bytes()),
                // {"nam":"Susi","punkte":70} -> 50 Punkte mehr, und ein Eintrag, den das Programm nicht kennt.
                "/punkte" => {
                    let punkte: i64 = inhalt.rsplit(':').next().unwrap_or("").trim_end_matches('}').trim().parse().unwrap_or(-1);
                    let name = inhalt.split('"').nth(3).unwrap_or("?");
                    fertig("200 OK", "Content-Type: application/json\r\n", format!("{{\"dazua\": 50, \"nam\": \"{name}\", \"punkte\": {}}}", punkte + 50).as_bytes())
                }
                "/oid" => fertig("301 Moved Permanently", "Location: /servas\r\n", b""),
                "/stickln" => b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nServa\r\n3\r\ns, \r\n4\r\nOIDA\r\n0\r\n\r\n".to_vec(),
                "/bytes" => fertig("200 OK", "Content-Type: application/octet-stream\r\n", &[0, 255, 79, 73, 68, 65, 10]),
                _ => fertig("404 Not Found", "", b"nix do"),
            };
            let _ = strom.write_all(&antwort);
            let _ = strom.shutdown(std::net::Shutdown::Both);
        }
    });
    port
}

#[test]
fn netz_holt_und_schickt() {
    // HTTP von Anfang bis Ende: Das OIDA-Programm redet mit einem Server in diesem Test.
    let arbeit = arbeitsordner("netz");
    let quelle = tests().join("werkzeug").join("netz_http.oida");
    let exe = arbeit.join("netz_http.exe");
    uebersetze(&quelle, &exe, &[]);
    let port = probe_server();
    let lauf = befehl(&exe, None).env("OIDA_TEST_PORT", port.to_string()).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
    assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")));
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
    assert_eq!(lauf.status.code(), Some(0));
}

/// Ein Gast an einem Sockn (WebSocket), für den Test von Hand gebaut: Handschlag und Rahmen.
struct SocknGast {
    strom: std::net::TcpStream,
}

impl SocknGast {
    fn neu(port: u16, weg: &str) -> SocknGast {
        use std::io::{Read, Write};
        let mut strom = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        strom.set_read_timeout(Some(std::time::Duration::from_secs(20))).unwrap();
        write!(
            strom,
            "GET {weg} HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )
        .unwrap();
        // Die Zusage, Byte für Byte bis zur leeren Zeile (dahinter kommen schon Rahmen).
        let mut kopf = Vec::new();
        let mut byte = [0u8; 1];
        while !kopf.ends_with(b"\r\n\r\n") {
            strom.read_exact(&mut byte).unwrap();
            kopf.push(byte[0]);
        }
        let kopf = String::from_utf8(kopf).unwrap();
        assert!(kopf.starts_with("HTTP/1.1 101 Switching Protocols\r\n"), "{kopf}");
        // Der Schlüssel und die Antwort darauf sind das Beispiel aus RFC 6455.
        assert!(kopf.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"), "{kopf}");
        SocknGast { strom }
    }

    /// Schickt einen Rahmen. Mit Maske, wie es sich für einen Gast gehört; `ohne_maske` ist ein Verstoß.
    fn rahmen(&mut self, letzter: bool, art: u8, inhalt: &[u8], ohne_maske: bool) {
        use std::io::Write;
        let maske = if ohne_maske { [0u8; 4] } else { [7u8, 99, 250, 31] };
        let bit = if ohne_maske { 0 } else { 0x80 };
        let mut rahmen = vec![if letzter { 0x80 } else { 0 } | art];
        if inhalt.len() < 126 {
            rahmen.push(bit | inhalt.len() as u8);
        } else {
            rahmen.push(bit | 126);
            rahmen.extend_from_slice(&(inhalt.len() as u16).to_be_bytes());
        }
        if !ohne_maske {
            rahmen.extend_from_slice(&maske);
        }
        rahmen.extend(inhalt.iter().enumerate().map(|(i, b)| b ^ maske[i % 4]));
        self.strom.write_all(&rahmen).unwrap();
    }

    fn schick(&mut self, inhalt: &str) {
        self.rahmen(true, 1, inhalt.as_bytes(), false);
    }

    /// Der nächste Rahmen vom Wirt: seine Art und sein Inhalt. `None`: Die Verbindung ist zu.
    fn lies(&mut self) -> Option<(u8, Vec<u8>)> {
        use std::io::Read;
        let mut kopf = [0u8; 2];
        self.strom.read_exact(&mut kopf).ok()?;
        assert_eq!(kopf[0] & 0xF0, 0x80, "ein Rahmen in einem Stück");
        assert_eq!(kopf[1] & 0x80, 0, "vom Wirt ohne Maske");
        let laenge = match kopf[1] {
            126 => {
                let mut zwei = [0u8; 2];
                self.strom.read_exact(&mut zwei).ok()?;
                u16::from_be_bytes(zwei) as usize
            }
            127 => panic!("so lang ist hier nichts"),
            kurz => kurz as usize,
        };
        let mut inhalt = vec![0u8; laenge];
        self.strom.read_exact(&mut inhalt).ok()?;
        Some((kopf[0] & 0x0F, inhalt))
    }

    fn text(&mut self) -> String {
        match self.lies() {
            Some((1, inhalt)) => String::from_utf8(inhalt).unwrap(),
            anderes => panic!("kein Text: {anderes:?}"),
        }
    }

    /// Der Abschied vom Wirt: sein Code. Danach ist die Verbindung zu.
    fn abschied(&mut self) -> u16 {
        let code = match self.lies() {
            Some((8, inhalt)) => u16::from_be_bytes([inhalt[0], inhalt[1]]),
            anderes => panic!("kein Abschied: {anderes:?}"),
        };
        assert_eq!(self.lies(), None, "nach dem Abschied ist zu");
        code
    }
}

/// Schickt genau diesen Text an den Port und gibt zurück, was kommt, bis die andere Seite zumacht.
fn http_roh(port: u16, anfrage: &str) -> String {
    use std::io::{Read, Write};
    let mut strom = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    strom.set_read_timeout(Some(std::time::Duration::from_secs(20))).unwrap();
    strom.write_all(anfrage.as_bytes()).unwrap();
    let mut antwort = Vec::new();
    let _ = strom.read_to_end(&mut antwort);
    String::from_utf8_lossy(&antwort).into_owned()
}

#[test]
fn wirt_redet_sicher() {
    // HTTPS: Der Wirt zeigt ein Zertifikat (selbst unterschrieben, nur für diesen Test), der Kunde
    // im selben Programm traut ihm erst, wenn man es ihm sagt. Unter Windows verschlüsselt
    // SChannel, sonst OpenSSL.
    let arbeit = arbeitsordner("sicha");
    let werkzeug = tests().join("werkzeug");
    for datei in ["probe.pfx", "probe.crt", "aundas.crt"] {
        fs::copy(werkzeug.join(datei), arbeit.join(datei)).unwrap();
    }
    let quelle = werkzeug.join("sicha.oida");
    let exe = arbeit.join("sicha.exe");
    uebersetze(&quelle, &exe, &[]);
    let mut lauf =
        befehl(&exe, None).env("OIDA_TEXTE_PRUEFEN", "1").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // Redet der Wirt nicht verschlüsselt, kann ihn sein Kunde nicht beenden: Dann soll der Test
    // scheitern und nicht ewig warten.
    let bis = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while lauf.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > bis {
            let _ = lauf.kill();
            let _ = lauf.wait();
            panic!("der sichere Wirt hört nicht auf");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let lauf = lauf.wait_with_output().unwrap();
    assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")));
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig
");
    assert_eq!(lauf.status.code(), Some(0));
}

#[test]
fn wirt_hat_sockn() {
    // WebSockets: Der Wirt (ein OIDA-Programm) führt eine Plauderstube, die Gäste sind hier von
    // Hand gebaut. Geprüft wird, was bei den Gästen ankommt und was der Wirt dabei ausgibt.
    use std::io::{BufRead, BufReader, Read};
    let arbeit = arbeitsordner("sockn");
    let quelle = tests().join("werkzeug").join("sockn.oida");
    let exe = arbeit.join("sockn.exe");
    uebersetze(&quelle, &exe, &[]);
    // Scheitert der Test mittendrin, darf der Wirt nicht übrig bleiben.
    struct Wirt(std::process::Child);
    impl Drop for Wirt {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut lauf = Wirt(
        befehl(&exe, None).env("OIDA_TEXTE_PRUEFEN", "1").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap(),
    );
    let mut ausgabe = BufReader::new(lauf.0.stdout.take().unwrap());
    let mut erste = String::new();
    ausgabe.read_line(&mut erste).unwrap();
    let port: u16 = erste.trim().strip_prefix("Port: ").unwrap_or_else(|| panic!("{erste}")).parse().unwrap();
    // Wartet, bis der Wirt so viele Gäste zählt: Dann hat er alles davor fertig bearbeitet.
    let warte_auf = |gaeste: usize| {
        for _ in 0..200 {
            if http_roh(port, "GET /g%C3%A4st HTTP/1.1\r\nHost: x\r\n\r\n").ends_with(&format!("\r\n\r\n{gaeste}")) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("der Wirt zählt nicht {gaeste} Gäste");
    };

    let mut mitzi = SocknGast::neu(port, "/plaudan?nam=Mitzi");
    assert_eq!(mitzi.text(), "Servas Mitzi!");
    let mut sepp = SocknGast::neu(port, "/plaudan?nam=Sepp");
    assert_eq!(sepp.text(), "Servas Sepp!");
    // Was eine sagt, hören beide.
    mitzi.schick("Grüß eich");
    assert_eq!(mitzi.text(), "Mitzi: Grüß eich");
    assert_eq!(sepp.text(), "Mitzi: Grüß eich");
    // Eine Nachricht in zwei Stücken, dazwischen ein Ping: Der wird sofort beantwortet.
    sepp.rahmen(false, 1, "Ser".as_bytes(), false);
    sepp.rahmen(true, 9, b"do?", false);
    assert_eq!(sepp.lies(), Some((10, b"do?".to_vec())));
    sepp.rahmen(true, 0, "vas".as_bytes(), false);
    assert_eq!(sepp.text(), "Sepp: Servas");
    assert_eq!(mitzi.text(), "Sepp: Servas");
    // Eine längere Nachricht (ihre Länge steht in zwei Bytes).
    let lang = "o".repeat(300);
    mitzi.schick(&lang);
    assert_eq!(mitzi.text(), format!("Mitzi: {lang}"));
    assert_eq!(sepp.text(), format!("Mitzi: {lang}"));

    // Wer zu viel schickt (der Wirt nimmt hier 500 Bytes) oder sich nicht an die Regeln hält, fliegt.
    let mut resi = SocknGast::neu(port, "/plaudan?nam=Resi");
    assert_eq!(resi.text(), "Servas Resi!");
    resi.schick(&"x".repeat(600));
    assert_eq!(resi.abschied(), 1009);
    warte_auf(2);
    let mut hansi = SocknGast::neu(port, "/plaudan?nam=Hansi");
    assert_eq!(hansi.text(), "Servas Hansi!");
    hansi.rahmen(true, 1, b"ohne Maske", true);
    assert_eq!(hansi.abschied(), 1002);
    warte_auf(2);

    // Der Wirt verabschiedet einen Gast von sich aus; der andere reißt einfach ab.
    sepp.schick("pfiat eich");
    assert_eq!(sepp.abschied(), 1000);
    warte_auf(1);
    drop(mitzi);
    warte_auf(0);

    // Ohne die Bitte um einen Sockn gibt es dort nichts; gewöhnliche Wege gehen daneben weiter.
    let ohne = http_roh(port, "GET /plaudan HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(ohne.starts_with("HTTP/1.1 426 OIDA\r\n") || ohne.starts_with("HTTP/1.1 426 "), "{ohne}");
    assert!(ohne.contains("upgrade: websocket\r\n"), "{ohne}");

    // Wer beim Schluss noch da ist, wird verabschiedet.
    let mut letzte = SocknGast::neu(port, "/plaudan?nam=Poldi");
    assert_eq!(letzte.text(), "Servas Poldi!");
    assert!(http_roh(port, "POST /schluss HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n").ends_with("Pfiat eich!"));
    assert_eq!(letzte.abschied(), 1000);

    let mut rest = String::new();
    ausgabe.read_to_string(&mut rest).unwrap();
    let mut fehler = String::new();
    lauf.0.stderr.take().unwrap().read_to_string(&mut fehler).unwrap();
    assert!(lauf.0.wait().unwrap().success(), "{fehler}");
    assert_eq!(rest.replace("\r\n", "\n"), lies(&quelle.with_extension("erwartet")));
    assert_eq!(fehler.replace("\r\n", "\n"), "OIDA: 0 Texte, Listen und Objekte übrig\n");
}

/// Eine Anfrage an den Wirt: Art, Weg, Inhalt. Zurück kommen Code, Köpfe und Inhalt.
fn http(port: u16, oat: &str, weg: &str, inhalt: &str) -> (u16, String, String) {
    let antwort = http_roh(
        port,
        &format!("{oat} {weg} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{inhalt}", inhalt.len()),
    );
    let (kopf, rest) = antwort.split_once("\r\n\r\n").unwrap_or_else(|| panic!("keine Antwort: {antwort}"));
    let code = kopf.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or_else(|| panic!("{kopf}"));
    (code, kopf.to_lowercase(), rest.to_string())
}

/// Die Tafel (beispiele/tafel) als Programm, das läuft: Port aus der ersten Zeile.
struct Tafel {
    lauf: std::process::Child,
    ausgabe: std::io::BufReader<std::process::ChildStdout>,
    port: u16,
}

impl Tafel {
    fn start(exe: &Path, datnbank: &str) -> Tafel {
        use std::io::BufRead;
        let seitn = wurzel().join("beispiele").join("tafel").join("seitn");
        let mut lauf = befehl(exe, None)
            .args(["--port", "0", "--datnbank", datnbank, "--zum-testen", "--seitn"])
            .arg(&seitn)
            .env("OIDA_TEXTE_PRUEFEN", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut ausgabe = std::io::BufReader::new(lauf.stdout.take().unwrap());
        let mut erste = String::new();
        ausgabe.read_line(&mut erste).unwrap();
        let port = erste
            .strip_prefix("De Tafel steht auf http://localhost:")
            .and_then(|r| r.split(' ').next())
            .and_then(|p| p.parse().ok())
            .unwrap_or_else(|| panic!("{erste}"));
        Tafel { lauf, ausgabe, port }
    }

    /// Beendet die Tafel über /api/schluss und prüft, dass sie sauber aufhört.
    fn schluss(mut self) {
        use std::io::Read;
        let (code, _, inhalt) = http(self.port, "POST", "/api/schluss", "");
        assert_eq!((code, inhalt.as_str()), (200, "Pfiat di!"));
        let mut rest = String::new();
        self.ausgabe.read_to_string(&mut rest).unwrap();
        let mut fehler = String::new();
        self.lauf.stderr.take().unwrap().read_to_string(&mut fehler).unwrap();
        assert!(self.lauf.wait().unwrap().success(), "{fehler}");
        assert_eq!(rest, "");
        assert_eq!(fehler.replace("\r\n", "\n"), "OIDA: 0 Texte, Listen und Objekte übrig\n");
    }
}

impl Drop for Tafel {
    fn drop(&mut self) {
        // Scheitert der Test mittendrin, darf die Tafel nicht übrig bleiben.
        let _ = self.lauf.kill();
        let _ = self.lauf.wait();
    }
}

#[test]
fn tafel_im_browser_merkt_sich_alles() {
    // Das zweite größere Programm in OIDA (neben RogueWave): eine Aufgabentafel mit HTTP-Server,
    // Sockn und SQLite. Geprüft wird von außen, so wie der Browser mit ihr redet.
    let arbeit = arbeitsordner("tafel");
    let exe = arbeit.join("tafel.exe");
    uebersetze(&wurzel().join("beispiele").join("tafel").join("tafel.oida"), &exe, &[]);
    let tafel = Tafel::start(&exe, "tafel.db");
    let port = tafel.port;
    let olle = || {
        let (code, kopf, inhalt) = http(port, "GET", "/api/kortn", "");
        assert_eq!(code, 200);
        assert!(kopf.contains("content-type: application/json"), "{kopf}");
        inhalt
    };

    // Die Seite und was dazugehört.
    let (code, kopf, seite) = http(port, "GET", "/", "");
    assert_eq!(code, 200);
    assert!(kopf.contains("content-type: text/html"), "{kopf}");
    assert!(seite.contains("<title>Tafel</title>"), "{seite}");
    for (datei, oat) in [("/tafel.js", "text/javascript"), ("/tafel.css", "text/css")] {
        let (code, kopf, _) = http(port, "GET", datei, "");
        assert_eq!(code, 200, "{datei}");
        assert!(kopf.contains(oat), "{datei}: {kopf}");
    }
    assert_eq!(http(port, "GET", "/../tafel.oida", "").0, 404);

    // Wer zuschaut, bekommt sofort die ganze Tafel, und nach jeder Änderung wieder.
    let mut mitzi = SocknGast::neu(port, "/live");
    assert_eq!(mitzi.text(), "[]");

    let neich = |titel: &str, spoitn: &str, farb: &str| {
        http(port, "POST", "/api/kortn", &format!(r#"{{"titel":"{titel}","text":"","spoitn":"{spoitn}","farb":"{farb}"}}"#))
    };
    let (code, _, k) = neich("  Einkaufn ", "zum_tuan", "#ffd166");
    assert_eq!((code, k.as_str()), (201, r##"{"nr":1,"titel":"Einkaufn","text":"","spoitn":"zum_tuan","stelle":0,"farb":"#ffd166"}"##));
    assert_eq!(mitzi.text(), olle());
    let (code, _, k) = neich("Ölwechsl fürs Radl", "zum_tuan", "#7FB2E5");
    assert_eq!((code, k.as_str()), (201, r##"{"nr":2,"titel":"Ölwechsl fürs Radl","text":"","spoitn":"zum_tuan","stelle":1,"farb":"#7FB2E5"}"##));
    assert_eq!(mitzi.text(), olle());
    assert_eq!(neich("OIDA", "in_arbeit", "#9ad0a0").0, 201);
    assert_eq!(mitzi.text(), olle());

    // Wer später kommt, sieht auch gleich alles.
    let mut sepp = SocknGast::neu(port, "/live");
    assert_eq!(sepp.text(), olle());

    // Was nicht passt, wird mit einer Meldung abgelehnt, und an der Tafel ändert sich nichts.
    let vorher = olle();
    for (inhalt, meldung) in [
        (r##"{"titel":"   ","text":"","spoitn":"zum_tuan","farb":"#ffd166"}"##, "A Kortn braucht an Titl."),
        (r##"{"titel":"x","text":"","spoitn":"irgendwo","farb":"#ffd166"}"##, "De Spoitn 'irgendwo' gibt's ned."),
        (r#"{"titel":"x","text":"","spoitn":"zum_tuan","farb":"red;}"}"#, "De Foab 'red;}' vasteh i ned (so geht's: #ffd166)."),
        (r##"{"titel":"x","text":"","spoitn":"zum_tuan","farb":"#ffd16g"}"##, "De Foab '#ffd16g' vasteh i ned (so geht's: #ffd166)."),
    ] {
        let (code, _, antwort) = http(port, "POST", "/api/kortn", inhalt);
        assert_eq!((code, antwort), (400, format!(r#"{{"meldung":"{meldung}"}}"#)), "{inhalt}");
    }
    let (code, _, antwort) = http(port, "POST", "/api/kortn", "kaputt");
    assert_eq!(code, 400);
    assert!(antwort.starts_with(r#"{"meldung":"JSON: "#), "{antwort}");
    let (code, _, antwort) = http(port, "POST", "/api/kortn", r#"{"titel":"x"}"#);
    assert_eq!(code, 400, "{antwort}");
    let lang = "x".repeat(121);
    assert_eq!(neich(&lang, "zum_tuan", "#ffd166").0, 400);
    assert_eq!(http(port, "PUT", "/api/kortn/abc", r##"{"titel":"a","text":"","spoitn":"erledigt","stelle":0,"farb":"#ffd166"}"##).0, 404);
    assert_eq!(http(port, "PUT", "/api/kortn/99", r##"{"titel":"a","text":"","spoitn":"erledigt","stelle":0,"farb":"#ffd166"}"##).0, 404);
    assert_eq!(http(port, "DELETE", "/api/kortn/99", "").0, 404);
    assert_eq!(http(port, "PATCH", "/api/kortn/1", "").0, 405);
    assert_eq!(olle(), vorher);

    // Verschieben: in eine andere Spalte, dort nach oben, und innerhalb der Spalte. Die Stellen
    // bleiben in jeder Spalte lückenlos.
    let aendern = |nr: u32, titel: &str, spoitn: &str, stelle: i64, farb: &str| {
        let inhalt = format!(r#"{{"titel":"{titel}","text":"","spoitn":"{spoitn}","stelle":{stelle},"farb":"{farb}"}}"#);
        let (code, _, k) = http(port, "PUT", &format!("/api/kortn/{nr}"), &inhalt);
        assert_eq!(code, 200, "{k}");
        k
    };
    aendern(2, "Ölwechsl fürs Radl", "in_arbeit", 0, "#7FB2E5");
    assert_eq!(mitzi.text(), olle());
    assert_eq!(sepp.text(), olle());
    assert_eq!(
        olle(),
        r##"[{"nr":1,"titel":"Einkaufn","text":"","spoitn":"zum_tuan","stelle":0,"farb":"#ffd166"},{"nr":2,"titel":"Ölwechsl fürs Radl","text":"","spoitn":"in_arbeit","stelle":0,"farb":"#7FB2E5"},{"nr":3,"titel":"OIDA","text":"","spoitn":"in_arbeit","stelle":1,"farb":"#9ad0a0"}]"##
    );
    let k = aendern(3, "OIDA 0.59", "in_arbeit", 0, "#9ad0a0");
    assert_eq!(k, r##"{"nr":3,"titel":"OIDA 0.59","text":"","spoitn":"in_arbeit","stelle":0,"farb":"#9ad0a0"}"##);
    assert_eq!(mitzi.text(), olle());
    // Eine Stelle hinter dem Ende heißt: ganz unten.
    let k = aendern(1, "Einkaufn", "erledigt", 7, "#ffd166");
    assert_eq!(k, r##"{"nr":1,"titel":"Einkaufn","text":"","spoitn":"erledigt","stelle":0,"farb":"#ffd166"}"##);
    assert_eq!(mitzi.text(), olle());

    // Wegwerfen: Die anderen in der Spalte rücken nach.
    let (code, _, inhalt) = http(port, "DELETE", "/api/kortn/3", "");
    assert_eq!((code, inhalt.as_str()), (204, ""));
    assert_eq!(mitzi.text(), olle());
    let zuletzt = olle();
    assert_eq!(
        zuletzt,
        r##"[{"nr":2,"titel":"Ölwechsl fürs Radl","text":"","spoitn":"in_arbeit","stelle":0,"farb":"#7FB2E5"},{"nr":1,"titel":"Einkaufn","text":"","spoitn":"erledigt","stelle":0,"farb":"#ffd166"}]"##
    );

    // Wer zuschaut, wird beim Schluss verabschiedet.
    drop(sepp);
    tafel.schluss();
    assert_eq!(mitzi.abschied(), 1000);

    // Nach dem Neustart ist alles noch da, und neue Karten bekommen neue Nummern.
    let tafel = Tafel::start(&exe, "tafel.db");
    let port = tafel.port;
    assert_eq!(http(port, "GET", "/api/kortn", "").2, zuletzt);
    let (code, _, k) = http(port, "POST", "/api/kortn", r##"{"titel":"Nochamoi","text":"mit\nZeilen","spoitn":"zum_tuan","farb":"#bdb6a6"}"##);
    assert_eq!((code, k.as_str()), (201, r##"{"nr":4,"titel":"Nochamoi","text":"mit\nZeilen","spoitn":"zum_tuan","stelle":0,"farb":"#bdb6a6"}"##));
    tafel.schluss();
}

/// Dateien mit der Endung .eoida haben englische Wörter. Sie holen Dateien im Dialekt und die
/// Bibliothek dazu (und umgekehrt); Formatieren, die Editor-Schnittstelle und Meldungen kennen sie.
#[test]
fn englische_woerter_in_eoida_dateien() {
    use std::io::Write;
    let arbeit = arbeitsordner("englisch");
    let ordner = tests().join("englisch");
    for datei in ["haupt.eoida", "teil.oida", "werkzeug.eoida"] {
        fs::copy(ordner.join(datei), arbeit.join(datei)).unwrap();
    }
    let quelle = arbeit.join("haupt.eoida");
    for (art, optionen) in [("optimiert", &[][..]), ("ohne-optimierung", &["--ohne-optimierung"][..])] {
        let exe = arbeit.join(format!("haupt-{art}.exe"));
        uebersetze(&quelle, &exe, optionen);
        let lauf = befehl(&exe, None).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
        assert!(lauf.status.success(), "{}", text(&lauf.stderr));
        assert_eq!(text(&lauf.stdout), lies(&ordner.join("haupt.erwartet")), "{art}");
        assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
    }
    // Ohne -o heißt das Programm wie die Datei.
    let lauf = oida().arg(&quelle).output().unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert!(arbeit.join(format!("haupt{}", std::env::consts::EXE_SUFFIX)).is_file());

    // Ein Dialekt-Programm holt eine englische Datei mit BRAUCH dazu (ohne Endung).
    let dialekt = arbeit.join("dialekt.oida");
    fs::write(&dialekt, "BRAUCH \"werkzeug\" OIDA\nSCHREIB(double_it(4)) OIDA\n").unwrap();
    let exe = arbeit.join("dialekt.exe");
    uebersetze(&dialekt, &exe, &[]);
    assert_eq!(text(&starte(&exe).stdout), "8\n");

    // In einer .eoida-Datei gelten die Wörter des Dialekts nicht (außer OIDA am Ende).
    let falsch = arbeit.join("falsch.eoida");
    fs::write(&falsch, "SOG AU x = 1 OIDA\nPRINT(x) DUDE\n").unwrap();
    let lauf = oida().arg(&falsch).arg("-o").arg(arbeit.join("falsch.exe")).output().unwrap();
    assert_eq!(lauf.status.code(), Some(1));
    assert!(text(&lauf.stderr).contains("falsch.eoida:1:"), "{}", text(&lauf.stderr));
    let oida_am_ende = arbeit.join("oida_am_ende.eoida");
    fs::write(&oida_am_ende, "LET x = 2 OIDA\nPRINT(x * 21) OIDA\n").unwrap();
    let exe = arbeit.join("oida_am_ende.exe");
    uebersetze(&oida_am_ende, &exe, &[]);
    assert_eq!(text(&starte(&exe).stdout), "42\n");

    // Formatieren: mit englischen Wörtern, als Datei und für Editoren mit dem Dateinamen.
    let wirr = arbeit.join("wirr.eoida");
    fs::write(&wirr, "function f( a INT )returns INT\nif a>1 then\nreturn a*2 dude\nend\n  return 0 DUDE\nend\n").unwrap();
    let schoen = "FUNCTION f(a INT) RETURNS INT\n    IF a > 1 THEN\n        RETURN a * 2 DUDE\n    END\n    RETURN 0 DUDE\nEND\n";
    let lauf = oida().arg("format").arg(&wirr).output().unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(lies(&wirr), schoen);
    let mut prozess =
        oida().arg("--formatier").arg("irgendwo.eoida").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    prozess.stdin.take().unwrap().write_all(b"if TRUE then\nprint(1) dude\nend\n").unwrap();
    let ergebnis = prozess.wait_with_output().unwrap();
    assert!(ergebnis.status.success(), "{}", text(&ergebnis.stderr));
    assert_eq!(text(&ergebnis.stdout), "IF TRUE THEN\n    PRINT(1) DUDE\nEND\n");
    // Ein Ordner: auch die .eoida-Dateien darin.
    let lauf = oida().arg("format").arg(&arbeit).arg("--schau").output().unwrap();
    assert!(text(&lauf.stdout).contains("haupt.eoida: passt scho"), "{}", text(&lauf.stdout));

    // Die Editor-Schnittstelle: Wörter und Fehler einer .eoida-Datei.
    let mut prozess =
        oida().arg("--editor").arg(&quelle).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    prozess.stdin.take().unwrap().write_all(lies(&quelle).as_bytes()).unwrap();
    let ergebnis = prozess.wait_with_output().unwrap();
    let json = Json::lies(&text(&ergebnis.stdout)).unwrap();
    assert_eq!(json.feld("fehler").liste().len(), 0, "{}", text(&ergebnis.stdout));
    assert!(text(&ergebnis.stdout).contains("\"englisch (.eoida)\""), "{}", text(&ergebnis.stdout));
    let woerter = text(&ergebnis.stdout);
    assert!(woerter.contains("\"DUDE\"") && woerter.contains("\"OR ELSE\""), "{woerter}");
}

/// Ein Editor für den Test: startet `oida lsp` und redet mit ihm im Language Server Protocol.
struct LspEditor {
    kind: std::sync::Arc<std::sync::Mutex<std::process::Child>>,
    ein: std::process::ChildStdin,
    aus: std::io::BufReader<std::process::ChildStdout>,
    naechste: i64,
    fertig: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl LspEditor {
    fn neu() -> LspEditor {
        let mut kind = oida().arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let ein = kind.stdin.take().unwrap();
        let aus = std::io::BufReader::new(kind.stdout.take().unwrap());
        let kind = std::sync::Arc::new(std::sync::Mutex::new(kind));
        let fertig = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        // Antwortet der Server nicht, hängt der Test nicht ewig: Nach zwei Minuten ist Schluss.
        let (wachhund, ende) = (kind.clone(), fertig.clone());
        std::thread::spawn(move || {
            for _ in 0..1200 {
                if ende.load(std::sync::atomic::Ordering::SeqCst) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let _ = wachhund.lock().unwrap().kill();
        });
        LspEditor { kind, ein, aus, naechste: 1, fertig }
    }

    fn schick(&mut self, json: &str) {
        use std::io::Write;
        write!(self.ein, "Content-Length: {}\r\n\r\n{json}", json.len()).unwrap();
        self.ein.flush().unwrap();
    }

    fn lies(&mut self) -> Json {
        use std::io::{BufRead, Read};
        let mut laenge = 0;
        loop {
            let mut zeile = String::new();
            assert!(self.aus.read_line(&mut zeile).unwrap() > 0, "der Server hat aufgehört");
            let zeile = zeile.trim_end();
            if zeile.is_empty() {
                break;
            }
            if let Some(zahl) = zeile.strip_prefix("Content-Length: ") {
                laenge = zahl.parse().unwrap();
            }
        }
        let mut puffer = vec![0u8; laenge];
        self.aus.read_exact(&mut puffer).unwrap();
        Json::lies(&String::from_utf8(puffer).unwrap()).unwrap()
    }

    /// Schickt eine Anfrage und gibt ihr Ergebnis zurück (Mitteilungen dazwischen fallen weg).
    fn frag(&mut self, methode: &str, parameter: &str) -> Json {
        let id = self.naechste;
        self.naechste += 1;
        self.schick(&format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{methode}","params":{parameter}}}"#));
        loop {
            let antwort = self.lies();
            if antwort.feld("id") == &Json::Zahl(id as f64) {
                assert_eq!(antwort.feld("error"), &Json::Nix, "{methode}: {}", antwort.als_text());
                return antwort.feld("result").clone();
            }
        }
    }

    fn melde(&mut self, methode: &str, parameter: &str) {
        self.schick(&format!(r#"{{"jsonrpc":"2.0","method":"{methode}","params":{parameter}}}"#));
    }

    /// Wartet auf die Fehler, die der Server zu einem Dokument schickt.
    fn fehler(&mut self) -> Vec<Json> {
        loop {
            let nachricht = self.lies();
            if nachricht.feld("method").text() == Some("textDocument/publishDiagnostics") {
                return nachricht.feld("params").feld("diagnostics").liste().to_vec();
            }
        }
    }
}

fn json_text(text: &str) -> String {
    Json::Text(text.to_string()).als_text()
}

#[test]
fn language_server_redet_mit_einem_editor() {
    let arbeit = arbeitsordner("lsp");
    let haupt = arbeit.join("haupt.oida");
    fs::write(arbeit.join("teil.oida"), "# Macht aus x das Doppelte.\nFUNKTIAUN verdoppelt(x ZOI) GIBT ZRUCK ZOI\n    GIB ZRUCK x * 2 OIDA\nPASST SCHO\n").unwrap();
    let text = "BRAUCH \"teil.oida\" OIDA\nBRAUCH listen OIDA\n\n# Ein Punkt im Raum.\nSTRUKTUR Punkt\n    x ZOI\n    y ZOI\nPASST SCHO\n\n\
                FUNKTIAUN laenge(p Punkt) GIBT ZRUCK ZOI\n    GIB ZRUCK p.x + p.y OIDA\nPASST SCHO\n\n\
                SOG AU a = Punkt(1, 2) OIDA\nSCHREIB(laenge(a), a.x, verdoppelt(3), summe([1, 2])) OIDA\nSCHREIB(gibtsned) OIDA\n";
    fs::write(&haupt, text).unwrap();
    let uri = oida_uebersetzer::lsp::pfad_zu_uri(&haupt);
    let zeilen: Vec<&str> = text.lines().collect();
    let spalte = |zeile: usize, was: &str| zeilen[zeile].find(was).unwrap();
    let stelle = |zeile: usize, spalte: usize| format!(r#"{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":{zeile},"character":{spalte}}}}}"#);
    let mut editor = LspEditor::neu();

    let start = editor.frag("initialize", r#"{"processId":null,"rootUri":null,"capabilities":{"textDocument":{"completion":{"completionItem":{"snippetSupport":true}}}}}"#);
    let faehig = start.feld("capabilities");
    assert_eq!(faehig.feld("hoverProvider"), &Json::Jona(true));
    assert_eq!(faehig.feld("semanticTokensProvider").feld("legend").feld("tokenTypes").liste().len(), 9);
    assert_eq!(start.feld("serverInfo").feld("name").text(), Some("oida"));
    editor.melde("initialized", "{}");

    // Aufmachen: Der Fehler in der letzten Zeile kommt sofort, mit Zeile und Spalte.
    editor.melde("textDocument/didOpen", &format!(r#"{{"textDocument":{{"uri":"{uri}","languageId":"oida","version":1,"text":{}}}}}"#, json_text(text)));
    let fehler = editor.fehler();
    assert_eq!(fehler.len(), 1, "{fehler:?}");
    assert_eq!(fehler[0].feld("message").text(), Some("'gibtsned' kenn i ned. Host des mit SOG AU augsogt?"));
    assert_eq!(fehler[0].feld("range").feld("start").feld("line"), &Json::Zahl(15.0));
    assert_eq!(fehler[0].feld("range").feld("start").feld("character"), &Json::Zahl(8.0));

    // Drüberfahren: ein Feld, eine Funktion aus einer anderen Datei samt Kommentar, eine Variable.
    let ueber = |editor: &mut LspEditor, zeile: usize, spalte: usize| {
        editor.frag("textDocument/hover", &stelle(zeile, spalte)).feld("contents").feld("value").text().unwrap_or("").to_string()
    };
    let feld = ueber(&mut editor, 14, spalte(14, "a.x") + 2);
    assert!(feld.contains("x ZOI") && feld.contains("Feld von Punkt"), "{feld}");
    let fremd = ueber(&mut editor, 14, spalte(14, "verdoppelt") + 3);
    assert!(fremd.contains("FUNKTIAUN verdoppelt(x ZOI) GIBT ZRUCK ZOI") && fremd.contains("Macht aus x das Doppelte.") && fremd.contains("aus teil.oida"), "{fremd}");
    let variable = ueber(&mut editor, 14, spalte(14, "(a)") + 1);
    assert!(variable.contains("a Punkt"), "{variable}");
    let typ = ueber(&mut editor, 13, spalte(13, "Punkt") + 1);
    assert!(typ.contains("STRUKTUR Punkt") && typ.contains("    y ZOI") && typ.contains("Ein Punkt im Raum."), "{typ}");
    assert_eq!(editor.frag("textDocument/hover", &stelle(2, 0)), Json::Nix);

    // Springen: in dieselbe Datei, in eine andere, in die Bibliothek.
    let hin = |editor: &mut LspEditor, zeile: usize, spalte: usize| editor.frag("textDocument/definition", &stelle(zeile, spalte)).liste().to_vec();
    let eigen = hin(&mut editor, 14, spalte(14, "laenge") + 1);
    assert_eq!(eigen[0].feld("uri").text(), Some(uri.as_str()));
    assert_eq!(eigen[0].feld("range").feld("start").feld("line"), &Json::Zahl(9.0));
    let fremd = hin(&mut editor, 14, spalte(14, "verdoppelt"));
    assert!(fremd[0].feld("uri").text().unwrap().ends_with("/teil.oida"), "{fremd:?}");
    assert_eq!(fremd[0].feld("range").feld("start"), &Json::lies(r#"{"line":1,"character":10}"#).unwrap());
    let bibliothek = hin(&mut editor, 14, spalte(14, "summe") + 2);
    let ziel = oida_uebersetzer::lsp::uri_zu_pfad(bibliothek[0].feld("uri").text().unwrap()).unwrap();
    assert!(ziel.ends_with("listen.oida") && lies(&ziel).contains("summe"), "{ziel:?}");

    // Einfärben: fünf Zahlen je Wort.
    let farben = editor.frag("textDocument/semanticTokens/full", &format!(r#"{{"textDocument":{{"uri":"{uri}"}}}}"#));
    let daten = farben.feld("data").liste();
    assert!(daten.len() > 50 && daten.len() % 5 == 0, "{}", daten.len());

    // Gliederung: die Struktur mit ihren Feldern, die Funktion.
    let gliederung = editor.frag("textDocument/documentSymbol", &format!(r#"{{"textDocument":{{"uri":"{uri}"}}}}"#)).als_text();
    assert!(gliederung.contains(r#""name":"Punkt""#) && gliederung.contains(r#""name":"laenge""#), "{gliederung}");
    assert!(gliederung.contains(r#""children":[{"name":"x""#), "{gliederung}");

    // Ändern: Eine Stelle wird ersetzt (der Fehler ist weg), und unten kommen zwei Zeilen dazu.
    let neu_ende = zeilen.len();
    let aenderung = format!(
        r#"{{"textDocument":{{"uri":"{uri}","version":2}},"contentChanges":[{{"range":{{"start":{{"line":15,"character":8}},"end":{{"line":15,"character":16}}}},"text":"a"}},{{"range":{{"start":{{"line":{neu_ende},"character":0}},"end":{{"line":{neu_ende},"character":0}}}},"text":"SCHREIB(a.)\nSOG A"}}]}}"#
    );
    editor.melde("textDocument/didChange", &aenderung);
    let fehler = editor.fehler();
    assert!(fehler.iter().all(|f| f.feld("range").feld("start").feld("line") != &Json::Zahl(15.0)), "{fehler:?}");

    // Vorschläge: hinter dem Punkt die Felder, sonst Namen und Wörter der Sprache.
    let vorschlaege = |editor: &mut LspEditor, zeile: usize, spalte: usize| -> Vec<Json> {
        editor.frag("textDocument/completion", &stelle(zeile, spalte)).liste().to_vec()
    };
    let namen = |liste: &[Json]| liste.iter().filter_map(|v| v.feld("label").text().map(String::from)).collect::<Vec<String>>();
    let hinter_punkt = vorschlaege(&mut editor, neu_ende, 10);
    assert_eq!(namen(&hinter_punkt), vec!["x", "y"]);
    let ueberall = vorschlaege(&mut editor, neu_ende + 1, 5);
    let alle = namen(&ueberall);
    for erwartet in ["laenge", "Punkt", "a", "verdoppelt", "summe", "SOG AU", "WENN"] {
        assert!(alle.contains(&erwartet.to_string()), "{erwartet} fehlt");
    }
    // "SOG A|" wird zu "SOG AU" (und nicht zu "SOG SOG AU").
    let sog = ueberall.iter().find(|v| v.feld("label").text() == Some("SOG AU")).unwrap();
    assert_eq!(sog.feld("textEdit").feld("range").feld("start").feld("character"), &Json::Zahl(0.0), "{}", sog.als_text());
    // Eine Funktion kommt mit Platzhaltern für die Parameter.
    let laenge = ueberall.iter().find(|v| v.feld("label").text() == Some("laenge")).unwrap();
    assert_eq!(laenge.feld("insertText").text(), Some("laenge(${1:p})"));

    // Zammramen: ein unordentliches Programm kommt geordnet zurück.
    let unordentlich = "sog au b = 1 oida\nwenn b > 0 daun\nschreib(b) oida\npasst scho\n";
    editor.melde(
        "textDocument/didChange",
        &format!(r#"{{"textDocument":{{"uri":"{uri}","version":3}},"contentChanges":[{{"text":{}}}]}}"#, json_text(unordentlich)),
    );
    assert!(editor.fehler().is_empty());
    let aenderungen = editor.frag("textDocument/formatting", &format!(r#"{{"textDocument":{{"uri":"{uri}"}},"options":{{"tabSize":4,"insertSpaces":true}}}}"#));
    assert_eq!(aenderungen.liste()[0].feld("newText").text(), Some("SOG AU b = 1 OIDA\nWENN b > 0 DAUN\n    SCHREIB(b) OIDA\nPASST SCHO\n"));

    // Etwas, das der Server nicht kann, ist ein Fehler, aber kein Absturz.
    editor.schick(r#"{"jsonrpc":"2.0","id":99,"method":"textDocument/gibtsned","params":{}}"#);
    let antwort = editor.lies();
    assert_eq!(antwort.feld("error").feld("code"), &Json::Zahl(-32601.0));

    // Zumachen und aufhören.
    editor.melde("textDocument/didClose", &format!(r#"{{"textDocument":{{"uri":"{uri}"}}}}"#));
    assert!(editor.fehler().is_empty());
    assert_eq!(editor.frag("shutdown", "null"), Json::Nix);
    editor.melde("exit", "null");
    let code = editor.kind.lock().unwrap().wait().unwrap();
    editor.fertig.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(code.code(), Some(0));
}

#[test]
fn eigenes_woerterbuch() {
    let arbeit = arbeitsordner("woerterbuch");
    let woerterbuch = arbeit.join("meins.txt");
    fs::write(&woerterbuch, "# eigene Wörter\nIF = FOIS\nOIDA = HAWARA\nPRINT = ZAG\n").unwrap();

    let quelle = arbeit.join("eigen.oida");
    fs::write(&quelle, "DECLARE x = 3 HAWARA\nFOIS x > 2 THEN ZAG(\"jo\", TRUE) HAWARA END\n").unwrap();
    let exe = arbeit.join("eigen.exe");
    uebersetze(&quelle, &exe, &["--woerterbuch", woerterbuch.to_str().unwrap()]);
    assert_eq!(text(&starte(&exe).stdout), "jo TRUE\n");

    // Die Meldungen verwenden die eigenen Wörter.
    fs::write(&quelle, "ZAG(1)\n").unwrap();
    let ergebnis =
        oida().arg(&quelle).arg("--woerterbuch").arg(&woerterbuch).arg("-o").arg(&exe).output().unwrap();
    assert!(text(&ergebnis.stderr).contains(":1:7: Heast, wo is des HAWARA?"), "{}", text(&ergebnis.stderr));

    // Mit den eigenen Wörtern gelten die alten nicht mehr.
    fs::write(&quelle, "ZAG(1) OIDA\n").unwrap();
    let ergebnis =
        oida().arg(&quelle).arg("--woerterbuch").arg(&woerterbuch).arg("-o").arg(&exe).output().unwrap();
    assert_eq!(ergebnis.status.code(), Some(1));
}

#[test]
fn kaputtes_woerterbuch_wird_gemeldet() {
    let arbeit = arbeitsordner("woerterbuch-kaputt");
    let woerterbuch = arbeit.join("kaputt.txt");
    fs::write(&woerterbuch, "IF = WENN\nWHILE = WENN\n").unwrap();
    let quelle = arbeit.join("a.oida");
    fs::write(&quelle, "SCHREIB(1) OIDA\n").unwrap();
    let ergebnis = oida().arg(&quelle).arg("--woerterbuch").arg(&woerterbuch).output().unwrap();
    assert_eq!(ergebnis.status.code(), Some(2));
    let meldung = text(&ergebnis.stderr);
    assert!(meldung.contains("Zeile 2: 'WENN' steht schon bei IF"), "{meldung}");
}

#[test]
fn ohne_o_heisst_die_exe_wie_die_quelle_und_ir_wird_gespeichert() {
    let arbeit = arbeitsordner("optionen");
    let quelle = arbeit.join("servas.oida");
    fs::copy(wurzel().join("beispiele").join("hallo.oida"), &quelle).unwrap();

    let ergebnis = oida().arg(&quelle).arg("--ir").output().unwrap();
    assert!(ergebnis.status.success(), "{}", text(&ergebnis.stderr));
    assert!(text(&ergebnis.stdout).starts_with("Passt! "), "{}", text(&ergebnis.stdout));
    // Unter Windows heißt das Programm servas.exe, sonst einfach servas.
    let programm = arbeit.join(format!("servas{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(text(&starte(&programm).stdout), "Servas Wöd!\n");
    let ir = lies(&arbeit.join("servas.ll"));
    assert!(ir.contains("define i32 @main()"), "{ir}");
}

#[test]
fn renn_startet_das_programm_gleich() {
    let arbeit = arbeitsordner("renn");
    let exe = arbeit.join("fizzbuzz.exe");
    let ergebnis = oida()
        .arg(wurzel().join("beispiele").join("fizzbuzz.oida"))
        .arg("-o")
        .arg(&exe)
        .arg("--renn")
        .output()
        .unwrap();
    assert!(ergebnis.status.success(), "{}", text(&ergebnis.stderr));
    assert_eq!(text(&ergebnis.stdout), lies(&wurzel().join("beispiele").join("fizzbuzz.erwartet")));
}

#[test]
fn ordner_fuer_das_programm_fehlt() {
    // Das soll der Compiler selbst sagen, nicht erst der Linker (das sähe aus wie ein Fehler im Compiler).
    let arbeit = arbeitsordner("ordner-fehlt");
    let ergebnis = oida()
        .arg(wurzel().join("beispiele").join("hallo.oida"))
        .arg("-o")
        .arg(arbeit.join("den").join("gibts").join("ned"))
        .output()
        .unwrap();
    assert_eq!(ergebnis.status.code(), Some(2));
    let meldung = text(&ergebnis.stderr);
    assert!(meldung.starts_with("Heast! Den Ordner ") && meldung.contains("gibt's ned"), "{meldung}");
    assert!(!meldung.contains("clang"), "{meldung}");
}

#[test]
fn datei_die_es_nicht_gibt() {
    let ergebnis = oida().arg("gibts_ned.oida").output().unwrap();
    assert_eq!(ergebnis.status.code(), Some(2));
    assert!(text(&ergebnis.stderr).starts_with("Heast! I kaun gibts_ned.oida ned lesn"), "{}", text(&ergebnis.stderr));
}

/// Ein Bild, wie es die Laufzeit beim Zeichnen ohne Fenster schreibt
/// (BMP mit 32 Bit, die unterste Zeile steht zuerst in der Datei).
struct Bild {
    breite: usize,
    hoehe: usize,
    punkte: Vec<u8>,
}

impl Bild {
    fn lies(datei: &Path) -> Bild {
        let bytes = fs::read(datei).unwrap_or_else(|e| panic!("{}: {e}", datei.display()));
        assert_eq!(&bytes[..2], b"BM", "{} ist kein BMP", datei.display());
        let zahl = |ab: usize| u32::from_le_bytes(bytes[ab..ab + 4].try_into().unwrap()) as usize;
        let (anfang, breite, hoehe) = (zahl(10), zahl(18), zahl(22));
        assert_eq!(u16::from_le_bytes([bytes[28], bytes[29]]), 32);
        Bild { breite, hoehe, punkte: bytes[anfang..].to_vec() }
    }

    /// Rot, Grün und Blau am Punkt (x, y); (0, 0) ist links oben.
    fn farbe(&self, x: usize, y: usize) -> (u8, u8, u8) {
        let stelle = ((self.hoehe - 1 - y) * self.breite + x) * 4;
        (self.punkte[stelle + 2], self.punkte[stelle + 1], self.punkte[stelle])
    }

    /// Stimmt die Farbe am Punkt, bis auf Rundung?
    #[track_caller]
    fn pruefe(&self, x: usize, y: usize, soll: (u8, u8, u8), was: &str) {
        let ist = self.farbe(x, y);
        let nah = |a: u8, b: u8| a.abs_diff(b) <= 3;
        assert!(nah(ist.0, soll.0) && nah(ist.1, soll.1) && nah(ist.2, soll.2), "{was} bei ({x}, {y}): {ist:?} statt {soll:?}");
    }

    /// Wie viele Punkte im Rechteck eine andere Farbe haben als `grund`.
    fn andere(&self, x: std::ops::Range<usize>, y: std::ops::Range<usize>, grund: (u8, u8, u8)) -> usize {
        y.flat_map(|y| x.clone().map(move |x| (x, y))).filter(|(x, y)| self.farbe(*x, *y) != grund).count()
    }
}

#[test]
fn fenster_zeichnet_die_richtigen_formen() {
    // Das Programm zeichnet in Bilder statt in ein Fenster; hier werden einzelne Punkte nachgeschaut.
    let arbeit = arbeitsordner("fenster");
    let exe = arbeit.join("formen.exe");
    uebersetze(&tests().join("fenster").join("formen.oida"), &exe, &[]);
    let lauf = befehl(&exe, None)
        .env("OIDA_FENSTER_BILDER", &arbeit)
        .env("OIDA_FENSTER_ENDE", "2")
        .env("OIDA_TEXTE_PRUEFEN", "1")
        .output()
        .unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(text(&lauf.stdout), "400 300\n2 WOAHR WOAHR\n");
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");

    let bild = Bild::lies(&arbeit.join("bild_002.bmp"));
    assert_eq!((bild.breite, bild.hoehe), (400, 300));
    let grund = (20, 30, 60);
    let weiss = (255, 255, 255);
    bild.pruefe(5, 5, grund, "Hintergrund");
    // Gefüllte Formen
    bild.pruefe(50, 40, (255, 0, 0), "Rechteck");
    bild.pruefe(85, 40, grund, "rechts vom Rechteck");
    bild.pruefe(150, 40, (0, 255, 0), "Kreis");
    bild.pruefe(150, 12, grund, "über dem Kreis");
    bild.pruefe(230, 45, (0, 0, 255), "Dreieck");
    bild.pruefe(205, 20, grund, "neben der Spitze vom Dreieck");
    bild.pruefe(320, 40, (255, 255, 0), "rundes Rechteck");
    bild.pruefe(281, 21, grund, "runde Ecke");
    bild.pruefe(60, 110, (255, 0, 255), "Ellipse");
    bild.pruefe(150, 110, (0, 255, 255), "Vieleck");
    // Ränder: die Linie selbst, und innen bleibt der Hintergrund
    bild.pruefe(220, 110, weiss, "Rand vom Rechteck");
    bild.pruefe(250, 110, grund, "im Rechteck mit Rand");
    bild.pruefe(330, 85, weiss, "Kreislinie");
    bild.pruefe(330, 110, grund, "im Kreis mit Rand");
    bild.pruefe(200, 160, weiss, "Linie");
    bild.pruefe(200, 165, grund, "unter der Linie");
    bild.pruefe(120, 220, weiss, "Bogen unten");
    bild.pruefe(120, 180, grund, "wo der Bogen oben offen ist");
    bild.pruefe(20, 200, weiss, "Linienzug, das Stück zurück zum Anfang");
    // Halb durchsichtiges Blau über Rot und über dem Hintergrund
    bild.pruefe(190, 200, (255, 0, 0), "Rot allein");
    bild.pruefe(210, 200, (128, 0, 128), "Blau halb über Rot");
    bild.pruefe(230, 200, (10, 15, 158), "Blau halb über dem Hintergrund");
    // Verschoben nach (320, 200), um 90 Grad gedreht und verdoppelt: aus 20 x 5 wird ein Balken nach unten
    bild.pruefe(315, 220, (255, 128, 0), "gedrehtes Rechteck");
    bild.pruefe(315, 238, (255, 128, 0), "gedrehtes Rechteck, unten");
    bild.pruefe(325, 220, grund, "rechts vom gedrehten Rechteck");
    bild.pruefe(305, 220, grund, "links vom gedrehten Rechteck");
    // Nach lage_zruck() ist alles wieder gerade
    bild.pruefe(390, 290, (128, 128, 128), "Rechteck in der Ecke");
    // Text: Wo er stehen soll, ist etwas; daneben nicht
    assert!(bild.andere(20..90, 240..264, grund) > 100, "kein Text links");
    assert_eq!(bild.andere(100..300, 240..252, grund), 0, "Text, wo keiner hingehört");
    assert!(bild.andere(150..250, 256..284, grund) > 200, "kein Text in der Mitte");
    assert!(bild.andere(330..380, 240..260, grund) > 60, "kein Text rechts");
    assert_eq!(bild.andere(381..400, 240..260, grund), 0, "der rechte Text ragt über seine Kante");

    // Das erste Bild unterscheidet sich nur dort, wo die Nummer steht.
    let erstes = Bild::lies(&arbeit.join("bild_001.bmp"));
    let mut anders = Vec::new();
    for y in 0..300 {
        for x in 0..400 {
            if erstes.farbe(x, y) != bild.farbe(x, y) {
                anders.push((x, y));
            }
        }
    }
    assert!(!anders.is_empty(), "beide Bilder sind gleich, obwohl die Nummer anders ist");
    assert!(anders.iter().all(|(x, y)| (200..260).contains(x) && (255..290).contains(y)), "{anders:?}");
}

#[test]
fn echtes_fenster_geht_auf_und_zu() {
    // Hier geht für einen Augenblick wirklich ein Fenster auf. Geprüft wird,
    // dass Windows mitspielt und das Programm sauber aufhört; was im Fenster
    // zu sehen ist, prüft der Test davor am Bild.
    if std::env::var_os("OIDA_TEST_OHNE_FENSTER").is_some() {
        return;
    }
    let arbeit = arbeitsordner("fenster_echt");
    let exe = arbeit.join("formen.exe");
    uebersetze(&tests().join("fenster").join("formen.oida"), &exe, &[]);
    let lauf = befehl(&exe, None).env("OIDA_FENSTER_ENDE", "5").env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(text(&lauf.stdout), "400 300\n5 WOAHR WOAHR\n");
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
}

#[test]
fn fenster_sagt_was_falsch_bedient_ist() {
    // Wer das Fenster falsch bedient, bekommt unter Windows und unter Linux dieselbe Meldung.
    let arbeit = arbeitsordner("fenster_falsch");
    let in_der_schleife = |zeilen: &str| format!("fensta_auf(\"x\", 100, 100) OIDA\nSOLONG fensta_offn() TUA\n{zeilen}\nPASST SCHO\n");
    let faelle = [
        ("fensta_auf(\"x\", 100, 100) OIDA\nrechteck(0, 0, 5, 5) OIDA\n".to_string(), "Zeichnen geht nur in da Schleifn: SOLONG fensta_offn() TUA ... PASST SCHO"),
        ("fensta_auf(\"x\", 100, 100) OIDA\nfensta_auf(\"y\", 100, 100) OIDA\n".to_string(), "Des Fensta is scho offn. Mehr ois ans gibt's ned."),
        ("fensta_auf(\"x\", 5, 100) OIDA\n".to_string(), "A Fensta mit 5 moi 100 Punkte? Des geht ned."),
        ("fensta_auf(\"x\", 100, 100) OIDA\nSOG AU b = neichs_büd(0, 5) OIDA\n".to_string(), "A Büd mit 0 moi 5 Punkte? Des geht ned."),
        (in_der_schleife("    lage_zruck() OIDA"), "lage_zruck() ohne lage_merkn() davua."),
        (in_der_schleife("    ausschnitt_aus() OIDA"), "ausschnitt_aus() ohne an Ausschnitt davua."),
        (
            in_der_schleife("    SOG AU b = neichs_büd(8, 8) OIDA\n    moi_in(b) OIDA\n    moi_büd(b, 0, 0) OIDA"),
            "A Büd kaun ma ned in si söwa einezeichnen.",
        ),
    ];
    for (nummer, (programm, meldung)) in faelle.iter().enumerate() {
        let quelle = arbeit.join(format!("falsch{nummer}.oida"));
        fs::write(&quelle, format!("BRAUCH fensta OIDA\n{programm}")).unwrap();
        let exe = arbeit.join(format!("falsch{nummer}.exe"));
        uebersetze(&quelle, &exe, &[]);
        let lauf = befehl(&exe, None).env("OIDA_FENSTER_BILDER", &arbeit).env("OIDA_FENSTER_ENDE", "3").output().unwrap();
        assert!(!lauf.status.success(), "Fall {nummer} läuft durch");
        assert_eq!(text(&lauf.stderr), format!("Heast! {meldung}\n"), "Fall {nummer}");
    }
}

#[test]
fn fenster_hat_knoepfe_und_textfelder() {
    // Die Bedienoberfläche (BRAUCH knepf) nach Drehbuch: in zwei Textfelder tippen (mit TAB von
    // einem ins andere), ein Häkchen setzen, einen Schieber ziehen, in einer Liste rollen und
    // wählen, einen Knopf drücken. Zuletzt: auf dem Knopf drücken und daneben loslassen zählt nicht.
    let arbeit = arbeitsordner("fenster_knepf");
    let quelle = tests().join("fenster").join("knepf.oida");
    let exe = arbeit.join("knepf.exe");
    uebersetze(&quelle, &exe, &[]);
    let lauf = befehl(&exe, None)
        .env("OIDA_FENSTER_BILDER", &arbeit)
        .env("OIDA_FENSTER_ENDE", "36")
        .env(
            "OIDA_FENSTER_TASTEN",
            "MAUS(100;38)@2-4,KLICK@3,TEXT(Mitzi)@5,ZRUCK@6,TAB@8,TEXT(Wean)@10,ENTER@12,TEXT(x)@13,\
             MAUS(30;120)@14-16,KLICK@15,MAUS(80;162)@17,KLICK@17-19,MAUS(200;162)@18-20,\
             MAUS(100;230)@21-26,RADL_OBE@22-23,KLICK@24,MAUS(330;40)@27-29,KLICK@28,\
             MAUS(330;40)@31,KLICK@31-32,MAUS(10;290)@32-34",
        )
        .env("OIDA_TEXTE_PRUEFEN", "1")
        .output()
        .unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")));
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
    // Und so sieht es am Ende aus: das Häkchen gesetzt, der Schieber bei drei Vierteln, in der
    // Liste die zweite sichtbare Zeile gewählt.
    let bild = Bild::lies(&arbeit.join("bild_036.bmp"));
    assert_eq!((bild.breite, bild.hoehe), (400, 300));
    let haken = zaehle(&bild, 20..44, 110..134, |f| f.0 < 110 && f.1 > 150 && f.2 > 200);
    assert!(haken > 20, "Häkchen: {haken} Punkte");
    assert_eq!(bild.farbe(100, 162), (51, 204, 255), "Schieber, gefüllter Teil");
    assert_eq!(bild.farbe(240, 162), (27, 36, 54), "Schieber, leerer Teil");
    let gewaehlt = bild.farbe(200, 232);
    assert!(gewaehlt.1 > 70 && gewaehlt.2 > 100, "gewählte Zeile: {gewaehlt:?}");
    assert_eq!(bild.farbe(200, 204), (27, 36, 54), "Zeile darüber");

    // Das Beispiel dazu: Name tippen, Lautstärke ziehen, Stufe wählen, "Passt" drücken.
    let exe = arbeit.join("eistoellungen.exe");
    uebersetze(&wurzel().join("beispiele").join("spui").join("eistöllungen.oida"), &exe, &[]);
    let lauf = befehl(&exe, None)
        .env("OIDA_FENSTER_BILDER", &arbeit)
        .env("OIDA_FENSTER_ENDE", "20")
        .env(
            "OIDA_FENSTER_TASTEN",
            "TEXT(Mitzi)@2,MAUS(300;178)@4-6,KLICK@5,MAUS(100;300)@8-10,KLICK@9,MAUS(100;360)@12-14,KLICK@13",
        )
        .env("OIDA_TEXTE_PRUEFEN", "1")
        .output()
        .unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(text(&lauf.stdout), "Mitzi: Ton mit 74, Schwer\n");
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
}

#[test]
fn fenster_nimmt_getippten_text() {
    // Getippter Text kommt als Text an (mit Umlauten), eine gehaltene Taste meldet sich, und
    // Vollbild lässt sich ein- und ausschalten. Die Eingaben kommen nach Drehbuch.
    let arbeit = arbeitsordner("fenster_tippn");
    let exe = arbeit.join("tippn.exe");
    uebersetze(&tests().join("fenster").join("tippn.oida"), &exe, &[]);
    let lauf = befehl(&exe, None)
        .env("OIDA_FENSTER_BILDER", &arbeit)
        .env("OIDA_FENSTER_ENDE", "14")
        .env("OIDA_FENSTER_TASTEN", "TEXT(Grüß di)@3,TEXT( Oida!)@5,ZRUCK@7-9,F11@10,F11@12")
        .env("OIDA_TEXTE_PRUEFEN", "1")
        .output()
        .unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(
        text(&lauf.stdout),
        "3 tippt: Grüß di\n5 tippt:  Oida!\n10 Voibüd: WOAHR\n12 Voibüd: FOISCH\nGrüß di Oida! | zruck: 1 | Bilder: 14\n"
    );
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
    // Der getippte Text steht auch im Bild: helle Punkte in der Zeile oben.
    let bild = Bild::lies(&arbeit.join("bild_014.bmp"));
    let hell = zaehle(&bild, 10..200, 8..36, |f| f.0 > 200 && f.1 > 200 && f.2 > 200);
    assert!(hell > 150, "vom getippten Text sind nur {hell} helle Punkte im Bild");
}

#[test]
fn spiel_laeuft_nach_drehbuch() {
    // Das Beispielspiel, ohne Fenster und mit Tasten nach Drehbuch: nach
    // rechts und dann hinauf zum Stern (der Zufall ist festgelegt).
    let arbeit = arbeitsordner("spiel");
    let exe = arbeit.join("sternfanga.exe");
    uebersetze(&wurzel().join("beispiele").join("spui").join("sternfanga.oida"), &exe, &[]);
    let spiel = |bilder: &str, tasten: &str| {
        let lauf = befehl(&exe, None)
            .env("OIDA_SOMEN", "3")
            .env("OIDA_FENSTER_BILDER", &arbeit)
            .env("OIDA_FENSTER_BILD_JEDES", "100")
            .env("OIDA_FENSTER_ENDE", bilder)
            .env("OIDA_FENSTER_TASTEN", tasten)
            .env("OIDA_TEXTE_PRUEFEN", "1")
            .output()
            .unwrap();
        assert!(lauf.status.success(), "{}", text(&lauf.stderr));
        assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
        text(&lauf.stdout)
    };
    // Ein Stern gefangen: 10 Punkte, und der Bestwert wird gespeichert.
    assert_eq!(spiel("100", "RECHTS@1-62,AUFFE@63-82"), "Punkte: 10 - Bestes: 10\n");
    assert_eq!(lies(&arbeit.join("sternfanga_bestes.txt")), "10");
    let bild = Bild::lies(&arbeit.join("bild_100.bmp"));
    assert_eq!((bild.breite, bild.hoehe), (800, 600));
    bild.pruefe(700, 580, (13, 27, 42), "Hintergrund");
    bild.pruefe(790, 5, (27, 38, 59), "Leiste oben");
    // Beim nächsten Mal ist der Bestwert noch da, auch ohne etwas zu fangen.
    assert_eq!(spiel("3", ""), "Punkte: 0 - Bestes: 10\n");
    // Wer stehen bleibt, wird erwischt: Nach drei Treffern ist das Spiel aus, ESC beendet es.
    assert_eq!(spiel("2000", "ESC@1990"), "Punkte: 0 - Bestes: 10\n");
}

/// Wie viele Punkte im Rechteck `passt` erfüllen.
fn zaehle(bild: &Bild, x: std::ops::Range<usize>, y: std::ops::Range<usize>, passt: impl Fn((u8, u8, u8)) -> bool) -> usize {
    y.flat_map(|y| x.clone().map(move |x| (x, y))).filter(|(x, y)| passt(bild.farbe(*x, *y))).count()
}

#[test]
fn roguewave_geht_durch_alle_zustaende() {
    // Das große Beispiel: ein ganzes Spiel in OIDA. Ein Prüfprogramm holt sich
    // seine Teile dazu und führt es durch Anfangsbild, Waffenwahl, Spiel mit
    // allen Waffen und Gegnern, Weiterentwicklungen, Ereignisse, Boss, Pause,
    // Endboss, Sieg, Endlos, Ende und Bestenliste.
    let arbeit = arbeitsordner("roguewave_probe");
    let exe = arbeit.join("probe.exe");
    let quelle = tests().join("fenster").join("roguewave_probe.oida");
    uebersetze(&quelle, &exe, &[]);
    let lauf = befehl(&exe, None)
        .env("OIDA_FENSTER_BILDER", &arbeit)
        .env("OIDA_FENSTER_BILD_JEDES", "250")
        // Im Spiel ab Bild 500 nach rechts laufen und viermal ausweichen.
        .env("OIDA_FENSTER_TASTEN", "D@501-2000,LAA@700,LAA@1000,LAA@1300,LAA@1600")
        .env("OIDA_TEXTE_PRUEFEN", "1")
        .output()
        .unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")));
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");

    let bild = |nummer: usize| {
        let bild = Bild::lies(&arbeit.join(format!("bild_{nummer}.bmp")));
        assert_eq!((bild.breite, bild.hoehe), (960, 640));
        bild
    };
    let gold = |f: (u8, u8, u8)| f.0 > 150 && f.1 > 120 && f.2 < 60 && f.0 > f.1;
    let hell = |f: (u8, u8, u8)| f.0.max(f.1).max(f.2) > 150;
    let blau = |f: (u8, u8, u8)| f.2 > 200 && f.0 < 140 && f.1 > 150;

    // Das Anfangsbild: Himmel mit Verlauf, Titel, die gewählte Spielart, PLAY, unten die Einstellungen
    let anfang = bild(250);
    anfang.pruefe(5, 5, (7, 10, 31), "Himmel im Anfangsbild");
    assert!(zaehle(&anfang, 300..660, 70..122, hell) > 5000, "der Titel fehlt");
    anfang.pruefe(300, 334, (54, 181, 226), "Knopf PLAY");
    anfang.pruefe(410, 240, (33, 157, 205), "gewählte Spielart NORMAL");
    assert!(zaehle(&anfang, 426..534, 532..596, hell) > 200, "das Zahnrad mit SETTINGS fehlt");

    // Die Wahl der Waffe: Überschrift, vier Karten mit hellblauem Rand, links die Übersicht
    let waffen = bild(500);
    assert!(zaehle(&waffen, 400..800, 100..135, blau) > 3000, "CHOOSE YOUR WEAPON fehlt");
    for karte in 0..4 {
        let (x, y) = (269 + (karte % 3) * 230, 210 + (karte / 3) * 210);
        let rand = waffen.farbe(x + 60, y);
        let innen = waffen.farbe(x + 20, y + 100);
        assert!(rand.2 > innen.2 + 100 && rand.1 > innen.1 + 100, "Karte {karte}: Rand {rand:?}, innen {innen:?}");
    }
    assert!(zaehle(&waffen, 14..250, 80..560, blau) > 700, "die Übersicht links fehlt");

    // Mitten im Spiel: die Balken oben, die vier Waffen links unten
    let spiel = bild(2000);
    spiel.pruefe(30, 20, (255, 51, 68), "Lebensbalken");
    let xp = spiel.farbe(20, 44);
    assert!(xp == (68, 170, 255) || xp == (17, 34, 68), "Erfahrungsbalken: {xp:?}");
    for waffe in 0..4 {
        let punkte = zaehle(&spiel, 16 + waffe * 50..46 + waffe * 50, 596..632, hell);
        assert!(punkte > 80, "Waffe {waffe} fehlt in der Anzeige ({punkte} Punkte)");
    }

    // Die Auswahl nach dem großen Boss: goldene Überschrift, die vierte Karte ist die violette Weiterentwicklung
    let lohn = bild(2500);
    assert!(zaehle(&lohn, 300..910, 100..135, gold) > 4000, "die goldene Überschrift fehlt");
    let (rand, innen) = (lohn.farbe(269 + 60, 420), lohn.farbe(269 + 20, 520));
    assert!(rand.0 > 120 && rand.2 > 170 && rand.2 > rand.1 + 50, "Rand der epischen Karte: {rand:?}");
    assert!(innen.0 < 30 && innen.2 < 60, "Inneres der Karte: {innen:?}");

    // Der Boss: sein Lebensbalken unten in der Mitte (rosa, oder golden, solange er offen dasteht)
    let boss = bild(3000);
    let balken = boss.farbe(335, 585);
    assert!(balken == (221, 34, 119) || balken == (255, 215, 0), "Lebensbalken vom Boss: {balken:?}");

    // Die Pause deckt das Spiel zu: Knöpfe in der Mitte, Übersicht links, Stand vom Lauf rechts.
    let pause = bild(3250);
    pause.pruefe(5, 5, (10, 10, 30), "Hintergrund der Pause");
    assert!(zaehle(&pause, 340..620, 120..540, blau) > 10000, "die Knöpfe der Pause fehlen");
    assert!(zaehle(&pause, 28..264, 60..580, blau) > 500, "die Übersicht in der Pause fehlt");
    // (Wie viele Punkte es genau sind, hängt an der Schrift: Unter Linux ist sie dünner.)
    assert!(zaehle(&pause, 708..932, 230..410, blau) > 300, "der Stand vom Lauf fehlt");

    // Der Endboss: sein Leben steht oben, noch voll und in der Farbe der ersten Phase.
    bild(3750).pruefe(340, 48, (255, 0, 255), "Lebensbalken vom Endboss");

    // Gewonnen: goldene Überschrift. Aus: rote.
    let gewonnen = bild(4000);
    assert!(zaehle(&gewonnen, 250..710, 40..100, gold) > 3000, "YOU WIN fehlt");
    gewonnen.pruefe(5, 5, (17, 17, 34), "Hintergrund nach dem Sieg");
    let _ = bild(4250);
    let aus = bild(4500);
    let rot = |f: (u8, u8, u8)| f.0 > 230 && (50..95).contains(&f.1) && (80..125).contains(&f.2);
    assert!(zaehle(&aus, 330..630, 45..95, rot) > 3000, "GAME OVER fehlt");
    let _ = bild(4750);

    // Die Bestenlisten liegen als Dateien da: eine Zeile pro Lauf, der gewonnene vor dem verlorenen.
    let normal = lies(&arbeit.join("roguewave_bestenlistn_normal.txt"));
    let zeilen: Vec<&str> = normal.lines().collect();
    assert_eq!(zeilen.len(), 2);
    assert!(zeilen[0].starts_with("lauf") && zeilen[0].contains(";25;") && zeilen[0].ends_with(";jo"), "{normal}");
    assert!(zeilen[1].contains(";26;") && zeilen[1].ends_with(";na"), "{normal}");
    let leicht = lies(&arbeit.join("roguewave_bestenlistn_easy.txt"));
    assert_eq!(leicht.lines().count(), 1);
    assert!(leicht.contains(";1;0;") && leicht.ends_with(";na\n"), "{leicht}");
}

#[test]
fn roguewave_spielt_sich() {
    // Das Spiel selbst, wie es jemand startet: ENTER, die erste Waffe nehmen,
    // herumlaufen, ausweichen, bei jedem Aufstieg die erste Verbesserung nehmen.
    // Eine halbe Minute nach Drehbuch.
    let arbeit = arbeitsordner("roguewave");
    let exe = arbeit.join("roguewave.exe");
    uebersetze(&wurzel().join("beispiele").join("roguewave").join("roguewave.oida"), &exe, &[]);
    let mut tasten = String::from("ENTER@5");
    // Große Runden: Wer stehen bleibt, wird überrannt.
    for runde in 0..3 {
        let a = 10 + runde * 800;
        tasten += &format!(",RECHTS@{}-{},S@{}-{},A@{}-{},AUFFE@{}-{}", a, a + 199, a + 200, a + 399, a + 400, a + 599, a + 600, a + 799);
        tasten += &format!(",LAA@{},LAA@{}", a + 300, a + 700);
    }
    for mal in 1..=30 {
        tasten += &format!(",1@{}", mal * 60);
    }
    let lauf = befehl(&exe, None)
        .env("OIDA_SOMEN", "7")
        .env("OIDA_FENSTER_BILDER", &arbeit)
        .env("OIDA_FENSTER_BILD_JEDES", "900")
        .env("OIDA_FENSTER_ENDE", "1800")
        .env("OIDA_FENSTER_TASTEN", &tasten)
        .env("OIDA_TEXTE_PRUEFEN", "1")
        .output()
        .unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
    assert_eq!(text(&lauf.stdout), "Wave 2 - Kills 23 - Level 1 - Zeit 00:28\n");
    let bild = Bild::lies(&arbeit.join("bild_1800.bmp"));
    assert_eq!((bild.breite, bild.hoehe), (960, 640));
    let leben = bild.farbe(18, 20);
    assert!(leben.0 > 200 && leben.2 < 110, "Lebensbalken: {leben:?}");
    // Die Spielfigur ist in der Nähe der Mitte zu sehen (die Kamera zieht etwas nach).
    let figur = zaehle(&bild, 380..580, 220..420, |f| f == (51, 204, 255));
    assert!(figur > 300, "von der Spielfigur sind nur {figur} Punkte da");
}

#[test]
fn fenster_kann_verlaeufe_leuchten_formen_und_bilder() {
    // Farbverläufe, additives Mischen, Leuchten, freie Formen, Ausschnitte, Bilder
    // aus einer Datei und selbst gezeichnete, Textbreite: einzelne Punkte nachgeschaut.
    let arbeit = arbeitsordner("fenster_mehr");
    let exe = arbeit.join("mehr.exe");
    uebersetze(&tests().join("fenster").join("mehr.oida"), &exe, &[]);
    fs::copy(tests().join("fenster").join("probe.png"), arbeit.join("probe.png")).unwrap();
    let lauf = befehl(&exe, None)
        .env("OIDA_FENSTER_BILDER", &arbeit)
        .env("OIDA_FENSTER_ENDE", "12")
        // Die Maus nach Drehbuch: hinstellen, zweimal klicken, am Rad drehen (drei Rasten hinunter, eine hinauf).
        .env("OIDA_FENSTER_TASTEN", "MAUS(100;50)@3,KLICK@4,MAUS(320.5;240)@6-9,KLICK@7-8,RADL_OBE@5-7,RADL_AUFFE@9")
        .env("OIDA_TEXTE_PRUEFEN", "1")
        .output()
        .unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    // Wie breit ein Text wird, hängt an der Schrift: Unter Windows ist es Segoe UI, unter Linux
    // die Schrift, die das System für "sans-serif" hergibt.
    let ausgabe = text(&lauf.stdout);
    let (erste, rest) = ausgabe.split_once('\n').unwrap();
    let worte: Vec<&str> = erste.split(' ').collect();
    assert_eq!((worte[0], worte[1], worte[3]), ("64", "64", "0.0"), "{erste}");
    let breite: f64 = worte[2].parse().unwrap();
    if cfg!(windows) {
        assert_eq!(breite, 127.0);
    } else {
        assert!((90.0..190.0).contains(&breite), "Textbreite: {breite}");
    }
    assert_eq!(
        rest,
        "Maus: 2 320.5 240.0 Radl: 2.0\ngladn: 48 48\ngibts_ned.png: De gibt's ned.\nka_büd.png: Des is ka Büd, des i lesn kaun.\n"
    );
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");

    let bild = Bild::lies(&arbeit.join("bild_002.bmp"));
    assert_eq!((bild.breite, bild.hoehe), (640, 480));
    let grund = (17, 17, 34);
    bild.pruefe(5, 5, grund, "Hintergrund");

    // Gerader Verlauf: links rot, rechts blau, in der Mitte beides halb
    let (l, m, r) = (bild.farbe(25, 50), bild.farbe(120, 50), bild.farbe(215, 50));
    assert!(l.0 > 230 && l.2 < 30, "links im Verlauf: {l:?}");
    assert!(r.2 > 230 && r.0 < 30, "rechts im Verlauf: {r:?}");
    assert!((100..160).contains(&m.0) && (100..160).contains(&m.2) && m.1 < 10, "Mitte vom Verlauf: {m:?}");
    // Runder Verlauf: innen weiß, auf halbem Weg halb durchsichtig, außen nichts mehr
    let (innen, halb) = (bild.farbe(320, 50), bild.farbe(340, 50));
    assert!(innen.0 > 235 && innen.1 > 235, "Mitte vom runden Verlauf: {innen:?}");
    assert!((90..185).contains(&halb.0), "halber Weg im runden Verlauf: {halb:?}");
    bild.pruefe(365, 50, grund, "außerhalb vom runden Verlauf");

    // Additiv gemischt: Rot und Grün zählen sich in der Mitte zu Gelb zusammen (und zum Hintergrund dazu).
    bild.pruefe(430, 50, (255, 17, 34), "nur Rot");
    bild.pruefe(500, 50, (17, 255, 34), "nur Grün");
    bild.pruefe(465, 50, (255, 255, 34), "Rot und Grün zusammen");

    // Leuchten: Um den weißen Kreis liegt ein bläulicher Schein, der nach außen schwächer wird.
    bild.pruefe(70, 170, (255, 255, 255), "leuchtender Kreis");
    let (nah, weit) = (bild.farbe(70, 143), bild.farbe(70, 132));
    assert!(nah.2 > 60 && nah.2 > nah.0 + 20, "Schein knapp über dem Kreis: {nah:?}");
    assert!(weit.2 < nah.2 && weit.2 > grund.2, "Schein weiter weg: {weit:?} nach {nah:?}");
    bild.pruefe(70, 105, grund, "kein Schein mehr");

    // Freie Form (ein Herz aus zwei Kurven), dreifach vergrößert
    bild.pruefe(360, 172, (255, 68, 102), "im Herz");
    bild.pruefe(360, 150, grund, "in der Kerbe über dem Herz");
    bild.pruefe(325, 190, grund, "neben der Spitze vom Herz");

    // Ausschnitte: Das gelbe Quadrat ist nur im Kreis da, das grüne nur im runden Rechteck.
    bild.pruefe(480, 170, (255, 238, 85), "im Kreis-Ausschnitt");
    bild.pruefe(445, 135, grund, "Ecke vom Quadrat, außerhalb vom Kreis");
    bild.pruefe(580, 170, (85, 255, 136), "im runden Ausschnitt");
    bild.pruefe(541, 141, grund, "runde Ecke vom Ausschnitt");
    bild.pruefe(533, 170, grund, "links vom Ausschnitt");

    // Das selbst gezeichnete Bild: in eigener Größe, doppelt so groß, und nur ein Stück davon
    let (rot, blau) = ((255, 68, 102), (51, 204, 255));
    bild.pruefe(30, 270, rot, "Bild: Quadrat");
    bild.pruefe(60, 300, blau, "Bild: Kreis");
    bild.pruefe(75, 265, grund, "Bild: durchsichtige Ecke");
    bild.pruefe(110, 270, rot, "großes Bild: Quadrat");
    bild.pruefe(180, 340, blau, "großes Bild: Kreis");
    bild.pruefe(254, 264, rot, "Stück vom Bild: Quadrat");
    bild.pruefe(290, 300, blau, "Stück vom Bild: Kreis");
    // Nur beim richtigen Stück (ab 20, 40 breit, doppelt vergrößert) reicht der Kreis bis hierher.
    bild.pruefe(326, 300, blau, "Stück vom Bild: rechter Rand vom Kreis");

    // Das Bild aus der Datei, mit seiner halb durchsichtigen Scheibe; daneben vergrößert mit harten Kanten
    bild.pruefe(365, 265, (255, 0, 0), "PNG: rot");
    bild.pruefe(390, 265, (0, 255, 0), "PNG: grün");
    bild.pruefe(365, 290, (0, 0, 255), "PNG: blau");
    let scheibe = bild.farbe(396, 296);
    assert!((120..155).contains(&scheibe.0) && (125..160).contains(&scheibe.2), "PNG: halb durchsichtig: {scheibe:?}");
    bild.pruefe(450, 270, (255, 0, 0), "PNG groß: rot");
    bild.pruefe(540, 270, (0, 255, 0), "PNG groß: grün");
    bild.pruefe(450, 360, (0, 0, 255), "PNG groß: blau");
    // Harte Kanten: Direkt an der Grenze zwischen Rot und Grün gibt es keine Mischfarbe.
    for x in 500..508 {
        let f = bild.farbe(x, 270);
        assert!(f == (255, 0, 0) || f == (0, 255, 0), "PNG groß bei x = {x}: {f:?}");
    }

    // Der Rahmen ist genau so breit wie der Text (unter Windows 127 Punkte): rechts davon ist
    // nichts mehr, und der Text selber bleibt im Rahmen.
    let rand = 20 + breite as usize;
    bild.pruefe(rand + 6, 434, grund, "rechts vom Textrahmen");
    let weiss = zaehle(&bild, 20..rand, 420..448, |f| f.0 > 200 && f.1 > 200 && f.2 > 200);
    assert!(weiss > 150, "vom Text im Rahmen sind nur {weiss} helle Punkte da");
    let draussen = zaehle(&bild, rand + 2..rand + 40, 420..448, |f| f.0 > 200 && f.1 > 200 && f.2 > 200);
    assert_eq!(draussen, 0, "der Text ragt rechts über den Rahmen hinaus");

    // Linien: gerade abgeschnitten, mit runden Enden, und danach wieder gerade.
    let gelb = (255, 238, 85);
    bild.pruefe(345, 440, gelb, "gerade Linie");
    bild.pruefe(336, 440, grund, "vor der geraden Linie");
    bild.pruefe(455, 440, gelb, "rundes Ende, links über die Linie hinaus");
    bild.pruefe(525, 440, gelb, "rundes Ende, rechts über die Linie hinaus");
    // (Je nach Kantenglättung färbt der Rand der Rundung den Punkt um einen Hauch.)
    let ecke = bild.farbe(454, 433);
    assert!(ecke.0 < 40 && ecke.1 < 40 && ecke.2 < 50, "das Ende ist rund, nicht eckig: {ecke:?}");
    bild.pruefe(556, 440, grund, "nach linien_rund(FOISCH) wieder gerade");
    bild.pruefe(580, 440, gelb, "die dritte Linie");
}

#[test]
fn musik_aus_einer_mp3_datei() {
    // Laden (nebenher), Länge, abspielen, wiederholen, ausblenden, und was schiefgehen kann.
    // (Unter Linux entpackt libmpg123 das MP3; die muss auf dem Rechner sein, auf dem getestet wird.)
    let arbeit = arbeitsordner("musik");
    let exe = arbeit.join("musik.exe");
    let quelle = tests().join("fenster").join("musik.oida");
    uebersetze(&quelle, &exe, &[]);
    fs::copy(tests().join("fenster").join("ton.mp3"), arbeit.join("ton.mp3")).unwrap();
    // Dazu eine WAV-Datei: eine halbe Sekunde, ein Kanal, 22050 Werte in der Sekunde, 16 Bit.
    let werte: Vec<i16> = (0..11025).map(|i| ((i as f64 * 0.125).sin() * 12000.0) as i16).collect();
    let mut wav: Vec<u8> = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + werte.len() as u32 * 2).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    for teil in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec()] {
        wav.extend_from_slice(&teil);
    }
    for teil in [22050u32.to_le_bytes().to_vec(), 44100u32.to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec(), 16u16.to_le_bytes().to_vec()] {
        wav.extend_from_slice(&teil);
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(werte.len() as u32 * 2).to_le_bytes());
    wav.extend(werte.iter().flat_map(|w| w.to_le_bytes()));
    fs::write(arbeit.join("ton.wav"), wav).unwrap();
    let lauf = befehl(&exe, None).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")));
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
}

/// `oida test` im Ordner `tests/testlauf` (oder einem darunter), mit Speicherprüfung.
fn oida_test(ordner: &str, argumente: &[&str]) -> Output {
    let wo = if ordner.is_empty() { tests().join("testlauf") } else { tests().join("testlauf").join(ordner) };
    oida().arg("test").args(argumente).current_dir(wo).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap()
}

#[test]
fn oida_test_laesst_die_tests_laufen_und_meldet_was_nicht_stimmt() {
    // Eine Datei mit allem: Tests, die passen, und jede Art zu scheitern (eine Erwartung mit
    // beiden Werten, ein FEHLA, ein Abbruch mitten im Test: Danach laufen die übrigen weiter).
    let lauf = oida_test("", &["rechnen.oida"]);
    assert_eq!(lauf.status.code(), Some(1));
    assert_eq!(text(&lauf.stdout), lies(&tests().join("testlauf").join("rechnen.erwartet")));
    // Der Abbruch meldet sich wie in jedem Programm; nach dem zweiten Start ist am Ende nichts übrig.
    assert_eq!(text(&lauf.stderr), lies(&tests().join("testlauf").join("rechnen.fehler")));

    // Alles passt: Code 0. Das Hauptprogramm läuft dabei nicht, und der Test aus der Datei,
    // die mit BRAUCH dazukommt, auch nicht (der würde scheitern).
    let lauf = oida_test("", &["passt.oida"]);
    assert_eq!(lauf.status.code(), Some(0), "{}", text(&lauf.stderr));
    assert_eq!(
        text(&lauf.stdout),
        "passt.oida:\n  passt   vierfoch aus da aundan Datei\n  passt   achtfoch, GHEIM in dera Datei\nOlle 2 Tests passn.\n"
    );
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");

    // Mehrere Dateien: Jede für sich, am Ende zusammengezählt.
    let lauf = oida_test("", &["passt.oida", "hüf.oida"]);
    assert_eq!(lauf.status.code(), Some(1));
    assert_eq!(
        text(&lauf.stdout),
        "passt.oida:\n  passt   vierfoch aus da aundan Datei\n  passt   achtfoch, GHEIM in dera Datei\n\
         hüf.oida:\n  FOISCH  der scheitert mit Obsicht (Zeile 12)\n          erwoat: vierfoch(2) == 9\n          woa:    8 == 9\n\
         2 von 3 Tests passn.\n"
    );

    // Ohne Datei: alle im Ordner und darunter, in denen ein Test steht. Geholte Pakete und was
    // beim Bauen entsteht, bleiben aus (dort stünden zwei Tests, die scheitern).
    let lauf = oida_test("olle", &[]);
    assert_eq!(lauf.status.code(), Some(1));
    assert_eq!(
        text(&lauf.stdout),
        "a.oida:\n  passt   ans und ans\n\
         drunta/b.oida:\n  passt   zwa moi zwa\n  FOISCH  zwa moi drei (Zeile 6)\n          erwoat: 2 * 3 == 7\n          woa:    6 == 7\n\
         2 von 3 Tests passn.\n"
    );
    let lauf = oida_test("olle/pakete", &[]);
    assert_eq!(lauf.status.code(), Some(1), "ausdrücklich dort gestartet, laufen sie schon");
    assert!(text(&lauf.stdout).contains("  FOISCH  fremda Test, der scheitern tät"), "{}", text(&lauf.stdout));

    // Ein Fehler beim Übersetzen: die Meldung wie sonst, Code 1, kein Test läuft.
    let lauf = oida_test("", &["kaputt.oida", "passt.oida"]);
    assert_eq!(lauf.status.code(), Some(1));
    assert!(text(&lauf.stderr).contains("kaputt.oida:2:14: A ZOI + a KETTN? Des geht si ned aus."), "{}", text(&lauf.stderr));
    assert!(text(&lauf.stderr).contains("Na, des wird nix: 1 Fehler."), "{}", text(&lauf.stderr));
    // Die andere Datei läuft trotzdem; dass alles passt, heißt es dann aber nicht.
    assert!(text(&lauf.stdout).ends_with("  passt   achtfoch, GHEIM in dera Datei\nOlle 2 Tests passn.\n"), "{}", text(&lauf.stdout));

    // Keine Tests: Das ist kein Fehler.
    let lauf = oida_test("", &["ohne.oida"]);
    assert_eq!(lauf.status.code(), Some(0));
    assert_eq!(text(&lauf.stdout), "ohne.oida:\n  (do steht ka TESTFOI drin)\nKane Tests gloffn.\n");
    let lauf = oida_test("olle/drunta/..", &["ohne.oida"]);
    assert_eq!(lauf.status.code(), Some(0));

    // Was es nicht gibt.
    let lauf = oida_test("", &["gibtsned.oida"]);
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).starts_with("Heast! I kaun gibtsned.oida ned lesn:"), "{}", text(&lauf.stderr));
    let lauf = oida_test("", &["--schnö"]);
    assert_eq!(lauf.status.code(), Some(2));
    assert_eq!(text(&lauf.stderr), "Heast! De Option --schnö kenn i bei 'test' ned. Es gibt: --woerterbuch <datei>.\n");

    // Das Beispiel aus der Sammlung: Seine Tests passen alle (auch der, der 3999 Zahlen hin und zurück rechnet).
    let lauf = oida().arg("test").arg("beispiele/römisch.oida").current_dir(wurzel()).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
    assert_eq!(lauf.status.code(), Some(0), "{}{}", text(&lauf.stdout), text(&lauf.stderr));
    assert!(text(&lauf.stdout).ends_with("  passt   wos ned geht, gibt an FEHLA\nOlle 4 Tests passn.\n"), "{}", text(&lauf.stdout));
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
}

#[test]
fn im_gewoehnlichen_programm_laufen_die_tests_nicht() {
    // Dieselbe Datei gewöhnlich übersetzt: Das Hauptprogramm läuft, von den Tests ist nichts zu sehen.
    let arbeit = arbeitsordner("testlauf");
    let exe = arbeit.join("rechnen.exe");
    // (Ohne Optimierung: Da räumt auch clang nichts weg, was nur zufällig niemand braucht.)
    uebersetze(&tests().join("testlauf").join("rechnen.oida"), &exe, &["--ohne-optimierung"]);
    let lauf = befehl(&exe, None).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
    assert_eq!(lauf.status.code(), Some(0));
    assert_eq!(text(&lauf.stdout), "des Hauptprogramm rennt beim Testn ned\n");
    assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n");
    // Im Programm selbst steckt von den Tests nichts: nicht einmal ihre Namen.
    let bytes = fs::read(&exe).unwrap();
    let drin = |gesucht: &str| bytes.windows(gesucht.len()).any(|fenster| fenster == gesucht.as_bytes());
    assert!(drin("des Hauptprogramm rennt beim Testn ned"));
    assert!(!drin("Summe von drei Zoin") && !drin("erwoat: schnitt"), "die Tests stecken im fertigen Programm");
}

// ------------------------------------------------------------ Debugger (--debug)

/// Mit `--debug` übersetzt, tut jedes Programm genau dasselbe wie sonst und gibt auch alles
/// wieder frei. Das prüft nebenbei, dass clang die Angaben für den Debugger zu jedem Stück der
/// Sprache annimmt (fehlt bei einem Aufruf die Zeile, lehnt es das ganze Programm ab).
#[test]
fn mit_debug_laufen_alle_programme_wie_sonst() {
    let arbeit = arbeitsordner("debug-programme");
    let mut quellen = oida_dateien(&wurzel().join("beispiele"));
    quellen.extend(oida_dateien(&tests().join("programme")));
    for quelle in quellen {
        let exe = arbeit.join(format!("{}.exe", name(&quelle)));
        uebersetze(&quelle, &exe, &["--debug"]);
        let lauf = befehl(&exe, Some(&quelle)).env("OIDA_TEXTE_PRUEFEN", "1").output().unwrap();
        assert!(lauf.status.success(), "{}:\n{}", quelle.display(), text(&lauf.stderr));
        assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")), "{}", quelle.display());
        assert_eq!(text(&lauf.stderr), "OIDA: 0 Texte, Listen und Objekte übrig\n", "{}", quelle.display());
    }
    // Auch die Programme, die mit einer Meldung aufhören: Ohne Debugger hält sie nichts an.
    for quelle in oida_dateien(&tests().join("laufzeitfehler")) {
        let exe = arbeit.join(format!("{}.exe", name(&quelle)));
        uebersetze(&quelle, &exe, &["--debug"]);
        let lauf = befehl(&exe, Some(&quelle)).output().unwrap();
        assert_eq!(lauf.status.code(), Some(1), "{}", quelle.display());
        assert_eq!(text(&lauf.stdout), lies(&quelle.with_extension("erwartet")), "{}", quelle.display());
        assert_eq!(text(&lauf.stderr), lies(&quelle.with_extension("fehler")), "{}", quelle.display());
    }
}

/// Was der Debugger braucht, steckt nur mit `--debug` im Programm.
#[test]
fn nur_mit_debug_stehen_zeilen_und_namen_im_programm() {
    let arbeit = arbeitsordner("debug-inhalt");
    let quelle = arbeit.join("schau.oida");
    fs::copy(tests().join("debug").join("schau.oida"), &quelle).unwrap();
    let drin = |exe: &Path, gesucht: &str| {
        let bytes = fs::read(exe).unwrap();
        bytes.windows(gesucht.len()).any(|fenster| fenster == gesucht.as_bytes())
    };
    let gewoehnlich = arbeit.join("gewoehnlich.exe");
    uebersetze(&quelle, &gewoehnlich, &["--ohne-optimierung"]);
    // Mit --debug, und nur mit dem Namen der Datei aufgerufen (so wie man es im Terminal tippt).
    let debug = arbeit.join("debug.exe");
    let lauf = oida().current_dir(&arbeit).args(["schau.oida", "--debug", "--ir", "-o", "debug.exe"]).output().unwrap();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    for gesucht in ["schau.oida", "Hauptprogramm", "bis_wohin", "LISTN VON Punkt", "oida_auf oida_text"] {
        assert!(drin(&debug, gesucht), "mit --debug fehlt im Programm: {gesucht}");
        assert!(!drin(&gewoehnlich, gesucht), "ohne --debug steht im Programm: {gesucht}");
    }
    // Im IR: jede Funktion des Programms, aber keine aus der Bibliothek (dort hält der Debugger nicht).
    let ir = lies(&quelle.with_extension("ll"));
    for name in ["Hauptprogramm", "teil", "z\\C3\\B6h", "Viech.sog", "FUNKTIAUN aus Zeile 72"] {
        assert_eq!(ir.matches(&format!("!DISubprogram(name: \"{name}\"")).count(), 1, "{name}");
    }
    assert!(!ir.contains("!DISubprogram(name: \"summe\""), "eine Funktion der Bibliothek hat Angaben für den Debugger");
    assert!(ir.contains("!DILocalVariable(name: \"bis_wohin\", arg: 1,"));
    assert!(ir.contains("!DILocalVariable(name: \"quadrat\","));
    // Der Ordner der Datei steht ganz ausgeschrieben da: So findet der Debugger sie von überall.
    let ordner = fs::canonicalize(&arbeit).unwrap();
    let ordner = ordner.to_string_lossy().trim_start_matches("\\\\?\\").replace('\\', "\\5C");
    assert!(ir.contains(&format!("!DIFile(filename: \"schau.oida\", directory: \"{ordner}\")")), "{ordner}");
}

/// `oida --debugger` sagt, wo `lldb-dap` liegt; `OIDA_LLDB_DAP` geht vor allem anderen.
#[test]
fn oida_sagt_wo_der_debugger_liegt() {
    let arbeit = arbeitsordner("debugger-finden");
    let irgendwas = arbeit.join("mei-lldb-dap");
    fs::write(&irgendwas, "").unwrap();
    let lauf = oida().arg("--debugger").env("OIDA_LLDB_DAP", &irgendwas).output().unwrap();
    assert_eq!(lauf.status.code(), Some(0), "{}", text(&lauf.stderr));
    assert_eq!(text(&lauf.stdout).trim_end(), irgendwas.display().to_string());
    let lauf = oida().arg("--debugger").env("OIDA_LLDB_DAP", arbeit.join("gibtsned")).output().unwrap();
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).starts_with("Heast! OIDA_LLDB_DAP zagt auf "), "{}", text(&lauf.stderr));
    assert!(text(&lauf.stderr).trim_end().ends_with("gibtsned, oba do is nix."), "{}", text(&lauf.stderr));
    // Ohne Debugger am Rechner: eine Meldung, die sagt, woher man ihn bekommt.
    let lauf = oida().arg("--debugger").env_remove("OIDA_LLDB_DAP").env("OIDA_CLANG", &irgendwas).env("PATH", &arbeit).output().unwrap();
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).starts_with("Heast! I find kan Debugger (lldb-dap"), "{}", text(&lauf.stderr));
}

/// Das Programm `lldb` zum Debugger, den `oida --debugger` findet (liegt daneben).
fn lldb() -> Option<PathBuf> {
    let lauf = oida().arg("--debugger").output().unwrap();
    if !lauf.status.success() {
        return None;
    }
    let dap = PathBuf::from(text(&lauf.stdout).trim_end());
    let name = dap.file_name()?.to_string_lossy().replace("lldb-dap", "lldb");
    Some(dap.with_file_name(name)).filter(|pfad| pfad.is_file())
}

/// Lässt `lldb` ein Programm mit diesen Befehlen durchgehen und gibt zurück, was es dabei
/// schreibt. Selten (einmal in rund hundert Läufen beobachtet) bleibt lldb unter Windows mitten
/// im Lauf hängen; dann wird es nach einer Minute beendet und der Lauf wiederholt, damit die
/// Tests nie stehen bleiben. Hängt es dreimal hintereinander, ist das ein Fehler.
fn lldb_lauf(lldb: &Path, befehle: &[String], exe: &Path, arbeit: &Path) -> String {
    use std::io::Read;
    for _ in 0..3 {
        let mut befehl = Command::new(lldb);
        for b in befehle {
            befehl.arg("-o").arg(b);
        }
        let mut kind = befehl
            .arg(exe)
            .current_dir(arbeit)
            .env("OIDA_SOMEN", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{}: {e}", lldb.display()));
        // Beide Ausgaben nebenher lesen, sonst bleibt lldb stehen, sobald eine Leitung voll ist.
        let mut aus = kind.stdout.take().unwrap();
        let mut fehler = kind.stderr.take().unwrap();
        let leser = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = aus.read_to_end(&mut bytes);
            bytes
        });
        let fehler_leser = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = fehler.read_to_end(&mut bytes);
            bytes
        });
        let ende = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let fertig = loop {
            if kind.try_wait().unwrap().is_some() {
                break true;
            }
            if std::time::Instant::now() > ende {
                // Mit dem Debugger endet auch das Programm, das er gestartet hat.
                let _ = kind.kill();
                let _ = kind.wait();
                break false;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let ausgabe = String::from_utf8_lossy(&leser.join().unwrap()).replace("\r\n", "\n");
        let _ = fehler_leser.join();
        if fertig {
            return ausgabe;
        }
        eprintln!("lldb ist hängen geblieben, noch ein Versuch. Bis dahin:\n{ausgabe}");
    }
    panic!("lldb ist dreimal hintereinander hängen geblieben");
}

/// Ein Programm im echten Debugger: Er hält an den Zeilen des Programms, kennt die Funktionen
/// beim Namen und zeigt die Variablen so, wie `SCHREIB` sie ausgibt (dafür sorgt
/// `vscode/oida_lldb.py`). Am Ende greift das Programm neben eine Liste: Auch dort hält er an.
///
/// Unter Windows ist `lldb` bei llvm-mingw dabei. Wo es keines gibt, fällt der Test aus.
#[test]
fn debugger_haelt_an_und_zeigt_die_variablen() {
    let Some(lldb) = lldb() else {
        assert!(!cfg!(windows), "kein lldb gefunden (bei llvm-mingw liegt es neben clang)");
        eprintln!("ausgelassen: auf diesem Rechner gibt es kein lldb");
        return;
    };
    let arbeit = arbeitsordner("debugger");
    let quelle = arbeit.join("schau.oida");
    fs::copy(tests().join("debug").join("schau.oida"), &quelle).unwrap();
    let exe = arbeit.join("schau.exe");
    uebersetze(&quelle, &exe, &["--debug"]);
    let formen = wurzel().join("vscode").join("oida_lldb.py");
    let befehle = [
        format!("command script import \"{}\"", formen.display().to_string().replace('\\', "/")),
        "breakpoint set -f schau.oida -l 23".to_string(),         // in der Methode Viech.sog
        "breakpoint set -o true -f schau.oida -l 43".to_string(), // in der Schleife von zöh, nur einmal
        "breakpoint set -f schau.oida -l 45".to_string(),         // nach der Schleife
        "breakpoint set -f schau.oida -l 75".to_string(),         // im Hauptprogramm, wenn alles angelegt ist
        "run".to_string(),
        "frame variable".to_string(),
        "continue".to_string(),
        "frame variable".to_string(),
        "thread step-over".to_string(),
        "frame variable".to_string(), // wieder am Kopf der Schleife: quadrat gilt nur in ihrem Rumpf
        "continue".to_string(),
        "frame variable".to_string(), // i und quadrat gibt es nach der Schleife nicht mehr
        "continue".to_string(),
        "frame variable".to_string(),
        "frame variable v.nam h.nam h.brav zoin[2] punkte[1].nam p.f vz.wert schlecht.fehla".to_string(), // hinein
        "breakpoint set -f schau.oida -l 72".to_string(), // die Funktion ohne Namen
        "continue".to_string(),
        "frame variable".to_string(),
        "thread step-out".to_string(),
        "continue".to_string(), // bis zum Griff neben die Liste
        "thread backtrace".to_string(),
        "continue".to_string(),
    ];
    let ausgabe = lldb_lauf(&lldb, &befehle, &exe, &arbeit);

    // Aus dem, was lldb schreibt, bleibt, was nicht von Lauf zu Lauf anders ist: wo es anhält
    // (ohne Adressen), die Variablen und das Ende.
    let mut gesehen = String::new();
    for zeile in ausgabe.lines() {
        let z = zeile.trim_start_matches(['*', ' ']);
        if let Some(grund) = z.strip_prefix("thread #1, stop reason = ") {
            // Unter Windows eine "Exception", unter Linux ein Signal: der Befehl aus oida_debug_abbruch.
            let grund = if grund.starts_with("Exception 0x80000003") || grund.starts_with("signal SIGTRAP") { "Laufzeitfehler" } else { grund };
            gesehen += &format!("halt: {grund}\n");
        } else if z.starts_with("frame #") && z.contains(".oida:") {
            gesehen += &format!("  wo: {}\n", z.split_once('`').map_or(z, |(_, hinten)| hinten));
        } else if zeile.starts_with('(') && !zeile.starts_with("(lldb)") {
            // Eine Funktion als Wert ist eine Adresse; die ist jedes Mal eine andere.
            let wert = match zeile.split_once(" = 0x") {
                Some((vorne, _)) => format!("{vorne} = 0x..."),
                None => zeile.to_string(),
            };
            gesehen += &format!("{wert}\n");
        } else if let Some(ende) = z.strip_prefix("Process ").and_then(|rest| rest.split_once(" exited with status = ")) {
            gesehen += &format!("ende: {}\n", ende.1.split(' ').next().unwrap_or(""));
        }
    }
    let erwartet = lies(&tests().join("debug").join("schau.erwartet"));
    assert_eq!(gesehen, erwartet, "\n--- gesehen ---\n{gesehen}\n--- alles von lldb ---\n{ausgabe}");
}

/// Auch eine Funktion, die `NEBNBEI` in einem eigenen Thread läuft, hält an ihrem Haltepunkt.
#[test]
fn debugger_haelt_auch_in_einem_thread() {
    let Some(lldb) = lldb() else {
        assert!(!cfg!(windows), "kein lldb gefunden (bei llvm-mingw liegt es neben clang)");
        eprintln!("ausgelassen: auf diesem Rechner gibt es kein lldb");
        return;
    };
    let arbeit = arbeitsordner("debugger-thread");
    let quelle = arbeit.join("faden.oida");
    fs::write(
        &quelle,
        "BRAUCH nebnbei OIDA\n\
         FUNKTIAUN rechne(von_wo ZOI, bis_wo ZOI) GIBT ZRUCK ZOI\n    \
             SOG AU gsamt = von_wo + bis_wo OIDA\n    \
             GIB ZRUCK gsamt OIDA\n\
         PASST SCHO\n\
         SOG AU a = NEBNBEI rechne(1, 100) OIDA\n\
         SOG AU ergebnis = WOAT AUF a OIDA\n\
         SCHREIB(ergebnis) OIDA\n",
    )
    .unwrap();
    let exe = arbeit.join("faden.exe");
    uebersetze(&quelle, &exe, &["--debug"]);
    let befehle = ["breakpoint set -f faden.oida -l 4", "run", "frame variable", "continue"].map(String::from);
    let ausgabe = lldb_lauf(&lldb, &befehle, &exe, &arbeit);
    // Nicht im ersten Thread (dort wartet das Hauptprogramm), und mit den Werten, die mitgegeben wurden.
    let halt = ausgabe.lines().find(|z| z.contains("stop reason = breakpoint")).unwrap_or_else(|| panic!("hält nicht an:\n{ausgabe}"));
    assert!(!halt.contains("thread #1,"), "{halt}");
    assert!(ausgabe.contains("`rechne(von_wo=1, bis_wo=100) at faden.oida:4"), "{ausgabe}");
    assert!(ausgabe.contains("(ZOI) gsamt = 101"), "{ausgabe}");
    assert!(ausgabe.contains("exited with status = 0"), "{ausgabe}");
}

// ------------------------------------------------------- für den Editor (Schritt 20)

/// `oida --editor` sagt zu einem Namen aus einer dazugeholten Datei, in welcher Datei und an
/// welcher Stelle er angelegt ist (dorthin springt der Editor); `oida --bibliothek` gibt den
/// Text eines Teils der Bibliothek aus.
#[test]
fn editor_erfaehrt_wo_etwas_aus_einer_anderen_datei_angelegt_ist() {
    use std::io::Write;
    let arbeit = arbeitsordner("editor-orte");
    fs::create_dir_all(arbeit.join("drunta")).unwrap();
    let teil = arbeit.join("drunta").join("teil.oida");
    fs::write(&teil, "# a Kommentar\nFUNKTIAUN hüf(a ZOI) GIBT ZRUCK ZOI\n    GIB ZRUCK a + 1 OIDA\nPASST SCHO\n").unwrap();
    let haupt = "BRAUCH \"drunta/teil.oida\" OIDA\nSCHREIB(hüf(1)) OIDA\n";
    let mut kind = oida()
        .args(["--editor", "haupt.oida"])
        .current_dir(&arbeit)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    kind.stdin.take().unwrap().write_all(haupt.as_bytes()).unwrap();
    let antwort = text(&kind.wait_with_output().unwrap().stdout);
    let anfang = antwort.find("{\"name\":\"hüf\",\"art\":\"funktion\"").unwrap_or_else(|| panic!("{antwort}"));
    let eintrag = &antwort[anfang..anfang + antwort[anfang..].find('}').unwrap() + 1];
    // Die Datei steht ganz ausgeschrieben da, egal von wo der Compiler aufgerufen wurde.
    let datei = eintrag.split("\"datei\":\"").nth(1).unwrap().trim_end_matches("\"}").replace("\\\\", "\\");
    assert!(Path::new(&datei).is_absolute(), "{eintrag}");
    assert_eq!(fs::canonicalize(&datei).unwrap(), fs::canonicalize(&teil).unwrap());
    assert!(eintrag.contains("\"zeile\":1,\"spalte\":10,"), "{eintrag}");

    let lauf = oida().args(["--bibliothek", "listen"]).output().unwrap();
    assert_eq!(lauf.status.code(), Some(0));
    assert!(text(&lauf.stdout).contains("\nFUNKTIAUN summe("), "{}", text(&lauf.stdout));
    let lauf = oida().args(["--bibliothek", "gibtsned"]).output().unwrap();
    assert_eq!(lauf.status.code(), Some(2));
    assert!(text(&lauf.stderr).starts_with("Heast! An Teil \"gibtsned\" hot de Bibliothek ned. Es gibt: listen, "), "{}", text(&lauf.stderr));
}

// ------------------------------------------------------ Datum und Uhrzeit (Schritt 21)

/// Fragt das System, was es zu einer Zeit sagt: unter Windows PowerShell, sonst `date`.
/// Zurück kommt: (jetzt als "JJJJ-MM-TT hh:mm", Versatz am 15.1.2026 in Minuten, Versatz am
/// 15.7.2026 um 12 Uhr, Unix-Zeit des 15.7.2026 um 12 Uhr hier).
fn frag_das_system() -> (String, i64, i64, i64) {
    let zeilen = if cfg!(windows) {
        let skript = "Get-Date -Format 'yyyy-MM-dd HH:mm'; \
            [int][TimeZoneInfo]::Local.GetUtcOffset([datetime]'2026-01-15T00:00:00').TotalMinutes; \
            [int][TimeZoneInfo]::Local.GetUtcOffset([datetime]'2026-07-15T12:00:00').TotalMinutes; \
            [DateTimeOffset]::new([datetime]'2026-07-15T12:00:00').ToUnixTimeSeconds()";
        let lauf = Command::new("powershell.exe").args(["-NoProfile", "-Command", skript]).output().unwrap();
        text(&lauf.stdout)
    } else {
        let skript = "date '+%Y-%m-%d %H:%M'; date -d '2026-01-15 00:00' +%z; date -d '2026-07-15 12:00' +%z; date -d '2026-07-15 12:00' +%s";
        let lauf = Command::new("sh").args(["-c", skript]).output().unwrap();
        text(&lauf.stdout)
    };
    let zeilen: Vec<&str> = zeilen.lines().map(str::trim).collect();
    assert_eq!(zeilen.len(), 4, "{zeilen:?}");
    // Windows sagt "60", date sagt "+0100".
    let minuten = |z: &str| -> i64 {
        match z.strip_prefix(['+', '-']).filter(|rest| rest.len() == 4 && !cfg!(windows)) {
            Some(rest) => {
                let m = rest[..2].parse::<i64>().unwrap() * 60 + rest[2..].parse::<i64>().unwrap();
                if z.starts_with('-') { -m } else { m }
            }
            None => z.parse().unwrap(),
        }
    };
    (zeilen[0].to_string(), minuten(zeilen[1]), minuten(zeilen[2]), zeilen[3].parse().unwrap())
}

/// Ohne die feste Uhr der Tests: `jetzt()` ist die Uhr des Rechners, und die Zeitzone samt
/// Sommerzeit kommt vom System. Verglichen wird mit dem, was das System selbst sagt.
#[test]
fn zeit_kommt_von_der_uhr_des_rechners() {
    let arbeit = arbeitsordner("zeit-echt");
    let quelle = arbeit.join("uhr.oida");
    fs::write(
        &quelle,
        "BRAUCH zeit OIDA\n\
         SCHREIB(zeit_text(jetzt(), \"JJJJ-MM-TT hh:mm\")) OIDA\n\
         SOG AU summa = Zeit(2026, 7, 15, 12, 0, 0, 0) OIDA\n\
         SCHREIB(utc_vasotz(datum(2026, 1, 15)), utc_vasotz(summa), unix_zeit(summa)) OIDA\n\
         SCHREIB(zeit_aus_unix(unix_zeit(summa)) == summa, millis_zwischn(jetzt_utc(), jetzt()) / 60000 == utc_vasotz(jetzt())) OIDA\n",
    )
    .unwrap();
    let exe = arbeit.join("uhr.exe");
    uebersetze(&quelle, &exe, &[]);
    let davor = frag_das_system();
    let lauf = Command::new(&exe).env_remove("OIDA_ZEIT_JETZT").env_remove("OIDA_ZEIT_VERSATZ").output().unwrap();
    let danach = frag_das_system();
    assert!(lauf.status.success(), "{}", text(&lauf.stderr));
    let ausgabe = text(&lauf.stdout);
    let zeilen: Vec<&str> = ausgabe.lines().collect();
    assert_eq!(zeilen.len(), 3, "{ausgabe}");
    // Die Minute kann gerade umgesprungen sein: Es zählt die davor oder die danach.
    assert!(zeilen[0] == davor.0 || zeilen[0] == danach.0, "OIDA sagt {}, das System {} bis {}", zeilen[0], davor.0, danach.0);
    assert_eq!(zeilen[1], format!("{} {} {}", davor.1, davor.2, davor.3), "Zeitzone und Sommerzeit");
    assert_eq!(zeilen[2], "WOAHR WOAHR");

    // Die Stoppuhr misst wirklich: Wer 300 Millisekunden schläft, hat danach mindestens so viel mehr.
    let quelle = arbeit.join("stopp.oida");
    fs::write(
        &quelle,
        "BRAUCH zeit OIDA\nBRAUCH nebnbei OIDA\nSOG AU a = stoppuhr() OIDA\nschlof(300) OIDA\nSOG AU dauer = stoppuhr() - a OIDA\n\
         SCHREIB(dauer >= 300, dauer < 3000) OIDA\n",
    )
    .unwrap();
    let exe = arbeit.join("stopp.exe");
    uebersetze(&quelle, &exe, &[]);
    assert_eq!(text(&starte(&exe).stdout), "WOAHR WOAHR\n");
}
