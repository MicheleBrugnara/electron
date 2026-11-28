# Diodo

Il diodo lascia passare la corrente in un solo verso, dall'anodo al catodo. La relazione tra tensione e corrente è l'**equazione di Shockley**:

I = Is · (e^(V / (n · Vt)) − 1)

- **Is:** corrente di saturazione inversa, piccolissima (nA o meno).
- **n:** coefficiente di emissione, tra 1 e 2.
- **Vt:** tensione termica, circa 25,9 mV a temperatura ambiente.

In pratica un diodo al silicio conduce da circa 0,6–0,7 V, uno Schottky da 0,2–0,4 V, un LED rosso da circa 1,8 V.

## Componenti in commercio

| Sigla | Uso | Limiti |
| --- | --- | --- |
| 1N4148 | segnale, commutazione veloce | 100 V, 200 mA |
| 1N4007 | raddrizzatore di rete | 1000 V, 1 A |
| 1N5819 | Schottky, bassa caduta | 40 V, 1 A |

## Come lo simula ElectrON

L'equazione è esponenziale, quindi il simulatore la risolve per approssimazioni successive (metodo di Newton-Raphson): a ogni iterazione sostituisce il diodo con una conduttanza e un generatore di corrente, risolve il circuito lineare e ripete finché il risultato non cambia più.

## Da provare in ElectrON

Costruisci un raddrizzatore a semionda con una sinusoide da 10 V, un 1N4007 e 1 kΩ. Poi aggiungi un condensatore da 100 µF sul carico e osserva il ripple.
