# Convertitori switching

Un regolatore lineare butta via come calore tutta la differenza di tensione. Un convertitore **switching** invece accende e spegne un transistor decine o centinaia di migliaia di volte al secondo, e un induttore immagazzina e restituisce l'energia. Così arriva facilmente all'85–95% di rendimento.

Il rapporto tra il tempo di accensione e il periodo si chiama **duty cycle** D.

## Buck (abbassatore)

L'interruttore collega per un tempo D·T l'ingresso al nodo di commutazione. Quando si apre, la corrente dell'induttore continua a scorrere attraverso il **diodo di ricircolo** (o un secondo MOSFET nei buck "sincroni"). Il filtro LC fa la media:

Vout ≈ D · Vin

Apri l'esempio "Convertitore buck 12 V → 5 V". Con il MOSFET P acceso il 42% del tempo si ottengono circa 4,65 V su 5 Ω. Sono un po' meno dei 5 V ideali per colpa della caduta sul diodo e della resistenza del MOSFET. Nell'oscilloscopio il canale 1 è il nodo di commutazione (un'onda quadra da 12 V) e il canale 2 è l'uscita: sotto il grafico leggi media e ondulazione picco-picco.

## Boost (elevatore)

L'induttore è in serie all'ingresso e l'interruttore lo chiude verso massa. Quando l'interruttore si apre, l'induttore spinge la sua corrente attraverso il diodo verso l'uscita, sommando la sua tensione a quella d'ingresso:

Vout ≈ Vin / (1 − D)

Con D = 60% e 5 V d'ingresso si ottengono circa 12 V (esempio "Convertitore boost 5 V → 12 V").

## Scegliere i componenti

- **Induttore:** l'ondulazione di corrente nel buck è ΔI = (Vin − Vout)·D / (L·f). Di solito si sceglie L in modo che ΔI sia il 20–40% della corrente di carico. L'induttore deve reggere la corrente di picco senza **saturare**.
- **Condensatore d'uscita:** l'ondulazione di tensione è circa ΔV = ΔI / (8·f·C), più ΔI·ESR. Nei convertitori veri l'ESR conta spesso più della capacità: usa ceramici o polimerici.
- **Diodo:** uno **Schottky** (SS34, 1N5819), veloce e con poca caduta. Un 1N4007 è troppo lento per decine di kHz.
- **MOSFET:** bassa RDS(on) e una tensione di gate adatta al driver. Un IRLZ44N si accende già con 5 V; un IRF540N vuole 10 V.
- **Frequenza:** più alta vuol dire componenti più piccoli, ma più perdite di commutazione.

## Che cosa non è simulato

Nell'esempio il duty cycle è fisso, cioè l'anello è aperto: se cambia il carico, cambia anche l'uscita. I convertitori veri (LM2596, MP1584, MT3608) misurano l'uscita e correggono D da soli. In ElectrON mancano anche la saturazione dell'induttore, la ESR dei condensatori e il diodo interno del MOSFET.

## Consigli per simulare

Usa un passo di almeno 20–40 punti per periodo di commutazione: a 50 kHz il periodo è 20 µs, quindi il passo va da 0,5 a 1 µs. Il filtro LC impiega qualche millisecondo ad assestarsi, quindi simula almeno 5–10 ms e guarda le misure, che sono calcolate sulla seconda metà della traccia.
