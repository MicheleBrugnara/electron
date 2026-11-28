//! Algebra lineare minima: matrice densa e fattorizzazione LU con pivoting parziale.
//!
//! Per i circuiti didattici (qualche centinaio di incognite al massimo) una matrice densa
//! è più che sufficiente, ed è facile da leggere e da verificare.

/// Matrice quadrata densa, memorizzata per righe.
#[derive(Debug, Clone)]
pub struct Matrix {
    n: usize,
    data: Vec<f64>,
}

impl Matrix {
    pub fn zeros(n: usize) -> Self {
        Matrix {
            n,
            data: vec![0.0; n * n],
        }
    }

    pub fn size(&self) -> usize {
        self.n
    }

    pub fn get(&self, r: usize, c: usize) -> f64 {
        self.data[r * self.n + c]
    }

    pub fn add(&mut self, r: usize, c: usize, v: f64) {
        self.data[r * self.n + c] += v;
    }
}

/// Il sistema è singolare: almeno un'incognita non è determinata dal circuito.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Singular {
    /// Indice della colonna in cui il pivot è risultato nullo.
    pub column: usize,
}

/// Risolve `A x = b` con l'eliminazione di Gauss e il pivoting parziale.
/// `a` e `b` vengono consumati: la soluzione è restituita al posto di `b`.
pub fn solve(mut a: Matrix, mut b: Vec<f64>) -> Result<Vec<f64>, Singular> {
    let n = a.n;
    assert_eq!(b.len(), n);
    let scale = a
        .data
        .iter()
        .fold(0.0f64, |m, v| m.max(v.abs()))
        .max(1e-300);
    let tiny = scale * 1e-14;

    for k in 0..n {
        // Scelta del pivot: l'elemento più grande in valore assoluto nella colonna k.
        let (p, pivot) = (k..n)
            .map(|r| (r, a.get(r, k).abs()))
            .max_by(|x, y| x.1.total_cmp(&y.1))
            .unwrap();
        if pivot <= tiny {
            return Err(Singular { column: k });
        }
        if p != k {
            for c in 0..n {
                a.data.swap(k * n + c, p * n + c);
            }
            b.swap(k, p);
        }
        let akk = a.get(k, k);
        for r in k + 1..n {
            let f = a.get(r, k) / akk;
            if f == 0.0 {
                continue;
            }
            for c in k..n {
                a.data[r * n + c] -= f * a.data[k * n + c];
            }
            b[r] -= f * b[k];
        }
    }
    // Sostituzione all'indietro.
    for k in (0..n).rev() {
        let s: f64 = (k + 1..n).map(|c| a.get(k, c) * b[c]).sum();
        b[k] = (b[k] - s) / a.get(k, k);
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sistema_3x3() {
        // 2x + y - z = 8 ; -3x - y + 2z = -11 ; -2x + y + 2z = -3  =>  (2, 3, -1)
        let mut a = Matrix::zeros(3);
        let rows = [[2.0, 1.0, -1.0], [-3.0, -1.0, 2.0], [-2.0, 1.0, 2.0]];
        for (r, row) in rows.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                a.add(r, c, v);
            }
        }
        let x = solve(a, vec![8.0, -11.0, -3.0]).unwrap();
        for (got, want) in x.iter().zip([2.0, 3.0, -1.0]) {
            assert!((got - want).abs() < 1e-12);
        }
    }

    #[test]
    fn singolare() {
        let mut a = Matrix::zeros(2);
        a.add(0, 0, 1.0);
        a.add(0, 1, 1.0);
        a.add(1, 0, 2.0);
        a.add(1, 1, 2.0);
        assert!(solve(a, vec![1.0, 2.0]).is_err());
    }
}
