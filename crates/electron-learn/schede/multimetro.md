# Amperometro e voltmetro

Gli strumenti veri non sono invisibili: si portano dietro una resistenza che cambia un po' il circuito che misurano. In ElectrON hanno quella di un multimetro digitale da banco.

## Amperometro

Misura la **corrente** che lo attraversa, quindi va messo **in serie**: bisogna aprire il circuito e farci passare la corrente dentro.

- Ha una resistenza interna molto piccola (qui 1 mΩ), perché non deve far cadere tensione.
- Il segno dice il verso: positivo se la corrente entra dal terminale **+**.
- **Attenzione:** messo in parallelo a un generatore è un cortocircuito. Nel multimetro vero brucia il fusibile.

## Voltmetro

Misura la **tensione** tra i suoi due puntali, quindi va messo **in parallelo** al componente, senza toccare il resto.

- Ha una resistenza d'ingresso molto grande (qui 10 MΩ), per assorbire pochissima corrente.
- Il segno è V(+) − V(−): positivo se il puntale rosso (+) è al potenziale più alto.

## L'effetto di carico

Se misuri un partitore fatto con due resistori da 10 MΩ, il voltmetro da 10 MΩ ne diventa un terzo in parallelo e la lettura scende da metà a un terzo della tensione. Con resistori da 10 kΩ l'errore è dello 0,05%: trascurabile.

Regola pratica: la resistenza del voltmetro deve essere almeno 100 volte quella vista dal punto che misuri, e quella dell'amperometro 100 volte più piccola del resto della maglia.

## Da provare in ElectrON

Costruisci un partitore con due resistori da 1 MΩ e alimentalo con 10 V. Metti il voltmetro sul resistore in basso: legge circa 4,76 V e non 5 V. Rifai la prova con due resistori da 1 kΩ.
