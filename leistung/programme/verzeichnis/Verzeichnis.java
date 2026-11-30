// Ein Verzeichnis (Hash-Map) mit ganzen Zahlen: drei Millionen Mal zählen, dann 150 001 Mal nachschauen. Misst Verzeichnisse.

import java.util.HashMap;

public class Verzeichnis {
    public static void main(String[] argumente) {
        HashMap<Long, Long> wiaOft = new HashMap<>();
        for (long i = 0; i < 3000000; i++) {
            long k = (i * i + 7 * i) % 150001;
            wiaOft.merge(k, 1L, Long::sum);
        }
        long pruef = 0;
        for (long k = 0; k <= 150000; k++) {
            pruef += wiaOft.getOrDefault(k, 0L) * (k % 1000);
        }
        System.out.println(wiaOft.size() + " " + pruef);
    }
}
