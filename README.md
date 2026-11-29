# ElectrON

Simulatore di circuiti elettronici per imparare, ripassare e progettare con componenti reali.
Applicazione desktop in Rust per macOS e Windows.

![ElectrON: amplificatore invertente con LM358, oscilloscopio e proprietà dell'op-amp](docs/schermata.png)

## Cosa fa oggi

- **Interfaccia curata**: tema scuro e chiaro (pulsante in alto a destra), caratteri Inter e
  JetBrains Mono inclusi nell'app, icone disegnate a tratto con suggerimenti e scorciatoie,
  tavolozza con anteprima del simbolo, descrizione e **ricerca** (Ctrl/Cmd+F), barra di
  stato con l'aiuto contestuale dello strumento attivo, finestra di benvenuto con i primi
  passi e l'elenco delle scorciatoie (F1).
- **Interruttori, carichi e strumenti**: interruttore (Spazio o clic per aprirlo e
  chiuderlo), potenziometro, lampadina che si illumina con la potenza, batterie con
  resistenza interna (9 V e stilo AA), amperometro e voltmetro che mostrano la misura sullo
  schema. Due esempi nuovi e due schede di teoria (comandi, effetto di carico degli
  strumenti).

- **Editor dello schema** su griglia: componenti, fili, rotazione, trascinamento (i fili
  collegati seguono il componente), zoom, **annulla e ripeti** (Cmd/Ctrl+Z,
  Cmd/Ctrl+Shift+Z).
- **Doppio clic** su un componente: una finestrella con tutti i suoi parametri, con i
  pulsanti ▲▼ che passano al valore E12 vicino per resistenze, condensatori e induttori.
- **Selezione a riquadro**: trascina sul vuoto per selezionare più componenti e fili, poi
  Canc per eliminarli.
- **Correnti animate** nei fili: i puntini scorrono nel verso della corrente, più veloci
  dove è più forte (pulsante "Correnti").
- **Punto di lavoro DC** ricalcolato a ogni modifica, con i fili colorati in base alla tensione.
- **Multimetro**: passa con il mouse su un filo o su un componente per leggere V, I e P.
- **Transitorio** con **oscilloscopio** a due canali (strumento Sonda).
- **Generatore di funzioni**: continua, sinusoide, onda quadra, triangolare e a dente di
  sega.
- **Strumenti di misura** nel pannello in basso, ognuno con la sua scheda di teoria:
  - **diagramma di Bode** (analisi AC a piccolo segnale): guadagno e fase delle sonde
    rispetto al generatore scelto, con la banda a −3 dB;
  - **FFT** delle tracce dell'oscilloscopio, in dBV, con fondamentale, valore medio e THD;
  - **sweep DC**: fa variare un parametro del componente selezionato (in scala lineare
    o logaritmica) e traccia la tensione delle sonde;
  - misure automatiche sull'oscilloscopio (media, RMS, picco-picco a regime) e
    **impedenza vista dal generatore** nel diagramma di Bode.
- **Potenza e RF**: esempi di convertitore buck 12 V → 5 V e boost 5 V → 12 V con
  componenti reali, e di rete di adattamento a L a 10 MHz, con le schede su convertitori
  switching, risonanza e adattamento d'impedenza.
- **Elettrotecnica** (pulsante "Elettrotecnica" in alto):
  - **monofase**: carichi in parallelo descritti con potenza e cos φ o come impedenza,
    diagramma dei fasori con le correnti testa a coda, triangolo delle potenze, tensione,
    corrente e potenza istantanea, perdite nella linea;
  - **trifase**: carico a stella con o senza neutro o a triangolo, anche squilibrato o con
    un ramo aperto, corrente nel neutro, spostamento del centro stella (Millman) con
    l'avviso di sovratensione, inserzione Aron;
  - **rifasamento** monofase e trifase: capacità ideale, condensatori in commercio
    (µF a 450 V~, kvar a 400 V) e confronto prima e dopo;
  - **trasformatore**: circuito equivalente dalle prove a vuoto e in corto circuito,
    diagramma di Kapp, caduta di tensione (esatta e con Kapp), perdite, rendimento al
    variare del carico, corrente di corto; esempi dal trasformatore da quadro a quelli di
    cabina MT/BT;
  - **motori**: asincrono trifase dal circuito di Steinmetz (curva coppia-velocità,
    corrente, rendimento e cos φ, avviamento diretto, stella-triangolo o con inverter,
    carico a coppia costante o quadratica e punto di lavoro) e motore in continua a
    magneti permanenti;
  - schede di teoria su fasori, potenze, rifasamento, sistemi trifase, trasformatore e
    motori.
- **Impianti** (pulsante "Impianti" in alto):
  - **protezioni**: fasce tempo-corrente dei magnetotermici in curva B, C e D e dei
    fusibili gG, tempo di intervento con una corrente di prova e limite di selettività
    tra una protezione a valle e una a monte;
  - **linee**: dal carico alla sezione del cavo (PVC o EPR, tipo di posa, temperatura e
    circuiti raggruppati) con le verifiche CEI 64-8: Ib ≤ In ≤ Iz, I2 ≤ 1,45 Iz, caduta
    di tensione, corto circuito in fondo alla linea e I²t del cavo; un pulsante sceglie
    sezione e protezione;
  - **differenziale**: guasto a terra nel sistema TT, tensione delle masse, verifica
    RA · IΔn ≤ 50 V, tempi di intervento istantaneo e selettivo, confronto con il
    magnetotermico;
  - scheda di teoria su protezioni e impianti.
- **Schemi** (pulsante "Schemi" in alto): il quadro con i suoi circuiti e lo schema
  unifilare su fogli A3 con il cartiglio, con i simboli IEC 60617 e la tabella dei dati
  di ogni linea; le fasi sono bilanciate da sole, ogni circuito è verificato con la
  CEI 64-8 (le celle in rosso non passano) e "Dimensiona" sceglie sezione e protezione;
  esempi di un appartamento, di una villetta con pompa di calore e ricarica auto e di
  un'officina con motori; oltre all'unifilare ci sono lo schema multifilare (ogni
  conduttore, dalle sbarre alla morsettiera X1 numerata) e il fronte quadro con i moduli
  DIN e il centralino più piccolo con almeno il 20 % di riserva; tutti i fogli si
  esportano in un PDF con la cornice, le zone di riferimento e il cartiglio compilato.
- **PLC** (pulsante "PLC" in alto): programmi in linguaggio a contatti (ladder, IEC
  61131-3) con contatti NA, NC e di fronte, bobine, Set e Reset, temporizzatori TON,
  TOF e TP e contatori CTU e CTD; il ciclo di scansione è simulato: i pulsanti del
  quadro si tengono premuti con il mouse, i contatti chiusi e i fili sotto tensione
  diventano verdi, si può andare una scansione alla volta; cinque esercizi (marcia e
  arresto con autoritenuta, teleinvertitore, stella-triangolo, semaforo, nastro con
  conteggio pezzi), modifica di contatti, uscite e segmenti, avviso per le bobine
  doppie e PDF su fogli A3 con il cartiglio e la tabella delle variabili.
- **Segnali** (pulsante "Segnali" in alto), elaborazione numerica dei segnali:
  - **filtri**: progetto di FIR (finestre fisse, Kaiser, Parks-McClellan equiripple) e
    IIR (Butterworth, Chebyshev I e II, ellittici, con prewarping e trasformazione
    bilineare) da una specifica in hertz: banda, transizione, ondulazione e
    attenuazione; ordine minimo automatico o a mano; modulo con la maschera della
    specifica, fase, ritardo di gruppo, piano z e risposta all'impulso; confronto
    dell'ordine tra i metodi; codice C per microcontrollore (FIR in float o Q15, IIR in
    sezioni biquad) da copiare o salvare;
  - **piano Z**: poli e zeri da trascinare, |H(z)| colorato sul piano, regione di
    convergenza, risposta in frequenza e all'impulso dal vivo, H(z) ed equazione alle
    differenze;
  - **FFT**: segnale composto da sinusoidi, onde quadre, chirp e rumore; otto
    finestre con lobo laterale, scalloping, ENBW e guadagno coerente; zero-padding
    con i bin veri in evidenza; righe trovate con interpolazione, leakage in bin,
    pavimento di rumore e SNR;
  - **spettrogramma**: STFT con lunghezza della finestra, sovrapposizione e gamma
    dei colori, su chirp, FSK, sirena, accordo e un clic in mezzo a due toni;
  - **wavelet**: scalogramma (CWT con Morlet o cappello messicano, frequenze in scala
    logaritmica e cono d'influenza), DWT con Haar, Daubechies 2/3/4 e Symlet 4, coefficienti
    per livello ed energia per ottava, pulizia dal rumore con soglia netta o morbida
    (Donoho e Johnstone) su gradini, picchi, Doppler e altri segnali di prova;
  - **campioni**: teorema di Nyquist e aliasing con una sinusoide o un'onda quadra
    (dove ricadono le armoniche), ricostruzione sinc, a gradini o lineare, convertitore
    da 1 a 24 bit con SQNR ed ENOB, dither triangolare;
  - **convoluzione**: la risposta all'impulso ribaltata che scorre sull'ingresso,
    passo per passo, con il prodotto e l'uscita che si costruisce; correlazione per
    ritrovare un codice di Barker nel rumore, un'eco o un periodo;
  - **il tuo segnale**: apre file WAV (PCM 8/16/24/32 bit o virgola mobile, mono o
    stereo) e CSV (separatore e virgola decimale riconosciuti, colonna del tempo
    facoltativa), oppure prende le tracce dell'oscilloscopio dopo un transitorio
    (pulsante "Analizza in Segnali"); forma d'onda, spettro medio, righe principali,
    spettrogramma; applica il filtro progettato nella scheda Filtri e salva il risultato
    in WAV o CSV;
  - schede di teoria sui filtri digitali, sulla trasformata Z, sull'analisi spettrale,
    sulle wavelet, sul campionamento e sulla convoluzione.
- **Componenti reali** dal catalogo, con i parametri dei datasheet:
  - diodi 1N4148, 1N4007, 1N5408, 1N5819, SS34, LED;
  - Zener BZX55C3V3, 1N4733A, 1N4742A;
  - transistor BC547B, BC557B, 2N2222A, 2N3904, 2N3906, BD139, BD140, TIP31C;
  - Darlington TIP120 e un canale dell'ULN2003;
  - MOSFET 2N7000, IRLZ44N, IRF9540N, IRF540N, IRF3205, AO3400, Si2301;
  - op-amp LM358, TL072, NE5532 e op-amp ideale;
  - regolatori AMS1117-3.3, MCP1700-3.3, LM7805, LM317;
  - pin GPIO di ATmega328P, ESP32, RP2040, STM32F103 e il TXD dell'FT232RL (livelli e
    resistenza d'uscita reali, fissi o in PWM);
  - driver di gate TC4420 e TC4429;
  - porte logiche 74HC00, 74HC02, 74HC04, 74HC08, 74HC32, 74HC86, il trigger di Schmitt
    74HC14 e le singole 74LVC1G a 3,3 V;
  - flip-flop D 74HC74 e 74LVC1G79;
  - timer NE555 e TLC555;
  - valori standard E12/E24.
- **Modelli di progetto** da inserire nello schema, ognuno con la sua scheda su come si
  scelgono i valori: alimentazione 5 V → 3,3 V con LDO, LED su un GPIO, MOSFET low-side
  da 3,3 V, relè con transistor, adattamento di livello, protezione con Zener, driver di
  gate per MOSFET di potenza.
- Il multimetro mostra la **zona di funzionamento** dei transistor, se un regolatore è in
  dropout e se un pin del microcontrollore eroga più corrente di quella garantita.
- **Logica digitale** nel transitorio: porte con soglie, resistenza d'uscita e trigger di
  Schmitt, flip-flop sul fronte di salita, timer 555. Esempi pronti: astabile con NE555,
  oscillatore con 74HC14, contatore a 2 bit.
- **Schede di teoria** in italiano per ogni componente.
- Salvataggio e apertura degli schemi (file `.electron`, testo leggibile).
- **Distinta materiali** (pulsante "Distinta"): un CSV con quantità, riferimenti, valori,
  descrizione e footprint, raggruppato per componente, da aprire con Excel o LibreOffice.
- **Esportazione verso KiCad** (pulsante "KiCad"): una netlist con i footprint reali da
  importare nell'editor PCB di KiCad (File → Importa → Netlist) per disegnare il circuito
  stampato. La scheda "Dalla simulazione al PCB" spiega i passaggi.

## Struttura

| Crate | Contenuto |
| --- | --- |
| `electron-core` | Modello del circuito, schema, netlist, catalogo, unità, file |
| `electron-sim` | Motore MNA: DC con Newton-Raphson, transitorio con trapezi ed Eulero; modelli di diodo e Zener, BJT (Ebers-Moll) e Darlington, MOSFET (livello 1), op-amp, regolatori, uscite digitali, driver di gate |
| `electron-power` | Elettrotecnica e impianti: monofase, trifase, rifasamento, trasformatore, motori, protezioni, cavi |
| `electron-plc` | PLC: ladder IEC 61131-3, simulazione del ciclo di scansione, esercizi, disegno e PDF |
| `electron-install` | Schemi degli impianti: quadro, circuiti, verifiche, unifilare, multifilare e fronte quadro a fogli, PDF |
| `electron-dsp` | Segnali: finestre, FIR (finestre, Parks-McClellan), IIR (prototipi analogici e bilineare), biquad, codice C, FFT (anche Bluestein), spettro, STFT, wavelet (DWT, CWT, pulizia), campionamento e quantizzazione, convoluzione e correlazione, lettura e scrittura WAV e CSV, generatore di segnali |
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
| Doppio clic su un componente | Finestrella dei parametri (Invio o Esc la chiudono) |
| Trascina sul vuoto | Selezione a riquadro |
| Canc | Elimina la selezione |
| Esc | Chiude la finestrella, annulla il filo in corso o la selezione, torna a Seleziona |
| Tasto destro + trascina | Sposta la vista |
| Rotella | Zoom |
| Ctrl/Cmd + S, Ctrl/Cmd + O, Ctrl/Cmd + N | Salva, Apri, Nuovo |
| Ctrl/Cmd + F | Cerca un componente (Invio prende il primo trovato) |
| I | Correnti animate sì/no |
| Spazio | Apre o chiude l'interruttore selezionato |
| F1 o ? | Elenco delle scorciatoie |

## Licenza

ElectrON è distribuito con doppia licenza, a scelta di chi lo usa:

- MIT ([LICENSE-MIT](LICENSE-MIT))
- Apache 2.0 ([LICENSE-APACHE](LICENSE-APACHE))

I caratteri Inter e JetBrains Mono in `assets/fonts` hanno la loro licenza (SIL Open Font
License), nei file `LICENSE-Inter.txt` e `LICENSE-JetBrainsMono.txt`.

A meno che tu non dica esplicitamente il contrario, ogni contributo che proponi per
l'inclusione in ElectrON è concesso con la stessa doppia licenza, senza termini aggiuntivi.
