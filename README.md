# ElectrON

Simulatore di circuiti elettronici per imparare, ripassare e progettare con componenti reali.
Applicazione desktop in Rust per macOS e Windows.

![ElectrON con l'esempio della carica di un condensatore](docs/schermata.png)

## Cosa fa oggi

- **Editor dello schema** su griglia: componenti, fili, rotazione, trascinamento, zoom.
- **Punto di lavoro DC** ricalcolato a ogni modifica, con i fili colorati in base alla tensione.
- **Multimetro**: passa con il mouse su un filo o su un componente per leggere V, I e P.
- **Transitorio** con **oscilloscopio** a due canali (strumento Sonda).
- **Componenti reali**: diodi 1N4148, 1N4007, 1N5819, LED; valori standard E12/E24.
- **Schede di teoria** in italiano per ogni componente.
- Salvataggio e apertura degli schemi (file `.electron`, testo leggibile).

## Struttura

| Crate | Contenuto |
| --- | --- |
| `electron-core` | Modello del circuito, schema, netlist, catalogo, unità, file |
| `electron-sim` | Motore MNA: DC con Newton-Raphson, transitorio con trapezi ed Eulero |
| `electron-learn` | Schede di teoria in Markdown |
| `electron-app` | Interfaccia grafica con Iced (eseguibile `electron`) |

## Compilare ed eseguire

Serve Rust stabile ([rustup.rs](https://rustup.rs)).

```sh
cargo run --release -p electron-app   # avvia l'applicazione
cargo test --workspace                # esegue i test
```

Ogni push su GitHub compila l'app per macOS e Windows: gli eseguibili si scaricano dalla
pagina della singola esecuzione in **Actions**, sotto **Artifacts**.

## Comandi

| Tasto | Azione |
| --- | --- |
| V / W / P | Seleziona, Filo, Sonda |
| R | Ruota il componente selezionato (o quello da piazzare) |
| Canc | Elimina la selezione |
| Esc | Annulla il filo in corso o torna a Seleziona |
| Tasto destro + trascina | Sposta la vista |
| Rotella | Zoom |
| Ctrl/Cmd + S, Ctrl/Cmd + O | Salva, Apri |
