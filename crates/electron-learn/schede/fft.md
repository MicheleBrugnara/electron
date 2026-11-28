# Spettro e FFT

Ogni segnale periodico è una somma di sinusoidi: la **fondamentale**, alla frequenza del segnale, e le **armoniche**, a 2, 3, 4… volte quella frequenza. Lo spettro mostra quanto è grande ciascuna.

- Una sinusoide pulita ha una sola riga.
- Un'onda quadra ha solo armoniche dispari (3ª, 5ª, 7ª…), che calano come 1/n.
- Un'onda triangolare ha anch'essa solo armoniche dispari, ma calano molto più in fretta (1/n²): per questo suona più "morbida".
- Un segnale tosato o raddrizzato si riempie di armoniche.

La **FFT** (Fast Fourier Transform) è l'algoritmo che calcola lo spettro da una registrazione nel tempo.

## dBV

Lo spettro è in dBV: 0 dBV è 1 V di picco, −20 dBV sono 100 mV, −40 dBV 10 mV. La scala logaritmica serve a vedere insieme righe grandi e piccolissime.

## THD

La **distorsione armonica totale** confronta le armoniche con la fondamentale:

THD = √(A2² + A3² + … + A10²) / A1

Un buon amplificatore audio sta sotto lo 0,1%. Un amplificatore che tosa arriva facilmente al 10% e oltre.

## Come si usa in ElectrON

La FFT lavora sulle tracce dell'**oscilloscopio**: metti le sonde, scegli la durata e premi **Simula**.

- **Risoluzione:** due righe si distinguono solo se distano almeno 1/durata. Con 20 ms vedi righe ogni 50 Hz; per misurare la THD di un segnale a 50 Hz servono almeno tre periodi, meglio dieci (200 ms).
- **Solo la seconda metà:** scarta l'inizio, dove i condensatori si stanno ancora caricando. Il transitorio iniziale sporca lo spettro.
- La continua (il valore medio) viene tolta prima del calcolo.
- Il passo massimo del transitorio limita la frequenza più alta che puoi vedere.

## Esempi da provare

- **Raddrizzatore a semionda** con durata 200 ms: sul condensatore resta un'ondulazione a 50 Hz con le sue armoniche.
- Un **op-amp** con guadagno troppo alto: aumenta l'ampiezza dell'ingresso finché l'uscita tosa, e guarda la THD salire.
- **Onda quadra contro onda triangolare:** confronta la velocità con cui calano le armoniche.
