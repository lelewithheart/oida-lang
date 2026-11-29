/* Ein Würfel in C, für beispiele/draussn.oida.
 *
 * Diese Datei wird mit dem Programm zusammen übersetzt: In draussn.oida steht
 *     BRAUCH VON DRAUSSN "draussn.c" OIDA
 * Sie kommt ohne #include aus, damit das Beispiel überall läuft. */
typedef __SIZE_TYPE__ size_t;
void *malloc(size_t);
void free(void *);

struct Wuerfel {
    int seiten;
    unsigned stand;
};

/* Ein neuer Würfel. Was zurückkommt, ist für OIDA nur eine Adresse. */
void *wuerfel_neu(int seiten, int samen) {
    struct Wuerfel *w = malloc(sizeof(struct Wuerfel));
    w->seiten = seiten;
    w->stand = (unsigned)samen;
    return w;
}

/* Der nächste Wurf: immer dieselbe Folge für denselben Samen. */
int wuerfel_wurf(void *wuerfel) {
    struct Wuerfel *w = wuerfel;
    w->stand = w->stand * 1103515245u + 12345u;
    return (int)((w->stand >> 16) % (unsigned)w->seiten) + 1;
}

void wuerfel_weg(void *wuerfel) { free(wuerfel); }

/* Liest n Würfe (int) ab der Adresse, gibt den höchsten zurück und schreibt
 * den Durchschnitt (double) an die Adresse `schnitt`. */
int auswertung(const int *wuerfe, int n, double *schnitt) {
    int hoechster = 0;
    long long summe = 0;
    for (int i = 0; i < n; i++) {
        summe += wuerfe[i];
        if (wuerfe[i] > hoechster) hoechster = wuerfe[i];
    }
    *schnitt = n > 0 ? (double)summe / n : 0;
    return hoechster;
}
