# Filtri digitali: FIR e IIR

Un filtro digitale è un'equazione alle differenze: ogni campione d'uscita è una combinazione dei campioni d'ingresso (e, negli IIR, delle uscite precedenti).

y[n] = b0·x[n] + b1·x[n−1] + … − a1·y[n−1] − a2·y[n−2] − …

Le frequenze di un filtro digitale si misurano rispetto alla **frequenza di campionamento** fs: tutto quello che conta sta tra 0 e **fs/2**, il limite di Nyquist. Oltre fs/2 la risposta si ripete a specchio.

## Le specifiche

- **Banda passante:** le frequenze che devono passare. L'**ondulazione** (ripple, Rp, in dB) dice di quanto il modulo può scendere.
- **Banda oscura:** le frequenze da togliere. L'**attenuazione** (As, in dB) dice di quanto almeno vanno abbassate: 40 dB vuol dire un centesimo, 60 dB un millesimo.
- **Transizione** Δf: la zona tra le due, dove il filtro è libero. È lei a decidere quasi da sola la lunghezza del filtro.

Nel grafico la **fascia verde** è la tolleranza della banda passante e la **zona rossa** è vietata in banda oscura: se la curva resta nel verde e non tocca il rosso, il filtro va bene.

## FIR: risposta finita

Un FIR usa solo gli ingressi: y[n] = Σ h[k]·x[n−k]. I coefficienti h[k] sono la risposta all'impulso.

- È **sempre stabile** (tutti i poli nell'origine).
- Con coefficienti simmetrici ha **fase lineare**: tutte le frequenze sono ritardate dello stesso tempo, (N−1)/2 campioni. La forma d'onda non si deforma: è importante per audio di qualità, dati, ECG.
- Costa: servono tanti coefficienti, circa N ≈ A / (22 · Δf/fs).

### Metodo delle finestre

Il passa basso ideale ha per risposta un seno cardinale, infinito. Lo si tronca a N campioni e lo si smussa con una **finestra**:

| Finestra | Attenuazione | Transizione (× fs/N) |
|---|---|---|
| Rettangolare | 21 dB | 0,9 |
| Hann | 44 dB | 3,1 |
| Hamming | 53 dB | 3,3 |
| Blackman | 74 dB | 5,5 |

L'attenuazione dipende **solo dalla finestra**: allungare il filtro stringe la transizione ma non abbassa i lobi. La finestra di **Kaiser** ha un parametro β che regola il compromesso: ElectrON lo sceglie dall'attenuazione richiesta (β = 0,1102·(A − 8,7) sopra 50 dB).

### Parks-McClellan (equiripple)

L'algoritmo di scambio di **Remez** cerca il FIR che rende minimo l'errore massimo: l'errore oscilla con la stessa ampiezza in tutte le bande (equiripple). Per la stessa specifica è il FIR più corto, spesso del 20–40% rispetto a Kaiser.

## IIR: risposta infinita

Un IIR riusa le uscite: bastano pochi coefficienti per una transizione ripida. Si progetta partendo da un filtro **analogico** classico e lo si porta nel digitale con la **trasformazione bilineare**:

s = 2·fs · (z − 1) / (z + 1)

La bilineare comprime tutto l'asse delle frequenze analogiche in 0…fs/2, deformandolo: per questo le frequenze di progetto si **precomprimono** prima (prewarping): Ω = 2·fs·tan(π·f/fs).

| Famiglia | Banda passante | Banda oscura | Ordine |
|---|---|---|---|
| Butterworth | piatta | monotona | alto |
| Chebyshev I | ondula | monotona | medio |
| Chebyshev II | piatta | ondula, zeri | medio |
| Ellittico (Cauer) | ondula | ondula, zeri | il più basso |

Svantaggi: la fase non è lineare (guarda il ritardo di gruppo vicino al taglio) e i poli vicini alla circonferenza rendono il filtro sensibile agli arrotondamenti.

## Sul microcontrollore

- **FIR:** un buffer circolare e N moltiplicazioni-somme a campione. Su MCU senza virgola mobile si usa la **Q15**: coefficienti moltiplicati per 32768 e salvati come int16_t, accumulo a 32 o 64 bit.
- **IIR:** mai il polinomio intero: si spezza in **sezioni biquad** (secondo ordine) in cascata, ciascuna in forma diretta II trasposta. Con ordini alti il polinomio intero perde precisione e può diventare instabile.

Il bottone **Copia** mette negli appunti il codice C pronto (coefficienti e funzione `step()`).

## Esempi da provare

- **Sensore a 1 kHz:** confronta Butterworth, Chebyshev ed ellittico: l'ordine scende da 4 a 3, ma la fase peggiora.
- **Anti-aliasing audio:** con 80 dB e una transizione di 2 kHz serve un FIR di oltre cento coefficienti. Prova Kaiser contro Parks-McClellan.
- **Ronzio a 50 Hz:** un ellittico del sesto ordine toglie la rete lasciando passare il resto.
- Togli la spunta all'**ordine minimo** e abbassalo: la curva entra nelle zone rosse.
