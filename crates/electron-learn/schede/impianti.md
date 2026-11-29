# Protezioni e impianti

## Perché si protegge una linea

Un cavo si scalda con il quadrato della corrente. Finché la corrente resta sotto la sua **portata Iz** l'isolante non supera la temperatura ammessa (70 °C per il PVC, 90 °C per l'EPR) e il cavo dura decenni. Oltre, l'isolante invecchia in fretta; con un corto circuito fonde in pochi secondi.

Le protezioni servono a due cose diverse:

- il **sovraccarico**: una corrente poco sopra la portata, per esempio troppi apparecchi sulla stessa presa. Si può tollerare per un po', ma non per ore;
- il **corto circuito**: centinaia o migliaia di ampere, da interrompere in pochi millisecondi.

## Il magnetotermico

Ha due sganciatori in uno:

- **termico**: una lamina bimetallica che si piega scaldandosi. È lento e segue il riscaldamento del cavo: con 1,13 In non interviene per almeno un'ora, con 1,45 In interviene entro un'ora;
- **magnetico**: una bobina che apre i contatti di colpo, in meno di 10 ms, quando la corrente supera la soglia della **curva**.

| Curva | Soglia magnetica | Uso tipico |
|---|---|---|
| B | da 3 a 5 In | linee lunghe, carichi resistivi |
| C | da 5 a 10 In | uso generale, case e uffici |
| D | da 10 a 20 In | motori, trasformatori, forti spunti |

La caratteristica è una **fascia**, non una curva: la norma (CEI EN 60898) fissa il tempo minimo e quello massimo, e ogni esemplare sta in mezzo. Sul grafico tempo-corrente il bordo tratteggiato è il tempo minimo, quello pieno il massimo.

## Il fusibile gG

Un filo calibrato che fonde. Non ha una soglia magnetica: più la corrente è alta più fonde in fretta, con una curva continua. È economico, interrompe correnti di corto altissime e limita l'energia che passa, ma va sostituito dopo ogni intervento. La corrente convenzionale di fusione è 1,6 In (1,45 In per i magnetotermici).

## La selettività

Con un guasto dovrebbe aprire **solo** la protezione più vicina, lasciando alimentato il resto dell'impianto. Le protezioni a monte e a valle sono selettive fino alla corrente in cui le loro fasce si toccano: finché la fascia di valle sta tutta a sinistra e sotto quella di monte, apre solo quella di valle.

Con due magnetotermici la selettività finisce di solito alla soglia magnetica di quello a monte: un C40 a monte di un C16 è selettivo fino a circa 200 A. Per andare oltre servono protezioni a monte ritardate o fusibili di taglia più grande.

## Dimensionare una linea

Si parte dal carico e si calcola la **corrente d'impiego**:

- monofase: Ib = P / (230 · cos φ)
- trifase: Ib = P / (√3 · 400 · cos φ)

La sezione si sceglie in modo che la **portata** Iz, corretta per temperatura e raggruppamento, sia sufficiente. Poi si verificano le condizioni della CEI 64-8:

1. **Ib ≤ In ≤ Iz**: la protezione lascia passare il carico ma non lascia scaldare il cavo;
2. **I2 ≤ 1,45 Iz**: la corrente convenzionale di intervento non supera il sovraccarico ammesso;
3. **caduta di tensione** di solito non oltre il 4 %: ΔV = k · L · Ib · (R cos φ + X sen φ), con k = 2 in monofase e √3 in trifase;
4. **corto circuito in fondo alla linea**: la protezione deve intervenire prima che il cavo si rovini. Il cavo regge l'energia **I²t ≤ k² S²** (k = 115 per il PVC, 143 per l'EPR).

La corrente di corto minima, fase-neutro in fondo alla linea, si stima con la formula convenzionale:

Icc = 0,8 · U0 / (1,5 · ρ · 2L / S)

dove 0,8 tiene conto della caduta a monte e 1,5 dei conduttori caldi. Con linee lunghe e sezioni piccole questa corrente diventa bassa e può non raggiungere la soglia magnetica: in quel caso la protezione interviene lentamente, con il termico, e il cavo non è protetto.

### I fattori di correzione

- **temperatura**: la portata tabellare è a 30 °C in aria. A 40 °C un cavo in PVC porta l'87 % (k = √((70 − 40)/(70 − 30)));
- **raggruppamento**: più circuiti nello stesso tubo si scaldano tra loro. Con 3 circuiti la portata scende al 70 %.

## Il differenziale

Il magnetotermico guarda la corrente che passa; il **differenziale** confronta quella che va sulla fase con quella che torna sul neutro. Se la differenza supera la soglia **IΔn**, vuol dire che una parte della corrente va a terra, magari attraverso una persona, e apre.

- **30 mA** e meno: protegge anche dal contatto diretto, per esempio un dito su un filo scoperto. Obbligatorio nelle case;
- **300 mA** e oltre: protegge dagli incendi e dai contatti indiretti, come generale di quadro;
- tipo **S** (selettivo): ritardato, per stare a monte di altri differenziali senza aprire insieme a loro.

Tempi massimi di intervento (CEI EN 61008): 0,3 s con IΔn, 0,15 s con 2 IΔn, 0,04 s con 5 IΔn. Per il tipo S: 0,5, 0,2 e 0,15 s.

## Il sistema TT

Nelle case italiane il neutro è messo a terra in cabina (resistenza RN) e le masse dell'impianto sono collegate al **dispersore** di casa (resistenza RA). Con un guasto la corrente torna in cabina attraverso il terreno:

Ig = U0 / (RA + RN)

Con RA di qualche decina di ohm passano pochi ampere: troppo pochi per far scattare il magnetotermico, che a pochi ampere non interviene affatto. Per questo nel sistema TT il **differenziale è indispensabile**.

La massa guasta sale alla tensione RA · Ig. La norma chiede che anche con la corrente minima di intervento la massa non superi 50 V:

**RA · IΔn ≤ 50 V**

Con un differenziale da 30 mA basta RA ≤ 1666 Ω, facile da ottenere; con uno da 1 A serve RA ≤ 50 Ω.

## Nel programma

L'area **Impianti** ha tre strumenti:

- **Protezioni**: le fasce di una protezione a valle e di una a monte, il tempo di intervento con una corrente di prova e il limite di selettività;
- **Linee**: dal carico alla sezione del cavo, con le quattro verifiche e un pulsante che sceglie sezione e protezione;
- **Differenziale**: il guasto a terra nel sistema TT, con la tensione delle masse e il confronto con il magnetotermico.

Le curve sono quelle tipiche dei cataloghi, dentro i limiti della norma; un progetto vero va verificato con le curve del costruttore e con un professionista abilitato.
