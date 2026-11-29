//! I coefficienti come codice C, pronto da incollare nel firmware di un microcontrollore.

use crate::filter::{Biquad, Filter};

/// Il formato dei numeri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `float` a 32 bit (Cortex-M4F, ESP32…).
    Float,
    /// Virgola fissa Q15 (`int16_t`, MCU senza unità in virgola mobile). Solo FIR.
    Q15,
}

/// Un identificatore C valido dal nome scelto.
pub fn c_ident(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if s.is_empty() || s.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        s.insert_str(0, "filtro_");
    }
    s.to_ascii_lowercase()
}

fn q15(v: f64) -> i16 {
    (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16
}

/// Il codice C del filtro: coefficienti e una funzione che elabora un campione alla volta.
pub fn c_code(filter: &Filter, name: &str, description: &str, format: Format) -> String {
    let id = c_ident(name);
    let mut out = String::new();
    out.push_str(&format!(
        "/*\n * {description}\n * Generato da ElectrON.\n */\n#include <stdint.h>\n\n"
    ));
    match filter {
        Filter::Fir(h) => {
            let n = h.len();
            let up = id.to_ascii_uppercase();
            out.push_str(&format!("#define {up}_N {n}\n\n"));
            match format {
                Format::Float => {
                    out.push_str(&format!("static const float {id}_h[{up}_N] = {{\n"));
                    for chunk in h.chunks(4) {
                        let line: Vec<String> =
                            chunk.iter().map(|v| format!("{v:+.9e}f")).collect();
                        out.push_str(&format!("    {},\n", line.join(", ")));
                    }
                    out.push_str("};\n\n");
                    out.push_str(&format!(
                        "static float {id}_x[{up}_N];\n\
                         static uint32_t {id}_pos;\n\n\
                         /* Un campione in ingresso, un campione in uscita (buffer circolare). */\n\
                         float {id}_step(float x)\n{{\n\
                         \x20   {id}_x[{id}_pos] = x;\n\
                         \x20   float y = 0.0f;\n\
                         \x20   uint32_t k = {id}_pos;\n\
                         \x20   for (uint32_t i = 0; i < {up}_N; i++) {{\n\
                         \x20       y += {id}_h[i] * {id}_x[k];\n\
                         \x20       k = (k == 0) ? {up}_N - 1 : k - 1;\n\
                         \x20   }}\n\
                         \x20   {id}_pos = ({id}_pos + 1) % {up}_N;\n\
                         \x20   return y;\n}}\n"
                    ));
                }
                Format::Q15 => {
                    out.push_str(&format!("static const int16_t {id}_h[{up}_N] = {{\n"));
                    for chunk in h.chunks(8) {
                        let line: Vec<String> =
                            chunk.iter().map(|v| format!("{}", q15(*v))).collect();
                        out.push_str(&format!("    {},\n", line.join(", ")));
                    }
                    out.push_str("};\n\n");
                    out.push_str(&format!(
                        "static int16_t {id}_x[{up}_N];\n\
                         static uint32_t {id}_pos;\n\n\
                         /* Ingresso e uscita in Q15; accumulo a 64 bit, uscita saturata. */\n\
                         int16_t {id}_step(int16_t x)\n{{\n\
                         \x20   {id}_x[{id}_pos] = x;\n\
                         \x20   int64_t acc = 0;\n\
                         \x20   uint32_t k = {id}_pos;\n\
                         \x20   for (uint32_t i = 0; i < {up}_N; i++) {{\n\
                         \x20       acc += (int32_t){id}_h[i] * {id}_x[k];\n\
                         \x20       k = (k == 0) ? {up}_N - 1 : k - 1;\n\
                         \x20   }}\n\
                         \x20   {id}_pos = ({id}_pos + 1) % {up}_N;\n\
                         \x20   acc >>= 15;\n\
                         \x20   if (acc > 32767) acc = 32767;\n\
                         \x20   if (acc < -32768) acc = -32768;\n\
                         \x20   return (int16_t)acc;\n}}\n"
                    ));
                }
            }
        }
        Filter::Iir { sos, .. } => {
            let n = sos.len();
            let up = id.to_ascii_uppercase();
            out.push_str(&format!(
                "#define {up}_SEZIONI {n}\n\n\
                 /* Sezioni biquad in cascata: {{b0, b1, b2, a1, a2}}, con a0 = 1. */\n\
                 static const float {id}_sos[{up}_SEZIONI][5] = {{\n"
            ));
            for Biquad { b, a } in sos {
                out.push_str(&format!(
                    "    {{ {:+.9e}f, {:+.9e}f, {:+.9e}f, {:+.9e}f, {:+.9e}f }},\n",
                    b[0], b[1], b[2], a[1], a[2]
                ));
            }
            out.push_str("};\n\n");
            out.push_str(&format!(
                "static float {id}_s[{up}_SEZIONI][2];\n\n\
                 /* Forma diretta II trasposta, una sezione dopo l'altra. */\n\
                 float {id}_step(float x)\n{{\n\
                 \x20   for (uint32_t i = 0; i < {up}_SEZIONI; i++) {{\n\
                 \x20       const float *c = {id}_sos[i];\n\
                 \x20       float y = c[0] * x + {id}_s[i][0];\n\
                 \x20       {id}_s[i][0] = c[1] * x - c[3] * y + {id}_s[i][1];\n\
                 \x20       {id}_s[i][1] = c[2] * x - c[4] * y;\n\
                 \x20       x = y;\n\
                 \x20   }}\n\
                 \x20   return x;\n}}\n"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_valido() {
        assert_eq!(c_ident("Passa basso 1k"), "passa_basso_1k");
        assert_eq!(c_ident("50Hz"), "filtro_50hz");
    }

    #[test]
    fn codice_fir_e_iir() {
        let c = c_code(
            &Filter::Fir(vec![0.25, 0.5, 0.25]),
            "lp",
            "Prova",
            Format::Float,
        );
        assert!(c.contains("#define LP_N 3"));
        assert!(c.contains("float lp_step(float x)"));
        let q = c_code(
            &Filter::Fir(vec![0.25, 0.5, 0.25]),
            "lp",
            "Prova",
            Format::Q15,
        );
        assert!(q.contains("8192, 16384, 8192"));
        let zpk = crate::filter::Zpk {
            zeros: vec![],
            poles: vec![crate::Complex::new(0.5, 0.0)],
            gain: 0.5,
        };
        let i = c_code(&Filter::iir(zpk), "iir", "Prova", Format::Float);
        assert!(i.contains("IIR_SEZIONI 1"));
    }
}
