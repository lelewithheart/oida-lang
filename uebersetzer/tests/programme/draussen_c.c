/* C-Funktionen für den Test draussen.oida. Ohne #include, damit der Test keine Header braucht. */
typedef __SIZE_TYPE__ size_t;
void *malloc(size_t);
void free(void *);

long long c_plus(long long a, long long b) { return a + b; }

/* Mit 32 Bit: 2147483647 + 1 läuft über. */
int c_plus32(int a, int b) { return (int)((unsigned)a + (unsigned)b); }

double c_hoibe(double x) { return x / 2; }

float c_hoibe32(float x) { return x / 2; }

_Bool c_grod(long long x) { return x % 2 == 0; }

long long c_ois_zoi(_Bool b) { return b ? 1 : 0; }

size_t c_laung(const char *text) {
    size_t n = 0;
    while (text[n]) n++;
    return n;
}

/* Gibt einen Text zurück, der der Bibliothek gehört. */
const char *c_gruass(const char *nam) {
    static char platz[64];
    const char *vorn = "Servas, ";
    size_t i = 0;
    while (*vorn) platz[i++] = *vorn++;
    while (*nam && i < 61) platz[i++] = *nam++;
    platz[i++] = '!';
    platz[i] = 0;
    return platz;
}

const char *c_vielleicht(int geben) { return geben ? "do" : 0; }

/* Ein Ding, das nur C kennt: OIDA hält davon nur die Adresse. */
struct Zaehler {
    long long stand;
    int schritt;
};

void *c_zaehler_neu(int schritt) {
    struct Zaehler *z = malloc(sizeof(struct Zaehler));
    z->stand = 0;
    z->schritt = schritt;
    return z;
}

long long c_zaehler_weiter(void *zaehler) {
    struct Zaehler *z = zaehler;
    z->stand += z->schritt;
    return z->stand;
}

void c_zaehler_weg(void *zaehler) { free(zaehler); }

/* Schreibt den Rest an eine Adresse, die der Aufrufer mitgibt. */
int c_teile(int a, int b, int *rest) {
    *rest = a % b;
    return a / b;
}

/* Schreibt n Buchstaben und eine 0 in den Speicher des Aufrufers. */
void c_fuell(char *ziel, int n) {
    for (int i = 0; i < n; i++) ziel[i] = (char)('a' + i % 26);
    ziel[n] = 0;
}

double c_summe(const double *werte, int n) {
    double s = 0;
    for (int i = 0; i < n; i++) s += werte[i];
    return s;
}

/* Legt eine Adresse an einer Adresse ab (wie sqlite3_open). */
int c_mach(void **ziel, int schritt) {
    *ziel = c_zaehler_neu(schritt);
    return 0;
}
