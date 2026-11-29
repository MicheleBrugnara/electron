# Campionamento e quantizzazione

Un convertitore analogico-digitale fa due cose: **campiona** (prende il valore a istanti regolari, ogni 1/fs secondi) e **quantizza** (arrotonda quel valore al livello più vicino tra 2^N). Ognuna delle due ha il suo prezzo.

## Il teorema del campionamento

Un segnale che non contiene frequenze sopra B si ricostruisce **esattamente** dai suoi campioni se

fs > 2·B

La metà della frequenza di campionamento, fs/2, si chiama **frequenza di Nyquist**. Il CD audio campiona a 44,1 kHz perché l'orecchio arriva a 20 kHz; la telefonia a 8 kHz per una voce filtrata a 3,4 kHz.

## L'aliasing

Una frequenza sopra fs/2 non sparisce: i suoi campioni sono **identici** a quelli di una frequenza più bassa, il suo alias. Lo spettro si ripiega come un foglio piegato a fisarmonica attorno ai multipli di fs/2:

f_apparente = | f − k·fs |, con k scelto in modo che il risultato stia tra 0 e fs/2

- 9,5 kHz campionati a 10 kHz sembrano 500 Hz: è l'effetto della **ruota del carro** nei film, che sembra girare piano o all'indietro.
- 11 kHz a 10 kHz sembrano 1 kHz.
- Esattamente a fs/2 i campioni possono cadere tutti sugli zeri della sinusoide: serve fs **strettamente** maggiore di 2f.

Dopo la conversione l'aliasing non si può più correggere. Per questo davanti a ogni ADC c'è un **filtro anti-aliasing** passa-basso, e spesso si campiona più veloce del necessario (sovracampionamento) per poter usare un filtro analogico semplice.

## Le armoniche

Un'onda quadra ha armoniche dispari infinite, con ampiezza 4A/(πk). Anche se la fondamentale è sotto fs/2, le armoniche alte ricadono in banda a frequenze che non sono multiple della fondamentale: suonano stonate e sporcano lo spettro.

## La ricostruzione

- **Sinc ideale**: la somma di funzioni sin(πt)/(πt) centrate sui campioni è il passa-basso ideale a fs/2 (Whittaker-Shannon). Ridà il segnale esatto, se Nyquist è rispettato.
- **Mantenimento** (zero-order hold): un DAC tiene il valore fino al campione successivo. Il segnale esce a gradini, con copie dello spettro attorno a fs e multipli: serve un filtro di ricostruzione.
- **Lineare**: segmenti tra i punti, comodo ma non esatto vicino a fs/2.

## La quantizzazione

Con N bit e fondo scala ±V ci sono 2^N livelli, distanti un **LSB** = 2V/2^N. L'errore di arrotondamento sta tra −LSB/2 e +LSB/2; se il segnale è abbastanza "vivace" si comporta come un rumore uniforme di valore efficace LSB/√12. Per una sinusoide a fondo scala:

SQNR = 6,02·N + 1,76 dB

Ogni bit vale 6 dB: 16 bit danno circa 98 dB, 24 bit 146 dB (più di qualunque circuito analogico reale).

Al contrario, misurando il rapporto segnale/rumore e distorsione di un convertitore vero si ricavano i **bit effettivi**: ENOB = (SINAD − 1,76)/6,02.

## Il dither

Con pochi bit, o con un segnale piccolo, l'errore non è rumore: segue il segnale ed è **distorsione**, con armoniche nello spettro. Aggiungendo prima di arrotondare un piccolo rumore (il dither, di solito triangolare da ±1 LSB) l'errore diventa rumore piatto e scorrelato. Si perdono circa 4,8 dB di SNR, ma le armoniche spariscono e si riescono a sentire o misurare anche segnali più piccoli di un LSB, mediando.

## Esempi da provare

- **Ruota del carro**: in verde la ricostruzione segue la lenta sinusoide a 500 Hz, non quella vera.
- **Onda quadra**: nello spettro dei campioni compaiono righe tra le armoniche vere.
- **3 bit**: l'onda è una scala; nello spettro le armoniche della distorsione. Poi con il dither: scala più irregolare, ma spettro pulito su un fondo di rumore.
