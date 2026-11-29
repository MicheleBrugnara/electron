# Wavelet: scalogramma, livelli e pulizia dal rumore

Lo spettrogramma guarda il segnale con una finestra di durata fissa: la stessa risoluzione in tempo e in frequenza a ogni altezza. Le **wavelet** invece usano finestre lunghe per le frequenze basse e corte per quelle alte. È quello che serve a molti segnali reali: un'onda lenta che dura a lungo, e ogni tanto un colpo breve.

## La wavelet madre e le scale

Una wavelet è una piccola onda che parte e finisce: una manciata di oscillazioni dentro un inviluppo. La trasformata confronta il segnale con versioni **dilatate** (scale grandi, frequenze basse) e **compresse** (scale piccole, frequenze alte) della stessa forma, spostate lungo il tempo.

- **Morlet**: una sinusoide dentro una gaussiana. ω₀ dice quante oscillazioni ci stanno: con ω₀ = 6 la banda relativa è circa il 28 %, con ω₀ = 12 circa il 14 % (più fine in frequenza, più lenta nel tempo).
- **Cappello messicano**: la derivata seconda della gaussiana, un solo picco con due avvallamenti. Corta nel tempo, banda relativa circa l'83 %: ottima per localizzare i transitori.

## Lo scalogramma (CWT)

La trasformata continua dà un valore per ogni istante e ogni scala. Disegnato con le frequenze in scala logaritmica è lo **scalogramma**. Il principio di indeterminazione resta, ma si distribuisce in modo diverso:

Δf / f = costante  →  Δf cresce con f, Δt cala con f

In alto il clic è una linea sottile; in basso il tono lento è una riga nitida. ElectrON calcola la CWT nel dominio della frequenza (una FFT, un prodotto per ogni scala, una FFT inversa) e la normalizza in modo che una sinusoide di ampiezza A dia |W| = A alla sua frequenza.

Vicino ai bordi la wavelet esce dal segnale e il valore è falsato: la zona velata è fuori dal **cono d'influenza**, larga quanto la wavelet a quella scala.

## La trasformata discreta (DWT)

La DWT usa solo scale che raddoppiano (le ottave) e spostamenti proporzionali alla scala. Si realizza con due filtri, un **passa-basso** h e un **passa-alto** g, seguiti dal sottocampionamento per 2:

- i **dettagli D1** sono la metà alta della banda (da fs/4 a fs/2);
- l'**approssimazione** passa al livello successivo e si divide ancora: D2 da fs/8 a fs/4, D3 da fs/16 a fs/8…
- dopo L livelli resta l'approssimazione A_L, sotto fs/2^(L+1).

Il numero totale di coefficienti è uguale al numero di campioni, e con filtri **ortonormali** l'energia si conserva e la ricostruzione è perfetta: è un cambio di base, come la FFT, ma con funzioni localizzate nel tempo.

| Famiglia | Lunghezza | Momenti nulli | Carattere |
|---|---|---|---|
| Haar | 2 | 1 | a gradini: ideale per segnali costanti a tratti |
| Daubechies 2 | 4 | 2 | la più corta tra le lisce |
| Daubechies 3 | 6 | 3 | compromesso |
| Daubechies 4 | 8 | 4 | liscia, asimmetrica |
| Symlet 4 | 8 | 4 | come Daubechies 4 ma quasi simmetrica |

Con p **momenti nulli** i tratti che somigliano a un polinomio di grado minore di p danno dettagli nulli: il segnale liscio finisce tutto nell'approssimazione, e i dettagli si accendono solo dove c'è qualcosa di brusco.

## La pulizia dal rumore

Il segnale utile si concentra in **pochi coefficienti grandi**; il rumore bianco si sparge in tanti coefficienti piccoli, uguali su tutti i livelli. Il metodo di Donoho e Johnstone:

1. si stima il rumore dai dettagli più fini, che sono quasi solo rumore: σ = mediana(|D1|) / 0,6745;
2. si usa la **soglia universale** λ = σ·√(2 ln N);
3. si azzerano i dettagli sotto soglia e si ricostruisce.

Con la soglia **netta** (hard) i coefficienti sopra soglia restano intatti: gradini e picchi conservano l'altezza, ma restano piccoli artefatti. Con quella **morbida** (soft) si accorciano tutti di λ: il risultato è più liscio ma i picchi si abbassano un po'.

A differenza di un filtro passa-basso, la soglia non toglie le alte frequenze ovunque: le tiene **dove servono**, sui fronti dei gradini e sui picchi, e le toglie altrove.

## Esempi da provare

- **Doppler**: una frequenza che scende continuamente. Lo scalogramma la segue; la FFT vedrebbe solo una macchia.
- **Gradini con rumore**: con Haar bastano poche decine di coefficienti; prova Daubechies 4 e guarda le oscillazioni ai salti.
- **Picchi stretti**: ognuno è un'alta frequenza in un istante preciso.
- **Due toni e due clic**: confronta con lo spettrogramma: qui il clic è sottile in alto e il tono lento è nitido in basso, contemporaneamente.

## Dove si usano

Compressione di immagini (JPEG 2000), elettrocardiogrammi e segnali biomedici, vibrazioni di macchine (un cuscinetto rovinato dà colpi brevi e periodici), sismica, pulizia di misure rumorose senza smussare i fronti.
