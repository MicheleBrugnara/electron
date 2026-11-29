# Fasori, potenze e rifasamento

Nella rete elettrica tensioni e correnti sono sinusoidi a 50 Hz. Invece di disegnare le onde, l'elettrotecnica le rappresenta con i **fasori**: frecce che hanno per lunghezza il **valore efficace** e per angolo la **fase**. Le frecce girano tutte insieme alla pulsazione ω = 2πf, quindi basta guardarle ferme in un istante.

Un fasore è un numero complesso: V = 230∠0° V, I = 10,9∠−36,9° A. Le somme di sinusoidi della stessa frequenza diventano somme di frecce, testa a coda.

## Il valore efficace

È il valore della continua che scalderebbe una resistenza allo stesso modo. Per una sinusoide vale il picco diviso √2: i **230 V** di casa hanno un picco di **325 V**.

## Resistenze, induttanze e condensatori

| Componente | Impedenza | La corrente rispetto alla tensione |
|---|---|---|
| Resistenza R | Z = R | in fase |
| Induttanza L | Z = jωL | in **ritardo** di 90° |
| Condensatore C | Z = 1/(jωC) = −j/(ωC) | in **anticipo** di 90° |

Un carico reale, come un motore, è una resistenza con un'induttanza: la corrente è in ritardo di un angolo φ compreso tra 0° e 90°.

## Le tre potenze

- **Attiva** P = V·I·cos φ, in **W**: quella che diventa calore, luce o lavoro meccanico. È quella che si paga.
- **Reattiva** Q = V·I·sin φ, in **var**: energia che va e viene tra la rete e i campi magnetici (o elettrici) del carico, senza essere consumata. Q > 0 per i carichi induttivi, Q < 0 per i condensatori.
- **Apparente** S = V·I, in **VA**: dice quanto è carica la linea. Trasformatori e cavi si dimensionano su S, perché si scaldano con la corrente.

Le tre formano il **triangolo delle potenze**: S² = P² + Q², e **cos φ = P/S** è il **fattore di potenza**.

Nel grafico della potenza istantanea p(t) = v(t)·i(t) si vede tutto: p oscilla a 100 Hz attorno al valore medio P. Quando la corrente è sfasata, p diventa negativa per un tratto: in quegli istanti il carico restituisce energia alla rete.

## Più carichi in parallelo: Boucherot

Con i carichi in parallelo la tensione è la stessa per tutti, e le potenze si sommano:

P = P1 + P2 + …  Q = Q1 + Q2 + …

ma **le apparenti no**: S = √(P² + Q²). La corrente totale è I = S/V. Nel diagramma le correnti dei singoli carichi sono messe testa a coda e la loro somma è la corrente di linea.

## Perché rifasare

A parità di potenza attiva, un cos φ basso vuol dire più corrente: con cos φ = 0,5 la linea porta il doppio della corrente che servirebbe. Più corrente significa:

- più **perdite** nei cavi (R·I², quindi quattro volte tanto con il doppio della corrente);
- più **caduta di tensione**;
- cavi, interruttori e trasformatori **più grandi**;
- in bolletta, la **penale** sull'energia reattiva: per le forniture oltre 16,5 kW ARERA la fa pagare quando la reattiva supera il 33 % dell'attiva, cioè con cos φ sotto 0,95, con una fascia più cara sotto 0,8.

## Come si rifasa

Si mette un **condensatore in parallelo** al carico. Il condensatore assorbe reattiva negativa: fornisce sul posto quella che il motore chiede, e la rete deve portare solo la parte attiva.

Per passare da cos φ1 a cos φ2 con la potenza attiva P:

Qc = P · (tan φ1 − tan φ2)

e in monofase la capacità è

C = Qc / (ω · V²)

Esempio: un carico da 2 kW con cos φ = 0,7 da portare a 0,95 vuole Qc = 2000 · (1,020 − 0,329) = 1,38 kvar, cioè C = 1380 / (314 · 230²) = 83 µF. In commercio si sceglie il valore subito sopra, qui 90 µF da 450 V~.

Il condensatore non cambia la potenza attiva né la corrente del carico: cambia la corrente **nella linea**, a monte del punto in cui è collegato. Non si arriva mai a cos φ = 1: con il carico che varia si rischierebbe di diventare capacitivi, e la rete non lo gradisce.

## Nello strumento

- Aggiungi i carichi dal menu, con potenza e cos φ oppure come impedenza R + jX.
- Il **diagramma dei fasori** mostra la tensione (gialla, il riferimento), le correnti dei carichi testa a coda e la corrente totale (azzurra). Con il rifasamento acceso compaiono la corrente del condensatore (rosa, in anticipo di 90°) e la nuova corrente di linea (verde).
- Il **triangolo delle potenze** in basso mostra come il condensatore accorcia il lato Q.
- La **resistenza della linea** serve per vedere le perdite nei cavi prima e dopo.
