//! Pilar B: Certificacao deterministica incondicional em aneis ciclotomicos via
//! Somas de Jacobi (APR-CL — Adleman-Pomerance-Rumely / Cohen-Lenstra, Alg. 9.1.28).
//!
//! Motor v3 (31 bits a 4.096 bits+):
//! - Scratchpad `CycScratch` reutilizavel (zero alocacoes no heap dentro do loop de exponenciacao!)
//! - Karatsuba em dois niveis (limbs `BigUint` + polinomios ciclotomicos universais `deg >= 5`)
//! - REDC subquadratico em bloco (`redc_wide_karatsuba` via levantamento de Newton-Hensel)
//! - Acumulacao preguicosa (Lazy Montgomery): 1 unico `redc_wide` por coeficiente de saida
//! - Exponenciacao em janela deslizante de 5 bits
//! - Escalonamento dinamico LPT (`AtomicUsize`, maiores graus primeiro)
//! - Passo 5 paralelo via Barrett (forma normal, zero `from_mont_into`) + CRT
//! - Telemetria exata por fase (`AprclTimings`: setup, jacobi, lp_extra, step5, total)

use crate::aks_cyclotomic::is_small_prime;
use crate::bigint::{mul_raw_limbs, sqr_raw_limbs, BarrettCtx, BigUint, MontCtx};
use std::cmp::Ordering as CmpOrdering;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use crate::platform::Timer;

/// Tabela de parametros euclidianos suaves `t` cobrindo ate >8.278 bits (`e(t)^2 > N`).
pub const T_TABLE: &[u64] = &[
    2, 6, 12, 24, 30, 60, 120, 180, 360, 720, 1260, 2520, 5040, 15120, 27720, 55440, 110880,
    166320, 277200, 360360, 720720, 1441440, 2162160, 4324320, 6126120, 7207200, 10810800,
    12252240, 18378360, 24504480, 36756720, 49008960, 73513440, 122522400, 147026880, 245044800,
];

#[inline]
pub fn ring_degree(p: u64, k: u32) -> usize {
    ((p - 1) as usize) * (p.pow(k - 1) as usize)
}

#[derive(Clone, Debug, Default)]
pub struct AprclTimings {
    pub setup_ms: f64,
    pub jacobi_ms: f64,
    pub lp_extra_ms: f64,
    pub step5_ms: f64,
    pub total_ms: f64,
}

#[derive(Clone, Debug)]
pub struct JacobiCheckRecord {
    pub p: u64,
    pub k: u32,
    pub q: u64,
    pub is_extra_lp: bool,
    pub root_h: Option<usize>,
    pub primitive: bool,
    pub u_neg_one: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct AprclCertData {
    pub n: BigUint,
    pub t: u64,
    pub e_bits: usize,
    pub checks: Vec<JacobiCheckRecord>,
    pub lp_satisfied: Vec<(u64, bool)>,
    pub trial_powers_checked: u64,
    pub timings: AprclTimings,
}

#[derive(Clone, Debug)]
pub enum AprclResult {
    Prime {
        details: String,
        cert: Option<AprclCertData>,
    },
    Composite {
        reason: &'static str,
        factor: Option<BigUint>,
        details: String,
    },
    Outside {
        details: String,
    },
}

fn divisors_of(n: u64) -> Vec<u64> {
    let mut small = Vec::new();
    let mut large = Vec::new();
    let mut d = 1u64;
    while d * d <= n {
        if n % d == 0 {
            small.push(d);
            if d != n / d {
                large.push(n / d);
            }
        }
        d += 1;
    }
    large.reverse();
    small.extend(large);
    small
}

pub fn prime_factors_u64(mut n: u64) -> Vec<(u64, u32)> {
    let mut out = Vec::new();
    let mut p = 2u64;
    while p * p <= n {
        if n % p == 0 {
            let mut k = 0u32;
            while n % p == 0 {
                n /= p;
                k += 1;
            }
            out.push((p, k));
        }
        p = if p == 2 { 3 } else { p + 2 };
    }
    if n > 1 {
        out.push((n, 1));
    }
    out
}

fn v_q(mut t: u64, q: u64) -> u32 {
    let mut c = 0u32;
    while t % q == 0 {
        t /= q;
        c += 1;
    }
    c
}

/// Calcula `e(t) = 2 * prod_{q primo, (q-1)|t} q^{v_q(t)+1}` e a lista de primos impares `q | e(t)`.
pub fn compute_e_and_primes(t: u64) -> (BigUint, Vec<u64>) {
    let mut e = BigUint::from_u64(2);
    let mut odd_qs = Vec::new();
    for d in divisors_of(t) {
        let q = d + 1;
        if is_small_prime(q) {
            let exp = v_q(t, q) + 1;
            e = e.mul(&BigUint::from_u64(q).pow_u32(exp));
            if q > 2 {
                odd_qs.push(q);
            }
        }
    }
    odd_qs.sort_unstable();
    (e, odd_qs)
}

fn estimate_t_cost(t: u64, odd_qs: &[u64], n_bits: f64) -> f64 {
    let mut deg_work = 0.0f64;
    for &q in odd_qs {
        for (p, k) in prime_factors_u64(q - 1) {
            let d = ring_degree(p, k) as f64;
            deg_work += d.powf(1.585);
        }
    }
    deg_work * n_bits + (t as f64) * 0.002
}

/// Selecao inteligente de `t`: dentre os candidatos com `e(t)^2 > N` e `t <= 4 * primeiro_valido`,
/// escolhe o de menor trabalho ciclotomico estimado (`sum(deg^1.585)`).
pub fn choose_t(n: &BigUint) -> Result<(u64, BigUint, Vec<u64>), String> {
    let n_bits = n.bit_len() as f64;
    let mut first_t: Option<u64> = None;
    let mut best: Option<(f64, u64, BigUint, Vec<u64>)> = None;
    for &t in T_TABLE {
        if let Some(ft) = first_t {
            if t > ft.saturating_mul(4) {
                break;
            }
        }
        let (e, odd_qs) = compute_e_and_primes(t);
        if e.sqr() > *n {
            if first_t.is_none() {
                first_t = Some(t);
            }
            let cost = estimate_t_cost(t, &odd_qs, n_bits);
            if best.as_ref().is_none_or(|(bc, _, _, _)| cost < *bc) {
                best = Some((cost, t, e, odd_qs));
            }
        }
    }
    match best {
        Some((_, t, e, odd_qs)) => Ok((t, e, odd_qs)),
        None => Err(format!(
            "N ({} bits) excede o limite da tabela T_TABLE atual.",
            n.bit_len()
        )),
    }
}

fn smallest_primitive_root(q: u64) -> u64 {
    let phi = q - 1;
    let facs = prime_factors_u64(phi);
    for g in 2..q {
        let mut ok = true;
        for &(p, _) in &facs {
            if mod_pow_u64(g, phi / p, q) == 1 {
                ok = false;
                break;
            }
        }
        if ok {
            return g;
        }
    }
    unreachable!("Todo primo impar tem raiz primitiva");
}

fn mod_pow_u64(mut base: u64, mut exp: u64, m: u64) -> u64 {
    let mut res = 1u64;
    base %= m;
    while exp > 0 {
        if (exp & 1) == 1 {
            res = ((res as u128) * (base as u128) % (m as u128)) as u64;
        }
        exp >>= 1;
        if exp > 0 {
            base = ((base as u128) * (base as u128) % (m as u128)) as u64;
        }
    }
    res
}

fn mod_inv_u64(a: u64, m: u64) -> u64 {
    let mut t: i128 = 0;
    let mut newt: i128 = 1;
    let mut r: i128 = m as i128;
    let mut newr: i128 = (a % m) as i128;
    while newr != 0 {
        let q = r / newr;
        let nt = t - q * newt;
        t = newt;
        newt = nt;
        let nr = r - q * newr;
        r = newr;
        newr = nr;
    }
    assert_eq!(r, 1);
    if t < 0 {
        t += m as i128;
    }
    t as u64
}

/// Tabela `f[x]` tal que `1 - g^x ≡ g^{f[x]} (mod q)` para `1 <= x <= q-2`.
fn build_f_table(q: u64) -> Vec<u64> {
    let g = smallest_primitive_root(q);
    let mut log_tbl = vec![0u64; q as usize];
    let mut pow_tbl = vec![0u64; (q - 1) as usize];
    let mut cur = 1u64;
    for x in 0..(q - 1) {
        pow_tbl[x as usize] = cur;
        log_tbl[cur as usize] = x;
        cur = (cur * g) % q;
    }
    let mut f = vec![0u64; (q - 1) as usize];
    for x in 1..(q - 1) {
        let gx = pow_tbl[x as usize];
        let val = (q + 1 - gx) % q;
        f[x as usize] = log_tbl[val as usize];
    }
    f
}

/// Arena de trabalho reutilizavel por anel/thread — ZERO alocacoes no heap dentro
/// de `poly_mul_wide`, `poly_sqr_wide`, `reduce_wide_cyclotomic` e `pow_big`!
struct CycScratch {
    wide_prod: Vec<u64>,
    mod_m: Vec<u64>,
    raw_buf: Vec<u64>,
    two_a: Vec<u64>,
    red_acc: Vec<u64>,
    arena: Vec<u64>,
    res_a: Vec<u64>,
    res_b: Vec<u64>,
}

fn karatsuba_arena_need(n: usize, kl: usize) -> usize {
    if n <= 4 {
        return 0;
    }
    let lo = n / 2;
    let hi = n - lo;
    let wl = 2 * kl;
    let here = 2 * lo * wl + 2 * hi * wl + 2 * hi * wl + hi * kl + hi * kl;
    here + karatsuba_arena_need(hi, kl)
}

impl CycScratch {
    fn new(deg: usize, m: usize, kl: usize) -> Self {
        let wl = 2 * kl;
        let arena_len = karatsuba_arena_need(deg, kl) + 64;
        Self {
            wide_prod: vec![0u64; 2 * deg * wl],
            mod_m: vec![0u64; m * wl],
            raw_buf: vec![0u64; wl],
            two_a: vec![0u64; kl],
            red_acc: vec![0u64; wl],
            arena: vec![0u64; arena_len],
            res_a: vec![0u64; deg * kl],
            res_b: vec![0u64; deg * kl],
        }
    }
}

/// Aritmetica plana com Karatsuba universal + Lazy Montgomery + `CycScratch` zero-alloc
/// no anel ciclotomico `Z_N[zeta_{p^k}] = Z_N[X] / (Phi_{p^k}(X))`.
#[derive(Clone)]
struct CycRing<'a> {
    ctx: &'a MontCtx,
    p: u64,
    m: usize,   // p^k
    s: usize,   // p^{k-1}
    deg: usize, // (p - 1) * s
    kl: usize,  // limbs de N
    wl: usize,  // 2 * kl
}

impl<'a> CycRing<'a> {
    fn new(ctx: &'a MontCtx, p: u64, k: u32) -> Self {
        let s = p.pow(k - 1) as usize;
        let m = s * (p as usize);
        let deg = ((p - 1) as usize) * s;
        Self {
            ctx,
            p,
            m,
            s,
            deg,
            kl: ctx.k,
            wl: 2 * ctx.k,
        }
    }

    #[inline]
    fn scratch(&self) -> CycScratch {
        CycScratch::new(self.deg, self.m, self.kl)
    }

    #[inline]
    fn zero(&self) -> Vec<u64> {
        vec![0u64; self.deg * self.kl]
    }

    #[inline]
    fn one(&self) -> Vec<u64> {
        let mut v = self.zero();
        v[..self.kl].copy_from_slice(&self.ctx.one);
        v
    }

    /// Soma `c * zeta_m^exp` (com `c` em Montgomery) em `out`, reduzindo mod `Phi_{p^k}`.
    fn add_zeta_pow(&self, out: &mut [u64], exp: usize, c: &[u64]) {
        let kl = self.kl;
        let e = exp % self.m;
        if e < self.deg {
            self.ctx.add_in_place(&mut out[e * kl..(e + 1) * kl], c);
        } else {
            let rem = e - self.deg;
            let neg_c = self.ctx.neg(c);
            for j in 0..((self.p - 1) as usize) {
                let idx = rem + j * self.s;
                self.ctx.add_in_place(&mut out[idx * kl..(idx + 1) * kl], &neg_c);
            }
        }
    }

    /// Produto polinomial largo sem nenhuma alocacao usando arena bump `arena`.
    fn poly_mul_wide(
        &self,
        a: &[u64],
        b: &[u64],
        n: usize,
        out_wide: &mut [u64],
        raw_buf: &mut [u64],
        arena: &mut [u64],
    ) {
        let kl = self.kl;
        let wl = self.wl;
        out_wide[..2 * n * wl].fill(0);

        if n <= 4 {
            for i in 0..n {
                let ai = &a[i * kl..(i + 1) * kl];
                if MontCtx::is_zero_limbs(ai) {
                    continue;
                }
                for j in 0..n {
                    let bj = &b[j * kl..(j + 1) * kl];
                    if MontCtx::is_zero_limbs(bj) {
                        continue;
                    }
                    mul_raw_limbs(ai, bj, raw_buf);
                    let dst = (i + j) * wl;
                    self.ctx.add_wide_in_place(&mut out_wide[dst..dst + wl], raw_buf);
                }
            }
            return;
        }

        let lo = n / 2;
        let hi = n - lo;
        let u_len = 2 * lo * wl;
        let v_len = 2 * hi * wl;
        let w_len = 2 * hi * wl;
        let s_len = hi * kl;

        let (u, rest) = arena.split_at_mut(u_len);
        let (v, rest) = rest.split_at_mut(v_len);
        let (w, rest) = rest.split_at_mut(w_len);
        let (sa, rest) = rest.split_at_mut(s_len);
        let (sb, child_arena) = rest.split_at_mut(s_len);

        let a_lo = &a[..lo * kl];
        let a_hi = &a[lo * kl..n * kl];
        let b_lo = &b[..lo * kl];
        let b_hi = &b[lo * kl..n * kl];

        for i in 0..lo {
            let off = i * kl;
            sa[off..off + kl].copy_from_slice(&a_lo[off..off + kl]);
            self.ctx.add_in_place(&mut sa[off..off + kl], &a_hi[off..off + kl]);
            sb[off..off + kl].copy_from_slice(&b_lo[off..off + kl]);
            self.ctx.add_in_place(&mut sb[off..off + kl], &b_hi[off..off + kl]);
        }
        if hi > lo {
            let off = lo * kl;
            sa[off..off + kl].copy_from_slice(&a_hi[off..off + kl]);
            sb[off..off + kl].copy_from_slice(&b_hi[off..off + kl]);
        }

        self.poly_mul_wide(a_lo, b_lo, lo, u, raw_buf, child_arena);
        self.poly_mul_wide(a_hi, b_hi, hi, v, raw_buf, child_arena);
        self.poly_mul_wide(sa, sb, hi, w, raw_buf, child_arena);

        for i in 0..(2 * lo) {
            let off = i * wl;
            self.ctx.sub_wide_in_place(&mut w[off..off + wl], &u[off..off + wl]);
        }
        for i in 0..(2 * hi) {
            let off = i * wl;
            self.ctx.sub_wide_in_place(&mut w[off..off + wl], &v[off..off + wl]);
        }

        out_wide[..u_len].copy_from_slice(u);
        for i in 0..(2 * hi) {
            let src = i * wl;
            let dst_v = (2 * lo + i) * wl;
            self.ctx
                .add_wide_in_place(&mut out_wide[dst_v..dst_v + wl], &v[src..src + wl]);
            let dst_w = (lo + i) * wl;
            self.ctx
                .add_wide_in_place(&mut out_wide[dst_w..dst_w + wl], &w[src..src + wl]);
        }
    }

    /// Quadratura polinomial larga sem nenhuma alocacao usando arena bump `arena`.
    fn poly_sqr_wide(
        &self,
        a: &[u64],
        n: usize,
        out_wide: &mut [u64],
        raw_buf: &mut [u64],
        two_a: &mut [u64],
        arena: &mut [u64],
    ) {
        let kl = self.kl;
        let wl = self.wl;
        out_wide[..2 * n * wl].fill(0);

        if n <= 4 {
            for i in 0..n {
                let ai = &a[i * kl..(i + 1) * kl];
                if MontCtx::is_zero_limbs(ai) {
                    continue;
                }
                sqr_raw_limbs(ai, raw_buf);
                let d_off = (2 * i) * wl;
                self.ctx.add_wide_in_place(&mut out_wide[d_off..d_off + wl], raw_buf);
                two_a.copy_from_slice(ai);
                self.ctx.add_in_place(two_a, ai);
                for j in (i + 1)..n {
                    let aj = &a[j * kl..(j + 1) * kl];
                    if MontCtx::is_zero_limbs(aj) {
                        continue;
                    }
                    mul_raw_limbs(two_a, aj, raw_buf);
                    let off = (i + j) * wl;
                    self.ctx.add_wide_in_place(&mut out_wide[off..off + wl], raw_buf);
                }
            }
            return;
        }

        let lo = n / 2;
        let hi = n - lo;
        let u_len = 2 * lo * wl;
        let v_len = 2 * hi * wl;
        let w_len = 2 * hi * wl;
        let s_len = hi * kl;

        let (u, rest) = arena.split_at_mut(u_len);
        let (v, rest) = rest.split_at_mut(v_len);
        let (w, rest) = rest.split_at_mut(w_len);
        let (sa, child_arena) = rest.split_at_mut(s_len);

        let a_lo = &a[..lo * kl];
        let a_hi = &a[lo * kl..n * kl];

        for i in 0..lo {
            let off = i * kl;
            sa[off..off + kl].copy_from_slice(&a_lo[off..off + kl]);
            self.ctx.add_in_place(&mut sa[off..off + kl], &a_hi[off..off + kl]);
        }
        if hi > lo {
            let off = lo * kl;
            sa[off..off + kl].copy_from_slice(&a_hi[off..off + kl]);
        }

        self.poly_sqr_wide(a_lo, lo, u, raw_buf, two_a, child_arena);
        self.poly_sqr_wide(a_hi, hi, v, raw_buf, two_a, child_arena);
        self.poly_sqr_wide(sa, hi, w, raw_buf, two_a, child_arena);

        for i in 0..(2 * lo) {
            let off = i * wl;
            self.ctx.sub_wide_in_place(&mut w[off..off + wl], &u[off..off + wl]);
        }
        for i in 0..(2 * hi) {
            let off = i * wl;
            self.ctx.sub_wide_in_place(&mut w[off..off + wl], &v[off..off + wl]);
        }

        out_wide[..u_len].copy_from_slice(u);
        for i in 0..(2 * hi) {
            let src = i * wl;
            let dst_v = (2 * lo + i) * wl;
            self.ctx
                .add_wide_in_place(&mut out_wide[dst_v..dst_v + wl], &v[src..src + wl]);
            let dst_w = (lo + i) * wl;
            self.ctx
                .add_wide_in_place(&mut out_wide[dst_w..dst_w + wl], &w[src..src + wl]);
        }
    }

    /// Reducao ciclotomica larga zero-alloc usando apenas `deg` chamadas a `redc_wide`.
    fn reduce_wide_fields(
        &self,
        wide_prod: &[u64],
        mod_m: &mut [u64],
        red_acc: &mut [u64],
        out: &mut [u64],
    ) {
        let kl = self.kl;
        let wl = self.wl;
        let deg = self.deg;

        if self.p == 2 {
            for i in 0..deg {
                let lo = i * wl;
                let hi = (deg + i) * wl;
                red_acc.copy_from_slice(&wide_prod[lo..lo + wl]);
                self.ctx
                    .sub_wide_in_place(red_acc, &wide_prod[hi..hi + wl]);
                self.ctx.redc_wide(red_acc, &mut out[i * kl..(i + 1) * kl]);
            }
            return;
        }

        mod_m.fill(0);
        let limit = 2 * deg;
        for i in 0..limit {
            let src = i * wl;
            let idx = if i >= self.m { i - self.m } else { i };
            let dst = idx * wl;
            self.ctx
                .add_wide_in_place(&mut mod_m[dst..dst + wl], &wide_prod[src..src + wl]);
        }
        for rem in 0..self.s {
            let hi = (deg + rem) * wl;
            red_acc.copy_from_slice(&mod_m[hi..hi + wl]);
            if red_acc.iter().all(|&x| x == 0) {
                continue;
            }
            for j in 0..((self.p - 1) as usize) {
                let idx = rem + j * self.s;
                let dst = idx * wl;
                self.ctx
                    .sub_wide_in_place(&mut mod_m[dst..dst + wl], red_acc);
            }
        }
        for i in 0..deg {
            let src = i * wl;
            self.ctx
                .redc_wide(&mod_m[src..src + wl], &mut out[i * kl..(i + 1) * kl]);
        }
    }

    #[inline]
    fn reduce_wide_into(&self, sc: &mut CycScratch, out: &mut [u64]) {
        self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, out);
    }

    #[inline]
    fn mul_into(&self, a: &[u64], b: &[u64], sc: &mut CycScratch, out: &mut [u64]) {
        self.poly_mul_wide(a, b, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.arena);
        self.reduce_wide_into(sc, out);
    }

    #[inline]
    fn sqr_into(&self, a: &[u64], sc: &mut CycScratch, out: &mut [u64]) {
        self.poly_sqr_wide(
            a,
            self.deg,
            &mut sc.wide_prod,
            &mut sc.raw_buf,
            &mut sc.two_a,
            &mut sc.arena,
        );
        self.reduce_wide_into(sc, out);
    }

    #[inline]
    fn mul(&self, a: &[u64], b: &[u64], sc: &mut CycScratch) -> Vec<u64> {
        let mut out = vec![0u64; self.deg * self.kl];
        self.mul_into(a, b, sc, &mut out);
        out
    }

    #[inline]
    fn sqr(&self, a: &[u64], sc: &mut CycScratch) -> Vec<u64> {
        let mut out = vec![0u64; self.deg * self.kl];
        self.sqr_into(a, sc, &mut out);
        out
    }

    #[cfg(test)]
    fn mul_schoolbook(&self, a: &[u64], b: &[u64]) -> Vec<u64> {
        let kl = self.kl;
        let mut tmp = vec![0u64; self.m * kl];
        let mut prod = vec![0u64; kl];
        for i in 0..self.deg {
            let ai = &a[i * kl..(i + 1) * kl];
            if MontCtx::is_zero_limbs(ai) {
                continue;
            }
            for j in 0..self.deg {
                let bj = &b[j * kl..(j + 1) * kl];
                if MontCtx::is_zero_limbs(bj) {
                    continue;
                }
                let mut idx = i + j;
                if idx >= self.m {
                    idx -= self.m;
                }
                self.ctx.mul_into(ai, bj, &mut prod);
                self.ctx.add_in_place(&mut tmp[idx * kl..(idx + 1) * kl], &prod);
            }
        }
        let mut out = tmp[..self.deg * kl].to_vec();
        for rem in 0..self.s {
            let val = &tmp[(self.deg + rem) * kl..(self.deg + rem + 1) * kl];
            if MontCtx::is_zero_limbs(val) {
                continue;
            }
            let neg_v = self.ctx.neg(val);
            for j in 0..((self.p - 1) as usize) {
                let idx = rem + j * self.s;
                self.ctx.add_in_place(&mut out[idx * kl..(idx + 1) * kl], &neg_v);
            }
        }
        out
    }

    fn pow_u64(&self, base: &[u64], mut exp: u64, sc: &mut CycScratch) -> Vec<u64> {
        let mut res = self.one();
        let mut b = base.to_vec();
        let mut tmp = self.zero();
        while exp > 0 {
            if (exp & 1) == 1 {
                self.mul_into(&res, &b, sc, &mut tmp);
                std::mem::swap(&mut res, &mut tmp);
            }
            exp >>= 1;
            if exp > 0 {
                self.sqr_into(&b, sc, &mut tmp);
                std::mem::swap(&mut b, &mut tmp);
            }
        }
        res
    }

    /// Exponenciacao em janela deslizante de 5 bits com buffer duplo (ZERO alocacoes no loop!).
    fn pow_big(&self, base: &[u64], exp: &BigUint, sc: &mut CycScratch) -> Vec<u64> {
        let bits = exp.bit_len();
        if bits == 0 {
            return self.one();
        }
        if bits < 64 {
            sc.res_a.fill(0);
            sc.res_a[..self.kl].copy_from_slice(&self.ctx.one);
            let mut a_is_cur = true;
            for i in (0..bits).rev() {
                if a_is_cur {
                    self.poly_sqr_wide(&sc.res_a, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.two_a, &mut sc.arena);
                    self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_b);
                } else {
                    self.poly_sqr_wide(&sc.res_b, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.two_a, &mut sc.arena);
                    self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_a);
                }
                a_is_cur = !a_is_cur;
                if exp.get_bit(i) {
                    if a_is_cur {
                        self.poly_mul_wide(&sc.res_a, base, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.arena);
                        self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_b);
                    } else {
                        self.poly_mul_wide(&sc.res_b, base, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.arena);
                        self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_a);
                    }
                    a_is_cur = !a_is_cur;
                }
            }
            return if a_is_cur {
                sc.res_a.clone()
            } else {
                sc.res_b.clone()
            };
        }

        // Precomputa base^2 e 16 potencias impares base^{2j+1} (j = 0..16)
        let base2 = self.sqr(base, sc);
        let mut odd: Vec<Vec<u64>> = Vec::with_capacity(16);
        odd.push(base.to_vec());
        for j in 1..16 {
            let next = self.mul(&odd[j - 1], &base2, sc);
            odd.push(next);
        }

        let mut a_is_cur = true;
        let mut started = false;
        let mut i = bits as isize - 1;
        while i >= 0 {
            if !exp.get_bit(i as usize) {
                if started {
                    if a_is_cur {
                        self.poly_sqr_wide(&sc.res_a, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.two_a, &mut sc.arena);
                        self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_b);
                    } else {
                        self.poly_sqr_wide(&sc.res_b, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.two_a, &mut sc.arena);
                        self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_a);
                    }
                    a_is_cur = !a_is_cur;
                }
                i -= 1;
                continue;
            }
            let mut l = (i - 4).max(0);
            while !exp.get_bit(l as usize) {
                l += 1;
            }
            let win_len = (i - l + 1) as usize;
            let mut val = 0usize;
            for pos in (l..=i).rev() {
                val = (val << 1) | usize::from(exp.get_bit(pos as usize));
            }
            if started {
                for _ in 0..win_len {
                    if a_is_cur {
                        self.poly_sqr_wide(&sc.res_a, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.two_a, &mut sc.arena);
                        self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_b);
                    } else {
                        self.poly_sqr_wide(&sc.res_b, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.two_a, &mut sc.arena);
                        self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_a);
                    }
                    a_is_cur = !a_is_cur;
                }
                let tbl = &odd[val / 2];
                if a_is_cur {
                    self.poly_mul_wide(&sc.res_a, tbl, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.arena);
                    self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_b);
                } else {
                    self.poly_mul_wide(&sc.res_b, tbl, self.deg, &mut sc.wide_prod, &mut sc.raw_buf, &mut sc.arena);
                    self.reduce_wide_fields(&sc.wide_prod, &mut sc.mod_m, &mut sc.red_acc, &mut sc.res_a);
                }
                a_is_cur = !a_is_cur;
            } else {
                sc.res_a.copy_from_slice(&odd[val / 2]);
                a_is_cur = true;
                started = true;
            }
            i = l - 1;
        }
        if a_is_cur {
            sc.res_a.clone()
        } else {
            sc.res_b.clone()
        }
    }

    /// Automorfismo `sigma_x^{-1}` que envia `zeta_m -> zeta_m^{x^{-1} mod m}`.
    fn sigma_inv(&self, a: &[u64], x: u64) -> Vec<u64> {
        let kl = self.kl;
        let x_inv = mod_inv_u64(x, self.m as u64) as usize;
        let mut out = self.zero();
        for i in 0..self.deg {
            let ci = &a[i * kl..(i + 1) * kl];
            if MontCtx::is_zero_limbs(ci) {
                continue;
            }
            let e = (i * x_inv) % self.m;
            self.add_zeta_pow(&mut out, e, ci);
        }
        out
    }

    /// Verifica se `elem == zeta_m^h (mod N)` para algum `h in 0..m`.
    fn detect_root_of_unity(&self, elem: &[u64]) -> Option<usize> {
        let kl = self.kl;
        let neg_one = self.ctx.neg(&self.ctx.one);
        let mut nz_count = 0usize;
        let mut nz_idx = 0usize;
        for i in 0..self.deg {
            let ci = &elem[i * kl..(i + 1) * kl];
            if !MontCtx::is_zero_limbs(ci) {
                nz_count += 1;
                nz_idx = i;
            }
        }
        if nz_count == 1 && elem[nz_idx * kl..(nz_idx + 1) * kl] == self.ctx.one[..] {
            return Some(nz_idx);
        }
        for rem in 0..self.s {
            if elem[rem * kl..(rem + 1) * kl] != neg_one[..] {
                continue;
            }
            let mut ok = true;
            for i in 0..self.deg {
                let ci = &elem[i * kl..(i + 1) * kl];
                let is_hit = (i >= rem) && ((i - rem) % self.s == 0);
                if is_hit {
                    if ci != &neg_one[..] {
                        ok = false;
                        break;
                    }
                } else if !MontCtx::is_zero_limbs(ci) {
                    ok = false;
                    break;
                }
            }
            if ok {
                return Some(self.deg + rem);
            }
        }
        None
    }
}

/// Constroi a soma de Jacobi `J(chi^a, chi^b) = sum_{x=1}^{q-2} zeta_m^{a*x + b*f(x)}` em `Z_N[zeta_m]`.
fn build_jacobi_sum(ring: &CycRing<'_>, q: u64, f: &[u64], a: u64, b: u64) -> Vec<u64> {
    let m = ring.m;
    let mut counts = vec![0i64; m];
    for x in 1..(q - 1) {
        let exp = ((a * x + b * f[x as usize]) % (m as u64)) as usize;
        counts[exp] += 1;
    }
    let mut out = ring.zero();
    for (exp, &cnt) in counts.iter().enumerate() {
        if cnt != 0 {
            let cm = ring.ctx.to_mont_i64(cnt);
            ring.add_zeta_pow(&mut out, exp, &cm);
        }
    }
    out
}

/// Verifica um unico par `(p^k || q - 1, q)` segundo Cohen Alg. 9.1.28.
pub fn run_jacobi_check(
    n: &BigUint,
    ctx: &MontCtx,
    p: u64,
    k: u32,
    q: u64,
    is_extra_lp: bool,
) -> Result<JacobiCheckRecord, AprclResult> {
    let n_mod_q = n.rem_u64(q);
    if n_mod_q == 0 {
        return Err(AprclResult::Composite {
            reason: "divisor_q",
            factor: Some(BigUint::from_u64(q)),
            details: format!("q={} divide N.", q),
        });
    }

    // Caso especial p = 2, k = 1 (q ≡ 3 mod 4)
    if p == 2 && k == 1 {
        let n_minus_1_half = n.sub_u64(1).unwrap().shr(1);
        let q_m = ctx.to_mont_u64(q);
        let u = ctx.from_mont(&ctx.pow_big(&q_m, &n_minus_1_half));
        let n_minus_1 = n.sub_u64(1).unwrap();
        let is_one = u.is_one();
        let is_neg_one = u == n_minus_1;
        if !is_one && !is_neg_one {
            let g = BigUint::gcd(&u.sub_u64(1).unwrap_or_else(BigUint::zero), n);
            let factor = if g > BigUint::one() && g < *n { Some(g) } else { None };
            return Err(AprclResult::Composite {
                reason: "euler_p2_k1",
                factor,
                details: format!("q={}^((N-1)/2) mod N = {} (nao pertence a {{1, -1}}).", q, u),
            });
        }
        let n_mod4 = n.limbs[0] & 3;
        let prim = is_neg_one && n_mod4 == 1;
        return Ok(JacobiCheckRecord {
            p,
            k,
            q,
            is_extra_lp,
            root_h: None,
            primitive: prim,
            u_neg_one: Some(is_neg_one),
        });
    }

    let f = build_f_table(q);
    let m = p.pow(k);
    let m_big = BigUint::from_u64(m);
    let (q_big, r_big) = n.div_rem(&m_big);
    let r = r_big.to_u64().unwrap();

    // Caso p impar
    if p > 2 {
        let ring = CycRing::new(ctx, p, k);
        let mut sc = ring.scratch();
        let j = build_jacobi_sum(&ring, q, &f, 1, 1);

        let mut s0 = ring.one();
        let mut sr = ring.one();
        let mut tmp = ring.zero();
        for x in 1..m {
            if x % p == 0 {
                continue;
            }
            let jx = ring.sigma_inv(&j, x);
            let p_x = ring.pow_u64(&jx, x, &mut sc);
            ring.mul_into(&s0, &p_x, &mut sc, &mut tmp);
            std::mem::swap(&mut s0, &mut tmp);
            let a_rx = (r * x) / m;
            if a_rx > 0 {
                let p_rx = ring.pow_u64(&jx, a_rx, &mut sc);
                ring.mul_into(&sr, &p_rx, &mut sc, &mut tmp);
                std::mem::swap(&mut sr, &mut tmp);
            }
        }
        let s0_pow = ring.pow_big(&s0, &q_big, &mut sc);
        let s1 = ring.mul(&s0_pow, &sr, &mut sc);
        let h = ring.detect_root_of_unity(&s1).ok_or_else(|| AprclResult::Composite {
            reason: "jacobi_p_impar",
            factor: None,
            details: format!(
                "Soma de Jacobi falhou em (p={}, k={}, q={}): s1 nao eh raiz {}-esima da unidade mod N.",
                p, k, q, m
            ),
        })?;
        let prim = (h as u64) % p != 0;
        return Ok(JacobiCheckRecord {
            p,
            k,
            q,
            is_extra_lp,
            root_h: Some(h),
            primitive: prim,
            u_neg_one: None,
        });
    }

    // Caso p = 2, k = 2 (q ≡ 5 mod 8), anel Z_N[i]
    if k == 2 {
        let ring = CycRing::new(ctx, 2, 2);
        let mut sc = ring.scratch();
        let j = build_jacobi_sum(&ring, q, &f, 1, 1);
        let j2 = ring.sqr(&j, &mut sc);
        let q_m = ctx.to_mont_u64(q);
        let kl = ctx.k;
        let mut s0 = j2.clone();
        let mut tmp = vec![0u64; kl];
        for i in 0..ring.deg {
            let off = i * kl;
            ctx.mul_into(&s0[off..off + kl], &q_m, &mut tmp);
            s0[off..off + kl].copy_from_slice(&tmp);
        }
        let s0_pow = ring.pow_big(&s0, &q_big, &mut sc);
        let s1 = if r == 1 {
            s0_pow
        } else {
            ring.mul(&s0_pow, &j2, &mut sc)
        };
        let h = ring.detect_root_of_unity(&s1).ok_or_else(|| AprclResult::Composite {
            reason: "jacobi_p2_k2",
            factor: None,
            details: format!(
                "Soma de Jacobi em Z_N[i] falhou para (p=2, k=2, q={}): s1 nao eh {{1,i,-1,-i}}.",
                q
            ),
        })?;
        let n_minus_1_half = n.sub_u64(1).unwrap().shr(1);
        let u = ctx.from_mont(&ctx.pow_big(&q_m, &n_minus_1_half));
        let n_minus_1 = n.sub_u64(1).unwrap();
        let is_one = u.is_one();
        let is_neg_one = u == n_minus_1;
        if !is_one && !is_neg_one {
            let g = BigUint::gcd(&u.sub_u64(1).unwrap_or_else(BigUint::zero), n);
            let factor = if g > BigUint::one() && g < *n { Some(g) } else { None };
            return Err(AprclResult::Composite {
                reason: "euler_p2_k2",
                factor,
                details: format!("q={}^((N-1)/2) mod N = {} (nao pertence a {{1, -1}}).", q, u),
            });
        }
        let prim = (h == 1 || h == 3) && is_neg_one;
        return Ok(JacobiCheckRecord {
            p,
            k,
            q,
            is_extra_lp,
            root_h: Some(h),
            primitive: prim,
            u_neg_one: Some(is_neg_one),
        });
    }

    // Caso p = 2, k >= 3 (8 | q - 1), anel Z_N[zeta_{2^k}]
    let ring = CycRing::new(ctx, 2, k);
    let mut sc = ring.scratch();
    let j = build_jacobi_sum(&ring, q, &f, 1, 1);

    let mut s0 = ring.one();
    let mut sr = ring.one();
    let mut tmp = ring.zero();
    for x in (1..m).step_by(2) {
        let jx = ring.sigma_inv(&j, x);
        let p_x = ring.pow_u64(&jx, x, &mut sc);
        ring.mul_into(&s0, &p_x, &mut sc, &mut tmp);
        std::mem::swap(&mut s0, &mut tmp);
        let a_rx = (r * x) / m;
        if a_rx > 0 {
            let p_rx = ring.pow_u64(&jx, a_rx, &mut sc);
            ring.mul_into(&sr, &p_rx, &mut sc, &mut tmp);
            std::mem::swap(&mut sr, &mut tmp);
        }
    }
    let s0_pow = ring.pow_big(&s0, &q_big, &mut sc);
    let s1 = ring.mul(&s0_pow, &sr, &mut sc);
    let h = ring.detect_root_of_unity(&s1).ok_or_else(|| AprclResult::Composite {
        reason: "jacobi_p2_kge3",
        factor: None,
        details: format!(
            "Soma de Jacobi em Z_N[zeta_{}] falhou para (p=2, k={}, q={}).",
            m, k, q
        ),
    })?;

    // Verificacao complementar j2(q) = J(psi, psi^3) em Z_N[zeta_8] (Cohen Alg. 9.1.28)
    let ring8 = CycRing::new(ctx, 2, 3);
    let mut sc8 = ring8.scratch();
    let j2_8 = build_jacobi_sum(&ring8, q, &f, 1, 3);
    let j2_pow = ring8.pow_big(&j2_8, n, &mut sc8);
    let n_mod8 = n.limbs[0] & 7;
    let expected_j2 = if n_mod8 == 1 || n_mod8 == 3 {
        j2_8
    } else {
        ring8.sigma_inv(&j2_8, 7)
    };
    if j2_pow != expected_j2 {
        return Err(AprclResult::Composite {
            reason: "jacobi_j2_sqrt_neg2",
            factor: None,
            details: format!(
                "Teste J(psi, psi^3) em Z_N[zeta_8] falhou para (p=2, k={}, q={}, N mod 8={}).",
                k, q, n_mod8
            ),
        });
    }

    let q_m = ctx.to_mont_u64(q);
    let n_minus_1_half = n.sub_u64(1).unwrap().shr(1);
    let u = ctx.from_mont(&ctx.pow_big(&q_m, &n_minus_1_half));
    let n_minus_1 = n.sub_u64(1).unwrap();
    let is_one = u.is_one();
    let is_neg_one = u == n_minus_1;
    if !is_one && !is_neg_one {
        let g = BigUint::gcd(&u.sub_u64(1).unwrap_or_else(BigUint::zero), n);
        let factor = if g > BigUint::one() && g < *n { Some(g) } else { None };
        return Err(AprclResult::Composite {
            reason: "euler_p2_kge3",
            factor,
            details: format!("q={}^((N-1)/2) mod N = {} (nao pertence a {{1, -1}}).", q, u),
        });
    }

    let prim = (h & 1) == 1 && is_neg_one;
    Ok(JacobiCheckRecord {
        p,
        k,
        q,
        is_extra_lp,
        root_h: Some(h),
        primitive: prim,
        u_neg_one: Some(is_neg_one),
    })
}

/// Verifica um intervalo `[start_i, end_i)` das potencias `r_i = N^i mod e(t)` (Passo 5 do APR-CL)
/// via Barrett em forma normal + CRT (`e(t) = 2^s * e_odd`).
/// Quando `report_prog == true`, emite `platform::report_progress` a cada `4096` passos.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn verify_trial_powers_range(
    n: &BigUint,
    t: u64,
    e: &BigUint,
    start_i: u64,
    end_i: u64,
    report_prog: bool,
) -> Option<(u64, BigUint)> {
    let lo = start_i.max(1);
    let hi = end_i.min(t);
    if lo >= hi {
        return None;
    }
    let mut s = 0usize;
    for &limb in &e.limbs {
        if limb == 0 {
            s += 64;
        } else {
            s += limb.trailing_zeros() as usize;
            break;
        }
    }
    if s == 0 || s >= 63 {
        let mut r_i = n.mod_pow(&BigUint::from_u64(lo), e);
        let n_mod_e = n.rem(e);
        let total = (hi - lo).min(u32::MAX as u64) as u32;
        for (offset, i) in (lo..hi).enumerate() {
            if r_i.is_one() {
                break;
            }
            if r_i < *n && n.rem(&r_i).is_zero() {
                if report_prog {
                    crate::platform::report_progress((offset + 1) as u32, total);
                }
                return Some((i, r_i));
            }
            if report_prog && ((offset + 1) & 4095) == 0 {
                crate::platform::report_progress((offset + 1) as u32, total);
            }
            r_i = r_i.mul(&n_mod_e).rem(e);
        }
        if report_prog {
            crate::platform::report_progress(total, total);
        }
        return None;
    }
    let e_odd = e.shr(s);
    if e_odd.is_one() {
        return None;
    }
    let mask: u64 = (1u64 << s) - 1;
    let e_odd_inv_2s = mod_inv_u64(e_odd.rem_u64(1u64 << s), 1u64 << s);
    let sqrt_n = n.isqrt();
    let bctx = BarrettCtx::new(&e_odd);
    let n_mod_eodd = n.rem(&e_odd);
    let mut n_odd_arr = vec![0u64; bctx.k];
    n_odd_arr[..n_mod_eodd.limbs.len()].copy_from_slice(&n_mod_eodd.limbs);
    let n_2s = n.limbs.first().copied().unwrap_or(0) & mask;

    let mut cur_odd = bctx.pow_u64(&n_mod_eodd, lo);
    let mut cur_2s = mod_pow_u64(n_2s, lo, 1u64 << s);
    let mut next_odd = vec![0u64; bctx.k];
    let total = (hi - lo).min(u32::MAX as u64) as u32;

    for (offset, i) in (lo..hi).enumerate() {
        if MontCtx::cmp_slice_with_big(&cur_odd, &sqrt_n) != CmpOrdering::Greater {
            let r_odd_low = cur_odd[0] & mask;
            let u = (cur_2s.wrapping_sub(r_odd_low) & mask).wrapping_mul(e_odd_inv_2s) & mask;
            let mut r_odd_big = BigUint {
                limbs: cur_odd.clone(),
            };
            r_odd_big.normalize();
            let r_i = if u == 0 {
                r_odd_big
            } else {
                r_odd_big.add(&e_odd.mul_u64(u))
            };
            if r_i > BigUint::one()
                && r_i <= sqrt_n
                && !r_i.is_even()
                && n.rem(&r_i).is_zero()
            {
                if report_prog {
                    crate::platform::report_progress((offset + 1) as u32, total);
                }
                return Some((i, r_i));
            }
        }
        if report_prog && ((offset + 1) & 4095) == 0 {
            crate::platform::report_progress((offset + 1) as u32, total);
        }
        bctx.mul_mod_into(&cur_odd, &n_odd_arr, &mut next_odd);
        std::mem::swap(&mut cur_odd, &mut next_odd);
        cur_2s = cur_2s.wrapping_mul(n_2s) & mask;
    }
    if report_prog {
        crate::platform::report_progress(total, total);
    }
    None
}

/// Passo 5 paralelo via Barrett (forma normal — zero `from_mont_into`!) + CRT (`e(t) = 2^s * e_odd`).
/// Retorna `Some((i, divisor))` se algum `r_i = N^i mod e(t)` dividir `N`.
pub fn verify_trial_powers_parallel(
    n: &BigUint,
    t: u64,
    e: &BigUint,
    threads: usize,
) -> Option<(u64, BigUint)> {
    if t <= 1 {
        return None;
    }
    if threads <= 1 {
        return verify_trial_powers_range(n, t, e, 1, t, false);
    }
    let mut s = 0usize;
    for &limb in &e.limbs {
        if limb == 0 {
            s += 64;
        } else {
            s += limb.trailing_zeros() as usize;
            break;
        }
    }
    if s == 0 || s >= 63 {
        return verify_trial_powers_range(n, t, e, 1, t, false);
    }
    let e_odd = e.shr(s);
    if e_odd.is_one() {
        return None;
    }
    let mask: u64 = (1u64 << s) - 1;
    let e_odd_inv_2s = mod_inv_u64(e_odd.rem_u64(1u64 << s), 1u64 << s);

    let sqrt_n = n.isqrt();
    let bctx = BarrettCtx::new(&e_odd);
    let n_mod_eodd = n.rem(&e_odd);
    let mut n_odd_arr = vec![0u64; bctx.k];
    n_odd_arr[..n_mod_eodd.limbs.len()].copy_from_slice(&n_mod_eodd.limbs);
    let n_2s = n.limbs.first().copied().unwrap_or(0) & mask;

    let total_steps = t - 1;
    let n_threads = threads.max(1).min((total_steps as usize).max(1));
    let found = &AtomicBool::new(false);
    let hit_mutex: Mutex<Option<(u64, BigUint)>> = Mutex::new(None);
    let hit_out = &hit_mutex;
    let bctx_ref = &bctx;
    let n_mod_eodd_ref = &n_mod_eodd;
    let n_odd_ref = &n_odd_arr;
    let e_odd_ref = &e_odd;
    let sqrt_ref = &sqrt_n;

    let chunk = total_steps.div_ceil(n_threads as u64);
    crate::platform::run_parallel(n_threads, |tid| {
        let start = 1 + (tid as u64) * chunk;
        if start >= t {
            return;
        }
        let end = (start + chunk).min(t);
        let mut cur_odd = bctx_ref.pow_u64(n_mod_eodd_ref, start);
        let mut cur_2s = mod_pow_u64(n_2s, start, 1u64 << s);
        let mut next_odd = vec![0u64; bctx_ref.k];

        for i in start..end {
            if (i & 2047) == 0 && found.load(Ordering::Relaxed) {
                return;
            }
            if MontCtx::cmp_slice_with_big(&cur_odd, sqrt_ref) != CmpOrdering::Greater {
                let r_odd_low = cur_odd[0] & mask;
                let u = (cur_2s.wrapping_sub(r_odd_low) & mask).wrapping_mul(e_odd_inv_2s) & mask;
                let mut r_odd_big = BigUint {
                    limbs: cur_odd.clone(),
                };
                r_odd_big.normalize();
                let r_i = if u == 0 {
                    r_odd_big
                } else {
                    r_odd_big.add(&e_odd_ref.mul_u64(u))
                };
                if r_i > BigUint::one()
                    && r_i <= *sqrt_ref
                    && !r_i.is_even()
                    && n.rem(&r_i).is_zero()
                {
                    if !found.swap(true, Ordering::SeqCst) {
                        *hit_out.lock().unwrap() = Some((i, r_i));
                    }
                    return;
                }
            }
            bctx_ref.mul_mod_into(&cur_odd, n_odd_ref, &mut next_odd);
            std::mem::swap(&mut cur_odd, &mut next_odd);
            cur_2s = cur_2s.wrapping_mul(n_2s) & mask;
        }
    });

    hit_mutex.into_inner().unwrap()
}

pub(crate) enum AprclPlan {
    Done(AprclResult),
    Ready {
        t: u64,
        e: BigUint,
        odd_qs: Vec<u64>,
        tasks: Vec<(u64, u32, u64)>,
        setup_ms: f64,
    },
}

pub(crate) fn plan_aprcl(n: &BigUint) -> AprclPlan {
    if *n < BigUint::from_u64(2) {
        return AprclPlan::Done(AprclResult::Outside {
            details: "Primalidade definida para inteiros >= 2.".to_string(),
        });
    }
    if n.is_even() {
        return AprclPlan::Done(if *n == BigUint::from_u64(2) {
            AprclResult::Prime {
                details: "2 eh primo.".to_string(),
                cert: None,
            }
        } else {
            AprclResult::Composite {
                reason: "par",
                factor: Some(BigUint::from_u64(2)),
                details: "N eh par e maior que 2.".to_string(),
            }
        });
    }
    if *n == BigUint::from_u64(3) {
        return AprclPlan::Done(AprclResult::Prime {
            details: "3 eh primo.".to_string(),
            cert: None,
        });
    }
    if let Some((base, exp)) = n.is_perfect_power() {
        return AprclPlan::Done(AprclResult::Composite {
            reason: "potencia_perfeita",
            factor: Some(base.clone()),
            details: format!("N = {}^{}", base, exp),
        });
    }

    let t_setup = Timer::now();
    let (t, e, odd_qs) = match choose_t(n) {
        Ok(v) => v,
        Err(msg) => return AprclPlan::Done(AprclResult::Outside { details: msg }),
    };

    // Passo 1: MDC(t * e(t), N) == 1 (ou detecta primo pequeno exato).
    let t_big = BigUint::from_u64(t);
    let te = t_big.mul(&e);
    let g = BigUint::gcd(&te, n);
    if !g.is_one() {
        let mut all_primes: Vec<u64> = prime_factors_u64(t).into_iter().map(|(p, _)| p).collect();
        all_primes.extend(odd_qs.iter().copied());
        all_primes.sort_unstable();
        all_primes.dedup();
        for p in all_primes {
            let pb = BigUint::from_u64(p);
            if *n == pb {
                return AprclPlan::Done(AprclResult::Prime {
                    details: format!("N={} eh um primo pequeno da base de parametros.", n),
                    cert: None,
                });
            }
            if n.rem_u64(p) == 0 {
                return AprclPlan::Done(AprclResult::Composite {
                    reason: "divisor_te",
                    factor: Some(pb),
                    details: format!("Fator pequeno p={} divide N.", p),
                });
            }
        }
        return AprclPlan::Done(AprclResult::Composite {
            reason: "divisor_te",
            factor: if g < *n { Some(g.clone()) } else { None },
            details: format!("MDC(t * e(t), N) = {}.", g),
        });
    }

    let mut tasks: Vec<(u64, u32, u64)> = Vec::new();
    for &q in &odd_qs {
        for (p, k) in prime_factors_u64(q - 1) {
            tasks.push((p, k, q));
        }
    }
    tasks.sort_by(|a, b| ring_degree(b.0, b.1).cmp(&ring_degree(a.0, a.1)));
    let setup_ms = t_setup.elapsed_ms();

    AprclPlan::Ready {
        t,
        e,
        odd_qs,
        tasks,
        setup_ms,
    }
}

pub(crate) fn finalize_aprcl(
    n: &BigUint,
    t: u64,
    e: &BigUint,
    odd_qs: &[u64],
    setup_ms: f64,
    jacobi_ms: f64,
    mut all_records: Vec<JacobiCheckRecord>,
    threads: usize,
) -> AprclResult {
    let ctx = MontCtx::new(n);

    // Passo 2: Inicializa mapa lp[p] para todo primo p | t.
    let p_factors_of_t: Vec<u64> = prime_factors_u64(t).into_iter().map(|(p, _)| p).collect();
    let mut lp: HashMap<u64, bool> = HashMap::new();
    for &p in &p_factors_of_t {
        if p >= 3 && !n.mod_pow(&BigUint::from_u64(p - 1), &BigUint::from_u64(p * p)).is_one() {
            lp.insert(p, true);
        } else {
            lp.insert(p, false);
        }
    }

    let mut tested_qs = std::collections::HashSet::new();
    for &q in odd_qs {
        tested_qs.insert(q);
    }
    for rec in &all_records {
        tested_qs.insert(rec.q);
        if rec.primitive {
            if let Some(entry) = lp.get_mut(&rec.p) {
                *entry = true;
            }
        }
    }

    // Passo 4: Completa lp[p] = true
    let t_lp = Timer::now();
    for &p in &p_factors_of_t {
        if *lp.get(&p).unwrap_or(&false) {
            continue;
        }
        let mut found = false;
        let mut step = 1u64;
        let mut checked_extra = 0u64;
        while checked_extra < 128 {
            let q = step * (if p == 2 { 2 } else { 2 * p }) + 1;
            step += 1;
            if !is_small_prime(q) || tested_qs.contains(&q) {
                continue;
            }
            if *n == BigUint::from_u64(q) {
                continue;
            }
            if n.rem_u64(q) == 0 {
                return AprclResult::Composite {
                    reason: "divisor_q_extra",
                    factor: Some(BigUint::from_u64(q)),
                    details: format!("Primo auxiliar q={} divide N.", q),
                };
            }
            let k = v_q(q - 1, p);
            if k == 0 {
                continue;
            }
            if p == 2 && crate::bigint::jacobi_symbol(q as i64, n) != -1 {
                continue;
            }
            checked_extra += 1;
            tested_qs.insert(q);
            match run_jacobi_check(n, &ctx, p, k, q, true) {
                Ok(rec) => {
                    let ok = rec.primitive;
                    all_records.push(rec);
                    if ok {
                        lp.insert(p, true);
                        found = true;
                        break;
                    }
                }
                Err(comp) => return comp,
            }
        }
        if !found {
            return AprclResult::Outside {
                details: format!("Nao foi possivel satisfazer lp[{}] apos 128 primos auxiliares.", p),
            };
        }
    }
    let lp_extra_ms = t_lp.elapsed_ms();

    all_records.sort_by_key(|r| (r.is_extra_lp, r.p, r.q, r.k));

    // Passo 5: Teste final paralelo via Barrett + CRT r_i = N^i mod e(t)
    let t_s5 = Timer::now();
    if let Some((i, f)) = verify_trial_powers_parallel(n, t, e, threads) {
        return AprclResult::Composite {
            reason: "divisor_potencia_e",
            factor: Some(f.clone()),
            details: format!("Potencia N^{} mod e(t) = {} divide N.", i, f),
        };
    }
    let step5_ms = t_s5.elapsed_ms();
    let total_ms = setup_ms + jacobi_ms + lp_extra_ms + step5_ms;

    let lp_vec: Vec<(u64, bool)> = p_factors_of_t
        .iter()
        .map(|&p| (p, *lp.get(&p).unwrap_or(&false)))
        .collect();
    let cert = AprclCertData {
        n: n.clone(),
        t,
        e_bits: e.bit_len(),
        checks: all_records,
        lp_satisfied: lp_vec,
        trial_powers_checked: t - 1,
        timings: AprclTimings {
            setup_ms,
            jacobi_ms,
            lp_extra_ms,
            step5_ms,
            total_ms,
        },
    };

    let fmt_ms = |ms: f64| -> String {
        if ms >= 10.0 {
            format!("{:.1}ms", ms)
        } else if ms >= 0.1 {
            format!("{:.2}ms", ms)
        } else {
            format!("{:.3}ms", ms)
        }
    };

    AprclResult::Prime {
        details: format!(
            "Primo certificado incondicionalmente via APR-CL (t={}, e(t)={} bits, {} somas; setup={} jacobi={} lp={} step5={}).",
            t,
            cert.e_bits,
            cert.checks.len(),
            fmt_ms(cert.timings.setup_ms),
            fmt_ms(cert.timings.jacobi_ms),
            fmt_ms(cert.timings.lp_extra_ms),
            fmt_ms(cert.timings.step5_ms)
        ),
        cert: Some(cert),
    }
}

pub fn prove_aprcl(n: &BigUint, threads: usize) -> AprclResult {
    let (t, e, odd_qs, tasks, setup_ms) = match plan_aprcl(n) {
        AprclPlan::Done(res) => return res,
        AprclPlan::Ready {
            t,
            e,
            odd_qs,
            tasks,
            setup_ms,
        } => (t, e, odd_qs, tasks, setup_ms),
    };

    let ctx = MontCtx::new(n);

    // Passo 3: Somas de Jacobi em paralelo (LPT)
    let t_jacobi = Timer::now();
    let n_threads = threads.max(1).min(tasks.len().max(1));
    let failed = &AtomicBool::new(false);
    let next_idx = &AtomicUsize::new(0);
    let fail_mutex: Mutex<Option<AprclResult>> = Mutex::new(None);
    let records_mutex: Mutex<Vec<JacobiCheckRecord>> = Mutex::new(Vec::new());
    let fail_out = &fail_mutex;
    let records_out = &records_mutex;
    let ctx_ref = &ctx;
    let tasks_ref = &tasks;

    crate::platform::run_parallel(n_threads, |_| {
        let mut local = Vec::new();
        loop {
            if failed.load(Ordering::Relaxed) {
                return;
            }
            let idx = next_idx.fetch_add(1, Ordering::Relaxed);
            if idx >= tasks_ref.len() {
                break;
            }
            let (p, k, q) = tasks_ref[idx];
            match run_jacobi_check(n, ctx_ref, p, k, q, false) {
                Ok(rec) => local.push(rec),
                Err(comp) => {
                    if !failed.swap(true, Ordering::SeqCst) {
                        *fail_out.lock().unwrap() = Some(comp);
                    }
                    return;
                }
            }
        }
        records_out.lock().unwrap().extend(local);
    });
    let jacobi_ms = t_jacobi.elapsed_ms();

    if let Some(comp) = fail_mutex.into_inner().unwrap() {
        return comp;
    }
    let all_records = records_mutex.into_inner().unwrap();
    finalize_aprcl(n, t, &e, &odd_qs, setup_ms, jacobi_ms, all_records, threads)
}

#[cfg(test)]
mod internal_tests {
    use super::*;

    #[test]
    fn test_scratch_karatsuba_all_ring_families() {
        let n = BigUint::from_str_dec("340282366920938463463374607431768211297").unwrap();
        let ctx = MontCtx::new(&n);
        let mut seed: u64 = 0x1234_5678_9ABC_DEF0;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for (p, k) in [(2, 3), (2, 4), (2, 5), (3, 2), (3, 3), (5, 2), (13, 1), (17, 1)] {
            let ring = CycRing::new(&ctx, p, k);
            let mut sc = ring.scratch();
            let mut a = ring.zero();
            let mut b = ring.zero();
            for i in 0..ring.deg {
                let am = ctx.to_mont_u64(next() % 1_000_000_007);
                let bm = ctx.to_mont_u64(next() % 1_000_000_007);
                a[i * ctx.k..(i + 1) * ctx.k].copy_from_slice(&am);
                b[i * ctx.k..(i + 1) * ctx.k].copy_from_slice(&bm);
            }
            assert_eq!(
                ring.mul(&a, &b, &mut sc),
                ring.mul_schoolbook(&a, &b),
                "mul mismatch (p={}, k={})",
                p,
                k
            );
            assert_eq!(
                ring.sqr(&a, &mut sc),
                ring.mul_schoolbook(&a, &a),
                "sqr mismatch (p={}, k={})",
                p,
                k
            );
            let exp = BigUint::from_str_dec("1234567890123456789012345").unwrap();
            let got = ring.pow_big(&a, &exp, &mut sc);
            let mut ref_p = ring.one();
            for bit_i in (0..exp.bit_len()).rev() {
                ref_p = ring.mul_schoolbook(&ref_p, &ref_p);
                if exp.get_bit(bit_i) {
                    ref_p = ring.mul_schoolbook(&ref_p, &a);
                }
            }
            assert_eq!(got, ref_p, "pow_big mismatch (p={}, k={})", p, k);
        }
    }

    #[test]
    fn test_t_table_covers_8192_bits() {
        let last_t = *T_TABLE.last().unwrap();
        let (e, odd_qs) = compute_e_and_primes(last_t);
        assert!(
            e.bit_len() * 2 > 8192,
            "Ultimo t={} so cobre {} bits (precisa > 8192)",
            last_t,
            e.bit_len() * 2
        );
        let max_deg = odd_qs
            .iter()
            .flat_map(|&q| prime_factors_u64(q - 1))
            .map(|(p, k)| ring_degree(p, k))
            .max()
            .unwrap();
        assert!(max_deg <= 64, "max_deg={} excede 64", max_deg);

        // Valida verify_trial_powers_range vs verify_trial_powers_parallel em partes
        let n_hit = BigUint::from_u64(5185);
        let e_hit = BigUint::from_u64(5168);
        assert_eq!(
            verify_trial_powers_range(&n_hit, 12, &e_hit, 1, 12, false).map(|(_, f)| f),
            Some(BigUint::from_u64(17))
        );
    }

    #[test]
    fn test_wide_arithmetic_edge_4096b() {
        let p4096 = BigUint::from_str_dec(
            "1044388881413152506691752710716624382579964249047383780384233483283953907971557456848826811934997558340890106714439262837987573438185793607263236087851365277945956976543709998340361590134383718314428070011855946226376318839397712745672334684344586617496807908705803704071284048740118609114467977783598029006686938976881787785946905630190260940599579453432823469303026696443059025015972399867714215541693835559885291486318237914434496734087811872639496475100189041349008417061675093668333850551032972088269550769983616369411933015213796825837188091833656751221318492846368125550225998300412344784862595674492194617023806505913245610825731835380087608622102834270197698202313169017678006675195485079921636419370285375124784014907159135459982790513399611551794271106831134090584272884279791554849782954323534517065223269061394905987693002122963395687782878948440616007412945674919823050571642377154816321380631045902916136926708342856440730447899971901781465763473223850267253059899795996090799469201774624817718449867455659250178329070473119433165550807568221846571746373296884912819520317457002440926616910874148385078411929804522981857338977648103126085903001302413467189726673216491511131602920781738033436090243804708340403154187787",
        )
        .unwrap();
        let ctx = MontCtx::new(&p4096);
        assert_eq!(ctx.k, 64);
        let nm1 = p4096.sub_u64(1).unwrap();
        let nm1_m = ctx.to_mont(&nm1);
        let mut wide = vec![0u64; 128];
        sqr_raw_limbs(&nm1_m, &mut wide);
        let mut red = vec![0u64; 64];
        ctx.redc_wide(&wide, &mut red);
        assert_eq!(ctx.from_mont(&red), BigUint::one());

        let mut acc = wide.clone();
        ctx.add_wide_in_place(&mut acc, &wide);
        ctx.add_wide_in_place(&mut acc, &wide);
        ctx.sub_wide_in_place(&mut acc, &wide);
        ctx.redc_wide(&acc, &mut red);
        assert_eq!(ctx.from_mont(&red), BigUint::from_u64(2));
    }

    #[test]
    fn test_parallel_step5_detects_factor() {
        let p = BigUint::from_u64(101);
        let q = BigUint::from_u64(103);
        let n = p.mul(&q);
        let (e, _) = compute_e_and_primes(60);
        assert_eq!(verify_trial_powers_parallel(&n, 60, &e, 4), None);

        let prime_128 = BigUint::from_str_dec("340282366920938463463374607431768211297").unwrap();
        let (e128, _) = compute_e_and_primes(720);
        assert_eq!(verify_trial_powers_parallel(&prime_128, 720, &e128, 4), None);

        let n_hit = BigUint::from_u64(5185);
        let e_hit = BigUint::from_u64(5168);
        let hit = verify_trial_powers_parallel(&n_hit, 12, &e_hit, 4);
        assert_eq!(hit.map(|(_, f)| f), Some(BigUint::from_u64(17)));

        let (e_small, _) = compute_e_and_primes(12);
        let mut r_naive = BigUint::one();
        let n_mod_e = n_hit.rem(&e_small);
        let mut expected = None;
        for i in 1..12u64 {
            r_naive = r_naive.mul(&n_mod_e).rem(&e_small);
            if r_naive.is_one() {
                break;
            }
            if r_naive <= n_hit.isqrt() && n_hit.rem(&r_naive).is_zero() {
                expected = Some((i, r_naive.clone()));
                break;
            }
        }
        assert_eq!(verify_trial_powers_parallel(&n_hit, 12, &e_small, 4), expected);
    }

    #[test]
    fn test_bench_redc_and_barrett_thresholds() {
        let mut seed: u64 = 0xCAFE_BABE_1234_5678;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for k in [32usize, 48, 64] {
            let mut n_limbs: Vec<u64> = (0..k).map(|_| next()).collect();
            n_limbs[0] |= 1;
            n_limbs[k - 1] |= 1u64 << 63;
            let n = BigUint { limbs: n_limbs };
            let ctx = MontCtx::new(&n);
            let a: Vec<u64> = (0..k).map(|_| next()).collect();
            let mut wide = vec![0u64; 2 * k];
            sqr_raw_limbs(&a, &mut wide);
            let mut out = vec![0u64; k];
            let iters = 2000usize;
            let t0 = Timer::now();
            for _ in 0..iters {
                ctx.redc_wide_schoolbook(&wide, &mut out);
                std::hint::black_box(&out);
            }
            let sb_us = t0.elapsed_ms() * 1e3 / iters as f64;
            let t1 = Timer::now();
            for _ in 0..iters {
                ctx.redc_wide_karatsuba(&wide, &mut out);
                std::hint::black_box(&out);
            }
            let ka_us = t1.elapsed_ms() * 1e3 / iters as f64;
            eprintln!("REDC k={k} ({}b): schoolbook={sb_us:.2}us karatsuba={ka_us:.2}us", k * 64);
        }
        // Step 5 microbench: Barrett vs Mont+from_mont_into
        for k in [19usize, 27, 35] {
            let mut m_limbs: Vec<u64> = (0..k).map(|_| next()).collect();
            m_limbs[0] |= 1;
            m_limbs[k - 1] |= 1u64 << 62;
            let m = BigUint { limbs: m_limbs };
            let bctx = BarrettCtx::new(&m);
            let mctx = MontCtx::new(&m);
            let base = BigUint::from_u64(123456789);
            let mut cur_b = bctx.pow_u64(&base, 3);
            let mut tmp_b = vec![0u64; k];
            let base_b = bctx.pow_u64(&base, 1);
            let iters = 5000usize;
            let t0 = Timer::now();
            for _ in 0..iters {
                bctx.mul_mod_into(&cur_b, &base_b, &mut tmp_b);
                std::mem::swap(&mut cur_b, &mut tmp_b);
                std::hint::black_box(&cur_b);
            }
            let bar_us = t0.elapsed_ms() * 1e3 / iters as f64;

            let mut cur_m = mctx.to_mont(&base);
            let base_m = mctx.to_mont(&base);
            let mut tmp_m = vec![0u64; k];
            let mut from_m = vec![0u64; k];
            let t1 = Timer::now();
            for _ in 0..iters {
                mctx.from_mont_into(&cur_m, &mut from_m);
                mctx.mul_into(&cur_m, &base_m, &mut tmp_m);
                std::mem::swap(&mut cur_m, &mut tmp_m);
                std::hint::black_box(&from_m);
            }
            let mont_us = t1.elapsed_ms() * 1e3 / iters as f64;
            eprintln!("Step5 k={k}: barrett={bar_us:.2}us mont+from={mont_us:.2}us");
        }
    }
}
