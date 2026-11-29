//! Gli esercizi classici dell'automazione con il PLC.

use crate::addr::Addr::{self, *};
use crate::ladder::{Contact, Net, Output, Program, Rung, Symbol};

fn sym(addr: Addr, name: &str, comment: &str) -> Symbol {
    Symbol {
        addr,
        name: name.into(),
        comment: comment.into(),
        momentary: false,
        nc: false,
    }
}

/// Un pulsante NA.
fn button(addr: Addr, name: &str, comment: &str) -> Symbol {
    Symbol {
        momentary: true,
        ..sym(addr, name, comment)
    }
}

/// Un pulsante o un contatto NC (arresto, termico, finecorsa).
fn nc(addr: Addr, name: &str, comment: &str, momentary: bool) -> Symbol {
    Symbol {
        momentary,
        nc: true,
        ..sym(addr, name, comment)
    }
}

fn rung(comment: &str, net: Net, outputs: Vec<Output>) -> Rung {
    Rung {
        comment: comment.into(),
        net,
        outputs,
    }
}

fn s(v: Vec<Net>) -> Net {
    Net::Series(v)
}

fn p(v: Vec<Net>) -> Net {
    Net::Parallel(v)
}

fn no(a: Addr) -> Net {
    Net::no(a)
}

fn ncc(a: Addr) -> Net {
    Net::nc(a)
}

/// Marcia e arresto di un motore con l'autoritenuta.
pub fn start_stop() -> Program {
    Program {
        name: "Marcia-arresto con autoritenuta".into(),
        description: "Il pulsante di marcia eccita il teleruttore KM1, che si autoalimenta con il suo contatto. L'arresto e il relè termico sono contatti NC: nel programma si usano NA, così un filo interrotto ferma il motore (sicurezza intrinseca).".into(),
        symbols: vec![
            nc(I(0), "S0 Arresto", "Pulsante NC", true),
            button(I(1), "S1 Marcia", "Pulsante NA"),
            nc(I(2), "F1 Termico", "Contatto NC del relè termico", false),
            sym(Q(0), "KM1 Motore", "Teleruttore del motore"),
            sym(Q(1), "H1 In marcia", "Lampada verde"),
            sym(Q(2), "H2 Scatto termico", "Lampada rossa"),
        ],
        rungs: vec![
            rung(
                "Autoritenuta: marcia oppure KM1 già eccitato, arresto e termico a riposo",
                s(vec![p(vec![no(I(1)), no(Q(0))]), no(I(0)), no(I(2))]),
                vec![Output::Coil(Q(0))],
            ),
            rung("Segnalazione di marcia", no(Q(0)), vec![Output::Coil(Q(1))]),
            rung("Segnalazione di scatto del termico", ncc(I(2)), vec![Output::Coil(Q(2))]),
        ],
    }
}

/// Teleinvertitore: marcia avanti e indietro con interblocchi e finecorsa.
pub fn reversing() -> Program {
    Program {
        name: "Teleinvertitore con finecorsa".into(),
        description: "Due teleruttori invertono due fasi del motore. Ognuno ha l'autoritenuta e l'interblocco con l'altro (nel programma e, nel quadro, con i contatti NC dei teleruttori). I finecorsa NC fermano la corsa.".into(),
        symbols: vec![
            nc(I(0), "S0 Arresto", "Pulsante NC", true),
            button(I(1), "S1 Avanti", "Pulsante NA"),
            button(I(2), "S2 Indietro", "Pulsante NA"),
            nc(I(3), "SQ1 FC avanti", "Finecorsa NC", false),
            nc(I(4), "SQ2 FC indietro", "Finecorsa NC", false),
            sym(Q(0), "KM1 Avanti", "Teleruttore marcia avanti"),
            sym(Q(1), "KM2 Indietro", "Teleruttore marcia indietro"),
        ],
        rungs: vec![
            rung(
                "Marcia avanti con autoritenuta, interblocco con KM2 e con il pulsante S2",
                s(vec![
                    p(vec![no(I(1)), no(Q(0))]),
                    no(I(0)),
                    no(I(3)),
                    ncc(I(2)),
                    ncc(Q(1)),
                ]),
                vec![Output::Coil(Q(0))],
            ),
            rung(
                "Marcia indietro, simmetrica",
                s(vec![
                    p(vec![no(I(2)), no(Q(1))]),
                    no(I(0)),
                    no(I(4)),
                    ncc(I(1)),
                    ncc(Q(0)),
                ]),
                vec![Output::Coil(Q(1))],
            ),
        ],
    }
}

/// Avviamento stella-triangolo con il temporizzatore e la pausa di commutazione.
pub fn star_delta() -> Program {
    Program {
        name: "Avviamento stella-triangolo".into(),
        description: "Il motore parte a stella (corrente di spunto ridotta a un terzo) e dopo 5 s passa a triangolo. T2 lascia 100 ms tra l'apertura di KM stella e la chiusura di KM triangolo, perché i due teleruttori insieme sono un corto circuito.".into(),
        symbols: vec![
            nc(I(0), "S0 Arresto", "Pulsante NC", true),
            button(I(1), "S1 Marcia", "Pulsante NA"),
            nc(I(2), "F1 Termico", "Contatto NC del relè termico", false),
            sym(Q(0), "KM1 Linea", "Teleruttore di linea"),
            sym(Q(1), "KM2 Stella", "Teleruttore di stella"),
            sym(Q(2), "KM3 Triangolo", "Teleruttore di triangolo"),
            sym(T(0), "Tempo stella", "5 s"),
            sym(T(1), "Pausa", "100 ms di commutazione"),
        ],
        rungs: vec![
            rung(
                "Linea con autoritenuta",
                s(vec![p(vec![no(I(1)), no(Q(0))]), no(I(0)), no(I(2))]),
                vec![Output::Coil(Q(0))],
            ),
            rung(
                "Tempo di avviamento a stella",
                no(Q(0)),
                vec![Output::Ton(0, 5000)],
            ),
            rung(
                "Stella finché il tempo non scade, mai insieme al triangolo",
                s(vec![no(Q(0)), ncc(T(0)), ncc(Q(2))]),
                vec![Output::Coil(Q(1))],
            ),
            rung(
                "Pausa di commutazione",
                s(vec![no(T(0)), ncc(Q(1))]),
                vec![Output::Ton(1, 100)],
            ),
            rung(
                "Triangolo dopo la pausa",
                s(vec![no(Q(0)), no(T(1)), ncc(Q(1))]),
                vec![Output::Coil(Q(2))],
            ),
        ],
    }
}

/// Il semaforo: verde, giallo, rosso a tempo, giallo lampeggiante quando è spento.
pub fn traffic_light() -> Program {
    Program {
        name: "Semaforo".into(),
        description: "Tre temporizzatori in cascata scandiscono il ciclo verde 5 s, giallo 2 s, rosso 5 s; quando T3 scade il segmento si apre per una scansione e il ciclo riparte. Spento, il giallo lampeggia con un oscillatore fatto da due temporizzatori.".into(),
        symbols: vec![
            sym(I(0), "S1 Marcia", "Selettore marcia/lampeggio"),
            sym(Q(0), "H1 Verde", ""),
            sym(Q(1), "H2 Giallo", ""),
            sym(Q(2), "H3 Rosso", ""),
            sym(M(0), "Lampeggio", "Onda quadra 1 Hz"),
            sym(T(0), "Fine verde", "5 s"),
            sym(T(1), "Fine giallo", "7 s"),
            sym(T(2), "Fine ciclo", "12 s"),
            sym(T(3), "Lampeggio on", "0,5 s"),
            sym(T(4), "Lampeggio off", "0,5 s"),
        ],
        rungs: vec![
            rung(
                "Il ciclo: tre tempi dallo stesso istante, T3 lo fa ripartire",
                s(vec![no(I(0)), ncc(T(2))]),
                vec![Output::Ton(0, 5000), Output::Ton(1, 7000), Output::Ton(2, 12000)],
            ),
            rung("Oscillatore: metà periodo", ncc(T(4)), vec![Output::Ton(3, 500)]),
            rung("Oscillatore: altra metà", no(T(3)), vec![Output::Ton(4, 500), Output::Coil(M(0))]),
            rung(
                "Verde",
                s(vec![no(I(0)), ncc(T(0))]),
                vec![Output::Coil(Q(0))],
            ),
            rung(
                "Giallo nel ciclo o lampeggiante da spento",
                p(vec![
                    s(vec![no(I(0)), no(T(0)), ncc(T(1))]),
                    s(vec![ncc(I(0)), no(M(0))]),
                ]),
                vec![Output::Coil(Q(1))],
            ),
            rung(
                "Rosso",
                s(vec![no(I(0)), no(T(1))]),
                vec![Output::Coil(Q(2))],
            ),
        ],
    }
}

/// Il nastro che conta i pezzi e si ferma quando la scatola è piena.
pub fn counter() -> Program {
    Program {
        name: "Nastro con conteggio pezzi".into(),
        description: "La fotocellula conta i pezzi che cadono nella scatola: al decimo il nastro si ferma e si accende la lampada. Il pulsante di reset azzera il contatore per la scatola nuova. Il contatore conta i fronti di salita, quindi un pezzo fermo davanti alla fotocellula conta una volta sola.".into(),
        symbols: vec![
            nc(I(0), "S0 Arresto", "Pulsante NC", true),
            button(I(1), "S1 Marcia", "Pulsante NA"),
            button(I(2), "B1 Fotocellula", "Pezzo davanti al sensore"),
            button(I(3), "S2 Nuova scatola", "Reset del conteggio"),
            sym(Q(0), "KM1 Nastro", "Motore del nastro"),
            sym(Q(1), "H1 Scatola piena", "Lampada"),
            sym(C(0), "Pezzi", "10 per scatola"),
        ],
        rungs: vec![
            rung(
                "Nastro con autoritenuta, si ferma a scatola piena",
                s(vec![p(vec![no(I(1)), no(Q(0))]), no(I(0)), ncc(C(0))]),
                vec![Output::Coil(Q(0))],
            ),
            rung(
                "Conteggio dei pezzi con il nastro in moto",
                s(vec![no(I(2)), no(Q(0))]),
                vec![Output::Ctu(0, 10)],
            ),
            rung("Scatola piena", no(C(0)), vec![Output::Coil(Q(1))]),
            rung(
                "Nuova scatola: azzera il conteggio",
                Net::Contact(Contact::Rising, I(3)),
                vec![Output::Reset(C(0))],
            ),
        ],
    }
}

pub fn all() -> Vec<Program> {
    vec![
        start_stop(),
        reversing(),
        star_delta(),
        traffic_light(),
        counter(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Plc;

    #[test]
    fn star_delta_switches_with_a_pause() {
        let p = star_delta();
        let mut plc = Plc::for_program(&p);
        plc.inputs[1] = true;
        plc.run(&p, 30, 10);
        plc.inputs[1] = false;
        plc.run(&p, 4000, 10);
        assert!(plc.image.q[0] && plc.image.q[1] && !plc.image.q[2]);
        // Mai stella e triangolo insieme.
        for _ in 0..300 {
            plc.scan(&p, 10);
            assert!(!(plc.image.q[1] && plc.image.q[2]));
        }
        assert!(plc.image.q[2] && !plc.image.q[1]);
    }

    #[test]
    fn traffic_light_cycles() {
        let p = traffic_light();
        let mut plc = Plc::for_program(&p);
        plc.inputs[0] = true;
        let mut seen = [0u32; 3];
        for _ in 0..1200 {
            plc.scan(&p, 10);
            let on: Vec<usize> = (0..3).filter(|k| plc.image.q[*k]).collect();
            assert!(on.len() <= 1, "una luce alla volta: {on:?}");
            for k in on {
                seen[k] += 10;
            }
        }
        // 12 s: verde 5 s, giallo 2 s, rosso 5 s (a meno di una scansione).
        assert!((seen[0] as i32 - 5000).abs() <= 30, "{seen:?}");
        assert!((seen[1] as i32 - 2000).abs() <= 30, "{seen:?}");
        assert!((seen[2] as i32 - 5000).abs() <= 30, "{seen:?}");
    }

    #[test]
    fn reversing_never_closes_both() {
        let p = reversing();
        let mut plc = Plc::for_program(&p);
        plc.inputs[1] = true;
        plc.inputs[2] = true;
        plc.run(&p, 50, 10);
        assert!(!(plc.image.q[0] && plc.image.q[1]));
        plc.inputs[2] = false;
        plc.run(&p, 50, 10);
        assert!(plc.image.q[0]);
        plc.inputs[1] = false;
        plc.inputs[3] = false; // finecorsa raggiunto
        plc.run(&p, 20, 10);
        assert!(!plc.image.q[0]);
    }

    #[test]
    fn box_full_after_ten() {
        let p = counter();
        let mut plc = Plc::for_program(&p);
        plc.inputs[1] = true;
        plc.run(&p, 20, 10);
        plc.inputs[1] = false;
        for _ in 0..10 {
            plc.inputs[2] = true;
            plc.run(&p, 40, 10);
            plc.inputs[2] = false;
            plc.run(&p, 40, 10);
        }
        assert!(!plc.image.q[0] && plc.image.q[1]);
        plc.inputs[3] = true;
        plc.run(&p, 20, 10);
        assert!(!plc.image.q[1]);
    }
}
