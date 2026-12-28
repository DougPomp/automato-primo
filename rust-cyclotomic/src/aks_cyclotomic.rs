//! Pilar A: Certificador deterministico incondicional em aneis polinomiais ciclotomicos
//! (`AKS` classico em `Z_N[X]/(X^r - 1)`, `PhiLenstra` espelhando o motor web `engine.mjs`,
//! e `PhiOpt` com busca irrestrita de `r`, cota assimetrica exata `p < sqrt(N)` e paralelismo).

use crate::bigint::{BigUint, MontCtx, MontU64};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolyMode {
    AksClassic,
    PhiLenstra,
    PhiOpt,
}

impl PolyMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            PolyMode::AksClassic => "aks",
            PolyMode::PhiLenstra => "phi-lenstra",
            PolyMode::PhiOpt => "phi-opt",
        }
    }
}

#[derive(Clone, Debug)]
pub struct BoundCheck {
    pub t1: u64,
    pub a_box: u64,
    pub b_box: u64,
    pub exp_n: u64,
    pub units_c: u64,
    pub satisfied: bool,
}

#[derive(Clone, Debug)]
pub struct PolyCertData {
    pub n: BigUint,
    pub mode: PolyMode,
    pub r: u64,
    pub ring_degree: u64,
    pub order_t: u64,
    pub ell: u64,
    pub bases_checked: Vec<BigUint>,
    pub reciprocal_pairs: bool,
    pub bound_checks: Vec<BoundCheck>,
}

#[derive(Clone, Debug)]
pub enum PolyResult {
    Prime {
        mode: PolyMode,
        details: String,
        cert: Option<PolyCertData>,
    },
    Composite {
        mode: PolyMode,
        reason: &'static str,
        factor: Option<BigUint>,
        details: String,
    },
    Outside {
        details: String,
    },
}

pub fn is_small_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut d = 5u64;
    while d * d <= n {
        if n % d == 0 || n % (d + 2) == 0 {
            return false;
        }
        d += 6;
    }
    true
}

pub fn totient(mut r: u64) -> u64 {
    let mut phi = r;
    let mut p = 2u64;
    while p * p <= r {
        if r % p == 0 {
            phi -= phi / p;
            while r % p == 0 {
                r /= p;
            }
        }
        p = if p == 2 { 3 } else { p + 2 };
    }
    if r > 1 {
        phi -= phi / r;
    }
    phi
}

pub fn order_mod_r(n: &BigUint, r: u64) -> u64 {
    if r <= 1 {
        return 0;
    }
    let g = BigUint::gcd(n, &BigUint::from_u64(r));
    if !g.is_one() {
        return 0;
    }
    let step = n.rem_u64(r);
    if step == 0 {
        return 0;
    }
    let mut cur = 1u64;
    let mut ord = 0u64;
    loop {
        cur = ((cur as u128) * (step as u128) % (r as u128)) as u64;
        ord += 1;
        if cur == 1 {
            return ord;
        }
        if ord > r {
            return 0;
        }
    }
}

fn valid_order(n: &BigUint, r: u64, threshold: u64) -> bool {
    let g = BigUint::gcd(n, &BigUint::from_u64(r));
    if !g.is_one() {
        return false;
    }
    let step = n.rem_u64(r);
    let mut cur = 1u64;
    for _ in 0..threshold {
        cur = ((cur as u128) * (step as u128) % (r as u128)) as u64;
        if cur == 1 {
            return false;
        }
    }
    true
}

fn n_log2_approx(n: &BigUint) -> f64 {
    let bits = n.bit_len();
    if bits == 0 {
        return 0.0;
    }
    if bits <= 53 {
        return (n.limbs[0] as f64).log2();
    }
    let shift = bits - 53;
    let top = n.shr(shift).limbs[0] as f64;
    top.log2() + shift as f64
}

/// Calcula `(a_box, b_box)` minimizando `2*a + b` com `(a+1)*(b+1) > t1`.
pub fn best_asymmetric_box(t1: u64) -> (u64, u64) {
    let mut best_a = 0u64;
    let mut best_b = t1;
    let mut best_score = t1;
    let max_a = (t1 as f64).sqrt().ceil() as u64 + 1;
    for a in 0..=max_a {
        let denom = a + 1;
        // Queremos b + 1 >= floor(t1 / (a+1)) + 1 => b = floor(t1 / (a+1))
        let b = t1 / denom;
        let score = 2 * a + b;
        if score < best_score {
            best_score = score;
            best_a = a;
            best_b = b;
        }
    }
    (best_a, best_b)
}

/// Verifica exatamente em `BigUint` se:
/// - `asymmetric == false`: `binom(t1 + c - 1, t1 - 1) > N^(a + b)` com `a = floor(sqrt(t1)), b = floor(t1 / (a+1))`.
/// - `asymmetric == true`:  `binom(t1 + c - 1, t1 - 1)^2 > N^(2a + b)` usando `p < sqrt(N)`.
pub fn check_lenstra_exact(
    n: &BigUint,
    n_log2: f64,
    t1: u64,
    c: u64,
    asymmetric: bool,
) -> (bool, BoundCheck) {
    let (a_box, b_box, exp_n) = if asymmetric {
        let (a, b) = best_asymmetric_box(t1);
        (a, b, 2 * a + b)
    } else {
        let a = (t1 as f64).sqrt().floor() as u64;
        let b = t1 / (a + 1);
        (a, b, a + b)
    };

    // Pre-filtro logaritmico com folga conservadora de 2 bits.
    let mut approx_log2 = 0.0f64;
    let cf = c as f64;
    for j in 1..t1 {
        let jf = j as f64;
        approx_log2 += ((cf + jf) / jf).log2();
    }
    let lhs_log2 = if asymmetric { 2.0 * approx_log2 } else { approx_log2 };
    let rhs_log2 = (exp_n as f64) * n_log2;
    if lhs_log2 < rhs_log2 - 2.0 {
        return (
            false,
            BoundCheck {
                t1,
                a_box,
                b_box,
                exp_n,
                units_c: c,
                satisfied: false,
            },
        );
    }

    // Verificacao exata em BigUint
    let target = n.pow_u32(exp_n as u32);
    let mut binom = BigUint::one();
    let mut satisfied = false;
    for j in 1..t1 {
        binom = binom.mul_u64(c + j);
        let (q, rem) = binom.div_rem_u64(j);
        debug_assert_eq!(rem, 0);
        binom = q;
        let cmp_val = if asymmetric {
            binom.sqr()
        } else {
            binom.clone()
        };
        if cmp_val > target {
            satisfied = true;
            break;
        }
    }
    (
        satisfied,
        BoundCheck {
            t1,
            a_box,
            b_box,
            exp_n,
            units_c: c,
            satisfied,
        },
    )
}

fn satisfies_all_t1(
    n: &BigUint,
    n_log2: f64,
    t1_list: &[u64],
    c: u64,
    asymmetric: bool,
) -> bool {
    for &t1 in t1_list {
        if !check_lenstra_exact(n, n_log2, t1, c, asymmetric).0 {
            return false;
        }
    }
    true
}

fn t1_divisors(r: u64, order_t: u64) -> Vec<u64> {
    let mut list = Vec::new();
    let phi = r - 1;
    let mut t1 = order_t;
    while t1 <= phi {
        if phi % t1 == 0 {
            list.push(t1);
        }
        t1 += order_t;
    }
    list
}

fn choose_aks_r(n: &BigUint, threshold: u64) -> u64 {
    let mut r = threshold.max(2);
    loop {
        if valid_order(n, r, threshold) {
            return r;
        }
        r += 1;
    }
}

fn choose_ref_prime_r(n: &BigUint, threshold: u64) -> u64 {
    let mut r = threshold.max(3);
    if r % 2 == 0 {
        r += 1;
    }
    loop {
        if is_small_prime(r) && valid_order(n, r, threshold) {
            return r;
        }
        r += 2;
    }
}

struct ChosenPhiParams {
    r: u64,
    order_t: u64,
    ell: u64,
    exhaust: bool,
    factor_candidate: Option<u64>,
    bound_checks: Vec<BoundCheck>,
}

fn choose_phi_params(n: &BigUint, l_bits: u64, asymmetric: bool, max_r_cap: u64) -> ChosenPhiParams {
    let l2 = l_bits * l_bits;
    let r_ref = choose_ref_prime_r(n, l2);
    let n_log2 = n_log2_approx(n);
    let max_check = r_ref.min(max_r_cap);
    let fast_u64 = n.limbs.len() == 1;

    let mut best: Option<(f64, ChosenPhiParams)> = None;
    let max_c = if asymmetric { 25000u64 } else { 40000u64 };

    let mut r = 3u64;
    while r <= max_check {
        if is_small_prime(r) {
            let r_big = BigUint::from_u64(r);
            if r_big >= *n {
                return ChosenPhiParams {
                    r,
                    order_t: 1,
                    ell: 0,
                    exhaust: true,
                    factor_candidate: None,
                    bound_checks: Vec::new(),
                };
            }
            let g = BigUint::gcd(n, &r_big);
            if !g.is_one() {
                return ChosenPhiParams {
                    r,
                    order_t: 1,
                    ell: 0,
                    exhaust: false,
                    factor_candidate: Some(g.to_u64().unwrap_or(r)),
                    bound_checks: Vec::new(),
                };
            }
            let t = order_mod_r(n, r);
            if t >= 2 {
                let t1_list = t1_divisors(r, t);
                if !t1_list.is_empty() {
                    // Verifica teto max_c rapidamente via pre-filtro antes de busca binaria
                    if satisfies_all_t1(n, n_log2, &t1_list, max_c, asymmetric) {
                        let mut lo = 2u64;
                        let mut hi = max_c;
                        while lo < hi {
                            let mid = (lo + hi) >> 1;
                            if satisfies_all_t1(n, n_log2, &t1_list, mid, asymmetric) {
                                hi = mid;
                            } else {
                                lo = mid + 1;
                            }
                        }
                        let ell = lo - 1;
                        let bases_est = ((ell + 1) / 2).max(1) as f64;
                        // Custo real: multiplicacao ciclica O(r^2) * numero de bases
                        let mul_cost = (r as f64) * (r as f64) * if fast_u64 { 1.0 } else { 4.0 };
                        let cost = mul_cost * bases_est;
                        if best.as_ref().is_none_or(|(bc, _)| cost < *bc) {
                            let checks = t1_list
                                .iter()
                                .map(|&t1| check_lenstra_exact(n, n_log2, t1, lo, asymmetric).1)
                                .collect();
                            best = Some((
                                cost,
                                ChosenPhiParams {
                                    r,
                                    order_t: t,
                                    ell,
                                    exhaust: false,
                                    factor_candidate: None,
                                    bound_checks: checks,
                                },
                            ));
                        }
                    }
                }
            }
        }
        r += 2;
    }

    if let Some((_, params)) = best {
        return params;
    }

    let t = order_mod_r(n, r_ref);
    let phi = r_ref - 1;
    let ell = ((phi as f64) * (l2 as f64)).sqrt().floor() as u64;
    let t1_list = t1_divisors(r_ref, t);
    let checks = t1_list
        .iter()
        .map(|&t1| check_lenstra_exact(n, n_log2, t1, ell + 1, asymmetric).1)
        .collect();
    ChosenPhiParams {
        r: r_ref,
        order_t: t,
        ell,
        exhaust: false,
        factor_candidate: None,
        bound_checks: checks,
    }
}

/// Verifica `(X + a)^N ≡ X^(N mod r) + a` em `Z_N[X]/(X^r - 1)` ou `Z_N[X]/(Phi_r(X))`
/// usando caminho rapido `MontU64` quando `N` cabe em 1 limb.
fn witness_poly_u64(
    mont: MontU64,
    n_u64: u64,
    r: usize,
    a_u64: u64,
    cyclotomic: bool,
) -> Option<(usize, BigUint, Option<BigUint>)> {
    let a_m = mont.to_mont(a_u64);
    let mut coef = vec![0u64; r];
    let mut tmp = vec![0u64; r];
    coef[0] = a_m;
    coef[1] = mont.one;

    let bits = 64 - n_u64.leading_zeros() as usize;
    for i in (0..bits - 1).rev() {
        // Quadratura ciclica em Z_N[X]/(X^r - 1)
        tmp.fill(0);
        for p in 0..r {
            let cp = coef[p];
            if cp == 0 {
                continue;
            }
            let p2 = (2 * p) % r;
            let sq = mont.mul(cp, cp);
            tmp[p2] = mont.add(tmp[p2], sq);
            let two_cp = mont.add(cp, cp);
            for q in (p + 1)..r {
                let cq = coef[q];
                if cq == 0 {
                    continue;
                }
                let idx = if p + q >= r { p + q - r } else { p + q };
                let prod = mont.mul(two_cp, cq);
                tmp[idx] = mont.add(tmp[idx], prod);
            }
        }
        std::mem::swap(&mut coef, &mut tmp);

        if ((n_u64 >> i) & 1) == 1 {
            // Multiplica por (X + a)
            let mut prev = coef[r - 1];
            for item in &mut coef {
                let val = *item;
                *item = mont.add(mont.mul(a_m, val), prev);
                prev = val;
            }
        }
    }

    let shift = (n_u64 % (r as u64)) as usize;
    coef[0] = mont.sub(coef[0], a_m);
    coef[shift] = mont.sub(coef[shift], mont.one);

    let n_big = BigUint::from_u64(n_u64);
    if cyclotomic {
        // Modulo Phi_r(X) = 1 + X + ... + X^{r-1}, um polinomio eh 0 sse todos os r coeficientes sao iguais.
        let top = coef[r - 1];
        for (j, &cj) in coef.iter().enumerate().take(r - 1) {
            if cj != top {
                let diff = mont.from_mont(mont.sub(cj, top));
                let g = BigUint::gcd(&BigUint::from_u64(diff), &n_big);
                let factor = if g > BigUint::one() && g < n_big {
                    Some(g)
                } else {
                    None
                };
                return Some((j, BigUint::from_u64(diff), factor));
            }
        }
        None
    } else {
        for (j, &cj) in coef.iter().enumerate() {
            if cj != 0 {
                let val = mont.from_mont(cj);
                let g = BigUint::gcd(&BigUint::from_u64(val), &n_big);
                let factor = if g > BigUint::one() && g < n_big {
                    Some(g)
                } else {
                    None
                };
                return Some((j, BigUint::from_u64(val), factor));
            }
        }
        None
    }
}

fn witness_poly_big(
    ctx: &MontCtx,
    r: usize,
    a: &BigUint,
    cyclotomic: bool,
) -> Option<(usize, BigUint, Option<BigUint>)> {
    let a_m = ctx.to_mont(a);
    let mut coef = vec![ctx.zero(); r];
    let mut tmp = vec![ctx.zero(); r];
    let mut prod_buf = vec![0u64; ctx.k];
    coef[0] = a_m.clone();
    coef[1] = ctx.one.clone();

    let bits = ctx.n.bit_len();
    for i in (0..bits - 1).rev() {
        for slot in &mut tmp {
            slot.fill(0);
        }
        for p in 0..r {
            if MontCtx::is_zero_limbs(&coef[p]) {
                continue;
            }
            let p2 = (2 * p) % r;
            ctx.mul_into(&coef[p], &coef[p], &mut prod_buf);
            ctx.add_in_place(&mut tmp[p2], &prod_buf);
            let two_cp = ctx.add(&coef[p], &coef[p]);
            for q in (p + 1)..r {
                if MontCtx::is_zero_limbs(&coef[q]) {
                    continue;
                }
                let idx = if p + q >= r { p + q - r } else { p + q };
                ctx.mul_into(&two_cp, &coef[q], &mut prod_buf);
                ctx.add_in_place(&mut tmp[idx], &prod_buf);
            }
        }
        std::mem::swap(&mut coef, &mut tmp);

        if ctx.n.get_bit(i) {
            let mut prev = coef[r - 1].clone();
            for item in &mut coef {
                let val = item.clone();
                ctx.mul_into(&a_m, &val, &mut prod_buf);
                ctx.add_in_place(&mut prod_buf, &prev);
                item.copy_from_slice(&prod_buf);
                prev = val;
            }
        }
    }

    let shift = ctx.n.rem_u64(r as u64) as usize;
    ctx.sub_in_place(&mut coef[0], &a_m);
    ctx.sub_in_place(&mut coef[shift], &ctx.one);

    if cyclotomic {
        let top = coef[r - 1].clone();
        for (j, cj) in coef.iter().enumerate().take(r - 1) {
            if cj != &top {
                let diff = ctx.from_mont(&ctx.sub(cj, &top));
                let g = BigUint::gcd(&diff, &ctx.n);
                let factor = if g > BigUint::one() && g < ctx.n {
                    Some(g)
                } else {
                    None
                };
                return Some((j, diff, factor));
            }
        }
        None
    } else {
        for (j, cj) in coef.iter().enumerate() {
            if !MontCtx::is_zero_limbs(cj) {
                let val = ctx.from_mont(cj);
                let g = BigUint::gcd(&val, &ctx.n);
                let factor = if g > BigUint::one() && g < ctx.n {
                    Some(g)
                } else {
                    None
                };
                return Some((j, val, factor));
            }
        }
        None
    }
}

/// Constroi lista de bases com pares reciprocos `(a, a^{-1} mod N)` cobrindo `ell + 1` elementos
/// distintos mod `p` para todo primo `p | N`.
fn build_reciprocal_plan(
    n: &BigUint,
    ell: u64,
    mode: PolyMode,
) -> Result<(Vec<BigUint>, usize), PolyResult> {
    use std::collections::HashSet;
    let mut known: HashSet<BigUint> = HashSet::new();
    known.insert(BigUint::zero());
    // Inclui base 1 explicitamente no PhiOpt para cobertura maxima e clareza do certificado.
    let mut bases = Vec::new();
    if mode == PolyMode::PhiOpt {
        known.insert(BigUint::one());
        bases.push(BigUint::one());
    }
    let n_minus_1 = n.sub_u64(1).unwrap();

    for a in 2..=(ell + 2) {
        let base = BigUint::from_u64(a);
        if known.contains(&base) {
            continue;
        }
        let g = BigUint::gcd(&base, n);
        if g > BigUint::one() && g < *n {
            return Err(PolyResult::Composite {
                mode,
                reason: "divisor_base",
                factor: Some(g.clone()),
                details: format!("MDC(N, {}) = {}", a, g),
            });
        }
        let partner = BigUint::mod_inv(&base, n).ok_or_else(|| PolyResult::Composite {
            mode,
            reason: "sem_inverso",
            factor: None,
            details: format!("Base {} sem inverso modulo N", a),
        })?;
        // Verifica em lote que base * b - 1 eh coprimo com N para todo b ja incluido.
        let mut prod = base.sqr().sub_u64(1).unwrap().rem(n);
        for b in &bases {
            let term = base.mul(b).sub_u64(1).unwrap().rem(n);
            prod = prod.mul(&term).rem(n);
        }
        let gp = BigUint::gcd(&prod, n);
        if !gp.is_one() {
            for b in bases.iter().chain(std::iter::once(&base)) {
                let term = base.mul(b).sub_u64(1).unwrap();
                let d = BigUint::gcd(&term, n);
                if d > BigUint::one() && d < *n {
                    return Err(PolyResult::Composite {
                        mode,
                        reason: "colisao_reciproca",
                        factor: Some(d.clone()),
                        details: format!("MDC({} * {} - 1, N) revelou fator {}", base, b, d),
                    });
                }
            }
        }
        // Exigido pela prova de equivalencia (X + a^{-1})^N ≡ X^N + a^{-1}
        let res = base.mod_pow(&n_minus_1, n);
        if !res.is_one() {
            let d = BigUint::gcd(&res.sub_u64(1).unwrap_or_else(BigUint::zero), n);
            let factor = if d > BigUint::one() && d < *n {
                Some(d)
            } else {
                None
            };
            return Err(PolyResult::Composite {
                mode,
                reason: "fermat_reciproco",
                factor,
                details: format!("Base {} falhou no teste de Fermat: resto {}", a, res),
            });
        }
        bases.push(base.clone());
        known.insert(base);
        known.insert(partner);
        if known.len() as u64 > ell {
            break;
        }
    }
    if (known.len() as u64) <= ell {
        return Err(PolyResult::Outside {
            details: format!(
                "Cobertura reciproca insuficiente: {} <= ell={}.",
                known.len(),
                ell
            ),
        });
    }
    Ok((bases, known.len()))
}

pub fn prove_polynomial(n: &BigUint, mode: PolyMode, threads: usize) -> PolyResult {
    if *n < BigUint::from_u64(2) {
        return PolyResult::Outside {
            details: "Primalidade definida para inteiros >= 2.".to_string(),
        };
    }
    if n.is_even() {
        return if *n == BigUint::from_u64(2) {
            PolyResult::Prime {
                mode,
                details: "2 eh primo.".to_string(),
                cert: None,
            }
        } else {
            PolyResult::Composite {
                mode,
                reason: "par",
                factor: Some(BigUint::from_u64(2)),
                details: "N eh par e maior que 2.".to_string(),
            }
        };
    }

    if let Some((base, exp)) = n.is_perfect_power() {
        return PolyResult::Composite {
            mode,
            reason: "potencia_perfeita",
            factor: Some(base.clone()),
            details: format!("N = {}^{}", base, exp),
        };
    }

    let n_minus_1 = n.sub_u64(1).unwrap();
    let l_bits = n_minus_1.bit_len() as u64;
    let l2 = l_bits * l_bits;

    let (r, order_t, ell, ring_degree, bound_checks, cyclotomic, reciprocal) = match mode {
        PolyMode::AksClassic => {
            let r = choose_aks_r(n, l2);
            let phi = totient(r);
            let ell = ((phi as f64) * (l2 as f64)).sqrt().floor() as u64;
            let ord = order_mod_r(n, r);
            (r, ord, ell, r, Vec::new(), false, false)
        }
        PolyMode::PhiLenstra => {
            let p = choose_phi_params(n, l_bits, false, 257);
            if p.exhaust {
                return PolyResult::Prime {
                    mode,
                    details: format!("N <= {} sem divisores nao triviais.", p.r),
                    cert: None,
                };
            }
            if let Some(f) = p.factor_candidate {
                return PolyResult::Composite {
                    mode,
                    reason: "divisor_r",
                    factor: Some(BigUint::from_u64(f)),
                    details: format!("MDC(N, r={}) = {}", p.r, f),
                };
            }
            (p.r, p.order_t, p.ell, p.r - 1, p.bound_checks, true, true)
        }
        PolyMode::PhiOpt => {
            let p = choose_phi_params(n, l_bits, true, 4099);
            if p.exhaust {
                return PolyResult::Prime {
                    mode,
                    details: format!("N <= {} sem divisores nao triviais.", p.r),
                    cert: None,
                };
            }
            if let Some(f) = p.factor_candidate {
                return PolyResult::Composite {
                    mode,
                    reason: "divisor_r",
                    factor: Some(BigUint::from_u64(f)),
                    details: format!("MDC(N, r={}) = {}", p.r, f),
                };
            }
            (p.r, p.order_t, p.ell, p.r - 1, p.bound_checks, true, true)
        }
    };

    // Divisao por tentativa ate max(r, ell + 1)
    let trial_limit = if cyclotomic { r.max(ell + 1) } else { r };
    let last = if n_minus_1 < BigUint::from_u64(trial_limit) {
        n_minus_1.to_u64().unwrap()
    } else {
        trial_limit
    };
    for a in 2..=last {
        let d = BigUint::gcd(n, &BigUint::from_u64(a));
        if d > BigUint::one() && d < *n {
            return PolyResult::Composite {
                mode,
                reason: "divisor_pequeno",
                factor: Some(d.clone()),
                details: format!("MDC(N, {}) = {}", a, d),
            };
        }
    }
    if *n <= BigUint::from_u64(trial_limit) {
        return PolyResult::Prime {
            mode,
            details: format!("N <= {} sem divisores nao triviais.", trial_limit),
            cert: None,
        };
    }

    let bases: Vec<BigUint> = if reciprocal {
        match build_reciprocal_plan(n, ell, mode) {
            Ok((b, _covered)) => b,
            Err(comp) => return comp,
        }
    } else {
        (1..=ell).map(BigUint::from_u64).collect()
    };

    let n_threads = threads.max(1).min(bases.len().max(1));
    let found_composite = &AtomicBool::new(false);
    let witness_out: &Mutex<Option<PolyResult>> = &Mutex::new(None);
    let use_u64 = n.limbs.len() == 1;
    let mont_u64 = if use_u64 { Some(MontU64::new(n.limbs[0])) } else { None };
    let mont_ctx = if !use_u64 { Some(MontCtx::new(n)) } else { None };
    let mont_ctx_ref = mont_ctx.as_ref();
    let r_usize = r as usize;

    let chunk_size = bases.len().div_ceil(n_threads);
    let bases_ref = &bases;
    let active_chunks = bases_ref.chunks(chunk_size).len();
    crate::platform::run_parallel(active_chunks, |tid| {
        let chunk = bases_ref.chunks(chunk_size).nth(tid).unwrap();
        for a in chunk {
            if found_composite.load(Ordering::Relaxed) {
                return;
            }
            let res = if let Some(m64) = mont_u64 {
                witness_poly_u64(m64, n.limbs[0], r_usize, a.to_u64().unwrap(), cyclotomic)
            } else {
                witness_poly_big(mont_ctx_ref.unwrap(), r_usize, a, cyclotomic)
            };
            if let Some((cell, residue, factor)) = res {
                if !found_composite.swap(true, Ordering::SeqCst) {
                    let details = match &factor {
                        Some(f) => format!(
                            "Base a={} violou congruencia na celula {} (resto {}) e MDC revelou fator {}",
                            a, cell, residue, f
                        ),
                        None => format!(
                            "Base a={} violou congruencia na celula {} (resto {})",
                            a, cell, residue
                        ),
                    };
                    *witness_out.lock().unwrap() = Some(PolyResult::Composite {
                        mode,
                        reason: "congruencia_polinomial",
                        factor,
                        details,
                    });
                }
                return;
            }
        }
    });

    if let Some(comp) = witness_out.lock().unwrap().take() {
        return comp;
    }

    let cert = PolyCertData {
        n: n.clone(),
        mode,
        r,
        ring_degree,
        order_t,
        ell,
        bases_checked: bases.clone(),
        reciprocal_pairs: reciprocal,
        bound_checks,
    };

    PolyResult::Prime {
        mode,
        details: format!(
            "Primo certificado via {} com r={} (grau {}), ord_{}(N)={}, {} bases verificadas.",
            mode.as_str(),
            r,
            ring_degree,
            r,
            order_t,
            bases.len()
        ),
        cert: Some(cert),
    }
}

/// Verifica independentemente um unico par `(r, a)` (usado pelo verificador de certificados).
pub fn verify_single_congruence(n: &BigUint, r: u64, a: &BigUint, cyclotomic: bool) -> bool {
    if n.limbs.len() == 1 {
        let m64 = MontU64::new(n.limbs[0]);
        witness_poly_u64(m64, n.limbs[0], r as usize, a.to_u64().unwrap(), cyclotomic).is_none()
    } else {
        let ctx = MontCtx::new(n);
        witness_poly_big(&ctx, r as usize, a, cyclotomic).is_none()
    }
}
