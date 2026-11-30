# Zeigt dem Debugger lldb, wie die Werte eines OIDA-Programms aussehen.
#
# Ohne diese Datei ist ein Text im Debugger eine Adresse und eine Liste auch. Mit ihr steht da,
# was SCHREIB ausgeben würde:  "Grüß di",  [10, 20, 30],  {"ans": 1},  Punkt(1.5, WOAHR),  NIX.
# Listen und Verzeichnisse lassen sich aufklappen, Element für Element.
#
# Die VS-Code-Erweiterung lädt die Datei von selbst. Von Hand:
#
#     lldb programm.exe
#     (lldb) command script import <ordner>/oida_lldb.py
#
# Der Compiler (oida --debug) gibt dem, was hinter den Typen von OIDA steckt, feste Namen, die
# mit "oida_" beginnen (siehe uebersetzer/src/debug.rs). Daran wird hier jeder Typ erkannt:
#
#     oida_text                 ein Text: Zähler, Länge, dahinter die Bytes
#     oida_listn <name>         eine Liste: Zähler, Länge, Platz, Zeiger auf die Elemente
#     oida_wb <name>            ein Verzeichnis: Zähler, Länge, Schlüssel, Werte
#     oida_klasse <name>        ein Objekt: seine Felder
#     oida_auf <eins von oben>  der Wert im Programm: ein Zeiger "ziel" auf so etwas, oder NIX
#     oida_schwach <name>       ein Feld mit SCHWOCH: ein Zeiger "anker" auf (Zähler, Objekt), oder NIX
#     oida_struktur <name>      eine Struktur
#     oida_auswahl <name>       eine Aufzählung mit Daten: "wert" und je Wert seine Daten als "WERT.name"
#     oida_vielleicht <name>    VIELLEICHT um einen direkten Wert: Merker "is_do", dann der Wert
#     oida_ergebnis <name>      ... ODA FEHLA: der Fehler (oder nichts), dann der Wert

import lldb

NIX = "NIX"
# So viele Elemente zeigt die Kurzform einer Liste; aufklappen kann man mehr.
KURZ = 8
# So viele Elemente lassen sich aufklappen (schützt vor einer Länge, die Unsinn ist).
HOECHSTENS = 5000
# So tief geht die Kurzform ineinander (schützt vor Objekten, die im Kreis aufeinander zeigen).
TIEFE = 3

_tiefe = 0


def _roh(wert):
    """Der Wert ohne das, was diese Datei daraus macht."""
    return wert.GetNonSyntheticValue()


def _adresse(wert):
    """Wohin ein Verweis (oida_auf ...) zeigt; 0 bei NIX."""
    return _roh(wert).GetChildMemberWithName("ziel").GetValueAsUnsigned(0)


def _kopf(wert):
    """Das, worauf ein Verweis zeigt: der Kopf der Liste, das Objekt. None bei NIX."""
    ziel = _roh(wert).GetChildMemberWithName("ziel")
    if not ziel.IsValid() or ziel.GetValueAsUnsigned(0) == 0:
        return None
    # Auch das Ziel ohne unsere Kinder: Sonst fragt "laenge" bei den Elementen der Liste nach.
    return ziel.Dereference().GetNonSyntheticValue()


def _zahl(kopf, name):
    return kopf.GetChildMemberWithName(name).GetValueAsSigned(0)


def _text(wert):
    """Der Inhalt eines Textes, oder None bei NIX."""
    adresse = _adresse(wert)
    if adresse == 0:
        return None
    prozess = wert.GetProcess()
    fehler = lldb.SBError()
    laenge = prozess.ReadUnsignedFromMemory(adresse + 8, 8, fehler)
    if fehler.Fail() or laenge > (1 << 30):
        return "?"
    if laenge == 0:
        return ""
    daten = prozess.ReadMemory(adresse + 16, min(laenge, 4000), fehler)
    if fehler.Fail():
        return "?"
    inhalt = bytes(daten).decode("utf-8", "replace")
    return inhalt + ("…" if laenge > 4000 else "")


def _zeig(wert):
    """Ein Wert in einer Zeile, so wie SCHREIB ihn in einer Liste zeigt."""
    global _tiefe
    if _tiefe >= TIEFE:
        return "…"
    _tiefe += 1
    try:
        kurz = wert.GetSummary()
        if kurz is None:
            kurz = wert.GetValue()
        return kurz if kurz is not None else "?"
    finally:
        _tiefe -= 1


def _name(wert, vorsatz):
    """Der Name des Typs, wie er im Programm steht: ohne das "oida_..." davor."""
    name = _roh(wert).GetType().GetCanonicalType().GetName() or ""
    return name[len(vorsatz):] if name.startswith(vorsatz) else name


def _objekt(wert):
    """
    Das Objekt, auf das ein Verweis zeigt, als das, was es wirklich ist: In einer Variable vom
    Typ Viech kann ein Hund stecken. Im Kopf jedes Objekts steht, wo die Angaben zu seiner Klasse
    liegen (@oida.klasse.<nummer>); zu jeder Nummer hat der Compiler den Aufbau der Klasse unter
    dem Namen "oida_klasse_nr <nummer>" abgelegt. None bei NIX.
    """
    kopf = _kopf(wert)
    if kopf is None:
        return None
    adresse = _adresse(wert)
    fehler = lldb.SBError()
    angaben = wert.GetProcess().ReadPointerFromMemory(adresse + 8, fehler)
    if fehler.Fail():
        return kopf
    ziel = wert.GetTarget()
    name = ziel.ResolveLoadAddress(angaben).GetSymbol().GetName() or ""
    if not name.startswith("oida.klasse."):
        return kopf
    typ = ziel.FindFirstType("oida_klasse_nr " + name[len("oida.klasse."):])
    if not typ.IsValid():
        return kopf
    echt = typ.GetCanonicalType()
    if echt.GetName() == kopf.GetType().GetCanonicalType().GetName():
        return kopf
    anders = _roh(wert).CreateValueFromAddress("objekt", adresse, echt)
    return anders.GetNonSyntheticValue() if anders.IsValid() else kopf


# ----------------------------------------------------------------- Texte


def text_kurz(wert, intern):
    inhalt = _text(wert)
    if inhalt is None:
        return NIX
    return '"' + inhalt.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


class Nix:
    """Nichts zum Aufklappen: bei einem Text (Zähler und Länge gehen im Programm niemanden etwas an)."""

    def __init__(self, wert, intern):
        pass

    def update(self):
        return False

    def num_children(self):
        return 0

    def has_children(self):
        return False

    def get_child_index(self, name):
        return -1

    def get_child_at_index(self, stelle):
        return None


# ---------------------------------------------------------------- Listen


class Listn:
    """Die Elemente einer Liste als ihre Kinder: [0], [1], ..."""

    def __init__(self, wert, intern):
        self.wert = wert
        self.anzahl = 0
        self.daten = None
        self.element = None

    def update(self):
        self.anzahl = 0
        kopf = _kopf(self.wert)
        if kopf is None or not kopf.IsValid():
            return False
        self.daten = kopf.GetChildMemberWithName("daten")
        self.element = self.daten.GetType().GetPointeeType()
        self.anzahl = max(0, min(_zahl(kopf, "laenge"), HOECHSTENS))
        return False

    def num_children(self):
        return self.anzahl

    def has_children(self):
        return True

    def get_child_index(self, name):
        try:
            return int(name.strip("[]"))
        except ValueError:
            return -1

    def get_child_at_index(self, stelle):
        if stelle < 0 or stelle >= self.anzahl:
            return None
        return self.daten.CreateChildAtOffset("[%d]" % stelle, stelle * self.element.GetByteSize(), self.element)


def listn_kurz(wert, intern):
    kopf = _kopf(wert)
    if kopf is None:
        return NIX
    laenge = _zahl(kopf, "laenge")
    daten = kopf.GetChildMemberWithName("daten")
    element = daten.GetType().GetPointeeType()
    teile = []
    for stelle in range(max(0, min(laenge, KURZ))):
        teile.append(_zeig(daten.CreateChildAtOffset("[%d]" % stelle, stelle * element.GetByteSize(), element)))
    if laenge > KURZ:
        teile.append("… (%d)" % laenge)
    return "[" + ", ".join(teile) + "]"


# ---------------------------------------------------------- Verzeichnisse


def _verdichten(kopf):
    """Herausgenommene Einträge hinterlassen im Speicher Löcher, bis das Programm aufräumt. Damit
    nur die echten Einträge zu sehen sind, räumt der Debugger vorher selbst auf (oida_wb_dicht).
    Das Programm steht dabei zwischen zwei Anweisungen, wo das nichts verändert, was es noch braucht."""
    try:
        adresse = kopf.GetLoadAddress()
        if adresse in (0, lldb.LLDB_INVALID_ADDRESS):
            return
        optionen = lldb.SBExpressionOptions()
        optionen.SetIgnoreBreakpoints(True)
        optionen.SetTimeoutInMicroSeconds(500000)
        kopf.GetTarget().EvaluateExpression("((void (*)(void *))oida_wb_dicht)((void *)%d)" % adresse, optionen)
    except Exception:
        pass


def _eintraege(kopf, hoechstens):
    """Die Schlüssel und Werte eines Verzeichnisses, in der Reihenfolge, in der sie dazugekommen sind."""
    _verdichten(kopf)
    laenge = max(0, min(_zahl(kopf, "laenge"), hoechstens))
    schluessel = kopf.GetChildMemberWithName("schluessel")
    werte = kopf.GetChildMemberWithName("werte")
    k_typ = schluessel.GetType().GetPointeeType()
    w_typ = werte.GetType().GetPointeeType()
    for stelle in range(laenge):
        k = schluessel.CreateChildAtOffset("k%d" % stelle, stelle * k_typ.GetByteSize(), k_typ)
        # Der Name ist in der Kurzform und beim Aufklappen derselbe: lldb merkt sich ein Kind
        # unter dem Namen, unter dem es zuerst gefragt wurde.
        yield "[%s]" % _zeig(k), werte, stelle * w_typ.GetByteSize(), w_typ


class Wb:
    """Die Einträge eines Verzeichnisses als seine Kinder: ["ans"], ["zwa"], ..."""

    def __init__(self, wert, intern):
        self.wert = wert
        self.kinder = []

    def update(self):
        self.kinder = []
        kopf = _kopf(self.wert)
        if kopf is None or not kopf.IsValid():
            return False
        self.kinder = list(_eintraege(kopf, HOECHSTENS))
        return False

    def num_children(self):
        return len(self.kinder)

    def has_children(self):
        return True

    def get_child_index(self, name):
        for stelle, kind in enumerate(self.kinder):
            if kind[0] == name:
                return stelle
        return -1

    def get_child_at_index(self, stelle):
        if stelle < 0 or stelle >= len(self.kinder):
            return None
        name, werte, wo, typ = self.kinder[stelle]
        return werte.CreateChildAtOffset(name, wo, typ)


def wb_kurz(wert, intern):
    kopf = _kopf(wert)
    if kopf is None:
        return NIX
    laenge = _zahl(kopf, "laenge")
    teile = []
    for name, werte, wo, w_typ in _eintraege(kopf, KURZ):
        teile.append("%s: %s" % (name[1:-1], _zeig(werte.CreateChildAtOffset(name, wo, w_typ))))
    if laenge > KURZ:
        teile.append("… (%d)" % laenge)
    return "{" + ", ".join(teile) + "}"


# ------------------------------------------------- Strukturen und Objekte


def _felder(kopf):
    return ", ".join(_zeig(kopf.GetChildAtIndex(stelle)) for stelle in range(kopf.GetNumChildren()))


def struktur_kurz(wert, intern):
    return "%s(%s)" % (_name(wert, "oida_struktur "), _felder(_roh(wert)))


def _auswahl(wert):
    """Eine Aufzählung mit Daten: der Name des Werts, der es gerade ist, und was er dabei hat."""
    roh = _roh(wert)
    welcher = roh.GetChildMemberWithName("wert").GetValue() or "?"
    vorn = welcher + "."
    felder = [roh.GetChildAtIndex(stelle) for stelle in range(roh.GetNumChildren())]
    return welcher, [feld for feld in felder if (feld.GetName() or "").startswith(vorn)]


def auswahl_kurz(wert, intern):
    welcher, felder = _auswahl(wert)
    if not felder:
        return welcher
    return "%s(%s)" % (welcher, ", ".join(_zeig(feld) for feld in felder))


class Auswahl:
    """Von einer Aufzählung mit Daten nur das, was der Wert dabei hat, der es gerade ist."""

    def __init__(self, wert, intern):
        self.wert = wert
        self.felder = []
        self.vorn = 0

    def update(self):
        welcher, self.felder = _auswahl(self.wert)
        self.vorn = len(welcher) + 1
        return False

    def num_children(self):
        return len(self.felder)

    def has_children(self):
        return len(self.felder) > 0

    def get_child_index(self, name):
        for stelle, feld in enumerate(self.felder):
            if feld.GetName()[self.vorn:] == name:
                return stelle
        return -1

    def get_child_at_index(self, stelle):
        if stelle < 0 or stelle >= len(self.felder):
            return None
        feld = self.felder[stelle]
        return feld.Clone(feld.GetName()[self.vorn:])


class Klasse:
    """Die Felder eines Objekts als seine Kinder (bei NIX keine)."""

    def __init__(self, wert, intern):
        self.wert = wert
        self.kopf = None

    def update(self):
        self.kopf = _objekt(self.wert)
        return False

    def num_children(self):
        return self.kopf.GetNumChildren() if self.kopf else 0

    def has_children(self):
        return self.num_children() > 0

    def get_child_index(self, name):
        if not self.kopf:
            return -1
        stelle = self.kopf.GetIndexOfChildWithName(name)
        return stelle if stelle < self.kopf.GetNumChildren() else -1

    def get_child_at_index(self, stelle):
        if not self.kopf or stelle < 0 or stelle >= self.kopf.GetNumChildren():
            return None
        return self.kopf.GetChildAtIndex(stelle)


def klasse_kurz(wert, intern):
    kopf = _objekt(wert)
    if kopf is None:
        return NIX
    return "%s(%s)" % (_name(kopf, "oida_klasse "), _felder(kopf))


def schwach_kurz(wert, intern):
    """Ein Feld mit SCHWOCH: das Objekt hinter dem Anker, oder NIX (leer, oder das Objekt ist weg)."""
    anker = _roh(wert).GetChildMemberWithName("anker")
    if not anker.IsValid() or anker.GetValueAsUnsigned(0) == 0:
        return NIX
    return _zeig(anker.Dereference().GetChildMemberWithName("ziel"))


# ------------------------------------------------ VIELLEICHT und ODA FEHLA


def vielleicht_kurz(wert, intern):
    roh = _roh(wert)
    if roh.GetChildMemberWithName("is_do").GetValueAsUnsigned(0) == 0:
        return NIX
    return _zeig(roh.GetChildMemberWithName("wert"))


def ergebnis_kurz(wert, intern):
    roh = _roh(wert)
    fehler = roh.GetChildMemberWithName("fehla")
    if _adresse(fehler) != 0:
        return "FEHLA(%s)" % _zeig(fehler)
    inhalt = roh.GetChildMemberWithName("wert")
    return _zeig(inhalt) if inhalt.IsValid() else "passt"


def __lldb_init_module(debugger, intern):
    befehle = [
        'type summary add -w oida -x -F oida_lldb.text_kurz "^oida_auf oida_text$"',
        'type synthetic add -w oida -x -l oida_lldb.Nix "^oida_auf oida_text$"',
        'type summary add -w oida -x -F oida_lldb.listn_kurz "^oida_auf oida_listn "',
        'type synthetic add -w oida -x -l oida_lldb.Listn "^oida_auf oida_listn "',
        'type summary add -w oida -x -F oida_lldb.wb_kurz "^oida_auf oida_wb "',
        'type synthetic add -w oida -x -l oida_lldb.Wb "^oida_auf oida_wb "',
        'type summary add -w oida -x -F oida_lldb.klasse_kurz "^oida_auf oida_klasse "',
        'type synthetic add -w oida -x -l oida_lldb.Klasse "^oida_auf oida_klasse "',
        'type summary add -w oida -x -F oida_lldb.schwach_kurz "^oida_schwach "',
        'type synthetic add -w oida -x -l oida_lldb.Nix "^oida_schwach "',
        'type summary add -w oida -x -F oida_lldb.struktur_kurz "^oida_struktur "',
        'type summary add -w oida -x -F oida_lldb.auswahl_kurz "^oida_auswahl "',
        'type synthetic add -w oida -x -l oida_lldb.Auswahl "^oida_auswahl "',
        'type summary add -w oida -x -F oida_lldb.vielleicht_kurz "^oida_vielleicht "',
        'type summary add -w oida -x -F oida_lldb.ergebnis_kurz "^oida_ergebnis "',
        "type category enable oida",
    ]
    for befehl in befehle:
        debugger.HandleCommand(befehl)
