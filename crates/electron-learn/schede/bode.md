# Diagramma di Bode

Il diagramma di Bode dice come un circuito tratta le sinusoidi di ogni frequenza. Per ciascuna frequenza mostra due cose:

- il **guadagno**, cioè quante volte l'uscita è più grande dell'ingresso, in decibel;
- la **fase**, cioè di quanto l'uscita è in ritardo (o in anticipo) sull'ingresso, in gradi.

## Decibel

G(dB) = 20 · log10(Vout / Vin)

- 0 dB: uscita uguale all'ingresso.
- +20 dB: dieci volte più grande. +40 dB: cento volte.
- −3 dB: l'ampiezza scende al 70,7%, la potenza dimezza. È il confine convenzionale della **banda passante**.
- −20 dB: un decimo.

L'asse delle frequenze è logaritmico, così una decade (da 100 Hz a 1 kHz) occupa sempre lo stesso spazio. Un filtro RC del primo ordine, oltre la sua frequenza di taglio, perde **20 dB per decade**; un filtro del secondo ordine 40 dB per decade.

## Come si usa in ElectrON

1. Metti un generatore (sinusoidale o in continua: conta solo dove si trova) come **ingresso**.
2. Metti una sonda (P) sul nodo d'**uscita**.
3. Apri la scheda **Bode**, scegli il generatore e l'intervallo di frequenze, e premi **Calcola**.

La linea continua è il guadagno (scala a sinistra), quella tratteggiata la fase (scala a destra). In alto leggi il guadagno massimo e le frequenze dove cala di 3 dB.

## Che cosa calcola davvero

È un'**analisi a piccolo segnale**: ElectrON trova prima il punto di lavoro in continua, poi linearizza diodi, transistor e amplificatori attorno a quel punto, e risolve il circuito con i numeri complessi per ogni frequenza. Per questo:

- il risultato non dipende dall'ampiezza del generatore;
- **non vede la saturazione**: un amplificatore che col segnale vero tosa appare comunque lineare. Per vedere la distorsione usa l'oscilloscopio e la FFT;
- se il punto di lavoro è sbagliato (transistor interdetto, op-amp in saturazione), anche il Bode lo sarà.

## Esempi da provare

- **Filtro RC:** con 1 kΩ e 100 nF il taglio è a 1/(2π·R·C) ≈ 1,6 kHz, e la fase lì vale −45°.
- **Amplificatore invertente con LM358:** guadagno 20 dB e fase 180° in banda. La banda finisce verso 90 kHz, perché il prodotto guadagno·banda dell'LM358 è circa 1 MHz e il guadagno di rumore è 11.
- **Emettitore comune:** il condensatore d'ingresso e quello sull'emettitore fanno da passa-alto, quindi il guadagno cala alle basse frequenze.
