# La trasformata Z e il piano dei poli e degli zeri

La trasformata Z fa per i segnali campionati quello che Laplace fa per quelli continui: trasforma l'equazione alle differenze in un rapporto di polinomi.

X(z) = Σ x[n] · z⁻ⁿ

Un ritardo di un campione diventa una moltiplicazione per **z⁻¹**. Così l'equazione

y[n] = x[n] + 0,5·x[n−1] − 0,8·y[n−1]

diventa Y(z)·(1 + 0,8 z⁻¹) = X(z)·(1 + 0,5 z⁻¹), cioè

H(z) = Y(z)/X(z) = (1 + 0,5 z⁻¹) / (1 + 0,8 z⁻¹)

## Poli e zeri

Scomponendo numeratore e denominatore:

H(z) = k · (z − z1)(z − z2)… / ((z − p1)(z − p2)…)

- Gli **zeri** (○) sono i punti dove H vale zero.
- I **poli** (×) sono i punti dove H va all'infinito.

I coefficienti sono reali, quindi poli e zeri complessi vengono sempre in **coppie coniugate**, simmetriche rispetto all'asse reale.

## La risposta in frequenza sta sulla circonferenza

Sostituendo z = e^(jω) si ottiene la risposta in frequenza: **è H(z) letta lungo la circonferenza unitaria**. L'angolo è la frequenza:

- angolo 0 → continua (0 Hz)
- angolo 90° → fs/4
- angolo 180° → fs/2 (Nyquist)

Per questo, nel piano colorato, la risposta in frequenza è la "strada" che la circonferenza percorre tra le colline (i poli) e le buche (gli zeri):

- un **polo vicino** alla circonferenza alza la risposta a quella frequenza: una risonanza, tanto più stretta quanto più il polo è vicino;
- uno **zero sulla** circonferenza la annulla del tutto: un notch.

## Stabilità e regione di convergenza

Un sistema causale è **stabile se tutti i poli stanno dentro la circonferenza unitaria**.

La trasformata converge solo in una regione del piano: per un sistema causale è l'esterno del cerchio che passa per il polo più lontano, |z| > |p|max. Se quella regione contiene la circonferenza, la risposta in frequenza esiste e la risposta all'impulso si spegne.

- polo dentro (r < 1): h[n] si smorza come rⁿ, in circa −1/ln r campioni;
- polo sulla circonferenza (r = 1): oscilla per sempre (un oscillatore numerico);
- polo fuori (r > 1): h[n] cresce senza limite.

## Coppie notevoli

| x[n] | X(z) | Regione |
|---|---|---|
| δ[n] | 1 | tutto il piano |
| u[n] (gradino) | 1 / (1 − z⁻¹) | ∣z∣ > 1 |
| aⁿ u[n] | 1 / (1 − a z⁻¹) | ∣z∣ > ∣a∣ |
| rⁿ cos(ω0 n) u[n] | (1 − r cos ω0 z⁻¹) / (1 − 2r cos ω0 z⁻¹ + r² z⁻²) | ∣z∣ > r |
| x[n − k] | z⁻ᵏ X(z) | come X |

## Con s e con z

Il legame esatto tra i due piani è z = e^(sT): il semipiano sinistro di Laplace (sistemi stabili) finisce dentro il cerchio unitario, l'asse jω sulla circonferenza. La trasformazione bilineare dei filtri IIR è un'approssimazione di questa relazione che conserva la stabilità.

## Esperimenti

- **Risonatore:** trascina i poli verso la circonferenza e guarda il picco crescere e la risposta all'impulso allungarsi.
- **Media mobile:** gli zeri sono distribuiti sulla circonferenza, tranne a 0 Hz. Il FIR più semplice è già un passa basso.
- **Passa tutto:** un polo in r e uno zero in 1/r con lo stesso angolo danno modulo costante: cambia solo la fase.
- **Instabile:** porta un polo fuori dal cerchio: la regione di convergenza non contiene più la circonferenza e h[n] esplode.
