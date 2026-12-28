//! Camada 0 do Automato Primo: sondas algebricas em orbitas fechadas
//! (`r = 8` em Z_N[√2] e orbita ortogonal `R_D` de Selfridge com `(D/N) = -1`).

use crate::bigint::{jacobi_symbol, BigUint, MontCtx};

const TARGET8: [(i64, i64); 8] = [
    (1, 0),
    (-1, 1),
    (1, -1),
    (-1, 0),
    (-1, 0),
    (1, -1),
    (-1, 1),
    (1, 0),
];

#[derive(Clone, Debug)]
pub enum OrbitOutcome {
    Silent {
        r8_k_mod8: usize,
        rd_d: i64,
        rd_q: i64,
    },
    Composite {
        layer: &'static str,
        factor: Option<BigUint>,
        details: String,
    },
    Outside,
}

fn is_i64_square(m: i64) -> bool {
    if m < 0 {
        return false;
    }
    let r = (m as f64).sqrt() as i64;
    r * r == m || (r + 1) * (r + 1) == m
}

fn extract_defect_factor(n: &BigUint, candidates: &[BigUint]) -> Option<BigUint> {
    for c in candidates {
        let r = c.rem(n);
        if r.is_zero() {
            continue;
        }
        let g = BigUint::gcd(&r, n);
        if g > BigUint::one() && g < *n {
            return Some(g);
        }
    }
    None
}

/// Verifica a simetria de Frobenius na orbita r=8 em Z_N[√2] e, se silenciosa,
/// escala para a orbita ortogonal R_D = Z_N[X]/(X^2 - X + Q) com (D/N) = -1.
pub fn observe_orbits(n: &BigUint) -> OrbitOutcome {
    if *n < BigUint::from_u64(3) || n.is_even() {
        return OrbitOutcome::Outside;
    }

    let ctx = MontCtx::new(n);
    let k = n.sub_u64(1).unwrap().shr(1);
    let k_mod8 = (k.limbs.first().copied().unwrap_or(0) & 7) as usize;

    // Exponenciacao (2 + √2)^k mod N em Z_N[√2] (identico a dist/engine.mjs)
    let two_m = ctx.to_mont_u64(2);
    let mut a = ctx.one.clone();
    let mut b = ctx.zero();
    for i in (0..k.bit_len()).rev() {
        // (a + b√2)^2 = (a^2 + 2b^2) + (2ab)√2
        let a2 = ctx.sqr(&a);
        let b2 = ctx.sqr(&b);
        let two_b2 = ctx.mul(&two_m, &b2);
        let na = ctx.add(&a2, &two_b2);
        let ab = ctx.mul(&a, &b);
        let nb = ctx.add(&ab, &ab);
        a = na;
        b = nb;
        if k.get_bit(i) {
            // (a + b√2)*(2 + √2) = (2a + 2b) + (a + 2b)√2
            let two_a = ctx.add(&a, &a);
            let two_b = ctx.add(&b, &b);
            let na2 = ctx.add(&two_a, &two_b);
            let nb2 = ctx.add(&a, &two_b);
            a = na2;
            b = nb2;
        }
    }

    let (h0, h1) = TARGET8[k_mod8];
    let h0_m = ctx.to_mont_i64(h0);
    let h1_m = ctx.to_mont_i64(h1);
    let u = ctx.from_mont(&ctx.sub(&a, &h0_m));
    let v = ctx.from_mont(&ctx.sub(&b, &h1_m));
    if !u.is_zero() || !v.is_zero() {
        let a_norm = ctx.from_mont(&a);
        let b_norm = ctx.from_mont(&b);
        let norm_val = ctx.from_mont(&ctx.sub(&ctx.sqr(&a), &ctx.mul(&two_m, &ctx.sqr(&b))));
        let norm_m1 = if norm_val >= BigUint::one() {
            norm_val.sub_u64(1).unwrap()
        } else {
            n.sub_u64(1).unwrap()
        };
        let norm_p1 = norm_val.add_u64(1).rem(n);
        let factor = extract_defect_factor(n, &[u.clone(), v.clone(), norm_m1, norm_p1]);
        let details = match &factor {
            Some(f) => format!(
                "Residuo ({}, {}) em r=8 (Z_N[√2]) revelou fator {}",
                u, v, f
            ),
            None => format!(
                "Residuo ({}, {}) em r=8 (Z_N[√2]) provou composicao (a={}, b={})",
                u, v, a_norm, b_norm
            ),
        };
        return OrbitOutcome::Composite {
            layer: "orbita_r8",
            factor,
            details,
        };
    }

    // Quadrado perfeito
    let root = n.isqrt();
    if root.sqr() == *n {
        return OrbitOutcome::Composite {
            layer: "orbita_potencia",
            factor: Some(root.clone()),
            details: format!("Quadrado perfeito detectado ({}^2)", root),
        };
    }

    // Escolha do discriminante D de Selfridge com (D/N) = -1
    let mut m: i64 = 5;
    let (d_val, q_val): (i64, i64) = loop {
        if !is_i64_square(m) {
            let d = if m % 4 == 1 { m } else { -m };
            let q = (1 - d) / 4;
            let gd = BigUint::gcd(&BigUint::from_u64(d.unsigned_abs()), n);
            if gd > BigUint::one() && gd < *n {
                return OrbitOutcome::Composite {
                    layer: "orbita_rd_mdc",
                    factor: Some(gd.clone()),
                    details: format!("Discriminante D={} compartilhou fator {}", d, gd),
                };
            }
            if q != 0 {
                let gq = BigUint::gcd(&BigUint::from_u64(q.unsigned_abs()), n);
                if gq > BigUint::one() && gq < *n {
                    return OrbitOutcome::Composite {
                        layer: "orbita_rd_mdc",
                        factor: Some(gq.clone()),
                        details: format!("Parametro Q={} compartilhou fator {}", q, gq),
                    };
                }
            }
            if gd.is_one() && jacobi_symbol(d, n) == -1 {
                break (d, q);
            }
        }
        m += 2;
    };

    // Verifica X^N ≡ 1 - X em R_D = Z_N[X]/(X^2 - X + Q).
    // (c0 + c1 X)^2 = (c0^2 - Q c1^2) + (2 c0 c1 + c1^2) X
    let q_m = ctx.to_mont_i64(q_val);
    let mut c0 = ctx.one.clone();
    let mut c1 = ctx.zero();
    for i in (0..n.bit_len()).rev() {
        let c0_sq = ctx.sqr(&c0);
        let c1_sq = ctx.sqr(&c1);
        let qc1_sq = ctx.mul(&q_m, &c1_sq);
        let c0_c1 = ctx.mul(&c0, &c1);
        let nc0 = ctx.sub(&c0_sq, &qc1_sq);
        let nc1 = ctx.add(&ctx.add(&c0_c1, &c0_c1), &c1_sq);
        c0 = nc0;
        c1 = nc1;
        if n.get_bit(i) {
            // (c0 + c1 X) * X = (-Q c1) + (c0 + c1) X
            let nc0b = ctx.neg(&ctx.mul(&q_m, &c1));
            let nc1b = ctx.add(&c0, &c1);
            c0 = nc0b;
            c1 = nc1b;
        }
    }
    // Esperado para primo com (D/N)=-1: X^N ≡ 1 - X => c0 == 1, c1 == -1 (N-1)
    let neg_one = ctx.neg(&ctx.one);
    let du = ctx.from_mont(&ctx.sub(&c0, &ctx.one));
    let dv = ctx.from_mont(&ctx.sub(&c1, &neg_one));
    if du.is_zero() && dv.is_zero() {
        OrbitOutcome::Silent {
            r8_k_mod8: k_mod8,
            rd_d: d_val,
            rd_q: q_val,
        }
    } else {
        let factor = extract_defect_factor(n, &[du.clone(), dv.clone()]);
        let details = match &factor {
            Some(f) => format!(
                "Orbita ortogonal R_D (D={}, Q={}) detectou defeito ({}, {}) e MDC revelou fator {}",
                d_val, q_val, du, dv, f
            ),
            None => format!(
                "Orbita ortogonal R_D (D={}, Q={}) provou composicao com defeito ({}, {})",
                d_val, q_val, du, dv
            ),
        };
        OrbitOutcome::Composite {
            layer: "orbita_rd",
            factor,
            details,
        }
    }
}
