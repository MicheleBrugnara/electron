# Amplificatore operazionale

L'op-amp amplifica la differenza tra i due ingressi:

Vout = A · (V+ − V−)

con un guadagno ad anello aperto A enorme (100 000 o più). Usato da solo satura subito: si usa quasi sempre con una **retroazione negativa**, cioè con una parte dell'uscita riportata sull'ingresso −.

## Le due regole d'oro (con retroazione negativa)

1. Gli ingressi non assorbono corrente.
2. L'uscita fa tutto il possibile perché V+ = V−.

## Configurazioni di base

- **Invertente:** Av = −Rf / R1. L'ingresso − è una "massa virtuale".
- **Non invertente:** Av = 1 + Rf / R1.
- **Inseguitore (buffer):** uscita collegata all'ingresso −, Av = 1. Serve a non caricare il circuito che lo precede.

## I limiti di un op-amp reale

- **Saturazione:** l'uscita non può superare le alimentazioni. Con ±15 V un LM358 arriva a circa ±13,5 V; i modelli "rail-to-rail" arrivano quasi alle alimentazioni.
- **Prodotto guadagno-banda (GBW):** guadagno × banda è costante. Un LM358 ha GBW ≈ 1 MHz: con guadagno 10 la banda è circa 100 kHz.

## Come lo simula ElectrON

Le alimentazioni non sono terminali da collegare: sono i parametri "Uscita massima" e "Uscita minima". Il modello ha il guadagno ad anello aperto, un polo dominante (dal GBW), una resistenza d'uscita e una saturazione graduale.

## Da provare in ElectrON

Apri l'esempio "Amplificatore invertente", porta l'ampiezza del generatore a 2 V e guarda l'uscita tagliata a ±13,5 V sull'oscilloscopio.
