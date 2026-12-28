//! Pilar C+: Certificacao deterministica compacta via ECPP (Atkin-Morain / Goldwasser-Kilian).
//!
//! Gera certificados O(log N) verificaveis em milissegundos usando curvas elipticas CM
//! sobre os 420 discriminantes verificados em `hilbert_table.rs` (h(D) in {1..=8}),
//! com base < 2^64 certificada incondicionalmente via APR-CL.

use crate::aprcl::{prove_aprcl, AprclResult};
use crate::bigint::{jacobi_symbol, BigUint, MontCtx};
use crate::hilbert_table::{decode_hilbert_coeffs_mod, HilbertEntry, HILBERT_TABLE};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use crate::platform::Timer;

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

fn mont_pow_u64(ctx: &MontCtx, base: &[u64], mut exp: u64) -> Vec<u64> {
    let mut res = ctx.one.clone();
    let mut b = base.to_vec();
    while exp > 0 {
        if (exp & 1) == 1 {
            res = ctx.mul(&res, &b);
        }
        exp >>= 1;
        if exp > 0 {
            b = ctx.sqr(&b);
        }
    }
    res
}

/// Pre-filtro rapido Pollard p-1 (estagio 1, limite B1) antes do Pollard rho.
fn pollard_pm1_quick(n: &BigUint, b1: u64) -> Option<BigUint> {
    if n.is_even() {
        return Some(BigUint::from_u64(2));
    }
    let ctx = MontCtx::new(n);
    let mut a = ctx.to_mont_u64(2);
    let mut p = 2u64;
    let mut count = 0usize;
    while p <= b1 {
        if crate::aks_cyclotomic::is_small_prime(p) {
            let mut pe = p;
            while let Some(next) = pe.checked_mul(p) {
                if next > b1 {
                    break;
                }
                pe = next;
            }
            a = mont_pow_u64(&ctx, &a, pe);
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
        p = if p == 2 { 3 } else { p + 2 };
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
    for c_val in [1u64, 3u64, 5u64] {
        let c_m = ctx.to_mont_u64(c_val);
        let mut x = ctx.to_mont_u64(2);
        let mut y = x.clone();
        let mut prod = ctx.one.clone();
        let mut steps = 0usize;
        while steps < max_iters {
            // x = x^2 + c
            x = ctx.sqr(&x);
            ctx.add_in_place(&mut x, &c_m);
            // y = (y^2 + c)^2 + c
            y = ctx.sqr(&y);
            ctx.add_in_place(&mut y, &c_m);
            y = ctx.sqr(&y);
            ctx.add_in_place(&mut y, &c_m);
            let diff = ctx.sub(&x, &y);
            if !MontCtx::is_zero_limbs(&diff) {
                prod = ctx.mul(&prod, &diff);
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

// ---------- Aritmetica polinomial sobre F_p para raizes de H_D(X) (grau 1..=8) ----------

fn poly_trim(f: &mut Vec<BigUint>) {
    while let Some(last) = f.last() {
        if last.is_zero() {
            f.pop();
        } else {
            break;
        }
    }
}

fn poly_make_monic(f: &[BigUint], p: &BigUint) -> Vec<BigUint> {
    let mut out = f.to_vec();
    poly_trim(&mut out);
    if out.is_empty() {
        return out;
    }
    let lead_inv = BigUint::mod_inv(out.last().unwrap(), p).unwrap();
    for c in &mut out {
        *c = c.mul(&lead_inv).rem(p);
    }
    out
}

fn poly_rem(a: &[BigUint], b: &[BigUint], p: &BigUint) -> Vec<BigUint> {
    let mut r = a.to_vec();
    poly_trim(&mut r);
    let mut bv = b.to_vec();
    poly_trim(&mut bv);
    if bv.is_empty() || r.len() < bv.len() {
        return r;
    }
    let db = bv.len() - 1;
    let lead_inv = BigUint::mod_inv(&bv[db], p).unwrap();
    while r.len() > db {
        let dr = r.len() - 1;
        let factor = r[dr].mul(&lead_inv).rem(p);
        if !factor.is_zero() {
            for i in 0..=db {
                let sub = factor.mul(&bv[i]).rem(p);
                let idx = dr - db + i;
                if r[idx] >= sub {
                    r[idx] = r[idx].sub_checked(&sub).unwrap();
                } else {
                    r[idx] = r[idx].add(p).sub_checked(&sub).unwrap();
                }
            }
        }
        r.pop();
        poly_trim(&mut r);
    }
    r
}

fn poly_gcd(a: &[BigUint], b: &[BigUint], p: &BigUint) -> Vec<BigUint> {
    let mut x = a.to_vec();
    let mut y = b.to_vec();
    poly_trim(&mut x);
    poly_trim(&mut y);
    while !y.is_empty() {
        let r = poly_rem(&x, &y, p);
        x = y;
        y = r;
    }
    poly_make_monic(&x, p)
}

fn poly_mul_mod(a: &[BigUint], b: &[BigUint], modulus: &[BigUint], p: &BigUint) -> Vec<BigUint> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut prod = vec![BigUint::zero(); a.len() + b.len() - 1];
    for (i, ai) in a.iter().enumerate() {
        if ai.is_zero() {
            continue;
        }
        for (j, bj) in b.iter().enumerate() {
            if bj.is_zero() {
                continue;
            }
            let t = ai.mul(bj).rem(p);
            let s = prod[i + j].add(&t);
            prod[i + j] = if s >= *p { s.sub_checked(p).unwrap() } else { s };
        }
    }
    poly_rem(&prod, modulus, p)
}

fn poly_pow_mod(base: &[BigUint], exp: &BigUint, modulus: &[BigUint], p: &BigUint) -> Vec<BigUint> {
    let mut res = vec![BigUint::one()];
    let bits = exp.bit_len();
    for i in (0..bits).rev() {
        res = poly_mul_mod(&res, &res, modulus, p);
        if exp.get_bit(i) {
            res = poly_mul_mod(&res, base, modulus, p);
        }
    }
    res
}

/// Encontra uma raiz de `f(X)` monico de grau 1..=8 em `F_p` via formula direta / Cantor-Zassenhaus.
pub fn find_root_mod_p(coeffs: &[BigUint], p: &BigUint) -> Option<BigUint> {
    let mut f = coeffs.to_vec();
    poly_trim(&mut f);
    if f.len() <= 1 {
        return None;
    }
    let deg = f.len() - 1;
    if deg == 1 {
        // c0 + x = 0 => x = -c0 mod p
        return Some(if f[0].is_zero() {
            BigUint::zero()
        } else {
            p.sub_checked(&f[0]).unwrap()
        });
    }
    if deg == 2 {
        // x^2 + b*x + c = 0
        let b = &f[1];
        let c = &f[0];
        let b2 = b.sqr().rem(p);
        let four_c = c.shl(2).rem(p);
        let disc = if b2 >= four_c {
            b2.sub_checked(&four_c).unwrap()
        } else {
            b2.add(p).sub_checked(&four_c).unwrap()
        };
        let sq = tonelli_shanks(&disc, p)?;
        let num = if sq >= *b {
            sq.sub_checked(b).unwrap()
        } else {
            sq.add(p).sub_checked(b).unwrap()
        };
        let two_inv = BigUint::mod_inv(&BigUint::from_u64(2), p)?;
        return Some(num.mul(&two_inv).rem(p));
    }

    // Grau >= 3: Cantor-Zassenhaus com g = gcd(f, (X + a)^{(p-1)/2} - 1)
    let exp = p.sub_u64(1).unwrap().shr(1);
    for a in 1..128u64 {
        let base = vec![BigUint::from_u64(a).rem(p), BigUint::one()];
        let mut h = poly_pow_mod(&base, &exp, &f, p);
        if h.is_empty() {
            h.push(p.sub_u64(1).unwrap());
        } else if h[0] >= BigUint::one() {
            h[0] = h[0].sub_u64(1).unwrap();
        } else {
            h[0] = p.sub_u64(1).unwrap();
        }
        poly_trim(&mut h);
        let g = poly_gcd(&f, &h, p);
        if g.len() > 1 && g.len() < f.len() {
            // Tenta primeiro o menor fator; se falhar, tenta o outro fator.
            let (q, _rem) = poly_div_exact(&f, &g, p);
            let (first, second) = if g.len() <= q.len() { (g, q) } else { (q, g) };
            if let Some(root) = find_root_mod_p(&first, p) {
                return Some(root);
            }
            if let Some(root) = find_root_mod_p(&second, p) {
                return Some(root);
            }
        }
    }
    None
}

fn poly_div_exact(a: &[BigUint], b: &[BigUint], p: &BigUint) -> (Vec<BigUint>, Vec<BigUint>) {
    let mut r = a.to_vec();
    poly_trim(&mut r);
    let db = b.len() - 1;
    let lead_inv = BigUint::mod_inv(&b[db], p).unwrap();
    if r.len() < b.len() {
        return (Vec::new(), r);
    }
    let mut q = vec![BigUint::zero(); r.len() - db];
    while r.len() > db {
        let dr = r.len() - 1;
        let factor = r[dr].mul(&lead_inv).rem(p);
        q[dr - db] = factor.clone();
        if !factor.is_zero() {
            for i in 0..=db {
                let sub = factor.mul(&b[i]).rem(p);
                let idx = dr - db + i;
                if r[idx] >= sub {
                    r[idx] = r[idx].sub_checked(&sub).unwrap();
                } else {
                    r[idx] = r[idx].add(p).sub_checked(&sub).unwrap();
                }
            }
        }
        r.pop();
        poly_trim(&mut r);
    }
    poly_trim(&mut q);
    (q, r)
}

// ---------- Curvas Elipticas em Coordenadas Jacobianas (Montgomery) ----------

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
}

/// Dobra ponto em coordenadas jacobianas: `y^2 = x^3 + a*x + b`.
fn ec_dbl(p: &JacPt, a_m: &[u64], ctx: &MontCtx) -> JacPt {
    if p.inf || MontCtx::is_zero_limbs(&p.y) {
        return JacPt::infinity(ctx);
    }
    let y2 = ctx.sqr(&p.y);
    let xy2 = ctx.mul(&p.x, &y2);
    let s = ctx.add(&xy2, &xy2);
    let s = ctx.add(&s, &s); // 4 * X * Y^2
    let x2 = ctx.sqr(&p.x);
    let mut m = ctx.add(&x2, &x2);
    ctx.add_in_place(&mut m, &x2); // 3 * X^2
    if !MontCtx::is_zero_limbs(a_m) {
        let z2 = ctx.sqr(&p.z);
        let z4 = ctx.sqr(&z2);
        let az4 = ctx.mul(a_m, &z4);
        ctx.add_in_place(&mut m, &az4);
    }
    let two_s = ctx.add(&s, &s);
    let nx = ctx.sub(&ctx.sqr(&m), &two_s);
    let y4 = ctx.sqr(&y2);
    let y4_2 = ctx.add(&y4, &y4);
    let y4_4 = ctx.add(&y4_2, &y4_2);
    let y4_8 = ctx.add(&y4_4, &y4_4);
    let s_minus_nx = ctx.sub(&s, &nx);
    let ny = ctx.sub(&ctx.mul(&m, &s_minus_nx), &y4_8);
    let yz = ctx.mul(&p.y, &p.z);
    let nz = ctx.add(&yz, &yz);
    JacPt {
        x: nx,
        y: ny,
        z: nz,
        inf: false,
    }
}

/// Soma `p + q` em coordenadas jacobianas.
fn ec_add(p: &JacPt, q: &JacPt, a_m: &[u64], ctx: &MontCtx) -> JacPt {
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
        if s1 != s2 {
            return JacPt::infinity(ctx);
        }
        return ec_dbl(p, a_m, ctx);
    }
    let h = ctx.sub(&u2, &u1);
    let r = ctx.sub(&s2, &s1);
    let h2 = ctx.sqr(&h);
    let h3 = ctx.mul(&h, &h2);
    let u1h2 = ctx.mul(&u1, &h2);
    let two_u1h2 = ctx.add(&u1h2, &u1h2);
    let nx = ctx.sub(&ctx.sub(&ctx.sqr(&r), &h3), &two_u1h2);
    let ny = ctx.sub(&ctx.mul(&r, &ctx.sub(&u1h2, &nx)), &ctx.mul(&s1, &h3));
    let nz = ctx.mul(&ctx.mul(&p.z, &q.z), &h);
    JacPt {
        x: nx,
        y: ny,
        z: nz,
        inf: false,
    }
}

/// Multiplicacao escalar `k * p` via janela de 4 bits.
fn ec_mul(p: &JacPt, k: &BigUint, a_m: &[u64], ctx: &MontCtx) -> JacPt {
    let bits = k.bit_len();
    if bits == 0 || p.inf {
        return JacPt::infinity(ctx);
    }
    if bits < 16 {
        let mut acc = JacPt::infinity(ctx);
        for i in (0..bits).rev() {
            acc = ec_dbl(&acc, a_m, ctx);
            if k.get_bit(i) {
                acc = ec_add(&acc, p, a_m, ctx);
            }
        }
        return acc;
    }
    let mut table: Vec<JacPt> = Vec::with_capacity(16);
    table.push(JacPt::infinity(ctx));
    table.push(p.clone());
    for i in 2..16 {
        let nxt = ec_add(&table[i - 1], p, a_m, ctx);
        table.push(nxt);
    }
    let top_nib = (bits - 1) / 4;
    let mut acc = JacPt::infinity(ctx);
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
            acc = ec_dbl(&acc, a_m, ctx);
            acc = ec_dbl(&acc, a_m, ctx);
            acc = ec_dbl(&acc, a_m, ctx);
            acc = ec_dbl(&acc, a_m, ctx);
        }
        if w != 0 {
            if !started {
                acc = table[w].clone();
                started = true;
            } else {
                acc = ec_add(&acc, &table[w], a_m, ctx);
            }
        }
    }
    acc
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
    // Exige q > (N^{1/4} + 1)^2 exatamente
    let s = step.q.isqrt();
    if s < BigUint::from_u64(2) || s.sub_u64(1).unwrap().pow_u32(4) <= *n {
        return Err("FALHA: q nao satisfaz o limite exato q > (N^{1/4} + 1)^2.".to_string());
    }
    let (k, rem) = step.m.div_rem(&step.q);
    if !rem.is_zero() || k.is_zero() {
        return Err("FALHA: q nao divide m.".to_string());
    }
    // Verifica discriminante da curva: gcd(4*a^3 + 27*b^2, N) == 1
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
    let a_m = ctx.to_mont(&step.a);
    let p_jac = JacPt::affine(ctx.to_mont(&step.px), ctx.to_mont(&step.py), &ctx);
    let q_jac = ec_mul(&p_jac, &k, &a_m, &ctx);
    let (qx, qy) = to_affine(&q_jac, &ctx)?;
    if !on_curve(&qx, &qy, &step.a, &step.b, n) {
        return Err("FALHA: ponto Q = k*P fora da curva.".to_string());
    }

    // Verifica q*Q = ∞ em forma afim: R = (q - 1)*Q satisfaz x_R = x_Q, y_R = -y_Q (mod N)
    let qm1 = step.q.sub_u64(1).unwrap();
    let q_aff_jac = JacPt::affine(ctx.to_mont(&qx), ctx.to_mont(&qy), &ctx);
    let r_jac = ec_mul(&q_aff_jac, &qm1, &a_m, &ctx);
    let (rx, ry) = to_affine(&r_jac, &ctx)?;
    if rx != qx || !ry.add(&qy).rem(n).is_zero() {
        return Err("FALHA: (q - 1)*Q != -Q (ordem de Q nao eh q!).".to_string());
    }
    Ok(())
}

/// Constroi twists de curvas com j-invariante dado, escolhe ponto P e verifica `m * P = ∞`.
fn find_valid_curve_step(
    n: &BigUint,
    entry: &HilbertEntry,
    m: &BigUint,
    q: &BigUint,
) -> Option<EcppStep> {
    let d = entry.d;
    let coeffs = decode_hilbert_coeffs_mod(entry, n);
    let j = find_root_mod_p(&coeffs, n)?;

    let mut twists: Vec<(BigUint, BigUint)> = Vec::new();
    if d == -3 {
        // j = 0: y^2 = x^3 + b (6 twists; conjunto ampliado para cobrir todas as classes mod 6)
        for b_val in [1u64, 2, 3, 5, 6, 7, 10, 11, 13, 14, 15, 17] {
            twists.push((BigUint::zero(), BigUint::from_u64(b_val).rem(n)));
        }
        for b_val in [1u64, 2, 3, 5, 7] {
            twists.push((BigUint::zero(), n.sub_u64(b_val).unwrap()));
        }
    } else if d == -4 {
        // j = 1728: y^2 = x^3 + a*x (4 twists; conjunto ampliado para cobrir todas as classes mod 4)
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
        // Twist quadratico por nao-residuo c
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
    let k = m.div_rem(q).0;

    for (a, b) in twists {
        let a3 = a.sqr().rem(n).mul(&a).rem(n);
        let b2 = b.sqr().rem(n);
        let disc = a3.mul_u64(4).add(&b2.mul_u64(27)).rem(n);
        if !BigUint::gcd(&disc, n).is_one() {
            continue;
        }
        // Encontra um ponto aleatorio P = (x, y) na curva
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
            // Calcula Q = k * P uma unica vez (elimina ec_mul duplicado de verify_ecpp_step!)
            let q_jac = ec_mul(&p_jac, &k, &a_m, &ctx);
            if q_jac.inf {
                // Este ponto caiu no subgrupo de ordem | k; tenta proximo x
                continue;
            }
            let Ok((qx, qy)) = to_affine(&q_jac, &ctx) else {
                continue;
            };
            if !on_curve(&qx, &qy, &a, &b, n) {
                continue;
            }
            let q_aff_jac = JacPt::affine(ctx.to_mont(&qx), ctx.to_mont(&qy), &ctx);
            let full_q = ec_mul(&q_aff_jac, q, &a_m, &ctx);
            if !full_q.inf {
                // Twist errado: muda imediatamente para o proximo twist!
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

/// Procura ate `max_cands` passos ECPP validos para `n` em duas fases paralelas:
/// - Fase 1 (rapida): todos os discriminantes com triagem em lote ate 250.000 + Miller-Rabin.
/// - Fase 2 (fallback se Fase 1 vazia): Pollard p-1 (B1=1500) + Pollard rho adaptativo nos 64 melhores cofatores.
fn find_steps_parallel(
    n: &BigUint,
    threads: usize,
    batches: &[(u64, Vec<u64>)],
    max_cands: usize,
    allow_early_stop: bool,
) -> Vec<EcppStep> {
    let next_idx = &AtomicUsize::new(0);
    let hits_mutex: Mutex<Vec<(BigUint, BigUint, BigUint, usize)>> = Mutex::new(Vec::new());
    let fallbacks_mutex: Mutex<Vec<(BigUint, BigUint, BigUint, usize)>> = Mutex::new(Vec::new());
    let hits_out = &hits_mutex;
    let fb_out = &fallbacks_mutex;
    let n_threads = threads.max(1).min(HILBERT_TABLE.len());
    let found_strong = &AtomicBool::new(false);

    crate::platform::run_parallel(n_threads, |_| {
        let mut local_hits = Vec::new();
        let mut local_fb = Vec::new();
        loop {
            if allow_early_stop && found_strong.load(Ordering::Relaxed) {
                break;
            }
            let idx = next_idx.fetch_add(1, Ordering::Relaxed);
            if idx >= HILBERT_TABLE.len() {
                break;
            }
            let entry = &HILBERT_TABLE[idx];
            if jacobi_symbol(entry.d, n) != 1 {
                continue;
            }
            let Some((u, v)) = cornacchia(entry.d, n) else {
                continue;
            };
            for m in candidate_orders(n, entry.d, &u, &v) {
                if m.is_zero() {
                    continue;
                }
                let (k, q) = strip_small_batched(&m, batches);
                if !satisfies_ecpp_bound(&q, n) || k < BigUint::from_u64(2) {
                    continue;
                }
                if is_probable_prime_mr(&q) {
                    let big_drop = k.bit_len() >= 16;
                    local_hits.push((k, m, q, idx));
                    if big_drop && entry.deg <= 4 {
                        found_strong.store(true, Ordering::Relaxed);
                    }
                } else {
                    local_fb.push((k, m, q, idx));
                }
            }
        }
        if !local_hits.is_empty() {
            hits_out.lock().unwrap().extend(local_hits);
        }
        if !local_fb.is_empty() {
            fb_out.lock().unwrap().extend(local_fb);
        }
    });

    let mut hits = hits_mutex.into_inner().unwrap();

    // Fase 2: fallback com Pollard p-1 (B1=1500) + Pollard rho adaptativo nos 64 melhores cofatores
    if hits.is_empty() {
        let mut fbs = fallbacks_mutex.into_inner().unwrap();
        fbs.sort_by(|a, b| b.0.cmp_big(&a.0));
        fbs.truncate(64);
        let fb_ref = &fbs;
        let fb_idx = &AtomicUsize::new(0);
        let rho_found = &AtomicBool::new(false);
        let rho_hits_mutex: Mutex<Vec<(BigUint, BigUint, BigUint, usize)>> =
            Mutex::new(Vec::new());
        let rho_hits = &rho_hits_mutex;
        let nt = threads.max(1).min(fbs.len().max(1));
        let rho_iters = if n.bit_len() >= 768 { 12_000 } else { 8_000 };

        crate::platform::run_parallel(nt, |_| {
            let mut local = Vec::new();
            loop {
                if rho_found.load(Ordering::Relaxed) {
                    break;
                }
                let i = fb_idx.fetch_add(1, Ordering::Relaxed);
                if i >= fb_ref.len() {
                    break;
                }
                let (ref k, ref m, ref q_comp, idx) = fb_ref[i];
                let fac = pollard_pm1_quick(q_comp, 1500)
                    .or_else(|| pollard_rho_quick(q_comp, rho_iters));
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
                        rho_found.store(true, Ordering::Relaxed);
                    }
                }
            }
            if !local.is_empty() {
                rho_hits.lock().unwrap().extend(local);
            }
        });
        hits = rho_hits_mutex.into_inner().unwrap();
    }

    hits.sort_by(|a, b| {
        b.0.cmp_big(&a.0)
            .then_with(|| HILBERT_TABLE[a.3].deg.cmp(&HILBERT_TABLE[b.3].deg))
    });

    let mut out = Vec::new();
    for (_k, m, q, idx) in hits {
        if let Some(step) = find_valid_curve_step(n, &HILBERT_TABLE[idx], &m, &q) {
            out.push(step);
            if out.len() >= max_cands {
                break;
            }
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
    let cands = find_steps_parallel(cur, threads, batches, 3, true);
    for step in cands {
        let next_q = step.q.clone();
        steps.push(step);
        if let Some(base) = ecpp_downrun(&next_q, threads, batches, steps, max_depth) {
            return Some(base);
        }
        steps.pop();
    }
    // Retry exaustivo (sem early-stop) se a primeira varredura falhou em gerar downrun completo.
    let cands_full = find_steps_parallel(cur, threads, batches, 6, false);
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
    let Some(base_prime) = ecpp_downrun(n, threads, batches, &mut steps, 256) else {
        return EcppResult::Failed {
            details: format!(
                "Nenhum discriminante em h(D)<=8 ({} entradas) gerou ordem suave para N ({} bits).",
                HILBERT_TABLE.len(),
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
