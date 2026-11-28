# Modello: Zener di protezione su un ingresso

Un segnale che può superare la tensione che l'ingresso di un microcontrollore sopporta: un sensore a 12 V, un filo lungo, un collegamento sbagliato. Una resistenza in serie e uno Zener verso massa tagliano la tensione.

## Il dimensionamento

- **Zener:** Vz uguale o di poco inferiore alla tensione di alimentazione dell'ingresso. Per un MCU a 3,3 V: BZX55C3V3.
- **Resistenza:** limita la corrente nello Zener nel caso peggiore. Con 12 V e 1 kΩ: (12 − 3,3) / 1 kΩ ≈ 8,7 mA, e lo Zener dissipa circa 30 mW.

## I limiti

Gli Zener sotto i 5 V hanno un ginocchio morbido: con pochi mA la tensione è già un po' sotto Vz, e con molti mA va sopra. Nella simulazione l'uscita arriva a circa 3,5 V con 8 mA, per via della resistenza dinamica di 85 Ω. Per segnali veloci o di precisione si usano diodi verso le alimentazioni, i diodi TVS o un circuito integrato di protezione.

## Cosa guardare nella simulazione

Ingresso a ±12 V, 50 Hz. L'uscita è tagliata in alto a circa 3,5 V (lo Zener in inversa) e in basso a circa −0,7 V (lo Zener in diretta, come un diodo normale).

## Prova a cambiare

Sostituisci lo Zener con un 1N4733A da 5,1 V e confronta la nitidezza del taglio.
