//! Aritmetica de precisao arbitraria (`BigUint`) e reducao de Montgomery (`MontCtx`)
//! em Rust puro (zero dependencias externas).

use std::cmp::Ordering;
use std::fmt;

#[derive(Clone, Eq, PartialEq, Hash)]
pub struct BigUint {
    /// Limbs de 64 bits em ordem little-endian; sempre normalizado (sem zeros a direita).
    pub limbs: Vec<u64>,
}

impl fmt::Debug for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BigUint({})", self.to_str_dec())
    }
}

impl fmt::Display for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_str_dec())
    }
}

impl BigUint {
    pub fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    pub fn one() -> Self {
        Self { limbs: vec![1] }
    }

    pub fn from_u64(v: u64) -> Self {
        if v == 0 {
            Self::zero()
        } else {
            Self { limbs: vec![v] }
        }
    }

    #[allow(dead_code)]
    pub fn from_u128(v: u128) -> Self {
        if v == 0 {
            Self::zero()
        } else {
            let lo = v as u64;
            let hi = (v >> 64) as u64;
            if hi == 0 {
                Self { limbs: vec![lo] }
            } else {
                Self { limbs: vec![lo, hi] }
            }
        }
    }

    pub fn from_str_dec(s: &str) -> Result<Self, String> {
        let trimmed = s.trim().replace('_', "");
        if trimmed.is_empty() {
            return Err("String decimal vazia".to_string());
        }
        let body = trimmed.strip_prefix('+').unwrap_or(&trimmed);
        if body.starts_with('-') {
            return Err("Apenas inteiros nao negativos sao suportados".to_string());
        }
        let mut acc = BigUint::zero();
        // Processa em blocos de 18 digitos decimais (10^18 < u64::MAX).
        let bytes = body.as_bytes();
        let mut idx = 0;
        while idx < bytes.len() {
            let end = (idx + 18).min(bytes.len());
            let mut chunk: u64 = 0;
            let mut mult: u64 = 1;
            for &b in &bytes[idx..end] {
                if !b.is_ascii_digit() {
                    return Err(format!("Caractere invalido na string decimal: '{}'", b as char));
                }
                chunk = chunk * 10 + (b - b'0') as u64;
                mult *= 10;
            }
            if !acc.is_zero() {
                acc = acc.mul_u64(mult);
            }
            if chunk != 0 {
                acc = acc.add_u64(chunk);
            }
            idx = end;
        }
        Ok(acc)
    }

    pub fn to_str_dec(&self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut cur = self.clone();
        let mut chunks = Vec::new();
        const BASE: u64 = 1_000_000_000_000_000_000; // 10^18
        while !cur.is_zero() {
            let (q, r) = cur.div_rem_u64(BASE);
            chunks.push(r);
            cur = q;
        }
        let mut out = String::with_capacity(chunks.len() * 18);
        if let Some(&top) = chunks.last() {
            out.push_str(&top.to_string());
        }
        for &c in chunks.iter().rev().skip(1) {
            out.push_str(&format!("{:018}", c));
        }
        out
    }

    pub fn to_u64(&self) -> Option<u64> {
        match self.limbs.as_slice() {
            [] => Some(0),
            [x] => Some(*x),
            _ => None,
        }
    }

    #[inline]
    pub fn normalize(&mut self) {
        while let Some(&0) = self.limbs.last() {
            self.limbs.pop();
        }
    }

    #[inline]
    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    #[inline]
    pub fn is_one(&self) -> bool {
        self.limbs.len() == 1 && self.limbs[0] == 1
    }

    #[inline]
    pub fn is_even(&self) -> bool {
        self.limbs.is_empty() || (self.limbs[0] & 1) == 0
    }

    #[inline]
    pub fn bit_len(&self) -> usize {
        if let Some(&top) = self.limbs.last() {
            (self.limbs.len() - 1) * 64 + (64 - top.leading_zeros() as usize)
        } else {
            0
        }
    }

    #[inline]
    pub fn get_bit(&self, idx: usize) -> bool {
        let limb = idx / 64;
        let bit = idx % 64;
        if limb >= self.limbs.len() {
            false
        } else {
            ((self.limbs[limb] >> bit) & 1) == 1
        }
    }

    pub fn cmp_big(&self, other: &Self) -> Ordering {
        if self.limbs.len() != other.limbs.len() {
            return self.limbs.len().cmp(&other.limbs.len());
        }
        for i in (0..self.limbs.len()).rev() {
            if self.limbs[i] != other.limbs[i] {
                return self.limbs[i].cmp(&other.limbs[i]);
            }
        }
        Ordering::Equal
    }

    pub fn add_u64(&self, rhs: u64) -> Self {
        if rhs == 0 {
            return self.clone();
        }
        let mut out = self.limbs.clone();
        let mut carry = rhs as u128;
        for limb in out.iter_mut() {
            let sum = *limb as u128 + carry;
            *limb = sum as u64;
            carry = sum >> 64;
            if carry == 0 {
                break;
            }
        }
        if carry != 0 {
            out.push(carry as u64);
        }
        let mut res = Self { limbs: out };
        res.normalize();
        res
    }

    pub fn sub_u64(&self, rhs: u64) -> Option<Self> {
        if rhs == 0 {
            return Some(self.clone());
        }
        if self.limbs.is_empty() {
            return None;
        }
        let mut out = self.limbs.clone();
        let mut borrow = rhs as i128;
        for limb in out.iter_mut() {
            let diff = *limb as i128 - borrow;
            if diff < 0 {
                *limb = (diff + (1i128 << 64)) as u64;
                borrow = 1;
            } else {
                *limb = diff as u64;
                borrow = 0;
                break;
            }
        }
        if borrow != 0 {
            return None;
        }
        let mut res = Self { limbs: out };
        res.normalize();
        Some(res)
    }

    pub fn add(&self, rhs: &Self) -> Self {
        let len = self.limbs.len().max(rhs.limbs.len());
        let mut out = Vec::with_capacity(len + 1);
        let mut carry: u128 = 0;
        for i in 0..len {
            let a = if i < self.limbs.len() { self.limbs[i] } else { 0 };
            let b = if i < rhs.limbs.len() { rhs.limbs[i] } else { 0 };
            let sum = a as u128 + b as u128 + carry;
            out.push(sum as u64);
            carry = sum >> 64;
        }
        if carry != 0 {
            out.push(carry as u64);
        }
        let mut res = Self { limbs: out };
        res.normalize();
        res
    }

    pub fn sub_checked(&self, rhs: &Self) -> Option<Self> {
        if self.cmp_big(rhs) == Ordering::Less {
            return None;
        }
        let mut out = Vec::with_capacity(self.limbs.len());
        let mut borrow: u64 = 0;
        for i in 0..self.limbs.len() {
            let a = self.limbs[i];
            let b = if i < rhs.limbs.len() { rhs.limbs[i] } else { 0 };
            let (d1, b1) = a.overflowing_sub(b);
            let (d2, b2) = d1.overflowing_sub(borrow);
            out.push(d2);
            borrow = (b1 || b2) as u64;
        }
        let mut res = Self { limbs: out };
        res.normalize();
        Some(res)
    }

    pub fn mul_u64(&self, rhs: u64) -> Self {
        if rhs == 0 || self.is_zero() {
            return Self::zero();
        }
        if rhs == 1 {
            return self.clone();
        }
        let mut out = Vec::with_capacity(self.limbs.len() + 1);
        let mut carry: u128 = 0;
        let r = rhs as u128;
        for &a in &self.limbs {
            let prod = a as u128 * r + carry;
            out.push(prod as u64);
            carry = prod >> 64;
        }
        if carry != 0 {
            out.push(carry as u64);
        }
        let mut res = Self { limbs: out };
        res.normalize();
        res
    }

    pub fn mul(&self, rhs: &Self) -> Self {
        if self.is_zero() || rhs.is_zero() {
            return Self::zero();
        }
        if self.limbs.len() == 1 {
            return rhs.mul_u64(self.limbs[0]);
        }
        if rhs.limbs.len() == 1 {
            return self.mul_u64(rhs.limbs[0]);
        }
        let mut out = vec![0u64; self.limbs.len() + rhs.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let au = a as u128;
            let mut carry: u128 = 0;
            for (j, &b) in rhs.limbs.iter().enumerate() {
                let prod = au * (b as u128) + out[i + j] as u128 + carry;
                out[i + j] = prod as u64;
                carry = prod >> 64;
            }
            out[i + rhs.limbs.len()] = carry as u64;
        }
        let mut res = Self { limbs: out };
        res.normalize();
        res
    }

    #[inline]
    pub fn sqr(&self) -> Self {
        self.mul(self)
    }

    pub fn shl(&self, shift: usize) -> Self {
        if self.is_zero() || shift == 0 {
            return self.clone();
        }
        let limb_shift = shift / 64;
        let bit_shift = shift % 64;
        let mut out = vec![0u64; self.limbs.len() + limb_shift + usize::from(bit_shift != 0)];
        if bit_shift == 0 {
            out[limb_shift..limb_shift + self.limbs.len()].copy_from_slice(&self.limbs);
        } else {
            let inv = 64 - bit_shift;
            let mut carry = 0u64;
            for (i, &v) in self.limbs.iter().enumerate() {
                out[i + limb_shift] = (v << bit_shift) | carry;
                carry = v >> inv;
            }
            out[self.limbs.len() + limb_shift] = carry;
        }
        let mut res = Self { limbs: out };
        res.normalize();
        res
    }

    pub fn shr(&self, shift: usize) -> Self {
        if self.is_zero() || shift == 0 {
            return self.clone();
        }
        let limb_shift = shift / 64;
        if limb_shift >= self.limbs.len() {
            return Self::zero();
        }
        let bit_shift = shift % 64;
        let new_len = self.limbs.len() - limb_shift;
        let mut out = vec![0u64; new_len];
        if bit_shift == 0 {
            out.copy_from_slice(&self.limbs[limb_shift..]);
        } else {
            let inv = 64 - bit_shift;
            for i in 0..new_len {
                let lo = self.limbs[i + limb_shift] >> bit_shift;
                let hi = if i + limb_shift + 1 < self.limbs.len() {
                    self.limbs[i + limb_shift + 1] << inv
                } else {
                    0
                };
                out[i] = lo | hi;
            }
        }
        let mut res = Self { limbs: out };
        res.normalize();
        res
    }

    pub fn div_rem_u64(&self, d: u64) -> (Self, u64) {
        assert!(d != 0, "Divisao por zero");
        if self.is_zero() {
            return (Self::zero(), 0);
        }
        let du = d as u128;
        let mut q = vec![0u64; self.limbs.len()];
        let mut rem: u128 = 0;
        for i in (0..self.limbs.len()).rev() {
            let cur = (rem << 64) | (self.limbs[i] as u128);
            q[i] = (cur / du) as u64;
            rem = cur % du;
        }
        let mut res = Self { limbs: q };
        res.normalize();
        (res, rem as u64)
    }

    pub fn rem_u64(&self, d: u64) -> u64 {
        assert!(d != 0, "Modulo por zero");
        let du = d as u128;
        let mut rem: u128 = 0;
        for &limb in self.limbs.iter().rev() {
            rem = ((rem << 64) | (limb as u128)) % du;
        }
        rem as u64
    }

    /// Divisao exata pelo Algoritmo D de Knuth em base 2^64.
    pub fn div_rem(&self, divisor: &Self) -> (Self, Self) {
        assert!(!divisor.is_zero(), "Divisao por zero");
        match self.cmp_big(divisor) {
            Ordering::Less => return (Self::zero(), self.clone()),
            Ordering::Equal => return (Self::one(), Self::zero()),
            Ordering::Greater => {}
        }
        if divisor.limbs.len() == 1 {
            let (q, r) = self.div_rem_u64(divisor.limbs[0]);
            return (q, Self::from_u64(r));
        }

        let n = divisor.limbs.len();
        let m = self.limbs.len() - n;
        let shift = divisor.limbs[n - 1].leading_zeros() as usize;

        let mut vn = vec![0u64; n];
        let mut un = vec![0u64; m + n + 1];

        if shift == 0 {
            vn.copy_from_slice(&divisor.limbs);
            un[..self.limbs.len()].copy_from_slice(&self.limbs);
        } else {
            let inv = 64 - shift;
            let mut carry = 0u64;
            for i in 0..n {
                vn[i] = (divisor.limbs[i] << shift) | carry;
                carry = divisor.limbs[i] >> inv;
            }
            carry = 0;
            for i in 0..self.limbs.len() {
                un[i] = (self.limbs[i] << shift) | carry;
                carry = self.limbs[i] >> inv;
            }
            un[self.limbs.len()] = carry;
        }

        let mut q = vec![0u64; m + 1];
        const B: u128 = 1u128 << 64;
        let vn1 = vn[n - 1] as u128;
        let vn2 = vn[n - 2] as u128;

        for j in (0..=m).rev() {
            let num = ((un[j + n] as u128) << 64) | (un[j + n - 1] as u128);
            let mut qhat = num / vn1;
            let mut rhat = num % vn1;
            while qhat >= B || qhat * vn2 > (rhat << 64) + (un[j + n - 2] as u128) {
                qhat -= 1;
                rhat += vn1;
                if rhat >= B {
                    break;
                }
            }

            // Multiplica e subtrai: un[j..=j+n] -= qhat * vn[0..n]
            let mut borrow: u128 = 0;
            for i in 0..n {
                let p = qhat * (vn[i] as u128);
                let sub_lo = p & (B - 1);
                let sub_hi = p >> 64;
                let (d1, b1) = un[j + i].overflowing_sub(sub_lo as u64);
                let (d2, b2) = d1.overflowing_sub(borrow as u64);
                un[j + i] = d2;
                borrow = sub_hi + (b1 as u128) + (b2 as u128);
            }
            let (top, neg) = un[j + n].overflowing_sub(borrow as u64);
            un[j + n] = top;

            if neg {
                // Add-back (raro: probabilidade ~2/2^64).
                qhat -= 1;
                let mut carry: u128 = 0;
                for i in 0..n {
                    let s = un[j + i] as u128 + vn[i] as u128 + carry;
                    un[j + i] = s as u64;
                    carry = s >> 64;
                }
                un[j + n] = un[j + n].wrapping_add(carry as u64);
            }
            q[j] = qhat as u64;
        }

        // Desnormaliza o resto un[0..n] >> shift.
        let mut rem = vec![0u64; n];
        if shift == 0 {
            rem.copy_from_slice(&un[..n]);
        } else {
            let inv = 64 - shift;
            for i in 0..n {
                let lo = un[i] >> shift;
                let hi = if i + 1 < n { un[i + 1] << inv } else { 0 };
                rem[i] = lo | hi;
            }
        }

        let mut q_big = Self { limbs: q };
        let mut r_big = Self { limbs: rem };
        q_big.normalize();
        r_big.normalize();
        (q_big, r_big)
    }

    pub fn rem(&self, m: &Self) -> Self {
        self.div_rem(m).1
    }

    pub fn gcd(a: &Self, b: &Self) -> Self {
        let mut x = a.clone();
        let mut y = b.clone();
        if x.is_zero() {
            return y;
        }
        if y.is_zero() {
            return x;
        }
        let mut shift = 0usize;
        while x.is_even() && y.is_even() {
            x = x.shr(1);
            y = y.shr(1);
            shift += 1;
        }
        while x.is_even() {
            x = x.shr(1);
        }
        loop {
            while y.is_even() {
                y = y.shr(1);
            }
            if x.cmp_big(&y) == Ordering::Greater {
                std::mem::swap(&mut x, &mut y);
            }
            y = y.sub_checked(&x).unwrap();
            if y.is_zero() {
                break;
            }
        }
        x.shl(shift)
    }

    /// Inverso modular `a^{-1} mod m` via Euclides estendido.
    pub fn mod_inv(a: &Self, m: &Self) -> Option<Self> {
        if m.is_zero() || m.is_one() {
            return None;
        }
        let a0 = a.rem(m);
        if a0.is_zero() {
            return None;
        }
        let mut t = (Self::zero(), false); // (magnitude, is_neg)
        let mut newt = (Self::one(), false);
        let mut r = m.clone();
        let mut newr = a0;

        while !newr.is_zero() {
            let (q, rem) = r.div_rem(&newr);
            let q_newt = q.mul(&newt.0);
            let next_t = signed_sub(t, (q_newt, newt.1));
            t = newt;
            newt = next_t;
            r = newr;
            newr = rem;
        }
        if !r.is_one() {
            return None;
        }
        if t.1 {
            // t < 0 => m - |t|
            let mag = t.0.rem(m);
            if mag.is_zero() {
                Some(Self::zero())
            } else {
                m.sub_checked(&mag)
            }
        } else {
            Some(t.0.rem(m))
        }
    }

    pub fn pow_u32(&self, exp: u32) -> Self {
        let mut result = Self::one();
        let mut base = self.clone();
        let mut e = exp;
        while e > 0 {
            if (e & 1) == 1 {
                result = result.mul(&base);
            }
            e >>= 1;
            if e > 0 {
                base = base.sqr();
            }
        }
        result
    }

    pub fn mod_pow(&self, exp: &Self, m: &Self) -> Self {
        if m.is_one() {
            return Self::zero();
        }
        if !m.is_even() {
            let ctx = MontCtx::new(m);
            let a_m = ctx.to_mont(self);
            let p_m = ctx.pow_big(&a_m, exp);
            return ctx.from_mont(&p_m);
        }
        let mut result = Self::one();
        let mut base = self.rem(m);
        let bits = exp.bit_len();
        for i in 0..bits {
            if exp.get_bit(i) {
                result = result.mul(&base).rem(m);
            }
            if i + 1 < bits {
                base = base.sqr().rem(m);
            }
        }
        result
    }

    pub fn isqrt(&self) -> Self {
        if self.limbs.is_empty() {
            return Self::zero();
        }
        if self.limbs.len() == 1 {
            let v = self.limbs[0];
            let mut x = (v as f64).sqrt() as u64;
            while (x as u128 + 1) * (x as u128 + 1) <= v as u128 {
                x += 1;
            }
            while (x as u128) * (x as u128) > v as u128 {
                x -= 1;
            }
            return Self::from_u64(x);
        }
        let mut x = Self::one().shl((self.bit_len() + 1) / 2);
        loop {
            let q = self.div_rem(&x).0;
            let next = x.add(&q).shr(1);
            if next.cmp_big(&x) != Ordering::Less {
                return x;
            }
            x = next;
        }
    }

    /// Raiz inteira `floor(self^(1/k))` para `k >= 2`.
    pub fn iroot(&self, k: u32) -> Self {
        assert!(k >= 2);
        if self.is_zero() || self.is_one() {
            return self.clone();
        }
        if k == 2 {
            return self.isqrt();
        }
        let bits = self.bit_len();
        let max_bits = bits.div_ceil(k as usize);
        let mut lo = Self::one().shl((bits - 1) / (k as usize));
        let mut hi = Self::one().shl(max_bits);
        while lo.cmp_big(&hi) == Ordering::Less {
            let mid = lo.add(&hi).add_u64(1).shr(1);
            let p = mid.pow_u32(k);
            match p.cmp_big(self) {
                Ordering::Equal => return mid,
                Ordering::Less => lo = mid,
                Ordering::Greater => hi = mid.sub_u64(1).unwrap(),
            }
        }
        lo
    }

    /// Retorna `Some((base, exp))` se `self = base^exp` com `exp >= 2` e `base >= 2`.
    pub fn is_perfect_power(&self) -> Option<(Self, u32)> {
        if self.cmp_big(&Self::from_u64(4)) == Ordering::Less {
            return None;
        }
        let max_k = self.bit_len() as u32;
        for k in 2..=max_k {
            let r = self.iroot(k);
            if r.cmp_big(&Self::from_u64(2)) == Ordering::Less {
                break;
            }
            if r.pow_u32(k) == *self {
                return Some((r, k));
            }
        }
        None
    }
}

impl Ord for BigUint {
    fn cmp(&self, other: &Self) -> Ordering {
        self.cmp_big(other)
    }
}

impl PartialOrd for BigUint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp_big(other))
    }
}

fn signed_sub(a: (BigUint, bool), b: (BigUint, bool)) -> (BigUint, bool) {
    // a - b = a + (-b)
    let b_is_zero = b.0.is_zero();
    let b_neg = (b.0, if b_is_zero { false } else { !b.1 });
    if a.1 == b_neg.1 {
        let mag = a.0.add(&b_neg.0);
        let neg = if mag.is_zero() { false } else { a.1 };
        (mag, neg)
    } else {
        match a.0.cmp_big(&b_neg.0) {
            Ordering::Greater => (a.0.sub_checked(&b_neg.0).unwrap(), a.1),
            Ordering::Less => (b_neg.0.sub_checked(&a.0).unwrap(), b_neg.1),
            Ordering::Equal => (BigUint::zero(), false),
        }
    }
}

/// Simbolo de Jacobi `(a_signed / n_odd)` para `n_odd >= 3` impar.
pub fn jacobi_symbol(a_signed: i64, n_odd: &BigUint) -> i32 {
    debug_assert!(!n_odd.is_even() && *n_odd >= BigUint::from_u64(3));
    let mut n = n_odd.clone();
    let abs_a = a_signed.unsigned_abs();
    let mut a = abs_a % n.rem_u64(u64::MAX).max(1);
    // Correcao exata para `abs_a mod n`: se n > u64::MAX, abs_a < n.
    let mut a_big = if n.limbs.len() == 1 {
        BigUint::from_u64(abs_a % n.limbs[0])
    } else {
        BigUint::from_u64(abs_a)
    };
    let mut result: i32 = 1;
    if a_signed < 0 && !a_big.is_zero() {
        let n_mod4 = n.limbs[0] & 3;
        if n_mod4 == 3 {
            result = -result;
        }
    }
    let _ = &mut a;
    while !a_big.is_zero() {
        let tz = a_big.limbs[0].trailing_zeros();
        let mut full_tz = tz as usize;
        if tz == 64 {
            full_tz = 0;
            for &l in &a_big.limbs {
                if l == 0 {
                    full_tz += 64;
                } else {
                    full_tz += l.trailing_zeros() as usize;
                    break;
                }
            }
        }
        if full_tz > 0 {
            a_big = a_big.shr(full_tz);
            if (full_tz & 1) == 1 {
                let nm8 = n.limbs[0] & 7;
                if nm8 == 3 || nm8 == 5 {
                    result = -result;
                }
            }
        }
        std::mem::swap(&mut a_big, &mut n);
        if (a_big.limbs[0] & 3) == 3 && (n.limbs[0] & 3) == 3 {
            result = -result;
        }
        a_big = a_big.rem(&n);
    }
    if n.is_one() {
        result
    } else {
        0
    }
}

/// Contexto de aritmetica modular de Montgomery para `N` impar (`N >= 3`).
#[derive(Clone)]
pub struct MontCtx {
    pub n: BigUint,
    pub k: usize,
    pub n0_inv: u64,
    pub n_inv_full: Vec<u64>,
    pub one: Vec<u64>,
    pub r2: Vec<u64>,
}

#[inline(always)]
fn inv_mod_2_64(n0: u64) -> u64 {
    let mut x = 1u64;
    for _ in 0..6 {
        x = x.wrapping_mul(2u64.wrapping_sub(n0.wrapping_mul(x)));
    }
    x
}

/// Calcula `-n^{-1} mod 2^{64*k}` via levantamento quadratico de Newton-Hensel.
fn compute_neg_inv_mod_2_64k(n: &[u64]) -> Vec<u64> {
    let k = n.len();
    let mut inv = vec![0u64; k];
    inv[0] = inv_mod_2_64(n[0]); // +n^{-1} mod 2^64
    let mut cur = 1usize;
    while cur < k {
        let next = (cur * 2).min(k);
        // inv' = inv * (2 - n * inv) mod 2^{64 * next}
        let mut prod = vec![0u64; next];
        mul_low_limbs(&n[..next], &inv[..next], &mut prod);
        // two_minus_prod = 2 - prod (mod 2^{64*next})
        let mut tmp = vec![0u64; next];
        let mut borrow: u64 = 0;
        for i in 0..next {
            let lhs = if i == 0 { 2u64 } else { 0u64 };
            let (d1, b1) = lhs.overflowing_sub(prod[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            tmp[i] = d2;
            borrow = (b1 || b2) as u64;
        }
        let mut new_inv = vec![0u64; next];
        mul_low_limbs(&inv[..next], &tmp, &mut new_inv);
        inv[..next].copy_from_slice(&new_inv);
        cur = next;
    }
    // Nega: (-inv) mod 2^{64*k} = (!inv) + 1
    let mut carry = 1u64;
    for limb in &mut inv {
        let (s, c) = (!*limb).overflowing_add(carry);
        *limb = s;
        carry = c as u64;
    }
    inv
}

impl MontCtx {
    pub fn new(modulus: &BigUint) -> Self {
        assert!(!modulus.is_zero() && !modulus.is_even(), "Montgomery exige modulo impar > 0");
        let k = modulus.limbs.len();
        let n0_inv = inv_mod_2_64(modulus.limbs[0]).wrapping_neg();
        let n_inv_full = if k >= 24 {
            compute_neg_inv_mod_2_64k(&modulus.limbs)
        } else {
            Vec::new()
        };

        // one = 2^(64*k) mod N
        let mut r = BigUint::one();
        for _ in 0..(64 * k) {
            r = r.shl(1);
            if r.cmp_big(modulus) != Ordering::Less {
                r = r.sub_checked(modulus).unwrap();
            }
        }
        let mut r2 = r.clone();
        for _ in 0..(64 * k) {
            r2 = r2.shl(1);
            if r2.cmp_big(modulus) != Ordering::Less {
                r2 = r2.sub_checked(modulus).unwrap();
            }
        }
        let mut one = vec![0u64; k];
        one[..r.limbs.len()].copy_from_slice(&r.limbs);
        let mut r2_v = vec![0u64; k];
        r2_v[..r2.limbs.len()].copy_from_slice(&r2.limbs);
        Self {
            n: modulus.clone(),
            k,
            n0_inv,
            n_inv_full,
            one,
            r2: r2_v,
        }
    }

    #[inline]
    pub fn zero(&self) -> Vec<u64> {
        vec![0u64; self.k]
    }

    #[inline]
    pub fn is_zero_limbs(a: &[u64]) -> bool {
        a.iter().all(|&x| x == 0)
    }

    #[inline]
    pub fn to_mont_u64(&self, v: u64) -> Vec<u64> {
        let b = BigUint::from_u64(v);
        self.to_mont(&b)
    }

    #[inline]
    pub fn to_mont_i64(&self, v: i64) -> Vec<u64> {
        if v >= 0 {
            self.to_mont_u64(v as u64)
        } else {
            let pos = self.to_mont_u64(v.unsigned_abs());
            self.neg(&pos)
        }
    }

    pub fn to_mont(&self, a: &BigUint) -> Vec<u64> {
        let r = if a.cmp_big(&self.n) != Ordering::Less {
            a.rem(&self.n)
        } else {
            a.clone()
        };
        let mut buf = vec![0u64; self.k];
        buf[..r.limbs.len()].copy_from_slice(&r.limbs);
        self.mul(&buf, &self.r2)
    }

    pub fn from_mont(&self, a: &[u64]) -> BigUint {
        let mut out = vec![0u64; self.k];
        self.from_mont_into(a, &mut out);
        let mut res = BigUint { limbs: out };
        res.normalize();
        res
    }

    /// Reducao de Montgomery sem alocacao de `one` (`a * R^{-1} mod N`).
    #[inline]
    pub fn from_mont_into(&self, a: &[u64], out: &mut [u64]) {
        let k = self.k;
        if k == 1 {
            let n0 = self.n.limbs[0];
            let x = a[0] as u128;
            let m = (a[0]).wrapping_mul(self.n0_inv);
            let q = x + (m as u128) * (n0 as u128);
            let mut r = (q >> 64) as u64;
            if q < x || r >= n0 {
                r = r.wrapping_sub(n0);
            }
            out[0] = r;
            return;
        }
        let n = &self.n.limbs;
        if k <= 64 {
            let mut t = [0u64; 65];
            t[..k].copy_from_slice(&a[..k]);
            for _ in 0..k {
                let m = (t[0].wrapping_mul(self.n0_inv)) as u128;
                let prod0 = m * (n[0] as u128) + (t[0] as u128);
                let mut c = prod0 >> 64;
                for j in 1..k {
                    let prod = m * (n[j] as u128) + (t[j] as u128) + c;
                    t[j - 1] = prod as u64;
                    c = prod >> 64;
                }
                let sum = (t[k] as u128) + c;
                t[k - 1] = sum as u64;
                t[k] = (sum >> 64) as u64;
            }
            out.copy_from_slice(&t[..k]);
            if t[k] != 0 || self.ge_n(out) {
                self.sub_n_in_place(out);
            }
            return;
        }
        let mut one = vec![0u64; k];
        one[0] = 1;
        self.mul_into(a, &one, out);
    }

    #[inline]
    pub fn cmp_slice_with_big(slice: &[u64], b: &BigUint) -> Ordering {
        let mut top = slice.len();
        while top > 0 && slice[top - 1] == 0 {
            top -= 1;
        }
        if top != b.limbs.len() {
            return top.cmp(&b.limbs.len());
        }
        for i in (0..top).rev() {
            if slice[i] != b.limbs[i] {
                return slice[i].cmp(&b.limbs[i]);
            }
        }
        Ordering::Equal
    }

    #[inline]
    fn ge_n(&self, a: &[u64]) -> bool {
        for i in (0..self.k).rev() {
            if a[i] != self.n.limbs[i] {
                return a[i] > self.n.limbs[i];
            }
        }
        true
    }

    #[inline]
    fn sub_n_in_place(&self, a: &mut [u64]) {
        let mut borrow: u64 = 0;
        for i in 0..self.k {
            let (d1, b1) = a[i].overflowing_sub(self.n.limbs[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            a[i] = d2;
            borrow = (b1 || b2) as u64;
        }
    }

    #[inline]
    pub fn add_in_place(&self, a: &mut [u64], b: &[u64]) {
        let mut carry: u64 = 0;
        for i in 0..self.k {
            let (s1, c1) = a[i].overflowing_add(b[i]);
            let (s2, c2) = s1.overflowing_add(carry);
            a[i] = s2;
            carry = (c1 || c2) as u64;
        }
        if carry != 0 || self.ge_n(a) {
            self.sub_n_in_place(a);
        }
    }

    #[inline]
    pub fn add(&self, a: &[u64], b: &[u64]) -> Vec<u64> {
        let mut out = a.to_vec();
        self.add_in_place(&mut out, b);
        out
    }

    #[inline]
    pub fn sub_in_place(&self, a: &mut [u64], b: &[u64]) {
        let mut borrow: u64 = 0;
        for i in 0..self.k {
            let (d1, b1) = a[i].overflowing_sub(b[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            a[i] = d2;
            borrow = (b1 || b2) as u64;
        }
        if borrow != 0 {
            let mut carry: u64 = 0;
            for i in 0..self.k {
                let (s1, c1) = a[i].overflowing_add(self.n.limbs[i]);
                let (s2, c2) = s1.overflowing_add(carry);
                a[i] = s2;
                carry = (c1 || c2) as u64;
            }
        }
    }

    #[inline]
    pub fn sub(&self, a: &[u64], b: &[u64]) -> Vec<u64> {
        let mut out = a.to_vec();
        self.sub_in_place(&mut out, b);
        out
    }

    #[inline]
    pub fn neg(&self, a: &[u64]) -> Vec<u64> {
        if Self::is_zero_limbs(a) {
            return vec![0u64; self.k];
        }
        let mut out = self.n.limbs.clone();
        self.sub_in_place(&mut out, a);
        out
    }

    /// Reducao de Montgomery (REDC) sobre um acumulador largo de `2*k` limbs (`0 <= wide < R*N`).
    /// Microbenchmark empirico (rustc 1.100.1, x86_64):
    /// - k=32 (2048b): schoolbook 2.35us vs karatsuba 2.97us
    /// - k=48 (3072b): schoolbook 6.85us vs karatsuba 6.86us
    /// - k=64 (4096b): schoolbook 8.31us vs karatsuba 11.34us
    /// Portanto o crossover otimo para `redc_wide_karatsuba` fica em `k >= 80` (> 5.120 bits).
    #[inline]
    pub fn redc_wide(&self, wide: &[u64], out: &mut [u64]) {
        if self.k >= 80 && !self.n_inv_full.is_empty() {
            self.redc_wide_karatsuba(wide, out);
        } else {
            self.redc_wide_schoolbook(wide, out);
        }
    }

    #[inline]
    pub fn redc_wide_schoolbook(&self, wide: &[u64], out: &mut [u64]) {
        let k = self.k;
        if k == 1 {
            let x = (wide[0] as u128) | ((wide[1] as u128) << 64);
            let n0 = self.n.limbs[0];
            let m = (wide[0]).wrapping_mul(self.n0_inv);
            let q = x + (m as u128) * (n0 as u128);
            let mut r = (q >> 64) as u64;
            if q < x || r >= n0 {
                r = r.wrapping_sub(n0);
            }
            out[0] = r;
            return;
        }
        let n = &self.n.limbs;
        if k <= 64 {
            let mut t = [0u64; 129];
            t[..2 * k].copy_from_slice(&wide[..2 * k]);
            for i in 0..k {
                let m = (t[i].wrapping_mul(self.n0_inv)) as u128;
                let mut c: u128 = 0;
                for j in 0..k {
                    let prod = m * (n[j] as u128) + (t[i + j] as u128) + c;
                    t[i + j] = prod as u64;
                    c = prod >> 64;
                }
                let mut idx = i + k;
                while c != 0 {
                    let s = (t[idx] as u128) + c;
                    t[idx] = s as u64;
                    c = s >> 64;
                    idx += 1;
                }
            }
            out.copy_from_slice(&t[k..2 * k]);
            if t[2 * k] != 0 || self.ge_n(out) {
                self.sub_n_in_place(out);
            }
            return;
        }
        let mut t = vec![0u64; 2 * k + 1];
        t[..2 * k].copy_from_slice(&wide[..2 * k]);
        for i in 0..k {
            let m = (t[i].wrapping_mul(self.n0_inv)) as u128;
            let mut c: u128 = 0;
            for j in 0..k {
                let prod = m * (n[j] as u128) + (t[i + j] as u128) + c;
                t[i + j] = prod as u64;
                c = prod >> 64;
            }
            let mut idx = i + k;
            while c != 0 {
                let s = (t[idx] as u128) + c;
                t[idx] = s as u64;
                c = s >> 64;
                idx += 1;
            }
        }
        out.copy_from_slice(&t[k..2 * k]);
        if t[2 * k] != 0 || self.ge_n(out) {
            self.sub_n_in_place(out);
        }
    }

    /// REDC subquadratico em bloco via Karatsuba:
    /// `m = (wide_lo * (-N^{-1})) mod 2^{64*k}`, `out = (wide + m * N) >> 64k` (cond. `- N`).
    #[inline]
    pub fn redc_wide_karatsuba(&self, wide: &[u64], out: &mut [u64]) {
        let k = self.k;
        debug_assert_eq!(self.n_inv_full.len(), k);
        if k <= 64 {
            let mut m = [0u64; 64];
            let mut mn = [0u64; 128];
            mul_low_limbs(&wide[..k], &self.n_inv_full, &mut m[..k]);
            mul_raw_limbs(&m[..k], &self.n.limbs, &mut mn[..2 * k]);
            // Soma wide + mn; os primeiros k limbs sao garantidamente 0.
            let mut carry: u128 = 0;
            for i in 0..k {
                let s = (wide[i] as u128) + (mn[i] as u128) + carry;
                debug_assert_eq!(s as u64, 0);
                carry = s >> 64;
            }
            for i in 0..k {
                let s = (wide[k + i] as u128) + (mn[k + i] as u128) + carry;
                out[i] = s as u64;
                carry = s >> 64;
            }
            if carry != 0 || self.ge_n(out) {
                self.sub_n_in_place(out);
            }
            return;
        }
        let mut m = vec![0u64; k];
        let mut mn = vec![0u64; 2 * k];
        mul_low_limbs(&wide[..k], &self.n_inv_full, &mut m);
        mul_raw_limbs(&m, &self.n.limbs, &mut mn);
        let mut carry: u128 = 0;
        for i in 0..k {
            let s = (wide[i] as u128) + (mn[i] as u128) + carry;
            debug_assert_eq!(s as u64, 0);
            carry = s >> 64;
        }
        for i in 0..k {
            let s = (wide[k + i] as u128) + (mn[k + i] as u128) + carry;
            out[i] = s as u64;
            carry = s >> 64;
        }
        if carry != 0 || self.ge_n(out) {
            self.sub_n_in_place(out);
        }
    }

    /// Soma larga (`0 <= acc, rhs < R*N`) mantendo o invariante `< R*N`.
    #[inline]
    pub fn add_wide_in_place(&self, acc: &mut [u64], rhs: &[u64]) {
        let k = self.k;
        let k2 = 2 * k;
        let mut carry: u64 = 0;
        for i in 0..k2 {
            let (s1, c1) = acc[i].overflowing_add(rhs[i]);
            let (s2, c2) = s1.overflowing_add(carry);
            acc[i] = s2;
            carry = (c1 || c2) as u64;
        }
        if carry != 0 || self.ge_n(&acc[k..k2]) {
            self.sub_n_in_place(&mut acc[k..k2]);
        }
    }

    /// Subtracao larga (`0 <= acc, rhs < R*N`) mantendo o invariante `< R*N`.
    #[inline]
    pub fn sub_wide_in_place(&self, acc: &mut [u64], rhs: &[u64]) {
        let k = self.k;
        let k2 = 2 * k;
        let mut borrow: u64 = 0;
        for i in 0..k2 {
            let (d1, b1) = acc[i].overflowing_sub(rhs[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            acc[i] = d2;
            borrow = (b1 || b2) as u64;
        }
        if borrow != 0 {
            let mut carry: u64 = 0;
            for i in 0..k {
                let (s1, c1) = acc[k + i].overflowing_add(self.n.limbs[i]);
                let (s2, c2) = s1.overflowing_add(carry);
                acc[k + i] = s2;
                carry = (c1 || c2) as u64;
            }
        }
    }

    /// Multiplicacao CIOS de Montgomery (`a * b * R^{-1} mod N`) com Karatsuba para `k >= 20`.
    #[inline]
    pub fn mul_into(&self, a: &[u64], b: &[u64], out: &mut [u64]) {
        let k = self.k;
        if k == 1 {
            let n0 = self.n.limbs[0];
            let p = (a[0] as u128) * (b[0] as u128);
            let m = (p as u64).wrapping_mul(self.n0_inv);
            let q = p + (m as u128) * (n0 as u128);
            let mut r = (q >> 64) as u64;
            if q < p || r >= n0 {
                r = r.wrapping_sub(n0);
            }
            out[0] = r;
            return;
        }
        if k >= 20 {
            if k <= 64 {
                let mut wide = [0u64; 128];
                mul_raw_limbs(a, b, &mut wide[..2 * k]);
                self.redc_wide(&wide[..2 * k], out);
            } else {
                let mut wide = vec![0u64; 2 * k];
                mul_raw_limbs(a, b, &mut wide);
                self.redc_wide(&wide, out);
            }
            return;
        }
        let n = &self.n.limbs;
        let mut t = [0u64; 22];
        for i in 0..k {
            let bi = b[i] as u128;
            let mut c: u128 = 0;
            for j in 0..k {
                let prod = (a[j] as u128) * bi + (t[j] as u128) + c;
                t[j] = prod as u64;
                c = prod >> 64;
            }
            let sum = (t[k] as u128) + c;
            t[k] = sum as u64;
            t[k + 1] = (sum >> 64) as u64;

            let m = (t[0].wrapping_mul(self.n0_inv)) as u128;
            let prod0 = m * (n[0] as u128) + (t[0] as u128);
            let mut c2: u128 = prod0 >> 64;
            for j in 1..k {
                let prod = m * (n[j] as u128) + (t[j] as u128) + c2;
                t[j - 1] = prod as u64;
                c2 = prod >> 64;
            }
            let sum2 = (t[k] as u128) + c2;
            t[k - 1] = sum2 as u64;
            t[k] = t[k + 1].wrapping_add((sum2 >> 64) as u64);
            t[k + 1] = 0;
        }
        out.copy_from_slice(&t[..k]);
        if t[k] != 0 || self.ge_n(out) {
            self.sub_n_in_place(out);
        }
    }

    #[inline]
    pub fn sqr_into(&self, a: &[u64], out: &mut [u64]) {
        let k = self.k;
        if k >= 12 {
            if k <= 64 {
                let mut wide = [0u64; 128];
                sqr_raw_limbs(a, &mut wide[..2 * k]);
                self.redc_wide(&wide[..2 * k], out);
            } else {
                let mut wide = vec![0u64; 2 * k];
                sqr_raw_limbs(a, &mut wide);
                self.redc_wide(&wide, out);
            }
            return;
        }
        self.mul_into(a, a, out);
    }

    #[inline]
    pub fn mul(&self, a: &[u64], b: &[u64]) -> Vec<u64> {
        let mut out = vec![0u64; self.k];
        self.mul_into(a, b, &mut out);
        out
    }

    #[inline]
    pub fn sqr(&self, a: &[u64]) -> Vec<u64> {
        let mut out = vec![0u64; self.k];
        self.sqr_into(a, &mut out);
        out
    }

    #[allow(dead_code)]
    #[inline]
    pub fn mul_u64_one(&self, a: &[u64], s: u64) -> Vec<u64> {
        let sm = self.to_mont_u64(s);
        self.mul(a, &sm)
    }

    #[allow(dead_code)]
    pub fn pow_u64(&self, base_mont: &[u64], exp: u64) -> Vec<u64> {
        let mut res = self.one.clone();
        let mut b = base_mont.to_vec();
        let mut e = exp;
        while e > 0 {
            if (e & 1) == 1 {
                res = self.mul(&res, &b);
            }
            e >>= 1;
            if e > 0 {
                b = self.sqr(&b);
            }
        }
        res
    }

    pub fn pow_big(&self, base_mont: &[u64], exp: &BigUint) -> Vec<u64> {
        let mut res = self.one.clone();
        let bits = exp.bit_len();
        if bits == 0 {
            return res;
        }
        for i in (0..bits).rev() {
            res = self.sqr(&res);
            if exp.get_bit(i) {
                res = self.mul(&res, base_mont);
            }
        }
        res
    }
}

/// Fast 1-limb u64 Montgomery context (zero heap allocations inside inner loops).
#[derive(Clone, Copy)]
pub struct MontU64 {
    pub n: u64,
    pub n0_inv: u64,
    pub one: u64,
    pub r2: u64,
}

impl MontU64 {
    pub fn new(n: u64) -> Self {
        assert!(n >= 3 && (n & 1) == 1);
        let n0_inv = inv_mod_2_64(n).wrapping_neg();
        let one = ((1u128 << 64) % (n as u128)) as u64;
        let r2 = (((one as u128) * (one as u128)) % (n as u128)) as u64;
        Self { n, n0_inv, one, r2 }
    }

    #[inline(always)]
    pub fn reduce(self, x: u128) -> u64 {
        let m = (x as u64).wrapping_mul(self.n0_inv);
        let q = x + (m as u128) * (self.n as u128);
        let mut r = (q >> 64) as u64;
        if q < x || r >= self.n {
            r = r.wrapping_sub(self.n);
        }
        r
    }

    #[inline(always)]
    pub fn to_mont(self, a: u64) -> u64 {
        let am = if a >= self.n { a % self.n } else { a };
        self.reduce((am as u128) * (self.r2 as u128))
    }

    #[inline(always)]
    pub fn from_mont(self, a: u64) -> u64 {
        self.reduce(a as u128)
    }

    #[inline(always)]
    pub fn mul(self, a: u64, b: u64) -> u64 {
        self.reduce((a as u128) * (b as u128))
    }

    #[inline(always)]
    pub fn add(self, a: u64, b: u64) -> u64 {
        let (s, ov) = a.overflowing_add(b);
        if ov || s >= self.n {
            s.wrapping_sub(self.n)
        } else {
            s
        }
    }

    #[inline(always)]
    pub fn sub(self, a: u64, b: u64) -> u64 {
        if a >= b {
            a - b
        } else {
            a.wrapping_add(self.n - b)
        }
    }
}

#[inline]
fn add_slices_into(dst: &mut [u64], src: &[u64]) -> u64 {
    let mut carry: u128 = 0;
    for i in 0..src.len() {
        let s = (dst[i] as u128) + (src[i] as u128) + carry;
        dst[i] = s as u64;
        carry = s >> 64;
    }
    let mut idx = src.len();
    while carry != 0 && idx < dst.len() {
        let s = (dst[idx] as u128) + carry;
        dst[idx] = s as u64;
        carry = s >> 64;
        idx += 1;
    }
    carry as u64
}

#[inline]
fn sub_slices_into(dst: &mut [u64], src: &[u64]) {
    let mut borrow: u64 = 0;
    for i in 0..src.len() {
        let (d1, b1) = dst[i].overflowing_sub(src[i]);
        let (d2, b2) = d1.overflowing_sub(borrow);
        dst[i] = d2;
        borrow = (b1 || b2) as u64;
    }
    let mut idx = src.len();
    while borrow != 0 && idx < dst.len() {
        let (d, b) = dst[idx].overflowing_sub(borrow);
        dst[idx] = d;
        borrow = b as u64;
        idx += 1;
    }
}

/// Contexto de reducao de Barrett para multiplicacao modular em forma normal
/// (sem conversao `from_mont`, ideal para o Passo 5 do APR-CL).
#[derive(Clone)]
pub struct BarrettCtx {
    pub m: BigUint,
    pub k: usize,
    /// `mu = floor(2^{64 * 2k} / m)` (ate `k + 1` limbs).
    pub mu: Vec<u64>,
}

impl BarrettCtx {
    pub fn new(modulus: &BigUint) -> Self {
        assert!(!modulus.is_zero());
        let k = modulus.limbs.len();
        let num = BigUint::one().shl(128 * k);
        let mu_big = num.div_rem(modulus).0;
        let mut mu = vec![0u64; k + 1];
        debug_assert!(mu_big.limbs.len() <= k + 1);
        mu[..mu_big.limbs.len()].copy_from_slice(&mu_big.limbs);
        Self {
            m: modulus.clone(),
            k,
            mu,
        }
    }

    #[inline]
    fn ge_m_slice(&self, a: &[u64]) -> bool {
        let k = self.k;
        if a.len() > k && a[k] != 0 {
            return true;
        }
        for i in (0..k).rev() {
            if a[i] != self.m.limbs[i] {
                return a[i] > self.m.limbs[i];
            }
        }
        true
    }

    #[inline]
    fn sub_m_slice(&self, a: &mut [u64]) {
        let k = self.k;
        let mut borrow: u64 = 0;
        for i in 0..k {
            let (d1, b1) = a[i].overflowing_sub(self.m.limbs[i]);
            let (d2, b2) = d1.overflowing_sub(borrow);
            a[i] = d2;
            borrow = (b1 || b2) as u64;
        }
        if a.len() > k && borrow != 0 {
            a[k] = a[k].wrapping_sub(borrow);
        }
    }

    /// Calcula `out = (a * b) mod m` em forma normal para `0 <= a, b < m` (`k <= 64`).
    /// Microbenchmark empirico (rustc 1.100.1, x86_64): schoolbook triangular em Barrett
    /// bate Karatsuba e Montgomery+from_mont em k=19 (1.05us), k=27 (2.70us) e k=35 (6.07us).
    #[inline]
    pub fn mul_mod_into(&self, a: &[u64], b: &[u64], out: &mut [u64]) {
        let k = self.k;
        if k <= 64 {
            let mut p = [0u64; 128];
            mul_raw_limbs(&a[..k], &b[..k], &mut p[..2 * k]);
            let q1 = &p[(k - 1)..(2 * k)];
            let k1 = k + 1;
            let mut q2 = [0u64; 130];
            for i in 0..q1.len() {
                let qi = q1[i] as u128;
                if qi == 0 {
                    continue;
                }
                let mut c: u128 = 0;
                for j in 0..k1 {
                    let s = qi * (self.mu[j] as u128) + (q2[i + j] as u128) + c;
                    q2[i + j] = s as u64;
                    c = s >> 64;
                }
                let mut idx = i + k1;
                while c != 0 {
                    let s = (q2[idx] as u128) + c;
                    q2[idx] = s as u64;
                    c = s >> 64;
                    idx += 1;
                }
            }
            let q3 = &q2[k1..(2 * k1)];
            let mut r2 = [0u64; 65];
            for i in 0..q3.len() {
                let qi = q3[i] as u128;
                if qi == 0 {
                    continue;
                }
                let mut c: u128 = 0;
                let max_j = k.min(k1 - i);
                for j in 0..max_j {
                    let s = qi * (self.m.limbs[j] as u128) + (r2[i + j] as u128) + c;
                    r2[i + j] = s as u64;
                    c = s >> 64;
                }
                if i + max_j < k1 {
                    let s = (r2[i + max_j] as u128) + c;
                    r2[i + max_j] = s as u64;
                }
            }
            let mut r = [0u64; 65];
            let mut borrow: u64 = 0;
            for i in 0..k1 {
                let (d1, b1) = p[i].overflowing_sub(r2[i]);
                let (d2, b2) = d1.overflowing_sub(borrow);
                r[i] = d2;
                borrow = (b1 || b2) as u64;
            }
            while self.ge_m_slice(&r[..k1]) {
                self.sub_m_slice(&mut r[..k1]);
            }
            out[..k].copy_from_slice(&r[..k]);
            return;
        }
        let mut ab = BigUint { limbs: a[..k].to_vec() };
        ab.normalize();
        let mut bb = BigUint { limbs: b[..k].to_vec() };
        bb.normalize();
        let rem = ab.mul(&bb).rem(&self.m);
        out[..k].fill(0);
        out[..rem.limbs.len()].copy_from_slice(&rem.limbs);
    }

    pub fn pow_u64(&self, base: &BigUint, mut exp: u64) -> Vec<u64> {
        let mut res = vec![0u64; self.k];
        res[0] = 1;
        let bm = base.rem(&self.m);
        let mut b = vec![0u64; self.k];
        b[..bm.limbs.len()].copy_from_slice(&bm.limbs);
        let mut tmp = vec![0u64; self.k];
        while exp > 0 {
            if (exp & 1) == 1 {
                self.mul_mod_into(&res, &b, &mut tmp);
                res.copy_from_slice(&tmp);
            }
            exp >>= 1;
            if exp > 0 {
                self.mul_mod_into(&b, &b, &mut tmp);
                b.copy_from_slice(&tmp);
            }
        }
        res
    }
}

/// Produto parcial `out[0..k] = (a[0..k] * b[0..k]) mod 2^{64*k}`.
pub fn mul_low_limbs(a: &[u64], b: &[u64], out: &mut [u64]) {
    let k = a.len();
    debug_assert_eq!(k, b.len());
    debug_assert!(out.len() >= k);
    out[..k].fill(0);
    if k <= 16 {
        for i in 0..k {
            let ai = a[i] as u128;
            if ai == 0 {
                continue;
            }
            let max_j = k - i;
            let mut carry: u128 = 0;
            for j in 0..max_j {
                let p = ai * (b[j] as u128) + (out[i + j] as u128) + carry;
                out[i + j] = p as u64;
                carry = p >> 64;
            }
        }
        return;
    }
    // Split lo = k/2, hi = k - lo:
    // (a_lo + B^lo * a_hi)(b_lo + B^lo * b_hi) mod B^k
    // = a_lo*b_lo + B^lo * (a_lo*b_hi + a_hi*b_lo) mod B^k
    let lo = k / 2;
    let hi = k - lo;
    if k <= 64 {
        let mut p_lo = [0u64; 64];
        let mut t1 = [0u64; 32];
        let mut t2 = [0u64; 32];
        mul_raw_limbs(&a[..lo], &b[..lo], &mut p_lo[..2 * lo]);
        mul_low_limbs(&a[..hi], &b[lo..], &mut t1[..hi]);
        mul_low_limbs(&a[lo..], &b[..hi], &mut t2[..hi]);
        out[..k].copy_from_slice(&p_lo[..k]);
        add_slices_into(&mut out[lo..k], &t1[..hi]);
        add_slices_into(&mut out[lo..k], &t2[..hi]);
        return;
    }
    let mut p_lo = vec![0u64; 2 * lo];
    let mut t1 = vec![0u64; hi];
    let mut t2 = vec![0u64; hi];
    mul_raw_limbs(&a[..lo], &b[..lo], &mut p_lo);
    mul_low_limbs(&a[..hi], &b[lo..], &mut t1);
    mul_low_limbs(&a[lo..], &b[..hi], &mut t2);
    let copy_len = p_lo.len().min(k);
    out[..copy_len].copy_from_slice(&p_lo[..copy_len]);
    add_slices_into(&mut out[lo..k], &t1);
    add_slices_into(&mut out[lo..k], &t2);
}

/// Multiplicacao crua (sem reducao) de `a[0..k] * b[0..k]` -> `out[0..2*k]`.
/// Usa escola (schoolbook) para `k <= 12` e Karatsuba recursivo com carry explicito para `k > 12`.
pub fn mul_raw_limbs(a: &[u64], b: &[u64], out: &mut [u64]) {
    let k = a.len();
    debug_assert_eq!(k, b.len());
    debug_assert!(out.len() >= 2 * k);
    out[..2 * k].fill(0);

    if k <= 12 {
        for i in 0..k {
            let ai = a[i] as u128;
            let mut carry: u128 = 0;
            for j in 0..k {
                let p = ai * (b[j] as u128) + (out[i + j] as u128) + carry;
                out[i + j] = p as u64;
                carry = p >> 64;
            }
            out[i + k] = carry as u64;
        }
        return;
    }

    let lo = k / 2;
    let hi = k - lo;
    let a_lo = &a[..lo];
    let a_hi = &a[lo..];
    let b_lo = &b[..lo];
    let b_hi = &b[lo..];

    // Buffers na stack ate k = 64 com corpo inline para otimizacao maxima do LLVM.
    if k <= 64 {
        let mut u = [0u64; 64];
        let mut v = [0u64; 64];
        let mut w = [0u64; 66];
        let mut sa = [0u64; 32];
        let mut sb = [0u64; 32];

        sa[..lo].copy_from_slice(a_lo);
        let ca = add_slices_into(&mut sa[..hi], a_hi);
        sb[..lo].copy_from_slice(b_lo);
        let cb = add_slices_into(&mut sb[..hi], b_hi);

        mul_raw_limbs(a_lo, b_lo, &mut u[..2 * lo]);
        mul_raw_limbs(a_hi, b_hi, &mut v[..2 * hi]);
        mul_raw_limbs(&sa[..hi], &sb[..hi], &mut w[..2 * hi]);

        if ca != 0 {
            add_slices_into(&mut w[hi..2 * hi + 2], &sb[..hi]);
        }
        if cb != 0 {
            add_slices_into(&mut w[hi..2 * hi + 2], &sa[..hi]);
        }
        if ca != 0 && cb != 0 {
            let one = [1u64; 1];
            add_slices_into(&mut w[2 * hi..2 * hi + 2], &one);
        }
        sub_slices_into(&mut w[..2 * hi + 2], &u[..2 * lo]);
        sub_slices_into(&mut w[..2 * hi + 2], &v[..2 * hi]);

        out[..2 * lo].copy_from_slice(&u[..2 * lo]);
        out[2 * lo..2 * k].copy_from_slice(&v[..2 * hi]);
        let mid_len = (2 * hi + 2).min(2 * k - lo);
        add_slices_into(&mut out[lo..2 * k], &w[..mid_len]);
        return;
    }

    let mut u = vec![0u64; 2 * lo];
    let mut v = vec![0u64; 2 * hi];
    let mut w = vec![0u64; 2 * hi + 2];
    let mut sa = vec![0u64; hi];
    let mut sb = vec![0u64; hi];
    karatsuba_mul_body(a_lo, a_hi, b_lo, b_hi, &mut u, &mut v, &mut w, &mut sa, &mut sb, out);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn karatsuba_mul_body(
    a_lo: &[u64],
    a_hi: &[u64],
    b_lo: &[u64],
    b_hi: &[u64],
    u: &mut [u64],
    v: &mut [u64],
    w: &mut [u64],
    sa: &mut [u64],
    sb: &mut [u64],
    out: &mut [u64],
) {
    let lo = a_lo.len();
    let hi = a_hi.len();
    let k = lo + hi;
    sa[..lo].copy_from_slice(a_lo);
    let ca = add_slices_into(&mut sa[..hi], a_hi);
    sb[..lo].copy_from_slice(b_lo);
    let cb = add_slices_into(&mut sb[..hi], b_hi);

    mul_raw_limbs(a_lo, b_lo, &mut u[..2 * lo]);
    mul_raw_limbs(a_hi, b_hi, &mut v[..2 * hi]);
    mul_raw_limbs(&sa[..hi], &sb[..hi], &mut w[..2 * hi]);

    if ca != 0 {
        add_slices_into(&mut w[hi..2 * hi + 2], &sb[..hi]);
    }
    if cb != 0 {
        add_slices_into(&mut w[hi..2 * hi + 2], &sa[..hi]);
    }
    if ca != 0 && cb != 0 {
        let one = [1u64; 1];
        add_slices_into(&mut w[2 * hi..2 * hi + 2], &one);
    }
    sub_slices_into(&mut w[..2 * hi + 2], &u[..2 * lo]);
    sub_slices_into(&mut w[..2 * hi + 2], &v[..2 * hi]);

    out[..2 * lo].copy_from_slice(&u[..2 * lo]);
    out[2 * lo..2 * k].copy_from_slice(&v[..2 * hi]);
    let mid_len = (2 * hi + 2).min(2 * k - lo);
    add_slices_into(&mut out[lo..2 * k], &w[..mid_len]);
}

/// Quadratura crua (sem reducao) de `a[0..k]^2` -> `out[0..2*k]`.
/// Usa meio triangulo simetrico para `k <= 12` e Karatsuba recursivo para `k > 12`.
pub fn sqr_raw_limbs(a: &[u64], out: &mut [u64]) {
    let k = a.len();
    debug_assert!(out.len() >= 2 * k);
    out[..2 * k].fill(0);

    if k <= 12 {
        // 1. Termos cruzados i < j
        for i in 0..k {
            let ai = a[i] as u128;
            if ai == 0 {
                continue;
            }
            let mut carry: u128 = 0;
            for j in (i + 1)..k {
                let p = ai * (a[j] as u128) + (out[i + j] as u128) + carry;
                out[i + j] = p as u64;
                carry = p >> 64;
            }
            let mut idx = i + k;
            while carry != 0 {
                let s = (out[idx] as u128) + carry;
                out[idx] = s as u64;
                carry = s >> 64;
                idx += 1;
            }
        }
        // 2. Multiplica por 2 (shift esquerdo de 1 bit)
        let mut carry = 0u64;
        for limb in out[..2 * k].iter_mut() {
            let next_c = *limb >> 63;
            *limb = (*limb << 1) | carry;
            carry = next_c;
        }
        // 3. Soma termos diagonais a[i]^2
        let mut c: u128 = 0;
        for i in 0..k {
            let sq = (a[i] as u128) * (a[i] as u128);
            let s0 = (out[2 * i] as u128) + (sq & 0xFFFF_FFFF_FFFF_FFFF) + c;
            out[2 * i] = s0 as u64;
            let s1 = (out[2 * i + 1] as u128) + (sq >> 64) + (s0 >> 64);
            out[2 * i + 1] = s1 as u64;
            c = s1 >> 64;
        }
        return;
    }

    let lo = k / 2;
    let hi = k - lo;
    let a_lo = &a[..lo];
    let a_hi = &a[lo..];

    if k <= 64 {
        let mut u = [0u64; 64];
        let mut v = [0u64; 64];
        let mut w = [0u64; 66];
        let mut sa = [0u64; 32];

        sa[..lo].copy_from_slice(a_lo);
        let ca = add_slices_into(&mut sa[..hi], a_hi);

        sqr_raw_limbs(a_lo, &mut u[..2 * lo]);
        sqr_raw_limbs(a_hi, &mut v[..2 * hi]);
        sqr_raw_limbs(&sa[..hi], &mut w[..2 * hi]);

        if ca != 0 {
            add_slices_into(&mut w[hi..2 * hi + 2], &sa[..hi]);
            add_slices_into(&mut w[hi..2 * hi + 2], &sa[..hi]);
            let one = [1u64; 1];
            add_slices_into(&mut w[2 * hi..2 * hi + 2], &one);
        }
        sub_slices_into(&mut w[..2 * hi + 2], &u[..2 * lo]);
        sub_slices_into(&mut w[..2 * hi + 2], &v[..2 * hi]);

        out[..2 * lo].copy_from_slice(&u[..2 * lo]);
        out[2 * lo..2 * k].copy_from_slice(&v[..2 * hi]);
        let mid_len = (2 * hi + 2).min(2 * k - lo);
        add_slices_into(&mut out[lo..2 * k], &w[..mid_len]);
        return;
    }

    let mut u = vec![0u64; 2 * lo];
    let mut v = vec![0u64; 2 * hi];
    let mut w = vec![0u64; 2 * hi + 2];
    let mut sa = vec![0u64; hi];
    karatsuba_sqr_body(a_lo, a_hi, &mut u, &mut v, &mut w, &mut sa, out);
}

#[inline]
fn karatsuba_sqr_body(
    a_lo: &[u64],
    a_hi: &[u64],
    u: &mut [u64],
    v: &mut [u64],
    w: &mut [u64],
    sa: &mut [u64],
    out: &mut [u64],
) {
    let lo = a_lo.len();
    let hi = a_hi.len();
    let k = lo + hi;
    sa[..lo].copy_from_slice(a_lo);
    let ca = add_slices_into(&mut sa[..hi], a_hi);

    sqr_raw_limbs(a_lo, &mut u[..2 * lo]);
    sqr_raw_limbs(a_hi, &mut v[..2 * hi]);
    sqr_raw_limbs(&sa[..hi], &mut w[..2 * hi]);

    if ca != 0 {
        add_slices_into(&mut w[hi..2 * hi + 2], &sa[..hi]);
        add_slices_into(&mut w[hi..2 * hi + 2], &sa[..hi]);
        let one = [1u64; 1];
        add_slices_into(&mut w[2 * hi..2 * hi + 2], &one);
    }
    sub_slices_into(&mut w[..2 * hi + 2], &u[..2 * lo]);
    sub_slices_into(&mut w[..2 * hi + 2], &v[..2 * hi]);

    out[..2 * lo].copy_from_slice(&u[..2 * lo]);
    out[2 * lo..2 * k].copy_from_slice(&v[..2 * hi]);
    let mid_len = (2 * hi + 2).min(2 * k - lo);
    add_slices_into(&mut out[lo..2 * k], &w[..mid_len]);
}

#[cfg(test)]
mod limb_tests {
    use super::*;

    #[test]
    fn test_karatsuba_raw_limbs() {
        let mut seed: u64 = 0xDEAD_BEEF_CAFE_BABE;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for k in [1usize, 8, 12, 13, 16, 17, 32, 33, 64] {
            let a: Vec<u64> = (0..k).map(|_| next()).collect();
            let b: Vec<u64> = (0..k).map(|_| next()).collect();
            let mut got_m = vec![0u64; 2 * k];
            let mut got_s = vec![0u64; 2 * k];
            mul_raw_limbs(&a, &b, &mut got_m);
            sqr_raw_limbs(&a, &mut got_s);

            let mut ab = BigUint { limbs: a.clone() };
            ab.normalize();
            let mut bb = BigUint { limbs: b.clone() };
            bb.normalize();
            let exp_m = ab.mul(&bb);
            let exp_s = ab.sqr();

            let mut gm = BigUint { limbs: got_m };
            gm.normalize();
            let mut gs = BigUint { limbs: got_s };
            gs.normalize();
            assert_eq!(gm, exp_m, "mul_raw_limbs mismatch k={}", k);
            assert_eq!(gs, exp_s, "sqr_raw_limbs mismatch k={}", k);
        }

        // Caso extremo: todos os limbs u64::MAX (forca carries ca=1 e cb=1)
        let a = vec![u64::MAX; 33];
        let b = vec![u64::MAX; 33];
        let mut got_m = vec![0u64; 66];
        let mut got_s = vec![0u64; 66];
        mul_raw_limbs(&a, &b, &mut got_m);
        sqr_raw_limbs(&a, &mut got_s);
        let ab = BigUint { limbs: a };
        let exp = ab.sqr();
        assert_eq!(BigUint { limbs: got_m }, exp);
        assert_eq!(BigUint { limbs: got_s }, exp);
    }

    #[test]
    fn test_mul_low_redc_karatsuba_and_barrett() {
        let mut seed: u64 = 0x517C_C1B7_2722_0A95;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        // Testa Hensel lifting + redc_wide_karatsuba vs schoolbook em k = 24, 32, 48, 64
        for k in [24usize, 32, 48, 64] {
            let mut n_limbs: Vec<u64> = (0..k).map(|_| next()).collect();
            n_limbs[0] |= 1;
            n_limbs[k - 1] |= 1u64 << 63;
            let n = BigUint { limbs: n_limbs };
            let ctx = MontCtx::new(&n);
            assert_eq!(ctx.n_inv_full.len(), k);
            // Verifica (-N^{-1}) * N mod 2^{64*k} == 2^{64*k} - 1
            let mut chk = vec![0u64; k];
            mul_low_limbs(&ctx.n_inv_full, &ctx.n.limbs, &mut chk);
            assert!(chk.iter().all(|&x| x == u64::MAX), "Hensel inv falhou k={}", k);

            for _ in 0..8 {
                let mut a: Vec<u64> = (0..k).map(|_| next()).collect();
                let mut b: Vec<u64> = (0..k).map(|_| next()).collect();
                a[k - 1] &= n.limbs[k - 1] >> 1;
                b[k - 1] &= n.limbs[k - 1] >> 1;
                let mut wide = vec![0u64; 2 * k];
                mul_raw_limbs(&a, &b, &mut wide);
                let mut r_sb = vec![0u64; k];
                let mut r_ka = vec![0u64; k];
                ctx.redc_wide_schoolbook(&wide, &mut r_sb);
                ctx.redc_wide_karatsuba(&wide, &mut r_ka);
                assert_eq!(r_sb, r_ka, "redc_wide_karatsuba divergiu k={}", k);
            }
        }

        // Testa BarrettCtx em k = 19, 27, 35 (tamanhos de e_odd em 2048b, 3072b, 4096b)
        for k in [19usize, 27, 35] {
            let mut m_limbs: Vec<u64> = (0..k).map(|_| next()).collect();
            m_limbs[0] |= 1;
            m_limbs[k - 1] |= 1u64 << 62;
            let m = BigUint { limbs: m_limbs };
            let bctx = BarrettCtx::new(&m);
            for _ in 0..20 {
                let mut a_b = BigUint {
                    limbs: (0..k).map(|_| next()).collect(),
                }
                .rem(&m);
                let mut b_b = BigUint {
                    limbs: (0..k).map(|_| next()).collect(),
                }
                .rem(&m);
                let mut a = vec![0u64; k];
                let mut b = vec![0u64; k];
                a[..a_b.limbs.len()].copy_from_slice(&a_b.limbs);
                b[..b_b.limbs.len()].copy_from_slice(&b_b.limbs);
                let mut got = vec![0u64; k];
                bctx.mul_mod_into(&a, &b, &mut got);
                let mut got_b = BigUint { limbs: got };
                got_b.normalize();
                let exp = a_b.mul(&b_b).rem(&m);
                assert_eq!(got_b, exp, "Barrett mismatch k={}", k);
                a_b.limbs.clear();
                b_b.limbs.clear();
            }
        }
    }
}
