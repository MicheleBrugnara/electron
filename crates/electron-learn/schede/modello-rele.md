# Modello: relè pilotato da un transistor

La bobina di un relè da 5 V assorbe circa 70 mA: troppi per un pin di un microcontrollore. Un transistor NPN fa da interruttore.

## Il dimensionamento

1. Corrente di collettore: Ic = 5 V / 70 Ω ≈ 71 mA (resistenza della bobina dal datasheet del relè).
2. Il BC547 ha β ≈ 300 in zona attiva, ma per essere sicuri che **saturi** si progetta con un β "forzato" di 10–20: Ib ≈ 71 mA / 15 ≈ 5 mA.
3. Rb = (VOH − Vbe) / Ib = (5 − 0,7) / 0,005 ≈ 860 Ω → **1 kΩ** (E12). Ib ≈ 4 mA, ancora entro i 20 mA del pin dell'ATmega328P.

## Il diodo di ricircolo

Il diodo 1N4148 in parallelo alla bobina, con il catodo verso il +5 V, è obbligatorio. Quando il transistor si spegne, l'induttanza della bobina genera un picco di tensione che distruggerebbe il transistor.

Effetto collaterale: il diodo rallenta il rilascio del relè. Se serve un rilascio rapido si aggiunge uno Zener in serie al diodo.

## Cosa guardare nella simulazione

Il collettore scende quasi a zero quando il transistor è acceso (saturazione, qualche decina di mV) e risale a circa 5,8 V quando si spegne: 5 V più la caduta del diodo, che conduce la corrente della bobina.

## Prova a cambiare

- Porta Rb a 22 kΩ: il multimetro mostra che il transistor resta in zona attiva e scalda.
- Sostituisci il BC547 con un canale dell'ULN2003 e togli la resistenza di base.
