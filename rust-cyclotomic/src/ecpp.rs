//! Pilar C+: Certificacao deterministica compacta via ECPP (Atkin-Morain / Goldwasser-Kilian).
//!
//! Gera certificados O(log N) verificaveis em milissegundos usando curvas elipticas CM
//! sobre os 1.638 discriminantes verificados:
//!   - 420 Hilbert (`hilbert_table.rs`, h(D) in {1..=8})
//!   - 1.218 Weber (`weber_table.rs`, D == 1 mod 8, F: h <= 72, F3: h <= 36)
//! com base < 2^64 certificada incondicionalmente via APR-CL.

use crate::aprcl::{prove_aprcl, AprclResult};
use crate::bigint::{jacobi_symbol, BigUint, MontCtx};
use crate::hilbert_table::{decode_hilbert_coeffs_mod, HILBERT_TABLE};
use crate::platform::Timer;
use crate::weber_table::{decode_weber_coeffs_mod, WeberKind, WEBER_TABLE};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct EcppStep {
    pub n: BigUint,
    pub d: i64,
    pub m: BigUint,
    pub q: BigUint,
    pub a: BigUint,
    pub b: BigUint,
    pub px: BigUint,
    pub py: BigUint,
}

#[derive(Clone, Debug)]
pub struct EcppCertData {
    pub n: BigUint,
    pub steps: Vec<EcppStep>,
    pub base_prime: BigUint,
    pub prove_ms: f64,
}

#[derive(Clone, Debug)]
pub enum EcppResult {
    Prime {
        details: String,
        cert: EcppCertData,
    },
    Composite {
        details: String,
    },
    Failed {
        details: String,
    },
}

/// Resultado fatiavel de busca ECPP para execucao multi-Worker no browser.
#[derive(Clone, Debug)]
pub struct EcppSearchChunkResult {
    pub hits: Vec<(BigUint /*k*/, BigUint /*m*/, BigUint /*q*/, usize /*disc_idx*/)>,
    pub fallbacks: Vec<(BigUint, BigUint, BigUint, usize)>,
}

// ---------- Indice unificado Hilbert (420) + Weber (1.218) = 1.638 ----------

#[inline]
pub fn total_discriminants() -> usize {
    HILBERT_TABLE.len() + WEBER_TABLE.len()
}

#[inline]
pub fn disc_entry_d(idx: usize) -> i64 {
    if idx < HILBERT_TABLE.len() {
        HILBERT_TABLE[idx].d
    } else {
        WEBER_TABLE[idx - HILBERT_TABLE.len()].d
    }
}

#[inline]
pub fn disc_entry_deg(idx: usize) -> usize {
    if idx < HILBERT_TABLE.len() {
        HILBERT_TABLE[idx].deg
    } else {
        WEBER_TABLE[idx - HILBERT_TABLE.len()].deg
    }
}

/// Primos pequenos ate 250.000 empacotados em produtos `u64` para triagem em lote ultrarrapida (cacheado).
fn small_prime_batches_250k() -> &'static [(u64, Vec<u64>)] {
    static BATCHES: OnceLock<Vec<(u64, Vec<u64>)>> = OnceLock::new();
    BATCHES.get_or_init(|| {
        let limit = 250_000usize;
        let mut is_p = vec![true; limit + 1];
        is_p[0] = false;
        is_p[1] = false;
        let mut i = 2usize;
        while i * i <= limit {
            if is_p[i] {
                let mut j = i * i;
                while j <= limit {
                    is_p[j] = false;
                    j += i;
                }
            }
            i += 1;
        }
        let mut batches: Vec<(u64, Vec<u64>)> = Vec::new();
        let mut prod: u64 = 1;
        let mut primes_in = Vec::new();
        for (v, &ok) in is_p.iter().enumerate() {
            if !ok {
                continue;
            }
            let p = v as u64;
            if prod.checked_mul(p).is_none() {
                batches.push((prod, primes_in));
                prod = p;
                primes_in = vec![p];
            } else {
                prod *= p;
                primes_in.push(p);
            }
        }
        if !primes_in.is_empty() {
            batches.push((prod, primes_in));
        }
        batches
    })
}

/// Primos ate 6.000 em cache para ECM Stage 1 e Pollard p-1.
fn small_primes_6k() -> &'static [u64] {
    static PRIMES: OnceLock<Vec<u64>> = OnceLock::new();
    PRIMES.get_or_init(|| {
        let limit = 6_000usize;
        let mut is_p = vec![true; limit + 1];
        is_p[0] = false;
        is_p[1] = false;
        let mut i = 2usize;
        while i * i <= limit {
            if is_p[i] {
                let mut j = i * i;
                while j <= limit {
                    is_p[j] = false;
                    j += i;
                }
            }
            i += 1;
        }
        let mut out = Vec::with_capacity(800);
        for (v, &ok) in is_p.iter().enumerate() {
            if ok {
                out.push(v as u64);
            }
        }
        out
    })
}

/// Miller-Rabin rapido (12 bases) apenas para filtrar candidatos no downrun ECPP.
/// A prova final NAO depende de Miller-Rabin (eh 100% deterministica Goldwasser-Kilian + APR-CL).
pub fn is_probable_prime_mr(n: &BigUint) -> bool {
    if *n < BigUint::from_u64(2) {
        return false;
    }
    const SMALL: &[u64] = &[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
    for &p in SMALL {
        let pb = BigUint::from_u64(p);
        if *n == pb {
            return true;
        }
        if n.rem_u64(p) == 0 {
            return false;
        }
    }
    let nm1 = n.sub_u64(1).unwrap();
    let mut s = 0usize;
    for &limb in &nm1.limbs {
        if limb == 0 {
            s += 64;
        } else {
            s += limb.trailing_zeros() as usize;
            break;
        }
    }
    let d = nm1.shr(s);
    let ctx = MontCtx::new(n);
    let nm1_m = ctx.neg(&ctx.one);
    for &a in SMALL {
        let a_m = ctx.to_mont_u64(a);
        let mut x = ctx.pow_big(&a_m, &d);
        if x == ctx.one || x == nm1_m {
            continue;
        }
        let mut witness = true;
        for _ in 1..s {
            x = ctx.sqr(&x);
            if x == nm1_m {
                witness = false;
                break;
            }
        }
        if witness {
            return false;
        }
    }
    true
}

/// Raiz quadrada modular `x^2 ≡ a (mod p)` via Tonelli-Shanks (`p` primo impar).
pub fn tonelli_shanks(a: &BigUint, p: &BigUint) -> Option<BigUint> {
    let am = a.rem(p);
    if am.is_zero() {
        return Some(BigUint::zero());
    }
    if p.limbs[0] & 3 == 3 {
        let exp = p.add_u64(1).shr(2);
        let r = am.mod_pow(&exp, p);
        return if r.sqr().rem(p) == am { Some(r) } else { None };
    }
    let ctx = MontCtx::new(p);
    let a_m = ctx.to_mont(&am);
    let pm1 = p.sub_u64(1).unwrap();
    let mut s = 0usize;
    for &limb in &pm1.limbs {
        if limb == 0 {
            s += 64;
        } else {
            s += limb.trailing_zeros() as usize;
            break;
        }
    }
    let q = pm1.shr(s);
    // Verifica residuo quadratico
    if ctx.pow_big(&a_m, &pm1.shr(1)) != ctx.one {
        return None;
    }
    // Encontra nao-residuo quadratico z
    let mut z = 2u64;
    while jacobi_symbol(z as i64, p) != -1 {
        z += 1;
    }
    let z_m = ctx.to_mont_u64(z);
    let mut c = ctx.pow_big(&z_m, &q);
    let mut t = ctx.pow_big(&a_m, &q);
    let mut r = ctx.pow_big(&a_m, &q.add_u64(1).shr(1));
    let mut m = s;

    while t != ctx.one {
        let mut i = 1usize;
        let mut tt = ctx.sqr(&t);
        while tt != ctx.one {
            tt = ctx.sqr(&tt);
            i += 1;
            if i >= m {
                return None;
            }
        }
        let mut b = c.clone();
        for _ in 0..(m - i - 1) {
            b = ctx.sqr(&b);
        }
        r = ctx.mul(&r, &b);
        c = ctx.sqr(&b);
        t = ctx.mul(&t, &c);
        m = i;
    }
    let res = ctx.from_mont(&r);
    if res.sqr().rem(p) == am {
        Some(res)
    } else {
        None
    }
}

/// Resolve `4 * n = u^2 + |d| * v^2` (com `d < 0`, `d ≡ 0,1 mod 4`) via Cornacchia modificado.
pub fn cornacchia(d_neg: i64, n: &BigUint) -> Option<(BigUint, BigUint)> {
    debug_assert!(d_neg < 0);
    let abs_d = d_neg.unsigned_abs();
    let d_mod_n = BigUint::from_u64(abs_d).rem(n);
    if d_mod_n.is_zero() {
        return None;
    }
    let neg_d = n.sub_checked(&d_mod_n)?;
    if jacobi_symbol(d_neg, n) != 1 {
        return None;
    }
    let mut x0 = tonelli_shanks(&neg_d, n)?;
    // Ajusta paridade de x0 para casar com d mod 2
    let want_odd = (abs_d & 1) == 1;
    if x0.is_even() == want_odd {
        x0 = n.sub_checked(&x0)?;
    }
    let two_n = n.shl(1);
    let four_n = n.shl(2);
    let limit4 = four_n.isqrt();

    let mut a = two_n;
    let mut b = x0;
    while b > limit4 {
        let rem = a.rem(&b);
        a = b;
        b = rem;
    }
    let b2 = b.sqr();
    let diff = four_n.sub_checked(&b2)?;
    let (q, r) = diff.div_rem_u64(abs_d);
    if r != 0 {
        return None;
    }
    let v = q.isqrt();
    if v.sqr() == q {
        Some((b, v))
    } else {
        None
    }
}

#[inline]
fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

#[inline]
fn satisfies_ecpp_bound(cand: &BigUint, n: &BigUint) -> bool {
    let s = cand.isqrt();
    s >= BigUint::from_u64(2) && s.sub_u64(1).unwrap().pow_u32(4) > *n
}

/// Remove todos os fatores primos <= 250.000 usando produtos em lote `u64`.
/// Retorna `(k_stripped, q_remaining)`.
fn strip_small_batched(m: &BigUint, batches: &[(u64, Vec<u64>)]) -> (BigUint, BigUint) {
    let mut q = m.clone();
    let mut k = BigUint::one();
    for (prod, primes) in batches {
        let rem = q.rem_u64(*prod);
        if rem == 0 || gcd_u64(rem, *prod) > 1 {
            for &p in primes {
                loop {
                    let (q2, r2) = q.div_rem_u64(p);
                    if r2 == 0 {
                        q = q2;
                        k = k.mul_u64(p);
                    } else {
                        break;
                    }
                }
            }
        }
    }
    (k, q)
}

fn mont_pow_u64_into(ctx: &MontCtx, base: &[u64], mut exp: u64, out: &mut [u64], tmp: &mut [u64], b: &mut [u64]) {
    out.copy_from_slice(&ctx.one);
    b.copy_from_slice(base);
    while exp > 0 {
        if (exp & 1) == 1 {
            ctx.mul_into(out, b, tmp);
            out.copy_from_slice(tmp);
        }
        exp >>= 1;
        if exp > 0 {
            ctx.sqr_into(b, tmp);
            b.copy_from_slice(tmp);
        }
    }
}

/// Pre-filtro rapido Pollard p-1 (estagio 1, limite B1) antes do Pollard rho.
fn pollard_pm1_quick(n: &BigUint, b1: u64) -> Option<BigUint> {
    if n.is_even() {
        return Some(BigUint::from_u64(2));
    }
    let ctx = MontCtx::new(n);
    let k = ctx.k;
    let mut a = ctx.to_mont_u64(2);
    let mut next_a = vec![0u64; k];
    let mut tmp = vec![0u64; k];
    let mut b_buf = vec![0u64; k];
    let mut count = 0usize;
    for &p in small_primes_6k() {
        if p > b1 {
            break;
        }
        let mut pe = p;
        while let Some(next) = pe.checked_mul(p) {
            if next > b1 {
                break;
            }
            pe = next;
        }
        mont_pow_u64_into(&ctx, &a, pe, &mut next_a, &mut tmp, &mut b_buf);
        std::mem::swap(&mut a, &mut next_a);
        count += 1;
        if (count & 63) == 0 {
            let a_val = ctx.from_mont(&a);
            if let Some(diff) = a_val.sub_u64(1) {
                let g = BigUint::gcd(&diff, n);
                if g > BigUint::one() && g < *n {
                    return Some(g);
                }
                if g == *n {
                    return None;
                }
            }
        }
    }
    let a_val = ctx.from_mont(&a);
    let diff = a_val.sub_u64(1)?;
    let g = BigUint::gcd(&diff, n);
    if g > BigUint::one() && g < *n {
        Some(g)
    } else {
        None
    }
}

fn pollard_rho_quick(n: &BigUint, max_iters: usize) -> Option<BigUint> {
    if n.is_even() {
        return Some(BigUint::from_u64(2));
    }
    let ctx = MontCtx::new(n);
    let k = ctx.k;
    let mut x = vec![0u64; k];
    let mut y = vec![0u64; k];
    let mut tmp = vec![0u64; k];
    let mut diff = vec![0u64; k];
    let mut prod = vec![0u64; k];
    for c_val in [1u64, 3u64, 5u64] {
        let c_m = ctx.to_mont_u64(c_val);
        let start = ctx.to_mont_u64(2);
        x.copy_from_slice(&start);
        y.copy_from_slice(&start);
        prod.copy_from_slice(&ctx.one);
        let mut steps = 0usize;
        while steps < max_iters {
            // x = x^2 + c
            ctx.sqr_into(&x, &mut tmp);
            x.copy_from_slice(&tmp);
            ctx.add_in_place(&mut x, &c_m);
            // y = (y^2 + c)^2 + c
            ctx.sqr_into(&y, &mut tmp);
            y.copy_from_slice(&tmp);
            ctx.add_in_place(&mut y, &c_m);
            ctx.sqr_into(&y, &mut tmp);
            y.copy_from_slice(&tmp);
            ctx.add_in_place(&mut y, &c_m);

            ctx.sub_into(&x, &y, &mut diff);
            if !MontCtx::is_zero_limbs(&diff) {
                ctx.mul_into(&prod, &diff, &mut tmp);
                prod.copy_from_slice(&tmp);
            }
            steps += 1;
            if (steps & 63) == 0 {
                let g = BigUint::gcd(&ctx.from_mont(&prod), n);
                if g > BigUint::one() && g < *n {
                    return Some(g);
                }
                if g == *n {
                    break;
                }
            }
        }
        let g = BigUint::gcd(&ctx.from_mont(&prod), n);
        if g > BigUint::one() && g < *n {
            return Some(g);
        }
    }
    None
}

// ---------- ECM Estagio 1 Leve (Curvas de Montgomery XZ-only, Suyama) ----------

struct EcmScratch {
    t0: Vec<u64>,
    t1: Vec<u64>,
    t2: Vec<u64>,
    t3: Vec<u64>,
    t4: Vec<u64>,
    r0x: Vec<u64>,
    r0z: Vec<u64>,
    r1x: Vec<u64>,
    r1z: Vec<u64>,
    nx: Vec<u64>,
    nz: Vec<u64>,
    mx: Vec<u64>,
    mz: Vec<u64>,
}

impl EcmScratch {
    fn new(k: usize) -> Self {
        Self {
            t0: vec![0u64; k],
            t1: vec![0u64; k],
            t2: vec![0u64; k],
            t3: vec![0u64; k],
            t4: vec![0u64; k],
            r0x: vec![0u64; k],
            r0z: vec![0u64; k],
            r1x: vec![0u64; k],
            r1z: vec![0u64; k],
            nx: vec![0u64; k],
            nz: vec![0u64; k],
            mx: vec![0u64; k],
            mz: vec![0u64; k],
        }
    }
}

/// Montgomery XZ-only point doubling: `(X3:Z3) = 2*(X1:Z1)` with `a24 = (A+2)/4`.
#[inline]
fn mont_xdbl_into(
    x1: &[u64],
    z1: &[u64],
    a24: &[u64],
    x3: &mut [u64],
    z3: &mut [u64],
    ctx: &MontCtx,
    t0: &mut [u64],
    t1: &mut [u64],
    t2: &mut [u64],
    t3: &mut [u64],
) {
    ctx.add_into(x1, z1, t0); // u = X1 + Z1
    ctx.sqr_into(t0, t1); // uu = u^2
    ctx.sub_into(x1, z1, t0); // v = X1 - Z1
    ctx.sqr_into(t0, t2); // vv = v^2
    ctx.sub_into(t1, t2, t0); // d = uu - vv
    ctx.mul_into(t1, t2, x3); // X3 = uu * vv
    ctx.mul_into(a24, t0, t3); // a24 * d
    ctx.add_in_place(t3, t2); // vv + a24 * d
    ctx.mul_into(t0, t3, z3); // Z3 = d * (vv + a24 * d)
}

/// Montgomery XZ-only differential addition: `(X3:Z3) = (X1:Z1) + (X2:Z2)` given diff `(Xd:Zd)`.
#[inline]
fn mont_xadd_into(
    x1: &[u64],
    z1: &[u64],
    x2: &[u64],
    z2: &[u64],
    xd: &[u64],
    zd: &[u64],
    x3: &mut [u64],
    z3: &mut [u64],
    ctx: &MontCtx,
    t0: &mut [u64],
    t1: &mut [u64],
    t2: &mut [u64],
    t3: &mut [u64],
    t4: &mut [u64],
) {
    ctx.sub_into(x1, z1, t0); // X1 - Z1
    ctx.add_into(x2, z2, t1); // X2 + Z2
    ctx.mul_into(t0, t1, t2); // u = (X1 - Z1)*(X2 + Z2)
    ctx.add_into(x1, z1, t0); // X1 + Z1
    ctx.sub_into(x2, z2, t1); // X2 - Z2
    ctx.mul_into(t0, t1, t3); // v = (X1 + Z1)*(X2 - Z2)
    ctx.add_into(t2, t3, t0); // u + v
    ctx.sqr_into(t0, t4); // (u + v)^2
    ctx.mul_into(zd, t4, x3); // X3 = Zd * (u + v)^2
    ctx.sub_into(t2, t3, t0); // u - v
    ctx.sqr_into(t0, t4); // (u - v)^2
    ctx.mul_into(xd, t4, z3); // Z3 = Xd * (u - v)^2
}

/// Montgomery ladder `k * (px:pz)` in-place using `EcmScratch` (zero heap allocations).
fn mont_xmul_u64(
    px: &mut [u64],
    pz: &mut [u64],
    exp: u64,
    a24: &[u64],
    ctx: &MontCtx,
    sc: &mut EcmScratch,
) {
    if exp <= 1 {
        return;
    }
    sc.r0x.copy_from_slice(px);
    sc.r0z.copy_from_slice(pz);
    mont_xdbl_into(
        px,
        pz,
        a24,
        &mut sc.r1x,
        &mut sc.r1z,
        ctx,
        &mut sc.t0,
        &mut sc.t1,
        &mut sc.t2,
        &mut sc.t3,
    );
    let bits = 64 - exp.leading_zeros();
    for i in (0..bits - 1).rev() {
        if ((exp >> i) & 1) == 0 {
            mont_xadd_into(
                &sc.r0x, &sc.r0z, &sc.r1x, &sc.r1z, px, pz, &mut sc.nx, &mut sc.nz, ctx,
                &mut sc.t0, &mut sc.t1, &mut sc.t2, &mut sc.t3, &mut sc.t4,
            );
            mont_xdbl_into(
                &sc.r0x, &sc.r0z, a24, &mut sc.mx, &mut sc.mz, ctx,
                &mut sc.t0, &mut sc.t1, &mut sc.t2, &mut sc.t3,
            );
            std::mem::swap(&mut sc.r0x, &mut sc.mx);
            std::mem::swap(&mut sc.r0z, &mut sc.mz);
            std::mem::swap(&mut sc.r1x, &mut sc.nx);
            std::mem::swap(&mut sc.r1z, &mut sc.nz);
        } else {
            mont_xadd_into(
                &sc.r0x, &sc.r0z, &sc.r1x, &sc.r1z, px, pz, &mut sc.nx, &mut sc.nz, ctx,
                &mut sc.t0, &mut sc.t1, &mut sc.t2, &mut sc.t3, &mut sc.t4,
            );
            mont_xdbl_into(
                &sc.r1x, &sc.r1z, a24, &mut sc.mx, &mut sc.mz, ctx,
                &mut sc.t0, &mut sc.t1, &mut sc.t2, &mut sc.t3,
            );
            std::mem::swap(&mut sc.r0x, &mut sc.nx);
            std::mem::swap(&mut sc.r0z, &mut sc.nz);
            std::mem::swap(&mut sc.r1x, &mut sc.mx);
            std::mem::swap(&mut sc.r1z, &mut sc.mz);
        }
    }
    px.copy_from_slice(&sc.r0x);
    pz.copy_from_slice(&sc.r0z);
}

/// ECM estagio 1 leve (curvas de Montgomery XZ-only com parametrizacao de Suyama).
pub(crate) fn ecm_stage1_quick(n: &BigUint, b1: u64, num_curves: usize) -> Option<BigUint> {
    if n.is_even() {
        return Some(BigUint::from_u64(2));
    }
    let ctx = MontCtx::new(n);
    let k = ctx.k;
    let primes = small_primes_6k();
    let mut sc = EcmScratch::new(k);
    let mut px = vec![0u64; k];
    let mut pz = vec![0u64; k];
    let mut a24 = vec![0u64; k];
    let mut prod_z = vec![0u64; k];
    let mut tmp = vec![0u64; k];

    for curve in 0..num_curves {
        let sigma = 6u64 + curve as u64;
        let s_m = ctx.to_mont_u64(sigma);
        let five_m = ctx.to_mont_u64(5);
        // u = sigma^2 - 5, v = 4 * sigma
        let u = ctx.sub(&ctx.sqr(&s_m), &five_m);
        let two_s = ctx.add(&s_m, &s_m);
        let v = ctx.add(&two_s, &two_s);
        // x0 = u^3, z0 = v^3
        let u2 = ctx.sqr(&u);
        let u3 = ctx.mul(&u2, &u);
        let v2 = ctx.sqr(&v);
        let v3 = ctx.mul(&v2, &v);
        // diff = v - u, sum = 3u + v
        let diff = ctx.sub(&v, &u);
        let diff2 = ctx.sqr(&diff);
        let diff3 = ctx.mul(&diff2, &diff);
        let mut sum = ctx.add(&u, &u);
        ctx.add_in_place(&mut sum, &u);
        ctx.add_in_place(&mut sum, &v);
        // a24 = diff^3 * (3u + v) / (16 * u^3 * v)
        let a24_num = ctx.mul(&diff3, &sum);
        let u3v = ctx.mul(&u3, &v);
        let d2 = ctx.add(&u3v, &u3v);
        let d4 = ctx.add(&d2, &d2);
        let d8 = ctx.add(&d4, &d4);
        let a24_den = ctx.add(&d8, &d8);
        let a24_den_norm = ctx.from_mont(&a24_den);
        let g = BigUint::gcd(&a24_den_norm, n);
        if g > BigUint::one() && g < *n {
            return Some(g);
        }
        if g == *n {
            continue;
        }
        let Some(den_inv) = BigUint::mod_inv(&a24_den_norm, n) else {
            continue;
        };
        let den_inv_m = ctx.to_mont(&den_inv);
        ctx.mul_into(&a24_num, &den_inv_m, &mut a24);
        px.copy_from_slice(&u3);
        pz.copy_from_slice(&v3);
        prod_z.copy_from_slice(&ctx.one);

        let mut count = 0usize;
        for &p in primes {
            if p > b1 {
                break;
            }
            let mut pe = p;
            while let Some(next) = pe.checked_mul(p) {
                if next > b1 {
                    break;
                }
                pe = next;
            }
            mont_xmul_u64(&mut px, &mut pz, pe, &a24, &ctx, &mut sc);
            if !MontCtx::is_zero_limbs(&pz) {
                ctx.mul_into(&prod_z, &pz, &mut tmp);
                prod_z.copy_from_slice(&tmp);
            }
            count += 1;
            if (count & 15) == 0 {
                let gz = BigUint::gcd(&ctx.from_mont(&prod_z), n);
                if gz > BigUint::one() && gz < *n {
                    return Some(gz);
                }
                if gz == *n {
                    break;
                }
            }
        }
        let gz = BigUint::gcd(&ctx.from_mont(&prod_z), n);
        if gz > BigUint::one() && gz < *n {
            return Some(gz);
        }
    }
    None
}

// ---------- Aritmetica polinomial sobre F_p em Montgomery (zero divisao por termo) ----------

type MPoly = Vec<Vec<u64>>;

#[inline]
fn mpoly_trim(f: &mut MPoly) {
    while let Some(last) = f.last() {
        if MontCtx::is_zero_limbs(last) {
            f.pop();
        } else {
            break;
        }
    }
}

fn mpoly_rem_monic_wide(
    wide: &mut [Vec<u64>],
    modulus: &[Vec<u64>],
    ctx: &MontCtx,
    factor: &mut [u64],
    prod: &mut [u64],
) -> MPoly {
    let k = ctx.k;
    let dm = modulus.len() - 1;
    let mut top = wide.len();
    while top > dm {
        let dr = top - 1;
        if !wide[dr].iter().all(|&x| x == 0) {
            ctx.redc_wide(&wide[dr], factor);
            if !MontCtx::is_zero_limbs(factor) {
                for i in 0..dm {
                    if !MontCtx::is_zero_limbs(&modulus[i]) {
                        crate::bigint::mul_raw_limbs(factor, &modulus[i], prod);
                        ctx.sub_wide_in_place(&mut wide[dr - dm + i], prod);
                    }
                }
            }
        }
        top -= 1;
    }
    let out_len = top.min(dm);
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let mut c = vec![0u64; k];
        if !wide[i].iter().all(|&x| x == 0) {
            ctx.redc_wide(&wide[i], &mut c);
        }
        out.push(c);
    }
    mpoly_trim(&mut out);
    out
}

fn mpoly_sqr_mod(
    a: &[Vec<u64>],
    modulus: &[Vec<u64>],
    ctx: &MontCtx,
    wide_buf: &mut [Vec<u64>],
    factor: &mut [u64],
    prod: &mut [u64],
) -> MPoly {
    if a.is_empty() {
        return Vec::new();
    }
    let wlen = 2 * a.len() - 1;
    for w in &mut wide_buf[..wlen] {
        w.fill(0);
    }
    for i in 0..a.len() {
        if MontCtx::is_zero_limbs(&a[i]) {
            continue;
        }
        crate::bigint::sqr_raw_limbs(&a[i], prod);
        ctx.add_wide_in_place(&mut wide_buf[2 * i], prod);
        for j in (i + 1)..a.len() {
            if MontCtx::is_zero_limbs(&a[j]) {
                continue;
            }
            crate::bigint::mul_raw_limbs(&a[i], &a[j], prod);
            ctx.add_wide_in_place(&mut wide_buf[i + j], prod);
            ctx.add_wide_in_place(&mut wide_buf[i + j], prod);
        }
    }
    mpoly_rem_monic_wide(&mut wide_buf[..wlen], modulus, ctx, factor, prod)
}

/// Multiplica `a(X) * (X + c_m) mod modulus(X)` em O(d) (em vez de O(d^2)).
fn mpoly_mul_linear_mod(
    a: &[Vec<u64>],
    c_m: &[u64],
    modulus: &[Vec<u64>],
    ctx: &MontCtx,
    tmp: &mut [u64],
) -> MPoly {
    if a.is_empty() {
        return Vec::new();
    }
    let k = ctx.k;
    let dm = modulus.len() - 1;
    let mut out = vec![vec![0u64; k]; a.len() + 1];
    for (i, ai) in a.iter().enumerate() {
        if !MontCtx::is_zero_limbs(ai) {
            ctx.mul_into(ai, c_m, tmp);
            ctx.add_in_place(&mut out[i], tmp);
            ctx.add_in_place(&mut out[i + 1], ai);
        }
    }
    mpoly_trim(&mut out);
    while out.len() > dm {
        let dr = out.len() - 1;
        let factor = std::mem::take(&mut out[dr]);
        if !MontCtx::is_zero_limbs(&factor) {
            for i in 0..dm {
                if !MontCtx::is_zero_limbs(&modulus[i]) {
                    ctx.mul_into(&factor, &modulus[i], tmp);
                    ctx.sub_in_place(&mut out[dr - dm + i], tmp);
                }
            }
        }
        out.pop();
        mpoly_trim(&mut out);
    }
    out
}

fn mpoly_pow_linear_mod(c_m: &[u64], exp: &BigUint, modulus: &[Vec<u64>], ctx: &MontCtx) -> MPoly {
    let k = ctx.k;
    let dm = modulus.len() - 1;
    let mut res: MPoly = vec![ctx.one.clone()];
    let mut wide_buf: Vec<Vec<u64>> = vec![vec![0u64; 2 * k]; 2 * dm];
    let mut factor = vec![0u64; k];
    let mut prod = vec![0u64; 2 * k];
    let bits = exp.bit_len();
    for i in (0..bits).rev() {
        res = mpoly_sqr_mod(&res, modulus, ctx, &mut wide_buf, &mut factor, &mut prod);
        if exp.get_bit(i) {
            res = mpoly_mul_linear_mod(&res, c_m, modulus, ctx, &mut factor);
        }
    }
    res
}

fn mpoly_rem(mut r: MPoly, b: &[Vec<u64>], ctx: &MontCtx) -> Option<MPoly> {
    mpoly_trim(&mut r);
    let mut bv_end = b.len();
    while bv_end > 0 && MontCtx::is_zero_limbs(&b[bv_end - 1]) {
        bv_end -= 1;
    }
    if bv_end == 0 || r.len() < bv_end {
        return Some(r);
    }
    let bv = &b[..bv_end];
    let db = bv_end - 1;
    let lead_norm = ctx.from_mont(&bv[db]);
    let lead_inv_m = if bv[db] == ctx.one {
        ctx.one.clone()
    } else {
        ctx.to_mont(&BigUint::mod_inv(&lead_norm, &ctx.n)?)
    };
    let mut factor = vec![0u64; ctx.k];
    let mut tmp = vec![0u64; ctx.k];
    while r.len() > db {
        let dr = r.len() - 1;
        if !MontCtx::is_zero_limbs(&r[dr]) {
            ctx.mul_into(&r[dr], &lead_inv_m, &mut factor);
            for i in 0..db {
                if !MontCtx::is_zero_limbs(&bv[i]) {
                    ctx.mul_into(&factor, &bv[i], &mut tmp);
                    ctx.sub_in_place(&mut r[dr - db + i], &tmp);
                }
            }
        }
        r.pop();
        mpoly_trim(&mut r);
    }
    Some(r)
}

fn mpoly_make_monic(mut f: MPoly, ctx: &MontCtx) -> Option<MPoly> {
    mpoly_trim(&mut f);
    if f.is_empty() {
        return Some(f);
    }
    let last = f.last().unwrap();
    if *last == ctx.one {
        return Some(f);
    }
    let lead_inv = BigUint::mod_inv(&ctx.from_mont(last), &ctx.n)?;
    let inv_m = ctx.to_mont(&lead_inv);
    let mut tmp = vec![0u64; ctx.k];
    for c in &mut f {
        if !MontCtx::is_zero_limbs(c) {
            ctx.mul_into(c, &inv_m, &mut tmp);
            c.copy_from_slice(&tmp);
        }
    }
    Some(f)
}

fn mpoly_gcd(mut x: MPoly, mut y: MPoly, ctx: &MontCtx) -> Option<MPoly> {
    mpoly_trim(&mut x);
    mpoly_trim(&mut y);
    while !y.is_empty() {
        let r = mpoly_rem(x, &y, ctx)?;
        x = y;
        y = r;
    }
    mpoly_make_monic(x, ctx)
}

fn mpoly_div_exact(mut r: MPoly, b: &[Vec<u64>], ctx: &MontCtx) -> Option<MPoly> {
    mpoly_trim(&mut r);
    let db = b.len() - 1;
    if r.len() < b.len() {
        return Some(Vec::new());
    }
    let lead_inv_m = if b[db] == ctx.one {
        ctx.one.clone()
    } else {
        ctx.to_mont(&BigUint::mod_inv(&ctx.from_mont(&b[db]), &ctx.n)?)
    };
    let mut q = vec![vec![0u64; ctx.k]; r.len() - db];
    let mut factor = vec![0u64; ctx.k];
    let mut tmp = vec![0u64; ctx.k];
    while r.len() > db {
        let dr = r.len() - 1;
        if !MontCtx::is_zero_limbs(&r[dr]) {
            ctx.mul_into(&r[dr], &lead_inv_m, &mut factor);
            q[dr - db].copy_from_slice(&factor);
            for i in 0..db {
                if !MontCtx::is_zero_limbs(&b[i]) {
                    ctx.mul_into(&factor, &b[i], &mut tmp);
                    ctx.sub_in_place(&mut r[dr - db + i], &tmp);
                }
            }
        }
        r.pop();
        mpoly_trim(&mut r);
    }
    mpoly_trim(&mut q);
    Some(q)
}

fn find_root_mont(f: &[Vec<u64>], ctx: &MontCtx, exp: &BigUint, neg_one_m: &[u64]) -> Option<Vec<u64>> {
    let mut deg = f.len();
    while deg > 0 && MontCtx::is_zero_limbs(&f[deg - 1]) {
        deg -= 1;
    }
    if deg <= 1 {
        return None;
    }
    let f = &f[..deg];
    let d = deg - 1;
    if d == 1 {
        return Some(ctx.neg(&f[0]));
    }
    if d == 2 {
        let b = ctx.from_mont(&f[1]);
        let c = ctx.from_mont(&f[0]);
        let p = &ctx.n;
        let b2 = b.sqr().rem(p);
        let four_c = c.shl(2).rem(p);
        let disc = if b2 >= four_c {
            b2.sub_checked(&four_c).unwrap()
        } else {
            b2.add(p).sub_checked(&four_c).unwrap()
        };
        let sq = tonelli_shanks(&disc, p)?;
        let num = if sq >= b {
            sq.sub_checked(&b).unwrap()
        } else {
            sq.add(p).sub_checked(&b).unwrap()
        };
        let two_inv = BigUint::mod_inv(&BigUint::from_u64(2), p)?;
        return Some(ctx.to_mont(&num.mul(&two_inv).rem(p)));
    }

    // Cantor-Zassenhaus em Montgomery com lazy wide REDC + passo linear (X + a):
    // g = gcd(f, (X + a)^{(p-1)/2} - 1)
    let mut seed: u64 = 1;
    for _ in 0..192 {
        let a_val = seed;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let c_m = ctx.to_mont_u64(a_val % u64::MAX);
        let mut h = mpoly_pow_linear_mod(&c_m, exp, f, ctx);
        if h.is_empty() {
            h.push(neg_one_m.to_vec());
        } else {
            ctx.sub_in_place(&mut h[0], &ctx.one);
        }
        mpoly_trim(&mut h);
        let g = mpoly_gcd(f.to_vec(), h, ctx)?;
        if g.len() > 1 && g.len() < f.len() {
            let q = mpoly_div_exact(f.to_vec(), &g, ctx)?;
            let (first, second) = if g.len() <= q.len() { (g, q) } else { (q, g) };
            if let Some(root) = find_root_mont(&first, ctx, exp, neg_one_m) {
                return Some(root);
            }
            if let Some(root) = find_root_mont(&second, ctx, exp, neg_one_m) {
                return Some(root);
            }
        }
    }
    None
}

/// Encontra uma raiz de `f(X)` monico de grau arbitrario em `F_p` usando `MontCtx`.
pub fn find_root_mod_p(coeffs: &[BigUint], p: &BigUint) -> Option<BigUint> {
    let mut f = coeffs.to_vec();
    while f.last().map_or(false, |x| x.is_zero()) {
        f.pop();
    }
    if f.len() <= 1 {
        return None;
    }
    if f.len() == 2 {
        return Some(if f[0].is_zero() {
            BigUint::zero()
        } else {
            p.sub_checked(&f[0]).unwrap()
        });
    }
    if p.is_even() {
        return None;
    }
    let ctx = MontCtx::new(p);
    let mf: MPoly = f.iter().map(|c| ctx.to_mont(c)).collect();
    let mf = mpoly_make_monic(mf, &ctx)?;
    let exp = p.sub_u64(1).unwrap().shr(1);
    let neg_one_m = ctx.neg(&ctx.one);
    let root_m = find_root_mont(&mf, &ctx, &exp, &neg_one_m)?;
    Some(ctx.from_mont(&root_m))
}

/// Encontra o j-invariante modulo `n` para um discriminante unificado (Hilbert ou Weber).
pub fn find_j_invariant_mod_p(disc_idx: usize, n: &BigUint) -> Option<BigUint> {
    if disc_idx < HILBERT_TABLE.len() {
        let entry = &HILBERT_TABLE[disc_idx];
        let coeffs = decode_hilbert_coeffs_mod(entry, n);
        return find_root_mod_p(&coeffs, n);
    }
    let entry = WEBER_TABLE.get(disc_idx - HILBERT_TABLE.len())?;
    let coeffs = decode_weber_coeffs_mod(entry, n);
    let w = find_root_mod_p(&coeffs, n)?;
    if w.is_zero() || !BigUint::gcd(&w, n).is_one() {
        return None;
    }
    let ctx = MontCtx::new(n);
    let wm = ctx.to_mont(&w);
    let w2 = ctx.sqr(&wm);
    let w4 = ctx.sqr(&w2);
    let w8 = ctx.sqr(&w4);
    let t_m = match entry.kind {
        WeberKind::F => {
            let w16 = ctx.sqr(&w8);
            ctx.mul(&w16, &w8) // w^24
        }
        WeberKind::F3 => w8, // w^8
    };
    let t_norm = ctx.from_mont(&t_m);
    if t_norm.is_zero() || !BigUint::gcd(&t_norm, n).is_one() {
        return None;
    }
    let t_inv = BigUint::mod_inv(&t_norm, n)?;
    let t_inv_m = ctx.to_mont(&t_inv);
    let c16_m = ctx.to_mont_u64(16);
    let diff = ctx.sub(&t_m, &c16_m);
    let diff2 = ctx.sqr(&diff);
    let diff3 = ctx.mul(&diff2, &diff);
    let j_m = ctx.mul(&diff3, &t_inv_m);
    Some(ctx.from_mont(&j_m))
}

// ---------- Curvas Elipticas em Coordenadas Jacobianas Zero-Alloc (Montgomery) ----------

#[derive(Clone)]
struct JacPt {
    x: Vec<u64>,
    y: Vec<u64>,
    z: Vec<u64>,
    inf: bool,
}

impl JacPt {
    fn infinity(ctx: &MontCtx) -> Self {
        Self {
            x: ctx.one.clone(),
            y: ctx.one.clone(),
            z: ctx.zero(),
            inf: true,
        }
    }
    fn affine(x: Vec<u64>, y: Vec<u64>, ctx: &MontCtx) -> Self {
        Self {
            x,
            y,
            z: ctx.one.clone(),
            inf: false,
        }
    }
    fn set_infinity(&mut self, ctx: &MontCtx) {
        self.x.copy_from_slice(&ctx.one);
        self.y.copy_from_slice(&ctx.one);
        self.z.fill(0);
        self.inf = true;
    }
    fn copy_from(&mut self, other: &JacPt) {
        self.x.copy_from_slice(&other.x);
        self.y.copy_from_slice(&other.y);
        self.z.copy_from_slice(&other.z);
        self.inf = other.inf;
    }
}

/// Arena reutilizavel de buffers Montgomery para aritmetica Jacobiana zero-alloc.
struct EcScratch {
    t0: Vec<u64>,
    t1: Vec<u64>,
    t2: Vec<u64>,
    t3: Vec<u64>,
    t4: Vec<u64>,
    t5: Vec<u64>,
    t6: Vec<u64>,
    t7: Vec<u64>,
    t8: Vec<u64>,
    nx: Vec<u64>,
    ny: Vec<u64>,
    nz: Vec<u64>,
}

impl EcScratch {
    fn new(k: usize) -> Self {
        Self {
            t0: vec![0u64; k],
            t1: vec![0u64; k],
            t2: vec![0u64; k],
            t3: vec![0u64; k],
            t4: vec![0u64; k],
            t5: vec![0u64; k],
            t6: vec![0u64; k],
            t7: vec![0u64; k],
            t8: vec![0u64; k],
            nx: vec![0u64; k],
            ny: vec![0u64; k],
            nz: vec![0u64; k],
        }
    }
}

/// Dobra ponto em coordenadas jacobianas zero-alloc: `y^2 = x^3 + a*x + b`.
fn ec_dbl_into(p: &JacPt, out: &mut JacPt, a_m: &[u64], ctx: &MontCtx, sc: &mut EcScratch) {
    if p.inf || MontCtx::is_zero_limbs(&p.y) {
        out.set_infinity(ctx);
        return;
    }
    ctx.sqr_into(&p.y, &mut sc.t0); // y2
    ctx.mul_into(&p.x, &sc.t0, &mut sc.t1); // xy2
    ctx.add_into(&sc.t1, &sc.t1, &mut sc.t2); // 2*xy2
    ctx.add_into(&sc.t2, &sc.t2, &mut sc.t1); // s = 4*X*Y^2

    ctx.sqr_into(&p.x, &mut sc.t2); // x2
    ctx.add_into(&sc.t2, &sc.t2, &mut sc.t3); // 2*x2
    ctx.add_in_place(&mut sc.t3, &sc.t2); // m = 3*X^2
    if !MontCtx::is_zero_limbs(a_m) {
        ctx.sqr_into(&p.z, &mut sc.t4); // z2
        ctx.sqr_into(&sc.t4, &mut sc.t5); // z4
        ctx.mul_into(a_m, &sc.t5, &mut sc.t4); // a*z4
        ctx.add_in_place(&mut sc.t3, &sc.t4); // m += a*z4
    }
    ctx.add_into(&sc.t1, &sc.t1, &mut sc.t4); // 2*s
    ctx.sqr_into(&sc.t3, &mut sc.t5); // m^2
    ctx.sub_into(&sc.t5, &sc.t4, &mut sc.nx); // nx = m^2 - 2*s

    ctx.sqr_into(&sc.t0, &mut sc.t4); // y4
    ctx.add_into(&sc.t4, &sc.t4, &mut sc.t5); // 2*y4
    ctx.add_into(&sc.t5, &sc.t5, &mut sc.t4); // 4*y4
    ctx.add_into(&sc.t4, &sc.t4, &mut sc.t5); // 8*y4
    ctx.sub_into(&sc.t1, &sc.nx, &mut sc.t4); // s - nx
    ctx.mul_into(&sc.t3, &sc.t4, &mut sc.t6); // m*(s - nx)
    ctx.sub_into(&sc.t6, &sc.t5, &mut sc.ny); // ny = m*(s - nx) - 8*y4

    ctx.mul_into(&p.y, &p.z, &mut sc.t4); // y*z
    ctx.add_into(&sc.t4, &sc.t4, &mut sc.nz); // nz = 2*y*z

    out.x.copy_from_slice(&sc.nx);
    out.y.copy_from_slice(&sc.ny);
    out.z.copy_from_slice(&sc.nz);
    out.inf = false;
}

/// Soma `p + q` em coordenadas jacobianas zero-alloc.
fn ec_add_into(p: &JacPt, q: &JacPt, out: &mut JacPt, a_m: &[u64], ctx: &MontCtx, sc: &mut EcScratch) {
    if p.inf {
        out.copy_from(q);
        return;
    }
    if q.inf {
        out.copy_from(p);
        return;
    }
    ctx.sqr_into(&p.z, &mut sc.t0); // z1z1
    ctx.sqr_into(&q.z, &mut sc.t1); // z2z2
    ctx.mul_into(&p.x, &sc.t1, &mut sc.t2); // u1
    ctx.mul_into(&q.x, &sc.t0, &mut sc.t3); // u2
    ctx.mul_into(&q.z, &sc.t1, &mut sc.t4); // z2^3
    ctx.mul_into(&p.y, &sc.t4, &mut sc.t5); // s1
    ctx.mul_into(&p.z, &sc.t0, &mut sc.t4); // z1^3
    ctx.mul_into(&q.y, &sc.t4, &mut sc.t6); // s2

    if sc.t2 == sc.t3 {
        if sc.t5 != sc.t6 {
            out.set_infinity(ctx);
            return;
        }
        ec_dbl_into(p, out, a_m, ctx, sc);
        return;
    }
    ctx.sub_into(&sc.t3, &sc.t2, &mut sc.t0); // h = u2 - u1
    ctx.sub_into(&sc.t6, &sc.t5, &mut sc.t1); // r = s2 - s1
    ctx.sqr_into(&sc.t0, &mut sc.t3); // h2
    ctx.mul_into(&sc.t0, &sc.t3, &mut sc.t4); // h3
    ctx.mul_into(&sc.t2, &sc.t3, &mut sc.t6); // u1h2
    ctx.add_into(&sc.t6, &sc.t6, &mut sc.t7); // 2*u1h2
    ctx.sqr_into(&sc.t1, &mut sc.t8); // r^2
    ctx.sub_in_place(&mut sc.t8, &sc.t4); // r^2 - h3
    ctx.sub_into(&sc.t8, &sc.t7, &mut sc.nx); // nx

    ctx.sub_into(&sc.t6, &sc.nx, &mut sc.t7); // u1h2 - nx
    ctx.mul_into(&sc.t1, &sc.t7, &mut sc.t8); // r*(u1h2 - nx)
    ctx.mul_into(&sc.t5, &sc.t4, &mut sc.t7); // s1*h3
    ctx.sub_into(&sc.t8, &sc.t7, &mut sc.ny); // ny

    ctx.mul_into(&p.z, &q.z, &mut sc.t7); // z1*z2
    ctx.mul_into(&sc.t7, &sc.t0, &mut sc.nz); // nz = z1*z2*h

    out.x.copy_from_slice(&sc.nx);
    out.y.copy_from_slice(&sc.ny);
    out.z.copy_from_slice(&sc.nz);
    out.inf = false;
}

/// Soma mista zero-alloc: `p` (Jacobiano) + `(qx, qy)` (Afim, `Z = 1`).
#[allow(dead_code)]
fn ec_add_mixed_into(
    p: &JacPt,
    qx: &[u64],
    qy: &[u64],
    out: &mut JacPt,
    a_m: &[u64],
    ctx: &MontCtx,
    sc: &mut EcScratch,
) {
    if p.inf {
        out.x.copy_from_slice(qx);
        out.y.copy_from_slice(qy);
        out.z.copy_from_slice(&ctx.one);
        out.inf = false;
        return;
    }
    ctx.sqr_into(&p.z, &mut sc.t0); // z1z1
    ctx.mul_into(qx, &sc.t0, &mut sc.t1); // u2 = qx * z1z1
    ctx.mul_into(&p.z, &sc.t0, &mut sc.t2); // z1^3
    ctx.mul_into(qy, &sc.t2, &mut sc.t3); // s2 = qy * z1^3
    if p.x == sc.t1 {
        if p.y != sc.t3 {
            out.set_infinity(ctx);
            return;
        }
        ec_dbl_into(p, out, a_m, ctx, sc);
        return;
    }
    ctx.sub_into(&sc.t1, &p.x, &mut sc.t0); // h = u2 - X1
    ctx.sub_into(&sc.t3, &p.y, &mut sc.t1); // r = s2 - Y1
    ctx.sqr_into(&sc.t0, &mut sc.t2); // h2
    ctx.mul_into(&sc.t0, &sc.t2, &mut sc.t3); // h3
    ctx.mul_into(&p.x, &sc.t2, &mut sc.t4); // X1 * h2
    ctx.add_into(&sc.t4, &sc.t4, &mut sc.t5); // 2*X1*h2
    ctx.sqr_into(&sc.t1, &mut sc.t6); // r^2
    ctx.sub_in_place(&mut sc.t6, &sc.t3); // r^2 - h3
    ctx.sub_into(&sc.t6, &sc.t5, &mut sc.nx); // nx

    ctx.sub_into(&sc.t4, &sc.nx, &mut sc.t5); // X1*h2 - nx
    ctx.mul_into(&sc.t1, &sc.t5, &mut sc.t6); // r*(X1*h2 - nx)
    ctx.mul_into(&p.y, &sc.t3, &mut sc.t5); // Y1*h3
    ctx.sub_into(&sc.t6, &sc.t5, &mut sc.ny); // ny

    ctx.mul_into(&p.z, &sc.t0, &mut sc.nz); // nz = Z1 * h

    out.x.copy_from_slice(&sc.nx);
    out.y.copy_from_slice(&sc.ny);
    out.z.copy_from_slice(&sc.nz);
    out.inf = false;
}

/// Multiplicacao escalar `k * p` via janela de 4 bits usando arena `EcScratch` zero-alloc.
fn ec_mul_into_ctx(p: &JacPt, k: &BigUint, a_m: &[u64], ctx: &MontCtx, sc: &mut EcScratch) -> JacPt {
    let bits = k.bit_len();
    if bits == 0 || p.inf {
        return JacPt::infinity(ctx);
    }
    let mut acc = JacPt::infinity(ctx);
    let mut tmp = JacPt::infinity(ctx);
    let p_is_affine = p.z == ctx.one;
    if bits < 16 {
        for i in (0..bits).rev() {
            ec_dbl_into(&acc, &mut tmp, a_m, ctx, sc);
            std::mem::swap(&mut acc, &mut tmp);
            if k.get_bit(i) {
                if p_is_affine {
                    ec_add_mixed_into(&acc, &p.x, &p.y, &mut tmp, a_m, ctx, sc);
                } else {
                    ec_add_into(&acc, p, &mut tmp, a_m, ctx, sc);
                }
                std::mem::swap(&mut acc, &mut tmp);
            }
        }
        return acc;
    }

    let mut table: Vec<JacPt> = Vec::with_capacity(16);
    table.push(JacPt::infinity(ctx));
    table.push(p.clone());
    for i in 2..16 {
        let mut nxt = JacPt::infinity(ctx);
        if p_is_affine {
            ec_add_mixed_into(&table[i - 1], &p.x, &p.y, &mut nxt, a_m, ctx, sc);
        } else {
            ec_add_into(&table[i - 1], p, &mut nxt, a_m, ctx, sc);
        }
        table.push(nxt);
    }

    let top_nib = (bits - 1) / 4;
    let mut started = false;
    for nib in (0..=top_nib).rev() {
        let mut w = 0usize;
        for b in 0..4 {
            let pos = nib * 4 + b;
            if pos < bits && k.get_bit(pos) {
                w |= 1 << b;
            }
        }
        if started {
            ec_dbl_into(&acc, &mut tmp, a_m, ctx, sc);
            ec_dbl_into(&tmp, &mut acc, a_m, ctx, sc);
            ec_dbl_into(&acc, &mut tmp, a_m, ctx, sc);
            ec_dbl_into(&tmp, &mut acc, a_m, ctx, sc);
        }
        if w != 0 {
            if !started {
                acc.copy_from(&table[w]);
                started = true;
            } else {
                ec_add_into(&acc, &table[w], &mut tmp, a_m, ctx, sc);
                std::mem::swap(&mut acc, &mut tmp);
            }
        }
    }
    acc
}

#[cfg(test)]
fn ec_mul(p: &JacPt, k: &BigUint, a_m: &[u64], ctx: &MontCtx) -> JacPt {
    let mut sc = EcScratch::new(ctx.k);
    ec_mul_into_ctx(p, k, a_m, ctx, &mut sc)
}

fn to_affine(p: &JacPt, ctx: &MontCtx) -> Result<(BigUint, BigUint), String> {
    if p.inf {
        return Err("Ponto no infinito inesperado.".to_string());
    }
    let z = ctx.from_mont(&p.z);
    if z.is_zero() {
        return Err("Coordenada Z = 0.".to_string());
    }
    let g = BigUint::gcd(&z, &ctx.n);
    if !g.is_one() {
        return Err(format!("MDC(Z, N) = {} nao trivial (fator descoberto!).", g));
    }
    let z_inv = BigUint::mod_inv(&z, &ctx.n).ok_or("Z sem inverso mod N")?;
    let z_inv_m = ctx.to_mont(&z_inv);
    let z2 = ctx.sqr(&z_inv_m);
    let z3 = ctx.mul(&z2, &z_inv_m);
    let x = ctx.from_mont(&ctx.mul(&p.x, &z2));
    let y = ctx.from_mont(&ctx.mul(&p.y, &z3));
    Ok((x, y))
}

fn on_curve(x: &BigUint, y: &BigUint, a: &BigUint, b: &BigUint, n: &BigUint) -> bool {
    let lhs = y.sqr().rem(n);
    let rhs = x.sqr().rem(n).mul(x).rem(n).add(&a.mul(x).rem(n)).add(b).rem(n);
    lhs == rhs
}

/// Verifica rigorosamente um unico passo de Goldwasser-Kilian.
pub fn verify_ecpp_step(step: &EcppStep) -> Result<(), String> {
    let n = &step.n;
    if *n <= BigUint::from_u64(3) || n.is_even() {
        return Err("N invalido no passo ECPP.".to_string());
    }
    if !BigUint::gcd(n, &BigUint::from_u64(6)).is_one() {
        return Err("MDC(N, 6) != 1 no passo ECPP.".to_string());
    }
    let s = step.q.isqrt();
    if s < BigUint::from_u64(2) || s.sub_u64(1).unwrap().pow_u32(4) <= *n {
        return Err("FALHA: q nao satisfaz o limite exato q > (N^{1/4} + 1)^2.".to_string());
    }
    let (k, rem) = step.m.div_rem(&step.q);
    if !rem.is_zero() || k.is_zero() {
        return Err("FALHA: q nao divide m.".to_string());
    }
    let a3 = step.a.sqr().rem(n).mul(&step.a).rem(n);
    let b2 = step.b.sqr().rem(n);
    let disc = a3.mul_u64(4).add(&b2.mul_u64(27)).rem(n);
    if !BigUint::gcd(&disc, n).is_one() {
        return Err("FALHA: curva singular modulo N.".to_string());
    }
    if !on_curve(&step.px, &step.py, &step.a, &step.b, n) {
        return Err("FALHA: ponto P nao pertence a curva E(Z_N).".to_string());
    }

    let ctx = MontCtx::new(n);
    let mut sc = EcScratch::new(ctx.k);
    let a_m = ctx.to_mont(&step.a);
    let p_jac = JacPt::affine(ctx.to_mont(&step.px), ctx.to_mont(&step.py), &ctx);
    let q_jac = ec_mul_into_ctx(&p_jac, &k, &a_m, &ctx, &mut sc);
    let (qx, qy) = to_affine(&q_jac, &ctx)?;
    if !on_curve(&qx, &qy, &step.a, &step.b, n) {
        return Err("FALHA: ponto Q = k*P fora da curva.".to_string());
    }

    let qm1 = step.q.sub_u64(1).unwrap();
    let q_aff_jac = JacPt::affine(ctx.to_mont(&qx), ctx.to_mont(&qy), &ctx);
    let r_jac = ec_mul_into_ctx(&q_aff_jac, &qm1, &a_m, &ctx, &mut sc);
    let (rx, ry) = to_affine(&r_jac, &ctx)?;
    if rx != qx || !ry.add(&qy).rem(n).is_zero() {
        return Err("FALHA: (q - 1)*Q != -Q (ordem de Q nao eh q!).".to_string());
    }
    Ok(())
}

/// Constroi twists de curvas com j-invariante dado (Hilbert ou Weber), escolhe ponto P e verifica `m * P = ∞`.
fn find_valid_curve_step(
    n: &BigUint,
    disc_idx: usize,
    m: &BigUint,
    q: &BigUint,
) -> Option<EcppStep> {
    let d = disc_entry_d(disc_idx);
    let j = find_j_invariant_mod_p(disc_idx, n)?;

    let mut twists: Vec<(BigUint, BigUint)> = Vec::new();
    if d == -3 {
        for b_val in [1u64, 2, 3, 5, 6, 7, 10, 11, 13, 14, 15, 17] {
            twists.push((BigUint::zero(), BigUint::from_u64(b_val).rem(n)));
        }
        for b_val in [1u64, 2, 3, 5, 7] {
            twists.push((BigUint::zero(), n.sub_u64(b_val).unwrap()));
        }
    } else if d == -4 {
        for a_val in [1u64, 2, 3, 5, 7, 10, 11, 13, 17] {
            twists.push((BigUint::from_u64(a_val).rem(n), BigUint::zero()));
            twists.push((n.sub_u64(a_val).unwrap(), BigUint::zero()));
        }
    } else {
        let j1728 = BigUint::from_u64(1728).rem(n);
        let denom = if j1728 >= j {
            j1728.sub_checked(&j).unwrap()
        } else {
            j1728.add(n).sub_checked(&j).unwrap()
        };
        if !BigUint::gcd(&denom, n).is_one() || j.is_zero() {
            return None;
        }
        let inv = BigUint::mod_inv(&denom, n)?;
        let kj = j.mul(&inv).rem(n);
        let a0 = kj.mul_u64(3).rem(n);
        let b0 = kj.mul_u64(2).rem(n);
        twists.push((a0.clone(), b0.clone()));
        let mut c = 2u64;
        while jacobi_symbol(c as i64, n) != -1 {
            c += 1;
        }
        let cb = BigUint::from_u64(c);
        let c2 = cb.sqr().rem(n);
        let c3 = c2.mul(&cb).rem(n);
        twists.push((a0.mul(&c2).rem(n), b0.mul(&c3).rem(n)));
    }

    let ctx = MontCtx::new(n);
    let mut sc = EcScratch::new(ctx.k);
    let k = m.div_rem(q).0;

    for (a, b) in twists {
        let a3 = a.sqr().rem(n).mul(&a).rem(n);
        let b2 = b.sqr().rem(n);
        let disc = a3.mul_u64(4).add(&b2.mul_u64(27)).rem(n);
        if !BigUint::gcd(&disc, n).is_one() {
            continue;
        }
        let a_m = ctx.to_mont(&a);
        for x_try in 1u64..128 {
            let x = BigUint::from_u64(x_try);
            let rhs = x
                .sqr()
                .rem(n)
                .mul(&x)
                .rem(n)
                .add(&a.mul(&x).rem(n))
                .add(&b)
                .rem(n);
            if rhs.is_zero() {
                continue;
            }
            let Some(y) = tonelli_shanks(&rhs, n) else {
                continue;
            };
            let p_jac = JacPt::affine(ctx.to_mont(&x), ctx.to_mont(&y), &ctx);
            let q_jac = ec_mul_into_ctx(&p_jac, &k, &a_m, &ctx, &mut sc);
            if q_jac.inf {
                continue;
            }
            let Ok((qx, qy)) = to_affine(&q_jac, &ctx) else {
                continue;
            };
            if !on_curve(&qx, &qy, &a, &b, n) {
                continue;
            }
            let q_aff_jac = JacPt::affine(ctx.to_mont(&qx), ctx.to_mont(&qy), &ctx);
            let full_q = ec_mul_into_ctx(&q_aff_jac, q, &a_m, &ctx, &mut sc);
            if !full_q.inf {
                break;
            }
            return Some(EcppStep {
                n: n.clone(),
                d,
                m: m.clone(),
                q: q.clone(),
                a: a.clone(),
                b: b.clone(),
                px: x,
                py: y,
            });
        }
    }
    None
}

/// Gera as ordens possiveis `m` a partir da solucao de Cornacchia `4*n = u^2 + |d|*v^2`.
fn candidate_orders(n: &BigUint, d: i64, u: &BigUint, v: &BigUint) -> Vec<BigUint> {
    let np1 = n.add_u64(1);
    let mut orders = Vec::with_capacity(6);
    if *u <= np1 {
        orders.push(np1.add(u));
        orders.push(np1.sub_checked(u).unwrap());
    }
    if d == -4 {
        let two_v = v.shl(1);
        if two_v <= np1 {
            orders.push(np1.add(&two_v));
            orders.push(np1.sub_checked(&two_v).unwrap());
        }
    } else if d == -3 {
        let three_v = v.mul_u64(3);
        let t1 = u.add(&three_v).shr(1);
        if t1 <= np1 {
            orders.push(np1.add(&t1));
            orders.push(np1.sub_checked(&t1).unwrap());
        }
        let diff = if *u >= three_v {
            u.sub_checked(&three_v).unwrap()
        } else {
            three_v.sub_checked(u).unwrap()
        };
        let t2 = diff.shr(1);
        if t2 <= np1 {
            orders.push(np1.add(&t2));
            orders.push(np1.sub_checked(&t2).unwrap());
        }
    }
    orders
}

/// Busca ECPP fatiada no intervalo de discriminantes `[start_idx, end_idx)` (Hilbert + Weber).
/// Quando `phase2_budget == true` e `hits` esta vazio, aplica Pollard p-1 + Pollard rho + ECM Stage 1.
pub(crate) fn ecpp_search_chunk(
    n: &BigUint,
    start_idx: usize,
    end_idx: usize,
    phase2_budget: bool,
) -> EcppSearchChunkResult {
    let batches = small_prime_batches_250k();
    let total = total_discriminants();
    let s = start_idx.min(total);
    let e = end_idx.min(total);
    let mut hits = Vec::new();
    let mut fallbacks = Vec::new();

    for idx in s..e {
        let d = disc_entry_d(idx);
        if jacobi_symbol(d, n) != 1 {
            continue;
        }
        let Some((u, v)) = cornacchia(d, n) else {
            continue;
        };
        for m in candidate_orders(n, d, &u, &v) {
            if m.is_zero() {
                continue;
            }
            let (k, q) = strip_small_batched(&m, batches);
            if !satisfies_ecpp_bound(&q, n) || k < BigUint::from_u64(2) {
                continue;
            }
            if is_probable_prime_mr(&q) {
                hits.push((k, m, q, idx));
            } else {
                fallbacks.push((k, m, q, idx));
            }
        }
    }

    if phase2_budget && hits.is_empty() && !fallbacks.is_empty() {
        fallbacks.sort_by(|a, b| b.0.cmp_big(&a.0));
        let limit = fallbacks.len().min(64);
        let bl = n.bit_len();
        let rho_iters = if bl >= 1536 { 16_000 } else if bl >= 768 { 12_000 } else { 8_000 };
        let ecm_b1 = if bl >= 1536 { 6_000 } else if bl >= 768 { 4_500 } else { 3_000 };
        let ecm_curves = if bl >= 1536 { 12 } else if bl >= 768 { 8 } else { 4 };
        let pm1_b1 = if bl >= 1536 { 3_000 } else { 1_500 };

        for (k, m, q_comp, idx) in &fallbacks[..limit] {
            let fac = pollard_pm1_quick(q_comp, pm1_b1)
                .or_else(|| pollard_rho_quick(q_comp, rho_iters))
                .or_else(|| ecm_stage1_quick(q_comp, ecm_b1, ecm_curves));
            if let Some(f) = fac {
                let other = q_comp.div_rem(&f).0;
                let (ck, cq) = if other > f {
                    (k.mul(&f), other)
                } else {
                    (k.mul(&other), f)
                };
                if ck >= BigUint::from_u64(2)
                    && satisfies_ecpp_bound(&cq, n)
                    && is_probable_prime_mr(&cq)
                {
                    hits.push((ck, m.clone(), cq, *idx));
                    break;
                }
            }
        }
    }

    EcppSearchChunkResult { hits, fallbacks }
}

/// Constroi o primeiro passo ECPP valido a partir de candidatos `(m, q, disc_idx)`.
pub(crate) fn ecpp_build_step_from_candidates(
    n: &BigUint,
    cands: &[(BigUint /*m*/, BigUint /*q*/, usize /*disc_idx*/)],
) -> Option<EcppStep> {
    for (m, q, disc_idx) in cands {
        if let Some(step) = find_valid_curve_step(n, *disc_idx, m, q) {
            return Some(step);
        }
    }
    None
}

/// Procura ate `max_cands` passos ECPP validos para `n` em duas fases paralelas sobre todos os
/// 1.638 discriminantes (420 Hilbert + 1.218 Weber):
/// - Fase 1 (rapida): triagem em lote ate 250.000 + Miller-Rabin.
/// - Fase 2 (fallback se Fase 1 vazia): Pollard p-1 + Pollard rho + ECM Stage 1 nos 64 melhores cofatores.
fn find_steps_parallel(
    n: &BigUint,
    threads: usize,
    _batches: &[(u64, Vec<u64>)],
    max_cands: usize,
    allow_early_stop: bool,
) -> Vec<EcppStep> {
    let total = total_discriminants();
    let chunk_size: usize = 32;
    let next_start = &AtomicUsize::new(0);
    let hits_mutex: Mutex<Vec<(BigUint, BigUint, BigUint, usize)>> = Mutex::new(Vec::new());
    let fallbacks_mutex: Mutex<Vec<(BigUint, BigUint, BigUint, usize)>> = Mutex::new(Vec::new());
    let hits_out = &hits_mutex;
    let fb_out = &fallbacks_mutex;
    let n_threads = threads.max(1).min((total + chunk_size - 1) / chunk_size);
    let found_strong = &AtomicBool::new(false);

    crate::platform::run_parallel(n_threads, |_| {
        let mut local_hits = Vec::new();
        let mut local_fb = Vec::new();
        loop {
            if allow_early_stop && found_strong.load(Ordering::Relaxed) {
                break;
            }
            let start = next_start.fetch_add(chunk_size, Ordering::Relaxed);
            if start >= total {
                break;
            }
            let end = (start + chunk_size).min(total);
            let res = ecpp_search_chunk(n, start, end, false);
            for h in res.hits {
                let deg = disc_entry_deg(h.3);
                if (h.0.bit_len() >= 12 && deg <= 6)
                    || (h.0.bit_len() >= 16 && deg <= 8)
                    || (h.0.bit_len() >= 24 && deg <= 36)
                {
                    found_strong.store(true, Ordering::Relaxed);
                }
                local_hits.push(h);
            }
            local_fb.extend(res.fallbacks);
        }
        if !local_hits.is_empty() {
            hits_out.lock().unwrap().extend(local_hits);
        }
        if !local_fb.is_empty() {
            fb_out.lock().unwrap().extend(local_fb);
        }
    });

    let mut hits = hits_mutex.into_inner().unwrap();

    // Fase 2: fallback com Pollard p-1 + Pollard rho + ECM Stage 1 nos 64 melhores cofatores
    if hits.is_empty() {
        let mut fbs = fallbacks_mutex.into_inner().unwrap();
        fbs.sort_by(|a, b| b.0.cmp_big(&a.0));
        fbs.truncate(64);
        let fb_ref = &fbs;
        let fb_idx = &AtomicUsize::new(0);
        let p2_found = &AtomicBool::new(false);
        let p2_hits_mutex: Mutex<Vec<(BigUint, BigUint, BigUint, usize)>> = Mutex::new(Vec::new());
        let p2_hits = &p2_hits_mutex;
        let nt = threads.max(1).min(fbs.len().max(1));
        let bl = n.bit_len();
        let rho_iters = if bl >= 1536 { 16_000 } else if bl >= 768 { 12_000 } else { 8_000 };
        let ecm_b1 = if bl >= 1536 { 6_000 } else if bl >= 768 { 4_500 } else { 3_000 };
        let ecm_curves = if bl >= 1536 { 12 } else if bl >= 768 { 8 } else { 4 };
        let pm1_b1 = if bl >= 1536 { 3_000 } else { 1_500 };

        crate::platform::run_parallel(nt, |_| {
            let mut local = Vec::new();
            loop {
                if p2_found.load(Ordering::Relaxed) {
                    break;
                }
                let i = fb_idx.fetch_add(1, Ordering::Relaxed);
                if i >= fb_ref.len() {
                    break;
                }
                let (ref k, ref m, ref q_comp, idx) = fb_ref[i];
                let fac = pollard_pm1_quick(q_comp, pm1_b1)
                    .or_else(|| pollard_rho_quick(q_comp, rho_iters))
                    .or_else(|| ecm_stage1_quick(q_comp, ecm_b1, ecm_curves));
                if let Some(f) = fac {
                    let other = q_comp.div_rem(&f).0;
                    let (ck, cq) = if other > f {
                        (k.mul(&f), other)
                    } else {
                        (k.mul(&other), f)
                    };
                    if ck >= BigUint::from_u64(2)
                        && satisfies_ecpp_bound(&cq, n)
                        && is_probable_prime_mr(&cq)
                    {
                        local.push((ck, m.clone(), cq, idx));
                        p2_found.store(true, Ordering::Relaxed);
                    }
                }
            }
            if !local.is_empty() {
                p2_hits.lock().unwrap().extend(local);
            }
        });
        hits = p2_hits_mutex.into_inner().unwrap();
    }

    // Prioriza maior queda `k` ponderada pelo custo do grau do polinomio de classe.
    hits.sort_by(|a, b| {
        let sa = (a.0.bit_len() as u64 * 1000) / (12 + disc_entry_deg(a.3) as u64);
        let sb = (b.0.bit_len() as u64 * 1000) / (12 + disc_entry_deg(b.3) as u64);
        sb.cmp(&sa)
            .then_with(|| b.0.cmp_big(&a.0))
            .then_with(|| disc_entry_deg(a.3).cmp(&disc_entry_deg(b.3)))
    });

    let mut out = Vec::new();
    let mut rem_cands: Vec<(BigUint, BigUint, usize)> =
        hits.into_iter().map(|(_k, m, q, idx)| (m, q, idx)).collect();
    while !rem_cands.is_empty() && out.len() < max_cands {
        let Some(pos) = rem_cands.iter().position(|(m, q, idx)| {
            let _ = (m, q, idx);
            true
        }) else {
            break;
        };
        let (m, q, idx) = rem_cands.remove(pos);
        if let Some(step) = ecpp_build_step_from_candidates(n, &[(m, q, idx)]) {
            out.push(step);
        }
    }
    out
}

fn ecpp_downrun(
    cur: &BigUint,
    threads: usize,
    batches: &[(u64, Vec<u64>)],
    steps: &mut Vec<EcppStep>,
    max_depth: usize,
) -> Option<BigUint> {
    if cur.bit_len() <= 64 {
        return Some(cur.clone());
    }
    if steps.len() >= max_depth {
        return None;
    }
    let cands = find_steps_parallel(cur, threads, batches, 1, true);
    for step in cands {
        let next_q = step.q.clone();
        steps.push(step);
        if let Some(base) = ecpp_downrun(&next_q, threads, batches, steps, max_depth) {
            return Some(base);
        }
        steps.pop();
    }
    let cands_full = find_steps_parallel(cur, threads, batches, 4, false);
    for step in cands_full {
        let next_q = step.q.clone();
        steps.push(step);
        if let Some(base) = ecpp_downrun(&next_q, threads, batches, steps, max_depth) {
            return Some(base);
        }
        steps.pop();
    }
    None
}

/// Certifica `n` via ECPP com base < 2^64 provada incondicionalmente por APR-CL.
pub fn prove_ecpp(n: &BigUint, threads: usize) -> EcppResult {
    let t0 = Timer::now();
    if *n < BigUint::from_u64(2) {
        return EcppResult::Failed {
            details: "Primalidade definida para inteiros >= 2.".to_string(),
        };
    }
    if n.is_even() {
        return if *n == BigUint::from_u64(2) {
            EcppResult::Prime {
                details: "2 eh primo.".to_string(),
                cert: EcppCertData {
                    n: n.clone(),
                    steps: Vec::new(),
                    base_prime: n.clone(),
                    prove_ms: t0.elapsed_ms(),
                },
            }
        } else {
            EcppResult::Composite {
                details: "N eh par.".to_string(),
            }
        };
    }
    if !is_probable_prime_mr(n) {
        return EcppResult::Composite {
            details: "N falhou no pre-filtro Miller-Rabin.".to_string(),
        };
    }

    let batches = small_prime_batches_250k();
    let mut steps: Vec<EcppStep> = Vec::new();
    let Some(base_prime) = ecpp_downrun(n, threads, batches, &mut steps, 512) else {
        return EcppResult::Failed {
            details: format!(
                "Nenhum discriminante ({} entradas Hilbert+Weber) gerou ordem suave para N ({} bits).",
                total_discriminants(),
                n.bit_len()
            ),
        };
    };

    // Prova deterministica incondicional da base < 2^64 via APR-CL (~2 ms)
    match prove_aprcl(&base_prime, 1) {
        AprclResult::Prime { .. } => {
            let prove_ms = t0.elapsed_ms();
            let details = format!(
                "Primo certificado via ECPP ({} etapas, base {} bits provada por APR-CL) em {:.2} ms.",
                steps.len(),
                base_prime.bit_len(),
                prove_ms
            );
            EcppResult::Prime {
                details,
                cert: EcppCertData {
                    n: n.clone(),
                    steps,
                    base_prime,
                    prove_ms,
                },
            }
        }
        other => EcppResult::Failed {
            details: format!("Base ECPP {} falhou no APR-CL: {:?}", base_prime, other),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Referencia ingenua (alocante) para validar `ec_mul_into_ctx` zero-alloc.
    fn ref_ec_dbl(p: &JacPt, a_m: &[u64], ctx: &MontCtx) -> JacPt {
        if p.inf || MontCtx::is_zero_limbs(&p.y) {
            return JacPt::infinity(ctx);
        }
        let y2 = ctx.sqr(&p.y);
        let xy2 = ctx.mul(&p.x, &y2);
        let s = ctx.add(&xy2, &xy2);
        let s = ctx.add(&s, &s);
        let x2 = ctx.sqr(&p.x);
        let mut m = ctx.add(&x2, &x2);
        ctx.add_in_place(&mut m, &x2);
        if !MontCtx::is_zero_limbs(a_m) {
            let z2 = ctx.sqr(&p.z);
            let z4 = ctx.sqr(&z2);
            ctx.add_in_place(&mut m, &ctx.mul(a_m, &z4));
        }
        let nx = ctx.sub(&ctx.sqr(&m), &ctx.add(&s, &s));
        let y4 = ctx.sqr(&y2);
        let y4_2 = ctx.add(&y4, &y4);
        let y4_4 = ctx.add(&y4_2, &y4_2);
        let y4_8 = ctx.add(&y4_4, &y4_4);
        let ny = ctx.sub(&ctx.mul(&m, &ctx.sub(&s, &nx)), &y4_8);
        let yz = ctx.mul(&p.y, &p.z);
        JacPt {
            x: nx,
            y: ny,
            z: ctx.add(&yz, &yz),
            inf: false,
        }
    }

    fn ref_ec_add(p: &JacPt, q: &JacPt, a_m: &[u64], ctx: &MontCtx) -> JacPt {
        if p.inf {
            return q.clone();
        }
        if q.inf {
            return p.clone();
        }
        let z1z1 = ctx.sqr(&p.z);
        let z2z2 = ctx.sqr(&q.z);
        let u1 = ctx.mul(&p.x, &z2z2);
        let u2 = ctx.mul(&q.x, &z1z1);
        let s1 = ctx.mul(&p.y, &ctx.mul(&q.z, &z2z2));
        let s2 = ctx.mul(&q.y, &ctx.mul(&p.z, &z1z1));
        if u1 == u2 {
            return if s1 != s2 { JacPt::infinity(ctx) } else { ref_ec_dbl(p, a_m, ctx) };
        }
        let h = ctx.sub(&u2, &u1);
        let r = ctx.sub(&s2, &s1);
        let h2 = ctx.sqr(&h);
        let h3 = ctx.mul(&h, &h2);
        let u1h2 = ctx.mul(&u1, &h2);
        let nx = ctx.sub(&ctx.sub(&ctx.sqr(&r), &h3), &ctx.add(&u1h2, &u1h2));
        let ny = ctx.sub(&ctx.mul(&r, &ctx.sub(&u1h2, &nx)), &ctx.mul(&s1, &h3));
        let nz = ctx.mul(&ctx.mul(&p.z, &q.z), &h);
        JacPt { x: nx, y: ny, z: nz, inf: false }
    }

    fn ref_ec_mul(p: &JacPt, k: &BigUint, a_m: &[u64], ctx: &MontCtx) -> JacPt {
        let mut acc = JacPt::infinity(ctx);
        for i in (0..k.bit_len()).rev() {
            acc = ref_ec_dbl(&acc, a_m, ctx);
            if k.get_bit(i) {
                acc = ref_ec_add(&acc, p, a_m, ctx);
            }
        }
        acc
    }

    #[test]
    fn test_ec_mul_zero_alloc_matches_ref() {
        // Primo p = 2^128 - 159, curva com a != 0 e com a = 0
        let p = BigUint::from_str_dec("340282366920938463463374607431768211297").unwrap();
        let ctx = MontCtx::new(&p);
        for a_val in [0u64, 3, 1234567] {
            let a = BigUint::from_u64(a_val);
            let a_m = ctx.to_mont(&a);
            let gx = BigUint::from_u64(5);
            let b = BigUint::from_u64(7);
            let rhs = gx.sqr().rem(&p).mul(&gx).rem(&p).add(&a.mul(&gx).rem(&p)).add(&b).rem(&p);
            let Some(gy) = tonelli_shanks(&rhs, &p) else {
                continue;
            };
            let pt = JacPt::affine(ctx.to_mont(&gx), ctx.to_mont(&gy), &ctx);
            for k_str in ["0", "1", "2", "15", "16", "257", "999999999999999999999999999999"] {
                let k = BigUint::from_str_dec(k_str).unwrap();
                let r1 = ref_ec_mul(&pt, &k, &a_m, &ctx);
                let r2 = ec_mul(&pt, &k, &a_m, &ctx);
                assert_eq!(r1.inf, r2.inf);
                if !r1.inf {
                    assert_eq!(to_affine(&r1, &ctx).unwrap(), to_affine(&r2, &ctx).unwrap());
                }
            }
        }
    }

    #[test]
    fn test_ecm_stage1_factors_semiprime() {
        // Fator pequeno de ~24 bits * primo de ~100 bits
        let p_fac = BigUint::from_u64(16_777_259);
        let q_fac = BigUint::from_str_dec("1267650600228229401496703205653").unwrap();
        let n = p_fac.mul(&q_fac);
        let g = ecm_stage1_quick(&n, 6000, 16).expect("ECM deve fatorar p=16777259");
        assert!(g == p_fac || g == q_fac);
    }

    #[test]
    fn test_unified_table_and_weber_j_root() {
        assert_eq!(total_discriminants(), 420 + 1218);
        // Test first Weber F entry and first Weber F3 entry against CM primes
        let f_idx = HILBERT_TABLE.len();
        let f3_idx = HILBERT_TABLE.len() + WEBER_TABLE.iter().position(|e| e.kind == WeberKind::F3).unwrap();
        for idx in [0usize, 1, f_idx, f3_idx] {
            let d = disc_entry_d(idx);
            let abs_d = d.unsigned_abs();
            // Find prime p = a^2 + abs_d * b^2 (p > 10^8)
            let mut p_opt = None;
            'outer: for b in 1u64..200 {
                let mut a = 10_000u64;
                if (a & 1) == (b & 1) {
                    a += 1;
                }
                for _ in 0..2000 {
                    let p_cand = BigUint::from_u64(a * a + abs_d * b * b);
                    if p_cand.rem_u64(3) != 0 && is_probable_prime_mr(&p_cand) {
                        p_opt = Some(p_cand);
                        break 'outer;
                    }
                    a += 2;
                }
            }
            let p = p_opt.unwrap();
            let j = find_j_invariant_mod_p(idx, &p);
            assert!(j.is_some(), "find_j_invariant_mod_p failed for idx={} d={}", idx, d);
        }
    }
}
