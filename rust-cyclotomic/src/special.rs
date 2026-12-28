//! Certificadores deterministicos exatos para formas especiais:
//! - Mersenne (`M_p = 2^p - 1`, Lucas-Lehmer com reducao por shift + fold)
//! - Proth (`k * 2^n + 1`, `k` impar, `k < 2^n`)
//! - Pepin / Fermat (`F_m = 2^{2^m} + 1`, `m >= 1`, base `a = 3`)
//! - LLR (`k * 2^n - 1`, `k` impar, `k < 2^n`, `n >= 3`, Lucas-Lehmer-Riesel)

use crate::aks_cyclotomic::is_small_prime;
use crate::bigint::{jacobi_symbol, BigUint};
use crate::platform::{report_progress, Timer};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecialForm {
    Mersenne { p: u64 },
    Proth { k: BigUint, n: u64 },
    Pepin { m: u32 },
    Llr { k: BigUint, n: u64 },
}

impl SpecialForm {
    pub fn kind_str(&self) -> &'static str {
        match self {
            SpecialForm::Mersenne { .. } => "mersenne",
            SpecialForm::Proth { .. } => "proth",
            SpecialForm::Pepin { .. } => "pepin",
            SpecialForm::Llr { .. } => "llr",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpecialCertData {
    pub n: BigUint,
    pub form: SpecialForm,
    pub witness_a: Option<u64>,
    pub lucas_p: Option<u64>,
    pub iterations: u64,
    pub prove_ms: f64,
}

#[derive(Clone, Debug)]
pub enum SpecialResult {
    Prime {
        details: String,
        cert: SpecialCertData,
    },
    Composite {
        details: String,
    },
    NotSpecial,
}

fn trailing_ones_u64(x: &BigUint) -> u64 {
    let mut count = 0u64;
    for &limb in &x.limbs {
        if limb == u64::MAX {
            count += 64;
        } else {
            count += (!limb).trailing_zeros() as u64;
            break;
        }
    }
    count
}

fn trailing_zeros_u64(x: &BigUint) -> u64 {
    let mut count = 0u64;
    for &limb in &x.limbs {
        if limb == 0 {
            count += 64;
        } else {
            count += limb.trailing_zeros() as u64;
            break;
        }
    }
    count
}

/// Detecta automaticamente se `n` pertence a uma das 4 formas especiais certificaveis
/// em tempo quase-linear/subquadratico (Mersenne, Pepin/Fermat, Proth ou LLR).
pub fn detect_special_form(n: &BigUint) -> Option<SpecialForm> {
    if *n < BigUint::from_u64(3) || n.is_even() {
        return None;
    }

    // 1. Mersenne: n = 2^p - 1 (todos os bits == 1, p primo impar)
    let bits = n.bit_len() as u64;
    if bits >= 3 && trailing_ones_u64(n) == bits {
        if is_small_prime(bits) {
            return Some(SpecialForm::Mersenne { p: bits });
        }
        return None;
    }

    // 2. Pepin (Fermat): n = 2^{2^m} + 1 (m >= 1)
    let nm1 = n.sub_u64(1).unwrap();
    let tz_m1 = trailing_zeros_u64(&nm1);
    let k_plus = nm1.shr(tz_m1 as usize);
    if k_plus.is_one() && tz_m1 >= 2 && (tz_m1 & (tz_m1 - 1)) == 0 {
        let m = tz_m1.trailing_zeros();
        return Some(SpecialForm::Pepin { m });
    }

    // 3. Proth: n = k * 2^e + 1 com k impar e k < 2^e
    if tz_m1 >= 2 && k_plus < BigUint::one().shl(tz_m1 as usize) {
        return Some(SpecialForm::Proth {
            k: k_plus,
            n: tz_m1,
        });
    }

    // 4. LLR: n = k * 2^e - 1 com k impar, k < 2^e e e >= 3
    let np1 = n.add_u64(1);
    let tz_p1 = trailing_zeros_u64(&np1);
    let k_minus = np1.shr(tz_p1 as usize);
    if tz_p1 >= 3 && k_minus > BigUint::one() && k_minus < BigUint::one().shl(tz_p1 as usize) {
        return Some(SpecialForm::Llr {
            k: k_minus,
            n: tz_p1,
        });
    }

    None
}

/// Reducao rapida `x mod (2^p - 1)` por shift + soma (fold), sem divisao.
fn mod_mersenne(mut x: BigUint, p: usize, mp: &BigUint) -> BigUint {
    let full_limbs = p / 64;
    let rem_bits = p % 64;
    let top_mask = if rem_bits == 0 {
        0u64
    } else {
        (1u64 << rem_bits) - 1
    };

    while x.bit_len() > p {
        let hi = x.shr(p);
        let mut lo_limbs = if x.limbs.len() > full_limbs + usize::from(rem_bits != 0) {
            x.limbs[..full_limbs + usize::from(rem_bits != 0)].to_vec()
        } else {
            x.limbs
        };
        if rem_bits != 0 && lo_limbs.len() == full_limbs + 1 {
            lo_limbs[full_limbs] &= top_mask;
        }
        let mut lo = BigUint { limbs: lo_limbs };
        lo.normalize();
        x = lo.add(&hi);
    }
    if x == *mp {
        BigUint::zero()
    } else {
        x
    }
}

/// Reducao rapida `x mod (k * 2^n ± 1)` usando shift + multiplicacao pequena quando `k` eh curto,
/// ou `rem` de Knuth como fallback geral.
#[inline]
fn reduce_proth_or_llr(x: BigUint, modulus: &BigUint) -> BigUint {
    if x < *modulus {
        x
    } else {
        x.rem(modulus)
    }
}

/// Calcula `V_k(p, 1) mod n` da sequencia de Lucas com `V_0 = 2, V_1 = p, V_{i+j} = V_i V_j - V_{i-j}`.
fn lucas_v_mod(p: u64, k: &BigUint, n: &BigUint) -> BigUint {
    let two = BigUint::from_u64(2);
    if k.is_zero() {
        return two;
    }
    let pm = BigUint::from_u64(p).rem(n);
    if k.is_one() {
        return pm;
    }
    // Escada de Montgomery para (V_m, V_{m+1})
    let mut u = two.clone();
    let mut v = pm.clone();
    let bits = k.bit_len();
    for i in (0..bits).rev() {
        if k.get_bit(i) {
            // (u, v) <- (u*v - p, v^2 - 2)
            let uv = u.mul(&v).rem(n);
            u = if uv >= pm {
                uv.sub_checked(&pm).unwrap()
            } else {
                uv.add(n).sub_checked(&pm).unwrap()
            };
            let v2 = v.sqr().rem(n);
            v = if v2 >= two {
                v2.sub_checked(&two).unwrap()
            } else {
                v2.add(n).sub_checked(&two).unwrap()
            };
        } else {
            // (u, v) <- (u^2 - 2, u*v - p)
            let uv = u.mul(&v).rem(n);
            v = if uv >= pm {
                uv.sub_checked(&pm).unwrap()
            } else {
                uv.add(n).sub_checked(&pm).unwrap()
            };
            let u2 = u.sqr().rem(n);
            u = if u2 >= two {
                u2.sub_checked(&two).unwrap()
            } else {
                u2.add(n).sub_checked(&two).unwrap()
            };
        }
    }
    u
}

/// Exponenciacao modular `a^exp mod n` reportando progresso para formas Proth/Pepin.
fn mod_pow_progress(a: u64, exp: &BigUint, n: &BigUint, report_prog: bool) -> BigUint {
    let mut res = BigUint::one();
    let mut base = BigUint::from_u64(a).rem(n);
    let bits = exp.bit_len();
    let total = bits.min(u32::MAX as usize) as u32;
    for i in 0..bits {
        if exp.get_bit(i) {
            res = reduce_proth_or_llr(res.mul(&base), n);
        }
        if i + 1 < bits {
            base = reduce_proth_or_llr(base.sqr(), n);
        }
        if report_prog && ((i + 1) & 63) == 0 {
            report_progress((i + 1) as u32, total);
        }
    }
    if report_prog {
        report_progress(total, total);
    }
    res
}

fn find_proth_base(n: &BigUint) -> Option<u64> {
    let mut a = 2u64;
    while a < 10_000 {
        if jacobi_symbol(a as i64, n) == -1 {
            return Some(a);
        }
        a += 1;
    }
    None
}

fn find_llr_p(n: &BigUint) -> Option<u64> {
    let mut p = 3u64;
    while p < 10_000 {
        let pm2 = p - 2;
        let pp2 = p + 2;
        let g = BigUint::gcd(&BigUint::from_u64(p * p - 4), n);
        if g.is_one() && jacobi_symbol(pm2 as i64, n) == 1 && jacobi_symbol(pp2 as i64, n) == -1 {
            return Some(p);
        }
        p += 1;
    }
    None
}

/// Executa a prova deterministica da forma especial de `n`.
pub fn prove_special(n: &BigUint) -> SpecialResult {
    let Some(form) = detect_special_form(n) else {
        return SpecialResult::NotSpecial;
    };
    let t0 = Timer::now();
    match form {
        SpecialForm::Mersenne { p } => {
            if !is_small_prime(p) {
                return SpecialResult::Composite {
                    details: format!("Expoente p={} de Mersenne nao eh primo.", p),
                };
            }
            let p_usize = p as usize;
            let iters = p - 2;
            let mut s = BigUint::from_u64(4);
            let two = BigUint::from_u64(2);
            let total = iters.min(u32::MAX as u64) as u32;
            for i in 0..iters {
                let sq = s.sqr();
                let red = mod_mersenne(sq, p_usize, n);
                s = if red >= two {
                    red.sub_checked(&two).unwrap()
                } else {
                    red.add(n).sub_checked(&two).unwrap()
                };
                if ((i + 1) & 63) == 0 {
                    report_progress((i + 1) as u32, total);
                }
            }
            report_progress(total, total);
            let ms = t0.elapsed_ms();
            if s.is_zero() {
                SpecialResult::Prime {
                    details: format!(
                        "Primo de Mersenne M_{} = 2^{} - 1 ({} bits) certificado via Lucas-Lehmer em {:.2} ms.",
                        p,
                        p,
                        n.bit_len(),
                        ms
                    ),
                    cert: SpecialCertData {
                        n: n.clone(),
                        form: SpecialForm::Mersenne { p },
                        witness_a: None,
                        lucas_p: None,
                        iterations: iters,
                        prove_ms: ms,
                    },
                }
            } else {
                SpecialResult::Composite {
                    details: format!(
                        "M_{} = 2^{} - 1 composto (residuo Lucas-Lehmer != 0 apos {} iteracoes).",
                        p, p, iters
                    ),
                }
            }
        }
        SpecialForm::Pepin { m } => {
            let exp = n.sub_u64(1).unwrap().shr(1);
            let res = mod_pow_progress(3, &exp, n, true);
            let ms = t0.elapsed_ms();
            if res == n.sub_u64(1).unwrap() {
                SpecialResult::Prime {
                    details: format!(
                        "Primo de Fermat F_{} = 2^(2^{}) + 1 ({} bits) certificado via teste de Pepin (a=3) em {:.2} ms.",
                        m,
                        m,
                        n.bit_len(),
                        ms
                    ),
                    cert: SpecialCertData {
                        n: n.clone(),
                        form: SpecialForm::Pepin { m },
                        witness_a: Some(3),
                        lucas_p: None,
                        iterations: exp.bit_len() as u64,
                        prove_ms: ms,
                    },
                }
            } else {
                SpecialResult::Composite {
                    details: format!(
                        "Numero de Fermat F_{} = 2^(2^{}) + 1 composto (teste de Pepin a=3 falhou).",
                        m, m
                    ),
                }
            }
        }
        SpecialForm::Proth { k, n: exp_n } => {
            let Some(a) = find_proth_base(n) else {
                return SpecialResult::NotSpecial;
            };
            let exp = n.sub_u64(1).unwrap().shr(1);
            let res = mod_pow_progress(a, &exp, n, true);
            let ms = t0.elapsed_ms();
            if res == n.sub_u64(1).unwrap() {
                SpecialResult::Prime {
                    details: format!(
                        "Primo de Proth {}*2^{} + 1 ({} bits) certificado com base a={} em {:.2} ms.",
                        k,
                        exp_n,
                        n.bit_len(),
                        a,
                        ms
                    ),
                    cert: SpecialCertData {
                        n: n.clone(),
                        form: SpecialForm::Proth { k, n: exp_n },
                        witness_a: Some(a),
                        lucas_p: None,
                        iterations: exp.bit_len() as u64,
                        prove_ms: ms,
                    },
                }
            } else {
                SpecialResult::Composite {
                    details: format!(
                        "Numero de Proth {}*2^{} + 1 composto (a={} nao satisfez a^((N-1)/2) ≡ -1 mod N).",
                        k, exp_n, a
                    ),
                }
            }
        }
        SpecialForm::Llr { k, n: exp_n } => {
            let Some(p_val) = find_llr_p(n) else {
                return SpecialResult::NotSpecial;
            };
            let iters = exp_n - 2;
            let mut u = lucas_v_mod(p_val, &k, n);
            let two = BigUint::from_u64(2);
            let total = iters.min(u32::MAX as u64) as u32;
            for i in 0..iters {
                let u2 = reduce_proth_or_llr(u.sqr(), n);
                u = if u2 >= two {
                    u2.sub_checked(&two).unwrap()
                } else {
                    u2.add(n).sub_checked(&two).unwrap()
                };
                if ((i + 1) & 63) == 0 {
                    report_progress((i + 1) as u32, total);
                }
            }
            report_progress(total, total);
            let ms = t0.elapsed_ms();
            if u.is_zero() {
                SpecialResult::Prime {
                    details: format!(
                        "Primo LLR {}*2^{} - 1 ({} bits) certificado via Lucas-Lehmer-Riesel (P={}) em {:.2} ms.",
                        k,
                        exp_n,
                        n.bit_len(),
                        p_val,
                        ms
                    ),
                    cert: SpecialCertData {
                        n: n.clone(),
                        form: SpecialForm::Llr { k, n: exp_n },
                        witness_a: None,
                        lucas_p: Some(p_val),
                        iterations: iters,
                        prove_ms: ms,
                    },
                }
            } else {
                SpecialResult::Composite {
                    details: format!(
                        "Numero LLR {}*2^{} - 1 composto (residuo LLR != 0 com P={}).",
                        k, exp_n, p_val
                    ),
                }
            }
        }
    }
}

/// Verifica independentemente um certificado de forma especial (`mersenne`, `proth`, `pepin`, `llr`).
pub fn verify_special_cert_data(
    n: &BigUint,
    form: &SpecialForm,
    witness_a: Option<u64>,
    lucas_p: Option<u64>,
) -> Result<(), String> {
    if *n < BigUint::from_u64(3) || n.is_even() {
        return Err("FALHA: N invalido no certificado especial.".to_string());
    }
    match form {
        SpecialForm::Mersenne { p } => {
            if !is_small_prime(*p) || *p < 3 {
                return Err(format!("FALHA: expoente p={} nao eh primo impar.", p));
            }
            let expected = BigUint::one().shl(*p as usize).sub_u64(1).unwrap();
            if *n != expected {
                return Err("FALHA: N != 2^p - 1.".to_string());
            }
            let p_usize = *p as usize;
            let mut s = BigUint::from_u64(4);
            let two = BigUint::from_u64(2);
            for _ in 0..(*p - 2) {
                let red = mod_mersenne(s.sqr(), p_usize, n);
                s = if red >= two {
                    red.sub_checked(&two).unwrap()
                } else {
                    red.add(n).sub_checked(&two).unwrap()
                };
            }
            if !s.is_zero() {
                return Err("FALHA: residuo Lucas-Lehmer != 0.".to_string());
            }
            Ok(())
        }
        SpecialForm::Pepin { m } => {
            if *m < 1 {
                return Err("FALHA: m invalido no certificado de Pepin.".to_string());
            }
            let e = 1usize.checked_shl(*m).ok_or("FALHA: overflow em 2^m.")?;
            let expected = BigUint::one().shl(e).add_u64(1);
            if *n != expected {
                return Err("FALHA: N != 2^(2^m) + 1.".to_string());
            }
            let exp = n.sub_u64(1).unwrap().shr(1);
            let res = mod_pow_progress(3, &exp, n, false);
            if res != n.sub_u64(1).unwrap() {
                return Err("FALHA: teste de Pepin (a=3) falhou.".to_string());
            }
            Ok(())
        }
        SpecialForm::Proth { k, n: exp_n } => {
            if k.is_zero() || k.is_even() || *k >= BigUint::one().shl(*exp_n as usize) {
                return Err("FALHA: parametros invalidos para Proth (k impar < 2^n).".to_string());
            }
            let expected = k.shl(*exp_n as usize).add_u64(1);
            if *n != expected {
                return Err("FALHA: N != k*2^n + 1.".to_string());
            }
            let a = witness_a.ok_or("FALHA: base 'a' ausente no certificado de Proth.")?;
            if a < 2 || jacobi_symbol(a as i64, n) != -1 {
                return Err(format!("FALHA: base a={} invalida para Proth.", a));
            }
            let exp = n.sub_u64(1).unwrap().shr(1);
            let res = mod_pow_progress(a, &exp, n, false);
            if res != n.sub_u64(1).unwrap() {
                return Err("FALHA: criterio de Proth falhou.".to_string());
            }
            Ok(())
        }
        SpecialForm::Llr { k, n: exp_n } => {
            if *exp_n < 3
                || *k <= BigUint::one()
                || k.is_even()
                || *k >= BigUint::one().shl(*exp_n as usize)
            {
                return Err("FALHA: parametros invalidos para LLR.".to_string());
            }
            let expected = k.shl(*exp_n as usize).sub_u64(1).unwrap();
            if *n != expected {
                return Err("FALHA: N != k*2^n - 1.".to_string());
            }
            let p_val = lucas_p.ok_or("FALHA: parametro 'P' ausente no certificado LLR.")?;
            if p_val < 3 {
                return Err("FALHA: parametro P < 3 no certificado LLR.".to_string());
            }
            if !BigUint::gcd(&BigUint::from_u64(p_val * p_val - 4), n).is_one() {
                return Err("FALHA: gcd(P^2 - 4, N) != 1.".to_string());
            }
            if jacobi_symbol((p_val - 2) as i64, n) != 1
                || jacobi_symbol((p_val + 2) as i64, n) != -1
            {
                return Err("FALHA: condicoes de Jacobi para P falharam em LLR.".to_string());
            }
            let mut u = lucas_v_mod(p_val, k, n);
            let two = BigUint::from_u64(2);
            for _ in 0..(*exp_n - 2) {
                let u2 = reduce_proth_or_llr(u.sqr(), n);
                u = if u2 >= two {
                    u2.sub_checked(&two).unwrap()
                } else {
                    u2.add(n).sub_checked(&two).unwrap()
                };
            }
            if !u.is_zero() {
                return Err("FALHA: residuo LLR != 0.".to_string());
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mersenne(p: usize) -> BigUint {
        BigUint::one().shl(p).sub_u64(1).unwrap()
    }

    #[test]
    fn test_mersenne_primes_and_composites() {
        for p in [31usize, 127, 1279, 4423] {
            let n = mersenne(p);
            assert_eq!(detect_special_form(&n), Some(SpecialForm::Mersenne { p: p as u64 }));
            match prove_special(&n) {
                SpecialResult::Prime { cert, .. } => {
                    verify_special_cert_data(&n, &cert.form, cert.witness_a, cert.lucas_p)
                        .expect("verificacao Mersenne falhou");
                }
                other => panic!("Esperava M_{} primo, obteve {:?}", p, other),
            }
        }
        // Compostos: M_11, M_23, M_67
        for p in [11usize, 23, 67] {
            let n = mersenne(p);
            assert!(
                matches!(prove_special(&n), SpecialResult::Composite { .. }),
                "M_{} deveria ser composto",
                p
            );
        }
        // M_19937 (19.937 bits!) + medicao de tempo
        let t0 = Timer::now();
        let m19937 = mersenne(19937);
        match prove_special(&m19937) {
            SpecialResult::Prime { cert, details } => {
                eprintln!("M_19937: {} ({:.2}ms total)", details, t0.elapsed_ms());
                assert_eq!(cert.iterations, 19935);
            }
            other => panic!("Esperava M_19937 primo, obteve {:?}", other),
        }
    }

    #[test]
    fn test_pepin_fermat() {
        let f4 = BigUint::one().shl(16).add_u64(1); // 65537 (primo)
        assert_eq!(detect_special_form(&f4), Some(SpecialForm::Pepin { m: 4 }));
        match prove_special(&f4) {
            SpecialResult::Prime { cert, .. } => {
                verify_special_cert_data(&f4, &cert.form, cert.witness_a, cert.lucas_p).unwrap();
            }
            other => panic!("F_4 deveria ser primo: {:?}", other),
        }
        let f5 = BigUint::one().shl(32).add_u64(1); // 4294967297 (composto)
        assert_eq!(detect_special_form(&f5), Some(SpecialForm::Pepin { m: 5 }));
        assert!(matches!(prove_special(&f5), SpecialResult::Composite { .. }));
    }

    #[test]
    fn test_proth_primes_and_composites() {
        // 3 * 2^30 + 1 (primo), 5 * 2^55 + 1 (primo), 3 * 2^16 + 1 (composto)
        let p1 = BigUint::from_u64(3).shl(30).add_u64(1);
        match prove_special(&p1) {
            SpecialResult::Prime { cert, .. } => {
                verify_special_cert_data(&p1, &cert.form, cert.witness_a, cert.lucas_p).unwrap();
            }
            other => panic!("Proth primo falhou: {:?}", other),
        }
        let p2 = BigUint::from_u64(5).shl(55).add_u64(1);
        match prove_special(&p2) {
            SpecialResult::Prime { cert, .. } => {
                verify_special_cert_data(&p2, &cert.form, cert.witness_a, cert.lucas_p).unwrap();
            }
            other => panic!("Proth 5*2^55+1 falhou: {:?}", other),
        }
        let c1 = BigUint::from_u64(3).shl(16).add_u64(1);
        assert!(matches!(prove_special(&c1), SpecialResult::Composite { .. }));
    }

    #[test]
    fn test_llr_primes_and_composites() {
        // 3 * 2^12 - 1 = 12287? check: 3 * 4096 - 1 = 12287 (composto = 7*1755? no, 12287 = 17*?);
        // Primos LLR conhecidos: 3*2^5 - 1 = 95 (composto), 3*2^6 - 1 = 191 (primo), 3*2^30 - 1 (primo)
        let l_prime1 = BigUint::from_u64(3).shl(6).sub_u64(1).unwrap(); // 191
        match prove_special(&l_prime1) {
            SpecialResult::Prime { cert, .. } => {
                verify_special_cert_data(&l_prime1, &cert.form, cert.witness_a, cert.lucas_p)
                    .unwrap();
            }
            other => panic!("LLR 191 falhou: {:?}", other),
        }
        let l_prime2 = BigUint::from_u64(3).shl(34).sub_u64(1).unwrap();
        match prove_special(&l_prime2) {
            SpecialResult::Prime { cert, .. } => {
                verify_special_cert_data(&l_prime2, &cert.form, cert.witness_a, cert.lucas_p)
                    .unwrap();
            }
            other => panic!("LLR 3*2^34-1 falhou: {:?}", other),
        }
        let l_prime3 = BigUint::from_u64(3).shl(55).sub_u64(1).unwrap();
        match prove_special(&l_prime3) {
            SpecialResult::Prime { cert, .. } => {
                verify_special_cert_data(&l_prime3, &cert.form, cert.witness_a, cert.lucas_p)
                    .unwrap();
            }
            other => panic!("LLR 3*2^55-1 falhou: {:?}", other),
        }
        let l_comp = BigUint::from_u64(3).shl(30).sub_u64(1).unwrap(); // composto
        assert!(matches!(prove_special(&l_comp), SpecialResult::Composite { .. }));
    }
}
