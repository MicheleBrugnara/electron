# Modello: alimentazione 5 V → 3,3 V con LDO

Il blocco che trovi su quasi ogni scheda con un ESP32 o un STM32: i 5 V dell'USB diventano 3,3 V per il microcontrollore.

## Lo schema

- **AMS1117-3.3** tra i 5 V e il carico.
- **10 µF in ingresso** e **22 µF in uscita**, vicini ai piedini. Senza quello in uscita molti LDO oscillano.
- Il carico da 33 Ω rappresenta un ESP32 che assorbe circa 100 mA.

## I conti da fare

1. **Dropout:** l'AMS1117 vuole circa 1,1 V. 5 V − 1,1 V = 3,9 V: c'è margine. Dalla porta USB però possono arrivare anche 4,5 V, e si scende a 3,4 V: ancora sufficiente, ma di poco. Con un LDO vero come l'MCP1700 (178 mV) il problema sparisce, ma regge solo 250 mA.
2. **Potenza:** P = (5 − 3,3) V · 0,1 A + 5 V · 5 mA ≈ 0,2 W. Per un SOT-223 va bene.
3. **Picchi:** l'ESP32 assorbe picchi di 300–500 mA quando trasmette in Wi-Fi. Il condensatore d'uscita li copre per pochi microsecondi; scegli un regolatore che regga la corrente di picco.

## Cosa guardare nella simulazione

L'ingresso ha un ripple di 0,5 V a 100 Hz, come dopo un raddrizzatore. Sull'oscilloscopio l'uscita resta piatta a 3,3 V: il regolatore "assorbe" il ripple finché l'ingresso non scende sotto 3,3 V + dropout.

## Prova a cambiare

- Abbassa l'offset del generatore a 4 V: il ripple passa sull'uscita, perché il regolatore va in dropout.
- Metti un carico da 10 Ω (330 mA) e guarda la potenza dissipata nel multimetro del regolatore.
