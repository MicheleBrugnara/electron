# Sweep DC

Lo sweep fa variare un parametro di un componente e, per ogni valore, ricalcola il punto di lavoro in continua. Il risultato è un grafico della tensione delle sonde in funzione di quel parametro.

Serve per rispondere a domande come:

- Come cambia l'uscita del partitore se cambio R2?
- Da che tensione d'ingresso il regolatore comincia a regolare (il **dropout**)?
- A che tensione d'ingresso un transistor passa da interdetto a saturo (la **caratteristica di trasferimento**)?
- Come si comporta un diodo Zener al crescere della tensione?

## Come si usa in ElectrON

1. Metti una o due sonde (P) sui nodi da misurare.
2. Seleziona nello schema il componente da far variare.
3. Nella scheda **Sweep DC** scegli il parametro. ElectrON propone un intervallo attorno al valore attuale, che puoi cambiare.
4. Spunta **log** quando il parametro varia di più ordini di grandezza (resistenze, capacità): i punti si distribuiscono uniformemente per decade.
5. Premi **Avvia**.

Lo schema non viene modificato: ogni punto si calcola su una copia.

## Esempi da provare

- **Partitore:** sweep di R2 da 220 Ω a 22 kΩ in scala log. La curva segue 10 V · R2 / (R1 + R2).
- **Regolatore 5 V → 3,3 V:** sweep della tensione del generatore da 0 a 6 V. L'uscita segue l'ingresso finché non supera 3,3 V più il dropout, poi resta ferma.
- **LED su un GPIO:** sweep della resistenza in serie e guarda la tensione sul LED.
- **Transistor come interruttore:** sweep della tensione di base. La tensione di collettore crolla appena il transistor entra in conduzione.

Se in qualche punto il circuito non converge, la curva ha un buco in quel punto.
