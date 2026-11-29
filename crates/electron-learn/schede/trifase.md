# Sistemi trifase

L'energia si distribuisce in **trifase**: tre sinusoidi della stessa ampiezza, sfasate di 120° l'una dall'altra. In Italia la bassa tensione è **400 V tra le fasi** e **230 V tra fase e neutro**.

## Perché tre fasi

- Con tre fili (più il neutro) si trasporta il triplo della potenza di una linea monofase con due fili: si risparmia rame.
- La potenza istantanea totale di un carico equilibrato è **costante**, non pulsa a 100 Hz: i motori girano senza vibrare.
- Tre bobine sfasate nello spazio di 120° e percorse da correnti sfasate di 120° creano un **campo magnetico rotante**: è il principio del motore asincrono.

## Tensioni di fase e concatenate

Le tensioni del generatore tra ogni fase e il neutro si chiamano **di fase**: E1, E2, E3, da 230 V. Le tensioni tra due fasi si chiamano **concatenate**: V12 = E1 − E2 e così via. Nel diagramma dei fasori si vede che

V = √3 · E  → 400 V = √3 · 230 V

e che le concatenate sono in anticipo di 30° sulle tensioni di fase.

## Stella e triangolo

Un carico trifase ha tre impedenze, che si possono collegare in due modi.

**A stella (Y)**: ogni impedenza va da una fase a un punto comune, il **centro stella**, che si può collegare al neutro. Ogni impedenza vede la tensione di fase (230 V) e la corrente di linea è quella dell'impedenza.

**A triangolo (Δ)**: ogni impedenza va tra due fasi e vede la concatenata (400 V). La corrente di linea è la differenza delle correnti di due lati, e in un carico equilibrato vale **√3** volte la corrente di lato.

A parità di impedenze, il triangolo assorbe **tre volte** la potenza della stella. È il motivo dell'**avviamento stella-triangolo** dei motori: si parte a stella per ridurre la corrente di spunto a un terzo, poi si passa a triangolo.

In tutti e due i casi, con il carico equilibrato:

P = √3 · V · I · cos φ  Q = √3 · V · I · sin φ  S = √3 · V · I

con V concatenata e I di linea.

## Carichi squilibrati e neutro

Quando le tre fasi assorbono correnti diverse (le utenze monofase di un condominio, per esempio) la loro somma non è più zero:

- **con il neutro** la differenza torna dal neutro: I_N = I1 + I2 + I3. Ogni carico continua a vedere i suoi 230 V;
- **senza neutro** la corrente non ha dove tornare, e il **centro stella del carico si sposta**. La sua tensione rispetto al neutro si trova con il **teorema di Millman**:

V_N'N = (E1·Y1 + E2·Y2 + E3·Y3) / (Y1 + Y2 + Y3)

con Y = 1/Z. Le fasi poco cariche vedono una tensione più alta, quelle molto cariche più bassa.

Per questo il **neutro interrotto** è un guasto pericoloso: con due lampade su due fasi diverse e senza neutro, le due lampade finiscono in serie sulla concatenata di 400 V; se sono diverse, la più piccola si prende quasi tutta la tensione e si brucia. Il neutro non si protegge mai con un fusibile da solo e non si interrompe senza interrompere anche le fasi.

## Misurare la potenza: l'inserzione Aron

In una linea a tre fili (senza neutro) bastano **due wattmetri**: uno con la corrente della fase 1 e la tensione V13, l'altro con la corrente della fase 2 e la tensione V23. La somma delle letture è la potenza attiva totale, anche con il carico squilibrato.

Con un carico equilibrato le due letture dicono anche il cos φ: sono uguali con cos φ = 1, una diventa zero con cos φ = 0,5 e negativa sotto. Con il neutro e un carico squilibrato l'inserzione Aron non vale più, perché c'è una quarta corrente.

## Rifasamento trifase

Si usa una batteria di tre condensatori, quasi sempre **a triangolo**: ogni condensatore vede 400 V invece di 230 V e, dato che Q = ωCV², basta **un terzo della capacità**.

Qc = P · (tan φ1 − tan φ2)

C_Δ = Qc / (3 · ω · V²)  C_Y = Qc / (3 · ω · E²) = 3 · C_Δ

I condensatori trifase si vendono in **kvar a 400 V, 50 Hz** (1, 2,5, 5, 7,5, 10, 12,5, 15, 20, 25 kvar...). Collegati a una tensione diversa danno Q = Qn · (V/400)².

## Nello strumento

- Scegli il collegamento e un esempio di carico, oppure scrivi R e X di ogni fase. Togli la spunta a una fase per aprirla.
- Nel diagramma le tensioni del generatore partono dal neutro N; con il centro stella spostato le tensioni sul carico partono dal punto N', e si vede di quanto è lontano da N.
- Sotto ci sono le correnti di linea nel tempo, con quella del neutro.
