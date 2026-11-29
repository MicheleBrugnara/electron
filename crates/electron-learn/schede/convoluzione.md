# Convoluzione e correlazione

## La risposta all'impulso

Un sistema **lineare e tempo-invariante** (un filtro, un circuito RC, una stanza che fa eco) è descritto completamente dalla sua **risposta all'impulso** h[n]: l'uscita quando all'ingresso arriva un solo campione a 1.

Ogni segnale è una somma di impulsi spostati e scalati, x[n] = Σ x[k]·δ[n−k]. Per la linearità l'uscita è la somma delle risposte a ciascuno:

y[n] = Σₖ x[k]·h[n−k] = (x * h)[n]

Questa è la **convoluzione**.

## Come si calcola a mano

1. Si ribalta h: h[−k].
2. La si sposta di n: h[n−k].
3. Si moltiplica campione per campione con x[k].
4. Si somma: è y[n].
5. Si passa a n + 1.

Nello strumento il cursore n fa proprio questo: si vede h ribaltata che scorre sull'ingresso, il prodotto e l'uscita che cresce un punto alla volta.

Proprietà utili:

- se x è lunga Lx e h è lunga Lh, y è lunga **Lx + Lh − 1**;
- la convoluzione è commutativa (x * h = h * x) e associativa: due filtri in cascata equivalgono a un filtro con h₁ * h₂;
- la somma di h è il guadagno in continua.

## Convoluzione e frequenza

Nel dominio della frequenza la convoluzione diventa un **prodotto**: Y(f) = X(f)·H(f). È il motivo per cui un filtro si descrive con la sua risposta in frequenza, e per cui le convoluzioni lunghe si calcolano con la FFT: invece di Lx·Lh moltiplicazioni ne bastano circa N·log₂N.

Attenzione: il prodotto di due DFT corrisponde alla convoluzione **circolare**, in cui la coda dell'uscita rientra all'inizio. Per ottenere quella lineare si allungano le sequenze con zeri fino ad almeno Lx + Lh − 1 campioni.

## La correlazione

La correlazione incrociata confronta due segnali al variare del ritardo ℓ:

r[ℓ] = Σₖ x[k+ℓ]·y[k]

È una convoluzione **senza ribaltare**. Dove i segnali si somigliano i prodotti sono tutti positivi e la somma cresce: il **picco** dice di quanto uno è ritardato rispetto all'altro. Normalizzata per √(Ex·Ey) vale al massimo 1.

- **Filtro adattato**: per trovare un segnale noto nel rumore si correla con il segnale stesso. Il guadagno è pari al numero di campioni sommati: un'eco 6 dB sotto il rumore emerge nettamente. Radar, sonar, GPS e Wi-Fi funzionano così.
- **Codici di Barker**: sequenze di ±1 la cui autocorrelazione ha un picco alto e lobi laterali piccolissimi (1/13 per il codice da 13). Si usano per comprimere gli impulsi radar e nel Wi-Fi 802.11b.
- **Autocorrelazione**: la correlazione di un segnale con sé stesso. Il rumore bianco dà un picco solo a ritardo zero; un'eco aggiunge un picco al suo ritardo; un segnale periodico dà picchi a ogni periodo, anche se sepolto nel rumore. Così si misura il periodo della voce (il pitch) o il ritmo di una macchina che vibra.
