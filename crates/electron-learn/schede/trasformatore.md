# Il trasformatore

Il trasformatore cambia il livello di una tensione alternata con due avvolgimenti sullo stesso nucleo di ferro. La corrente nel primario crea un flusso magnetico variabile, il flusso attraversa il secondario e ci induce una tensione.

## Il trasformatore ideale

Senza perdite e senza dispersioni le tensioni stanno nel rapporto delle spire, le correnti nel rapporto inverso:

k = V1 / V2 = N1 / N2  I1 = I2 / k

La potenza passa intatta: V1·I1 = V2·I2. Un'impedenza Z sul secondario, vista dal primario, vale **k²·Z**: per riportare un'impedenza da un lato all'altro si moltiplica o si divide per k².

Funziona solo in **alternata**: con la continua il flusso non varia e non si induce niente (e il primario, che ha una resistenza piccola, si brucia).

## Il trasformatore reale

Un trasformatore vero si descrive con il **circuito equivalente**:

- in parallelo all'ingresso il **ramo a vuoto**: **R0** rappresenta le perdite nel ferro (isteresi e correnti parassite), **X0** la corrente che serve per magnetizzare il nucleo;
- in serie l'**impedenza di corto circuito** Rcc + jXcc: **Rcc** è la resistenza dei due avvolgimenti, **Xcc** il flusso disperso che non si concatena con l'altro avvolgimento.

Il circuito "a L" dello strumento mette il ramo a vuoto direttamente all'ingresso: è un'approssimazione ottima, perché la corrente a vuoto è piccola.

## Le due prove

I parametri non si misurano smontando il trasformatore: bastano due prove, i cui risultati si trovano sul foglio di collaudo.

**Prova a vuoto**: secondario aperto, primario alla tensione nominale. Passa solo la corrente a vuoto i0 (dall'1 % di un trafo di cabina al 10-20 % di un piccolo trasformatore) e si misurano le perdite nel ferro **P0**. Da qui R0 e X0.

**Prova in corto circuito**: secondario in corto, si alza la tensione del primario finché passa la corrente nominale. Serve una tensione piccola, la **tensione di corto circuito vcc** (4-6 % per i trafo di cabina, 10 % e più per quelli piccoli). Il ferro lavora con poco flusso, quindi si misurano le perdite nel rame **Pcc**. Da qui Zcc = vcc·V/In, Rcc dalle perdite e Xcc il resto.

## Caduta di tensione

Sotto carico la tensione secondaria scende rispetto a quella a vuoto, per la caduta sull'impedenza di corto circuito. La **formula di Kapp** la stima bene:

ΔV% ≈ x · (vr · cos φ + vx · sin φ)

con x il carico rispetto al nominale, vr = Pcc/Sn in percento e vx = √(vcc² − vr²). Con un carico capacitivo sin φ è negativo e la tensione può addirittura **salire**.

Nel **diagramma di Kapp** si parte da V2, si aggiunge Rcc·I2 (parallelo alla corrente) e jXcc·I2 (in anticipo di 90° sulla corrente): la punta è la tensione a vuoto V20.

## Perdite e rendimento

- le perdite nel **ferro** sono circa **costanti**: ci sono anche a vuoto, giorno e notte;
- le perdite nel **rame** crescono con il **quadrato** del carico: Pcu = x² · Pcc.

Il rendimento è **massimo** quando le due perdite si uguagliano, cioè con il carico

x = √(P0 / Pcc)

di solito tra il 30 e il 50 %. I trasformatori di distribuzione sono progettati così perché passano gran parte del tempo a carico parziale. Il regolamento europeo Ecodesign fissa le perdite massime: un trafo da 250 kVA in olio non può superare circa 360 W a vuoto e 2,75 kW in corto.

## La corrente di corto circuito

Se il secondario va in corto, limita la corrente solo l'impedenza di corto circuito:

Icc = In / vcc

Con vcc = 4 % la corrente di corto è **25 volte** la nominale: per un 250 kVA a 400 V circa 9 kA. È il dato da cui parte la scelta del **potere di interruzione** degli interruttori del quadro a valle.

## Nello strumento

- Scegli un esempio o scrivi i dati di targa e delle prove.
- In alto il circuito equivalente con i valori calcolati, al centro il diagramma di Kapp, in basso rendimento e caduta al variare del carico.
- Prova un carico capacitivo (togli la spunta "induttivo") e guarda la caduta diventare negativa.
