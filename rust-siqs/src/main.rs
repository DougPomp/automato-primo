// Motor Híbrido GPU (NVIDIA CUDA Driver API + Pipeline Quádruplo PTX em SRAM) + CPU Multi-Thread (AVX2 + Bandas Zero-Branch)
// com Variação de Três Primos Grandes (3LP), Poda de Hipergrafo em Cascata e Block Lanczos 64-bit sobre GF(2).
// Zero dependências externas (100% Rust std + FFI dinâmico nvcuda.dll).
//
// Uso:
//   automato-primo-siqs.exe --bits 256
//   automato-primo-siqs.exe --bits 280
//   automato-primo-siqs.exe --bits 300
//   automato-primo-siqs.exe --bits 320
//   automato-primo-siqs.exe --bits 330          (porte RSA-100: 100 dígitos decimais!)
//   automato-primo-siqs.exe --cpu --bits 256    (força somente CPU AVX2)

mod cuda_sieve;

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;
use std::collections::{HashMap, VecDeque};
use std::env;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use cuda_sieve::{CudaAutomatoEngine, CudaSiqsEngine, CHOSEN_STRIDE, LIMBS_U32, REL_OUT_STRIDE, SLOTS_PER_FAM};

const LIMBS: usize = 12; // 768 bits na stack
const SIEVE_START_IDX: usize = 11;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct BigU([u64; LIMBS]);

impl BigU {
    const ZERO: Self = Self([0; LIMBS]);
    const ONE: Self = Self([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

    #[inline(always)]
    fn from_u64(v: u64) -> Self {
        let mut a = [0u64; LIMBS];
        a[0] = v;
        Self(a)
    }

    fn from_dec(s: &str) -> Result<Self, String> {
        let mut acc = Self::ZERO;
        for ch in s.trim().chars() {
            if ch == '.' || ch == '_' || ch.is_whitespace() {
                continue;
            }
            let d = ch.to_digit(10).ok_or_else(|| format!("Caractere inválido: {ch}"))? as u64;
            acc = acc.mul_u64(10).add_u64(d);
        }
        Ok(acc)
    }

    fn to_dec(mut self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut digits = Vec::new();
        while !self.is_zero() {
            let (q, r) = self.div_rem_u32(10);
            digits.push((b'0' + r as u8) as char);
            self = q;
        }
        digits.iter().rev().collect()
    }

    #[inline(always)]
    fn is_zero(&self) -> bool {
        self.0.iter().all(|&x| x == 0)
    }

    #[inline(always)]
    fn is_even(&self) -> bool {
        (self.0[0] & 1) == 0
    }

    #[inline]
    fn active_limbs(&self) -> usize {
        for i in (0..LIMBS).rev() {
            if self.0[i] != 0 {
                return i + 1;
            }
        }
        0
    }

    #[inline]
    fn bit_len(&self) -> usize {
        for i in (0..LIMBS).rev() {
            if self.0[i] != 0 {
                return i * 64 + (64 - self.0[i].leading_zeros() as usize);
            }
        }
        0
    }

    #[inline]
    fn cmp_val(&self, other: &Self) -> std::cmp::Ordering {
        for i in (0..LIMBS).rev() {
            if self.0[i] != other.0[i] {
                return self.0[i].cmp(&other.0[i]);
            }
        }
        std::cmp::Ordering::Equal
    }

    #[inline]
    fn add(&self, other: &Self) -> Self {
        let mut out = [0u64; LIMBS];
        let mut carry = 0u128;
        let top = self.active_limbs().max(other.active_limbs());
        for i in 0..top {
            let sum = self.0[i] as u128 + other.0[i] as u128 + carry;
            out[i] = sum as u64;
            carry = sum >> 64;
        }
        if top < LIMBS && carry != 0 {
            out[top] = carry as u64;
        }
        Self(out)
    }

    #[inline]
    fn add_u64(&self, v: u64) -> Self {
        let mut out = self.0;
        let mut carry = v as u128;
        for i in 0..LIMBS {
            if carry == 0 {
                break;
            }
            let sum = out[i] as u128 + carry;
            out[i] = sum as u64;
            carry = sum >> 64;
        }
        Self(out)
    }

    #[inline]
    fn sub(&self, other: &Self) -> Self {
        let mut out = [0u64; LIMBS];
        let mut borrow = 0i128;
        let top = self.active_limbs().max(other.active_limbs());
        for i in 0..top {
            let diff = self.0[i] as i128 - other.0[i] as i128 - borrow;
            if diff < 0 {
                out[i] = (diff + (1i128 << 64)) as u64;
                borrow = 1;
            } else {
                out[i] = diff as u64;
                borrow = 0;
            }
        }
        Self(out)
    }

    #[inline]
    fn shr1(&mut self) {
        let top = self.active_limbs();
        let mut carry = 0u64;
        for i in (0..top).rev() {
            let next = self.0[i] & 1;
            self.0[i] = (self.0[i] >> 1) | (carry << 63);
            carry = next;
        }
    }

    #[inline]
    fn mul_u64(&self, m: u64) -> Self {
        if m == 0 {
            return Self::ZERO;
        }
        let mut out = [0u64; LIMBS];
        let mut carry = 0u128;
        let top = self.active_limbs();
        for i in 0..top {
            let prod = self.0[i] as u128 * m as u128 + carry;
            out[i] = prod as u64;
            carry = prod >> 64;
        }
        if top < LIMBS && carry != 0 {
            out[top] = carry as u64;
        }
        Self(out)
    }

    #[inline]
    fn rem_u32(&self, d: u32) -> u32 {
        let dv = d as u64;
        let mut rem = 0u64;
        let top = self.active_limbs();
        for i in (0..top).rev() {
            let w = self.0[i];
            rem = ((rem << 32) | (w >> 32)) % dv;
            rem = ((rem << 32) | (w & 0xffff_ffff)) % dv;
        }
        rem as u32
    }

    #[inline]
    fn div_rem_u32(&self, d: u32) -> (Self, u32) {
        let dv = d as u64;
        let mut q = [0u64; LIMBS];
        let mut rem = 0u64;
        let top = self.active_limbs();
        for i in (0..top).rev() {
            let w = self.0[i];
            let c1 = (rem << 32) | (w >> 32);
            let q1 = c1 / dv;
            rem = c1 % dv;
            let c0 = (rem << 32) | (w & 0xffff_ffff);
            let q0 = c0 / dv;
            rem = c0 % dv;
            q[i] = (q1 << 32) | q0;
        }
        (Self(q), rem as u32)
    }

    fn mul_full(a: &Self, b: &Self) -> ([u64; LIMBS * 2], usize) {
        let mut out = [0u64; LIMBS * 2];
        let ta = a.active_limbs();
        let tb = b.active_limbs();
        if ta == 0 || tb == 0 {
            return (out, 0);
        }
        for i in 0..ta {
            let ai = a.0[i] as u128;
            if ai == 0 {
                continue;
            }
            let mut carry = 0u128;
            for j in 0..tb {
                let sum = out[i + j] as u128 + ai * (b.0[j] as u128) + carry;
                out[i + j] = sum as u64;
                carry = sum >> 64;
            }
            out[i + tb] += carry as u64;
        }
        let mut top = ta + tb;
        while top > 0 && out[top - 1] == 0 {
            top -= 1;
        }
        (out, top)
    }

    fn knuth_div_rem_u64_slice(num_words: &[u64], den: &Self) -> (Self, Self) {
        let mut u = [0u32; LIMBS * 4 + 2];
        let mut m_len = 0usize;
        for (i, &w) in num_words.iter().enumerate() {
            u[i * 2] = w as u32;
            u[i * 2 + 1] = (w >> 32) as u32;
            if w != 0 {
                m_len = if (w >> 32) != 0 { i * 2 + 2 } else { i * 2 + 1 };
            }
        }
        let mut v = [0u32; LIMBS * 2];
        let mut n_len = 0usize;
        let d_top = den.active_limbs();
        for i in 0..d_top {
            let w = den.0[i];
            v[i * 2] = w as u32;
            v[i * 2 + 1] = (w >> 32) as u32;
            if w != 0 {
                n_len = if (w >> 32) != 0 { i * 2 + 2 } else { i * 2 + 1 };
            }
        }
        assert!(n_len > 0, "Divisão por zero");
        if m_len < n_len {
            let mut r_out = [0u64; LIMBS];
            for (i, &w) in num_words.iter().take(LIMBS).enumerate() {
                r_out[i] = w;
            }
            return (Self::ZERO, Self(r_out));
        }

        let mut q32 = [0u32; LIMBS * 4 + 2];
        if n_len == 1 {
            let dv = v[0] as u64;
            let mut rem = 0u64;
            for j in (0..m_len).rev() {
                let cur = (rem << 32) | (u[j] as u64);
                q32[j] = (cur / dv) as u32;
                rem = cur % dv;
            }
            let mut q_out = [0u64; LIMBS];
            for i in 0..LIMBS {
                q_out[i] = (q32[i * 2] as u64) | ((q32[i * 2 + 1] as u64) << 32);
            }
            return (Self(q_out), Self::from_u64(rem));
        }

        let shift = v[n_len - 1].leading_zeros();
        if shift > 0 {
            let mut carry = 0u32;
            for i in 0..m_len {
                let next = u[i] >> (32 - shift);
                u[i] = (u[i] << shift) | carry;
                carry = next;
            }
            u[m_len] = carry;
            let mut v_carry = 0u32;
            for i in 0..n_len {
                let next = v[i] >> (32 - shift);
                v[i] = (v[i] << shift) | v_carry;
                v_carry = next;
            }
        }

        let vn1 = v[n_len - 1] as u64;
        let vn2 = v[n_len - 2] as u64;
        let m_diff = m_len - n_len;

        for j in (0..=m_diff).rev() {
            let u_jn = u[j + n_len] as u64;
            let u_jn1 = u[j + n_len - 1] as u64;
            let u_jn2 = u[j + n_len - 2] as u64;
            let num_hi = (u_jn << 32) | u_jn1;
            let mut qhat = num_hi / vn1;
            let mut rhat = num_hi % vn1;

            while qhat >= (1u64 << 32) || qhat * vn2 > ((rhat << 32) | u_jn2) {
                qhat -= 1;
                rhat += vn1;
                if rhat >= (1u64 << 32) {
                    break;
                }
            }

            let mut borrow = 0i64;
            for i in 0..n_len {
                let p = qhat * (v[i] as u64);
                let sub = (u[j + i] as i64) - ((p & 0xffff_ffff) as i64) - borrow;
                u[j + i] = sub as u32;
                borrow = ((p >> 32) as i64) - (sub >> 32);
            }
            let sub_top = (u[j + n_len] as i64) - borrow;
            u[j + n_len] = sub_top as u32;

            if sub_top < 0 {
                qhat -= 1;
                let mut carry = 0u64;
                for i in 0..n_len {
                    let s = (u[j + i] as u64) + (v[i] as u64) + carry;
                    u[j + i] = s as u32;
                    carry = s >> 32;
                }
                u[j + n_len] = u[j + n_len].wrapping_add(carry as u32);
            }
            q32[j] = qhat as u32;
        }

        if shift > 0 {
            for i in 0..n_len {
                let next = if i + 1 < n_len { u[i + 1] << (32 - shift) } else { 0 };
                u[i] = (u[i] >> shift) | next;
            }
        }

        let mut q_out = [0u64; LIMBS];
        let mut r_out = [0u64; LIMBS];
        for i in 0..LIMBS {
            q_out[i] = (q32[i * 2] as u64) | ((q32[i * 2 + 1] as u64) << 32);
        }
        let r_words = n_len.div_ceil(2);
        for i in 0..r_words.min(LIMBS) {
            let hi = if i * 2 + 1 < n_len { u[i * 2 + 1] as u64 } else { 0 };
            r_out[i] = (u[i * 2] as u64) | (hi << 32);
        }
        (Self(q_out), Self(r_out))
    }

    #[inline]
    fn div_rem(num: &Self, den: &Self) -> (Self, Self) {
        let top = num.active_limbs();
        if top == 0 {
            return (Self::ZERO, Self::ZERO);
        }
        Self::knuth_div_rem_u64_slice(&num.0[..top], den)
    }

    #[inline]
    fn mul_mod(a: &Self, b: &Self, m: &Self) -> Self {
        let (prod, top) = Self::mul_full(a, b);
        if top == 0 {
            return Self::ZERO;
        }
        Self::knuth_div_rem_u64_slice(&prod[..top], m).1
    }

    fn pow_mod(mut base: Self, mut exp: Self, m: &Self) -> Self {
        let mut res = Self::ONE;
        base = Self::div_rem(&base, m).1;
        while !exp.is_zero() {
            if !exp.is_even() {
                res = Self::mul_mod(&res, &base, m);
            }
            exp.shr1();
            if !exp.is_zero() {
                base = Self::mul_mod(&base, &base, m);
            }
        }
        res
    }

    fn gcd(mut a: Self, mut b: Self) -> Self {
        while !b.is_zero() {
            let (_, r) = Self::div_rem(&a, &b);
            a = b;
            b = r;
        }
        a
    }

    fn isqrt(&self) -> Self {
        if self.cmp_val(&Self::from_u64(2)) == std::cmp::Ordering::Less {
            return *self;
        }
        let half_bits = self.bit_len().div_ceil(2);
        let mut x = Self::ZERO;
        x.0[half_bits >> 6] = 1u64 << (half_bits & 63);
        loop {
            let (q, _) = Self::div_rem(self, &x);
            let mut y = x.add(&q);
            y.shr1();
            if y.cmp_val(&x) != std::cmp::Ordering::Less {
                return x;
            }
            x = y;
        }
    }

    fn mod_inverse(a: &Self, m: &Self) -> Self {
        let mut u = *m;
        let mut v = Self::div_rem(a, m).1;
        let mut x = Self::ZERO;
        let mut x_neg = false;
        let mut y = Self::ONE;
        let mut y_neg = false;

        while !v.is_zero() {
            let (q, r) = Self::div_rem(&u, &v);
            u = v;
            v = r;
            let qy = Self::mul_low(&q, &y);
            let (nx, nx_neg) = signed_sub(x, x_neg, qy, y_neg);
            x = y;
            x_neg = y_neg;
            y = nx;
            y_neg = nx_neg;
        }
        let (_, rem) = Self::div_rem(&x, m);
        if x_neg && !rem.is_zero() {
            m.sub(&rem)
        } else {
            rem
        }
    }

    #[inline]
    fn mul_low(a: &Self, b: &Self) -> Self {
        let (full, _) = Self::mul_full(a, b);
        let mut low = [0u64; LIMBS];
        low.copy_from_slice(&full[..LIMBS]);
        Self(low)
    }
}

#[inline(always)]
fn signed_add(a: BigU, a_neg: bool, b: BigU, b_neg: bool) -> (BigU, bool) {
    if a_neg == b_neg {
        (a.add(&b), a_neg)
    } else if a.cmp_val(&b) != std::cmp::Ordering::Less {
        let d = a.sub(&b);
        let z = d.is_zero();
        (d, if z { false } else { a_neg })
    } else {
        (b.sub(&a), b_neg)
    }
}

#[inline(always)]
fn signed_sub(a: BigU, a_neg: bool, b: BigU, b_neg: bool) -> (BigU, bool) {
    signed_add(a, a_neg, b, !b_neg)
}

#[inline(always)]
fn mul_u256_low(u: [u64; 4], v: [u64; 4]) -> [u64; 4] {
    let mut z = [0u64; 4];
    for i in 0..4 {
        let ui = u[i] as u128;
        if ui == 0 {
            continue;
        }
        let mut carry = 0u128;
        for j in 0..(4 - i) {
            let sum = (z[i + j] as u128) + ui * (v[j] as u128) + carry;
            z[i + j] = sum as u64;
            carry = sum >> 64;
        }
    }
    z
}

#[inline(always)]
fn sub_u256(a: [u64; 4], b: [u64; 4]) -> [u64; 4] {
    let mut out = [0u64; 4];
    let mut borrow = 0i128;
    for i in 0..4 {
        let diff = (a[i] as i128) - (b[i] as i128) - borrow;
        if diff < 0 {
            out[i] = (diff + (1i128 << 64)) as u64;
            borrow = 1;
        } else {
            out[i] = diff as u64;
            borrow = 0;
        }
    }
    out
}

#[inline]
fn inv_u256_odd(a: [u64; 4]) -> [u64; 4] {
    debug_assert!((a[0] & 1) == 1);
    let mut inv0 = 1u64;
    for _ in 0..6 {
        inv0 = inv0.wrapping_mul(2u64.wrapping_sub(a[0].wrapping_mul(inv0)));
    }
    let mut x = [inv0, 0, 0, 0];
    for _ in 0..2 {
        let ax = mul_u256_low(a, x);
        let two_minus = sub_u256([2, 0, 0, 0], ax);
        x = mul_u256_low(x, two_minus);
    }
    debug_assert_eq!(mul_u256_low(a, x), [1, 0, 0, 0]);
    x
}

#[inline(always)]
fn fast_rem_u32(idx: u32, p: u32, m_inv: u64) -> u32 {
    let lowbits = m_inv.wrapping_mul(idx as u64);
    (((lowbits as u128) * (p as u128)) >> 64) as u32
}

#[derive(Clone, Copy)]
struct SmallGx {
    w: [u64; 4],
    top: usize,
}

impl SmallGx {
    #[inline(always)]
    fn from_u256(w: [u64; 4]) -> Self {
        let top = if w[3] != 0 {
            4
        } else if w[2] != 0 {
            3
        } else if w[1] != 0 {
            2
        } else if w[0] != 0 {
            1
        } else {
            0
        };
        Self { w, top }
    }

    #[inline(always)]
    fn strip_zeros_2(&mut self) -> u32 {
        let mut shift = 0u32;
        while self.top > 0 && self.w[0] == 0 {
            self.w[0] = self.w[1];
            self.w[1] = self.w[2];
            self.w[2] = self.w[3];
            self.w[3] = 0;
            self.top -= 1;
            shift += 64;
        }
        if self.top == 0 {
            return shift;
        }
        let tz = self.w[0].trailing_zeros();
        if tz > 0 {
            for i in 0..self.top {
                let hi = if i + 1 < self.top { self.w[i + 1] << (64 - tz) } else { 0 };
                self.w[i] = (self.w[i] >> tz) | hi;
            }
            if self.w[self.top - 1] == 0 {
                self.top -= 1;
            }
            shift += tz;
        }
        shift
    }

    #[inline(always)]
    fn is_one(&self) -> bool {
        self.top == 1 && self.w[0] == 1
    }

    #[inline(always)]
    fn div_out_u32(&mut self, p: u32) -> u32 {
        let dv = p as u64;
        let mut cnt = 0u32;
        loop {
            if self.top == 1 {
                let w0 = self.w[0];
                if w0 < dv || !w0.is_multiple_of(dv) {
                    return cnt;
                }
                self.w[0] = w0 / dv;
                cnt += 1;
                continue;
            }
            let mut q = [0u64; 4];
            let mut rem = 0u64;
            for i in (0..self.top).rev() {
                let w = self.w[i];
                let c1 = (rem << 32) | (w >> 32);
                let q1 = c1 / dv;
                rem = c1 % dv;
                let c0 = (rem << 32) | (w & 0xffff_ffff);
                let q0 = c0 / dv;
                rem = c0 % dv;
                q[i] = (q1 << 32) | q0;
            }
            if rem != 0 {
                return cnt;
            }
            self.w = q;
            while self.top > 0 && self.w[self.top - 1] == 0 {
                self.top -= 1;
            }
            cnt += 1;
        }
    }
}

fn is_probable_prime(n: &BigU) -> bool {
    if n.cmp_val(&BigU::from_u64(2)) == std::cmp::Ordering::Less {
        return false;
    }
    for p in [2u32, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        let pb = BigU::from_u64(p as u64);
        if n == &pb {
            return true;
        }
        if n.rem_u32(p) == 0 {
            return false;
        }
    }
    let nm1 = n.sub(&BigU::ONE);
    let mut d = nm1;
    let mut s = 0u32;
    while d.is_even() {
        d.shr1();
        s += 1;
    }
    'bases: for a in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        let mut x = BigU::pow_mod(BigU::from_u64(a), d, n);
        if x == BigU::ONE || x == nm1 {
            continue;
        }
        for _ in 1..s {
            x = BigU::mul_mod(&x, &x, n);
            if x == nm1 {
                continue 'bases;
            }
            if x == BigU::ONE {
                return false;
            }
        }
        return false;
    }
    true
}

fn random_prime(bits: usize, rng: &mut u64) -> BigU {
    loop {
        let mut v = BigU::ZERO;
        for b in 0..bits {
            *rng ^= *rng << 13;
            *rng ^= *rng >> 7;
            *rng ^= *rng << 17;
            if b == 0 || b == bits - 1 || (*rng & 1) != 0 {
                v.0[b >> 6] |= 1u64 << (b & 63);
            }
        }
        if is_probable_prime(&v) {
            return v;
        }
    }
}

#[inline(always)]
fn pow_mod_u64(mut b: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1u64;
    b %= m;
    while e > 0 {
        if (e & 1) != 0 {
            r = ((r as u128 * b as u128) % m as u128) as u64;
        }
        b = ((b as u128 * b as u128) % m as u128) as u64;
        e >>= 1;
    }
    r
}

// ==================== ARITMÉTICA DE MONTGOMERY 64/128 BITS + MICRO-ECM DE LENSTRA/SUYAMA ====================
#[derive(Clone, Copy)]
struct Mont64 {
    m: u64,
    nprime: u64,
    one: u64,
}

impl Mont64 {
    #[inline(always)]
    fn new(m: u64) -> Self {
        let mut inv = 1u64;
        for _ in 0..6 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(m.wrapping_mul(inv)));
        }
        let nprime = inv.wrapping_neg();
        let one = ((1u128 << 64) % (m as u128)) as u64;
        Self { m, nprime, one }
    }

    #[inline(always)]
    fn add(&self, a: u64, b: u64) -> u64 {
        let s = a + b;
        if s >= self.m { s - self.m } else { s }
    }

    #[inline(always)]
    fn sub(&self, a: u64, b: u64) -> u64 {
        if a >= b { a - b } else { a + self.m - b }
    }

    #[inline(always)]
    fn mul(&self, a: u64, b: u64) -> u64 {
        let t = (a as u128) * (b as u128);
        let t_lo = t as u64;
        let t_hi = (t >> 64) as u64;
        let q = t_lo.wrapping_mul(self.nprime);
        let mp_hi = (((q as u128) * (self.m as u128)) >> 64) as u64;
        let u = t_hi + mp_hi + ((t_lo != 0) as u64);
        if u >= self.m { u - self.m } else { u }
    }

    #[inline(always)]
    fn to_mont(&self, x: u64) -> u64 {
        let r = x % self.m;
        (((r as u128) << 64) % (self.m as u128)) as u64
    }

    #[inline(always)]
    fn pow(&self, mut base_m: u64, mut exp: u64) -> u64 {
        let mut acc = self.one;
        while exp > 0 {
            if (exp & 1) != 0 {
                acc = self.mul(acc, base_m);
            }
            exp >>= 1;
            if exp > 0 {
                base_m = self.mul(base_m, base_m);
            }
        }
        acc
    }
}

#[inline(always)]
fn mont128_step(acc: u128, ai: u64, b0: u64, b1: u64, m0: u64, m1: u64, nprime: u64) -> u128 {
    let acc0 = acc as u64;
    let acc1 = (acc >> 64) as u64;
    let ab_lo = (ai as u128) * (b0 as u128) + (acc0 as u128);
    let t0 = ab_lo as u64;
    let ab_mid = (ai as u128) * (b1 as u128) + (ab_lo >> 64) + (acc1 as u128);
    let q = t0.wrapping_mul(nprime);
    let qm_lo = (q as u128) * (m0 as u128) + (t0 as u128);
    ab_mid + (q as u128) * (m1 as u128) + (qm_lo >> 64)
}

#[derive(Clone, Copy)]
struct Mont128 {
    m: u128,
    m0: u64,
    m1: u64,
    nprime: u64,
    one: u128,
}

impl Mont128 {
    #[inline]
    fn new(m: u128) -> Self {
        let m0 = m as u64;
        let m1 = (m >> 64) as u64;
        let mut inv = 1u64;
        for _ in 0..6 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(m0.wrapping_mul(inv)));
        }
        let nprime = inv.wrapping_neg();
        let mut one = 1u128 << 62;
        if one >= m {
            one %= m;
        }
        for _ in 0..66 {
            one <<= 1;
            if one >= m {
                one -= m;
            }
        }
        Self { m, m0, m1, nprime, one }
    }

    #[inline(always)]
    fn add(&self, a: u128, b: u128) -> u128 {
        let s = a + b;
        if s >= self.m { s - self.m } else { s }
    }

    #[inline(always)]
    fn sub(&self, a: u128, b: u128) -> u128 {
        if a >= b { a - b } else { a + self.m - b }
    }

    #[inline(always)]
    fn mul(&self, a: u128, b: u128) -> u128 {
        let b0 = b as u64;
        let b1 = (b >> 64) as u64;
        let s = mont128_step(0, a as u64, b0, b1, self.m0, self.m1, self.nprime);
        let u = mont128_step(s, (a >> 64) as u64, b0, b1, self.m0, self.m1, self.nprime);
        if u >= self.m { u - self.m } else { u }
    }

    #[inline]
    fn to_mont_small(&self, mut k: u64) -> u128 {
        let mut res = 0u128;
        let mut cur = self.one;
        while k > 0 {
            if (k & 1) != 0 {
                res = self.add(res, cur);
            }
            k >>= 1;
            if k > 0 {
                cur = self.add(cur, cur);
            }
        }
        res
    }

    #[inline]
    fn to_mont(&self, mut x: u128) -> u128 {
        if x >= self.m {
            x %= self.m;
        }
        for _ in 0..128 {
            x <<= 1;
            if x >= self.m {
                x -= self.m;
            }
        }
        x
    }

    #[inline]
    fn pow(&self, mut base_m: u128, mut exp: u128) -> u128 {
        let mut acc = self.one;
        while exp > 0 {
            if (exp & 1) != 0 {
                acc = self.mul(acc, base_m);
            }
            exp >>= 1;
            if exp > 0 {
                base_m = self.mul(base_m, base_m);
            }
        }
        acc
    }
}

// Miller-Rabin determinístico 100% em Montgomery (ZERO divisões de software __udivti3!)
#[inline]
fn is_prime_u128(n: u128) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 || n == 5 || n == 7 || n == 11 {
        return true;
    }
    if (n & 1) == 0 {
        return false;
    }
    if n < (1u128 << 63) {
        let n64 = n as u64;
        let mt = Mont64::new(n64);
        let neg1 = mt.sub(mt.m, mt.one);
        let nm1 = n64 - 1;
        let s = nm1.trailing_zeros();
        let d = nm1 >> s;
        let mut a_m = mt.add(mt.one, mt.one); // 2 in Mont
        let step2 = a_m;
        // Bases 2, 3, 5, 7 via additions in Montgomery domain!
        for idx in 0..4 {
            let base_val = [2u64, 3, 5, 7][idx];
            if idx == 1 {
                a_m = mt.add(a_m, mt.one); // 3
            } else if idx >= 2 {
                a_m = mt.add(a_m, step2);  // 5, 7
            }
            if n64 <= base_val {
                continue;
            }
            let mut x = mt.pow(a_m, d);
            if x == mt.one || x == neg1 {
                continue;
            }
            let mut witness = true;
            for _ in 1..s {
                x = mt.mul(x, x);
                if x == neg1 {
                    witness = false;
                    break;
                }
            }
            if witness {
                return false;
            }
        }
        return true;
    }
    let mt = Mont128::new(n);
    let neg1 = mt.sub(mt.m, mt.one);
    let nm1 = n - 1;
    let s = nm1.trailing_zeros();
    let d = nm1 >> s;
    let two_m = mt.add(mt.one, mt.one);
    let three_m = mt.add(two_m, mt.one);
    let five_m = mt.add(three_m, two_m);
    let seven_m = mt.add(five_m, two_m);
    let eleven_m = mt.add(seven_m, mt.add(two_m, two_m));
    for a_m in [two_m, three_m, five_m, seven_m, eleven_m] {
        let mut x = mt.pow(a_m, d);
        if x == mt.one || x == neg1 {
            continue;
        }
        let mut witness = true;
        for _ in 1..s {
            x = mt.mul(x, x);
            if x == neg1 {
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

#[inline(always)]
fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    if a == 0 { return b; }
    if b == 0 { return a; }
    if (a | b) < (1u128 << 64) {
        return gcd_u64(a as u64, b as u64) as u128;
    }
    let shift = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    loop {
        b >>= b.trailing_zeros();
        if a > b { std::mem::swap(&mut a, &mut b); }
        b -= a;
        if b == 0 { return a << shift; }
    }
}

#[inline(always)]
fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    if a == 0 { return b; }
    if b == 0 { return a; }
    let shift = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    loop {
        b >>= b.trailing_zeros();
        if a > b { std::mem::swap(&mut a, &mut b); }
        b -= a;
        if b == 0 { return a << shift; }
    }
}

// Pré-computa os bits (após o MSB) do escalar lcm(1..=B1) para o Montgomery Ladder da Micro-ECM
fn build_ecm_exp_bits(b1: u32, primes: &[u32]) -> Vec<u8> {
    let mut words = vec![1u64];
    for &p in primes {
        if p > b1 {
            break;
        }
        let mut pk = p as u64;
        while pk * (p as u64) <= b1 as u64 {
            pk *= p as u64;
        }
        let mut carry = 0u128;
        for w in &mut words {
            let prod = (*w as u128) * (pk as u128) + carry;
            *w = prod as u64;
            carry = prod >> 64;
        }
        if carry != 0 {
            words.push(carry as u64);
        }
    }
    let top_idx = words.len() - 1;
    let msb_in_top = 63 - words[top_idx].leading_zeros() as usize;
    let total_bits = top_idx * 64 + msb_in_top;
    let mut bits = Vec::with_capacity(total_bits);
    for bit_pos in (0..total_bits).rev() {
        let w = words[bit_pos >> 6];
        bits.push(((w >> (bit_pos & 63)) & 1) as u8);
    }
    bits
}

// Curva de Suyama reduzida para sigma ímpar >= 7: retorna (x1, z1, |num| reduzido, den ímpar reduzido)
#[inline(always)]
fn suyama_reduced_consts(sigma: u64) -> (u64, u64, u64, u64) {
    let u = sigma * sigma - 5;
    let v = 4 * sigma;
    let u4 = u >> 2;
    let v4 = v >> 2;
    let x1 = u4 * u4 * u4;
    let z1 = v4 * v4 * v4;
    let d_uv = u - v;
    let num_abs = (d_uv as u128) * (d_uv as u128) * (d_uv as u128) * ((3 * u + v) as u128);
    let den = 16u128 * (u as u128) * (u as u128) * (u as u128) * (v as u128);
    let g = gcd_u128(num_abs, den);
    (x1, z1, (num_abs / g) as u64, (den / g) as u64)
}

#[inline]
fn ecm_suyama_u64(mt: &Mont64, sigma: u64, exp_bits: &[u8]) -> u64 {
    let m = mt.m;
    let (x1_raw, z1_raw, num_abs, den_odd) = suyama_reduced_consts(sigma);
    let gd = gcd_u64(den_odd, m);
    if gd > 1 {
        return gd;
    }
    let r = (m % den_odd) as i64;
    let inv_r = inv_mod_i64(r, den_odd as i64) as u64;
    let t = (den_odd - inv_r) % den_odd;
    let den_inv = (((t as u128) * (m as u128) + 1) / (den_odd as u128)) as u64;
    let num_mod = m - (num_abs % m);
    let a24 = mt.mul(mt.to_mont(num_mod), mt.to_mont(den_inv));
    let x1 = mt.to_mont(x1_raw);
    let z1 = mt.to_mont(z1_raw);

    let xdbl = |x: u64, z: u64| -> (u64, u64) {
        let s = mt.add(x, z);
        let d = mt.sub(x, z);
        let u = mt.mul(s, s);
        let v = mt.mul(d, d);
        let diff = mt.sub(u, v);
        let x2 = mt.mul(u, v);
        let z2 = mt.mul(diff, mt.add(v, mt.mul(a24, diff)));
        (x2, z2)
    };
    let xadd = |xp: u64, zp: u64, xq: u64, zq: u64| -> (u64, u64) {
        let u = mt.mul(mt.sub(xp, zp), mt.add(xq, zq));
        let v = mt.mul(mt.add(xp, zp), mt.sub(xq, zq));
        let upv = mt.add(u, v);
        let umv = mt.sub(u, v);
        (mt.mul(z1, mt.mul(upv, upv)), mt.mul(x1, mt.mul(umv, umv)))
    };

    let mut r0 = (x1, z1);
    let mut r1 = xdbl(x1, z1);
    let mid = exp_bits.len() / 2;
    let mut z_mid = mt.one;
    for (idx, &bit) in exp_bits.iter().enumerate() {
        if bit == 0 {
            r1 = xadd(r0.0, r0.1, r1.0, r1.1);
            r0 = xdbl(r0.0, r0.1);
        } else {
            r0 = xadd(r0.0, r0.1, r1.0, r1.1);
            r1 = xdbl(r1.0, r1.1);
        }
        if idx == mid {
            z_mid = r0.1;
        }
    }
    let g = gcd_u64(r0.1, m);
    if g == m {
        gcd_u64(z_mid, m)
    } else {
        g
    }
}

#[inline]
fn ecm_suyama_u128(mt: &Mont128, sigma: u64, exp_bits: &[u8]) -> u128 {
    let m = mt.m;
    let (x1_raw, z1_raw, num_abs, den_odd) = suyama_reduced_consts(sigma);
    let gd = gcd_u128(den_odd as u128, m);
    if gd > 1 {
        return gd;
    }
    let r = (m % (den_odd as u128)) as i64;
    let inv_r = inv_mod_i64(r, den_odd as i64) as u128;
    let t = ((den_odd as u128) - inv_r) % (den_odd as u128);
    let den_inv = (t * m + 1) / (den_odd as u128);
    let num_mod = m - ((num_abs as u128) % m);
    let a24 = mt.mul(mt.to_mont(num_mod), mt.to_mont(den_inv));
    let x1 = mt.to_mont_small(x1_raw);
    let z1 = mt.to_mont_small(z1_raw);

    let xdbl = |x: u128, z: u128| -> (u128, u128) {
        let s = mt.add(x, z);
        let d = mt.sub(x, z);
        let u = mt.mul(s, s);
        let v = mt.mul(d, d);
        let diff = mt.sub(u, v);
        let x2 = mt.mul(u, v);
        let z2 = mt.mul(diff, mt.add(v, mt.mul(a24, diff)));
        (x2, z2)
    };
    let xadd = |xp: u128, zp: u128, xq: u128, zq: u128| -> (u128, u128) {
        let u = mt.mul(mt.sub(xp, zp), mt.add(xq, zq));
        let v = mt.mul(mt.add(xp, zp), mt.sub(xq, zq));
        let upv = mt.add(u, v);
        let umv = mt.sub(u, v);
        (mt.mul(z1, mt.mul(upv, upv)), mt.mul(x1, mt.mul(umv, umv)))
    };

    let mut r0 = (x1, z1);
    let mut r1 = xdbl(x1, z1);
    let mid = exp_bits.len() / 2;
    let mut z_mid = mt.one;
    for (idx, &bit) in exp_bits.iter().enumerate() {
        if bit == 0 {
            r1 = xadd(r0.0, r0.1, r1.0, r1.1);
            r0 = xdbl(r0.0, r0.1);
        } else {
            r0 = xadd(r0.0, r0.1, r1.0, r1.1);
            r1 = xdbl(r1.0, r1.1);
        }
        if idx == mid {
            z_mid = r0.1;
        }
    }
    let g = gcd_u128(r0.1, m);
    if g == m {
        gcd_u128(z_mid, m)
    } else {
        g
    }
}

// Fatorador Híbrido Rápido: Pollard-Brent em Montgomery + Micro-ECM de Suyama!
// Quando `deep_2lp` = true (segundo corte de uma relação 3LP já com 1 primo válido!), usa até 8 curvas + Brent profundo em Mont64!
fn split_composite_ecm(
    m: u128,
    use_ecm: bool,
    deep_2lp: bool,
    ecm_b1_small: &[u8],
    ecm_b1_med: &[u8],
) -> Option<u128> {
    if (m & 1) == 0 {
        return Some(2);
    }
    if m < (1u128 << 63) {
        let m64 = m as u64;
        let mt = Mont64::new(m64);
        if use_ecm && deep_2lp {
            for &(sigma, bits) in &[
                (7u64, ecm_b1_small),
                (11, ecm_b1_med),
                (13, ecm_b1_med),
                (17, ecm_b1_med),
                (19, ecm_b1_med),
                (23, ecm_b1_med),
                (29, ecm_b1_med),
                (31, ecm_b1_med),
            ] {
                let ge = ecm_suyama_u64(&mt, sigma, bits);
                if ge > 1 && ge < m64 {
                    return Some(ge as u128);
                }
            }
        }

        let brent_max = if deep_2lp {
            6144usize
        } else if use_ecm {
            768usize
        } else {
            1536usize
        };
        for c_raw in [1u64, 3u64] {
            let c = if c_raw == 1 { mt.one } else { mt.to_mont(3) };
            let mut y = mt.add(mt.one, mt.one);
            let (mut r, mut g, mut steps) = (1usize, 1u64, 0usize);
            while g == 1 && steps < brent_max {
                let x = y;
                for _ in 0..r {
                    y = mt.add(mt.mul(y, y), c);
                }
                let mut k = 0;
                while k < r && g == 1 && steps < brent_max {
                    let lim = 32.min(r - k);
                    let mut prod = mt.one;
                    for _ in 0..lim {
                        y = mt.add(mt.mul(y, y), c);
                        let diff = mt.sub(x, y);
                        if diff != 0 {
                            prod = mt.mul(prod, diff);
                        }
                    }
                    g = gcd_u64(prod, m64);
                    k += lim;
                    steps += lim;
                }
                r <<= 1;
            }
            if g > 1 && g < m64 {
                return Some(g as u128);
            }
            if g == 1 && !deep_2lp {
                break;
            }
        }
        if !deep_2lp {
            let ge = ecm_suyama_u64(&mt, 7, ecm_b1_small);
            if ge > 1 && ge < m64 {
                return Some(ge as u128);
            }
        }
        return None;
    }

    let mt = Mont128::new(m);
    let c = mt.one;
    let mut y = mt.add(mt.one, mt.one);
    let (mut r, mut g, mut steps) = (1usize, 1u128, 0usize);
    let brent_max = 1280usize;
    while g == 1 && steps < brent_max {
        let x = y;
        for _ in 0..r {
            y = mt.add(mt.mul(y, y), c);
        }
        let mut k = 0;
        while k < r && g == 1 && steps < brent_max {
            let lim = 32.min(r - k);
            let mut prod = mt.one;
            for _ in 0..lim {
                y = mt.add(mt.mul(y, y), c);
                let diff = mt.sub(x, y);
                if diff != 0 {
                    prod = mt.mul(prod, diff);
                }
            }
            g = gcd_u128(prod, m);
            k += lim;
            steps += lim;
        }
        r <<= 1;
    }
    if g > 1 && g < m {
        return Some(g);
    }
    let curves128: &[(u64, &[u8])] = if deep_2lp {
        &[
            (7, ecm_b1_small),
            (11, ecm_b1_med),
            (13, ecm_b1_med),
            (17, ecm_b1_med),
            (19, ecm_b1_med),
            (23, ecm_b1_med),
            (29, ecm_b1_med),
            (31, ecm_b1_med),
        ]
    } else {
        &[(7, ecm_b1_small), (11, ecm_b1_med)]
    };
    for &(sigma, bits) in curves128 {
        let ge = ecm_suyama_u128(&mt, sigma, bits);
        if ge > 1 && ge < m {
            return Some(ge);
        }
    }
    None
}

// Fatora cofator C <= lp_bound^3 em 1, 2 ou 3 primos <= lp_bound via Mont-Brent + Micro-ECM de Suyama!
fn factor_cofactor_lps(
    cof: u128,
    lp_bound: u64,
    lp_bound2: u128,
    use_2lp: bool,
    use_3lp: bool,
    ecm_b1_small: &[u8],
    ecm_b1_med: &[u8],
) -> Option<([u64; 3], usize)> {
    if cof == 1 {
        return Some(([0, 0, 0], 0));
    }
    if cof <= lp_bound as u128 {
        return Some(([cof as u64, 0, 0], 1));
    }
    if !use_2lp {
        return None;
    }
    if is_prime_u128(cof) {
        return None;
    }
    let d1 = split_composite_ecm(cof, use_3lp, false, ecm_b1_small, ecm_b1_med)?;
    let d2 = cof / d1;
    let (a, b) = if d1 <= d2 { (d1, d2) } else { (d2, d1) };

    let a_prime = is_prime_u128(a);
    let b_prime = is_prime_u128(b);

    if a_prime && b_prime {
        if a <= lp_bound as u128 && b <= lp_bound as u128 {
            return Some(([a as u64, b as u64, 0], 2));
        }
        return None;
    }
    if !use_3lp {
        return None;
    }
    if a_prime && !b_prime {
        if a > lp_bound as u128 || b > lp_bound2 {
            return None;
        }
        let s1 = split_composite_ecm(b, true, true, ecm_b1_small, ecm_b1_med)?;
        let s2 = b / s1;
        if s1 <= lp_bound as u128 && s2 <= lp_bound as u128 && is_prime_u128(s1) && is_prime_u128(s2) {
            let mut arr = [a as u64, s1 as u64, s2 as u64];
            arr.sort_unstable();
            return Some((arr, 3));
        }
        return None;
    }
    if b_prime && !a_prime {
        if b > lp_bound as u128 || a > lp_bound2 {
            return None;
        }
        let s1 = split_composite_ecm(a, true, true, ecm_b1_small, ecm_b1_med)?;
        let s2 = a / s1;
        if s1 <= lp_bound as u128 && s2 <= lp_bound as u128 && is_prime_u128(s1) && is_prime_u128(s2) {
            let mut arr = [b as u64, s1 as u64, s2 as u64];
            arr.sort_unstable();
            return Some((arr, 3));
        }
    }
    None
}

#[inline(always)]
fn inv_mod_i64(a: i64, m: i64) -> i64 {
    let (mut u, mut v, mut x, mut y) = (m, ((a % m) + m) % m, 0i64, 1i64);
    while v != 0 {
        let q = u / v;
        let r = u - q * v;
        u = v;
        v = r;
        let nx = x - q * y;
        x = y;
        y = nx;
    }
    if x < 0 { x + m } else { x }
}

fn tonelli_shanks(n_mod_p: u64, p: u64) -> u64 {
    if p == 2 {
        return n_mod_p & 1;
    }
    if (p & 3) == 3 {
        return pow_mod_u64(n_mod_p, (p + 1) >> 2, p);
    }
    let mut q = p - 1;
    let mut s = 0u32;
    while (q & 1) == 0 {
        q >>= 1;
        s += 1;
    }
    let mut z = 2u64;
    while pow_mod_u64(z, (p - 1) >> 1, p) != p - 1 {
        z += 1;
    }
    let mut m = s;
    let mut c = pow_mod_u64(z, q, p);
    let mut t = pow_mod_u64(n_mod_p, q, p);
    let mut r = pow_mod_u64(n_mod_p, (q + 1) >> 1, p);
    while t != 1 {
        let mut i = 1u32;
        let mut tmp = ((t as u128 * t as u128) % p as u128) as u64;
        while tmp != 1 {
            tmp = ((tmp as u128 * tmp as u128) % p as u128) as u64;
            i += 1;
        }
        let b = pow_mod_u64(c, 1u64 << (m - i - 1), p);
        m = i;
        c = ((b as u128 * b as u128) % p as u128) as u64;
        t = ((t as u128 * c as u128) % p as u128) as u64;
        r = ((r as u128 * b as u128) % p as u128) as u64;
    }
    r
}

fn sieve_primes(limit: usize) -> Vec<u32> {
    let mut comp = vec![false; limit + 1];
    let mut out = vec![2u32];
    let mut i = 3;
    while i <= limit {
        if !comp[i] {
            out.push(i as u32);
            if i * i <= limit {
                let mut j = i * i;
                while j <= limit {
                    comp[j] = true;
                    j += 2 * i;
                }
            }
        }
        i += 2;
    }
    out
}

struct SiqsCtx {
    n: BigU,
    kn: BigU,
    kn_low256: [u64; 4],
    sqrt_kn256: [u64; 4],
    k_mult: u64,
    m_half: usize,
    len: usize,
    alloc_len: usize,
    s: usize,
    span_low: usize,
    span_high: usize,
    use_2lp: bool,
    use_3lp: bool,
    sieve_end: usize,
    stride: usize,
    b_l1: usize,
    b8: usize,
    b4: usize,
    b3: usize,
    b2: usize,
    b1: usize,
    f_total: usize,
    p: Vec<u32>,
    p_i32_padded: Vec<i32>,
    fastmod_m: Vec<u64>,
    r: Vec<u32>,
    logp: Vec<u8>,
    lp_bound: u64,
    lp_bound2: u128,
    max_cof: u128,
    ecm_b1_small: Vec<u8>,
    ecm_b1_med: Vec<u8>,
    bias_byte: u8,
    bias4: u32,
    needed: usize,
}

struct RawRel {
    lhs: BigU,
    fb_exp: Vec<u32>,
    lps: [u64; 3],
    lp_len: u8,
}

struct BatchMsg {
    polys: usize,
    items: Vec<RawRel>,
}

fn build_ctx(n: BigU) -> SiqsCtx {
    let primes = sieve_primes(2_500_000);
    let ecm_b1_small = build_ecm_exp_bits(360, &primes);
    let ecm_b1_med = build_ecm_exp_bits(1100, &primes);
    {
        // Auto-teste instantâneo (< 15 us) do motor Mont128 + Micro-ECM de Suyama sobre tripla 3LP!
        let test_3lp = (1_000_003u128) * (10_000_019u128) * (10_000_079u128);
        let (lps, cnt) = factor_cofactor_lps(
            test_3lp, 20_000_000, 400_000_000_000_000, true, true, &ecm_b1_small, &ecm_b1_med,
        )
        .expect("Falha no auto-teste Micro-ECM 3LP");
        assert_eq!((lps, cnt), ([1_000_003, 10_000_019, 10_000_079], 3));
    }
    let ks_cands = [
        1u64, 3, 5, 7, 11, 13, 15, 17, 19, 21, 23, 29, 31, 33, 35, 37, 39, 41, 43,
        47, 51, 53, 55, 57, 59, 61, 65, 67, 69, 71, 73, 77, 79, 83, 85, 87, 89, 91, 93, 95, 97,
    ];
    let mut best_k = 1u64;
    let mut best_score = -1e9f64;
    for &k in &ks_cands {
        let kn = n.mul_u64(k);
        let mut sc = -0.5 * (k as f64).ln();
        match kn.0[0] & 7 {
            1 => sc += 2.0 * std::f64::consts::LN_2,
            5 => sc += 1.0 * std::f64::consts::LN_2,
            _ => sc += 0.5 * std::f64::consts::LN_2,
        }
        for &p in &primes[1..45] {
            let rem = kn.rem_u32(p) as u64;
            if rem == 0 {
                sc += (p as f64).ln() / (p as f64);
            } else if pow_mod_u64(rem, ((p - 1) >> 1) as u64, p as u64) == 1 {
                sc += 2.0 * (p as f64).ln() / ((p - 1) as f64);
            }
        }
        if sc > best_score {
            best_score = sc;
            best_k = k;
        }
    }

    let kn = n.mul_u64(best_k);
    let sq_kn = kn.isqrt();
    let kn_low256 = [kn.0[0], kn.0[1], kn.0[2], kn.0[3]];
    let sqrt_kn256 = [sq_kn.0[0], sq_kn.0[1], sq_kn.0[2], sq_kn.0[3]];

    let bits = kn.bit_len();
    let fb_target = if bits <= 136 {
        310
    } else if bits <= 168 {
        820
    } else if bits <= 198 {
        1650
    } else if bits <= 224 {
        2450
    } else if bits <= 250 {
        4000
    } else if bits <= 268 {
        4800
    } else if bits <= 287 {
        6600
    } else if bits <= 308 {
        8800
    } else if bits <= 324 {
        13000
    } else if bits <= 342 {
        16500
    } else if bits <= 358 {
        23500
    } else {
        31000
    };

    let m_half = if bits <= 168 {
        16384
    } else if bits <= 275 {
        32768
    } else if bits <= 342 {
        65536
    } else if bits <= 358 {
        98304
    } else {
        131072
    };
    let s_len: usize = 2 * m_half;
    let use_2lp = bits >= 220;
    let use_3lp = bits >= 290;

    let approx_g_bits = (bits as f64) / 2.0 + (m_half as f64).log2() - 0.5;
    let log_scale = ((approx_g_bits - 8.0) / 108.0).ceil().max(1.0);

    let mut p_vec = vec![0u32, 2u32];
    let mut r_vec = vec![0u32, 1u32];
    let mut log_vec = vec![0u8, 1u8];

    for &p in &primes[1..] {
        if p_vec.len() >= fb_target {
            break;
        }
        let rem = kn.rem_u32(p) as u64;
        if rem == 0 {
            continue;
        }
        if pow_mod_u64(rem, ((p - 1) >> 1) as u64, p as u64) == 1 {
            p_vec.push(p);
            r_vec.push(tonelli_shanks(rem, p as u64) as u32);
            log_vec.push(((p as f64).log2() / log_scale).round().max(1.0) as u8);
        }
    }

    let sieve_end = p_vec.len();
    let stride = (sieve_end + 31) & !31;
    let mut p_i32_padded = vec![i32::MAX; stride];
    let mut fastmod_m = vec![0u64; sieve_end];

    let lim8 = s_len.div_ceil(8);
    let lim4 = s_len.div_ceil(4);
    let lim3 = s_len.div_ceil(3);
    let lim2 = s_len.div_ceil(2);
    let lim1 = s_len;

    let (mut b_l1, mut b8, mut b4, mut b3, mut b2, mut b1) =
        (sieve_end, sieve_end, sieve_end, sieve_end, sieve_end, sieve_end);
    for i in 2..sieve_end {
        let pu = p_vec[i] as usize;
        p_i32_padded[i] = p_vec[i] as i32;
        fastmod_m[i] = u64::MAX / (p_vec[i] as u64) + 1;
        if i >= SIEVE_START_IDX {
            if b_l1 == sieve_end && pu >= 4096 { b_l1 = i; }
            if b8 == sieve_end && pu >= lim8 { b8 = i; }
            if b4 == sieve_end && pu >= lim4 { b4 = i; }
            if b3 == sieve_end && pu >= lim3 { b3 = i; }
            if b2 == sieve_end && pu >= lim2 { b2 = i; }
            if b1 == sieve_end && pu >= lim1 { b1 = i; }
        }
    }
    b8 = b8.min(b4);
    b_l1 = b_l1.min(b8);
    b4 = b4.min(b3);
    b3 = b3.min(b2);
    b2 = b2.min(b1);

    let mut rem_k = best_k;
    let mut d = 3u64;
    while d <= rem_k {
        if rem_k.is_multiple_of(d) {
            p_vec.push(d as u32);
            r_vec.push(0);
            log_vec.push(1);
            while rem_k.is_multiple_of(d) { rem_k /= d; }
        }
        d += 2;
    }
    let f_total = p_vec.len();
    let max_p = p_vec[sieve_end - 1] as u64;
    let alloc_len = ((3 * s_len + (max_p as usize) + 128) + 31) & !31;

    let lp_mult = if use_3lp {
        if fb_target >= 22000 { 26 } else if fb_target >= 15000 { 28 } else { 32 }
    } else if use_2lp {
        52
    } else {
        128
    };
    let lp_bound = max_p * lp_mult.min(max_p - 1);
    let lp_bound2 = if use_2lp {
        (lp_bound as u128) * (lp_bound as u128)
    } else {
        lp_bound as u128
    };
    let max_cof = if use_3lp {
        lp_bound2 * (lp_bound as u128)
    } else {
        lp_bound2
    };

    let (target_a, _) = kn.mul_u64(2).isqrt().div_rem_u32(m_half as u32);
    let target_a_bits = target_a.bit_len() as f64;
    let s = if bits <= 140 {
        5
    } else if bits <= 172 {
        6
    } else if bits <= 228 {
        7
    } else if bits <= 275 {
        8
    } else if bits <= 312 {
        9
    } else if bits <= 346 {
        10
    } else {
        11
    };
    let ideal_q = 2f64.powf(target_a_bits / (s as f64)) as u32;
    let mut center = 18usize;
    for i in SIEVE_START_IDX..(sieve_end - s - 2) {
        center = i;
        if p_vec[i] >= ideal_q { break; }
    }
    let half_span = (s * 24).max(48);
    let span_low = center.saturating_sub(half_span).max(SIEVE_START_IDX).min(sieve_end - s - 4);
    let span_high = (center + half_span).min(sieve_end - 1).max(span_low + s + 4);

    let mut unsieved_bits = match kn.0[0] & 7 {
        1 => 3.4,
        5 => 2.0,
        _ => 1.0,
    };
    for i in 2..SIEVE_START_IDX.min(sieve_end) {
        let pf = p_vec[i] as f64;
        unsieved_bits += 2.5 * pf.log2() / (pf - 1.0);
    }
    let lpb_bits = (lp_bound as f64).log2();
    let cof_allowance = if use_3lp {
        3.0 * lpb_bits - 6.6
    } else if use_2lp {
        2.0 * lpb_bits + 7.4
    } else {
        lpb_bits + 17.5
    };
    let raw_cut = approx_g_bits - cof_allowance - unsieved_bits;
    let cut = (raw_cut / log_scale).round().clamp(10.0, 112.0) as u8;
    let bias_byte = 128u8.wrapping_sub(cut);
    let bias4 = (bias_byte as u32) * 0x0101_0101u32;

    SiqsCtx {
        n,
        kn,
        kn_low256,
        sqrt_kn256,
        k_mult: best_k,
        m_half,
        len: s_len,
        alloc_len,
        s,
        span_low,
        span_high,
        use_2lp,
        use_3lp,
        sieve_end,
        stride,
        b_l1,
        b8,
        b4,
        b3,
        b2,
        b1,
        f_total,
        p: p_vec,
        p_i32_padded,
        fastmod_m,
        r: r_vec,
        logp: log_vec,
        lp_bound,
        lp_bound2,
        max_cof,
        ecm_b1_small,
        ecm_b1_med,
        bias_byte,
        bias4,
        needed: f_total + 72,
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn gray_update_avx2(
    soln1: &mut [i32],
    soln2: &mut [i32],
    p_padded: &[i32],
    bainv_row: &[i32],
    stride: usize,
    neg: bool,
) {
    assert!(stride.is_multiple_of(8));
    assert!(
        soln1.len() >= stride
            && soln2.len() >= stride
            && p_padded.len() >= stride
            && bainv_row.len() >= stride
    );
    let s1_ptr = soln1.as_mut_ptr();
    let s2_ptr = soln2.as_mut_ptr();
    let p_ptr = p_padded.as_ptr();
    let d_ptr = bainv_row.as_ptr();

    if neg {
        for i in (0..stride).step_by(8) {
            let vp = _mm256_loadu_si256(p_ptr.add(i) as *const __m256i);
            let vd = _mm256_loadu_si256(d_ptr.add(i) as *const __m256i);

            let vs1 = _mm256_loadu_si256(s1_ptr.add(i) as *const __m256i);
            let sum1 = _mm256_add_epi32(vs1, vd);
            let gt1 = _mm256_cmpgt_epi32(vp, sum1);
            let res1 = _mm256_sub_epi32(sum1, _mm256_andnot_si256(gt1, vp));
            _mm256_storeu_si256(s1_ptr.add(i) as *mut __m256i, res1);

            let vs2 = _mm256_loadu_si256(s2_ptr.add(i) as *const __m256i);
            let sum2 = _mm256_add_epi32(vs2, vd);
            let gt2 = _mm256_cmpgt_epi32(vp, sum2);
            let res2 = _mm256_sub_epi32(sum2, _mm256_andnot_si256(gt2, vp));
            _mm256_storeu_si256(s2_ptr.add(i) as *mut __m256i, res2);
        }
    } else {
        let vzero = _mm256_setzero_si256();
        for i in (0..stride).step_by(8) {
            let vp = _mm256_loadu_si256(p_ptr.add(i) as *const __m256i);
            let vd = _mm256_loadu_si256(d_ptr.add(i) as *const __m256i);

            let vs1 = _mm256_loadu_si256(s1_ptr.add(i) as *const __m256i);
            let diff1 = _mm256_sub_epi32(vs1, vd);
            let mask1 = _mm256_cmpgt_epi32(vzero, diff1);
            let res1 = _mm256_add_epi32(diff1, _mm256_and_si256(mask1, vp));
            _mm256_storeu_si256(s1_ptr.add(i) as *mut __m256i, res1);

            let vs2 = _mm256_loadu_si256(s2_ptr.add(i) as *const __m256i);
            let diff2 = _mm256_sub_epi32(vs2, vd);
            let mask2 = _mm256_cmpgt_epi32(vzero, diff2);
            let res2 = _mm256_add_epi32(diff2, _mm256_and_si256(mask2, vp));
            _mm256_storeu_si256(s2_ptr.add(i) as *mut __m256i, res2);
        }
    }
}

#[inline]
fn gray_update_scalar(
    soln1: &mut [i32],
    soln2: &mut [i32],
    p_padded: &[i32],
    bainv_row: &[i32],
    stride: usize,
    neg: bool,
) {
    if neg {
        for i in 0..stride {
            let vp = p_padded[i];
            let vd = bainv_row[i];
            let sum1 = soln1[i].wrapping_add(vd);
            soln1[i] = if sum1 >= vp { sum1.wrapping_sub(vp) } else { sum1 };
            let sum2 = soln2[i].wrapping_add(vd);
            soln2[i] = if sum2 >= vp { sum2.wrapping_sub(vp) } else { sum2 };
        }
    } else {
        for i in 0..stride {
            let vp = p_padded[i];
            let vd = bainv_row[i];
            let diff1 = soln1[i].wrapping_sub(vd);
            soln1[i] = if diff1 < 0 { diff1.wrapping_add(vp) } else { diff1 };
            let diff2 = soln2[i].wrapping_sub(vd);
            soln2[i] = if diff2 < 0 { diff2.wrapping_add(vp) } else { diff2 };
        }
    }
}

#[inline]
fn gray_update(
    soln1: &mut [i32],
    soln2: &mut [i32],
    p_padded: &[i32],
    bainv_row: &[i32],
    stride: usize,
    neg: bool,
) {
    assert!(stride.is_multiple_of(8));
    assert!(
        soln1.len() >= stride
            && soln2.len() >= stride
            && p_padded.len() >= stride
            && bainv_row.len() >= stride
    );
    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") {
            unsafe {
                gray_update_avx2(soln1, soln2, p_padded, bainv_row, stride, neg);
            }
            return;
        }
    }
    gray_update_scalar(soln1, soln2, p_padded, bainv_row, stride, neg);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn extract_sieve_hits_avx2(sieve: &[u8], s_len: usize, hit_indices: &mut Vec<usize>) {
    assert!(sieve.len() >= s_len);
    assert!(s_len.is_multiple_of(32));
    let s_ptr = sieve.as_ptr();
    for off in (0..s_len).step_by(32) {
        let v = _mm256_loadu_si256(s_ptr.add(off) as *const __m256i);
        let mut mask = _mm256_movemask_epi8(v) as u32;
        while mask != 0 {
            let bit = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            hit_indices.push(off + bit);
        }
    }
}

#[inline]
fn extract_sieve_hits(sieve: &[u8], s_len: usize, hit_indices: &mut Vec<usize>) {
    assert!(sieve.len() >= s_len);
    hit_indices.clear();
    #[cfg(target_arch = "x86_64")]
    {
        if s_len.is_multiple_of(32) && std::is_x86_feature_detected!("avx2") {
            unsafe {
                extract_sieve_hits_avx2(sieve, s_len, hit_indices);
            }
            return;
        }
    }
    for (off, &b) in sieve[..s_len].iter().enumerate() {
        if (b & 0x80) != 0 {
            hit_indices.push(off);
        }
    }
}

#[inline(always)]
unsafe fn add_at(ptr: *mut u8, off: usize, lp: u8) {
    let c = ptr.add(off);
    *c = (*c).wrapping_add(lp);
}

#[inline(always)]
unsafe fn run_banded_sieve(ctx: &SiqsCtx, sieve: &mut [u8], soln1: &[i32], soln2: &[i32]) {
    let s_len = ctx.len;
    assert!(sieve.len() >= s_len);
    assert!(soln1.len() >= ctx.sieve_end && soln2.len() >= ctx.sieve_end);
    assert!(
        ctx.p.len() >= ctx.sieve_end
            && ctx.logp.len() >= ctx.sieve_end
            && ctx.fastmod_m.len() >= ctx.sieve_end
    );
    let ptr = sieve.as_mut_ptr();

    // L1-Cache 32 KB Blocked Sieve for high-frequency small primes (p < 4096)
    let mut blk_start = 0usize;
    while blk_start < s_len {
        let blk_end = (blk_start + 32768).min(s_len);
        sieve[blk_start..blk_end].fill(ctx.bias_byte);
        for i in SIEVE_START_IDX..ctx.b_l1 {
            let mut x1 = *soln1.get_unchecked(i) as usize;
            let mut x2 = *soln2.get_unchecked(i) as usize;
            if x1 >= s_len || x2 >= s_len {
                continue;
            }
            let p = *ctx.p.get_unchecked(i) as usize;
            let lp = *ctx.logp.get_unchecked(i);
            if blk_start > 0 {
                if x1 < blk_start {
                    let rem = fast_rem_u32((blk_start - 1 - x1) as u32, p as u32, *ctx.fastmod_m.get_unchecked(i)) as usize;
                    x1 = blk_start + (p - 1 - rem);
                }
                if x2 < blk_start {
                    let rem = fast_rem_u32((blk_start - 1 - x2) as u32, p as u32, *ctx.fastmod_m.get_unchecked(i)) as usize;
                    x2 = blk_start + (p - 1 - rem);
                }
            }
            let p2 = p << 1;
            let p3 = p + p2;
            let p4 = p << 2;
            let p8 = p << 3;
            while x1 + p8 <= blk_end {
                add_at(ptr, x1, lp); add_at(ptr, x1 + p, lp); add_at(ptr, x1 + p2, lp); add_at(ptr, x1 + p3, lp);
                add_at(ptr, x1 + p4, lp); add_at(ptr, x1 + p4 + p, lp); add_at(ptr, x1 + p4 + p2, lp); add_at(ptr, x1 + p4 + p3, lp);
                x1 += p8;
            }
            while x1 < blk_end { add_at(ptr, x1, lp); x1 += p; }

            while x2 + p8 <= blk_end {
                add_at(ptr, x2, lp); add_at(ptr, x2 + p, lp); add_at(ptr, x2 + p2, lp); add_at(ptr, x2 + p3, lp);
                add_at(ptr, x2 + p4, lp); add_at(ptr, x2 + p4 + p, lp); add_at(ptr, x2 + p4 + p2, lp); add_at(ptr, x2 + p4 + p3, lp);
                x2 += p8;
            }
            while x2 < blk_end { add_at(ptr, x2, lp); x2 += p; }
        }
        blk_start = blk_end;
    }

    for i in ctx.b_l1..ctx.b8 {
        let p = *ctx.p.get_unchecked(i) as usize;
        let lp = *ctx.logp.get_unchecked(i);
        let mut x1 = *soln1.get_unchecked(i) as usize;
        let mut x2 = *soln2.get_unchecked(i) as usize;
        let p2 = p << 1;
        let p3 = p + p2;
        let p4 = p << 2;
        let p8 = p << 3;

        while x1 + p8 <= s_len {
            add_at(ptr, x1, lp); add_at(ptr, x1 + p, lp); add_at(ptr, x1 + p2, lp); add_at(ptr, x1 + p3, lp);
            add_at(ptr, x1 + p4, lp); add_at(ptr, x1 + p4 + p, lp); add_at(ptr, x1 + p4 + p2, lp); add_at(ptr, x1 + p4 + p3, lp);
            x1 += p8;
        }
        while x1 < s_len { add_at(ptr, x1, lp); x1 += p; }

        while x2 + p8 <= s_len {
            add_at(ptr, x2, lp); add_at(ptr, x2 + p, lp); add_at(ptr, x2 + p2, lp); add_at(ptr, x2 + p3, lp);
            add_at(ptr, x2 + p4, lp); add_at(ptr, x2 + p4 + p, lp); add_at(ptr, x2 + p4 + p2, lp); add_at(ptr, x2 + p4 + p3, lp);
            x2 += p8;
        }
        while x2 < s_len { add_at(ptr, x2, lp); x2 += p; }
    }

    for i in ctx.b8..ctx.b4 {
        let p = *ctx.p.get_unchecked(i) as usize;
        let lp = *ctx.logp.get_unchecked(i);
        let x1 = *soln1.get_unchecked(i) as usize;
        let x2 = *soln2.get_unchecked(i) as usize;
        let p2 = p << 1; let p3 = p + p2; let p4 = p << 2;
        add_at(ptr, x1, lp); add_at(ptr, x1 + p, lp); add_at(ptr, x1 + p2, lp); add_at(ptr, x1 + p3, lp);
        add_at(ptr, x1 + p4, lp); add_at(ptr, x1 + p4 + p, lp); add_at(ptr, x1 + p4 + p2, lp); add_at(ptr, x1 + p4 + p3, lp);
        add_at(ptr, x2, lp); add_at(ptr, x2 + p, lp); add_at(ptr, x2 + p2, lp); add_at(ptr, x2 + p3, lp);
        add_at(ptr, x2 + p4, lp); add_at(ptr, x2 + p4 + p, lp); add_at(ptr, x2 + p4 + p2, lp); add_at(ptr, x2 + p4 + p3, lp);
    }

    for i in ctx.b4..ctx.b3 {
        let p = *ctx.p.get_unchecked(i) as usize;
        let lp = *ctx.logp.get_unchecked(i);
        let x1 = *soln1.get_unchecked(i) as usize;
        let x2 = *soln2.get_unchecked(i) as usize;
        let p2 = p << 1; let p3 = p + p2;
        add_at(ptr, x1, lp); add_at(ptr, x1 + p, lp); add_at(ptr, x1 + p2, lp); add_at(ptr, x1 + p3, lp);
        add_at(ptr, x2, lp); add_at(ptr, x2 + p, lp); add_at(ptr, x2 + p2, lp); add_at(ptr, x2 + p3, lp);
    }

    for i in ctx.b3..ctx.b2 {
        let p = *ctx.p.get_unchecked(i) as usize;
        let lp = *ctx.logp.get_unchecked(i);
        let x1 = *soln1.get_unchecked(i) as usize;
        let x2 = *soln2.get_unchecked(i) as usize;
        let p2 = p << 1;
        add_at(ptr, x1, lp); add_at(ptr, x1 + p, lp); add_at(ptr, x1 + p2, lp);
        add_at(ptr, x2, lp); add_at(ptr, x2 + p, lp); add_at(ptr, x2 + p2, lp);
    }

    for i in ctx.b2..ctx.b1 {
        let p = *ctx.p.get_unchecked(i) as usize;
        let lp = *ctx.logp.get_unchecked(i);
        let x1 = *soln1.get_unchecked(i) as usize;
        let x2 = *soln2.get_unchecked(i) as usize;
        add_at(ptr, x1, lp); add_at(ptr, x1 + p, lp);
        add_at(ptr, x2, lp); add_at(ptr, x2 + p, lp);
    }

    for i in ctx.b1..ctx.sieve_end {
        let lp = *ctx.logp.get_unchecked(i);
        let x1 = *soln1.get_unchecked(i) as usize;
        let x2 = *soln2.get_unchecked(i) as usize;
        add_at(ptr, x1, lp);
        add_at(ptr, x2, lp);
    }
}

#[inline]
fn emit_cofactor_rel(
    ctx: &SiqsCtx,
    cof: u128,
    fb_exp: Vec<u32>,
    a: &BigU,
    x_abs: u64,
    x_neg: bool,
    b: &BigU,
    b_neg: bool,
    items: &mut Vec<RawRel>,
) {
    let Some((raw_lps, raw_len)) = factor_cofactor_lps(
        cof,
        ctx.lp_bound,
        ctx.lp_bound2,
        ctx.use_2lp,
        ctx.use_3lp,
        &ctx.ecm_b1_small,
        &ctx.ecm_b1_med,
    ) else {
        return;
    };

    let ax = a.mul_u64(x_abs);
    let (ax_plus_b, ax_neg) = signed_add(ax, x_neg, *b, b_neg);
    let (_, rem_lhs) = BigU::div_rem(&ax_plus_b, &ctx.n);
    let mut lhs = if ax_neg && !rem_lhs.is_zero() {
        ctx.n.sub(&rem_lhs)
    } else {
        rem_lhs
    };

    // Cancel any duplicate large prime pairs (q^2) directly into lhs!
    let mut lps = [0u64; 3];
    let mut lp_len = 0usize;
    if raw_len == 1 {
        lps[0] = raw_lps[0];
        lp_len = 1;
    } else if raw_len == 2 {
        if raw_lps[0] == raw_lps[1] {
            let inv = BigU::mod_inverse(&BigU::from_u64(raw_lps[0]), &ctx.n);
            lhs = BigU::mul_mod(&lhs, &inv, &ctx.n);
        } else {
            lps[0] = raw_lps[0];
            lps[1] = raw_lps[1];
            lp_len = 2;
        }
    } else if raw_len == 3 {
        if raw_lps[0] == raw_lps[1] {
            let inv = BigU::mod_inverse(&BigU::from_u64(raw_lps[0]), &ctx.n);
            lhs = BigU::mul_mod(&lhs, &inv, &ctx.n);
            lps[0] = raw_lps[2];
            lp_len = 1;
        } else if raw_lps[1] == raw_lps[2] {
            let inv = BigU::mod_inverse(&BigU::from_u64(raw_lps[1]), &ctx.n);
            lhs = BigU::mul_mod(&lhs, &inv, &ctx.n);
            lps[0] = raw_lps[0];
            lp_len = 1;
        } else {
            lps = raw_lps;
            lp_len = 3;
        }
    }

    items.push(RawRel {
        lhs,
        fb_exp,
        lps,
        lp_len: lp_len as u8,
    });
}

fn worker_loop(ctx: &SiqsCtx, worker_idx: usize, stop: &AtomicBool, tx: mpsc::Sender<BatchMsg>) {
    let stride = ctx.stride;
    let s_len = ctx.len;
    let sentinel = s_len as i32;

    let mut sieve = vec![0u8; ctx.alloc_len];
    let mut soln1 = vec![sentinel; stride];
    let mut soln2 = vec![sentinel; stride];
    let mut bainv = vec![0i32; ctx.s * stride];
    let mut in_a = vec![false; ctx.sieve_end];
    let mut hit_indices: Vec<usize> = Vec::with_capacity(128);

    let mut rng = ((ctx.n.0[0] as u32) ^ ((worker_idx as u32 + 1).wrapping_mul(0x9e3779b9))) | 1;
    let mut next_rand = || {
        rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5;
        rng as usize
    };

    let num_polys = 1usize << (ctx.s - 1).min(18);
    let pool_len = ctx.span_high - ctx.span_low + 1;

    while !stop.load(Ordering::Relaxed) {
        in_a.fill(false);
        let mut chosen = Vec::with_capacity(ctx.s);
        while chosen.len() < ctx.s {
            let idx = ctx.span_low + (next_rand() % pool_len);
            if !in_a[idx] { in_a[idx] = true; chosen.push(idx); }
        }
        chosen.sort_unstable();

        let mut a = BigU::ONE;
        for &idx in &chosen { a = a.mul_u64(ctx.p[idx] as u64); }

        let mut big_b = Vec::with_capacity(ctx.s);
        let mut two_big_b = Vec::with_capacity(ctx.s);
        let mut gammas = Vec::with_capacity(ctx.s);
        for &idx in &chosen {
            let q = ctx.p[idx];
            let (aj, _) = a.div_rem_u32(q);
            let q64 = q as i64;
            let mut gamma = (ctx.r[idx] as i64 * inv_mod_i64(aj.rem_u32(q) as i64, q64)) % q64;
            if gamma > (q64 >> 1) { gamma = q64 - gamma; }
            let bj = aj.mul_u64(gamma as u64);
            two_big_b.push(bj.mul_u64(2));
            big_b.push(bj);
            gammas.push(gamma as u64);
        }

        let mut b = BigU::ZERO;
        let mut b_neg = false;
        for bj in &big_b { b = b.add(bj); }

        let b_sq = BigU::mul_low(&b, &b);
        let (mut c_abs, mut c_neg) = if b_sq.cmp_val(&ctx.kn) != std::cmp::Ordering::Less {
            (BigU::div_rem(&b_sq.sub(&ctx.kn), &a).0, false)
        } else {
            (BigU::div_rem(&ctx.kn.sub(&b_sq), &a).0, true)
        };

        for i in 2..ctx.sieve_end {
            if in_a[i] {
                soln1[i] = sentinel; soln2[i] = sentinel;
                for j in 1..ctx.s { bainv[j * stride + i] = 0; }
                continue;
            }
            let p_u32 = ctx.p[i];
            let p = p_u32 as i64;
            let inv = inv_mod_i64(a.rem_u32(p_u32) as i64, p);
            for j in 1..ctx.s {
                bainv[j * stride + i] = (((two_big_b[j].rem_u32(p_u32) as i64) * inv) % p) as i32;
            }
            let b_mp = b.rem_u32(p_u32) as i64;
            let r = ctx.r[i] as i64;
            let m = ctx.m_half as i64;
            soln1[i] = ((((r - b_mp + p) % p) * inv + m) % p) as i32;
            soln2[i] = ((((p - r - b_mp + p) % p) * inv + m) % p) as i32;
        }

        let mut items = Vec::new();
        let mut batch_polys = 0usize;

        for nu in 0..num_polys {
            if stop.load(Ordering::Relaxed) { return; }
            if nu > 0 {
                let ell = nu.trailing_zeros() as usize;
                let idx_j = ell + 1;
                let neg = (((nu ^ (nu >> 1)) >> ell) & 1) != 0;
                let row = idx_j * stride;
                let q_j = ctx.p[chosen[idx_j]];
                let four_gamma = gammas[idx_j] * 4;

                if neg {
                    let (b_mid_abs, b_mid_neg) = signed_sub(b, b_neg, big_b[idx_j], false);
                    let (nb, nneg) = signed_sub(b, b_neg, two_big_b[idx_j], false);
                    b = nb; b_neg = nneg;
                    let delta_abs = b_mid_abs.div_rem_u32(q_j).0.mul_u64(four_gamma);
                    let (nc, nc_neg) = signed_sub(c_abs, c_neg, delta_abs, b_mid_neg);
                    c_abs = nc; c_neg = nc_neg;
                } else {
                    let (b_mid_abs, b_mid_neg) = signed_add(b, b_neg, big_b[idx_j], false);
                    let (nb, nneg) = signed_add(b, b_neg, two_big_b[idx_j], false);
                    b = nb; b_neg = nneg;
                    let delta_abs = b_mid_abs.div_rem_u32(q_j).0.mul_u64(four_gamma);
                    let (nc, nc_neg) = signed_add(c_abs, c_neg, delta_abs, b_mid_neg);
                    c_abs = nc; c_neg = nc_neg;
                }

                gray_update(&mut soln1, &mut soln2, &ctx.p_i32_padded, &bainv[row..row + stride], stride, neg);
                for &c_idx in &chosen { soln1[c_idx] = sentinel; soln2[c_idx] = sentinel; }
            }
            batch_polys += 1;

            unsafe {
                run_banded_sieve(ctx, &mut sieve, &soln1, &soln2);
            }
            extract_sieve_hits(&sieve, s_len, &mut hit_indices);

            for &idx in &hit_indices {
                let x_abs = idx.abs_diff(ctx.m_half) as u64;
                let x_neg = idx < ctx.m_half;
                let t1 = a.mul_u64(x_abs * x_abs);
                let t2 = b.mul_u64(x_abs << 1);
                let (t12, t12_neg) = signed_add(t1, false, t2, b_neg ^ x_neg);
                let (gx_big, g_neg) = signed_add(t12, t12_neg, c_abs, c_neg);
                if gx_big.is_zero() || gx_big.active_limbs() > 4 { continue; }

                let mut gx = SmallGx::from_u256([gx_big.0[0], gx_big.0[1], gx_big.0[2], gx_big.0[3]]);
                let mut exp: Vec<u32> = Vec::with_capacity(24);
                if g_neg { exp.push(1); }
                let pow2 = gx.strip_zeros_2();
                if pow2 > 0 { exp.push((1u32 << 10) | pow2); }

                let idx_u32 = idx as u32;
                unsafe {
                    for &c_idx in &chosen {
                        let p = *ctx.p.get_unchecked(c_idx);
                        let extra = if !gx.is_one() { gx.div_out_u32(p) } else { 0 };
                        exp.push(((c_idx as u32) << 10) | (1 + extra));
                    }
                    for i in 2..ctx.sieve_end {
                        if gx.is_one() { break; }
                        if *in_a.get_unchecked(i) { continue; }
                        let p = *ctx.p.get_unchecked(i);
                        let rem = fast_rem_u32(idx_u32, p, *ctx.fastmod_m.get_unchecked(i)) as i32;
                        if rem != *soln1.get_unchecked(i) && rem != *soln2.get_unchecked(i) { continue; }
                        let cnt = gx.div_out_u32(p);
                        if cnt > 0 { exp.push(((i as u32) << 10) | cnt); }
                    }
                    for i in ctx.sieve_end..ctx.f_total {
                        if gx.is_one() { break; }
                        let p = *ctx.p.get_unchecked(i);
                        let cnt = gx.div_out_u32(p);
                        if cnt > 0 { exp.push(((i as u32) << 10) | cnt); }
                    }
                }

                if gx.top > 2 { continue; }
                let cof = (gx.w[0] as u128) | ((gx.w[1] as u128) << 64);
                if cof > ctx.max_cof { continue; }
                emit_cofactor_rel(ctx, cof, exp, &a, x_abs, x_neg, &b, b_neg, &mut items);
            }

            if batch_polys >= 64 {
                let send_items = std::mem::take(&mut items);
                if tx.send(BatchMsg { polys: batch_polys, items: send_items }).is_err() { return; }
                batch_polys = 0;
            }
        }
        if batch_polys > 0 {
            let _ = tx.send(BatchMsg { polys: batch_polys, items });
        }
    }
}

#[derive(Clone)]
struct GpuFamilyMeta {
    a: BigU,
    b0: BigU,
    two_big_b: Vec<BigU>,
}

#[inline]
fn write_big_to_u32_slot(dst: &mut [u32], fam: usize, slot: usize, val: &BigU) {
    let base = (fam * SLOTS_PER_FAM + slot) * LIMBS_U32;
    for w in 0..(LIMBS_U32 / 2) {
        let limb = val.0[w];
        dst[base + w * 2] = limb as u32;
        dst[base + w * 2 + 1] = (limb >> 32) as u32;
    }
}

#[inline]
fn write_u256_to_u32_slot(dst: &mut [u32], fam: usize, slot: usize, w: [u64; 4]) {
    let base = (fam * SLOTS_PER_FAM + slot) * LIMBS_U32;
    for i in 0..4 {
        dst[base + i * 2] = w[i] as u32;
        dst[base + i * 2 + 1] = (w[i] >> 32) as u32;
    }
}

struct GpuDonePacket {
    polys: usize,
    metas: Arc<Vec<GpuFamilyMeta>>,
    rels_buf: Arc<Vec<u32>>,
    r_start: usize,
    r_end: usize,
}

fn prepare_gpu_batch(
    ctx: &SiqsCtx,
    batch_families: usize,
    pool_len: usize,
    fam_seq: &mut usize,
    in_a: &mut [bool],
    limbs_host: &mut [u32],
    chosen_host: &mut [u32],
) -> Vec<GpuFamilyMeta> {
    limbs_host.fill(0);
    let mut metas = Vec::with_capacity(batch_families);
    for local_f in 0..batch_families {
        *fam_seq += 1;
        let mut rng = ((ctx.n.0[0] as u32) ^ ((*fam_seq as u32).wrapping_mul(0x9e3779b9))) | 1;
        let mut next_rand = || {
            rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5;
            rng as usize
        };

        in_a.fill(false);
        let mut chosen = Vec::with_capacity(ctx.s);
        while chosen.len() < ctx.s {
            let idx = ctx.span_low + (next_rand() % pool_len);
            if !in_a[idx] { in_a[idx] = true; chosen.push(idx); }
        }
        chosen.sort_unstable();

        let mut a = BigU::ONE;
        for (j, &idx) in chosen.iter().enumerate() {
            a = a.mul_u64(ctx.p[idx] as u64);
            chosen_host[local_f * CHOSEN_STRIDE + j] = idx as u32;
        }

        let mut b0 = BigU::ZERO;
        let mut two_big_b = Vec::with_capacity(ctx.s);
        for (j, &idx) in chosen.iter().enumerate() {
            let q = ctx.p[idx];
            let (aj, _) = a.div_rem_u32(q);
            let q64 = q as i64;
            let mut gamma = (ctx.r[idx] as i64 * inv_mod_i64(aj.rem_u32(q) as i64, q64)) % q64;
            if gamma > (q64 >> 1) { gamma = q64 - gamma; }
            let bj = aj.mul_u64(gamma as u64);
            b0 = b0.add(&bj);
            let two_bj = bj.mul_u64(2);
            if j >= 1 {
                write_big_to_u32_slot(limbs_host, local_f, 1 + j, &two_bj);
            }
            two_big_b.push(two_bj);
        }
        let a_inv256 = inv_u256_odd([a.0[0], a.0[1], a.0[2], a.0[3]]);
        write_big_to_u32_slot(limbs_host, local_f, 0, &a);
        write_big_to_u32_slot(limbs_host, local_f, 1, &b0);
        write_u256_to_u32_slot(limbs_host, local_f, 14, a_inv256);
        metas.push(GpuFamilyMeta { a, b0, two_big_b });
    }
    metas
}

fn gpu_producer_thread(
    ctx: Arc<SiqsCtx>,
    stop: Arc<AtomicBool>,
    gpu_done: Arc<AtomicBool>,
    queue: Arc<(Mutex<VecDeque<GpuDonePacket>>, Condvar)>,
    post_threads: usize,
    fallback_tx: mpsc::Sender<BatchMsg>,
) {
    let poly_shift = (ctx.s - 1).min(12) as u32;
    let batch_families = if poly_shift >= 10 { 32 } else if poly_shift >= 8 { 64 } else { 128 };
    let cuda = match CudaSiqsEngine::try_init(
        &ctx.p,
        SIEVE_START_IDX,
        ctx.sieve_end,
        ctx.len,
        &ctx.r[..ctx.sieve_end],
        &ctx.logp[..ctx.sieve_end],
        ctx.stride,
        ctx.s,
        batch_families,
        ctx.kn_low256,
        ctx.sqrt_kn256,
        ctx.lp_bound,
        ctx.max_cof,
    ) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("\n[Aviso GPU CUDA]: {e} — convertendo threads para CPU AVX2.");
            gpu_done.store(true, Ordering::Release);
            queue.1.notify_all();
            worker_loop(&ctx, 99, &stop, fallback_tx);
            return;
        }
    };

    let pool_len = ctx.span_high - ctx.span_low + 1;
    let mut limbs_cur = vec![0u32; batch_families * SLOTS_PER_FAM * LIMBS_U32];
    let mut chosen_cur = vec![0u32; batch_families * CHOSEN_STRIDE];
    let mut limbs_nxt = vec![0u32; batch_families * SLOTS_PER_FAM * LIMBS_U32];
    let mut chosen_nxt = vec![0u32; batch_families * CHOSEN_STRIDE];
    let mut in_a = vec![false; ctx.sieve_end];
    let mut fam_seq = 1_000_000usize;

    let mut metas_cur = prepare_gpu_batch(
        &ctx, batch_families, pool_len, &mut fam_seq, &mut in_a, &mut limbs_cur, &mut chosen_cur,
    );
    if cuda
        .launch_sieve_async(
            batch_families,
            &limbs_cur,
            &chosen_cur,
            ctx.len as u32,
            ctx.m_half as u32,
            SIEVE_START_IDX as u32,
            poly_shift,
            ctx.bias4,
        )
        .is_err()
    {
        gpu_done.store(true, Ordering::Release);
        queue.1.notify_all();
        return;
    }

    while !stop.load(Ordering::Relaxed) {
        // Overlap CPU preparation of NEXT batch while GPU executes init + sieve_gray_extract!
        let metas_nxt = prepare_gpu_batch(
            &ctx, batch_families, pool_len, &mut fam_seq, &mut in_a, &mut limbs_nxt, &mut chosen_nxt,
        );

        let mut rels_buf = Vec::new();
        let Ok((done_polys, valid_rels)) = cuda.finish_batch(
            batch_families,
            ctx.m_half as u32,
            poly_shift,
            &mut rels_buf,
        ) else {
            break;
        };

        let metas_done = std::mem::replace(&mut metas_cur, metas_nxt);
        std::mem::swap(&mut limbs_cur, &mut limbs_nxt);
        std::mem::swap(&mut chosen_cur, &mut chosen_nxt);

        while !stop.load(Ordering::Relaxed) {
            let (lock, _) = &*queue;
            if lock.lock().unwrap().len() <= post_threads * 6 {
                break;
            }
            thread::yield_now();
        }

        if !stop.load(Ordering::Relaxed)
            && cuda
                .launch_sieve_async(
                    batch_families,
                    &limbs_cur,
                    &chosen_cur,
                    ctx.len as u32,
                    ctx.m_half as u32,
                    SIEVE_START_IDX as u32,
                    poly_shift,
                    ctx.bias4,
                )
                .is_err()
        {
            break;
        }

        let metas_arc = Arc::new(metas_done);
        let rels_arc = Arc::new(rels_buf);
        let chunks = post_threads.max(1);
        let per_chunk = valid_rels.div_ceil(chunks);

        let (lock, cvar) = &*queue;
        let mut q = lock.lock().unwrap();
        if valid_rels == 0 {
            q.push_back(GpuDonePacket {
                polys: done_polys,
                metas: metas_arc,
                rels_buf: rels_arc,
                r_start: 0,
                r_end: 0,
            });
        } else {
            let mut rem_polys = done_polys;
            let active_chunks = valid_rels.div_ceil(per_chunk).max(1);
            for c_idx in 0..chunks {
                let rs = c_idx * per_chunk;
                if rs >= valid_rels { break; }
                let re = (rs + per_chunk).min(valid_rels);
                let share = if c_idx + 1 == active_chunks { rem_polys } else { done_polys / active_chunks };
                rem_polys = rem_polys.saturating_sub(share);
                q.push_back(GpuDonePacket {
                    polys: share,
                    metas: Arc::clone(&metas_arc),
                    rels_buf: Arc::clone(&rels_arc),
                    r_start: rs,
                    r_end: re,
                });
            }
        }
        cvar.notify_all();
    }
    let _ = cuda.finish_batch(batch_families, ctx.m_half as u32, poly_shift, &mut Vec::new());
    gpu_done.store(true, Ordering::Release);
    queue.1.notify_all();
}

fn gpu_post_worker(
    ctx: Arc<SiqsCtx>,
    worker_idx: usize,
    stop: Arc<AtomicBool>,
    gpu_done: Arc<AtomicBool>,
    queue: Arc<(Mutex<VecDeque<GpuDonePacket>>, Condvar)>,
    tx: mpsc::Sender<BatchMsg>,
) {
    let poly_shift = (ctx.s - 1).min(12) as u32;
    let nu_mask = (1u32 << poly_shift) - 1;

    while !stop.load(Ordering::Relaxed) {
        let pkt_opt = {
            let (lock, cvar) = &*queue;
            let mut q = lock.lock().unwrap();
            while q.is_empty() && !stop.load(Ordering::Relaxed) && !gpu_done.load(Ordering::Acquire) {
                q = cvar.wait(q).unwrap();
            }
            q.pop_front()
        };
        let Some(pkt) = pkt_opt else {
            if !stop.load(Ordering::Relaxed) {
                worker_loop(&ctx, 100 + worker_idx, &stop, tx);
            }
            return;
        };

        let mut out = Vec::with_capacity(pkt.r_end.saturating_sub(pkt.r_start));
        for rid in pkt.r_start..pkt.r_end {
            let base = rid * REL_OUT_STRIDE;
            let bid = pkt.rels_buf[base];
            let idx_u32 = pkt.rels_buf[base + 1];
            let c0_lo = pkt.rels_buf[base + 3] as u64;
            let c0_hi = pkt.rels_buf[base + 4] as u64;
            let c1_lo = pkt.rels_buf[base + 5] as u64;
            let c1_hi = pkt.rels_buf[base + 6] as u64;
            let exp_cnt = pkt.rels_buf[base + 7] as usize;

            let c0 = c0_lo | (c0_hi << 32);
            let c1 = c1_lo | (c1_hi << 32);
            let cof = (c0 as u128) | ((c1 as u128) << 64);

            let fam = (bid >> poly_shift) as usize;
            let nu = (bid & nu_mask) as usize;
            let meta = &pkt.metas[fam];

            let mut b_val = meta.b0;
            let mut b_neg = false;
            if nu != 0 {
                let mut tmp_nu = nu;
                let mut j = 1usize;
                while tmp_nu != 0 {
                    if (tmp_nu & 1) != 0 {
                        let (nb, nneg) = signed_sub(b_val, b_neg, meta.two_big_b[j], false);
                        b_val = nb;
                        b_neg = nneg;
                    }
                    tmp_nu >>= 1;
                    j += 1;
                }
            }

            let idx = idx_u32 as usize;
            let x_abs = idx.abs_diff(ctx.m_half) as u64;
            let x_neg = idx < ctx.m_half;
            let exp = pkt.rels_buf[base + 8..base + 8 + exp_cnt].to_vec();

            emit_cofactor_rel(&ctx, cof, exp, &meta.a, x_abs, x_neg, &b_val, b_neg, &mut out);
        }

        if tx.send(BatchMsg { polys: pkt.polys, items: out }).is_err() {
            break;
        }
    }
}

// ==================== PODA DE HIPERGRAFO EM CASCATA (SINGLETONS) ====================
struct PrunedSet {
    alive_rel_indices: Vec<usize>,
    surviving_lps: Vec<u64>,
    lp_remap: HashMap<u64, usize>,
}

fn prune_singletons(raw_rels: &[RawRel]) -> (usize, usize) {
    let mut lp_map: HashMap<u64, u32> = HashMap::with_capacity(raw_rels.len());
    let mut rel_lp_ids: Vec<([u32; 3], u8)> = Vec::with_capacity(raw_rels.len());
    let mut deg: Vec<u32> = Vec::new();

    for r in raw_rels {
        let mut ids = [0u32; 3];
        for k in 0..(r.lp_len as usize) {
            let lp = r.lps[k];
            let next_id = deg.len() as u32;
            let id = *lp_map.entry(lp).or_insert_with(|| {
                deg.push(0);
                next_id
            });
            deg[id as usize] += 1;
            ids[k] = id;
        }
        rel_lp_ids.push((ids, r.lp_len));
    }

    let num_lps = deg.len();
    let mut offsets = vec![0u32; num_lps + 1];
    for (i, &d) in deg.iter().enumerate() {
        offsets[i + 1] = offsets[i] + d;
    }
    let mut adj = vec![0u32; offsets[num_lps] as usize];
    let mut cur = offsets[..num_lps].to_vec();
    for (r_idx, &(ids, len)) in rel_lp_ids.iter().enumerate() {
        for k in 0..(len as usize) {
            let id = ids[k] as usize;
            adj[cur[id] as usize] = r_idx as u32;
            cur[id] += 1;
        }
    }

    let mut alive = vec![true; raw_rels.len()];
    let mut queue: VecDeque<u32> = VecDeque::new();
    for (id, &d) in deg.iter().enumerate() {
        if d == 1 {
            queue.push_back(id as u32);
        }
    }

    while let Some(lp_id) = queue.pop_front() {
        let u = lp_id as usize;
        if deg[u] == 0 {
            continue;
        }
        let start = offsets[u] as usize;
        let end = offsets[u + 1] as usize;
        for &r_u32 in &adj[start..end] {
            let r_idx = r_u32 as usize;
            if alive[r_idx] {
                alive[r_idx] = false;
                let (ids, len) = rel_lp_ids[r_idx];
                for k in 0..(len as usize) {
                    let other = ids[k] as usize;
                    if deg[other] > 0 {
                        deg[other] -= 1;
                        if deg[other] == 1 {
                            queue.push_back(other as u32);
                        }
                    }
                }
                break;
            }
        }
    }

    let rem_rels = alive.iter().filter(|&&b| b).count();
    let rem_lps = deg.iter().filter(|&&d| d >= 2).count();
    (rem_rels, rem_lps)
}

fn build_pruned_matrix(raw_rels: &[RawRel]) -> PrunedSet {
    let mut lp_map: HashMap<u64, u32> = HashMap::with_capacity(raw_rels.len());
    let mut lp_vals: Vec<u64> = Vec::new();
    let mut rel_lp_ids: Vec<([u32; 3], u8)> = Vec::with_capacity(raw_rels.len());
    let mut deg: Vec<u32> = Vec::new();

    for r in raw_rels {
        let mut ids = [0u32; 3];
        for k in 0..(r.lp_len as usize) {
            let lp = r.lps[k];
            let next_id = deg.len() as u32;
            let id = *lp_map.entry(lp).or_insert_with(|| {
                deg.push(0);
                lp_vals.push(lp);
                next_id
            });
            deg[id as usize] += 1;
            ids[k] = id;
        }
        rel_lp_ids.push((ids, r.lp_len));
    }

    let num_lps = deg.len();
    let mut offsets = vec![0u32; num_lps + 1];
    for (i, &d) in deg.iter().enumerate() {
        offsets[i + 1] = offsets[i] + d;
    }
    let mut adj = vec![0u32; offsets[num_lps] as usize];
    let mut cur = offsets[..num_lps].to_vec();
    for (r_idx, &(ids, len)) in rel_lp_ids.iter().enumerate() {
        for k in 0..(len as usize) {
            let id = ids[k] as usize;
            adj[cur[id] as usize] = r_idx as u32;
            cur[id] += 1;
        }
    }

    let mut alive = vec![true; raw_rels.len()];
    let mut queue: VecDeque<u32> = VecDeque::new();
    for (id, &d) in deg.iter().enumerate() {
        if d == 1 {
            queue.push_back(id as u32);
        }
    }

    while let Some(lp_id) = queue.pop_front() {
        let u = lp_id as usize;
        if deg[u] == 0 {
            continue;
        }
        let start = offsets[u] as usize;
        let end = offsets[u + 1] as usize;
        for &r_u32 in &adj[start..end] {
            let r_idx = r_u32 as usize;
            if alive[r_idx] {
                alive[r_idx] = false;
                let (ids, len) = rel_lp_ids[r_idx];
                for k in 0..(len as usize) {
                    let other = ids[k] as usize;
                    if deg[other] > 0 {
                        deg[other] -= 1;
                        if deg[other] == 1 {
                            queue.push_back(other as u32);
                        }
                    }
                }
                break;
            }
        }
    }

    let alive_rel_indices: Vec<usize> = alive
        .iter()
        .enumerate()
        .filter_map(|(idx, &b)| if b { Some(idx) } else { None })
        .collect();

    let mut surviving_lps = Vec::new();
    let mut lp_remap = HashMap::new();
    for (id, &d) in deg.iter().enumerate() {
        if d >= 2 {
            let col_idx = surviving_lps.len();
            surviving_lps.push(lp_vals[id]);
            lp_remap.insert(lp_vals[id], col_idx);
        }
    }

    PrunedSet {
        alive_rel_indices,
        surviving_lps,
        lp_remap,
    }
}

// ==================== BLOCK LANCZOS 64-BIT SOBRE GF(2) (MONTGOMERY 1995) ====================

#[inline]
fn mul_64x64(a: &[u64; 64], b: &[u64; 64]) -> [u64; 64] {
    let mut out = [0u64; 64];
    for i in 0..64 {
        let mut row = a[i];
        let mut acc = 0u64;
        while row != 0 {
            let k = row.trailing_zeros() as usize;
            row &= row - 1;
            acc ^= b[k];
        }
        out[i] = acc;
    }
    out
}

#[inline]
fn mask_cols_64(m: &[u64; 64], mask: u64) -> [u64; 64] {
    let mut out = *m;
    for r in &mut out {
        *r &= mask;
    }
    out
}

// U^T * V (64 x R * R x 64 -> 64 x 64) via fatiamento de 8x256 bytes em cache L1
fn inner_prod_64(u: &[u64], v: &[u64]) -> [u64; 64] {
    let mut buckets = [[0u64; 256]; 8];
    for (&ui, &vi) in u.iter().zip(v.iter()) {
        if ui == 0 || vi == 0 {
            continue;
        }
        buckets[0][(ui & 0xff) as usize] ^= vi;
        buckets[1][((ui >> 8) & 0xff) as usize] ^= vi;
        buckets[2][((ui >> 16) & 0xff) as usize] ^= vi;
        buckets[3][((ui >> 24) & 0xff) as usize] ^= vi;
        buckets[4][((ui >> 32) & 0xff) as usize] ^= vi;
        buckets[5][((ui >> 40) & 0xff) as usize] ^= vi;
        buckets[6][((ui >> 48) & 0xff) as usize] ^= vi;
        buckets[7][((ui >> 56) & 0xff) as usize] ^= vi;
    }
    let mut out = [0u64; 64];
    for b in 0..8 {
        for idx in 1..256usize {
            let val = buckets[b][idx];
            if val == 0 {
                continue;
            }
            let mut bits = idx as u32;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                out[b * 8 + bit] ^= val;
            }
        }
    }
    out
}

// dst[r] ^= (V * M)[r] via tabela LUT 8x256 em cache L1
fn xor_mul_vec_64(dst: &mut [u64], v: &[u64], m: &[u64; 64]) {
    let mut lut = [[0u64; 256]; 8];
    for b in 0..8 {
        for bit in 0..8 {
            let row_val = m[b * 8 + bit];
            let step = 1usize << bit;
            for prev in 0..step {
                lut[b][step | prev] = lut[b][prev] ^ row_val;
            }
        }
    }
    for (d, &vi) in dst.iter_mut().zip(v.iter()) {
        if vi == 0 {
            continue;
        }
        *d ^= lut[0][(vi & 0xff) as usize]
            ^ lut[1][((vi >> 8) & 0xff) as usize]
            ^ lut[2][((vi >> 16) & 0xff) as usize]
            ^ lut[3][((vi >> 24) & 0xff) as usize]
            ^ lut[4][((vi >> 32) & 0xff) as usize]
            ^ lut[5][((vi >> 40) & 0xff) as usize]
            ^ lut[6][((vi >> 48) & 0xff) as usize]
            ^ lut[7][((vi >> 56) & 0xff) as usize];
    }
}

// Seleção exata de submatriz principal invertível T_{S,S} e inversa generalizada W_inv
fn find_nonsingular_sub(t: &[u64; 64], last_s: u64) -> ([u64; 64], u64) {
    let mut order = [0usize; 64];
    let mut k = 0usize;
    for j in 0..64 {
        if ((last_s >> j) & 1) == 0 {
            order[k] = j;
            k += 1;
        }
    }
    for j in 0..64 {
        if ((last_s >> j) & 1) != 0 {
            order[k] = j;
            k += 1;
        }
    }

    // 1. Seleciona base de colunas linearmente independentes S na ordem de prioridade
    let mut basis = [0u64; 64];
    let mut mask_s = 0u64;
    let mut s_cols = Vec::with_capacity(64);
    for &c in &order {
        // Extrai coluna c de T
        let mut col_vec = 0u64;
        for r in 0..64 {
            if ((t[r] >> c) & 1) != 0 {
                col_vec |= 1u64 << r;
            }
        }
        let mut v = col_vec;
        let mut indep = false;
        while v != 0 {
            let b = v.trailing_zeros() as usize;
            if basis[b] == 0 {
                basis[b] = v;
                indep = true;
                break;
            }
            v ^= basis[b];
        }
        if indep {
            mask_s |= 1u64 << c;
            s_cols.push(c);
        }
    }

    if s_cols.is_empty() {
        return ([0u64; 64], 0);
    }

    // 2. Como T é simétrica, T_{S, S} tem posto completo |S| — inverte via Gauss-Jordan com pivoteamento!
    let dim = s_cols.len();
    let mut sub_mat = vec![0u64; dim];
    let mut sub_inv = vec![0u64; dim];
    for (ri, &orig_r) in s_cols.iter().enumerate() {
        let mut row_bits = 0u64;
        for (ci, &orig_c) in s_cols.iter().enumerate() {
            if ((t[orig_r] >> orig_c) & 1) != 0 {
                row_bits |= 1u64 << ci;
            }
        }
        sub_mat[ri] = row_bits;
        sub_inv[ri] = 1u64 << ri;
    }

    for col in 0..dim {
        let bit = 1u64 << col;
        let Some(piv) = (col..dim).find(|&r| (sub_mat[r] & bit) != 0) else {
            return ([0u64; 64], 0);
        };
        sub_mat.swap(col, piv);
        sub_inv.swap(col, piv);
        let p_m = sub_mat[col];
        let p_i = sub_inv[col];
        for r in 0..dim {
            if r != col && (sub_mat[r] & bit) != 0 {
                sub_mat[r] ^= p_m;
                sub_inv[r] ^= p_i;
            }
        }
    }

    let mut winv = [0u64; 64];
    for (ri, &orig_r) in s_cols.iter().enumerate() {
        let mut mapped = 0u64;
        for (ci, &orig_c) in s_cols.iter().enumerate() {
            if ((sub_inv[ri] >> ci) & 1) != 0 {
                mapped |= 1u64 << orig_c;
            }
        }
        winv[orig_r] = mapped;
    }
    (winv, mask_s)
}

fn apply_sym_op(rows_csr: &[u32], row_offs: &[usize], num_cols: usize, v: &[u64], tmp_c: &mut [u64], out: &mut [u64]) {
    let num_rows = v.len();
    assert!(tmp_c.len() >= num_cols);
    assert!(out.len() >= num_rows);
    assert!(row_offs.len() > num_rows);
    assert!(row_offs[num_rows] <= rows_csr.len());
    tmp_c.fill(0);
    for r in 0..num_rows {
        let vr = unsafe { *v.get_unchecked(r) };
        if vr == 0 {
            continue;
        }
        let s = unsafe { *row_offs.get_unchecked(r) };
        let e = unsafe { *row_offs.get_unchecked(r + 1) };
        for idx in s..e {
            let c = unsafe { *rows_csr.get_unchecked(idx) as usize };
            debug_assert!(c < num_cols);
            unsafe { *tmp_c.get_unchecked_mut(c) ^= vr };
        }
    }
    for r in 0..num_rows {
        let s = unsafe { *row_offs.get_unchecked(r) };
        let e = unsafe { *row_offs.get_unchecked(r + 1) };
        let mut acc = 0u64;
        for idx in s..e {
            let c = unsafe { *rows_csr.get_unchecked(idx) as usize };
            acc ^= unsafe { *tmp_c.get_unchecked(c) };
        }
        unsafe { *out.get_unchecked_mut(r) = acc };
    }
}

fn solve_gf2_block_lanczos(num_cols: usize, sparse_rows: &[Vec<u32>], seed_base: u64) -> Vec<Vec<usize>> {
    let num_rows = sparse_rows.len();
    let mut row_offs = Vec::with_capacity(num_rows + 1);
    row_offs.push(0usize);
    for r in sparse_rows {
        row_offs.push(row_offs.last().unwrap() + r.len());
    }
    let mut rows_csr = Vec::with_capacity(*row_offs.last().unwrap());
    for r in sparse_rows {
        rows_csr.extend_from_slice(r);
    }

    for attempt in 0..3u64 {
        let mut rng = seed_base.wrapping_add(attempt.wrapping_mul(0x9e37_79b9_7f4a_7c15)) | 1;
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };

        let mut y = vec![0u64; num_rows];
        for elem in &mut y {
            *elem = next_u64();
        }

        let mut x = vec![0u64; num_rows];
        let mut v_init = vec![0u64; num_rows];
        let mut tmp_c = vec![0u64; num_cols];
        apply_sym_op(&rows_csr, &row_offs, num_cols, &y, &mut tmp_c, &mut v_init);

        let mut v0 = v_init.clone();
        let mut v1 = vec![0u64; num_rows];
        let mut v2 = vec![0u64; num_rows];
        let mut av0 = vec![0u64; num_rows];
        let mut av1 = vec![0u64; num_rows];
        let mut av2 = vec![0u64; num_rows];

        let mut winv1 = [0u64; 64];
        let mut winv2 = [0u64; 64];
        let mut s1 = u64::MAX;
        let max_iters = (num_cols / 56) + 32;

        for iter in 0..max_iters {
            apply_sym_op(&rows_csr, &row_offs, num_cols, &v0, &mut tmp_c, &mut av0);
            if av0.iter().all(|&w| w == 0) {
                break;
            }

            let vt_a_v0 = inner_prod_64(&v0, &av0);
            let (winv0, s0) = find_nonsingular_sub(&vt_a_v0, s1);
            if s0 == 0 {
                break;
            }

            // Atualiza solução acumulada: X ^= V0 * (winv0 * (V0^T * V_init))
            let vt0_vinit = inner_prod_64(&v0, &v_init);
            let coeff_x = mul_64x64(&winv0, &vt0_vinit);
            xor_mul_vec_64(&mut x, &v0, &coeff_x);

            // Ortogonalização exata contra V0*S0, V1*S1 e V2*S2 usando av0, av1 e av2:
            let av0_t_av0 = inner_prod_64(&av0, &av0);
            let not_s0 = !s0;
            let rhs_d = {
                let p1 = mask_cols_64(&av0_t_av0, s0);
                let p2 = mask_cols_64(&vt_a_v0, not_s0);
                let mut r = [0u64; 64];
                for k in 0..64 {
                    r[k] = p1[k] ^ p2[k];
                }
                r
            };
            let mut d_mat = mul_64x64(&winv0, &rhs_d);
            // Soma I * not_s0 na diagonal para manter colunas fora de S0 vivas
            for k in 0..64 {
                if ((not_s0 >> k) & 1) != 0 {
                    d_mat[k] ^= 1u64 << k;
                }
            }

            let mut v_next = vec![0u64; num_rows];
            for r in 0..num_rows {
                v_next[r] = av0[r] & s0;
            }
            xor_mul_vec_64(&mut v_next, &v0, &d_mat);

            if iter >= 1 {
                let av1_t_av0 = mask_cols_64(&inner_prod_64(&av1, &av0), s0);
                let e_mat = mul_64x64(&winv1, &av1_t_av0);
                xor_mul_vec_64(&mut v_next, &v1, &e_mat);
            }
            if iter >= 2 && s1 != u64::MAX {
                let av2_t_av0 = mask_cols_64(&inner_prod_64(&av2, &av0), s0);
                let f_mat = mul_64x64(&winv2, &av2_t_av0);
                xor_mul_vec_64(&mut v_next, &v2, &f_mat);
            }

            std::mem::swap(&mut v2, &mut v1);
            std::mem::swap(&mut v1, &mut v0);
            std::mem::swap(&mut v0, &mut v_next);

            std::mem::swap(&mut av2, &mut av1);
            std::mem::swap(&mut av1, &mut av0);

            winv2 = winv1;
            winv1 = winv0;
            s1 = s0;
        }

        // Extrai vetores nulos exatos da combinação de 128 candidatos Z = [X ^ Y, V0]
        let mut z_lo = vec![0u64; num_rows];
        for r in 0..num_rows {
            z_lo[r] = x[r] ^ y[r];
        }
        let z_hi = v0;

        let mut w_lo = vec![0u64; num_cols];
        let mut w_hi = vec![0u64; num_cols];
        for r in 0..num_rows {
            let zl = z_lo[r];
            let zh = z_hi[r];
            if (zl | zh) == 0 {
                continue;
            }
            for &c in &sparse_rows[r] {
                w_lo[c as usize] ^= zl;
                w_hi[c as usize] ^= zh;
            }
        }

        let mut piv_row = [0u128; 128];
        for c in 0..num_cols {
            let mut w = (w_lo[c] as u128) | ((w_hi[c] as u128) << 64);
            while w != 0 {
                let b = w.trailing_zeros() as usize;
                if piv_row[b] == 0 {
                    piv_row[b] = w;
                    break;
                }
                w ^= piv_row[b];
            }
        }

        let mut deps = Vec::new();
        for f in 0..128 {
            if piv_row[f] != 0 {
                continue;
            }
            let mut u = 1u128 << f;
            for b in (0..f).rev() {
                let pr = piv_row[b];
                if pr != 0 && ((pr & u).count_ones() & 1) != 0 {
                    u |= 1u128 << b;
                }
            }
            let u_lo = u as u64;
            let u_hi = (u >> 64) as u64;
            let mut subset = Vec::new();
            for r in 0..num_rows {
                let bits = ((z_lo[r] & u_lo).count_ones() + (z_hi[r] & u_hi).count_ones()) & 1;
                if bits != 0 {
                    subset.push(r);
                }
            }
            if !subset.is_empty() {
                deps.push(subset);
                if deps.len() >= 64 {
                    break;
                }
            }
        }
        if !deps.is_empty() {
            return deps;
        }
    }
    Vec::new()
}

#[inline]
fn sym_diff_u32(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0usize, 0usize);
    while i < a.len() && j < b.len() {
        let va = unsafe { *a.get_unchecked(i) };
        let vb = unsafe { *b.get_unchecked(j) };
        if va < vb {
            out.push(va);
            i += 1;
        } else if vb < va {
            out.push(vb);
            j += 1;
        } else {
            i += 1;
            j += 1;
        }
    }
    if i < a.len() {
        out.extend_from_slice(&a[i..]);
    }
    if j < b.len() {
        out.extend_from_slice(&b[j..]);
    }
    out
}

#[inline]
fn remove_u32_swap(vec: &mut Vec<u32>, val: u32) {
    if let Some(pos) = vec.iter().position(|&x| x == val) {
        vec.swap_remove(pos);
    }
}

struct CliqueReducedMatrix {
    compact_cols: usize,
    compact_rows: Vec<Vec<u32>>,
    row_histories: Vec<Vec<u32>>,
    direct_deps: Vec<Vec<usize>>,
}

// Fusão Gaussiana Esparsa em cascata de colunas de Primos Grandes de grau 1, 2 e 3 pré-Block Lanczos!
fn reduce_clique_matrix(f_total: usize, num_lps: usize, initial_rows: Vec<Vec<u32>>) -> CliqueReducedMatrix {
    let r0 = initial_rows.len();
    let mut rows = initial_rows;
    let mut orig: Vec<Vec<u32>> = (0..r0).map(|i| vec![i as u32]).collect();
    let mut alive = vec![true; r0];
    let mut lp_rows: Vec<Vec<u32>> = vec![Vec::new(); num_lps];

    for (r, cols) in rows.iter().enumerate() {
        for &c in cols {
            if (c as usize) >= f_total {
                lp_rows[(c as usize) - f_total].push(r as u32);
            }
        }
    }

    let mut q1 = VecDeque::new();
    let mut q2 = VecDeque::new();
    let mut q3 = VecDeque::new();
    for (lp, list) in lp_rows.iter().enumerate() {
        match list.len() {
            1 => q1.push_back(lp),
            2 => q2.push_back(lp),
            3 => q3.push_back(lp),
            _ => {}
        }
    }

    let enqueue_lp = |lp: usize, len: usize, q1: &mut VecDeque<usize>, q2: &mut VecDeque<usize>, q3: &mut VecDeque<usize>| {
        match len {
            1 => q1.push_back(lp),
            2 => q2.push_back(lp),
            3 => q3.push_back(lp),
            _ => {}
        }
    };

    let xor_into_dst = |piv_cols: &[u32],
                        piv_orig: &[u32],
                        dst: usize,
                        rows: &mut [Vec<u32>],
                        orig: &mut [Vec<u32>],
                        lp_rows: &mut [Vec<u32>]| {
        let new_cols = sym_diff_u32(&rows[dst], piv_cols);
        let new_orig = sym_diff_u32(&orig[dst], piv_orig);
        for &c in piv_cols {
            if (c as usize) >= f_total {
                let lp = (c as usize) - f_total;
                if rows[dst].binary_search(&c).is_ok() {
                    remove_u32_swap(&mut lp_rows[lp], dst as u32);
                } else {
                    lp_rows[lp].push(dst as u32);
                }
            }
        }
        rows[dst] = new_cols;
        orig[dst] = new_orig;
    };

    loop {
        if let Some(lp) = q1.pop_front() {
            if lp_rows[lp].len() == 1 {
                let r = lp_rows[lp][0] as usize;
                if alive[r] {
                    alive[r] = false;
                    let r_cols = std::mem::take(&mut rows[r]);
                    orig[r].clear();
                    for &c in &r_cols {
                        if (c as usize) >= f_total {
                            let olp = (c as usize) - f_total;
                            remove_u32_swap(&mut lp_rows[olp], r as u32);
                            enqueue_lp(olp, lp_rows[olp].len(), &mut q1, &mut q2, &mut q3);
                        }
                    }
                }
            }
            continue;
        }

        if let Some(lp) = q2.pop_front() {
            if lp_rows[lp].len() == 2 {
                let r_a = lp_rows[lp][0] as usize;
                let r_b = lp_rows[lp][1] as usize;
                if alive[r_a] && alive[r_b] && r_a != r_b {
                    let (piv, dst) = if rows[r_a].len() <= rows[r_b].len() { (r_a, r_b) } else { (r_b, r_a) };
                    if rows[piv].len() + rows[dst].len() <= 160 {
                        alive[piv] = false;
                        let piv_cols = std::mem::take(&mut rows[piv]);
                        let piv_orig = std::mem::take(&mut orig[piv]);
                        for &c in &piv_cols {
                            if (c as usize) >= f_total {
                                remove_u32_swap(&mut lp_rows[(c as usize) - f_total], piv as u32);
                            }
                        }
                        xor_into_dst(&piv_cols, &piv_orig, dst, &mut rows, &mut orig, &mut lp_rows);
                        for &c in &piv_cols {
                            if (c as usize) >= f_total {
                                let olp = (c as usize) - f_total;
                                enqueue_lp(olp, lp_rows[olp].len(), &mut q1, &mut q2, &mut q3);
                            }
                        }
                    }
                }
            }
            continue;
        }

        if let Some(lp) = q3.pop_front() {
            if lp_rows[lp].len() == 3 {
                let mut tri = [lp_rows[lp][0] as usize, lp_rows[lp][1] as usize, lp_rows[lp][2] as usize];
                if alive[tri[0]] && alive[tri[1]] && alive[tri[2]] && tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
                    tri.sort_by_key(|&r| rows[r].len());
                    let (piv, d1, d2) = (tri[0], tri[1], tri[2]);
                    if rows[piv].len() <= 28 && rows[d1].len() <= 128 && rows[d2].len() <= 128 {
                        alive[piv] = false;
                        let piv_cols = std::mem::take(&mut rows[piv]);
                        let piv_orig = std::mem::take(&mut orig[piv]);
                        for &c in &piv_cols {
                            if (c as usize) >= f_total {
                                remove_u32_swap(&mut lp_rows[(c as usize) - f_total], piv as u32);
                            }
                        }
                        xor_into_dst(&piv_cols, &piv_orig, d1, &mut rows, &mut orig, &mut lp_rows);
                        xor_into_dst(&piv_cols, &piv_orig, d2, &mut rows, &mut orig, &mut lp_rows);
                        for &c in &piv_cols {
                            if (c as usize) >= f_total {
                                let olp = (c as usize) - f_total;
                                enqueue_lp(olp, lp_rows[olp].len(), &mut q1, &mut q2, &mut q3);
                            }
                        }
                    }
                }
            }
            continue;
        }

        break;
    }

    let total_initial_cols = f_total + num_lps;
    let mut col_remap = vec![u32::MAX; total_initial_cols];
    let mut compact_cols = 0usize;
    let mut compact_rows = Vec::new();
    let mut row_histories = Vec::new();
    let mut direct_deps = Vec::new();

    for r in 0..r0 {
        if !alive[r] || orig[r].is_empty() {
            continue;
        }
        if rows[r].is_empty() {
            direct_deps.push(orig[r].iter().map(|&x| x as usize).collect());
            continue;
        }
        let mut mapped = Vec::with_capacity(rows[r].len());
        for &c in &rows[r] {
            let cu = c as usize;
            let mut mc = col_remap[cu];
            if mc == u32::MAX {
                mc = compact_cols as u32;
                col_remap[cu] = mc;
                compact_cols += 1;
            }
            mapped.push(mc);
        }
        mapped.sort_unstable();
        compact_rows.push(mapped);
        row_histories.push(std::mem::take(&mut orig[r]));
    }

    CliqueReducedMatrix {
        compact_cols,
        compact_rows,
        row_histories,
        direct_deps,
    }
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn xor_words_avx2(dst: &mut [u64], src: &[u64], start_w: usize, total_w: usize) {
    assert!(total_w.is_multiple_of(4));
    assert!(dst.len() >= total_w && src.len() >= total_w);
    let aligned_start = start_w & !3;
    let d_ptr = dst.as_mut_ptr();
    let s_ptr = src.as_ptr();
    for k in (aligned_start..total_w).step_by(4) {
        let vd = _mm256_loadu_si256(d_ptr.add(k) as *const __m256i);
        let vs = _mm256_loadu_si256(s_ptr.add(k) as *const __m256i);
        _mm256_storeu_si256(d_ptr.add(k) as *mut __m256i, _mm256_xor_si256(vd, vs));
    }
}

#[inline]
fn xor_words(dst: &mut [u64], src: &[u64], start_w: usize, total_w: usize) {
    let aligned_start = start_w & !3;
    assert!(total_w.is_multiple_of(4));
    assert!(dst.len() >= total_w && src.len() >= total_w);
    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") {
            unsafe {
                xor_words_avx2(dst, src, start_w, total_w);
            }
            return;
        }
    }
    for k in aligned_start..total_w {
        dst[k] ^= src[k];
    }
}

fn solve_gf2_gauss_fallback(num_cols: usize, sparse_rows: &[Vec<u32>]) -> Vec<Vec<usize>> {
    let rel_count = sparse_rows.len();
    let words = (num_cols.div_ceil(64) + 3) & !3;
    let hist_words = (rel_count.div_ceil(64) + 3) & !3;
    let mut mat = vec![0u64; rel_count * words];
    let mut hist = vec![0u64; rel_count * hist_words];
    for (r, cols) in sparse_rows.iter().enumerate() {
        for &c in cols {
            let cu = c as usize;
            mat[r * words + (cu >> 6)] ^= 1u64 << (cu & 63);
        }
        hist[r * hist_words + (r >> 6)] = 1u64 << (r & 63);
    }

    let mut rank = 0usize;
    for col in 0..num_cols {
        if rank >= rel_count { break; }
        let w = col >> 6;
        let mask = 1u64 << (col & 63);
        let Some(piv) = (rank..rel_count).find(|&r| (mat[r * words + w] & mask) != 0) else {
            continue;
        };
        if piv != rank {
            for k in 0..words { mat.swap(piv * words + k, rank * words + k); }
            for k in 0..hist_words { hist.swap(piv * hist_words + k, rank * hist_words + k); }
        }
        let (top_mat, rest_mat) = mat.split_at_mut((rank + 1) * words);
        let p_mat = &top_mat[rank * words..(rank + 1) * words];
        let (top_hist, rest_hist) = hist.split_at_mut((rank + 1) * hist_words);
        let p_hist = &top_hist[rank * hist_words..(rank + 1) * hist_words];

        for r_idx in 0..(rel_count - rank - 1) {
            let r_mat = &mut rest_mat[r_idx * words..(r_idx + 1) * words];
            if (r_mat[w] & mask) != 0 {
                xor_words(r_mat, p_mat, w, words);
                let r_hist = &mut rest_hist[r_idx * hist_words..(r_idx + 1) * hist_words];
                xor_words(r_hist, p_hist, 0, hist_words);
            }
        }
        rank += 1;
    }

    let mut deps = Vec::new();
    for r in rank..rel_count.min(rank + 64) {
        let mut subset = Vec::new();
        for i in 0..rel_count {
            if (hist[r * hist_words + (i >> 6)] & (1u64 << (i & 63))) != 0 {
                subset.push(i);
            }
        }
        if !subset.is_empty() {
            deps.push(subset);
        }
    }
    deps
}

fn print_progress(eff_rels: usize, needed: usize, polys: usize, raw_rels: usize, active_lps: usize, t0: Instant) {
    let dt = t0.elapsed().as_secs_f64().max(1e-3);
    let pct = ((eff_rels as f64) * 100.0 / (needed as f64)).min(100.0);
    let filled = ((pct / 5.0).round() as usize).min(20);
    let bar: String = "#".repeat(filled) + &"-".repeat(20 - filled);
    let rate = (polys as f64) / dt;
    let eta = if eff_rels > 48 && eff_rels < needed {
        let rem_ratio = ((needed - eff_rels) as f64) / (eff_rels as f64);
        format!("~{:.1}s", (dt * rem_ratio).max(0.1))
    } else {
        "--".to_string()
    };
    eprint!(
        "\r  [{bar}] {pct:5.1}% ({eff_rels}/{needed}) | {rate:8.0} pol./s | brutas: {raw_rels} (2-core: {active_lps}) | {dt:5.1}s | ETA: {eta}   "
    );
    let _ = io::stderr().flush();
}

fn factor_siqs(n: BigU, threads: usize, allow_gpu: bool) -> (BigU, BigU, usize, usize, u64) {
    let t_start = Instant::now();
    {
        let mut x = n.isqrt();
        if BigU::mul_low(&x, &x).cmp_val(&n) == std::cmp::Ordering::Less {
            x = x.add_u64(1);
        }
        for _ in 0..128 {
            let x2 = BigU::mul_low(&x, &x);
            let w2 = x2.sub(&n);
            let w = w2.isqrt();
            if BigU::mul_low(&w, &w) == w2 {
                let g = BigU::gcd(x.sub(&w), n);
                if g.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && g.cmp_val(&n) == std::cmp::Ordering::Less {
                    let other = BigU::div_rem(&n, &g).0;
                    return if g.cmp_val(&other) == std::cmp::Ordering::Less { (g, other, 1, 1, 1) } else { (other, g, 1, 1, 1) };
                }
            }
            x = x.add_u64(1);
        }
    }

    let ctx = Arc::new(build_ctx(n));
    let k_mult = ctx.k_mult;
    let lp_mode = if ctx.use_3lp { "3LP" } else if ctx.use_2lp { "2LP" } else { "1LP" };

    let gpu_info = if allow_gpu && n.bit_len() >= 180 {
        CudaSiqsEngine::try_init_info()
    } else {
        None
    };

    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<BatchMsg>();
    let mut handles = Vec::new();
    let gpu_queue = Arc::new((Mutex::new(VecDeque::<GpuDonePacket>::new()), Condvar::new()));

    if let Some((dev_name, sms, maj, min)) = gpu_info {
        let gpu_done = Arc::new(AtomicBool::new(false));
        let post_threads = if ctx.use_3lp {
            3.min(threads / 2).max(1)
        } else {
            2.min(threads / 2).max(1)
        };
        let cpu_sieve_threads = threads.saturating_sub(post_threads + 1).max(2);
        println!(
            "Motor Híbrido Ativo ({lp_mode} + BucketGPU v6 + Micro-ECM + Clique/Lanczos): GPU {} ({} SMs · Compute {}.{}) + {} threads CPU AVX2 + {} pós-GPU!",
            dev_name, sms, maj, min, cpu_sieve_threads, post_threads
        );

        {
            let c = Arc::clone(&ctx);
            let st = Arc::clone(&stop);
            let gd = Arc::clone(&gpu_done);
            let q = Arc::clone(&gpu_queue);
            let sender = tx.clone();
            handles.push(thread::spawn(move || gpu_producer_thread(c, st, gd, q, post_threads, sender)));
        }
        for p_idx in 0..post_threads {
            let c = Arc::clone(&ctx);
            let st = Arc::clone(&stop);
            let gd = Arc::clone(&gpu_done);
            let q = Arc::clone(&gpu_queue);
            let sender = tx.clone();
            handles.push(thread::spawn(move || gpu_post_worker(c, p_idx, st, gd, q, sender)));
        }
        for w in 0..cpu_sieve_threads {
            let c = Arc::clone(&ctx);
            let st = Arc::clone(&stop);
            let sender = tx.clone();
            handles.push(thread::spawn(move || worker_loop(&c, w, &st, sender)));
        }
    } else {
        println!("Motor CPU Ativo ({lp_mode} + Block Lanczos): {threads} threads AVX2 + Bandas Zero-Branch");
        for w in 0..threads {
            let c = Arc::clone(&ctx);
            let st = Arc::clone(&stop);
            let sender = tx.clone();
            handles.push(thread::spawn(move || worker_loop(&c, w, &st, sender)));
        }
    }
    drop(tx);

    let mut raw_rels: Vec<RawRel> = Vec::with_capacity(ctx.needed * 8);
    let mut total_polys = 0usize;
    let mut last_print = Instant::now();
    let mut last_prune = Instant::now();
    let mut eff_rels = 0usize;
    let mut active_lps = 0usize;

    for msg in rx {
        total_polys += msg.polys;
        raw_rels.extend(msg.items);

        let prune_interval_ms = if eff_rels * 2 >= ctx.needed { 100 } else { 300 };
        let should_prune = last_prune.elapsed().as_millis() >= prune_interval_ms
            || (!ctx.use_2lp && raw_rels.len() >= ctx.needed);
        if should_prune {
            let (rem_r, rem_l) = prune_singletons(&raw_rels);
            eff_rels = rem_r.saturating_sub(rem_l);
            active_lps = rem_l;
            last_prune = Instant::now();
        }

        if last_print.elapsed().as_millis() >= 250 || eff_rels >= ctx.needed {
            print_progress(eff_rels, ctx.needed, total_polys, raw_rels.len(), active_lps, t_start);
            last_print = Instant::now();
        }

        if eff_rels >= ctx.needed {
            stop.store(true, Ordering::Relaxed);
            gpu_queue.1.notify_all();
            break;
        }
    }
    for h in handles {
        let _ = h.join();
    }
    eprintln!();

    // ==================== FUSÃO CLIQUE 2-WAY/3-WAY + BLOCK LANCZOS 64-BIT EM GF(2) ====================
    let t_la = Instant::now();
    let pruned = build_pruned_matrix(&raw_rels);
    let num_cols = ctx.f_total + pruned.surviving_lps.len();
    let num_rows = pruned.alive_rel_indices.len();

    let mut sparse_rows: Vec<Vec<u32>> = Vec::with_capacity(num_rows);
    for &orig_idx in &pruned.alive_rel_indices {
        let rel = &raw_rels[orig_idx];
        let mut cols: Vec<u32> = Vec::with_capacity(rel.fb_exp.len() + rel.lp_len as usize);
        for &entry in &rel.fb_exp {
            if (entry & 1) != 0 {
                cols.push(entry >> 10);
            }
        }
        for k in 0..(rel.lp_len as usize) {
            let lp_col = ctx.f_total + pruned.lp_remap[&rel.lps[k]];
            cols.push(lp_col as u32);
        }
        cols.sort_unstable();
        let mut dedup: Vec<u32> = Vec::with_capacity(cols.len());
        let mut idx = 0;
        while idx < cols.len() {
            let c = cols[idx];
            let mut cnt = 1usize;
            while idx + cnt < cols.len() && cols[idx + cnt] == c {
                cnt += 1;
            }
            if (cnt & 1) != 0 {
                dedup.push(c);
            }
            idx += cnt;
        }
        sparse_rows.push(dedup);
    }

    let reduced = reduce_clique_matrix(ctx.f_total, pruned.surviving_lps.len(), sparse_rows);
    eprint!(
        "  Filtragem Clique 2/3-way ({} brutas -> {} 2-core -> matriz {} × {}) · Block Lanczos...",
        raw_rels.len(),
        num_rows,
        reduced.compact_rows.len(),
        reduced.compact_cols
    );
    let _ = io::stderr().flush();

    let mut deps = reduced.direct_deps;
    if deps.len() < 32 && !reduced.compact_rows.is_empty() {
        let compact_deps = if reduced.compact_cols < 1200 {
            solve_gf2_gauss_fallback(reduced.compact_cols, &reduced.compact_rows)
        } else {
            let mut d = solve_gf2_block_lanczos(
                reduced.compact_cols,
                &reduced.compact_rows,
                ctx.n.0[0] ^ 0x517c_c1b7_2722_0a95,
            );
            if d.is_empty() {
                d = solve_gf2_gauss_fallback(reduced.compact_cols, &reduced.compact_rows);
            }
            d
        };

        let mut toggle = vec![false; num_rows];
        for c_sub in compact_deps {
            for &m_row in &c_sub {
                for &orig_r in &reduced.row_histories[m_row] {
                    toggle[orig_r as usize] ^= true;
                }
            }
            let mut expanded = Vec::new();
            for (r, flag) in toggle.iter_mut().enumerate() {
                if *flag {
                    expanded.push(r);
                    *flag = false;
                }
            }
            if !expanded.is_empty() {
                deps.push(expanded);
                if deps.len() >= 64 {
                    break;
                }
            }
        }
    }
    eprintln!(" {} dependências em {:.3} s.", deps.len(), t_la.elapsed().as_secs_f64());

    // ==================== EXTRAÇÃO DA RAIZ QUADRADA ALGÉBRICA ====================
    let mut total_exp = vec![0u32; num_cols];
    for subset in &deps {
        total_exp.fill(0);
        let mut x = BigU::ONE;
        for &local_r in subset {
            let rel = &raw_rels[pruned.alive_rel_indices[local_r]];
            x = BigU::mul_mod(&x, &rel.lhs, &ctx.n);
            for &entry in &rel.fb_exp {
                total_exp[(entry >> 10) as usize] += entry & 0x3ff;
            }
            for k in 0..(rel.lp_len as usize) {
                let lp_col = ctx.f_total + pruned.lp_remap[&rel.lps[k]];
                total_exp[lp_col] += 1;
            }
        }

        let mut y = BigU::ONE;
        for j in 1..ctx.f_total {
            let half = (total_exp[j] >> 1) as u64;
            if half > 0 {
                let term = BigU::pow_mod(BigU::from_u64(ctx.p[j] as u64), BigU::from_u64(half), &ctx.n);
                y = BigU::mul_mod(&y, &term, &ctx.n);
            }
        }
        for (k, &lp_val) in pruned.surviving_lps.iter().enumerate() {
            let half = (total_exp[ctx.f_total + k] >> 1) as u64;
            if half > 0 {
                let term = BigU::pow_mod(BigU::from_u64(lp_val), BigU::from_u64(half), &ctx.n);
                y = BigU::mul_mod(&y, &term, &ctx.n);
            }
        }

        let diff = if x.cmp_val(&y) != std::cmp::Ordering::Less { x.sub(&y) } else { y.sub(&x) };
        let d1 = BigU::gcd(diff, ctx.n);
        if d1.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && d1.cmp_val(&ctx.n) == std::cmp::Ordering::Less {
            let other = BigU::div_rem(&ctx.n, &d1).0;
            return if d1.cmp_val(&other) == std::cmp::Ordering::Less {
                (d1, other, total_polys, num_rows, k_mult)
            } else {
                (other, d1, total_polys, num_rows, k_mult)
            };
        }
        let sum_xy = x.add(&y);
        let d2 = BigU::gcd(sum_xy, ctx.n);
        if d2.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && d2.cmp_val(&ctx.n) == std::cmp::Ordering::Less {
            let other = BigU::div_rem(&ctx.n, &d2).0;
            return if d2.cmp_val(&other) == std::cmp::Ordering::Less {
                (d2, other, total_polys, num_rows, k_mult)
            } else {
                (other, d2, total_polys, num_rows, k_mult)
            };
        }
    }

    panic!("Espaço nulo insuficiente — aumente a folga de relações.");
}

// ==================== MODO NATIVO --automato (ANÉIS, ÓRBITAS & CICLOTÔMICO Φ_r GPU PTX) ====================
#[derive(Clone)]
struct BigDyn(Vec<u64>);

impl BigDyn {
    fn from_bigu(v: &BigU) -> Self {
        let al = v.active_limbs();
        Self(v.0[..al].to_vec())
    }

    fn from_u64(v: u64) -> Self {
        if v == 0 { Self(Vec::new()) } else { Self(vec![v]) }
    }

    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn cmp_val(&self, other: &Self) -> std::cmp::Ordering {
        if self.0.len() != other.0.len() {
            return self.0.len().cmp(&other.0.len());
        }
        for i in (0..self.0.len()).rev() {
            if self.0[i] != other.0[i] {
                return self.0[i].cmp(&other.0[i]);
            }
        }
        std::cmp::Ordering::Equal
    }

    fn mul_u64(&self, m: u64) -> Self {
        if m == 0 || self.0.is_empty() {
            return Self(Vec::new());
        }
        let mut out = Vec::with_capacity(self.0.len() + 1);
        let mut carry = 0u128;
        for &w in &self.0 {
            let p = (w as u128) * (m as u128) + carry;
            out.push(p as u64);
            carry = p >> 64;
        }
        if carry != 0 {
            out.push(carry as u64);
        }
        Self(out)
    }

    fn div_u64(&self, d: u64) -> Self {
        let mut q = vec![0u64; self.0.len()];
        let mut rem = 0u128;
        let dv = d as u128;
        for i in (0..self.0.len()).rev() {
            let cur = (rem << 64) | (self.0[i] as u128);
            q[i] = (cur / dv) as u64;
            rem = cur % dv;
        }
        let mut out = Self(q);
        out.trim();
        out
    }

    fn rem_u64(&self, d: u64) -> u64 {
        let mut rem = 0u128;
        let dv = d as u128;
        for i in (0..self.0.len()).rev() {
            let cur = (rem << 64) | (self.0[i] as u128);
            rem = cur % dv;
        }
        rem as u64
    }

    fn mul(&self, other: &Self) -> Self {
        if self.0.is_empty() || other.0.is_empty() {
            return Self(Vec::new());
        }
        let mut out = vec![0u64; self.0.len() + other.0.len()];
        for (i, &ai) in self.0.iter().enumerate() {
            if ai == 0 { continue; }
            let mut carry = 0u128;
            for (j, &bj) in other.0.iter().enumerate() {
                let s = (out[i + j] as u128) + (ai as u128) * (bj as u128) + carry;
                out[i + j] = s as u64;
                carry = s >> 64;
            }
            out[i + other.0.len()] += carry as u64;
        }
        let mut res = Self(out);
        res.trim();
        res
    }

    fn pow_u32(&self, mut exp: u32) -> Self {
        let mut acc = Self::from_u64(1);
        let mut base = self.clone();
        while exp > 0 {
            if (exp & 1) != 0 {
                acc = acc.mul(&base);
            }
            exp >>= 1;
            if exp > 0 {
                base = base.mul(&base);
            }
        }
        acc
    }
}

fn mod_signed_bigu(val: i64, n: &BigU) -> BigU {
    if val >= 0 {
        let v = BigU::from_u64(val as u64);
        BigU::div_rem(&v, n).1
    } else {
        let v = BigU::from_u64(val.unsigned_abs());
        let rem = BigU::div_rem(&v, n).1;
        if rem.is_zero() { BigU::ZERO } else { n.sub(&rem) }
    }
}

fn jacobi_bigu(a_signed: i64, n_odd: &BigU) -> i32 {
    let mut a = mod_signed_bigu(a_signed, n_odd);
    let mut n = *n_odd;
    let mut result = 1i32;
    while !a.is_zero() {
        while a.is_even() {
            a.shr1();
            let nm8 = n.0[0] & 7;
            if nm8 == 3 || nm8 == 5 {
                result = -result;
            }
        }
        std::mem::swap(&mut a, &mut n);
        if (a.0[0] & 3) == 3 && (n.0[0] & 3) == 3 {
            result = -result;
        }
        a = BigU::div_rem(&a, &n).1;
    }
    if n == BigU::ONE { result } else { 0 }
}

fn pascal_map_48(n: &BigU) -> Option<(usize, BigU)> {
    let mut period = BigU::ONE;
    for k in 2u64..=48 {
        period = period.mul_u64(k);
    }
    let nm1 = n.sub(&BigU::ONE);
    let count = if nm1.cmp_val(&BigU::from_u64(48)) == std::cmp::Ordering::Less {
        nm1.0[0] as usize
    } else {
        48
    };
    let reduced = BigU::div_rem(&nm1, &period).1;
    let mut prev = BigDyn::from_u64(1);
    for idx in 1..=count {
        let k = idx as u32;
        let rem_k = prev.rem_u64(k as u64);
        let res = n.mul_u64(rem_k).div_rem_u32(k).0;
        if !res.is_zero() {
            return Some((idx, res));
        }
        let factor = if reduced.cmp_val(&BigU::from_u64((k - 1) as u64)) != std::cmp::Ordering::Less {
            reduced.sub(&BigU::from_u64((k - 1) as u64))
        } else {
            BigU::ZERO
        };
        let factor_dyn = BigDyn::from_bigu(&factor);
        prev = prev.mul(&factor_dyn).div_u64(k as u64);
    }
    None
}

fn is_small_prime_u32(r: u32) -> bool {
    if r < 2 { return false; }
    if r == 2 { return true; }
    if (r & 1) == 0 { return false; }
    let mut d = 3u32;
    while (d as u64) * (d as u64) <= r as u64 {
        if r.is_multiple_of(d) { return false; }
        d += 2;
    }
    true
}

fn order_mod_r_u32(n: &BigU, r: u32) -> u32 {
    let step = n.rem_u32(r) as u64;
    let rm = r as u64;
    let mut cur = 1u64;
    for k in 1..r {
        cur = (cur * step) % rm;
        if cur == 1 { return k; }
    }
    0
}

fn is_perfect_power_bigu(n: &BigU) -> Option<(BigU, usize)> {
    let bits = n.bit_len();
    for e in 2..bits {
        if e == 2 {
            let root = n.isqrt();
            if BigU::mul_low(&root, &root) == *n && BigU::mul_full(&root, &root).1 <= LIMBS {
                return Some((root, 2));
            }
            continue;
        }
        if !is_small_prime_u32(e as u32) {
            continue;
        }
        let mut lo = BigU::from_u64(2);
        let hi_shift = bits.div_ceil(e);
        let mut hi = BigU::ZERO;
        if hi_shift < LIMBS * 64 {
            hi.0[hi_shift >> 6] = 1u64 << (hi_shift & 63);
        } else {
            hi = *n;
        }
        while lo.cmp_val(&hi) != std::cmp::Ordering::Greater {
            let mut mid = lo.add(&hi);
            mid.shr1();
            // Compute mid^e without overflowing LIMBS
            let mut pow = BigU::ONE;
            let mut overflow = false;
            for _ in 0..e {
                let (full, top) = BigU::mul_full(&pow, &mid);
                if top > LIMBS {
                    overflow = true;
                    break;
                }
                let mut w = [0u64; LIMBS];
                w.copy_from_slice(&full[..LIMBS]);
                pow = BigU(w);
                if pow.cmp_val(n) == std::cmp::Ordering::Greater {
                    overflow = true;
                    break;
                }
            }
            if !overflow && pow == *n {
                return Some((mid, e));
            }
            if overflow || pow.cmp_val(n) == std::cmp::Ordering::Greater {
                hi = mid.sub(&BigU::ONE);
            } else {
                lo = mid.add(&BigU::ONE);
            }
        }
    }
    None
}

fn satisfies_lenstra_exact_dyn(n_dyn: &BigDyn, n_log2: f64, t1_list: &[u32], c: u32) -> bool {
    for &t1 in t1_list {
        let a_box = (t1 as f64).sqrt().floor() as u32;
        let b_box = t1 / (a_box + 1);
        let exp = a_box + b_box;
        let mut approx_log2 = 0.0f64;
        for j in 1..t1 {
            approx_log2 += (((c + j) as f64) / (j as f64)).log2();
        }
        if approx_log2 < (exp as f64) * n_log2 - 2.0 {
            return false;
        }
        let target = n_dyn.pow_u32(exp);
        let mut binom = BigDyn::from_u64(1);
        let mut reached = false;
        for j in 1..t1 {
            binom = binom.mul_u64((c + j) as u64).div_u64(j as u64);
            if binom.cmp_val(&target) == std::cmp::Ordering::Greater {
                reached = true;
                break;
            }
        }
        if !reached && binom.cmp_val(&target) != std::cmp::Ordering::Greater {
            return false;
        }
    }
    true
}

fn run_cpu_cyclotomic_u64(
    n: u64,
    r: usize,
    bases: &[u64],
    threads: usize,
) -> Option<(usize, u32)> {
    let mont = Mont64::new(n);
    let n_bits = 64 - n.leading_zeros();
    let n_mod_r = (n % (r as u64)) as usize;
    let found = Arc::new(AtomicBool::new(false));
    let hit_mutex = Arc::new(Mutex::new(None::<(usize, u32)>));
    let nt = threads.max(1).min(bases.len().max(1));
    let chunk = bases.len().div_ceil(nt);

    thread::scope(|s| {
        for tid in 0..nt {
            let lo = tid * chunk;
            let hi = (lo + chunk).min(bases.len());
            if lo >= hi {
                continue;
            }
            let slice = &bases[lo..hi];
            let found_ref = Arc::clone(&found);
            let hit_ref = Arc::clone(&hit_mutex);
            s.spawn(move || {
                let mut coef = vec![0u64; r];
                let mut tmp = vec![0u64; r];
                for (local_i, &base_val) in slice.iter().enumerate() {
                    if found_ref.load(Ordering::Relaxed) {
                        return;
                    }
                    let a_m = mont.to_mont(base_val);
                    coef.fill(0);
                    coef[0] = a_m;
                    coef[1] = mont.one;

                    for b_idx in 1..n_bits {
                        if (b_idx & 7) == 0 && found_ref.load(Ordering::Relaxed) {
                            return;
                        }
                        tmp.fill(0);
                        for i in 0..r {
                            let ci = coef[i];
                            if ci == 0 {
                                continue;
                            }
                            let c2 = mont.mul(ci, ci);
                            let idx2 = if 2 * i >= r { 2 * i - r } else { 2 * i };
                            tmp[idx2] = mont.add(tmp[idx2], c2);
                            let two_ci = mont.add(ci, ci);
                            for j in (i + 1)..r {
                                let cj = coef[j];
                                if cj == 0 {
                                    continue;
                                }
                                let prod = mont.mul(two_ci, cj);
                                let idx = if i + j >= r { i + j - r } else { i + j };
                                tmp[idx] = mont.add(tmp[idx], prod);
                            }
                        }
                        coef.copy_from_slice(&tmp);

                        let bit = (n >> (n_bits - 1 - b_idx)) & 1;
                        if bit != 0 {
                            let mut prev = coef[r - 1];
                            for j in 0..r {
                                let val = coef[j];
                                let prod = mont.mul(val, a_m);
                                coef[j] = mont.add(prod, prev);
                                prev = val;
                            }
                        }
                    }

                    coef[0] = mont.sub(coef[0], a_m);
                    coef[n_mod_r] = mont.sub(coef[n_mod_r], mont.one);
                    let top = coef[r - 1];
                    for j in 0..(r - 1) {
                        if coef[j] != top {
                            found_ref.store(true, Ordering::Relaxed);
                            let mut g = hit_ref.lock().unwrap();
                            let gid = lo + local_i;
                            if g.is_none_or(|(prev_g, _)| gid < prev_g) {
                                *g = Some((gid, j as u32));
                            }
                            return;
                        }
                    }
                }
            });
        }
    });

    let res = *hit_mutex.lock().unwrap();
    res
}

fn run_cpu_cyclotomic_big(
    n: &BigU,
    r: usize,
    bases: &[u64],
    threads: usize,
) -> Option<(usize, u32)> {
    let n_bits = n.bit_len();
    let n_mod_r = n.rem_u32(r as u32) as usize;
    let found = Arc::new(AtomicBool::new(false));
    let hit_mutex = Arc::new(Mutex::new(None::<(usize, u32)>));
    let nt = threads.max(1).min(bases.len().max(1));
    let chunk = bases.len().div_ceil(nt);

    thread::scope(|s| {
        for tid in 0..nt {
            let lo = tid * chunk;
            let hi = (lo + chunk).min(bases.len());
            if lo >= hi {
                continue;
            }
            let slice = &bases[lo..hi];
            let found_ref = Arc::clone(&found);
            let hit_ref = Arc::clone(&hit_mutex);
            s.spawn(move || {
                let mut coef = vec![BigU::ZERO; r];
                let mut tmp = vec![BigU::ZERO; r];
                for (local_i, &base_val) in slice.iter().enumerate() {
                    if found_ref.load(Ordering::Relaxed) {
                        return;
                    }
                    let a_b = BigU::from_u64(base_val);
                    coef.fill(BigU::ZERO);
                    coef[0] = a_b;
                    coef[1] = BigU::ONE;

                    for b_idx in 1..n_bits {
                        if found_ref.load(Ordering::Relaxed) {
                            return;
                        }
                        tmp.fill(BigU::ZERO);
                        for i in 0..r {
                            let ci = coef[i];
                            if ci.is_zero() {
                                continue;
                            }
                            let c2 = BigU::mul_mod(&ci, &ci, n);
                            let idx2 = if 2 * i >= r { 2 * i - r } else { 2 * i };
                            let s2 = tmp[idx2].add(&c2);
                            tmp[idx2] = if s2.cmp_val(n) != std::cmp::Ordering::Less { s2.sub(n) } else { s2 };
                            let two_ci = {
                                let d = ci.add(&ci);
                                if d.cmp_val(n) != std::cmp::Ordering::Less { d.sub(n) } else { d }
                            };
                            for j in (i + 1)..r {
                                let cj = coef[j];
                                if cj.is_zero() {
                                    continue;
                                }
                                let prod = BigU::mul_mod(&two_ci, &cj, n);
                                let idx = if i + j >= r { i + j - r } else { i + j };
                                let sum = tmp[idx].add(&prod);
                                tmp[idx] = if sum.cmp_val(n) != std::cmp::Ordering::Less { sum.sub(n) } else { sum };
                            }
                        }
                        coef.copy_from_slice(&tmp);

                        let sh = n_bits - 1 - b_idx;
                        let bit = (n.0[sh >> 6] >> (sh & 63)) & 1;
                        if bit != 0 {
                            let mut prev = coef[r - 1];
                            for j in 0..r {
                                let val = coef[j];
                                let prod = BigU::mul_mod(&val, &a_b, n);
                                let sum = prod.add(&prev);
                                coef[j] = if sum.cmp_val(n) != std::cmp::Ordering::Less { sum.sub(n) } else { sum };
                                prev = val;
                            }
                        }
                    }

                    coef[0] = if coef[0].cmp_val(&a_b) != std::cmp::Ordering::Less { coef[0].sub(&a_b) } else { coef[0].add(n).sub(&a_b) };
                    coef[n_mod_r] = if !coef[n_mod_r].is_zero() { coef[n_mod_r].sub(&BigU::ONE) } else { n.sub(&BigU::ONE) };
                    let top = coef[r - 1];
                    for j in 0..(r - 1) {
                        if coef[j] != top {
                            found_ref.store(true, Ordering::Relaxed);
                            let mut g = hit_ref.lock().unwrap();
                            let gid = lo + local_i;
                            if g.is_none_or(|(prev_g, _)| gid < prev_g) {
                                *g = Some((gid, j as u32));
                            }
                            return;
                        }
                    }
                }
            });
        }
    });

    let res = *hit_mutex.lock().unwrap();
    res
}

fn run_automato_primo(n: BigU, threads: usize, allow_gpu: bool) {
    let t_total = Instant::now();
    println!("=== Autômato Primo · Anéis, Órbitas Ortogonais & Anel Ciclotômico Φ_r (GPU PTX + {threads}T) ===");
    println!("Alvo N ({} bits · {} dígitos) = {}", n.bit_len(), n.to_dec().len(), n.to_dec());

    if n.cmp_val(&BigU::from_u64(2)) == std::cmp::Ordering::Less {
        println!("Veredito: FORA DO DOMÍNIO (primalidade definida para inteiros ≥ 2).");
        return;
    }
    if n == BigU::from_u64(2) {
        println!("Veredito: PRIMO (2 é o único primo par).");
        return;
    }
    if n.is_even() {
        let q = BigU::div_rem(&n, &BigU::from_u64(2)).0;
        println!("Veredito: COMPOSTO (par): {} = 2 × {}", n.to_dec(), q.to_dec());
        return;
    }

    // ---- CAMADA 1: Mapa de Pascal em O(1) modulo 48! ----
    let t1 = Instant::now();
    let map_hit = pascal_map_48(&n);
    let dt1 = t1.elapsed().as_secs_f64() * 1000.0;
    if let Some((cell_p, res_val)) = map_hit {
        let cof = BigU::div_rem(&n, &BigU::from_u64(cell_p as u64)).0;
        println!("[Camada 1 · Mapa de Pascal 48!] {dt1:.3} ms → 1ª célula ativa k = {cell_p} (resíduo = {})", res_val.to_dec());
        println!("Veredito: COMPOSTO por Mapa de Pascal em {:.3} ms: {} = {} × {}", t_total.elapsed().as_secs_f64() * 1000.0, n.to_dec(), cell_p, cof.to_dec());
        return;
    } else {
        println!("[Camada 1 · Mapa de Pascal 48!] {dt1:.3} ms → 48 primeiras células internas zeradas.");
    }

    // ---- CAMADA 2: Escada de Órbitas Ortogonais (r = 8 + R_D + MDC no defeito) ----
    let t2 = Instant::now();
    let target8: [(i64, i64); 8] = [(1, 0), (-1, 1), (1, -1), (-1, 0), (-1, 0), (1, -1), (-1, 1), (1, 0)];
    let mut k = n.sub(&BigU::ONE);
    k.shr1();
    let k_bits = k.bit_len();
    let (mut a, mut b) = (BigU::ONE, BigU::ZERO);
    for sh in (0..k_bits).rev() {
        let a2 = BigU::mul_mod(&a, &a, &n);
        let b2 = BigU::mul_mod(&b, &b, &n);
        let b2_2 = { let s = b2.add(&b2); if s.cmp_val(&n) != std::cmp::Ordering::Less { s.sub(&n) } else { s } };
        let na = { let s = a2.add(&b2_2); if s.cmp_val(&n) != std::cmp::Ordering::Less { s.sub(&n) } else { s } };
        let ab = BigU::mul_mod(&a, &b, &n);
        let nb = { let s = ab.add(&ab); if s.cmp_val(&n) != std::cmp::Ordering::Less { s.sub(&n) } else { s } };
        a = na;
        b = nb;
        let bit = (k.0[sh >> 6] >> (sh & 63)) & 1;
        if bit != 0 {
            let two_a = { let s = a.add(&a); if s.cmp_val(&n) != std::cmp::Ordering::Less { s.sub(&n) } else { s } };
            let two_b = { let s = b.add(&b); if s.cmp_val(&n) != std::cmp::Ordering::Less { s.sub(&n) } else { s } };
            let ma = { let s = two_a.add(&two_b); if s.cmp_val(&n) != std::cmp::Ordering::Less { s.sub(&n) } else { s } };
            let mb = { let s = a.add(&two_b); if s.cmp_val(&n) != std::cmp::Ordering::Less { s.sub(&n) } else { s } };
            a = ma;
            b = mb;
        }
    }
    let kmod8 = k.rem_u32(8) as usize;
    let h0 = mod_signed_bigu(target8[kmod8].0, &n);
    let h1 = mod_signed_bigu(target8[kmod8].1, &n);
    let u8 = if a.cmp_val(&h0) != std::cmp::Ordering::Less { a.sub(&h0) } else { a.add(&n).sub(&h0) };
    let v8 = if b.cmp_val(&h1) != std::cmp::Ordering::Less { b.sub(&h1) } else { b.add(&n).sub(&h1) };

    if !u8.is_zero() || !v8.is_zero() {
        let norm_a2 = BigU::mul_mod(&a, &a, &n);
        let norm_2b2 = {
            let b2 = BigU::mul_mod(&b, &b, &n);
            let s = b2.add(&b2);
            if s.cmp_val(&n) != std::cmp::Ordering::Less { s.sub(&n) } else { s }
        };
        let norm = if norm_a2.cmp_val(&norm_2b2) != std::cmp::Ordering::Less { norm_a2.sub(&norm_2b2) } else { norm_a2.add(&n).sub(&norm_2b2) };
        let nm1 = if !norm.is_zero() { norm.sub(&BigU::ONE) } else { n.sub(&BigU::ONE) };
        let np1 = { let s = norm.add(&BigU::ONE); if s == n { BigU::ZERO } else { s } };
        let mut ext_factor = None;
        for cand in [u8, v8, nm1, np1] {
            if !cand.is_zero() {
                let g = BigU::gcd(cand, n);
                if g.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && g.cmp_val(&n) == std::cmp::Ordering::Less {
                    ext_factor = Some(g);
                    break;
                }
            }
        }
        let dt2 = t2.elapsed().as_secs_f64() * 1000.0;
        println!("[Camada 2 · Órbita r = 8 em Z_N[√2]] {dt2:.3} ms → DEFEITO (u={}, v={})", u8.to_dec(), v8.to_dec());
        if let Some(f) = ext_factor {
            let cof = BigU::div_rem(&n, &f).0;
            println!("Veredito: COMPOSTO + FATOR EXTRAÍDO POR MDC DO DEFEITO: {} = {} × {}", n.to_dec(), f.to_dec(), cof.to_dec());
        } else {
            println!("Veredito: COMPOSTO detectado na Órbita r = 8.");
        }
        return;
    }

    // Verifica quadrado perfeito antes de Jacobi
    let sq = n.isqrt();
    if BigU::mul_low(&sq, &sq) == n && BigU::mul_full(&sq, &sq).1 <= LIMBS {
        let dt2 = t2.elapsed().as_secs_f64() * 1000.0;
        println!("[Camada 2 · Órbitas] {dt2:.3} ms → Quadrado perfeito detectado: {} = {}²", n.to_dec(), sq.to_dec());
        return;
    }

    // Seleciona discriminante D ortogonal pela sequência de Selfridge tal que (D/N) = -1
    let mut m_val = 5i64;
    let (d_sel, q_sel) = loop {
        let rt = (m_val as f64).sqrt() as i64;
        if rt * rt != m_val {
            let d = if (m_val % 4) == 1 { m_val } else { -m_val };
            let q = (1 - d) / 4;
            let gd = BigU::gcd(BigU::from_u64(d.unsigned_abs()), n);
            if gd.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && gd.cmp_val(&n) == std::cmp::Ordering::Less {
                let cof = BigU::div_rem(&n, &gd).0;
                println!("[Camada 2 · Órbita Ortogonal R_D] r=8 silenciou, mas MDC(D={}, N) revelou fator {} × {}!", d, gd.to_dec(), cof.to_dec());
                return;
            }
            let gq = if q != 0 { BigU::gcd(BigU::from_u64(q.unsigned_abs()), n) } else { BigU::ONE };
            if gq.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && gq.cmp_val(&n) == std::cmp::Ordering::Less {
                let cof = BigU::div_rem(&n, &gq).0;
                println!("[Camada 2 · Órbita Ortogonal R_D] r=8 silenciou, mas MDC(Q={}, N) revelou fator {} × {}!", q, gq.to_dec(), cof.to_dec());
                return;
            }
            if gd == BigU::ONE && gq == BigU::ONE && jacobi_bigu(d, &n) == -1 {
                break (d, q);
            }
        }
        m_val += 2;
    };

    let q_mod = mod_signed_bigu(q_sel, &n);
    let neg_q_mod = if q_mod.is_zero() { BigU::ZERO } else { n.sub(&q_mod) };
    let n_bits = n.bit_len();
    let (mut c0, mut c1) = (BigU::ZERO, BigU::ONE);
    for sh in (0..(n_bits - 1)).rev() {
        let c0_sq = BigU::mul_mod(&c0, &c0, &n);
        let c1_sq = BigU::mul_mod(&c1, &c1, &n);
        let q_c1sq = BigU::mul_mod(&q_mod, &c1_sq, &n);
        let nc0 = if c0_sq.cmp_val(&q_c1sq) != std::cmp::Ordering::Less { c0_sq.sub(&q_c1sq) } else { c0_sq.add(&n).sub(&q_c1sq) };
        let c0c1 = BigU::mul_mod(&c0, &c1, &n);
        let nc1_pre = c0c1.add(&c0c1).add(&c1_sq);
        let nc1 = BigU::div_rem(&nc1_pre, &n).1;
        c0 = nc0;
        c1 = nc1;
        let bit = (n.0[sh >> 6] >> (sh & 63)) & 1;
        if bit != 0 {
            let mc0 = BigU::mul_mod(&neg_q_mod, &c1, &n);
            let sum = c0.add(&c1);
            let mc1 = if sum.cmp_val(&n) != std::cmp::Ordering::Less { sum.sub(&n) } else { sum };
            c0 = mc0;
            c1 = mc1;
        }
    }

    let ud = if !c0.is_zero() { c0.sub(&BigU::ONE) } else { n.sub(&BigU::ONE) };
    let target_c1 = n.sub(&BigU::ONE);
    let vd = if c1.cmp_val(&target_c1) != std::cmp::Ordering::Less { c1.sub(&target_c1) } else { c1.add(&n).sub(&target_c1) };
    let dt2 = t2.elapsed().as_secs_f64() * 1000.0;

    if !ud.is_zero() || !vd.is_zero() {
        let mut ext_factor = None;
        for cand in [ud, vd, c0] {
            if !cand.is_zero() {
                let g = BigU::gcd(cand, n);
                if g.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && g.cmp_val(&n) == std::cmp::Ordering::Less {
                    ext_factor = Some(g);
                    break;
                }
            }
        }
        println!("[Camada 2 · Escada de Órbitas] {dt2:.3} ms → r=8 silenciou, MAS Órbita Ortogonal R_D (D={d_sel}, Q={q_sel}) pegou DEFEITO ({}, {})!", ud.to_dec(), vd.to_dec());
        if let Some(f) = ext_factor {
            let cof = BigU::div_rem(&n, &f).0;
            println!("Veredito: COMPOSTO + FATOR EXTRAÍDO POR MDC DA ÓRBITA R_D: {} = {} × {}", n.to_dec(), f.to_dec(), cof.to_dec());
        } else {
            println!("Veredito: COMPOSTO (pseudoprimo/Carmichael capturado na Órbita R_D!).");
        }
        return;
    }
    println!("[Camada 2 · Escada de Órbitas] {dt2:.3} ms → Dupla ressonância (0, 0) em r=8 e R_D (D={d_sel}, (D/N)=-1).");

    // ---- CAMADA 3: Prova Determinística Incondicional no Anel Ciclotômico Φ_r(X) ----
    let t3 = Instant::now();
    if let Some((base, exp)) = is_perfect_power_bigu(&n) {
        let dt3 = t3.elapsed().as_secs_f64() * 1000.0;
        println!("[Camada 3 · Ciclotômico] {dt3:.3} ms → Potência perfeita detectada: {}^{}", base.to_dec(), exp);
        return;
    }

    let nm1 = n.sub(&BigU::ONE);
    let l_bits = nm1.bit_len() as u64;
    let l2 = (l_bits * l_bits) as u32;
    let mut r_ref = (l2 + 2).max(3);
    if (r_ref & 1) == 0 && r_ref > 2 { r_ref += 1; }
    while !(is_small_prime_u32(r_ref)
        && BigU::gcd(BigU::from_u64(r_ref as u64), n) == BigU::ONE
        && order_mod_r_u32(&n, r_ref) > l2)
    {
        r_ref += if r_ref == 2 { 1 } else { 2 };
    }

    let n_dyn = BigDyn::from_bigu(&n);
    let n_log2 = (n_bits as f64) - 1.0 + (if n_bits >= 64 {
        ((n.0[(n_bits - 1) >> 6] as f64).log2() - ((n_bits - 1) & 63) as f64).clamp(-1.0, 1.0)
    } else {
        0.0
    });
    let max_check = r_ref.min(256);

    let mut best: Option<(u64, u32, u32, u32)> = None; // (cost, r, order, ell)
    let mut cands = Vec::new();
    for r in 3..=max_check {
        if is_small_prime_u32(r) {
            cands.push(r);
        }
    }
    if r_ref > max_check {
        cands.push(r_ref);
    }

    for r in cands {
        if BigU::from_u64(r as u64).cmp_val(&n) != std::cmp::Ordering::Less {
            best = Some((0, r, 1, 0));
            break;
        }
        if BigU::gcd(BigU::from_u64(r as u64), n) != BigU::ONE {
            best = Some((0, r, 1, 0));
            break;
        }
        let t = order_mod_r_u32(&n, r);
        if t < 2 {
            continue;
        }
        let mut t1_list = Vec::new();
        let mut t1 = t;
        while t1 < r {
            if (r - 1) % t1 == 0 {
                t1_list.push(t1);
            }
            t1 += t;
        }
        if t1_list.is_empty() {
            continue;
        }
        let max_c = 60_000u32;
        if !satisfies_lenstra_exact_dyn(&n_dyn, n_log2, &t1_list, max_c) {
            continue;
        }
        let (mut lo, mut hi) = (2u32, max_c);
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if satisfies_lenstra_exact_dyn(&n_dyn, n_log2, &t1_list, mid) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        let ell = lo - 1;
        let bases_est = ell.div_ceil(2) as u64;
        let cost = (r as u64) * (r as u64) * bases_est.max(1);
        if best.is_none_or(|(bc, _, _, _)| cost < bc) {
            best = Some((cost, r, t, ell));
        }
    }

    let (_, r_opt, ord_opt, ell_opt) = best.unwrap_or_else(|| {
        let phi = r_ref - 1;
        let ell = ((phi as f64) * (l2 as f64)).sqrt().floor() as u32;
        (0, r_ref, order_mod_r_u32(&n, r_ref), ell)
    });

    // Divisão por tentativa até max(r_opt, ell_opt + 1)
    let trial_lim = (r_opt.max(ell_opt + 1)) as u64;
    for d in 2..=trial_lim {
        let db = BigU::from_u64(d);
        if db.cmp_val(&n) != std::cmp::Ordering::Less {
            let dt = t_total.elapsed().as_secs_f64() * 1000.0;
            println!("[Camada 3 · Ciclotômico Φ_{r_opt}] N ≤ {trial_lim}, divisores esgotados.");
            println!("Veredito: PRIMO INCONDICIONAL em {dt:.3} ms.");
            return;
        }
        if n.rem_u32(d as u32) == 0 {
            let cof = BigU::div_rem(&n, &db).0;
            println!("Veredito: COMPOSTO na verificação de divisores: {} = {} × {}", n.to_dec(), d, cof.to_dec());
            return;
        }
    }

    // Monta plano de Pares Recíprocos com MDC em lote e Fermat escalar
    let mut bases_u64: Vec<u64> = Vec::new();
    let covered: usize = if n_bits <= 63 {
        let n64 = n.0[0];
        let mont = Mont64::new(n64);
        let mut known = vec![false; (ell_opt as usize) + 3];
        let mut known_big = Vec::new();
        let mut bases_m = Vec::new();
        let mut total_const = 1usize; // 0
        for a in 2u64..=((ell_opt + 1) as u64) {
            if (a as usize) < known.len() && known[a as usize] {
                continue;
            }
            let a_m = mont.to_mont(a);
            let partner_b = BigU::mod_inverse(&BigU::from_u64(a), &n);
            let mut prod_m = mont.sub(mont.mul(a_m, a_m), mont.one);
            for &bm in &bases_m {
                let term_m = mont.sub(mont.mul(a_m, bm), mont.one);
                prod_m = mont.mul(prod_m, term_m);
            }
            let prod_val = mont.mul(prod_m, 1);
            let prod_gcd = BigU::gcd(BigU::from_u64(prod_val), n);
            if prod_gcd != BigU::ONE {
                for &prev_a in bases_u64.iter().chain(std::iter::once(&a)) {
                    let cand = (((prev_a as u128) * (a as u128) - 1) % (n64 as u128)) as u64;
                    let g = BigU::gcd(BigU::from_u64(cand), n);
                    if g.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && g.cmp_val(&n) == std::cmp::Ordering::Less {
                        let cof = BigU::div_rem(&n, &g).0;
                        println!("[Camada 3 · Plano Recíproco] Colisão recíproca revelou fator {} × {}!", g.to_dec(), cof.to_dec());
                        return;
                    }
                }
            }
            if mont.pow(a_m, n64 - 1) != mont.one {
                let raw_res = mont.mul(mont.pow(a_m, n64 - 1), 1);
                let g = BigU::gcd(BigU::from_u64(raw_res.wrapping_sub(1)), n);
                if g.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && g.cmp_val(&n) == std::cmp::Ordering::Less {
                    let cof = BigU::div_rem(&n, &g).0;
                    println!("[Camada 3 · Pré-teste Fermat] Base {a} revelou fator {} × {}!", g.to_dec(), cof.to_dec());
                } else {
                    println!("[Camada 3 · Pré-teste Fermat] Base {a} reprovou N (composto).");
                }
                return;
            }
            bases_u64.push(a);
            bases_m.push(a_m);
            total_const += 1;
            if (a as usize) < known.len() { known[a as usize] = true; }
            if partner_b.bit_len() <= 64 && partner_b.0[0] < known.len() as u64 {
                let p_idx = partner_b.0[0] as usize;
                if !known[p_idx] {
                    known[p_idx] = true;
                    total_const += 1;
                }
            } else if !known_big.contains(&partner_b) {
                known_big.push(partner_b);
                total_const += 1;
            }
            if total_const > (ell_opt as usize) {
                break;
            }
        }
        total_const
    } else {
        let mut known_vec = Vec::with_capacity((ell_opt as usize) + 2);
        known_vec.push(BigU::ZERO);
        let mut bases_big: Vec<BigU> = Vec::new();
        for a in 2u64..=((ell_opt + 1) as u64) {
            let base_b = BigU::from_u64(a);
            if known_vec.contains(&base_b) {
                continue;
            }
            let partner = BigU::mod_inverse(&base_b, &n);
            let mut prod = BigU::div_rem(&base_b.mul_u64(a).sub(&BigU::ONE), &n).1;
            for &prev in &bases_big {
                let term = BigU::div_rem(&prev.mul_u64(a).sub(&BigU::ONE), &n).1;
                prod = BigU::mul_mod(&prod, &term, &n);
            }
            if BigU::gcd(prod, n) != BigU::ONE {
                for &b in bases_big.iter().chain(std::iter::once(&base_b)) {
                    let cand = BigU::div_rem(&b.mul_u64(a).sub(&BigU::ONE), &n).1;
                    let g = BigU::gcd(cand, n);
                    if g.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && g.cmp_val(&n) == std::cmp::Ordering::Less {
                        let cof = BigU::div_rem(&n, &g).0;
                        println!("[Camada 3 · Plano Recíproco] Colisão recíproca revelou fator {} × {}!", g.to_dec(), cof.to_dec());
                        return;
                    }
                }
            }
            let ferm = BigU::pow_mod(base_b, nm1, &n);
            if ferm != BigU::ONE {
                let fm1 = if !ferm.is_zero() { ferm.sub(&BigU::ONE) } else { n.sub(&BigU::ONE) };
                let g = BigU::gcd(fm1, n);
                if g.cmp_val(&BigU::ONE) == std::cmp::Ordering::Greater && g.cmp_val(&n) == std::cmp::Ordering::Less {
                    let cof = BigU::div_rem(&n, &g).0;
                    println!("[Camada 3 · Pré-teste Fermat] Base {a} revelou fator {} × {}!", g.to_dec(), cof.to_dec());
                } else {
                    println!("[Camada 3 · Pré-teste Fermat] Base {a} reprovou N (composto).");
                }
                return;
            }
            bases_u64.push(a);
            bases_big.push(base_b);
            known_vec.push(base_b);
            known_vec.push(partner);
            if known_vec.len() > (ell_opt as usize) {
                break;
            }
        }
        known_vec.len()
    };

    let nb = bases_u64.len();
    println!(
        "[Camada 3 · Anel Ciclotômico Φ_{r_opt} (grau {})] r_AKS cláss. = {r_ref} → r_ótimo = {r_opt} (ord={ord_opt}) · {nb} bases ({covered} constantes)",
        r_opt - 1
    );

    let t_verify = Instant::now();
    let (defect, backend_desc) = if allow_gpu && n_bits <= 63 && r_opt <= 256 {
        let n64 = n.0[0];
        let mont = Mont64::new(n64);
        let bases_mont: Vec<u64> = bases_u64.iter().map(|&a| mont.to_mont(a)).collect();
        match CudaAutomatoEngine::try_new(nb) {
            Ok(gpu) => {
                let desc = format!("GPU {} ({} SMs · Kernel PTX Mont64)", gpu.device_name, gpu.sm_count);
                match gpu.verify_cyclotomic_u64(n64, mont.nprime, mont.one, r_opt, &bases_mont) {
                    Ok(res) => (res, desc),
                    Err(e) => {
                        println!("  Aviso GPU PTX ({e}), alternando para CPU {threads}T...");
                        (run_cpu_cyclotomic_u64(n64, r_opt as usize, &bases_u64, threads), format!("CPU Mont64 ({threads} threads)"))
                    }
                }
            }
            Err(_) => (run_cpu_cyclotomic_u64(n64, r_opt as usize, &bases_u64, threads), format!("CPU Mont64 ({threads} threads)")),
        }
    } else if n_bits <= 63 {
        let n64 = n.0[0];
        (run_cpu_cyclotomic_u64(n64, r_opt as usize, &bases_u64, threads), format!("CPU Mont64 ({threads} threads)"))
    } else {
        (run_cpu_cyclotomic_big(&n, r_opt as usize, &bases_u64, threads), format!("CPU BigU ({threads} threads)"))
    };

    let dt_verify = t_verify.elapsed().as_secs_f64();
    let dt_tot = t_total.elapsed().as_secs_f64();
    if let Some((gid, cell)) = defect {
        println!(
            "Veredito: COMPOSTO em Φ_{r_opt} via {backend_desc} ({dt_verify:.4} s) — base {} falhou na célula {cell}.",
            bases_u64[gid]
        );
    } else {
        println!(
            "Veredito: PRIMO DETERMINÍSTICO INCONDICIONAL via {backend_desc}!"
        );
        println!(
            "  Tempo de verificação polinomial: {dt_verify:.4} s · Tempo total: {dt_tot:.4} s ({nb} bases → {covered} constantes em Φ_{r_opt})."
        );
    }
}

// ==================== ÓRBITA QUADRÁTICA R_D · WILLIAMS p+1 / POLLARD p-1 (ATÉ 2048+ BITS) ====================
const WIDE_LIMBS: usize = 36; // 2304 bits na stack

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct BigWide([u64; WIDE_LIMBS]);

impl Ord for BigWide {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.cmp_val(other)
    }
}

impl PartialOrd for BigWide {
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl BigWide {
    const ZERO: Self = Self([0; WIDE_LIMBS]);
    const ONE: Self = {
        let mut a = [0u64; WIDE_LIMBS];
        a[0] = 1;
        Self(a)
    };

    #[inline(always)]
    fn from_u64(v: u64) -> Self {
        let mut a = [0u64; WIDE_LIMBS];
        a[0] = v;
        Self(a)
    }

    fn from_dec(s: &str) -> Result<Self, String> {
        let mut acc = Self::ZERO;
        for ch in s.trim().chars() {
            if ch == '.' || ch == '_' || ch.is_whitespace() {
                continue;
            }
            let d = ch.to_digit(10).ok_or_else(|| format!("Caractere inválido: {ch}"))? as u64;
            acc = acc.mul_u64(10).add_u64(d);
        }
        Ok(acc)
    }

    fn to_dec(mut self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut digits = Vec::new();
        while !self.is_zero() {
            let (q, r) = self.div_rem_u32(10);
            digits.push((b'0' + r as u8) as char);
            self = q;
        }
        digits.iter().rev().collect()
    }

    fn to_bigu(&self) -> Option<BigU> {
        if self.active_limbs() > LIMBS {
            return None;
        }
        let mut a = [0u64; LIMBS];
        a[..LIMBS].copy_from_slice(&self.0[..LIMBS]);
        Some(BigU(a))
    }

    #[inline(always)]
    fn is_zero(&self) -> bool {
        self.0.iter().all(|&x| x == 0)
    }

    #[inline(always)]
    fn is_even(&self) -> bool {
        (self.0[0] & 1) == 0
    }

    #[inline]
    fn active_limbs(&self) -> usize {
        for i in (0..WIDE_LIMBS).rev() {
            if self.0[i] != 0 {
                return i + 1;
            }
        }
        0
    }

    #[inline]
    fn bit_len(&self) -> usize {
        for i in (0..WIDE_LIMBS).rev() {
            if self.0[i] != 0 {
                return i * 64 + (64 - self.0[i].leading_zeros() as usize);
            }
        }
        0
    }

    #[inline]
    fn get_bit(&self, b: usize) -> bool {
        let limb = b >> 6;
        limb < WIDE_LIMBS && ((self.0[limb] >> (b & 63)) & 1) != 0
    }

    #[inline]
    fn set_bit(&mut self, b: usize) {
        let limb = b >> 6;
        if limb < WIDE_LIMBS {
            self.0[limb] |= 1u64 << (b & 63);
        }
    }

    #[inline]
    fn cmp_val(&self, other: &Self) -> std::cmp::Ordering {
        for i in (0..WIDE_LIMBS).rev() {
            if self.0[i] != other.0[i] {
                return self.0[i].cmp(&other.0[i]);
            }
        }
        std::cmp::Ordering::Equal
    }

    #[inline]
    fn add(&self, other: &Self) -> Self {
        let mut out = [0u64; WIDE_LIMBS];
        let mut carry = 0u128;
        let top = self.active_limbs().max(other.active_limbs());
        for i in 0..top {
            let sum = self.0[i] as u128 + other.0[i] as u128 + carry;
            out[i] = sum as u64;
            carry = sum >> 64;
        }
        if top < WIDE_LIMBS && carry != 0 {
            out[top] = carry as u64;
        }
        Self(out)
    }

    #[inline]
    fn add_u64(&self, v: u64) -> Self {
        let mut out = self.0;
        let mut carry = v as u128;
        for i in 0..WIDE_LIMBS {
            if carry == 0 {
                break;
            }
            let sum = out[i] as u128 + carry;
            out[i] = sum as u64;
            carry = sum >> 64;
        }
        Self(out)
    }

    #[inline]
    fn sub(&self, other: &Self) -> Self {
        let mut out = [0u64; WIDE_LIMBS];
        let mut borrow = 0i128;
        let top = self.active_limbs().max(other.active_limbs());
        for i in 0..top {
            let diff = self.0[i] as i128 - other.0[i] as i128 - borrow;
            if diff < 0 {
                out[i] = (diff + (1i128 << 64)) as u64;
                borrow = 1;
            } else {
                out[i] = diff as u64;
                borrow = 0;
            }
        }
        Self(out)
    }

    #[inline]
    fn sub_u64(&self, v: u64) -> Self {
        self.sub(&Self::from_u64(v))
    }

    #[inline]
    fn shr1(&mut self) {
        let top = self.active_limbs();
        let mut carry = 0u64;
        for i in (0..top).rev() {
            let next = self.0[i] & 1;
            self.0[i] = (self.0[i] >> 1) | (carry << 63);
            carry = next;
        }
    }

    #[inline]
    fn shl1_in_place(&mut self) {
        let mut carry = 0u64;
        for i in 0..WIDE_LIMBS {
            let next = self.0[i] >> 63;
            self.0[i] = (self.0[i] << 1) | carry;
            carry = next;
        }
    }

    #[inline]
    fn mul_u64(&self, m: u64) -> Self {
        if m == 0 {
            return Self::ZERO;
        }
        let mut out = [0u64; WIDE_LIMBS];
        let mut carry = 0u128;
        let top = self.active_limbs();
        for i in 0..top {
            let prod = self.0[i] as u128 * m as u128 + carry;
            out[i] = prod as u64;
            carry = prod >> 64;
        }
        if top < WIDE_LIMBS && carry != 0 {
            out[top] = carry as u64;
        }
        Self(out)
    }

    #[inline]
    fn mul_low(&self, other: &Self) -> Self {
        let mut out = [0u64; WIDE_LIMBS];
        let ta = self.active_limbs();
        let tb = other.active_limbs();
        for i in 0..ta {
            let mut carry = 0u128;
            let ai = self.0[i] as u128;
            for j in 0..tb {
                if i + j >= WIDE_LIMBS {
                    break;
                }
                let p = out[i + j] as u128 + ai * other.0[j] as u128 + carry;
                out[i + j] = p as u64;
                carry = p >> 64;
            }
            if i + tb < WIDE_LIMBS && carry != 0 {
                out[i + tb] = (out[i + tb] as u128 + carry) as u64;
            }
        }
        Self(out)
    }

    #[inline]
    fn rem_u32(&self, d: u32) -> u32 {
        let dv = d as u64;
        let mut rem = 0u64;
        let top = self.active_limbs();
        for i in (0..top).rev() {
            let w = self.0[i];
            rem = ((rem << 32) | (w >> 32)) % dv;
            rem = ((rem << 32) | (w & 0xffff_ffff)) % dv;
        }
        rem as u32
    }

    #[inline]
    fn div_rem_u32(&self, d: u32) -> (Self, u32) {
        let dv = d as u64;
        let mut q = [0u64; WIDE_LIMBS];
        let mut rem = 0u64;
        let top = self.active_limbs();
        for i in (0..top).rev() {
            let w = self.0[i];
            let c1 = (rem << 32) | (w >> 32);
            let q1 = c1 / dv;
            rem = c1 % dv;
            let c2 = (rem << 32) | (w & 0xffff_ffff);
            let q2 = c2 / dv;
            rem = c2 % dv;
            q[i] = (q1 << 32) | q2;
        }
        (Self(q), rem as u32)
    }

    fn div_rem(a: &Self, b: &Self) -> (Self, Self) {
        if a.cmp_val(b) == std::cmp::Ordering::Less {
            return (Self::ZERO, *a);
        }
        let mut q = Self::ZERO;
        let mut r = Self::ZERO;
        let bits = a.bit_len();
        for bit in (0..bits).rev() {
            r.shl1_in_place();
            if a.get_bit(bit) {
                r.0[0] |= 1;
            }
            if r.cmp_val(b) != std::cmp::Ordering::Less {
                r = r.sub(b);
                q.set_bit(bit);
            }
        }
        (q, r)
    }

    fn gcd(mut a: Self, mut b: Self) -> Self {
        if a.is_zero() {
            return b;
        }
        if b.is_zero() {
            return a;
        }
        let mut shift = 0u32;
        while a.is_even() && b.is_even() {
            a.shr1();
            b.shr1();
            shift += 1;
        }
        while a.is_even() {
            a.shr1();
        }
        loop {
            while b.is_even() {
                b.shr1();
            }
            if a.cmp_val(&b) == std::cmp::Ordering::Greater {
                std::mem::swap(&mut a, &mut b);
            }
            b = b.sub(&a);
            if b.is_zero() {
                break;
            }
        }
        for _ in 0..shift {
            a.shl1_in_place();
        }
        a
    }

    fn isqrt(&self) -> Self {
        let bits = self.bit_len();
        if bits == 0 {
            return Self::ZERO;
        }
        let mut x = Self::ZERO;
        x.set_bit(bits.div_ceil(2));
        loop {
            let q = Self::div_rem(self, &x).0;
            let mut y = x.add(&q);
            y.shr1();
            if y.cmp_val(&x) != std::cmp::Ordering::Less {
                return x;
            }
            x = y;
        }
    }
}

#[derive(Clone, Copy)]
struct MontWide {
    n: BigWide,
    k: usize,
    n0_inv: u64,
    one: BigWide,
    two: BigWide,
    r2: BigWide,
}

impl MontWide {
    fn new(n: BigWide) -> Self {
        let k = n.active_limbs();
        debug_assert!(k > 0 && k <= WIDE_LIMBS - 2 && !n.is_even());
        let mut inv = 1u64;
        for _ in 0..6 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(n.0[0].wrapping_mul(inv)));
        }
        let n0_inv = inv.wrapping_neg();

        // r1 = 2^(64*k) mod n via k*64 dobramentos modulares
        let mut cur = BigWide::ONE;
        for _ in 0..(k * 64) {
            cur.shl1_in_place();
            if cur.cmp_val(&n) != std::cmp::Ordering::Less {
                cur = cur.sub(&n);
            }
        }
        let one = cur;
        let mut two = one.add(&one);
        if two.cmp_val(&n) != std::cmp::Ordering::Less {
            two = two.sub(&n);
        }
        let mut r2 = one;
        for _ in 0..(k * 64) {
            r2.shl1_in_place();
            if r2.cmp_val(&n) != std::cmp::Ordering::Less {
                r2 = r2.sub(&n);
            }
        }
        Self { n, k, n0_inv, one, two, r2 }
    }

    #[inline(always)]
    fn add(&self, a: &BigWide, b: &BigWide) -> BigWide {
        let s = a.add(b);
        if s.cmp_val(&self.n) != std::cmp::Ordering::Less {
            s.sub(&self.n)
        } else {
            s
        }
    }

    #[inline(always)]
    fn sub(&self, a: &BigWide, b: &BigWide) -> BigWide {
        if a.cmp_val(b) != std::cmp::Ordering::Less {
            a.sub(b)
        } else {
            a.add(&self.n).sub(b)
        }
    }

    #[inline]
    fn mul(&self, a: &BigWide, b: &BigWide) -> BigWide {
        let k = self.k;
        let mut t = [0u64; WIDE_LIMBS + 2];
        for i in 0..k {
            let ai = a.0[i] as u128;
            let mut carry = 0u128;
            for j in 0..k {
                let prod = (t[j] as u128) + ai * (b.0[j] as u128) + carry;
                t[j] = prod as u64;
                carry = prod >> 64;
            }
            let s = (t[k] as u128) + carry;
            t[k] = s as u64;
            let carry_top = (s >> 64) as u64;

            let m = t[0].wrapping_mul(self.n0_inv) as u128;
            let p0 = (t[0] as u128) + m * (self.n.0[0] as u128);
            let mut c = p0 >> 64;
            for j in 1..k {
                let prod = (t[j] as u128) + m * (self.n.0[j] as u128) + c;
                t[j - 1] = prod as u64;
                c = prod >> 64;
            }
            let s2 = (t[k] as u128) + c;
            t[k - 1] = s2 as u64;
            let s3 = (t[k + 1] as u128) + (carry_top as u128) + (s2 >> 64);
            t[k] = s3 as u64;
            t[k + 1] = (s3 >> 64) as u64;
        }
        let mut out = BigWide::ZERO;
        let copy_len = (k + 1).min(WIDE_LIMBS);
        out.0[..copy_len].copy_from_slice(&t[..copy_len]);
        while out.cmp_val(&self.n) != std::cmp::Ordering::Less {
            out = out.sub(&self.n);
        }
        out
    }

    #[inline(always)]
    fn sqr(&self, a: &BigWide) -> BigWide {
        self.mul(a, a)
    }

    #[inline]
    fn to_mont(&self, x: &BigWide) -> BigWide {
        let xr = if x.cmp_val(&self.n) != std::cmp::Ordering::Less {
            BigWide::div_rem(x, &self.n).1
        } else {
            *x
        };
        self.mul(&xr, &self.r2)
    }

    #[inline]
    fn to_mont_u64(&self, v: u64) -> BigWide {
        self.to_mont(&BigWide::from_u64(v))
    }

    #[inline]
    fn to_mont_i64(&self, v: i64) -> BigWide {
        let r = BigWide::div_rem(&BigWide::from_u64(v.unsigned_abs()), &self.n).1;
        let pos = if v >= 0 || r.is_zero() { r } else { self.n.sub(&r) };
        self.to_mont(&pos)
    }

    #[inline]
    fn from_mont(&self, x: &BigWide) -> BigWide {
        self.mul(x, &BigWide::ONE)
    }

    #[inline]
    fn pow_u64(&self, base_m: &BigWide, mut exp: u64) -> BigWide {
        let mut res = self.one;
        let mut base = *base_m;
        while exp > 0 {
            if (exp & 1) != 0 {
                res = self.mul(&res, &base);
            }
            exp >>= 1;
            if exp > 0 {
                base = self.sqr(&base);
            }
        }
        res
    }

    fn pow_wide(&self, base_m: &BigWide, exp: &BigWide) -> BigWide {
        let mut res = self.one;
        let bits = exp.bit_len();
        for b in (0..bits).rev() {
            res = self.sqr(&res);
            if exp.get_bit(b) {
                res = self.mul(&res, base_m);
            }
        }
        res
    }

    #[inline]
    fn lucas_v_u64(&self, p_m: &BigWide, exp: u64) -> BigWide {
        if exp == 0 {
            return self.two;
        }
        if exp == 1 {
            return *p_m;
        }
        let mut u = self.two;
        let mut v = *p_m;
        let bits = 64 - exp.leading_zeros() as usize;
        for b in (0..bits).rev() {
            if ((exp >> b) & 1) != 0 {
                let uv = self.mul(&u, &v);
                u = self.sub(&uv, p_m);
                let vv = self.sqr(&v);
                v = self.sub(&vv, &self.two);
            } else {
                let uv = self.mul(&u, &v);
                v = self.sub(&uv, p_m);
                let uu = self.sqr(&u);
                u = self.sub(&uu, &self.two);
            }
        }
        u
    }
}

fn jacobi_wide(a_signed: i64, n_odd: &BigWide) -> i32 {
    let v = BigWide::from_u64(a_signed.unsigned_abs());
    let rem = BigWide::div_rem(&v, n_odd).1;
    let mut a = if a_signed >= 0 || rem.is_zero() { rem } else { n_odd.sub(&rem) };
    let mut n = *n_odd;
    let mut result = 1i32;
    while !a.is_zero() {
        while a.is_even() {
            a.shr1();
            let nm8 = n.0[0] & 7;
            if nm8 == 3 || nm8 == 5 {
                result = -result;
            }
        }
        std::mem::swap(&mut a, &mut n);
        if (a.0[0] & 3) == 3 && (n.0[0] & 3) == 3 {
            result = -result;
        }
        a = BigWide::div_rem(&a, &n).1;
    }
    if n == BigWide::ONE { result } else { 0 }
}

fn is_probable_prime_wide(n: &BigWide) -> bool {
    if n.cmp_val(&BigWide::from_u64(2)) == std::cmp::Ordering::Less {
        return false;
    }
    for &p in &[2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53] {
        if *n == BigWide::from_u64(p) {
            return true;
        }
        if n.rem_u32(p as u32) == 0 {
            return false;
        }
    }
    let mw = MontWide::new(*n);
    let nm1 = n.sub_u64(1);
    let nm1_m = mw.sub(&mw.n, &mw.one);
    let mut d = nm1;
    let mut s = 0u32;
    while d.is_even() {
        d.shr1();
        s += 1;
    }
    'bases: for &a in &[2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53] {
        let a_m = mw.to_mont_u64(a);
        let mut x = mw.pow_wide(&a_m, &d);
        if x == mw.one || x == nm1_m {
            continue;
        }
        for _ in 1..s {
            x = mw.sqr(&x);
            if x == nm1_m {
                continue 'bases;
            }
            if x == mw.one {
                return false;
            }
        }
        return false;
    }
    true
}

fn next_rand_u64(rng: &mut u64) -> u64 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    *rng
}

fn random_wide_prime(bits: usize, rng: &mut u64) -> BigWide {
    loop {
        let mut v = BigWide::ZERO;
        for b in 0..bits {
            if b == 0 || b == bits - 1 || (next_rand_u64(rng) & 1) != 0 {
                v.set_bit(b);
            }
        }
        if is_probable_prime_wide(&v) {
            return v;
        }
    }
}

/// Gera primo genuíno de `bits` bits com `p + 1` totalmente suave até `b1_gen` (vulnerável à órbita R_D / Williams p+1, resistente a Pollard p-1).
fn random_smooth_pp1_prime_wide(bits: usize, b1_gen: usize, rng: &mut u64) -> BigWide {
    use std::collections::HashSet;
    let primes = sieve_primes(b1_gen);
    let tail_primes: Vec<u32> = primes.iter().copied().filter(|&p| p >= (b1_gen as u32 / 3).max(251)).collect();
    let mid_primes: Vec<u32> = primes.iter().copied().filter(|&p| p >= 5 && p <= b1_gen as u32).collect();
    loop {
        let mut m = BigWide::from_u64(2);
        let mut used: HashSet<u32> = HashSet::new();
        let mut stall = 0usize;
        while m.bit_len() + 18 < bits && stall < 64 {
            let idx = (next_rand_u64(rng) as usize) % mid_primes.len();
            let p_u32 = mid_primes[idx];
            if !used.insert(p_u32) {
                stall += 1;
                continue;
            }
            let cand = m.mul_u64(p_u32 as u64);
            if cand.bit_len() + 10 >= bits {
                used.remove(&p_u32);
                stall += 1;
                continue;
            }
            m = cand;
            stall = 0;
        }
        let base_pos = (next_rand_u64(rng) as usize) % tail_primes.len();
        for step in 0..tail_primes.len().min(320) {
            let t_u32 = tail_primes[(base_pos + step) % tail_primes.len()];
            if used.contains(&t_u32) {
                continue;
            }
            let prod = m.mul_u64(t_u32 as u64);
            if prod.bit_len() != bits {
                continue;
            }
            let cand = prod.sub_u64(1);
            if cand.bit_len() == bits && is_probable_prime_wide(&cand) {
                return cand;
            }
        }
    }
}

fn observe_orbits_defect_wide(mw: &MontWide) -> Option<(BigWide, &'static str)> {
    let n = &mw.n;
    // 1. Camada r = 8 em Z_N[sqrt(2)]: (2 + sqrt(2))^((N-1)/2) mod N
    let mut k = n.sub_u64(1);
    k.shr1();
    let km8 = (k.0[0] & 7) as usize;
    let two_n = BigWide::from_u64(2);
    let (h0, h1) = {
        let mut r0 = mw.one;
        let mut r1 = BigWide::ZERO;
        let mut b0 = mw.two;
        let mut b1 = mw.one;
        let kb = k.bit_len();
        for b in 0..kb {
            if k.get_bit(b) {
                let s0 = mw.add(&mw.mul(&r0, &b0), &mw.mul(&mw.mul(&r1, &b1), &mw.two));
                let s1 = mw.add(&mw.mul(&r0, &b1), &mw.mul(&r1, &b0));
                r0 = s0;
                r1 = s1;
            }
            if b + 1 < kb {
                let b0s = mw.sqr(&b0);
                let b1s = mw.sqr(&b1);
                let b1_new = mw.add(&mw.mul(&b0, &b1), &mw.mul(&b0, &b1));
                b0 = mw.add(&b0s, &mw.add(&b1s, &b1s));
                b1 = b1_new;
            }
        }
        (mw.from_mont(&r0), mw.from_mont(&r1))
    };

    let (t0, t1) = match km8 {
        0 => (BigWide::ONE, BigWide::ZERO),
        1 => (two_n, BigWide::ONE),
        2 => (BigWide::from_u64(6), BigWide::from_u64(4)),
        3 => (BigWide::from_u64(20), BigWide::from_u64(14)),
        4 => (BigWide::from_u64(68), BigWide::from_u64(48)),
        5 => (BigWide::from_u64(232), BigWide::from_u64(164)),
        6 => (BigWide::from_u64(792), BigWide::from_u64(560)),
        _ => (BigWide::from_u64(2704), BigWide::from_u64(1912)),
    };
    let t0m = BigWide::div_rem(&t0, n).1;
    let t1m = BigWide::div_rem(&t1, n).1;
    let d0 = if h0.cmp_val(&t0m) != std::cmp::Ordering::Less { h0.sub(&t0m) } else { h0.add(n).sub(&t0m) };
    let d1 = if h1.cmp_val(&t1m) != std::cmp::Ordering::Less { h1.sub(&t1m) } else { h1.add(n).sub(&t1m) };
    for diff in &[d0, d1] {
        if !diff.is_zero() {
            let g = BigWide::gcd(*diff, *n);
            if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
                return Some((g, "Defeito de Órbita (r = 8 · Z_N[√2])"));
            }
        }
    }
    if !d0.is_zero() || !d1.is_zero() {
        return None;
    }

    // 2. r=8 em silêncio -> Escada Ortogonal R_D: Selfridge Jacobi (D/N) = -1
    let mut abs_d = 5i64;
    let mut sign = 1i64;
    let mut selected_d = 5i64;
    for _ in 0..64 {
        let d_cand = abs_d * sign;
        let j = jacobi_wide(d_cand, n);
        if j == 0 {
            let g = BigWide::gcd(BigWide::from_u64(abs_d as u64), *n);
            if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
                return Some((g, "Defeito de Órbita (Jacobi R_D)"));
            }
            return None;
        }
        if j == -1 {
            selected_d = d_cand;
            break;
        }
        abs_d += 2;
        sign = -sign;
    }

    let q_val = (1i64 - selected_d) / 4;
    let q_m = mw.to_mont_i64(q_val);
    let mut c0 = mw.one;
    let mut c1 = BigWide::ZERO;
    let nb = n.bit_len();
    for b in (0..nb).rev() {
        let t0 = mw.sqr(&c0);
        let t1 = mw.add(&mw.mul(&c0, &c1), &mw.mul(&c0, &c1));
        let t2 = mw.sqr(&c1);
        let next0 = mw.sub(&t0, &mw.mul(&t2, &q_m));
        let next1 = mw.add(&t1, &t2);
        c0 = next0;
        c1 = next1;
        if n.get_bit(b) {
            let xc0 = mw.sub(&BigWide::ZERO, &mw.mul(&c1, &q_m));
            let xc1 = mw.add(&c0, &c1);
            c0 = xc0;
            c1 = xc1;
        }
    }
    let c0p = mw.from_mont(&c0);
    let c1p = mw.from_mont(&c1);
    let dc0 = if c0p >= BigWide::ONE { c0p.sub_u64(1) } else { c0p.add(n).sub_u64(1) };
    let dc1 = c1p.add_u64(1);
    let dc1m = if dc1.cmp_val(n) != std::cmp::Ordering::Less { dc1.sub(n) } else { dc1 };
    for diff in &[dc0, dc1m] {
        if !diff.is_zero() {
            let g = BigWide::gcd(*diff, *n);
            if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
                return Some((g, "Defeito de Órbita Ortogonal R_D"));
            }
        }
    }
    None
}

fn williams_pp1_worker(
    mw: &MontWide,
    seed_p: u64,
    primes: &[u32],
    b1: usize,
    b2: usize,
    found: &AtomicBool,
) -> Option<BigWide> {
    let n = &mw.n;
    let b1_end = primes.partition_point(|&p| (p as usize) <= b1);
    let mut cur = mw.to_mont_u64(seed_p);
    let mut acc = mw.one;
    let mut checkpoint = cur;

    for (idx, &p_u32) in primes[..b1_end].iter().enumerate() {
        if (idx & 15) == 0 && found.load(Ordering::Relaxed) {
            return None;
        }
        let p = p_u32 as u64;
        let mut pk = p;
        while pk * p <= b1 as u64 {
            pk *= p;
        }
        cur = mw.lucas_v_u64(&cur, pk);
        let diff = mw.sub(&cur, &mw.two);
        if !diff.is_zero() {
            acc = mw.mul(&acc, &diff);
        }
        if (idx & 63) == 63 || idx + 1 == b1_end {
            let g = BigWide::gcd(mw.from_mont(&acc), *n);
            if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
                return Some(g);
            }
            if g == *n {
                // Retrocede ao último checkpoint no bloco
                let start = idx & !63;
                let mut back = checkpoint;
                for &bp in &primes[start..=idx] {
                    let mut bpk = bp as u64;
                    while bpk * (bp as u64) <= b1 as u64 {
                        bpk *= bp as u64;
                    }
                    back = mw.lucas_v_u64(&back, bpk);
                    let bd = mw.sub(&back, &mw.two);
                    let bg = BigWide::gcd(mw.from_mont(&bd), *n);
                    if bg > BigWide::ONE && bg.cmp_val(n) == std::cmp::Ordering::Less {
                        return Some(bg);
                    }
                }
                return None;
            }
            acc = mw.one;
            checkpoint = cur;
        }
    }

    if b2 <= b1 || found.load(Ordering::Relaxed) {
        return None;
    }

    // Estágio 2 com roda D = 210: primos coprimos em [1..105]
    const WHEEL_D: u64 = 210;
    const OFFSETS: [u64; 24] = [1, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 101, 103];
    let mut offset_idx = [255usize; 210];
    for (k_i, &j) in OFFSETS.iter().enumerate() {
        offset_idx[j as usize] = k_i;
        offset_idx[(210 - j) as usize] = k_i;
    }
    let mut vj = [BigWide::ZERO; 24];
    for (k_i, &j) in OFFSETS.iter().enumerate() {
        vj[k_i] = mw.lucas_v_u64(&cur, j);
    }
    let vd = mw.lucas_v_u64(&cur, WHEEL_D);
    let m_start = ((b1 as u64).max(WHEEL_D) + 105) / WHEEL_D;

    let mut v_prev = mw.lucas_v_u64(&cur, m_start.saturating_sub(1) * WHEEL_D);
    let mut v_curr = mw.lucas_v_u64(&cur, m_start * WHEEL_D);
    let mut m_curr = m_start;
    acc = mw.one;
    let mut batch_cnt = 0usize;

    for &p_u32 in &primes[b1_end..] {
        let q = p_u32 as u64;
        if q > b2 as u64 {
            break;
        }
        let target_m = (q + 105) / WHEEL_D;
        while m_curr < target_m {
            if (m_curr & 31) == 0 && found.load(Ordering::Relaxed) {
                return None;
            }
            let prod = mw.mul(&vd, &v_curr);
            let v_next = mw.sub(&prod, &v_prev);
            v_prev = v_curr;
            v_curr = v_next;
            m_curr += 1;
        }
        let rem = (q % WHEEL_D) as usize;
        let idx_j = offset_idx[rem];
        if idx_j < 24 {
            let diff = mw.sub(&v_curr, &vj[idx_j]);
            if !diff.is_zero() {
                acc = mw.mul(&acc, &diff);
                batch_cnt += 1;
            }
            if batch_cnt >= 64 {
                let g = BigWide::gcd(mw.from_mont(&acc), *n);
                if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
                    return Some(g);
                }
                if g == *n {
                    return None;
                }
                acc = mw.one;
                batch_cnt = 0;
            }
        }
    }
    if batch_cnt > 0 {
        let g = BigWide::gcd(mw.from_mont(&acc), *n);
        if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
            return Some(g);
        }
    }
    None
}

fn pollard_pm1_worker(
    mw: &MontWide,
    primes: &[u32],
    b1: usize,
    b2: usize,
    found: &AtomicBool,
) -> Option<BigWide> {
    let n = &mw.n;
    let b1_end = primes.partition_point(|&p| (p as usize) <= b1);
    let mut a = mw.to_mont_u64(2);
    let mut acc = mw.one;
    let mut checkpoint = a;

    for (idx, &p_u32) in primes[..b1_end].iter().enumerate() {
        if (idx & 15) == 0 && found.load(Ordering::Relaxed) {
            return None;
        }
        let p = p_u32 as u64;
        let mut pk = p;
        while pk * p <= b1 as u64 {
            pk *= p;
        }
        a = mw.pow_u64(&a, pk);
        let diff = mw.sub(&a, &mw.one);
        if !diff.is_zero() {
            acc = mw.mul(&acc, &diff);
        }
        if (idx & 63) == 63 || idx + 1 == b1_end {
            let g = BigWide::gcd(mw.from_mont(&acc), *n);
            if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
                return Some(g);
            }
            if g == *n {
                let start = idx & !63;
                let mut back = checkpoint;
                for &bp in &primes[start..=idx] {
                    let mut bpk = bp as u64;
                    while bpk * (bp as u64) <= b1 as u64 {
                        bpk *= bp as u64;
                    }
                    back = mw.pow_u64(&back, bpk);
                    let bd = mw.sub(&back, &mw.one);
                    let bg = BigWide::gcd(mw.from_mont(&bd), *n);
                    if bg > BigWide::ONE && bg.cmp_val(n) == std::cmp::Ordering::Less {
                        return Some(bg);
                    }
                }
                return None;
            }
            acc = mw.one;
            checkpoint = a;
        }
    }

    if b2 <= b1 || found.load(Ordering::Relaxed) {
        return None;
    }

    const WHEEL_D: u64 = 210;
    let mut step_table = [BigWide::ZERO; 210];
    let mut is_coprime = [false; 210];
    for j in 1..210usize {
        if j % 2 != 0 && j % 3 != 0 && j % 5 != 0 && j % 7 != 0 {
            is_coprime[j] = true;
            step_table[j] = mw.pow_u64(&a, j as u64);
        }
    }
    let gd = mw.pow_u64(&a, WHEEL_D);
    let mut m_curr = (b1 as u64) / WHEEL_D;
    let mut gm = mw.pow_u64(&a, m_curr * WHEEL_D);
    acc = mw.one;
    let mut batch_cnt = 0usize;

    for &p_u32 in &primes[b1_end..] {
        let q = p_u32 as u64;
        if q > b2 as u64 {
            break;
        }
        let target_m = q / WHEEL_D;
        while m_curr < target_m {
            if (m_curr & 31) == 0 && found.load(Ordering::Relaxed) {
                return None;
            }
            gm = mw.mul(&gm, &gd);
            m_curr += 1;
        }
        let rem = (q % WHEEL_D) as usize;
        if is_coprime[rem] {
            let aq = mw.mul(&gm, &step_table[rem]);
            let diff = mw.sub(&aq, &mw.one);
            if !diff.is_zero() {
                acc = mw.mul(&acc, &diff);
                batch_cnt += 1;
            }
            if batch_cnt >= 64 {
                let g = BigWide::gcd(mw.from_mont(&acc), *n);
                if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
                    return Some(g);
                }
                if g == *n {
                    return None;
                }
                acc = mw.one;
                batch_cnt = 0;
            }
        }
    }
    if batch_cnt > 0 {
        let g = BigWide::gcd(mw.from_mont(&acc), *n);
        if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
            return Some(g);
        }
    }
    None
}

fn automato_orbit_prestrike(n: &BigWide, threads: usize) -> Option<(BigWide, BigWide, String)> {
    let bits = n.bit_len();
    if bits < 2 || n.is_even() {
        let two = BigWide::from_u64(2);
        if bits >= 2 && n.is_even() {
            let q = BigWide::div_rem(n, &two).0;
            return Some((two, q, "Divisor trivial 2".to_string()));
        }
        return None;
    }

    // Estágio 0a: pequenos divisores primos até 1.000
    let small_primes = sieve_primes(1000);
    for &p in &small_primes {
        let pw = BigWide::from_u64(p as u64);
        if *n == pw {
            return None;
        }
        if n.rem_u32(p) == 0 {
            let q = BigWide::div_rem(n, &pw).0;
            let (f1, f2) = if pw.cmp_val(&q) != std::cmp::Ordering::Greater { (pw, q) } else { (q, pw) };
            return Some((f1, f2, format!("Divisão direta (primo {p})")));
        }
    }

    // Estágio 0b: Pré-golpe Fermat (128 passos perto de sqrt(N))
    {
        let mut x = n.isqrt();
        if x.mul_low(&x).cmp_val(n) == std::cmp::Ordering::Less {
            x = x.add_u64(1);
        }
        for _ in 0..128 {
            let w2 = x.mul_low(&x).sub(n);
            let w = w2.isqrt();
            if w.mul_low(&w) == w2 {
                let g = BigWide::gcd(x.sub(&w), *n);
                if g > BigWide::ONE && g.cmp_val(n) == std::cmp::Ordering::Less {
                    let q = BigWide::div_rem(n, &g).0;
                    let (f1, f2) = if g.cmp_val(&q) != std::cmp::Ordering::Greater { (g, q) } else { (q, g) };
                    return Some((f1, f2, "Pré-golpe Fermat (fatores próximos)".to_string()));
                }
            }
            x = x.add_u64(1);
        }
    }

    let mw = MontWide::new(*n);

    // Estágio 0c: Escada Ortogonal r = 8 × R_D (MDC no Defeito)
    if let Some((g, label)) = observe_orbits_defect_wide(&mw) {
        let q = BigWide::div_rem(n, &g).0;
        let (f1, f2) = if g.cmp_val(&q) != std::cmp::Ordering::Greater { (g, q) } else { (q, g) };
        return Some((f1, f2, label.to_string()));
    }

    // Estágio 1 + Estágio 2 paralelos: Williams p+1 (Órbita Quadrática R_D) + Pollard p-1
    let (b1, b2) = if bits <= 380 { (12_000usize, 120_000usize) } else { (25_000usize, 250_000usize) };
    let primes = sieve_primes(b2);
    let seeds: [u64; 6] = [5, 7, 11, 13, 17, 19];
    let active_seeds = if threads <= 2 { 3 } else { seeds.len().min(threads - 1) };

    let found = AtomicBool::new(false);
    let winner: Mutex<Option<(BigWide, String)>> = Mutex::new(None);

    thread::scope(|s| {
        let mw_ref = &mw;
        let primes_ref = &primes;
        let found_ref = &found;
        let winner_ref = &winner;

        s.spawn(move || {
            if let Some(g) = pollard_pm1_worker(mw_ref, primes_ref, b1, b2, found_ref) {
                found_ref.store(true, Ordering::Relaxed);
                let mut guard = winner_ref.lock().unwrap();
                if guard.is_none() {
                    *guard = Some((g, format!("Pollard p−1 Estágio 1+2 (B1={b1}, B2={b2})")));
                }
            }
        });

        for &seed_p in &seeds[..active_seeds] {
            s.spawn(move || {
                if let Some(g) = williams_pp1_worker(mw_ref, seed_p, primes_ref, b1, b2, found_ref) {
                    found_ref.store(true, Ordering::Relaxed);
                    let mut guard = winner_ref.lock().unwrap();
                    if guard.is_none() {
                        *guard = Some((g, format!("Órbita R_D · Williams p+1 (semente P={seed_p}, B1={b1}, B2={b2})")));
                    }
                }
            });
        }
    });

    if let Some((g, label)) = winner.into_inner().unwrap() {
        let q = BigWide::div_rem(n, &g).0;
        let (f1, f2) = if g.cmp_val(&q) != std::cmp::Ordering::Greater { (g, q) } else { (q, g) };
        return Some((f1, f2, label));
    }
    None
}

fn main() {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let mut allow_gpu = true;
    let mut automato_mode = false;
    let mut weak_bits: Option<usize> = None;
    let mut args = Vec::new();
    let mut i = 0usize;
    while i < raw_args.len() {
        let a = &raw_args[i];
        if a == "--cpu" {
            allow_gpu = false;
        } else if a == "--gpu" {
            allow_gpu = true;
        } else if a == "--automato" {
            automato_mode = true;
        } else if a == "--weak-bits" && i + 1 < raw_args.len() {
            weak_bits = Some(raw_args[i + 1].parse().expect("Informe um número válido de bits após --weak-bits"));
            i += 1;
        } else {
            args.push(a.clone());
        }
        i += 1;
    }

    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let mut seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64 | 1;

    if automato_mode {
        let n = if args.len() >= 2 && (args[0] == "--bits" || args[0] == "--prime-bits") {
            let bits: usize = args[1].parse().expect("Informe um número válido de bits");
            random_prime(bits, &mut seed)
        } else if let Some(raw) = args.first() {
            BigU::from_dec(raw).expect("Inteiro decimal inválido")
        } else {
            BigU::from_u64(2_147_483_647)
        };
        run_automato_primo(n, threads, allow_gpu);
        return;
    }

    let (n_wide, gen_tag) = if let Some(wb) = weak_bits {
        let half = wb / 2;
        let b1_gen = if wb <= 300 { 4000 } else if wb <= 600 { 8000 } else { 16000 };
        let t_gen = Instant::now();
        let p = random_smooth_pp1_prime_wide(half, b1_gen, &mut seed);
        let q = random_wide_prime(wb - half, &mut seed);
        let prod = p.mul_low(&q);
        (prod, Some(format!("chave RSA {wb} bits sorteada com p+1 suave (B1_gen={b1_gen}) em {:.1} ms", t_gen.elapsed().as_secs_f64() * 1000.0)))
    } else if args.len() >= 2 && args[0] == "--bits" {
        let total_bits: usize = args[1].parse().expect("Informe um número válido de bits");
        let half = total_bits / 2;
        let p = random_wide_prime(half, &mut seed);
        let q = random_wide_prime(total_bits - half, &mut seed);
        (p.mul_low(&q), None)
    } else if let Some(raw) = args.first() {
        (BigWide::from_dec(raw).expect("Inteiro decimal inválido"), None)
    } else {
        let p = random_wide_prime(128, &mut seed);
        let q = random_wide_prime(128, &mut seed);
        (p.mul_low(&q), None)
    };

    println!("=== Autômato Primo · Escada de Órbitas R_D + SIQS v6 GPU/AVX2 ({threads} threads) ===");
    if let Some(tag) = gen_tag {
        println!("Gerador cego: {tag}");
    }
    println!("Alvo N ({} bits · {} dígitos) = {}", n_wide.bit_len(), n_wide.to_dec().len(), n_wide.to_dec());

    if is_probable_prime_wide(&n_wide) {
        println!("Veredito: N é PRIMO (não possui fatoração não-trivial).");
        return;
    }

    let t_orbit = Instant::now();
    if let Some((f1, f2, method_label)) = automato_orbit_prestrike(&n_wide, threads) {
        let dt_ms = t_orbit.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(f1.mul_low(&f2), n_wide, "Fatores extraídos devem multiplicar exatamente para N");
        println!("Quebrado via {method_label} em {dt_ms:.2} ms (antes do SIQS!):");
        println!("  p = {}", f1.to_dec());
        println!("  q = {}", f2.to_dec());
        return;
    }
    let dt_orbit_ms = t_orbit.elapsed().as_secs_f64() * 1000.0;

    if n_wide.bit_len() <= 380 {
        let n = n_wide.to_bigu().expect("N <= 380 bits cabe em BigU");
        println!("  Pré-golpe de órbitas/p±1 concluído em {dt_orbit_ms:.2} ms (chave forte); acionando SIQS v6...");
        let t0 = Instant::now();
        let (f1, f2, polys, rels, k_mult) = factor_siqs(n, threads, allow_gpu);
        let dt = t0.elapsed().as_secs_f64();
        let rate = (polys as f64) / dt.max(1e-6);

        println!("Quebrado em {:.3} s (k = {k_mult}, {polys} polinômios · {rate:.0} pol./s, {rels} linhas ativas):", dt);
        println!("  p = {}", f1.to_dec());
        println!("  q = {}", f2.to_dec());
    } else {
        println!(
            "Pré-golpe de órbitas/p±1 concluído em {dt_orbit_ms:.2} ms: chave forte sem vulnerabilidade p±1/defeito/Fermat (acima do teto de ~370 bits do SIQS v6)."
        );
    }
}
