# Diodo Zener

In diretta lo Zener è un diodo normale (circa 0,7 V). In inversa, invece di bloccare fino alla rottura, comincia a condurre in modo controllato a una tensione precisa: la **tensione Zener Vz**. Oltre Vz la tensione cresce pochissimo anche se la corrente aumenta molto.

## I parametri del datasheet

- **Vz:** la tensione inversa alla corrente di prova Izt. Le serie commerciali seguono i valori E24 (3,3 V, 5,1 V, 12 V…).
- **Izt:** la corrente di prova (5 mA per un BZX55, decine di mA per un 1N47xx da 1 W).
- **Zz:** la resistenza dinamica, cioè di quanto sale la tensione per ogni mA in più. Più è bassa, meglio stabilizza. Gli Zener sotto i 5 V hanno Zz alta e un "ginocchio" morbido.
- **Pz:** la potenza massima, Vz · Iz.

## Come si dimensiona la resistenza

Lo Zener ha sempre bisogno di una resistenza in serie che limiti la corrente:

R = (Vin − Vz) / (Iz + Icarico)

Scegli Iz tra il 10% e il 50% della corrente massima, poi controlla la potenza sia sulla resistenza sia sullo Zener **con l'ingresso al massimo e senza carico**: è il caso peggiore.

## Come lo simula ElectrON

Alla curva del diodo si aggiunge una conduzione inversa esponenziale che vale Izt a Vz, con la pendenza data da Zz. Puoi cambiare Vz e Izt nel pannello delle proprietà.

## Da provare in ElectrON

Inserisci il modello "Zener di protezione su un ingresso" e guarda come l'uscita viene tagliata a circa 3,3 V sopra e a −0,7 V sotto.
