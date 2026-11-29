# Analisi spettrale: finestre, leakage, zero-padding e spettrogramma

La FFT non vede un segnale infinito: vede **N campioni**, presi a frequenza fs, cioè un tratto lungo T = N/fs. Tutto quello che succede nello spettro viene da questo taglio.

## I bin e la risoluzione

La FFT calcola lo spettro su N/2 + 1 frequenze, i **bin**, distanti

Δf = fs / N = 1 / T

Per separare due toni vicini serve una registrazione **più lunga**, non una fs più alta: con 100 ms di segnale i bin distano 10 Hz, qualunque sia fs.

## Il leakage

La FFT tratta il tratto come se si ripetesse all'infinito. Se dentro entra un numero intero di periodi, la ripetizione è perfetta e la sinusoide cade tutta in un bin. Altrimenti ai bordi c'è un salto, e l'energia si **sparge** su tutti i bin vicini: è il leakage (dispersione spettrale).

Si vede bene con l'esempio "tra due bin": la riga si abbassa (fino a −3,9 dB, lo *scalloping*) e si allarga in una gonna che scende piano piano.

## Le finestre

Una finestra moltiplica il tratto per una campana che va a zero ai bordi: il salto sparisce e il leakage crolla. In cambio il lobo principale si allarga.

| Finestra | Lobo laterale | Scalloping | ENBW | Quando |
|---|---|---|---|---|
| Rettangolare | −13 dB | 3,9 dB | 1,00 bin | segnali periodici nel tratto, transitori |
| Hann | −31 dB | 1,4 dB | 1,50 bin | uso generale |
| Hamming | −43 dB | 1,8 dB | 1,36 bin | toni vicini di ampiezza simile |
| Blackman-Harris | −92 dB | 0,8 dB | 2,00 bin | toni deboli accanto a uno forte |
| Flat-top | −93 dB | 0,01 dB | 3,77 bin | misurare l'ampiezza esatta |

- Il **guadagno coerente** è la media dei pesi: ElectrON lo corregge, così una sinusoide da 1 V si legge 1 V (0 dB) con ogni finestra.
- L'**ENBW** (banda equivalente di rumore) dice quanto rumore entra in un bin: più la finestra è larga, più il pavimento sale.

## Zero-padding

Aggiungere zeri in coda allunga la FFT e infittisce i punti dello spettro: la curva si vede meglio e il picco si legge con più precisione. Ma **non aumenta la risoluzione**: due toni troppo vicini restano fusi, perché l'informazione è solo nei campioni veri. Nell'analizzatore i pallini gialli sono i bin veri, la linea è lo spettro interpolato dagli zeri.

## Il pavimento di rumore e il guadagno della FFT

Il rumore bianco si divide su tutti i bin, una sinusoide resta in uno solo. Raddoppiando N il pavimento scende di 3 dB e il tono resta dov'è: un tono 26 dB sotto il rumore, invisibile all'oscilloscopio, emerge nettamente con 8192 campioni.

## Lo spettrogramma (STFT)

Per un segnale che cambia nel tempo (voce, musica, un chirp, un modem FSK) si divide la registrazione in tratti brevi, spesso sovrapposti, e si fa la FFT di ciascuno. Messi uno accanto all'altro danno lo **spettrogramma**: tempo in orizzontale, frequenza in verticale, ampiezza a colori.

La lunghezza del tratto è un compromesso che non si può evitare:

- tratto **lungo** → righe sottili (buona risoluzione in frequenza) ma sfocate nel tempo;
- tratto **corto** → eventi netti nel tempo ma righe larghe.

Il prodotto Δt · Δf non può scendere sotto un minimo: è il principio di indeterminazione dell'analisi tempo-frequenza. Le **wavelet** aggirano il problema usando finestre lunghe per le basse frequenze e corte per le alte.

## Esempi da provare

- **Sinusoide su un bin** e poi **tra due bin**: stessa sinusoide, 5 Hz di differenza, spettro diversissimo.
- **Tono debole vicino a uno forte:** con la rettangolare il tono da 1 mV sparisce sotto la gonna; con Blackman-Harris spunta a −60 dB.
- **Zero-padding:** con 32 campioni i toni a 100 e 130 Hz restano fusi anche con 16 volte gli zeri. Porta N a 128.
- **Spettrogramma, due toni e un clic:** passa da 64 a 1024 campioni e guarda il clic sfumare mentre i toni si separano.
