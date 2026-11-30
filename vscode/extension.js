// Die VS-Code-Erweiterung für OIDA.
//
// Die Erweiterung kennt die Sprache nicht selbst. Für alles, was vom
// Wörterbuch abhängt, fragt sie den Compiler:  oida --editor  bekommt den
// Text aus dem Editor und antwortet mit Fehlern, Wortarten und Wörtern als
// JSON (siehe uebersetzer/src/editor.rs). So stimmt alles auch dann, wenn
// jemand die Wörter im Wörterbuch ändert.
'use strict';

const vscode = require('vscode');
const cp = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

// Die Wortarten. Die Reihenfolge muss zu `Art` in uebersetzer/src/editor.rs passen.
const ARTEN = ['keyword', 'type', 'function', 'variable', 'number', 'string', 'wahrheitswert', 'endwort', 'property'];
const LEGENDE = new vscode.SemanticTokensLegend(ARTEN, []);
const EXE = process.platform === 'win32' ? 'oida.exe' : 'oida';
// So lange wartet die Fehlerprüfung nach dem letzten Tastendruck (Millisekunden).
const WARTEZEIT = 200;

let ordnerDerErweiterung = '';
let fehlerListe;
let protokoll;
const tokensGeaendert = new vscode.EventEmitter();
/** Antworten vom Compiler je Dokument: uri -> { version, ergebnis: Promise } */
const antworten = new Map();
/** Laufende Wartezeiten je Dokument: uri -> Timer */
const wartend = new Map();
/** Meldungen, die schon gezeigt wurden (damit nicht bei jedem Tastendruck dieselbe kommt). */
const gezeigt = new Set();

// ------------------------------------------------------------ Compiler finden

function einstellung(name) {
    return (vscode.workspace.getConfiguration('oida').get(name) || '').trim();
}

function istDatei(pfad) {
    try {
        return fs.statSync(pfad).isFile();
    } catch {
        return false;
    }
}

/**
 * Sucht die oida.exe:
 * 1. Einstellung oida.compiler
 * 2. im geöffneten Ordner: target\release oder target\debug (die neuere)
 * 3. dort, wo sie beim Bauen der Erweiterung lag (compiler-ort.txt)
 * 4. im PATH
 */
function findeCompiler() {
    const eingestellt = einstellung('compiler');
    if (eingestellt) {
        return istDatei(eingestellt) ? eingestellt : null;
    }
    if (vscode.workspace.isTrusted) {
        let beste = null;
        for (const ordner of vscode.workspace.workspaceFolders || []) {
            for (const art of ['release', 'debug']) {
                const pfad = path.join(ordner.uri.fsPath, 'target', art, EXE);
                try {
                    const zeit = fs.statSync(pfad).mtimeMs;
                    if (!beste || zeit > beste.zeit) {
                        beste = { pfad, zeit };
                    }
                } catch {
                    // gibt es nicht
                }
            }
        }
        if (beste) {
            return beste.pfad;
        }
    }
    try {
        const gemerkt = fs.readFileSync(path.join(ordnerDerErweiterung, 'compiler-ort.txt'), 'utf8')
            .replace(/^﻿/, '').trim();
        if (gemerkt && istDatei(gemerkt)) {
            return gemerkt;
        }
    } catch {
        // gibt es nicht
    }
    for (const ordner of (process.env.PATH || '').split(path.delimiter)) {
        if (ordner && istDatei(path.join(ordner, EXE))) {
            return path.join(ordner, EXE);
        }
    }
    return null;
}

async function compilerFehlt(immerZeigen) {
    if (!immerZeigen && gezeigt.has('compiler')) {
        return;
    }
    gezeigt.add('compiler');
    const eingestellt = einstellung('compiler');
    const meldung = eingestellt
        ? `Heast! Bei oida.compiler steht ${eingestellt}, oba do is nix.`
        : 'Heast! I find den OIDA-Compiler (oida.exe) ned.';
    const knopf = 'oida.exe aussuchen';
    if (await vscode.window.showWarningMessage(meldung, knopf) === knopf) {
        await compilerAussuchen();
    }
}

async function compilerAussuchen() {
    const auswahl = await vscode.window.showOpenDialog({
        title: 'Wo liegt die oida.exe?',
        canSelectMany: false,
        filters: process.platform === 'win32' ? { Programm: ['exe'] } : undefined,
    });
    if (!auswahl || auswahl.length === 0) {
        return;
    }
    await vscode.workspace.getConfiguration('oida')
        .update('compiler', auswahl[0].fsPath, vscode.ConfigurationTarget.Global);
    gezeigt.delete('compiler');
    allesNeu();
}

// ------------------------------------------------------------ Compiler fragen

/** Zusätzliche Argumente für jeden Aufruf (eigenes Wörterbuch). */
function woerterbuchArgumente() {
    const woerterbuch = einstellung('woerterbuch');
    return woerterbuch ? ['--woerterbuch', woerterbuch] : [];
}

/**
 * Schickt den Text an  oida --editor  und gibt die Antwort zurück
 * (oder null, wenn es keinen Compiler gibt oder er nicht antwortet).
 */
function frageCompiler(text, arbeitsordner, datei) {
    const compiler = findeCompiler();
    if (!compiler) {
        compilerFehlt(false);
        return Promise.resolve(null);
    }
    return new Promise((fertig) => {
        let ausgabe = '';
        let meldungen = '';
        let prozess;
        try {
            // Die Datei sagt dem Compiler, von wo aus er sucht, was mit BRAUCH dazugeholt wird.
            const woher = datei ? [datei] : [];
            prozess = cp.spawn(compiler, ['--editor', ...woerterbuchArgumente(), ...woher], {
                cwd: arbeitsordner,
                windowsHide: true,
            });
        } catch (e) {
            melde(`I kaun ${compiler} ned startn: ${e.message}`);
            fertig(null);
            return;
        }
        const uhr = setTimeout(() => prozess.kill(), 10000);
        prozess.stdout.setEncoding('utf8').on('data', (stueck) => { ausgabe += stueck; });
        prozess.stderr.setEncoding('utf8').on('data', (stueck) => { meldungen += stueck; });
        prozess.on('error', (e) => {
            clearTimeout(uhr);
            melde(`I kaun ${compiler} ned startn: ${e.message}`);
            fertig(null);
        });
        prozess.on('close', (code) => {
            clearTimeout(uhr);
            if (code !== 0) {
                // Zum Beispiel ein Fehler im Wörterbuch.
                melde(meldungen.trim() || `Der Compiler hot mit Code ${code} aufghört.`);
                fertig(null);
                return;
            }
            try {
                fertig(JSON.parse(ausgabe));
            } catch (e) {
                melde(`Die Antwort vom Compiler versteh i ned: ${e.message}`);
                fertig(null);
            }
        });
        prozess.stdin.on('error', () => { /* Compiler schon weg; die Meldung kommt über close */ });
        prozess.stdin.end(text, 'utf8');
    });
}

/** Zeigt eine Meldung vom Compiler, jede nur einmal, und schreibt sie ins Protokoll. */
function melde(meldung) {
    protokoll.appendLine(meldung);
    if (!gezeigt.has(meldung)) {
        gezeigt.add(meldung);
        vscode.window.showWarningMessage(meldung.startsWith('Heast') ? meldung : `OIDA: ${meldung}`);
    }
}

/** Die Antwort vom Compiler für den aktuellen Stand eines Dokuments. */
function untersuche(dokument) {
    const schluessel = dokument.uri.toString();
    const alt = antworten.get(schluessel);
    if (alt && alt.version === dokument.version) {
        return alt.ergebnis;
    }
    const arbeitsordner = dokument.uri.scheme === 'file' ? path.dirname(dokument.uri.fsPath) : undefined;
    const datei = dokument.uri.scheme === 'file' ? dokument.fileName : undefined;
    const ergebnis = frageCompiler(dokument.getText(), arbeitsordner, datei);
    antworten.set(schluessel, { version: dokument.version, ergebnis });
    return ergebnis;
}

// --------------------------------------------------------------------- Fehler

async function zeigeFehler(dokument) {
    // (In der Bibliothek zum Nachlesen wird nichts unterstrichen: Sie ist mit den Wörtern des
    // Compilers geschrieben, auch wenn hier ein eigenes Wörterbuch gilt.)
    if (!istOida(dokument) || dokument.uri.scheme === BIBLIOTHEK) {
        return;
    }
    const version = dokument.version;
    const antwort = await untersuche(dokument);
    if (dokument.isClosed || dokument.version !== version) {
        return; // inzwischen weitergetippt
    }
    const fehler = ((antwort && antwort.fehler) || []).map((f) => {
        const bereich = new vscode.Range(f.zeile, f.spalte, f.zeile, f.spalte + f.laenge);
        const eintrag = new vscode.Diagnostic(bereich, f.meldung, vscode.DiagnosticSeverity.Error);
        eintrag.source = 'oida';
        return eintrag;
    });
    fehlerListe.set(dokument.uri, fehler);
}

function zeigeFehlerBald(dokument) {
    const schluessel = dokument.uri.toString();
    clearTimeout(wartend.get(schluessel));
    wartend.set(schluessel, setTimeout(() => {
        wartend.delete(schluessel);
        zeigeFehler(dokument);
    }, WARTEZEIT));
}

/** Nach einer Änderung am Wörterbuch oder an den Einstellungen: alles neu fragen. */
function allesNeu() {
    antworten.clear();
    gezeigt.clear();
    tokensGeaendert.fire();
    for (const dokument of vscode.workspace.textDocuments) {
        zeigeFehler(dokument);
    }
}

// ------------------------------------------------------------------ Einfärben

const einfaerber = {
    onDidChangeSemanticTokens: tokensGeaendert.event,
    async provideDocumentSemanticTokens(dokument) {
        const antwort = await untersuche(dokument);
        const bau = new vscode.SemanticTokensBuilder(LEGENDE);
        for (const [zeile, spalte, laenge, art] of (antwort && antwort.tokens) || []) {
            bau.push(zeile, spalte, laenge, art, 0);
        }
        return bau.build();
    },
};

// ----------------------------------------------------------------- Vorschläge

/**
 * Sollen die Vorschläge an dieser Stelle klein eingesetzt werden? Der Compiler nimmt beides
 * (WENN und wenn). Die Einstellung `oida.schreibweise` legt es fest; bei "wie getippt"
 * entscheidet, was gerade getippt wurde, und wenn dort noch kein Buchstabe steht, wie die
 * Wörter der Sprache in der Datei bisher geschrieben sind.
 */
function kleinSchreiben(dokument, getippt, antwort) {
    const wahl = einstellung('schreibweise');
    if (wahl === 'klein') {
        return true;
    }
    if (wahl === 'GROSS') {
        return false;
    }
    const hatKlein = /\p{Ll}/u.test(getippt);
    const hatGross = /\p{Lu}/u.test(getippt);
    if (hatKlein !== hatGross) {
        return hatKlein;
    }
    let klein = 0;
    let gross = 0;
    for (const [zeile, spalte, laenge, art] of antwort.tokens || []) {
        if (ARTEN[art] !== 'keyword' && ARTEN[art] !== 'endwort') {
            continue;
        }
        const wort = dokument.lineAt(zeile).text.substr(spalte, laenge);
        if (/\p{Ll}/u.test(wort) && !/\p{Lu}/u.test(wort)) {
            klein++;
        } else if (/\p{Lu}/u.test(wort) && !/\p{Ll}/u.test(wort)) {
            gross++;
        }
    }
    return klein > gross;
}

/** Ist das ein OIDA-Programm (mit den Wörtern aus dem Wörterbuch, oder englisch als .eoida)? */
function istOida(dokument) {
    return dokument.languageId === 'oida' || dokument.languageId === 'eoida';
}

/**
 * Die Bausteine (wenn, solong, funktiaun ...) aus snippets/oida.json, für .eoida-Dateien aus
 * snippets/eoida.json; die Dateien erzeugt der Compiler.
 */
const bausteine = {};

function ladeBausteine(dokument) {
    const sprache = dokument && dokument.languageId === 'eoida' ? 'eoida' : 'oida';
    if (!bausteine[sprache]) {
        bausteine[sprache] = [];
        try {
            const datei = path.join(ordnerDerErweiterung, 'snippets', `${sprache}.json`);
            for (const [name, b] of Object.entries(JSON.parse(fs.readFileSync(datei, 'utf8')))) {
                if (b && typeof b === 'object' && b.prefix && b.body) {
                    bausteine[sprache].push({ name, kuerzel: String(b.prefix), text: [].concat(b.body).join('\n'), was: b.description || '' });
                }
            }
        } catch (fehler) {
            protokoll.appendLine(`Die Bausteine lassen sich nicht lesen: ${fehler.message}`);
        }
    }
    return bausteine[sprache];
}

/** Ein Baustein in Kleinbuchstaben: Nur die Wörter der Sprache (ganz groß geschrieben) werden klein, `${1:Name}` bleibt. */
function kleinerBaustein(text) {
    return text.replace(/(?<![\p{L}\p{N}_])\p{Lu}[\p{Lu}_]+(?![\p{L}\p{N}_])/gu, (wort) => wort.toLowerCase());
}

// Die Namen aus dem Programm (siehe `alle_namen` in uebersetzer/src/editor.rs) und ihr Zeichen in der Liste.
const NAMENS_ARTEN = {
    funktion: vscode.CompletionItemKind.Function,
    methode: vscode.CompletionItemKind.Method,
    typ: vscode.CompletionItemKind.Class,
    wert: vscode.CompletionItemKind.EnumMember,
    feld: vscode.CompletionItemKind.Field,
    variable: vscode.CompletionItemKind.Variable,
    fix: vscode.CompletionItemKind.Constant,
};

/** Ein Name aus dem Programm als Vorschlag. `klammerDa`: Hinter dem Cursor steht schon eine Klammer. */
function nameAlsVorschlag(n, klammerDa) {
    const woher = n.zu || n.aus;
    const eintrag = new vscode.CompletionItem(
        woher ? { label: n.name, description: woher } : n.name, NAMENS_ARTEN[n.art] || vscode.CompletionItemKind.Text);
    eintrag.detail = n.text;
    if ((n.art === 'funktion' || n.art === 'methode') && !klammerDa) {
        // Mit Klammern und den Namen der Parameter zum Überschreiben; TAB springt zum nächsten.
        const parameter = (n.parameter || []).map((p, i) => `\${${i + 1}:${p}}`).join(', ');
        eintrag.insertText = new vscode.SnippetString(`${n.name}(${parameter})`);
    }
    const hilfe = new vscode.MarkdownString();
    hilfe.appendCodeblock(n.text, 'oida');
    if (n.doku) {
        hilfe.appendText(n.doku + '\n');
    }
    if (n.aus) {
        hilfe.appendMarkdown(`\n*aus ${n.aus}*`);
    }
    eintrag.documentation = hilfe;
    return eintrag;
}

/** Jeder Name nur einmal; kommt er in mehreren Klassen vor, stehen alle dabei. */
function ohneDoppelte(namen) {
    const nachName = new Map();
    for (const n of namen) {
        const schluessel = `${n.art}:${n.name}`;
        const schon = nachName.get(schluessel);
        if (!schon) {
            nachName.set(schluessel, { ...n });
        } else if (n.zu && !schon.zu.split(', ').includes(n.zu)) {
            schon.zu += `, ${n.zu}`;
        }
    }
    return [...nachName.values()];
}

// ------------------------------------------- Was für ein Ding steht vor dem Punkt?
//
// Der Compiler meldet zu Feldern, Parametern und Funktionen den Typ, der dasteht, in kurzer
// Schreibweise (siehe `typ_lesen` in uebersetzer/src/editor.rs): Punkt, ?T (VIELLEICHT T),
// [T] (LISTN VON T), {K:V} (VAZEICHNIS), INT, FLOAT, BOOLEAN, TEXT, ERROR, FN. Zu Variablen
// ohne Typ meldet er, womit sie anfangen (eine "Kette" wie ["spü", "gegna", "[]"]). Daraus
// wird hier ausgerechnet, was vor einem Punkt steht.

/** Zum Nachschlagen: Typen, Felder, Methoden und Funktionen nach Namen. */
function wissenAus(namen) {
    const w = { namen, typen: new Map(), felder: new Map(), methoden: new Map(), funktionen: new Map(), raeume: new Set() };
    for (const n of namen) {
        if (n.raum) {
            w.raeume.add(n.raum);
        }
        if (n.art === 'typ') {
            w.typen.set(n.name, n);
        } else if (n.art === 'feld') {
            w.felder.set(`${n.zu}.${n.name}`, n);
        } else if (n.art === 'methode') {
            w.methoden.set(`${n.zu}.${n.name}`, n);
        } else if (n.art === 'funktion') {
            // Eine Funktion aus einem Namensraum (BRAUCH ... OIS w) steht unter "w.name", die anderen unter ".name".
            w.funktionen.set(`${n.raum || ''}.${n.name}`, n);
        }
    }
    return w;
}

/** Eine Klasse und alle, von denen sie erbt (sie selbst zuerst). */
function ahnen(w, name) {
    const aus = [];
    let jetzt = name;
    while (jetzt && w.typen.has(jetzt) && !aus.includes(jetzt)) {
        aus.push(jetzt);
        jetzt = w.typen.get(jetzt).eltern;
    }
    return aus;
}

/** VIELLEICHT T zählt für die Vorschläge wie T. */
function ohneVielleicht(typ) {
    return typ.replace(/^\?+/, '');
}

/** Was in einer Liste oder einem Verzeichnis steckt: aus [T] wird T, aus {K:V} wird V. */
function elementVon(typ) {
    const t = ohneVielleicht(typ);
    if (t.startsWith('[') && t.endsWith(']')) {
        return t.slice(1, -1) || null;
    }
    if (t.startsWith('{') && t.endsWith('}') && t.includes(':')) {
        return t.slice(t.indexOf(':') + 1, -1) || null;
    }
    return null;
}

/** Die Funktion oder Methode dieser Datei, in der die Zeile liegt. */
function funktionUm(w, zeile) {
    // (Ein TESTFOI zählt hier wie eine Funktion: Auch er sieht nichts vom Hauptprogramm.)
    return w.namen.find((n) => ['funktion', 'methode', 'test'].includes(n.art) && n.aus === '' && n.von <= zeile && zeile <= n.bis);
}

/**
 * Gilt die Variable in dieser Zeile? Eine aus einer Funktion nur dort, eine aus dem
 * Hauptprogramm nur außerhalb der Funktionen (die sehen sie nicht) und erst, wenn sie angelegt ist.
 */
function giltHier(n, zeile, drin) {
    return n.innen ? n.von <= zeile && zeile <= n.bis : !drin && n.von <= zeile;
}

/** Die Variable mit diesem Namen, die in der Zeile gilt (die zuletzt angelegte). */
function variableHier(w, name, zeile, ohne) {
    const drin = funktionUm(w, zeile);
    let beste;
    for (const n of w.namen) {
        if (n.art === 'variable' && n.name === name && n !== ohne && giltHier(n, zeile, drin) && (!beste || n.von >= beste.von)) {
            beste = n;
        }
    }
    return beste;
}

function typDerVariable(w, v, tiefe) {
    if (v.typ) {
        return v.typ;
    }
    const typ = typVonKette(w, v.kette, v.von, tiefe + 1, v);
    return v.jedes ? typ && elementVon(typ) : typ;
}

/** Der Typ einer Kette wie ["spü", "gegna", "[]", "nam"] in dieser Zeile, oder null, wenn er sich nicht ausrechnen lässt. */
function typVonKette(w, kette, zeile, tiefe = 0, ohne = undefined) {
    if (!kette || kette.length === 0 || tiefe > 12) {
        return null;
    }
    let typ = null;
    // w.mehrmois(3): Der Name des Raums zählt nicht als Schritt, er sagt nur, wo die Funktion steht.
    let raum = '';
    if (kette.length >= 2 && w.raeume.has(kette[0]) && !variableHier(w, kette[0], zeile, ohne)) {
        raum = kette[0];
        kette = kette.slice(1);
    }
    const erstes = kette[0];
    if (erstes === '@') {
        // MEI: die Klasse der Methode, in der wir stehen.
        const drin = funktionUm(w, zeile);
        typ = drin && drin.art === 'methode' ? drin.zu : null;
    } else if (erstes.endsWith('()')) {
        const name = erstes.slice(0, -2);
        if (w.typen.has(name)) {
            typ = name; // Punkt(1, 2) baut einen Punkt
        } else if (w.funktionen.has(`${raum}.${name}`)) {
            typ = w.funktionen.get(`${raum}.${name}`).typ || null;
        }
    } else {
        const v = variableHier(w, erstes, zeile, ohne);
        typ = v ? typDerVariable(w, v, tiefe) : null;
    }
    for (const schritt of kette.slice(1)) {
        if (!typ || schritt === '?') {
            return null;
        }
        if (schritt === '[]') {
            typ = elementVon(typ);
            continue;
        }
        const ruf = schritt.endsWith('()');
        const name = ruf ? schritt.slice(0, -2) : schritt;
        let gefunden;
        for (const klasse of ahnen(w, ohneVielleicht(typ))) {
            gefunden = (ruf ? w.methoden : w.felder).get(`${klasse}.${name}`);
            if (gefunden) {
                break;
            }
        }
        typ = gefunden ? gefunden.typ || null : null;
    }
    return typ;
}

/**
 * Liest den Text vor einem Punkt von hinten als Kette: "  spü.gegna[i].such(1)" wird zu
 * ["spü", "gegna", "[]", "such()"]. `selbst` sind die Wörter für MEI (groß geschrieben).
 * Gibt null zurück, wenn dort etwas anderes steht (eine Klammer, eine Zahl).
 */
function ketteVorDemPunkt(text, selbst) {
    const kette = [];
    let i = text.length;
    for (;;) {
        while (i > 0 && /\s/.test(text[i - 1])) {
            i--;
        }
        // Von hinten: zuerst die Klammern eines Aufrufs oder einer Stelle, dann der Name.
        const hinten = [];
        while (i > 0 && (text[i - 1] === ')' || text[i - 1] === ']')) {
            const zu = text[i - 1];
            const auf = zu === ')' ? '(' : '[';
            let tiefe = 0;
            let j = i;
            while (j > 0) {
                j--;
                if (text[j] === ')' || text[j] === ']') {
                    tiefe++;
                } else if (text[j] === '(' || text[j] === '[') {
                    tiefe--;
                    if (tiefe === 0) {
                        break;
                    }
                }
            }
            if (tiefe !== 0 || text[j] !== auf) {
                return null;
            }
            hinten.unshift(zu === ')' ? '()' : '[]');
            i = j;
            while (i > 0 && /\s/.test(text[i - 1])) {
                i--;
            }
        }
        const name = /[\p{L}\p{N}_]+$/u.exec(text.slice(0, i));
        if (!name || /^\p{N}/u.test(name[0])) {
            return null;
        }
        i -= name[0].length;
        const teile = [selbst.includes(name[0].toUpperCase()) ? '@' : name[0]];
        for (const h of hinten) {
            if (h === '[]') {
                teile.push('[]');
            } else if (teile.length === 1 && teile[0] !== '@') {
                teile[0] += '()';
            } else {
                teile.push('?');
            }
        }
        kette.unshift(...teile);
        while (i > 0 && /\s/.test(text[i - 1])) {
            i--;
        }
        if (i > 0 && text[i - 1] === '.') {
            i--;
            continue;
        }
        return kette;
    }
}

/** Was hinter dem Punkt vorgeschlagen wird. `vor` ist der Text der Zeile bis vor den Punkt. */
function gliederHinterPunkt(antwort, vor, zeile) {
    const namen = antwort.namen || [];
    const selbst = (antwort.woerter || []).filter((x) => x.fest === 'THIS').map((x) => x.wort.toUpperCase());
    const kette = ketteVorDemPunkt(vor, selbst);
    if (!kette) {
        return [];
    }
    const w = wissenAus(namen);
    const istRaum = w.raeume.has(kette[0]) && !variableHier(w, kette[0], zeile);
    // Hinter dem Namen eines Raums (BRAUCH ... OIS w): was es dort gibt.
    if (kette.length === 1 && istRaum) {
        return namen.filter((n) => n.raum === kette[0] && ['funktion', 'typ', 'fix'].includes(n.art));
    }
    // Hinter dem Namen einer Aufzählung: ihre Werte (Ampl.ROT, w.Ampl.ROT).
    if (kette.length === 2 && istRaum) {
        const werte = namen.filter((n) => n.art === 'wert' && n.zu === kette[1] && n.raum === kette[0]);
        if (werte.length > 0) {
            return werte;
        }
    }
    if (kette.length === 1 && !variableHier(w, kette[0], zeile)) {
        const werte = namen.filter((n) => n.art === 'wert' && n.zu === kette[0] && !n.raum);
        if (werte.length > 0) {
            return werte;
        }
    }
    // Was GHEIM ist, gibt es nur in den Methoden der Klasse selbst.
    const drin = funktionUm(w, zeile);
    const hier = drin && drin.art === 'methode' ? drin.zu : '';
    const alle = namen.filter((n) => (n.art === 'feld' || n.art === 'methode') && (!n.gheim || n.zu === hier));
    const typ = typVonKette(w, kette, zeile);
    if (!typ) {
        // Nicht auszurechnen (zum Beispiel ein Wert aus einer Vorlage): dann lieber alles als nichts.
        return ohneDoppelte(alle);
    }
    const klasse = ohneVielleicht(typ);
    if (klasse === 'ERROR') {
        return [{ name: 'meldung', art: 'feld', text: 'meldung KETTN', doku: 'Was schiefgegangen ist.', aus: '', zu: 'FEHLA', parameter: [] }];
    }
    // Die Felder und Methoden der Klasse und derer, von denen sie erbt; die eigene zuerst
    // (so gewinnt eine Methode, die eine geerbte ersetzt).
    const kreis = ahnen(w, klasse);
    const gefunden = [];
    for (const k of kreis) {
        for (const n of alle) {
            if (n.zu === k && !gefunden.some((g) => g.art === n.art && g.name === n.name)) {
                gefunden.push(n);
            }
        }
    }
    return gefunden;
}

const vorschlaege = {
    async provideCompletionItems(dokument, position) {
        const antwort = await untersuche(dokument);
        if (!antwort) {
            return [];
        }
        const ganzeZeile = dokument.lineAt(position.line).text;
        const zeile = ganzeZeile.slice(0, position.character);
        const namen = antwort.namen || [];
        const klammerDa = ganzeZeile.slice(position.character).startsWith('(');
        // Hinter einem Punkt gibt es nur, was zu dem gehört, was davor steht: hinter dem Namen
        // einer Aufzählung ihre Werte (Ampl.ROT), sonst die Felder und Methoden dieses Dings.
        const punkt = /\.\s*[\p{L}\p{N}_]*$/u.exec(zeile);
        if (punkt) {
            return gliederHinterPunkt(antwort, zeile.slice(0, punkt.index), position.line).map((n) => nameAlsVorschlag(n, klammerDa));
        }
        // Variablen nur dort, wo sie gelten.
        const drin = funktionUm({ namen }, position.line);
        const hier = namen.filter((n) =>
            (['funktion', 'typ', 'fix'].includes(n.art) && !n.raum) || (n.art === 'variable' && giltHier(n, position.line, drin)));
        const namensListe = ohneDoppelte(hier).map((n) => nameAlsVorschlag(n, klammerDa));
        for (const raum of new Set(namen.map((n) => n.raum).filter(Boolean))) {
            const eintrag = new vscode.CompletionItem({ label: raum, description: 'Namensraum' }, vscode.CompletionItemKind.Module);
            eintrag.detail = `${raum}.name: was aus der Datei kommt, die mit OIS ${raum} dazugeholt ist`;
            namensListe.push(eintrag);
        }
        const davor = zeile.toUpperCase();
        const klein = kleinSchreiben(dokument, /[\p{L}\p{N}_]*$/u.exec(zeile)[0], antwort);
        const schreib = (text) => (klein ? text.toLowerCase() : text);
        const bausteinListe = ladeBausteine(dokument).map((b) => {
            const eintrag = new vscode.CompletionItem({ label: schreib(b.name), description: 'Baustein' }, vscode.CompletionItemKind.Snippet);
            const text = klein ? kleinerBaustein(b.text) : b.text;
            eintrag.insertText = new vscode.SnippetString(text);
            eintrag.filterText = b.kuerzel;
            eintrag.detail = `OIDA-Baustein: ${b.was}`;
            eintrag.documentation = new vscode.MarkdownString().appendCodeblock(text.replace(/\$\{\d+:([^}]*)\}/g, '$1').replace(/\$\d+/g, ''), 'oida');
            return eintrag;
        });
        return antwort.woerter.map((w) => {
            const eintrag = new vscode.CompletionItem(schreib(w.wort), vscode.CompletionItemKind.Keyword);
            eintrag.detail = w.fest === w.wort ? 'OIDA' : `OIDA (${w.fest})`;
            // "SOG A|" soll zu "SOG AU" werden und nicht zu "SOG SOG AU":
            // steht vor dem Cursor schon der Anfang der Wortfolge, wird der ersetzt.
            const gross = w.wort.toUpperCase();
            for (let n = gross.length - 1; n > gross.indexOf(' ') && gross.includes(' '); n--) {
                const anfang = gross.slice(0, n);
                if (davor.endsWith(anfang) && !/[\p{L}\p{N}_]$/u.test(davor.slice(0, davor.length - n))) {
                    eintrag.range = new vscode.Range(position.translate(0, -n), position);
                    eintrag.filterText = dokument.getText(eintrag.range) + w.wort.slice(n);
                    break;
                }
            }
            return eintrag;
        }).concat(bausteinListe, namensListe);
    },
};

// ------------------------------------ Springen, Typ zeigen, Verweise, Umbenennen
//
// Der Compiler meldet zu jedem Namen aus `namen`, wo er angelegt ist (zeile, spalte, datei).
// Was ein Wort im Programm meint, rechnet die Erweiterung so aus wie bei den Vorschlägen:
// hinter einem Punkt über das, was davor steht, sonst über die Variablen, die in der Zeile
// gelten, und dann über Funktionen, Typen und feste Werte.

const NAMENS_ARTEN_IM_TEXT = new Set(['type', 'function', 'variable', 'property']);
const BIBLIOTHEK = 'oida-bibliothek';

function gleicherPfad(pfad) {
    const ganz = path.resolve(pfad);
    return process.platform === 'win32' ? ganz.toLowerCase() : ganz;
}

/** Unter diesem Namen läuft der Text eines Dokuments, wenn es um "dieselbe Datei" geht. */
function dateiVon(dokument) {
    return dokument.uri.scheme === 'file' ? gleicherPfad(dokument.uri.fsPath) : dokument.uri.toString();
}

/** Der Name an einer Stelle: { name, von, bis } (Spalten), oder null, wenn dort keiner steht. */
function nameBei(zeilen, antwort, zeile, spalte) {
    for (const [z, s, l, art] of antwort.tokens || []) {
        if (z === zeile && s <= spalte && spalte <= s + l && NAMENS_ARTEN_IM_TEXT.has(ARTEN[art])) {
            return { name: zeilen[zeile].substr(s, l), von: s, bis: s + l };
        }
    }
    return null;
}

/**
 * Was der Name an dieser Stelle meint: die Einträge aus `namen` dazu. Meist ist es einer;
 * mehrere sind es, wenn hinter einem Punkt nicht auszurechnen ist, was davor steht.
 */
function dingeBei(zeilen, antwort, zeile, wort, w) {
    const namen = antwort.namen || [];
    // Steht das Wort dort, wo etwas angelegt wird? (Der Name hinter FUNKTIAUN, ein Feld, ein Parameter.)
    const hier = namen.find((n) => n.datei === '' && n.zeile === zeile && n.spalte === wort.von && n.name === wort.name);
    if (hier) {
        return [hier];
    }
    const davor = zeilen[zeile].slice(0, wort.von);
    const punkt = /\.\s*$/.exec(davor);
    if (punkt) {
        return gliederHinterPunkt(antwort, davor.slice(0, punkt.index), zeile).filter((n) => n.name === wort.name && n.zeile !== undefined);
    }
    const variable = variableHier(w, wort.name, zeile);
    if (variable) {
        return [variable];
    }
    return namen.filter((n) => ['funktion', 'typ', 'fix'].includes(n.art) && !n.raum && n.name === wort.name).slice(0, 1);
}

/** Genau ein Ding, oder null (nichts gefunden, oder nicht eindeutig). */
function dasDing(dinge) {
    return dinge.length === 1 && !dinge[0].zu.includes(', ') ? dinge[0] : null;
}

/**
 * Woran man erkennt, dass zwei Stellen dasselbe meinen. Eine Variable ist die an ihrer Stelle;
 * alles andere erkennt man an Datei, Art und Name (so stimmt es auch, wenn eine andere Datei
 * inzwischen verändert, aber noch nicht gespeichert ist). Eine Methode, die eine geerbte
 * ersetzt, zählt als dieselbe wie die der Elternklasse: Die müssen gleich heißen.
 */
function schluesselVon(n, w, dateiHier) {
    const datei = !n.datei ? dateiHier : n.datei.startsWith('oida:') ? n.datei : gleicherPfad(n.datei);
    if (n.art === 'variable') {
        return `${datei}|variable|${n.zeile}|${n.spalte}`;
    }
    if (n.art === 'methode') {
        // Die älteste Klasse in der Reihe, die so eine Methode hat.
        const erste = ahnen(w, n.zu).reverse().map((k) => w.methoden.get(`${k}.${n.name}`)).find(Boolean) || n;
        const woher = !erste.datei ? dateiHier : erste.datei.startsWith('oida:') ? erste.datei : gleicherPfad(erste.datei);
        return `${woher}|methode|${erste.zu}|${n.name}`;
    }
    return `${datei}|${n.art}|${n.zu}|${n.name}`;
}

/** Alle Stellen in einem Text, die das Ding mit diesem Schlüssel meinen: [zeile, spalte, länge]. */
function vorkommen(zeilen, antwort, dateiHier, schluessel, name) {
    const w = wissenAus(antwort.namen || []);
    const stellen = [];
    for (const [z, s, l, art] of antwort.tokens || []) {
        if (!NAMENS_ARTEN_IM_TEXT.has(ARTEN[art]) || zeilen[z].substr(s, l) !== name) {
            continue;
        }
        const ding = dasDing(dingeBei(zeilen, antwort, z, { name, von: s, bis: s + l }, w));
        if (ding && schluesselVon(ding, w, dateiHier) === schluessel) {
            stellen.push([z, s, l]);
        }
    }
    return stellen;
}

function zeilenVon(text) {
    return text.split(/\r?\n/);
}

/** Wohin der Editor springt: die Stelle, an der das Ding angelegt ist. */
function ortVon(n, dokument) {
    if (n.zeile === undefined || n.datei === undefined) {
        return null;
    }
    const uri = !n.datei ? dokument.uri
        : n.datei.startsWith('oida:') ? vscode.Uri.parse(`${BIBLIOTHEK}:/${n.datei.slice(5)}.oida`)
            : vscode.Uri.file(n.datei);
    return new vscode.Location(uri, new vscode.Range(n.zeile, n.spalte, n.zeile, n.spalte + n.name.length));
}

/** Was unter dem Cursor steht: { antwort, zeilen, wort, dinge, w }, oder null. */
async function unterDemCursor(dokument, position) {
    const antwort = await untersuche(dokument);
    if (!antwort) {
        return null;
    }
    const zeilen = zeilenVon(dokument.getText());
    const wort = nameBei(zeilen, antwort, position.line, position.character);
    if (!wort) {
        return null;
    }
    const w = wissenAus(antwort.namen || []);
    return { antwort, zeilen, wort, w, dinge: dingeBei(zeilen, antwort, position.line, wort, w) };
}

/** Ein Typ aus der kurzen Schreibweise des Compilers (`[?Punkt]`) in den Wörtern der Sprache. */
function typInWorten(typ, antwort) {
    const wort = (fest) => ((antwort.woerter || []).find((x) => x.fest === fest) || { wort: fest }).wort;
    const lies = (t) => {
        if (!t) {
            return '';
        }
        if (t.startsWith('?')) {
            return `${wort('MAYBE')} ${lies(t.slice(1))}`;
        }
        if (t.startsWith('[') && t.endsWith(']')) {
            return `${wort('LIST')} ${wort('FROM')} ${lies(t.slice(1, -1))}`;
        }
        if (t.startsWith('{') && t.endsWith('}')) {
            // Der Doppelpunkt auf der obersten Ebene trennt Schlüssel und Wert.
            let tiefe = 0;
            for (let i = 1; i < t.length - 1; i++) {
                if (t[i] === '[' || t[i] === '{') {
                    tiefe++;
                } else if (t[i] === ']' || t[i] === '}') {
                    tiefe--;
                } else if (t[i] === ':' && tiefe === 0) {
                    return `${wort('MAP')} ${wort('FROM')} ${lies(t.slice(1, i))} ${wort('AND')} ${lies(t.slice(i + 1, -1))}`;
                }
            }
            return wort('MAP');
        }
        if (['INT', 'FLOAT', 'BOOLEAN', 'TEXT', 'ERROR'].includes(t)) {
            return wort(t);
        }
        return t === 'FN' ? wort('FUNCTION') : t;
    };
    return lies(typ);
}

/** Was beim Drüberfahren zu einem Ding dasteht. */
function beschreibung(n, antwort, w) {
    const wort = (fest) => ((antwort.woerter || []).find((x) => x.fest === fest) || { wort: fest }).wort;
    const text = new vscode.MarkdownString();
    let dazu = '';
    if (n.art === 'funktion' || n.art === 'methode') {
        text.appendCodeblock(`${wort('FUNCTION')} ${n.text}`, 'oida');
        dazu = n.art === 'methode' ? `Methode von ${n.zu}` : '';
    } else if (n.art === 'typ') {
        // Eine Struktur oder Klasse mit ihren Feldern (auch den geerbten), eine Aufzählung mit ihren Werten.
        const kreis = ahnen(w, n.name);
        const innen = (antwort.namen || []).filter((f) => (f.art === 'feld' && kreis.includes(f.zu)) || (f.art === 'wert' && f.zu === n.name));
        const zeilen = innen.slice(0, 12).map((f) => `    ${f.art === 'wert' ? f.name : f.text}`);
        if (innen.length > 12) {
            zeilen.push('    ...');
        }
        text.appendCodeblock([n.text, ...zeilen].join('\n'), 'oida');
    } else if (n.art === 'variable') {
        const typ = typInWorten(typDerVariable(w, n, 0) || '', antwort);
        text.appendCodeblock(typ ? `${n.name} ${typ}` : n.name, 'oida');
        dazu = n.text.startsWith('Parameter') ? n.text : `Variable, angelegt in Zeile ${n.zeile + 1}: \`${n.text}\``;
    } else if (n.art === 'feld') {
        text.appendCodeblock(n.text, 'oida');
        dazu = `Feld von ${n.zu}`;
    } else {
        text.appendCodeblock(n.text, 'oida');
        dazu = n.art === 'wert' ? `Wert der Aufzählung ${n.zu}` : '';
    }
    if (n.doku) {
        text.appendText(`${n.doku}\n`);
    }
    const woher = n.aus ? `aus ${n.aus}` : '';
    const unten = [dazu, woher].filter(Boolean).join(', ');
    if (unten) {
        text.appendMarkdown(`\n*${unten}*`);
    }
    return text;
}

const zurDefinition = {
    async provideDefinition(dokument, position) {
        const stelle = await unterDemCursor(dokument, position);
        return stelle ? stelle.dinge.map((n) => ortVon(n, dokument)).filter(Boolean) : [];
    },
};

const schwebeText = {
    async provideHover(dokument, position) {
        const stelle = await unterDemCursor(dokument, position);
        if (!stelle || stelle.dinge.length === 0) {
            return undefined;
        }
        const bereich = new vscode.Range(position.line, stelle.wort.von, position.line, stelle.wort.bis);
        // Ist nicht auszurechnen, zu welcher Klasse etwas gehört, stehen bis zu drei da.
        return new vscode.Hover(stelle.dinge.slice(0, 3).map((n) => beschreibung(n, stelle.antwort, stelle.w)), bereich);
    },
};

/**
 * Alle Stellen, die dasselbe meinen wie das Ding unter dem Cursor, in dieser Datei und (außer
 * bei Variablen) in den anderen .oida-Dateien des geöffneten Ordners: [uri, zeile, spalte, länge].
 */
async function alleStellen(dokument, stelle, ding) {
    const hier = dateiVon(dokument);
    const schluessel = schluesselVon(ding, stelle.w, hier);
    const stellen = vorkommen(stelle.zeilen, stelle.antwort, hier, schluessel, ding.name).map((s) => [dokument.uri, ...s]);
    if (ding.art === 'variable' || dokument.uri.scheme !== 'file') {
        return stellen;
    }
    const kommtVor = new RegExp(`(?<![\\p{L}\\p{N}_])${ding.name}(?![\\p{L}\\p{N}_])`, 'u');
    const dateien = await vscode.workspace.findFiles('**/*.oida', '**/{pakete,target,node_modules}/**', 500);
    // Die Datei, in der es angelegt ist, gehört immer dazu, auch wenn sie außerhalb des Ordners liegt.
    if (ding.datei && !dateien.some((uri) => gleicherPfad(uri.fsPath) === gleicherPfad(ding.datei))) {
        dateien.push(vscode.Uri.file(ding.datei));
    }
    for (const uri of dateien) {
        if (gleicherPfad(uri.fsPath) === hier) {
            continue;
        }
        // Was im Editor offen ist, zählt so, wie es dort steht (auch ungespeichert).
        const offen = vscode.workspace.textDocuments.find((d) => d.uri.toString() === uri.toString());
        let text;
        try {
            text = offen ? offen.getText() : fs.readFileSync(uri.fsPath, 'utf8').replace(/^﻿/, '');
        } catch {
            continue;
        }
        if (!kommtVor.test(text)) {
            continue;
        }
        const antwort = await frageCompiler(text, path.dirname(uri.fsPath), uri.fsPath);
        if (antwort) {
            stellen.push(...vorkommen(zeilenVon(text), antwort, gleicherPfad(uri.fsPath), schluessel, ding.name).map((s) => [uri, ...s]));
        }
    }
    return stellen;
}

const verweise = {
    async provideReferences(dokument, position) {
        const stelle = await unterDemCursor(dokument, position);
        const ding = stelle && dasDing(stelle.dinge);
        if (!ding) {
            return [];
        }
        return (await alleStellen(dokument, stelle, ding)).map(([uri, z, s, l]) => new vscode.Location(uri, new vscode.Range(z, s, z, s + l)));
    },
};

/** Warum sich etwas nicht umbenennen lässt, oder '' (es geht). */
function nichtUmbenennbar(stelle) {
    if (!stelle) {
        return 'Do steht nix, wos ma umbenenna kunnt.';
    }
    const ding = dasDing(stelle.dinge);
    if (!ding) {
        return stelle.dinge.length === 0
            ? 'Des kenn i ned: I waaß ned, wo des herkummt.'
            : 'I waaß ned sicha, zu wöcha Klasse des ghört. Schreib den Typ zu da Variablen davor dazua, daun geht\'s.';
    }
    if (ding.datei.startsWith('oida:')) {
        return `${ding.name} ghört zur Bibliothek von OIDA, des kaunst ned umbenenna.`;
    }
    if (/[\\/]pakete[\\/]/.test(ding.datei)) {
        return `${ding.name} kummt aus an Paket, des kaunst ned umbenenna.`;
    }
    return '';
}

/** Gibt es dort, wo das Ding gilt, schon etwas mit dem neuen Namen? */
function gibtsSchon(stelle, ding, neu, zeilenMitStellen) {
    const { w } = stelle;
    const namen = stelle.antwort.namen || [];
    const frei = (n) => ['funktion', 'typ', 'fix'].includes(n.art) && !n.raum && n.name === neu;
    if (ding.art === 'variable') {
        return namen.some(frei) || zeilenMitStellen.some((z) => variableHier(w, neu, z));
    }
    if (ding.art === 'feld' || ding.art === 'methode') {
        return namen.some((n) => (n.art === 'feld' || n.art === 'methode') && n.name === neu
            && (ahnen(w, ding.zu).includes(n.zu) || ahnen(w, n.zu).includes(ding.zu)));
    }
    if (ding.art === 'wert') {
        return namen.some((n) => n.art === 'wert' && n.zu === ding.zu && n.name === neu);
    }
    return namen.some(frei);
}

const umbenenner = {
    async prepareRename(dokument, position) {
        const stelle = await unterDemCursor(dokument, position);
        const warum = nichtUmbenennbar(stelle);
        if (warum) {
            throw new Error(warum);
        }
        return { range: new vscode.Range(position.line, stelle.wort.von, position.line, stelle.wort.bis), placeholder: stelle.wort.name };
    },

    async provideRenameEdits(dokument, position, neu) {
        const stelle = await unterDemCursor(dokument, position);
        const warum = nichtUmbenennbar(stelle);
        if (warum) {
            throw new Error(warum);
        }
        const ding = dasDing(stelle.dinge);
        if (!/^[\p{L}_][\p{L}\p{N}_]*$/u.test(neu)) {
            throw new Error(`"${neu}" geht ned ois Nom: nur Buchstobn, Ziffern und _, und vorn ka Ziffer.`);
        }
        if ((stelle.antwort.woerter || []).some((x) => x.wort.toUpperCase() === neu.toUpperCase())) {
            throw new Error(`${neu} is a Wort von da Sproch, des geht ned ois Nom.`);
        }
        const stellen = await alleStellen(dokument, stelle, ding);
        const hier = stellen.filter(([uri]) => uri.toString() === dokument.uri.toString());
        if (gibtsSchon(stelle, ding, neu, hier.map(([, z]) => z))) {
            throw new Error(`${neu} gibt's do scho. Nimm an aundan Nom.`);
        }
        // Zur Sicherheit: Passt das Programm jetzt und danach nicht mehr, wird nichts umbenannt.
        // (Nur wenn sich allein diese Datei ändert: Die anderen liest der Compiler von der Platte,
        // und dort stehen sie noch mit dem alten Namen.)
        if ((stelle.antwort.fehler || []).length === 0 && dokument.uri.scheme === 'file' && hier.length === stellen.length) {
            const zeilen = stelle.zeilen.slice();
            for (const [, z, s, l] of hier.slice().sort((a, b) => b[1] - a[1] || b[2] - a[2])) {
                zeilen[z] = zeilen[z].slice(0, s) + neu + zeilen[z].slice(s + l);
            }
            const danach = await frageCompiler(zeilen.join('\n'), path.dirname(dokument.uri.fsPath), dokument.fileName);
            if (danach && (danach.fehler || []).length > 0) {
                throw new Error(`Des loss i liaba: Noch'm Umbenenna tät des Programm nimma passn (Zeile ${danach.fehler[0].zeile + 1}: ${danach.fehler[0].meldung})`);
            }
        }
        const aenderung = new vscode.WorkspaceEdit();
        for (const [uri, z, s, l] of stellen) {
            aenderung.replace(uri, new vscode.Range(z, s, z, s + l), neu);
        }
        return aenderung;
    },
};

/** Der Quelltext der Bibliothek zum Hineinspringen: Er steckt im Compiler (oida --bibliothek listen). */
const bibliothekTexte = {
    async provideTextDocumentContent(uri) {
        const compiler = findeCompiler();
        if (!compiler) {
            return '';
        }
        const antwort = await frage(compiler, ['--bibliothek', path.basename(uri.path, '.oida')]);
        return antwort.code === 0 ? antwort.ausgabe : `# ${antwort.meldungen.trim()}\n`;
    },
};

// ----------------------------------------------------- Übersetzen und Starten

async function ausfuehren(nurUebersetzen, testen = false) {
    const editor = vscode.window.activeTextEditor;
    if (!editor || !istOida(editor.document)) {
        vscode.window.showInformationMessage('Moch zerst a .oida-Datei auf.');
        return undefined;
    }
    const dokument = editor.document;
    if (dokument.isUntitled || dokument.uri.scheme !== 'file') {
        vscode.window.showInformationMessage('Speicher de Datei zerst o (mit .oida am End).');
        return undefined;
    }
    if (dokument.isDirty && !(await dokument.save())) {
        return undefined;
    }
    const compiler = findeCompiler();
    if (!compiler) {
        await compilerFehlt(true);
        return undefined;
    }

    const datei = dokument.uri.fsPath;
    // Tests: "oida test datei" lässt die TESTFOI-Blöcke der Datei laufen (und baut nichts in den Ordner).
    const argumente = testen ? ['test', datei, ...woerterbuchArgumente()] : [datei, ...woerterbuchArgumente()];
    if (!nurUebersetzen && !testen) {
        // Beim Starten kommt das Programm in den Temp-Ordner, damit der eigene Ordner sauber bleibt.
        const ordner = path.join(os.tmpdir(), 'oida-vscode');
        fs.mkdirSync(ordner, { recursive: true });
        argumente.push('-o', path.join(ordner, path.basename(datei, path.extname(datei)) + (process.platform === 'win32' ? '.exe' : '')), '--renn');
    }
    const aufgabe = new vscode.Task(
        { type: 'oida' },
        vscode.TaskScope.Workspace,
        testen ? 'Tests' : nurUebersetzen ? 'Übersetzen' : path.basename(datei),
        'OIDA',
        new vscode.ProcessExecution(compiler, argumente, { cwd: path.dirname(datei) }),
        [],
    );
    aufgabe.presentationOptions = {
        reveal: vscode.TaskRevealKind.Always,
        panel: vscode.TaskPanelKind.Shared,
        clear: true,
        showReuseMessage: false,
        focus: false,
    };
    return vscode.tasks.executeTask(aufgabe);
}

// ------------------------------------------------------------------- Debugger
//
// F5 übersetzt die Datei mit  oida --debug  (dann stehen Zeilen, Namen und Variablen im
// Programm) und startet sie unter lldb-dap: dem Programm, über das VS Code mit dem Debugger
// lldb redet. Wo es liegt, weiß der Compiler (oida --debugger); bei llvm-mingw ist es dabei.
// Wie die Werte von OIDA aussehen (Texte, Listen, Objekte), sagt dem Debugger oida_lldb.py.

/** Wo lldb-dap liegt; steht fest, bevor VS Code den Debugger startet (siehe debugEinstellungen). */
let debuggerPfad = '';

/** Startet den Compiler und sammelt, was er sagt: { code, ausgabe, meldungen }. */
function frage(compiler, argumente, arbeitsordner) {
    return new Promise((fertig) => {
        cp.execFile(compiler, argumente, { cwd: arbeitsordner, windowsHide: true, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 },
            (fehler, ausgabe, meldungen) => {
                const code = !fehler ? 0 : typeof fehler.code === 'number' ? fehler.code : -1;
                fertig({ code, ausgabe: String(ausgabe || ''), meldungen: String(meldungen || '') || (code === -1 ? fehler.message : '') });
            });
    });
}

/** Der Pfad von lldb-dap, oder `{ fehlt: "warum" }`. */
async function findeDebugger(compiler) {
    const antwort = await frage(compiler, ['--debugger']);
    const pfad = antwort.ausgabe.trim();
    if (antwort.code === 0 && istDatei(pfad)) {
        return { pfad };
    }
    return { fehlt: antwort.meldungen.trim() || 'Heast! I find kan Debugger (lldb-dap).' };
}

/** Wohin das Programm für den Debugger kommt: in den Temp-Ordner, neben das von "Starten". */
function debugProgramm(datei) {
    const ordner = path.join(os.tmpdir(), 'oida-vscode');
    fs.mkdirSync(ordner, { recursive: true });
    return path.join(ordner, path.basename(datei, path.extname(datei)) + '-debug' + (process.platform === 'win32' ? '.exe' : ''));
}

const debugEinstellungen = {
    /** F5 ohne launch.json: die Datei, die gerade offen ist. */
    resolveDebugConfiguration(ordner, einstellungen) {
        if (!einstellungen.type && !einstellungen.request && !einstellungen.name) {
            const editor = vscode.window.activeTextEditor;
            if (!editor || !istOida(editor.document)) {
                vscode.window.showInformationMessage('Moch zerst a .oida-Datei auf.');
                return undefined;
            }
            return { type: 'oida', request: 'launch', name: path.basename(editor.document.fileName), program: editor.document.fileName };
        }
        return einstellungen;
    },

    /** Vor dem Start: übersetzen, und aus der .oida-Datei wird das, was lldb-dap braucht. */
    async resolveDebugConfigurationWithSubstitutedVariables(ordner, einstellungen) {
        const datei = einstellungen.program;
        if (!datei || !istDatei(datei)) {
            vscode.window.showErrorMessage(`Heast! De Datei ${datei || ''} gibt's ned. Bei "program" ghört a .oida-Datei hin.`);
            return undefined;
        }
        for (const dokument of vscode.workspace.textDocuments) {
            if (istOida(dokument) && dokument.isDirty && !dokument.isUntitled && !(await dokument.save())) {
                return undefined;
            }
        }
        const compiler = findeCompiler();
        if (!compiler) {
            await compilerFehlt(true);
            return undefined;
        }
        const gefunden = await findeDebugger(compiler);
        if (!gefunden.pfad) {
            vscode.window.showWarningMessage(gefunden.fehlt);
            return undefined;
        }
        const programm = debugProgramm(datei);
        const gebaut = await vscode.window.withProgress(
            { location: vscode.ProgressLocation.Window, title: 'OIDA: übersetz fia\'n Debugger ...' },
            () => frage(compiler, [datei, '--debug', '-o', programm, ...woerterbuchArgumente()], path.dirname(datei)));
        if (gebaut.code !== 0) {
            // Die Fehler stehen auch im Editor (rot unterstrichen); hier, was der Compiler dazu sagt.
            const meldungen = gebaut.meldungen.trim() || `Der Compiler hot mit Code ${gebaut.code} aufghört.`;
            protokoll.appendLine(meldungen);
            protokoll.show(true);
            const zeilen = meldungen.split(/\r?\n/);
            vscode.window.showErrorMessage(`OIDA: ${zeilen[zeilen.length - 1]} (Schau ins Protokoll "OIDA".)`);
            return undefined;
        }
        debuggerPfad = gefunden.pfad;
        const formen = path.join(ordnerDerErweiterung, 'oida_lldb.py').replace(/\\/g, '/');
        return {
            type: 'oida',
            request: 'launch',
            name: einstellungen.name || path.basename(datei),
            program: programm,
            args: einstellungen.args || [],
            cwd: einstellungen.cwd || path.dirname(datei),
            env: einstellungen.env || {},
            // Im Terminal, damit das Programm aussieht wie sonst und LIES etwas zu lesen bekommt.
            console: einstellungen.console || 'integratedTerminal',
            stopOnEntry: false,
            initCommands: [`command script import "${formen}"`],
        };
    },
};

const debugAdapter = {
    createDebugAdapterDescriptor() {
        return new vscode.DebugAdapterExecutable(debuggerPfad, []);
    },
};

/** F5: mit dem Debugger starten. Gibt es keinen, startet das Programm ohne. */
async function debuggen() {
    const editor = vscode.window.activeTextEditor;
    if (!editor || !istOida(editor.document)) {
        vscode.window.showInformationMessage('Moch zerst a .oida-Datei auf.');
        return false;
    }
    const dokument = editor.document;
    if (dokument.isUntitled || dokument.uri.scheme !== 'file') {
        vscode.window.showInformationMessage('Speicher de Datei zerst o (mit .oida am End).');
        return false;
    }
    const compiler = findeCompiler();
    if (!compiler) {
        await compilerFehlt(true);
        return false;
    }
    const gefunden = await findeDebugger(compiler);
    if (!gefunden.pfad) {
        if (!gezeigt.has('debugger')) {
            gezeigt.add('debugger');
            vscode.window.showWarningMessage(`${gefunden.fehlt} I start des Programm ohne Debugger.`);
        }
        await ausfuehren(false);
        return false;
    }
    return vscode.debug.startDebugging(vscode.workspace.getWorkspaceFolder(dokument.uri), {
        type: 'oida',
        request: 'launch',
        name: path.basename(dokument.fileName),
        program: dokument.fileName,
    });
}

async function woerterbuchOeffnen() {
    const editor = vscode.window.activeTextEditor;
    const antwort = editor && istOida(editor.document)
        ? await untersuche(editor.document)
        : await frageCompiler('', undefined);
    if (!antwort) {
        return;
    }
    if (istDatei(antwort.woerterbuch)) {
        await vscode.window.showTextDocument(vscode.Uri.file(antwort.woerterbuch));
    } else {
        vscode.window.showInformationMessage(
            'Es gilt des Wörterbuch, des in da oida.exe eingebaut is. '
            + 'Leg a woerterbuch.txt neben de oida.exe, dann kaunst as ändern.',
        );
    }
}

// --------------------------------------------------------------------- Anfang

/**
 * Formatieren (Rechtsklick > Dokument formatieren, oder beim Speichern): Der Text geht an
 * oida --formatier  und kommt in Form zurück. Geht es nicht sicher, bleibt alles, wie es ist.
 */
const formatierer = {
    provideDocumentFormattingEdits(dokument) {
        const compiler = findeCompiler();
        if (!compiler) {
            compilerFehlt(false);
            return [];
        }
        return new Promise((fertig) => {
            const text = dokument.getText();
            let ausgabe = '';
            let meldungen = '';
            let prozess;
            try {
                // Der Dateiname sagt dem Compiler, welche Wörter gelten (.eoida: englische).
                const woher = dokument.isUntitled ? [] : [dokument.fileName];
                prozess = cp.spawn(compiler, ['--formatier', ...woerterbuchArgumente(), ...woher], { windowsHide: true });
            } catch (e) {
                melde(`I kaun ${compiler} ned startn: ${e.message}`);
                fertig([]);
                return;
            }
            const uhr = setTimeout(() => prozess.kill(), 10000);
            prozess.stdout.setEncoding('utf8').on('data', (stueck) => { ausgabe += stueck; });
            prozess.stderr.setEncoding('utf8').on('data', (stueck) => { meldungen += stueck; });
            prozess.on('error', () => { clearTimeout(uhr); fertig([]); });
            prozess.on('close', (code) => {
                clearTimeout(uhr);
                if (code !== 0) {
                    // Zum Beispiel ein Block, der nicht zugeht: Dann wird nichts verändert.
                    melde(meldungen.trim() || 'Des Zammrama is ned gaunga.');
                    fertig([]);
                    return;
                }
                if (ausgabe === text) {
                    fertig([]);
                    return;
                }
                const alles = new vscode.Range(dokument.positionAt(0), dokument.positionAt(text.length));
                fertig([vscode.TextEdit.replace(alles, ausgabe)]);
            });
            prozess.stdin.end(text, 'utf8');
        });
    },
};

function activate(kontext) {
    ordnerDerErweiterung = kontext.extensionPath;
    fehlerListe = vscode.languages.createDiagnosticCollection('oida');
    protokoll = vscode.window.createOutputChannel('OIDA');
    const sprache = [{ language: 'oida' }, { language: 'eoida' }];

    kontext.subscriptions.push(
        fehlerListe,
        protokoll,
        tokensGeaendert,
        vscode.languages.registerDocumentSemanticTokensProvider(sprache, einfaerber, LEGENDE),
        // Der Punkt löst die Vorschläge auch aus: punkt.| und Ampl.|
        vscode.languages.registerCompletionItemProvider(sprache, vorschlaege, '.'),
        vscode.languages.registerDefinitionProvider(sprache, zurDefinition),
        vscode.languages.registerHoverProvider(sprache, schwebeText),
        vscode.languages.registerReferenceProvider(sprache, verweise),
        vscode.languages.registerRenameProvider(sprache, umbenenner),
        vscode.languages.registerDocumentFormattingEditProvider(sprache, formatierer),
        vscode.workspace.registerTextDocumentContentProvider(BIBLIOTHEK, bibliothekTexte),
        vscode.commands.registerCommand('oida.starten', () => ausfuehren(false)),
        vscode.commands.registerCommand('oida.uebersetzen', () => ausfuehren(true)),
        vscode.commands.registerCommand('oida.testen', () => ausfuehren(false, true)),
        vscode.commands.registerCommand('oida.debuggen', debuggen),
        vscode.debug.registerDebugConfigurationProvider('oida', debugEinstellungen),
        vscode.debug.registerDebugAdapterDescriptorFactory('oida', debugAdapter),
        vscode.commands.registerCommand('oida.compilerAussuchen', compilerAussuchen),
        vscode.commands.registerCommand('oida.woerterbuchOeffnen', woerterbuchOeffnen),
        vscode.workspace.onDidOpenTextDocument(zeigeFehler),
        vscode.workspace.onDidChangeTextDocument((e) => {
            if (istOida(e.document)) {
                zeigeFehlerBald(e.document);
            }
        }),
        vscode.workspace.onDidCloseTextDocument((dokument) => {
            const schluessel = dokument.uri.toString();
            clearTimeout(wartend.get(schluessel));
            wartend.delete(schluessel);
            antworten.delete(schluessel);
            fehlerListe.delete(dokument.uri);
        }),
        // Wörterbuch gespeichert: alles neu einfärben und prüfen.
        vscode.workspace.onDidSaveTextDocument((dokument) => {
            const name = path.basename(dokument.uri.fsPath).toLowerCase();
            const eigenes = einstellung('woerterbuch');
            if (name === 'woerterbuch.txt' || (eigenes && path.resolve(eigenes) === dokument.uri.fsPath)) {
                allesNeu();
            }
        }),
        vscode.workspace.onDidChangeConfiguration((e) => {
            if (e.affectsConfiguration('oida')) {
                allesNeu();
            }
        }),
        vscode.workspace.onDidGrantWorkspaceTrust(allesNeu),
    );

    for (const dokument of vscode.workspace.textDocuments) {
        zeigeFehler(dokument);
    }
}

function deactivate() {
    for (const uhr of wartend.values()) {
        clearTimeout(uhr);
    }
}

module.exports = { activate, deactivate };
