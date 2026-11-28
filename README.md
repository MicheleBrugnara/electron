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

## Scaricare l'app già pronta

Ogni push su GitHub compila l'app. Nella scheda **Actions**, apri l'ultima esecuzione e
scarica da **Artifacts**:

- **ElectrON-macOS**: contiene `ElectrON-macOS.zip`. Aprilo e trascina `ElectrON.app` in
  Applicazioni. Funziona sia sui Mac Apple Silicon sia su quelli Intel. L'app non è firmata
  da uno sviluppatore Apple, quindi al primo avvio fai clic destro su `ElectrON.app` e
  scegli **Apri**, oppure esegui
  `xattr -dr com.apple.quarantine /Applications/ElectrON.app`.
- **ElectrON-Windows**: `electron.exe`. Al primo avvio Windows SmartScreen può chiedere
  conferma: scegli *Ulteriori informazioni* e poi *Esegui comunque*.

Per creare l'app per Mac in locale: `./scripts/bundle-macos.sh`.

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
