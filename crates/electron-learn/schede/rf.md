# Risonanza e adattamento d'impedenza

A radiofrequenza i componenti si comportano come **impedenze** che dipendono dalla frequenza:

- induttore: X_L = ω·L, cresce con la frequenza (fase +90°);
- condensatore: X_C = 1 / (ω·C), cala con la frequenza (fase −90°);
- con ω = 2π·f.

## Risonanza

Quando X_L = X_C, induttanza e capacità si compensano. Succede alla frequenza di risonanza

f0 = 1 / (2π·√(L·C))

- Un **LC serie** a f0 ha impedenza minima, cioè solo la sua resistenza: lascia passare il segnale.
- Un **LC parallelo** a f0 ha impedenza massima: è il "circuito accordato" delle radio.
- Il **fattore di merito Q** dice quanto è stretta la risonanza: la banda a −3 dB è f0 / Q.

## Perché adattare l'impedenza

Un generatore con resistenza interna R_s consegna la massima potenza a un carico R_L = R_s. Se il carico è diverso, parte della potenza torna indietro. Nei sistemi RF lo standard è **50 Ω**: antenne, cavi, amplificatori e strumenti sono tutti progettati per 50 Ω. Quando un carico non è 50 Ω, si mette in mezzo una **rete di adattamento**.

## La rete a L

È la rete più semplice: un componente in serie e uno in parallelo. Per adattare una resistenza bassa R_low a una alta R_high:

Q = √(R_high / R_low − 1)

- elemento in serie, dalla parte di R_low: X_s = Q · R_low;
- elemento in parallelo, sul lato di R_high: X_p = R_high / Q.

Con un induttore in serie e un condensatore in parallelo si ottiene un **passa-basso**, che attenua anche le armoniche. Scambiandoli si ottiene un passa-alto.

Esempio, da 50 Ω a 200 Ω a 10 MHz: Q = √3 ≈ 1,73, X_s = 86,6 Ω (L ≈ 1,38 µH) e X_p = 115 Ω (C ≈ 138 pF).

## Come si verifica in ElectrON

Apri l'esempio "Adattamento a L a 10 MHz".

1. **Oscilloscopio:** il generatore da 1 V con 50 Ω interni porta 0,5 V all'ingresso della rete (canale 1) e 1 V sui 200 Ω (canale 2). La potenza sul carico è 1² / (2·200) = 2,5 mW, la massima che un generatore da 1 V e 50 Ω può dare.
2. **Bode:** con ingresso V1, da 1 MHz a 100 MHz, il canale 2 tocca circa 0 dB attorno a 10 MHz.
3. **Impedenza vista dal generatore:** spunta la casella nella scheda Bode. A 10 MHz il generatore vede 100 Ω, cioè i suoi 50 Ω interni più i 50 Ω della rete adattata. Togli R1 per vedere solo la rete.

## Che cosa non è simulato

I componenti sono ideali: non ci sono la capacità parassita degli induttori, l'induttanza dei condensatori e dei collegamenti, né le linee di trasmissione. Sopra qualche decina di MHz, nei circuiti veri, contano molto.
