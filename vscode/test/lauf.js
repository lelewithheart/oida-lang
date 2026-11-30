// Test der Erweiterung in einem echten VS Code.
//
// VS Code lädt diese Datei, wenn man es mit --extensionTestsPath startet
// (das macht testen.ps1) und ruft run() auf. Schlägt etwas fehl, hört
// VS Code mit einem Fehlercode auf. Der Bericht landet in der Datei aus
// der Umgebungsvariable OIDA_TESTBERICHT.
//
// Geöffnet sein muss der Projektordner (dort liegen beispiele/ und target/).
'use strict';

const vscode = require('vscode');
const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');

const bericht = [];
const wurzel = vscode.workspace.workspaceFolders[0].uri.fsPath;
const arbeit = fs.mkdtempSync(path.join(os.tmpdir(), 'oida-vscode-test-'));

function warte(ms) {
    return new Promise((fertig) => setTimeout(fertig, ms));
}

/** Fragt so lange nach, bis `pruefung` etwas Wahres liefert (höchstens `ms`). */
async function bis(wofuer, pruefung, ms = 15000) {
    const ende = Date.now() + ms;
    for (;;) {
        const ergebnis = await pruefung();
        if (ergebnis) {
            return ergebnis;
        }
        if (Date.now() > ende) {
            throw new Error(`Zeit abgelaufen: ${wofuer}`);
        }
        await warte(100);
    }
}

async function oeffne(datei) {
    const dokument = await vscode.workspace.openTextDocument(datei);
    await vscode.window.showTextDocument(dokument);
    return dokument;
}

function schreibe(name, inhalt) {
    const datei = path.join(arbeit, name);
    fs.writeFileSync(datei, inhalt, 'utf8');
    return datei;
}

/** Die eingefärbten Wörter eines Dokuments als Liste von [zeile, spalte, laenge, art]. */
async function tokens(dokument) {
    const legende = await vscode.commands.executeCommand(
        'vscode.provideDocumentSemanticTokensLegend', dokument.uri);
    const antwort = await vscode.commands.executeCommand(
        'vscode.provideDocumentSemanticTokens', dokument.uri);
    assert.ok(legende && antwort, 'keine Antwort vom Einfärber');
    const liste = [];
    let zeile = 0;
    let spalte = 0;
    for (let i = 0; i < antwort.data.length; i += 5) {
        zeile += antwort.data[i];
        spalte = antwort.data[i] === 0 ? spalte + antwort.data[i + 1] : antwort.data[i + 1];
        liste.push([zeile, spalte, antwort.data[i + 2], legende.tokenTypes[antwort.data[i + 3]]]);
    }
    return liste;
}

/** Führt einen Befehl aus, der eine Aufgabe startet, und wartet auf deren Ende. */
async function laufenLassen(befehl) {
    const ende = new Promise((fertig) => {
        const abo = vscode.tasks.onDidEndTaskProcess((e) => {
            if (e.execution.task.source === 'OIDA') {
                abo.dispose();
                fertig(e.exitCode);
            }
        });
    });
    const gestartet = await vscode.commands.executeCommand(befehl);
    assert.ok(gestartet, `${befehl} hat nichts gestartet`);
    return Promise.race([
        ende,
        warte(90000).then(() => { throw new Error(`Zeit abgelaufen: ${befehl}`); }),
    ]);
}

/**
 * Hört bei der nächsten Sitzung des Debuggers mit: was er meldet (angehalten, beendet), und
 * fragt ihn so, wie VS Code es für die Ansicht "Variablen" tut.
 */
function debugSitzung() {
    const meldungen = [];
    let sitzung;
    const abo = vscode.debug.registerDebugAdapterTrackerFactory('oida', {
        createDebugAdapterTracker(s) {
            sitzung = s;
            return {
                onDidSendMessage(m) {
                    if (m.type === 'event' && ['stopped', 'exited', 'terminated'].includes(m.event)) {
                        meldungen.push(m);
                    }
                },
            };
        },
    });
    const naechste = (art, ms = 60000) => bis(`Debugger meldet "${art}"`, () => {
        const i = meldungen.findIndex((m) => m.event === art);
        return i >= 0 ? meldungen.splice(i, 1)[0] : null;
    }, ms);
    let faden = 0;
    const angehalten = async () => {
        const halt = await naechste('stopped');
        faden = halt.body.threadId;
        const stapel = await sitzung.customRequest('stackTrace', { threadId: faden });
        return { grund: halt.body.reason, rahmen: stapel.stackFrames };
    };
    return {
        angehalten,
        async schritt(art) {
            await sitzung.customRequest(art, { threadId: faden });
            return angehalten();
        },
        /** Die Variablen eines Rahmens (was dort "Locals" heißt). */
        async variablen(rahmen) {
            const bereiche = await sitzung.customRequest('scopes', { frameId: rahmen });
            const lokal = bereiche.scopes.find((b) => b.name.startsWith('Local'));
            return (await sitzung.customRequest('variables', { variablesReference: lokal.variablesReference })).variables;
        },
        async kinder(variable) {
            assert.ok(variable && variable.variablesReference > 0, 'lässt sich nicht aufklappen');
            return (await sitzung.customRequest('variables', { variablesReference: variable.variablesReference })).variables;
        },
        async wert(ausdruck, rahmen) {
            return (await sitzung.customRequest('evaluate', { expression: ausdruck, frameId: rahmen, context: 'hover' })).result;
        },
        /** Lässt das Programm weiterlaufen (wenn es steht) und gibt zurück, mit welchem Code es aufhört. */
        async bisZumEnde() {
            if (faden) {
                await sitzung.customRequest('continue', { threadId: faden });
                faden = 0;
            }
            return (await naechste('exited')).body.exitCode;
        },
        async aufraeumen() {
            abo.dispose();
            if (vscode.debug.activeDebugSession) {
                await vscode.debug.stopDebugging();
            }
            await bis('Debugger ist zu', () => !vscode.debug.activeDebugSession);
        },
    };
}

/** Das Programm für Springen, Drüberfahren und Umbenennen; die Zeilen zählen ab 0. */
const SPRINGEN = [
    'BRAUCH listen OIDA',                                               // 0
    'STRUKTUR Punkt',
    '    x ZOI',
    'PASST SCHO',
    'KLASSE Viech',
    '    nam KETTN',                                                    // 5
    '    FUNKTIAUN sog(wia_oft ZOI) GIBT ZRUCK KETTN',
    '        GIB ZRUCK MEI.nam OIDA',
    '    PASST SCHO',
    'PASST SCHO',
    'KLASSE Hund ERBT VON Viech',                                       // 10
    '    FUNKTIAUN sog(wia_oft ZOI) GIBT ZRUCK KETTN',
    '        GIB ZRUCK "Wuff" OIDA',
    '    PASST SCHO',
    'PASST SCHO',
    '# Mocht aus ana Zoi des Dopplte.',                                 // 15
    'FUNKTIAUN dopplt(n ZOI) GIBT ZRUCK ZOI',
    '    GIB ZRUCK n * 2 OIDA',
    'PASST SCHO',
    'SOG AU wert = dopplt(3) OIDA',
    'SOG AU p = Punkt(wert) OIDA',                                      // 20
    'SOG AU h = Hund("Rex") OIDA',
    'SOG AU zoin = [1, 2] OIDA',
    'SCHREIB($"Wert {wert} und {p.x}", summe(zoin), h.sog(1)) OIDA',
    '',
];

const pruefungen = {
    async 'Erweiterung wird geladen und .oida erkannt'() {
        const dokument = await oeffne(path.join(wurzel, 'beispiele', 'fizzbuzz.oida'));
        assert.strictEqual(dokument.languageId, 'oida');
        const erweiterung = vscode.extensions.getExtension('lelewithheart.oida');
        assert.ok(erweiterung, 'Erweiterung lelewithheart.oida ist nicht da');
        await bis('Erweiterung aktiv', () => erweiterung.isActive);
    },

    async 'Programm ohne Fehler hat keine Fehler'() {
        const dokument = await oeffne(path.join(wurzel, 'beispiele', 'noten.oida'));
        const liste = await tokens(dokument); // erst wenn der Compiler geantwortet hat
        assert.ok(liste.length > 50, `nur ${liste.length} Wörter eingefärbt`);
        await warte(500);
        assert.deepStrictEqual(vscode.languages.getDiagnostics(dokument.uri), []);
    },

    async 'Klassen, Methoden und Felder werden eingefärbt'() {
        const dokument = await oeffne(schreibe('klasse.oida',
            'KLASSE Wesen\n    lebn ZOI = 3\n    FUNKTIAUN sog()\n        SCHREIB(SÖWA.lebn) OIDA\n    PASST SCHO\n'
            + 'PASST SCHO\nSOG AU w = Wesen() OIDA\nw.sog() OIDA\n'));
        const liste = await tokens(dokument);
        const art = (zeile, spalte) => (liste.find((t) => t[0] === zeile && t[1] === spalte) || [])[3];
        assert.strictEqual(art(0, 0), 'keyword');    // KLASSE
        assert.strictEqual(art(0, 7), 'type');       // Wesen, wo die Klasse steht
        assert.strictEqual(art(6, 11), 'type');      // Wesen() beim Anlegen
        assert.strictEqual(art(3, 16), 'keyword');   // SÖWA
        assert.strictEqual(art(3, 21), 'property');  // .lebn
        assert.strictEqual(art(7, 0), 'variable');   // w
        assert.strictEqual(art(7, 2), 'function');   // .sog()
        await warte(500);
        assert.deepStrictEqual(vscode.languages.getDiagnostics(dokument.uri), []);
    },

    async 'BRAUCH holt andere Dateien und die Bibliothek dazu'() {
        schreibe('teil.oida', 'KLASSE Wesen\n    name KETTN\nPASST SCHO\n');
        const dokument = await oeffne(schreibe('haupt.oida',
            'BRAUCH "teil.oida" OIDA\nBRAUCH listen OIDA\nSOG AU w = Wesen("Hansi") OIDA\n'
            + 'SCHREIB(summe([1, 2]), w.name) OIDA\n'));
        const liste = await tokens(dokument);
        const art = (zeile, spalte) => (liste.find((t) => t[0] === zeile && t[1] === spalte) || [])[3];
        assert.strictEqual(art(0, 0), 'keyword');   // BRAUCH
        assert.strictEqual(art(2, 11), 'type');     // Wesen aus der anderen Datei
        await warte(500);
        assert.deepStrictEqual(vscode.languages.getDiagnostics(dokument.uri), []);
    },

    async 'Ein Fehler in einer dazugeholten Datei steht beim BRAUCH'() {
        schreibe('kaputt.oida', 'FUNKTIAUN hoib(x ZOI) GIBT ZRUCK ZOI\n    GIB ZRUCK x + "a" OIDA\nPASST SCHO\n');
        const dokument = await oeffne(schreibe('haupt2.oida', '# oben\nBRAUCH "kaputt.oida" OIDA\nSCHREIB(hoib(2)) OIDA\n'));
        const fehler = await bis('Fehler erscheint', () => {
            const liste = vscode.languages.getDiagnostics(dokument.uri);
            return liste.length > 0 ? liste : null;
        });
        assert.strictEqual(fehler.length, 1);
        assert.ok(/kaputt\.oida, Zeile 2: A ZOI \+ a KETTN\?/.test(fehler[0].message), fehler[0].message);
        assert.strictEqual(fehler[0].range.start.line, 1);
    },

    async 'Fehlendes OIDA wird unterstrichen'() {
        const dokument = await oeffne(schreibe('fehler.oida', 'SOG AU alter = 17\nSCHREIB(alter) OIDA\n'));
        const fehler = await bis('Fehler erscheint', () => {
            const liste = vscode.languages.getDiagnostics(dokument.uri);
            return liste.length > 0 ? liste : null;
        });
        assert.strictEqual(fehler.length, 1);
        assert.strictEqual(fehler[0].message, 'Heast, wo is des OIDA?');
        assert.strictEqual(fehler[0].severity, vscode.DiagnosticSeverity.Error);
        const b = fehler[0].range;
        assert.deepStrictEqual([b.start.line, b.start.character, b.end.line, b.end.character], [0, 15, 0, 17]);
    },

    async 'Nach dem Ausbessern verschwindet der Fehler'() {
        const dokument = vscode.window.activeTextEditor.document;
        assert.ok(dokument.fileName.endsWith('fehler.oida'));
        const aenderung = new vscode.WorkspaceEdit();
        aenderung.insert(dokument.uri, new vscode.Position(0, 17), ' OIDA');
        assert.ok(await vscode.workspace.applyEdit(aenderung));
        await bis('Fehler verschwindet', () => vscode.languages.getDiagnostics(dokument.uri).length === 0);
    },

    async 'Mehrere Typfehler auf einmal'() {
        const dokument = await oeffne(schreibe('typen.oida',
            'SOG AU alter = 17 OIDA\nalter = "siebzehn" OIDA\nSCHREIB(wos) OIDA\n'));
        const fehler = await bis('zwei Fehler', () => {
            const liste = vscode.languages.getDiagnostics(dokument.uri);
            return liste.length === 2 ? liste : null;
        });
        assert.deepStrictEqual(fehler.map((f) => f.message).sort(), [
            "'alter' is a ZOI, do kaunst ka KETTN einetuan.",
            "'wos' kenn i ned. Host des mit SOG AU augsogt?",
        ]);
    },

    async 'Eine .eoida-Datei hat englische Wörter'() {
        const dokument = await oeffne(schreibe('englisch.eoida', 'LET age = 17\nPRINT(age) DUDE\n'));
        assert.strictEqual(dokument.languageId, 'eoida');
        const fehler = await bis('Fehler erscheint', () => {
            const liste = vscode.languages.getDiagnostics(dokument.uri);
            return liste.length > 0 ? liste : null;
        });
        assert.deepStrictEqual(fehler.map((f) => f.message), ['Heast, wo is des DUDE?']);
        const aenderung = new vscode.WorkspaceEdit();
        aenderung.insert(dokument.uri, new vscode.Position(0, 12), ' DUDE');
        assert.ok(await vscode.workspace.applyEdit(aenderung));
        await bis('Fehler verschwindet', () => vscode.languages.getDiagnostics(dokument.uri).length === 0);
        const liste = await tokens(dokument);
        assert.ok(liste.some(([z, s, , art]) => z === 0 && s === 0 && art === 'keyword'), JSON.stringify(liste)); // LET
        // Formatieren mit denselben Wörtern.
        const umbau = new vscode.WorkspaceEdit();
        umbau.replace(dokument.uri, new vscode.Range(0, 0, dokument.lineCount, 0), 'if TRUE then\nprint(1) dude\nend\n');
        assert.ok(await vscode.workspace.applyEdit(umbau));
        const aenderungen = await bis('Formatieren', async () => {
            const l = await vscode.commands.executeCommand('vscode.executeFormatDocumentProvider', dokument.uri, { tabSize: 4, insertSpaces: true });
            return l && l.length > 0 ? l : null;
        });
        const bearbeitung = new vscode.WorkspaceEdit();
        bearbeitung.set(dokument.uri, aenderungen);
        await vscode.workspace.applyEdit(bearbeitung);
        assert.strictEqual(dokument.getText(), 'IF TRUE THEN\n    PRINT(1) DUDE\nEND\n');
    },

    async 'Wörter werden nach ihrer Art eingefärbt'() {
        const dokument = await oeffne(schreibe('farben.oida',
            'SOG AU größe = 5 OIDA\nSCHREIB(hoch(größe), "ä", WOAHR, ZOI(1.5)) OIDA\n'));
        assert.deepStrictEqual(await tokens(dokument), [
            [0, 0, 6, 'keyword'], [0, 7, 5, 'variable'], [0, 15, 1, 'number'], [0, 17, 4, 'endwort'],
            [1, 0, 7, 'keyword'], [1, 8, 4, 'function'], [1, 13, 5, 'variable'], [1, 21, 3, 'string'],
            [1, 26, 5, 'wahrheitswert'], [1, 33, 3, 'type'], [1, 37, 3, 'number'], [1, 43, 4, 'endwort'],
        ]);
    },

    async 'Vorschläge kommen aus dem Wörterbuch'() {
        const dokument = await oeffne(schreibe('vorschlag.oida', 'SO\nSOG A\n'));
        const hole = async (zeile, spalte) => {
            const liste = await vscode.commands.executeCommand(
                'vscode.executeCompletionItemProvider', dokument.uri, new vscode.Position(zeile, spalte));
            return liste.items.filter((e) => (e.detail || '').startsWith('OIDA'));
        };
        const erste = (await hole(0, 2)).map((e) => e.label);
        for (const wort of ['SOG AU', 'SOLONG', 'PASST SCHO', 'KETTN', 'OIDA']) {
            assert.ok(erste.includes(wort), `${wort} fehlt in den Vorschlägen: ${erste.join(', ')}`);
        }
        // "SOG A|" -> "SOG AU": der schon getippte Anfang wird ersetzt.
        const sogAu = (await hole(1, 5)).find((e) => e.label === 'SOG AU');
        assert.ok(sogAu && sogAu.range, 'SOG AU hat keinen Bereich');
        const bereich = sogAu.range.start ? sogAu.range : sogAu.range.inserting;
        assert.deepStrictEqual([bereich.start.character, bereich.end.character], [0, 5]);
    },

    async 'Wer klein tippt, bekommt kleine Vorschläge und Bausteine'() {
        const hole = async (dokument, zeile, spalte) => {
            const liste = await vscode.commands.executeCommand(
                'vscode.executeCompletionItemProvider', dokument.uri, new vscode.Position(zeile, spalte));
            return liste.items.filter((e) => (e.detail || '').startsWith('OIDA'));
        };
        // Was eingesetzt würde: der eigene Text, sonst die Beschriftung.
        const text = (e) => {
            if (e.insertText) {
                return typeof e.insertText === 'string' ? e.insertText : e.insertText.value;
            }
            return typeof e.label === 'string' ? e.label : e.label.label;
        };
        const baustein = (liste, kuerzel) =>
            liste.find((e) => e.kind === vscode.CompletionItemKind.Snippet && e.filterText === kuerzel);

        // Klein getippt: Wörter und Bausteine kommen klein, Platzhalter wie "Name" bleiben.
        const klein = await oeffne(schreibe('klein.oida', 'so\nsog a\nwenn\nklasse\n'));
        const erste = (await hole(klein, 0, 2)).map(text);
        for (const wort of ['sog au', 'solong', 'passt scho']) {
            assert.ok(erste.includes(wort), `${wort} fehlt: ${erste.join(', ')}`);
        }
        assert.ok(!erste.includes('SOG AU') && !erste.includes('SOLONG'), `groß trotz klein getippt: ${erste.join(', ')}`);
        const sogAu = (await hole(klein, 1, 5)).find((e) => e.label === 'sog au');
        assert.ok(sogAu && sogAu.range, 'sog au hat keinen Bereich');
        const wenn = baustein(await hole(klein, 2, 4), 'wenn');
        assert.ok(wenn, 'der Baustein wenn fehlt');
        assert.strictEqual(text(wenn), 'wenn ${1:bedingung} daun\n\t$0\npasst scho');
        const klasse = text(baustein(await hole(klein, 3, 6), 'klasse'));
        assert.ok(klasse.startsWith('klasse ${1:Name}\n\t${2:feld} ${3:zoi}'), klasse);

        // Groß getippt: alles wie bisher.
        const gross = await oeffne(schreibe('gross.oida', 'SO\nWENN\n'));
        assert.ok((await hole(gross, 0, 2)).map(text).includes('SOG AU'));
        assert.strictEqual(text(baustein(await hole(gross, 1, 4), 'wenn')), 'WENN ${1:bedingung} DAUN\n\t$0\nPASST SCHO');

        // Noch nichts getippt: Es zählt, wie die Datei bisher geschrieben ist.
        const leer = await oeffne(schreibe('leer.oida', 'sog au a = 1 oida\nschreib(a) oida\n\n'));
        const amAnfang = (await hole(leer, 2, 0)).map(text);
        assert.ok(amAnfang.includes('wenn') && !amAnfang.includes('WENN'), `in einer klein geschriebenen Datei: ${amAnfang.slice(0, 8).join(', ')}`);

        // Die Einstellung geht vor.
        const einstellungen = vscode.workspace.getConfiguration('oida');
        await einstellungen.update('schreibweise', 'klein', vscode.ConfigurationTarget.Global);
        try {
            assert.ok((await hole(gross, 0, 2)).map(text).includes('sog au'), 'Einstellung klein, aber groß vorgeschlagen');
        } finally {
            await einstellungen.update('schreibweise', undefined, vscode.ConfigurationTarget.Global);
        }
        await einstellungen.update('schreibweise', 'GROSS', vscode.ConfigurationTarget.Global);
        try {
            assert.ok((await hole(klein, 0, 2)).map(text).includes('SOG AU'), 'Einstellung GROSS, aber klein vorgeschlagen');
        } finally {
            await einstellungen.update('schreibweise', undefined, vscode.ConfigurationTarget.Global);
        }
    },

    async 'Eigene Funktionen, Felder und Werte werden vorgeschlagen'() {
        // Die letzten drei Zeilen sind unfertig, so wie beim Tippen.
        const dokument = await oeffne(schreibe('namen.oida', [
            'BRAUCH mathe OIDA',
            '# Zählt zusammen.',
            'FUNKTIAUN zamm_zöhn(a ZOI, b ZOI) GIBT ZRUCK ZOI',
            '    GIB ZRUCK a + b OIDA',
            'PASST SCHO',
            'AUFZÖHLUNG Ampl',
            '    ROT, GRÜN',
            'PASST SCHO',
            'STRUKTUR Punkt',
            '    links ZOI',
            'PASST SCHO',
            'SOG AU eck = Punkt(1) OIDA',
            'za',
            'SOG AU a = Ampl.',
            'eck.',
            'SCHREIB(zamm())',
            '',
        ].join('\n')));
        const hole = async (zeile, spalte) => {
            const liste = await vscode.commands.executeCommand(
                'vscode.executeCompletionItemProvider', dokument.uri, new vscode.Position(zeile, spalte));
            return liste.items.filter((e) => e.kind !== vscode.CompletionItemKind.Text);
        };
        const name = (e) => (typeof e.label === 'string' ? e.label : e.label.label);
        const finde = (liste, wie) => liste.find((e) => name(e) === wie);
        const K = vscode.CompletionItemKind;

        // Mitten im Programm: die eigene Funktion mit ihren Parametern, eine aus der Bibliothek, Typen, Variablen.
        const frei = await hole(12, 2);
        const eigene = finde(frei, 'zamm_zöhn');
        assert.ok(eigene, `zamm_zöhn fehlt: ${frei.map(name).slice(0, 30).join(', ')}`);
        assert.strictEqual(eigene.kind, K.Function);
        assert.strictEqual(eigene.insertText.value, 'zamm_zöhn(${1:a}, ${2:b})');
        assert.strictEqual(eigene.detail, 'zamm_zöhn(a ZOI, b ZOI) GIBT ZRUCK ZOI');
        // (VS Code schreibt Leerzeichen in der Erklärung als &nbsp;.)
        assert.ok(eigene.documentation.value.replace(/&nbsp;/g, ' ').includes('Zählt zusammen.'), eigene.documentation.value);
        const klemm = finde(frei, 'klemm');
        assert.ok(klemm && klemm.label.description === 'mathe', 'klemm aus der Bibliothek mathe fehlt');
        assert.strictEqual(finde(frei, 'Punkt').kind, K.Class);
        assert.strictEqual(finde(frei, 'eck').kind, K.Variable);
        // Die Wörter der Sprache sind weiter dabei (klein, weil "za" klein getippt ist).
        assert.ok(finde(frei, 'sog au'), 'die Wörter der Sprache sind weg');
        assert.ok(!finde(frei, 'links') && !finde(frei, 'ROT'), 'Felder und Werte gehören hinter einen Punkt');
        // Was nicht dazugeholt ist, wird auch nicht vorgeschlagen.
        assert.ok(!finde(frei, 'sortiert'), 'sortiert kommt, obwohl listen nicht dazugeholt ist');

        // Hinter dem Namen einer Aufzählung: genau ihre Werte.
        const werte = await hole(13, 16);
        assert.deepStrictEqual(werte.map(name).sort(), ['GRÜN', 'ROT']);
        assert.strictEqual(werte[0].kind, K.EnumMember);

        // Hinter einem anderen Punkt: Felder (und Methoden), aber keine Funktionen und Wörter.
        const glieder = await hole(14, 4);
        assert.strictEqual(finde(glieder, 'links').kind, K.Field);
        assert.ok(!finde(glieder, 'zamm_zöhn') && !finde(glieder, 'SOG AU') && !finde(glieder, 'sog au'), glieder.map(name).join(', '));

        // Steht die Klammer schon da, kommt nur der Name.
        const mitKlammer = finde(await hole(15, 12), 'zamm_zöhn');
        assert.ok(mitKlammer, 'zamm_zöhn fehlt vor der Klammer');
        const eingesetzt = !mitKlammer.insertText ? name(mitKlammer)
            : (typeof mitKlammer.insertText === 'string' ? mitKlammer.insertText : mitKlammer.insertText.value);
        assert.strictEqual(eingesetzt, 'zamm_zöhn', 'trotz vorhandener Klammer kommen noch einmal Klammern');
    },

    async 'Hinter dem Punkt kommt nur, was zu dem Ding davor gehört'() {
        const zeilen = [
            'STRUKTUR Punkt',
            '    links ZOI',
            '    obn ZOI',
            'PASST SCHO',
            '',
            'KLASSE Viech',
            '    nam KETTN',
            '    ort Punkt',
            '',
            '    FUNKTIAUN laut() GIBT ZRUCK KETTN',
            '        SOG AU innen = MEI.',
            '        GIB ZRUCK "?" OIDA',
            '    PASST SCHO',
            'PASST SCHO',
            '',
            'KLASSE Hund ERBT VON Viech',
            '    freind VIELLEICHT Hund',
            '',
            '    FUNKTIAUN bell(wia_oft ZOI) GIBT ZRUCK LISTN VON Punkt',
            '        SOG AU nur_do = 1 OIDA',
            '        ',
            '        GIB ZRUCK [] OIDA',
            '    PASST SCHO',
            'PASST SCHO',
            '',
            'FUNKTIAUN such(viecha LISTN VON Hund) GIBT ZRUCK VIELLEICHT Hund',
            '    FIA JEDE ans IN viecha TUA',
            '        ans.',
            '    PASST SCHO',
            '    GIB ZRUCK NIX OIDA',
            'PASST SCHO',
            '',
            'SOG AU rex = Hund("Rex", Punkt(1, 2), NIX) OIDA',
            'SOG AU draussn = 5 OIDA',
            'rex.',
            'rex.ort.',
            'rex . freind.bell(2)[0].',
            'such([rex]).',
            'draussn = 1 OIDA',
            'PROBIER glück = such([rex])',
            '    glück.',
            '    draussn = 2 OIDA',
            'WONNS SCHIEFGEHT f',
            '    f.',
            '    draussn = 3 OIDA',
            'PASST SCHO',
            'draussn.',
            '',
        ];
        // (Hinter einem Punkt am Zeilenende nimmt der Compiler das nächste Wort als Namen. Darum steht
        // nach einer unfertigen Zeile hier nie gleich ein Wort der Sprache, das für eine Probe zählt.)
        const dokument = await oeffne(schreibe('punkt.oida', zeilen.join('\n')));
        const name = (e) => (typeof e.label === 'string' ? e.label : e.label.label);
        const hole = async (zeile, spalte) => {
            const liste = await vscode.commands.executeCommand(
                'vscode.executeCompletionItemProvider', dokument.uri, new vscode.Position(zeile, spalte));
            return liste.items.filter((e) => e.kind !== vscode.CompletionItemKind.Text).map(name).sort();
        };
        // Am Ende der Zeile, die so aussieht (ohne die Einrückung).
        const hinter = (text) => {
            const zeile = zeilen.findIndex((z) => z.trim() === text);
            assert.ok(zeile >= 0, `die Zeile "${text}" gibt es nicht`);
            return hole(zeile, zeilen[zeile].length);
        };
        const hund = ['bell', 'freind', 'laut', 'nam', 'ort'];

        // Eine Variable aus einem Aufruf, der das Ding baut: Felder und Methoden, auch die geerbten.
        assert.deepStrictEqual(await hinter('rex.'), hund);
        // Ein Feld davon: nur die Felder des Punkts, nicht die vom Hund.
        assert.deepStrictEqual(await hinter('rex.ort.'), ['links', 'obn']);
        // Eine ganze Kette: VIELLEICHT Hund, eine Methode, die eine Liste zurückgibt, eine Stelle darin.
        assert.deepStrictEqual(await hinter('rex . freind.bell(2)[0].'), ['links', 'obn']);
        // Was eine Funktion zurückgibt.
        assert.deepStrictEqual(await hinter('such([rex]).'), hund);
        // MEI in einer Methode: die eigene Klasse, ohne die Kinder.
        assert.deepStrictEqual(await hinter('SOG AU innen = MEI.'), ['laut', 'nam', 'ort']);
        // Ein Element aus FIA JEDE über einen Parameter mit Typ.
        assert.deepStrictEqual(await hinter('ans.'), hund);
        // PROBIER und der Fehler dazu.
        assert.deepStrictEqual(await hinter('glück.'), hund);
        assert.deepStrictEqual(await hinter('f.'), ['meldung']);
        // Eine Zahl hat nichts hinter dem Punkt.
        assert.deepStrictEqual(await hinter('draussn.'), []);

        // Variablen gibt es nur dort, wo sie gelten.
        const variablen = async (zeile, spalte) => {
            const liste = await hole(zeile, spalte);
            return ['wia_oft', 'nur_do', 'innen', 'viecha', 'ans', 'rex', 'draussn'].filter((v) => liste.includes(v));
        };
        const inBell = zeilen.findIndex((z) => z.trim() === 'SOG AU nur_do = 1 OIDA') + 1;
        assert.deepStrictEqual(await variablen(inBell, 8), ['wia_oft', 'nur_do']);
        const inSuch = zeilen.findIndex((z) => z.trim() === 'GIB ZRUCK NIX OIDA');
        assert.deepStrictEqual(await variablen(inSuch, 4), ['viecha', 'ans']);
        // Im Hauptprogramm: seine eigenen, aber keine aus den Funktionen; und erst, wenn sie angelegt sind.
        assert.deepStrictEqual(await variablen(zeilen.length - 1, 0), ['rex', 'draussn']);
        assert.deepStrictEqual(await variablen(zeilen.findIndex((z) => z.startsWith('SOG AU rex')) - 1, 0), []);
    },

    async 'Namensräume und GHEIM in den Vorschlägen'() {
        schreibe('raum_bib.oida', [
            'GHEIM FUNKTIAUN vasteckt() GIBT ZRUCK ZOI',
            '    GIB ZRUCK 1 OIDA',
            'PASST SCHO',
            'FUNKTIAUN wuaf() GIBT ZRUCK ZOI',
            '    GIB ZRUCK vasteckt() OIDA',
            'PASST SCHO',
            'STRUKTUR Ergebnis',
            '    summe ZOI',
            'PASST SCHO',
            'AUFZÖHLUNG Glück',
            '    PECH, GLÜCK',
            'PASST SCHO',
            'FUNKTIAUN mehrmois() GIBT ZRUCK Ergebnis',
            '    GIB ZRUCK Ergebnis(wuaf()) OIDA',
            'PASST SCHO',
            '',
        ].join('\n'));
        const zeilen = [
            'BRAUCH "raum_bib.oida" OIS w OIDA',
            'KLASSE Konto',
            '    inhaba KETTN',
            '    GHEIM stand ZOI = 0',
            '    FUNKTIAUN wia_vü() GIBT ZRUCK ZOI',
            '        GIB ZRUCK MEI.',
            '    PASST SCHO',
            'PASST SCHO',
            'SOG AU k = Konto("x") OIDA',
            'SOG AU e = w.mehrmois() OIDA',
            'w.',
            'w.Glück.',
            'k.',
            'e.',
            'wu',
            '',
        ];
        const dokument = await oeffne(schreibe('raum.oida', zeilen.join('\n')));
        const name = (e) => (typeof e.label === 'string' ? e.label : e.label.label);
        const hinter = async (text) => {
            const zeile = zeilen.findIndex((z) => z.trim() === text);
            assert.ok(zeile >= 0, `die Zeile "${text}" gibt es nicht`);
            const liste = await vscode.commands.executeCommand(
                'vscode.executeCompletionItemProvider', dokument.uri, new vscode.Position(zeile, zeilen[zeile].length));
            return liste.items.filter((e) => e.kind !== vscode.CompletionItemKind.Text).map(name).sort();
        };
        // Hinter dem Namen des Raums: was die Datei für andere hat, also nicht das GHEIME.
        assert.deepStrictEqual(await hinter('w.'), ['Ergebnis', 'Glück', 'mehrmois', 'wuaf']);
        assert.deepStrictEqual(await hinter('w.Glück.'), ['GLÜCK', 'PECH']);
        // Was eine Funktion aus dem Raum zurückgibt.
        assert.deepStrictEqual(await hinter('e.'), ['summe']);
        // Ein GHEIMES Feld gibt es nur in den Methoden der Klasse selbst.
        assert.deepStrictEqual(await hinter('k.'), ['inhaba', 'wia_vü']);
        assert.deepStrictEqual(await hinter('GIB ZRUCK MEI.'), ['inhaba', 'stand', 'wia_vü']);
        // Mitten im Programm: der Raum selbst, aber nicht, was in ihm steckt.
        const frei = await hinter('wu');
        assert.ok(frei.includes('w') && frei.includes('Konto'), frei.slice(0, 20).join(', '));
        assert.ok(!frei.includes('wuaf') && !frei.includes('mehrmois') && !frei.includes('vasteckt'), 'Namen aus dem Raum ohne "w." davor');
    },

    async 'F12 springt dorthin, wo etwas angelegt ist; beim Drüberfahren steht, was es ist'() {
        const dokument = await oeffne(schreibe('springen.oida', SPRINGEN.join('\n')));
        await tokens(dokument);
        // Die Stelle eines Wortes: [zeile, spalte]. `wievieltes`: das wievielte Vorkommen in der Zeile (ab 0).
        const wo = (zeile, wort, wievieltes = 0) => {
            let spalte = -1;
            for (let i = 0; i <= wievieltes; i++) {
                spalte = SPRINGEN[zeile].indexOf(wort, spalte + 1);
            }
            assert.ok(spalte >= 0, `${wort} steht nicht in Zeile ${zeile}`);
            return new vscode.Position(zeile, spalte + 1);
        };
        const ziel = async (stelle) => {
            const orte = await vscode.commands.executeCommand('vscode.executeDefinitionProvider', dokument.uri, stelle);
            return orte.map((o) => [(o.uri || o.targetUri).scheme, (o.range || o.targetRange).start.line, (o.range || o.targetRange).start.character]);
        };
        assert.deepStrictEqual(await ziel(wo(19, 'dopplt')), [['file', 16, 10]]);      // Aufruf -> FUNKTIAUN dopplt
        assert.deepStrictEqual(await ziel(wo(17, 'n')), [['file', 16, 17]]);           // Parameter
        assert.deepStrictEqual(await ziel(wo(23, 'wert')), [['file', 19, 7]]);         // in einem Text mit {wert}
        assert.deepStrictEqual(await ziel(wo(23, 'x')), [['file', 2, 4]]);             // p.x -> Feld der Struktur
        assert.deepStrictEqual(await ziel(wo(7, 'nam')), [['file', 5, 4]]);            // MEI.nam
        assert.deepStrictEqual(await ziel(wo(20, 'Punkt')), [['file', 1, 9]]);         // Punkt(...) -> STRUKTUR Punkt
        assert.deepStrictEqual(await ziel(wo(23, 'sog')), [['file', 11, 14]]);         // h ist ein Hund: seine Methode
        assert.deepStrictEqual(await ziel(wo(16, 'dopplt')), [['file', 16, 10]]);      // dort, wo es angelegt ist
        assert.deepStrictEqual(await ziel(wo(0, 'BRAUCH')), []);                       // ein Wort der Sprache

        // In die Bibliothek hinein: Ihr Text steckt im Compiler.
        const orte = await vscode.commands.executeCommand('vscode.executeDefinitionProvider', dokument.uri, wo(23, 'summe'));
        assert.strictEqual(orte.length, 1);
        const uri = orte[0].uri || orte[0].targetUri;
        assert.strictEqual(uri.toString(), 'oida-bibliothek:/listen.oida');
        const bibliothek = await vscode.workspace.openTextDocument(uri);
        assert.strictEqual(bibliothek.languageId, 'oida');
        const zeile = bibliothek.lineAt((orte[0].range || orte[0].targetRange).start.line).text;
        assert.ok(/^FUNKTIAUN summe\(/.test(zeile), zeile);

        const sagt = async (stelle) => {
            const antwort = await vscode.commands.executeCommand('vscode.executeHoverProvider', dokument.uri, stelle);
            // (Im gewöhnlichen Text stehen statt der Leerzeichen feste Leerzeichen.)
            return antwort.map((h) => h.contents.map((c) => c.value).join('\n')).join('\n').replace(/&nbsp;/g, ' ');
        };
        let text = await sagt(wo(19, 'dopplt'));
        assert.ok(text.includes('FUNKTIAUN dopplt(n ZOI) GIBT ZRUCK ZOI') && text.includes('Mocht aus ana Zoi des Dopplte.'), text);
        text = await sagt(wo(20, 'wert'));
        assert.ok(text.includes('wert ZOI') && text.includes('angelegt in Zeile 20'), text);  // der Typ kommt von dopplt()
        assert.ok((await sagt(wo(23, 'h'))).includes('h Hund'));
        assert.ok((await sagt(wo(17, 'n'))).includes('Parameter von dopplt'));
        text = await sagt(wo(20, 'Punkt'));
        assert.ok(text.includes('STRUKTUR Punkt\n    x ZOI'), text);
        assert.ok((await sagt(wo(23, 'x'))).includes('Feld von Punkt'));
        text = await sagt(wo(23, 'summe'));
        assert.ok(text.includes('FUNKTIAUN summe') && text.includes('aus listen'), text);
        assert.strictEqual(await sagt(wo(0, 'BRAUCH')), '');
    },

    async 'F2 benennt um, überall wo dasselbe gemeint ist, und nur dort'() {
        const datei = schreibe('umbenennen.oida', SPRINGEN.join('\n'));
        const dokument = await oeffne(datei);
        await tokens(dokument);
        // (Die Spalte aus dem Dokument: Nach jedem Umbenennen stehen die Wörter woanders.)
        const wo = (zeile, wort) => new vscode.Position(zeile, dokument.lineAt(zeile).text.indexOf(wort) + 1);
        const benenn = async (stelle, neu) => {
            const aenderung = await vscode.commands.executeCommand('vscode.executeDocumentRenameProvider', dokument.uri, stelle, neu);
            const anzahl = aenderung.entries().reduce((summe, [, stellen]) => summe + stellen.length, 0);
            assert.ok(await vscode.workspace.applyEdit(aenderung));
            await tokens(dokument);
            return anzahl;
        };
        const geht_nicht = async (stelle, neu, warum) => {
            await assert.rejects(vscode.commands.executeCommand('vscode.executeDocumentRenameProvider', dokument.uri, stelle, neu), warum);
        };
        // Alle Verweise auf dopplt: wo es angelegt ist und wo es aufgerufen wird.
        const stellen = await vscode.commands.executeCommand('vscode.executeReferenceProvider', dokument.uri, wo(19, 'dopplt'));
        assert.deepStrictEqual(stellen.map((s) => s.range.start.line).sort((a, b) => a - b), [16, 19]);

        // Eine Variable: angelegt, verwendet, und im Text mit {wert}.
        assert.strictEqual(await benenn(wo(19, 'wert'), 'zwischn'), 3);
        assert.strictEqual(dokument.lineAt(23).text, 'SCHREIB($"Wert {zwischn} und {p.x}", summe(zoin), h.sog(1)) OIDA');
        assert.strictEqual(dokument.lineAt(20).text, 'SOG AU p = Punkt(zwischn) OIDA');
        // Eine Methode: auch die, die sie in der Kindklasse ersetzt, und der Aufruf.
        assert.strictEqual(await benenn(wo(6, 'sog'), 'red'), 3);
        assert.ok(dokument.lineAt(11).text.includes('FUNKTIAUN red(') && dokument.lineAt(23).text.includes('h.red(1)'));
        // Der Parameter n: nur in seiner Funktion (das n in "nam" und anderswo bleibt).
        assert.strictEqual(await benenn(wo(17, 'n'), 'zoi_eine'), 2);
        assert.strictEqual(dokument.lineAt(17).text, '    GIB ZRUCK zoi_eine * 2 OIDA');
        assert.strictEqual(dokument.lineAt(5).text, '    nam KETTN');
        await warte(500);
        assert.deepStrictEqual(vscode.languages.getDiagnostics(dokument.uri), [], 'nach dem Umbenennen stimmt das Programm nicht mehr');

        // Was nicht geht.
        await geht_nicht(wo(20, 'p'), 'h', /h gibt's do scho\. Nimm an aundan Nom/);
        await geht_nicht(wo(20, 'p'), 'wenn', /Wort von da Sproch/);
        await geht_nicht(wo(20, 'p'), '3fach', /geht ned ois Nom/);
        await geht_nicht(wo(23, 'summe'), 'gsamt', /ghört zur Bibliothek/);
        await geht_nicht(wo(0, 'BRAUCH'), 'hol', /.*/);

        // Die Methode einer Schnittstelle: Die Klassen, die sie umsetzen, kämen nicht mit, und das
        // Programm würde danach nicht mehr passen. Dann bleibt alles, wie es ist.
        const bella = await oeffne(schreibe('bella.oida', [
            'SCHNITTSTÖ Bella',
            '    FUNKTIAUN bell() GIBT ZRUCK KETTN',
            'PASST SCHO',
            'KLASSE Hund KAUN Bella',
            '    FUNKTIAUN bell() GIBT ZRUCK KETTN',
            '        GIB ZRUCK "Wau" OIDA',
            '    PASST SCHO',
            'PASST SCHO',
            'SOG AU wer Bella = Hund() OIDA',
            'SCHREIB(wer.bell()) OIDA',
            '',
        ].join('\n')));
        await tokens(bella);
        await warte(500);
        assert.deepStrictEqual(vscode.languages.getDiagnostics(bella.uri), []);
        await assert.rejects(
            vscode.commands.executeCommand('vscode.executeDocumentRenameProvider', bella.uri, new vscode.Position(1, 16), 'ruaf'),
            /Des loss i liaba: Noch'm Umbenenna tät des Programm nimma passn/);

        // Über Dateien hinweg: angelegt in der einen, gebraucht in der anderen.
        const ordner = path.join(wurzel, 'installer', 'aus', `probe-${Date.now()}`);
        fs.mkdirSync(ordner, { recursive: true });
        try {
            const teil = path.join(ordner, 'teil.oida');
            const haupt = path.join(ordner, 'haupt.oida');
            fs.writeFileSync(teil, 'FUNKTIAUN hüf(a ZOI) GIBT ZRUCK ZOI\n    GIB ZRUCK a + 1 OIDA\nPASST SCHO\n', 'utf8');
            fs.writeFileSync(haupt, 'BRAUCH "teil.oida" OIDA\nSCHREIB(hüf(1), hüf(2)) OIDA\n', 'utf8');
            // Von dort aus, wo es angelegt ist: Die andere Datei findet die Erweiterung im geöffneten Ordner.
            const angelegt = await oeffne(teil);
            await tokens(angelegt);
            const aenderung = await vscode.commands.executeCommand('vscode.executeDocumentRenameProvider', angelegt.uri, new vscode.Position(0, 11), 'hilf');
            const je = aenderung.entries().map(([uri, liste]) => [path.basename(uri.fsPath), liste.length]).sort();
            assert.deepStrictEqual(je, [['haupt.oida', 2], ['teil.oida', 1]]);
            // Und von dort aus, wo es gebraucht wird.
            const gebraucht = await oeffne(haupt);
            await tokens(gebraucht);
            const zurueck = await vscode.commands.executeCommand('vscode.executeDocumentRenameProvider', gebraucht.uri, new vscode.Position(1, 9), 'hilf');
            assert.deepStrictEqual(zurueck.entries().map(([uri, liste]) => [path.basename(uri.fsPath), liste.length]).sort(), je);
        } finally {
            await vscode.commands.executeCommand('workbench.action.closeAllEditors');
            fs.rmSync(ordner, { recursive: true, force: true });
        }
    },

    async 'F5 übersetzt und startet das Programm'() {
        await oeffne(path.join(wurzel, 'beispiele', 'fizzbuzz.oida'));
        const exe = path.join(os.tmpdir(), 'oida-vscode', 'fizzbuzz.exe');
        fs.rmSync(exe, { force: true });
        assert.strictEqual(await laufenLassen('oida.starten'), 0);
        assert.ok(fs.existsSync(exe), `${exe} fehlt`);
        assert.ok(!fs.existsSync(path.join(wurzel, 'beispiele', 'fizzbuzz.exe')), 'die .exe liegt im Projektordner');
    },

    async 'F5 startet mit dem Debugger, Strg+F5 ohne; Haltepunkte gehen in .oida-Dateien'() {
        const paket = vscode.extensions.getExtension('lelewithheart.oida').packageJSON.contributes;
        const taste = (befehl) => paket.keybindings.filter((t) => t.command === befehl).map((t) => t.key);
        assert.deepStrictEqual(taste('oida.debuggen'), ['f5']);
        assert.deepStrictEqual(taste('oida.starten'), ['ctrl+f5']);
        assert.deepStrictEqual(paket.breakpoints, [{ language: 'oida' }, { language: 'eoida' }]);
        assert.deepStrictEqual(paket.debuggers.map((d) => [d.type, d.languages]), [['oida', ['oida', 'eoida']]]);
        const befehle = await vscode.commands.getCommands(true);
        assert.ok(befehle.includes('oida.debuggen'), 'den Befehl oida.debuggen gibt es nicht');
    },

    async 'Debugger: hält am Haltepunkt, zeigt die Variablen, geht in eine Funktion'() {
        if (process.platform !== 'win32') {
            return; // unter Linux nur, wenn lldb installiert ist; das prüft der Compiler-Test
        }
        const datei = schreibe('fehlersuche.oida', [
            'STRUKTUR Punkt',                                   // 1
            '    x ZOI',
            '    nam KETTN',
            'PASST SCHO',
            '',                                                 // 5
            'KLASSE Viech',
            '    nam KETTN',
            '    haxn ZOI = 4',
            'PASST SCHO',
            '',                                                 // 10
            'FUNKTIAUN dopplt(n ZOI) GIBT ZRUCK ZOI',
            '    SOG AU aus = n * 2 OIDA',
            '    GIB ZRUCK aus OIDA',
            'PASST SCHO',
            '',                                                 // 15
            'SOG AU gruaß = "Grüß di" OIDA',
            'SOG AU zoin = [10, 20, 30] OIDA',
            'SOG AU p = Punkt(7, "Hansi") OIDA',
            'SOG AU v = Viech("Bello") OIDA',
            'SOG AU w = VAZEICHNIS VON KETTN UND ZOI() OIDA',   // 20
            'w["ans"] = 1 OIDA',
            'SOG AU vü VIELLEICHT KETTN = NIX OIDA',
            'SOG AU d = dopplt(21) OIDA',                       // 23: hier der Haltepunkt
            'SCHREIB(gruaß, zoin, p, v, w, vü, d) OIDA',
            '',
        ].join('\n'));
        const dokument = await oeffne(datei);
        const exe = path.join(os.tmpdir(), 'oida-vscode', 'fehlersuche-debug.exe');
        fs.rmSync(exe, { force: true });
        const halt = new vscode.SourceBreakpoint(new vscode.Location(dokument.uri, new vscode.Position(22, 0)));
        vscode.debug.addBreakpoints([halt]);
        const sitzung = debugSitzung();
        try {
            assert.strictEqual(await vscode.commands.executeCommand('oida.debuggen'), true, 'der Debugger ist nicht gestartet');
            assert.ok(fs.existsSync(exe), `${exe} fehlt`);
            assert.ok(!fs.existsSync(path.join(arbeit, 'fehlersuche.exe')), 'die .exe liegt neben dem Programm');

            // Am Haltepunkt: Zeile 23, im Hauptprogramm.
            let wo = await sitzung.angehalten();
            assert.strictEqual(wo.grund, 'breakpoint');
            assert.strictEqual(wo.rahmen[0].line, 23);
            assert.strictEqual(wo.rahmen[0].name, 'Hauptprogramm');
            assert.strictEqual(path.basename(wo.rahmen[0].source.path), 'fehlersuche.oida');

            // Die Variablen, so wie SCHREIB sie zeigt; Listen und Objekte lassen sich aufklappen.
            let lokal = await sitzung.variablen(wo.rahmen[0].id);
            const zeig = (liste) => liste.map((x) => `${x.name}: ${x.type} = ${x.value}`);
            assert.deepStrictEqual(zeig(lokal).slice(0, 6), [
                'gruaß: KETTN = "Grüß di"',
                'zoin: LISTN VON ZOI = [10, 20, 30]',
                'p: Punkt = Punkt(7, "Hansi")',
                'v: Viech = Viech("Bello", 4)',
                'w: VAZEICHNIS VON KETTN UND ZOI = {"ans": 1}',
                'vü: VIELLEICHT KETTN = NIX',
            ]);
            const kinder = async (name) => zeig(await sitzung.kinder(lokal.find((x) => x.name === name)));
            assert.deepStrictEqual(await kinder('zoin'), ['[0]: ZOI = 10', '[1]: ZOI = 20', '[2]: ZOI = 30']);
            assert.deepStrictEqual(await kinder('p'), ['x: ZOI = 7', 'nam: KETTN = "Hansi"']);
            assert.deepStrictEqual(await kinder('v'), ['nam: KETTN = "Bello"', 'haxn: ZOI = 4']);
            assert.deepStrictEqual(await kinder('w'), ['["ans"]: ZOI = 1']);
            assert.strictEqual(lokal.find((x) => x.name === 'gruaß').variablesReference, 0, 'ein Text hat nichts zum Aufklappen');

            // Mit der Maus über einen Namen: der Wert.
            assert.strictEqual(await sitzung.wert('v.nam', wo.rahmen[0].id), '"Bello"');
            assert.strictEqual(await sitzung.wert('zoin[1]', wo.rahmen[0].id), '20');

            // F11: in die Funktion hinein.
            wo = await sitzung.schritt('stepIn');
            assert.strictEqual(wo.rahmen[0].name, 'dopplt');
            assert.strictEqual(wo.rahmen[0].line, 12);
            assert.strictEqual(wo.rahmen[1].name, 'Hauptprogramm');
            assert.strictEqual(wo.rahmen[1].line, 23);
            lokal = await sitzung.variablen(wo.rahmen[0].id);
            assert.strictEqual(zeig(lokal)[0], 'n: ZOI = 21');

            // F10: eine Zeile weiter; jetzt ist "aus" ausgerechnet.
            wo = await sitzung.schritt('next');
            assert.strictEqual(wo.rahmen[0].line, 13);
            lokal = await sitzung.variablen(wo.rahmen[0].id);
            assert.deepStrictEqual(zeig(lokal), ['n: ZOI = 21', 'aus: ZOI = 42']);

            // Umschalt+F11: wieder hinaus; F5: weiter bis zum Ende.
            wo = await sitzung.schritt('stepOut');
            assert.strictEqual(wo.rahmen[0].name, 'Hauptprogramm');
            assert.strictEqual(await sitzung.bisZumEnde(), 0);
        } finally {
            vscode.debug.removeBreakpoints([halt]);
            await sitzung.aufraeumen();
        }
    },

    async 'Debugger: Das Programm liest im Terminal, bei einem Laufzeitfehler bleibt es stehen'() {
        if (process.platform !== 'win32') {
            return;
        }
        const datei = schreibe('eingabe.oida', [
            'BRAUCH programm OIDA',
            'SOG AU nam = LIES("Wia haaßt? ") OIDA',
            'WENN nam == "Hansi" DAUN',
            '    hea_auf(7) OIDA',
            'PASST SCHO',
            'SOG AU zoin = [1, 2] OIDA',
            'SCHREIB(zoin[5]) OIDA',                            // 7: gibt es nicht
            '',
        ].join('\n'));
        await oeffne(datei);
        let sitzung = debugSitzung();
        try {
            assert.strictEqual(await vscode.commands.executeCommand('oida.debuggen'), true);
            // Das Programm wartet im Terminal auf die Eingabe.
            const terminal = await bis('Terminal vom Debugger', () => vscode.window.activeTerminal);
            await warte(1500);
            terminal.sendText('Hansi');
            assert.strictEqual(await sitzung.bisZumEnde(), 7);
        } finally {
            await sitzung.aufraeumen();
        }
        // Mit einer anderen Eingabe greift es neben die Liste: Das Programm hört mit Code 1 auf.
        sitzung = debugSitzung();
        try {
            assert.strictEqual(await vscode.commands.executeCommand('oida.debuggen'), true);
            await warte(1500);
            (await bis('Terminal vom Debugger', () => vscode.window.activeTerminal)).sendText('Sepp');
            // Die Meldung steht schon im Terminal; der Debugger zeigt, wo das Programm steht.
            const wo = await sitzung.angehalten();
            const eigene = wo.rahmen.filter((r) => r.source && /\.oida$/.test(r.source.path || ''));
            assert.strictEqual(eigene[0].name, 'Hauptprogramm');
            assert.strictEqual(eigene[0].line, 7);
            const lokal = await sitzung.variablen(eigene[0].id);
            assert.deepStrictEqual(lokal.map((x) => `${x.name} = ${x.value}`), ['nam = "Sepp"', 'zoin = [1, 2]']);
            assert.strictEqual(wo.grund, 'exception');
            // VS Code zeigt von selbst die Zeile im Programm und nicht den Maschinencode der Laufzeit.
            const aktiv = await bis('VS Code zeigt die Zeile im Programm', () => {
                const rahmen = vscode.debug.activeStackItem;
                return rahmen && rahmen.frameId === eigene[0].id ? vscode.window.activeTextEditor : null;
            });
            assert.strictEqual(path.basename(aktiv.document.fileName), 'eingabe.oida');
            assert.strictEqual(await sitzung.bisZumEnde(), 1);
        } finally {
            await sitzung.aufraeumen();
        }
    },

    async 'Debugger: launch.json gibt dem Programm Argumente, Ordner und Umgebung mit'() {
        if (process.platform !== 'win32') {
            return;
        }
        const datei = schreibe('mitgabe.oida', [
            'BRAUCH programm OIDA',
            'BRAUCH dateien OIDA',
            'SOG AU a = argumente() OIDA',
            'SOG AU wos = umgebung("OIDA_PROBE") ODA HOID "nix" OIDA',
            'SOG AU gschriebn = schreib_datei("mitgabe.txt", a[0] + " " + a[1] + " " + wos) OIDA',
            'hea_auf(LÄNGN(a)) OIDA',
            '',
        ].join('\n'));
        const ordner = fs.mkdtempSync(path.join(arbeit, 'ordner-'));
        const sitzung = debugSitzung();
        try {
            const gestartet = await vscode.debug.startDebugging(undefined, {
                type: 'oida',
                request: 'launch',
                name: 'mit Mitgabe',
                program: datei,
                args: ['ans', 'zwa drei'],
                cwd: ordner,
                env: { OIDA_PROBE: 'jo' },
                console: 'internalConsole',
            });
            assert.strictEqual(gestartet, true);
            assert.strictEqual(await sitzung.bisZumEnde(), 2);
            // Die Datei liegt in dem Ordner, der bei "cwd" steht, nicht neben dem Programm.
            assert.strictEqual(fs.readFileSync(path.join(ordner, 'mitgabe.txt'), 'utf8'), 'ans zwa drei jo');
        } finally {
            await sitzung.aufraeumen();
        }
    },

    async 'Debugger: Ein Programm mit Fehler wird nicht gestartet'() {
        if (process.platform !== 'win32') {
            return;
        }
        await oeffne(path.join(wurzel, 'uebersetzer', 'tests', 'fehler', 'falscher_typ.oida'));
        assert.strictEqual(await vscode.commands.executeCommand('oida.debuggen'), false);
        assert.strictEqual(vscode.debug.activeDebugSession, undefined);
    },

    async 'Ein Programm, das abbricht, meldet Code 1'() {
        await oeffne(path.join(wurzel, 'uebersetzer', 'tests', 'laufzeitfehler', 'durch_null.oida'));
        assert.strictEqual(await laufenLassen('oida.starten'), 1);
    },

    async 'Ein Programm mit Fehler wird nicht gestartet'() {
        await oeffne(path.join(wurzel, 'uebersetzer', 'tests', 'fehler', 'falscher_typ.oida'));
        assert.strictEqual(await laufenLassen('oida.starten'), 1);
    },

    async 'Tests laufen lassen: Code 0, wenn alle passen, sonst 1'() {
        const gut = schreibe('tests_gut.oida', 'TESTFOI "ans und ans"\n    ERWOAT(1 + 1 == 2) OIDA\nPASST SCHO\n');
        await oeffne(gut);
        assert.strictEqual(await laufenLassen('oida.testen'), 0);
        assert.ok(!fs.existsSync(path.join(arbeit, 'tests_gut.exe')), 'beim Testen bleibt keine .exe im Ordner');
        const schlecht = schreibe('tests_schlecht.oida', 'TESTFOI "ans und ans"\n    ERWOAT(1 + 1 == 3) OIDA\nPASST SCHO\n');
        await oeffne(schlecht);
        assert.strictEqual(await laufenLassen('oida.testen'), 1);
    },

    async 'In einem Test gilt nur, was dort angelegt ist'() {
        const text = 'SOG AU draußn = 1 OIDA\n\nTESTFOI "x"\n    SOG AU drinnan = 2 OIDA\n    \nPASST SCHO\n\n';
        const dokument = await oeffne(schreibe('tests_namen.oida', text));
        const hole = async (zeile, spalte) => {
            const liste = await vscode.commands.executeCommand(
                'vscode.executeCompletionItemProvider', dokument.uri, new vscode.Position(zeile, spalte));
            return liste.items
                .filter((e) => e.kind !== vscode.CompletionItemKind.Text)
                .map((e) => (typeof e.label === 'string' ? e.label : e.label.label));
        };
        const imTest = await hole(4, 4);
        assert.ok(imTest.includes('drinnan') && !imTest.includes('draußn'), `im Test: ${imTest.filter((v) => v.startsWith('dr'))}`);
        const danach = await hole(6, 0);
        assert.ok(danach.includes('draußn') && !danach.includes('drinnan'), `danach: ${danach.filter((v) => v.startsWith('dr'))}`);
    },

    async 'Übersetzen legt die .exe neben die Datei'() {
        const datei = schreibe('servas.oida', 'SCHREIB("Servas") OIDA\n');
        await oeffne(datei);
        assert.strictEqual(await laufenLassen('oida.uebersetzen'), 0);
        assert.ok(fs.existsSync(path.join(arbeit, 'servas.exe')));
    },

    async 'Ungespeicherte Änderungen werden vor dem Starten gespeichert'() {
        const datei = schreibe('speichern.oida', 'SCHREIB("alt") OIDA\n');
        const dokument = await oeffne(datei);
        const aenderung = new vscode.WorkspaceEdit();
        aenderung.replace(dokument.uri, new vscode.Range(0, 9, 0, 12), 'neu');
        assert.ok(await vscode.workspace.applyEdit(aenderung));
        assert.ok(dokument.isDirty);
        assert.strictEqual(await laufenLassen('oida.starten'), 0);
        assert.strictEqual(fs.readFileSync(datei, 'utf8'), 'SCHREIB("neu") OIDA\n');
    },

    async 'Dokument formatieren bringt Einrückung und Abstände in Form'() {
        const dokument = await oeffne(schreibe('wirr.oida', 'funktiaun f( a ZOI )gibt zruck ZOI\nwenn a>1 daun\ngib zruck a*2 oida\npasst scho\n  gib zruck 0 OIDA\npasst scho\n'));
        const aenderungen = await bis('Änderungen vom Formatierer', async () => {
            const liste = await vscode.commands.executeCommand('vscode.executeFormatDocumentProvider', dokument.uri, { tabSize: 4, insertSpaces: true });
            return liste && liste.length > 0 ? liste : null;
        });
        // VS Code teilt die Änderung in kleine Stücke: anwenden und den ganzen Text ansehen.
        const bearbeitung = new vscode.WorkspaceEdit();
        bearbeitung.set(dokument.uri, aenderungen);
        await vscode.workspace.applyEdit(bearbeitung);
        assert.strictEqual(
            dokument.getText(),
            'FUNKTIAUN f(a ZOI) GIBT ZRUCK ZOI\n    WENN a > 1 DAUN\n        GIB ZRUCK a * 2 OIDA\n    PASST SCHO\n    GIB ZRUCK 0 OIDA\nPASST SCHO\n',
        );
    },

    async 'Eigenes Wörterbuch über die Einstellung'() {
        const woerterbuch = schreibe('meins.txt', 'IF = FOIS\nOIDA = HAWARA\nPRINT = ZAG\n');
        const einstellungen = vscode.workspace.getConfiguration('oida');
        await einstellungen.update('woerterbuch', woerterbuch, vscode.ConfigurationTarget.Global);
        try {
            const dokument = await oeffne(schreibe('eigen.oida', 'ZAG(1) HAWARA\nZAG(2) OIDA\n'));
            const fehler = await bis('Fehler mit eigenem Wörterbuch', () => {
                const liste = vscode.languages.getDiagnostics(dokument.uri);
                return liste.length > 0 ? liste : null;
            });
            // OIDA ist jetzt kein Wort der Sprache mehr, der Compiler sagt, wie es heißt.
            assert.strictEqual(fehler[0].message, 'Des haaßt HAWARA, ned OIDA!');
            assert.strictEqual(fehler[0].range.start.line, 1);
            const liste = await tokens(dokument);
            assert.deepStrictEqual(liste.slice(0, 3), [[0, 0, 3, 'keyword'], [0, 4, 1, 'number'], [0, 7, 6, 'endwort']]);
        } finally {
            await einstellungen.update('woerterbuch', undefined, vscode.ConfigurationTarget.Global);
        }
    },
};

exports.run = async function run() {
    let fehlgeschlagen = 0;
    for (const [name, pruefung] of Object.entries(pruefungen)) {
        try {
            await pruefung();
            bericht.push(`ok      ${name}`);
        } catch (e) {
            fehlgeschlagen++;
            bericht.push(`FEHLER  ${name}\n        ${String(e && e.stack || e).split('\n').join('\n        ')}`);
        }
    }
    bericht.push('', `${Object.keys(pruefungen).length - fehlgeschlagen} von ${Object.keys(pruefungen).length} bestanden`);
    const text = bericht.join('\n') + '\n';
    console.log(text);
    if (process.env.OIDA_TESTBERICHT) {
        fs.writeFileSync(process.env.OIDA_TESTBERICHT, text, 'utf8');
    }
    try {
        fs.rmSync(arbeit, { recursive: true, force: true });
    } catch {
        // Das Terminal steht noch in dem Ordner; Windows räumt den Temp-Ordner später selbst auf.
    }
    if (fehlgeschlagen > 0) {
        throw new Error(`${fehlgeschlagen} Prüfungen fehlgeschlagen`);
    }
};
