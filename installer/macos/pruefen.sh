#!/bin/sh
# OIDA auf einem Mac bauen und prüfen. OIDA ist ohne Mac für macOS gebaut worden: Dieses Skript
# sagt, ob es wirklich geht. Im Projektordner starten:
#
#     sh installer/macos/pruefen.sh
#
# Gebraucht werden Rust (https://rustup.rs) und clang (xcode-select --install). Was herauskommt,
# steht am Ende und in installer/macos/bericht.txt; den Bericht bitte zurückschicken.

cd "$(dirname "$0")/../.." || exit 1
BERICHT="installer/macos/bericht.txt"
ARBEIT="${TMPDIR:-/tmp}/oida-macos-pruefen"
rm -rf "$ARBEIT"
mkdir -p "$ARBEIT"
: > "$BERICHT"

sag() {
    echo "$@"
    echo "$@" >> "$BERICHT"
}

sag "OIDA auf macOS: $(sw_vers -productVersion 2>/dev/null) ($(uname -m)), $(date)"
sag "rustc: $(rustc --version 2>&1)"
sag "clang: $(clang --version 2>&1 | head -1)"
sag ""

sag "== Bauen (cargo build --release)"
if ! cargo build --release >> "$BERICHT" 2>&1; then
    sag "FEHLER: Bauen geht nicht. Die Meldungen stehen in $BERICHT."
    exit 1
fi
OIDA="$(pwd)/target/release/oida"
sag "gebaut: $OIDA"
sag ""

gut=0
schlecht=0
pruef() {
    # pruef <name> <quelle> [erwartet]
    name="$1"
    quelle="$2"
    erwartet="$3"
    if ! "$OIDA" "$quelle" -o "$ARBEIT/$name" > "$ARBEIT/$name.uebersetzen" 2>&1; then
        sag "SCHLECHT  $name: lässt sich nicht übersetzen"
        sed 's/^/          /' "$ARBEIT/$name.uebersetzen" | head -20 >> "$BERICHT"
        schlecht=$((schlecht + 1))
        return
    fi
    case "$quelle" in
        /*) eingabe="${quelle%.oida}.eingabe" ;;
        *) eingabe="$(pwd)/${quelle%.oida}.eingabe" ;;
    esac
    [ -f "$eingabe" ] || eingabe=/dev/null
    (cd "$ARBEIT" && OIDA_SOMEN=1 OIDA_ZEIT_JETZT=1795900503250 OIDA_ZEIT_VERSATZ=60 OIDA_TEXTE_PRUEFEN=1 "./$name" < "$eingabe" > "$name.aus" 2> "$name.fehla")
    if [ -n "$erwartet" ] && ! cmp -s "$ARBEIT/$name.aus" "$erwartet"; then
        sag "SCHLECHT  $name: gibt etwas anderes aus"
        diff "$erwartet" "$ARBEIT/$name.aus" | head -20 | sed 's/^/          /' >> "$BERICHT"
        schlecht=$((schlecht + 1))
        return
    fi
    if ! grep -q "0 Texte, Listen und Objekte übrig" "$ARBEIT/$name.fehla"; then
        sag "SCHLECHT  $name: lässt Speicher übrig oder stürzt ab"
        head -20 "$ARBEIT/$name.fehla" | sed 's/^/          /' >> "$BERICHT"
        schlecht=$((schlecht + 1))
        return
    fi
    sag "gut      $name"
    gut=$((gut + 1))
}

sag "== Beispiele und Testprogramme"
for quelle in beispiele/*.oida uebersetzer/tests/programme/*.oida einfuehrung/*.oida einfuehrung/loesungen/*.oida; do
    erwartet="${quelle%.oida}.erwartet"
    [ -f "$erwartet" ] || continue
    # Fenster und Ton gibt es auf macOS noch nicht.
    grep -qiE "BRAUCH (fensta|ton|knepf) OIDA" "$quelle" && continue
    name="$(echo "$quelle" | tr '/' '_' | sed 's/\.oida$//')"
    pruef "$name" "$quelle" "$erwartet"
done
sag ""

sag "== Englische Wörter (.eoida)"
mkdir -p "$ARBEIT/englisch"
cp uebersetzer/tests/englisch/* "$ARBEIT/englisch/"
pruef englisch_haupt "$ARBEIT/englisch/haupt.eoida" uebersetzer/tests/englisch/haupt.erwartet
sag ""

sag "== Datenbank, Netz, Fenster"
cat > "$ARBEIT/db.oida" <<'EOF'
BRAUCH datnbank OIDA
FUNKTIAUN probe() GIBT ZRUCK ZOI ODA FEHLA
    SOG AU db = PROBIER Datnbank.im_speicha() OIDA
    PROBIER db.fiahr_aus("CREATE TABLE t (x INTEGER)") OIDA
    PROBIER db.fiahr_aus("INSERT INTO t VALUES (41)") OIDA
    SOG AU x = PROBIER db.frog_zoi("SELECT x + 1 FROM t") OIDA
    db.zua() OIDA
    GIB ZRUCK x OIDA
PASST SCHO
PROBIER x = probe()
    SCHREIB(x) OIDA
WONNS SCHIEFGEHT f
    SCHREIB("Datnbank:", f.meldung) OIDA
PASST SCHO
EOF
printf '42\n' > "$ARBEIT/db.erwartet"
pruef datnbank "$ARBEIT/db.oida" "$ARBEIT/db.erwartet"
cat > "$ARBEIT/https.oida" <<'EOF'
BRAUCH netz OIDA
PROBIER a = hol("https://example.com/")
    SCHREIB(a.code) OIDA
WONNS SCHIEFGEHT f
    SCHREIB("HTTPS:", f.meldung) OIDA
PASST SCHO
EOF
pruef https "$ARBEIT/https.oida"
sag "          (Ausgabe: $(cat "$ARBEIT/https.aus" 2>/dev/null); 200 heißt, HTTPS geht)"
cat > "$ARBEIT/fensta.oida" <<'EOF'
BRAUCH fensta OIDA
fensta_auf("Probe", 200, 100) OIDA
EOF
"$OIDA" "$ARBEIT/fensta.oida" -o "$ARBEIT/fensta" > "$ARBEIT/fensta.aus" 2>&1 && (cd "$ARBEIT" && ./fensta > fensta.aus 2>&1)
sag "Fenster (soll sagen, dass es das auf macOS no ned gibt): $(cat "$ARBEIT/fensta.aus" 2>/dev/null)"
sag ""

sag "== Ergebnis: $gut gut, $schlecht schlecht"
sag "Der Bericht steht in $BERICHT."
[ "$schlecht" -eq 0 ]
