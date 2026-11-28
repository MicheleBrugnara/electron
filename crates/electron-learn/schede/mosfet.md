# MOSFET

Il MOSFET ha tre terminali: **drain**, **gate** e **source**. Il gate è isolato: in continua non assorbe corrente. È la **tensione** gate-source a controllare la corrente di drain.

## Le zone di funzionamento (canale N)

Con Vov = Vgs − Vth (la "tensione di overdrive"):

| Zona | Condizione | Corrente |
| --- | --- | --- |
| Interdizione | Vgs < Vth | Id ≈ 0 |
| Zona lineare (ohmica) | Vds < Vov | Id = β · (Vov · Vds − Vds² / 2) |
| Saturazione | Vds ≥ Vov | Id = β / 2 · Vov² |

Come interruttore si lavora in zona lineare: il MOSFET si comporta come una piccola resistenza, la **Rds(on)** dei datasheet.

## Livello logico o no?

Un MOSFET di potenza "normale" come l'IRF540 vuole circa 10 V sul gate per accendersi del tutto. Per pilotarlo direttamente da un microcontrollore a 5 V o 3,3 V serve un modello **a livello logico**, come l'IRLZ44N (la "L" nella sigla).

## Accorgimenti pratici

- Una resistenza da 10–100 kΩ tra gate e source tiene il MOSFET spento quando il pilota è scollegato.
- Con carichi induttivi (motori, relè) serve un diodo di ricircolo in parallelo al carico.

## Come lo simula ElectrON

Con il modello di Shichman-Hodges (il "livello 1" di SPICE), con il substrato collegato al source. Passa con il mouse sul MOSFET per leggere la zona, Vgs, Vds e Id.
