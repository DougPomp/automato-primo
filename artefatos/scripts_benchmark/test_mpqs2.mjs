import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import { generateRsaPair, gcd, modPow, modInverse } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

function modPowNum(base, exp, m) {
  let res = 1;
  let b = ((base % m) + m) % m;
  let e = exp;
  while (e > 0) {
    if (e & 1) res = Math.imul(res, b) % m; // wait: if m < 46340 Math.imul is safe; for m < 94906265 (res * b) % m in Float64 is exact!
    b = (b * b) % m;
    e = Math.floor(e / 2);
  }
  return res;
}

function modMul53(a, b, m) {
  return (a * b) % m; // exact in Float64 when m <= 94,906,265
}

function powMod53(base, exp, m) {
  let res = 1;
  let b = ((base % m) + m) % m;
  let e = exp;
  while (e > 0) {
    if (e % 2 === 1) res = (res * b) % m;
    b = (b * b) % m;
    e = Math.floor(e / 2);
  }
  return res;
}

function invMod53(a, m) {
  let u = m, v = ((a % m) + m) % m, x = 0, y = 1;
  while (v !== 0) {
    const q = Math.floor(u / v);
    const r = u - q * v; u = v; v = r;
    const nx = x - q * y; x = y; y = nx;
  }
  return ((x % m) + m) % m;
}

function tonelliShanks(nModP, p) {
  if (p === 2) return nModP & 1;
  if ((p & 3) === 3) return powMod53(nModP, (p + 1) / 4, p);
  let q = p - 1, s = 0;
  while ((q & 1) === 0) { q /= 2; s++; }
  let z = 2;
  while (powMod53(z, (p - 1) / 2, p) !== p - 1) z++;
  let m = s;
  let c = powMod53(z, q, p);
  let t = powMod53(nModP, q, p);
  let r = powMod53(nModP, (q + 1) / 2, p);
  while (t !== 1) {
    let i = 1, temp = (t * t) % p;
    while (temp !== 1) { temp = (temp * temp) % p; i++; }
    const b = powMod53(c, 1 << (m - i - 1), p);
    m = i;
    c = (b * b) % p;
    t = (t * c) % p;
    r = (r * b) % p;
  }
  return r;
}

function isSmallPrime(x) {
  if (x < 2) return false;
  if (x % 2 === 0) return x === 2;
  for (let d = 3; d * d <= x; d += 2) if (x % d === 0) return false;
  return true;
}

function isqrtBig(n) {
  let x = 1n << BigInt(Math.ceil(n.toString(2).length / 2));
  while (true) {
    const y = (x + n / x) >> 1n;
    if (y >= x) return x;
    x = y;
  }
}

export function mpqsFactor(n) {
  const bits = n.toString(2).length;
  const fbTarget = bits <= 105 ? 200 : bits <= 132 ? 420 : 800;
  const M = bits <= 105 ? 16384 : 32768;

  // Build factor base: index 0 is -1, index 1 is 2, followed by odd primes with (n|p) = 1
  const fb = [{ p: -1, pBig: -1n, r: 0, logp: 0 }];
  fb.push({ p: 2, pBig: 2n, r: Number(n & 1n), logp: 64 });
  for (let p = 3; fb.length < fbTarget; p += 2) {
    if (!isSmallPrime(p)) continue;
    const rem = Number(n % BigInt(p));
    if (rem === 0) return BigInt(p);
    if (powMod53(rem, (p - 1) / 2, p) === 1) {
      const r = tonelliShanks(rem, p);
      fb.push({ p, pBig: BigInt(p), r, logp: Math.round(Math.log2(p) * 64) });
    }
  }

  const F = fb.length;
  const maxPrime = fb[F - 1].p;
  const lpBound = BigInt(Math.min(maxPrime * maxPrime - 1, maxPrime * 96));
  const needed = F + 16;
  const words = Math.ceil(F / 32);

  // Target q near sqrt(sqrt(2*n) / M)
  const targetA = isqrtBig(2n * n) / BigInt(M);
  let qCand = Number(isqrtBig(targetA));
  if (qCand <= maxPrime + 2) qCand = maxPrime + 3;
  qCand |= 3; // q === 3 (mod 4)

  const relations = []; // { lhs: BigInt, exp: Int32Array(F), parity: Uint32Array(words) }
  const partials = new Map(); // lp (Number) -> { lhs: BigInt, exp: Int32Array(F) }
  const sieve = new Int16Array(2 * M);

  // Threshold: target value |g(x)| ~ sqrt(n/2) * M -> log2 * 64 minus slack for 1LP
  const approxGBits = bits / 2 + Math.log2(M) - 0.5;
  const threshold = Math.round((approxGBits - Math.log2(Number(lpBound)) - 1.5) * 64);

  let polys = 0;
  while (relations.length < needed) {
    // Next prime q === 3 (mod 4) with Legendre(n, q) === 1
    while (true) {
      qCand += 4;
      if (!isSmallPrime(qCand)) continue;
      const remQ = Number(n % BigInt(qCand));
      if (remQ === 0) return BigInt(qCand);
      if (powMod53(remQ, (qCand - 1) / 2, qCand) === 1) break;
    }
    polys++;

    const qBig = BigInt(qCand);
    const a = qBig * qBig;
    // Hensel lift b0^2 === n (mod q) -> b^2 === n (mod q^2)
    const remQ = Number(n % qBig);
    const b0 = BigInt(powMod53(remQ, (qCand + 1) / 4, qCand));
    const inv2b0 = BigInt(invMod53(Number((2n * b0) % qBig), qCand));
    const kLift = (((n - b0 * b0) / qBig) % qBig + qBig) % qBig * inv2b0 % qBig;
    const b = b0 + kLift * qBig; // b^2 === n (mod a)
    const c = (b * b - n) / a;

    sieve.fill(0);
    const bMod = new Int32Array(F);
    const aMod = new Int32Array(F);
    for (let i = 1; i < F; i++) {
      const p = fb[i].p;
      if (p < 13) continue; // skip tiny primes in sieve, adjust threshold slightly
      const aMp = Number(a % fb[i].pBig);
      const bMp = Number(((b % fb[i].pBig) + fb[i].pBig) % fb[i].pBig);
      const invA = invMod53(aMp, p);
      const r = fb[i].r;
      const logp = fb[i].logp;
      // Solve a*x + b === +-r (mod p) -> x === (+-r - b) * invA (mod p), shifted by +M
      let x1 = (((r - bMp + p) % p) * invA + M) % p;
      let x2 = (((p - r - bMp + p) % p) * invA + M) % p;
      const len = 2 * M;
      for (let idx = x1; idx < len; idx += p) sieve[idx] += logp;
      if (x2 !== x1) {
        for (let idx = x2; idx < len; idx += p) sieve[idx] += logp;
      }
    }

    const slack = 18 * 64; // account for skipped p < 13
    const cut = threshold - slack;
    const len = 2 * M;
    for (let idx = 0; idx < len; idx++) {
      if (sieve[idx] < cut) continue;
      const x = BigInt(idx - M);
      const axPlusB = a * x + b;
      let gx = a * x * x + 2n * b * x + c;
      if (gx === 0n) {
        const d = gcd(axPlusB < 0n ? -axPlusB : axPlusB, n);
        if (d > 1n && d < n) return d;
        continue;
      }
      const exp = new Int32Array(F);
      if (gx < 0n) {
        exp[0] = 1;
        gx = -gx;
      }
      for (let i = 1; i < F; i++) {
        const pBig = fb[i].pBig;
        if (gx % pBig === 0n) {
          let cnt = 0;
          do {
            gx /= pBig;
            cnt++;
          } while (gx % pBig === 0n);
          exp[i] = cnt;
        }
        if (gx === 1n) break;
      }
      // Note: (a*x + b)^2 - n = a * g_orig(x) = q^2 * g_orig(x).
      // Thus ((a*x + b) * q^-1 mod n)^2 === g_orig(x) (mod n)!
      const invQ = modInverse(qBig, n);
      const lhs = (((axPlusB % n) + n) % n * invQ) % n;

      if (gx === 1n) {
        const parity = new Uint32Array(words);
        for (let i = 0; i < F; i++) {
          if (exp[i] & 1) parity[i >>> 5] |= (1 << (i & 31));
        }
        relations.push({ lhs, exp, parity });
        if (relations.length >= needed) break;
      } else if (gx <= lpBound) {
        const lp = Number(gx);
        const prev = partials.get(lp);
        if (!prev) {
          partials.set(lp, { lhs, exp });
        } else {
          // Combine two partial relations sharing lp:
          // (lhs1 * lhs2 * lp^-1)^2 === (g1/lp) * (g2/lp) (mod n)
          const invLp = modInverse(gx, n);
          const combLhs = (((prev.lhs * lhs) % n) * invLp) % n;
          const combExp = new Int32Array(F);
          const parity = new Uint32Array(words);
          for (let i = 0; i < F; i++) {
            const sum = prev.exp[i] + exp[i];
            combExp[i] = sum;
            if (sum & 1) parity[i >>> 5] |= (1 << (i & 31));
          }
          relations.push({ lhs: combLhs, exp: combExp, parity });
          if (relations.length >= needed) break;
        }
      }
    }
  }

  // Gaussian elimination over GF(2): find nullspace of rows (relations.length x F)
  const R = relations.length;
  const mat = relations.map(r => r.parity.slice());
  // Track row combinations using BigInt bitmask! (1 BigInt per row of R bits — exact and tiny!)
  const history = Array.from({ length: R }, (_, i) => 1n << BigInt(i));
  const usedPivot = new Uint8Array(R);

  for (let col = 0; col < F; col++) {
    const w = col >>> 5;
    const mask = 1 << (col & 31);
    let pivot = -1;
    for (let row = 0; row < R; row++) {
      if (!usedPivot[row] && (mat[row][w] & mask) !== 0) {
        pivot = row;
        break;
      }
    }
    if (pivot === -1) continue;
    usedPivot[pivot] = 1;
    const pRow = mat[pivot];
    const pHist = history[pivot];
    for (let row = 0; row < R; row++) {
      if (row !== pivot && (mat[row][w] & mask) !== 0) {
        const rRow = mat[row];
        for (let k = 0; k < words; k++) rRow[k] ^= pRow[k];
        history[row] ^= pHist;
      }
    }
  }

  // Every row with !usedPivot[row] has mat[row] === 0 -> linear dependency in GF(2)!
  for (let row = 0; row < R; row++) {
    if (usedPivot[row]) continue;
    const mask = history[row];
    let X = 1n;
    const totalExp = new Int32Array(F);
    for (let i = 0; i < R; i++) {
      if (((mask >> BigInt(i)) & 1n) !== 0n) {
        X = (X * relations[i].lhs) % n;
        const rexp = relations[i].exp;
        for (let j = 0; j < F; j++) totalExp[j] += rexp[j];
      }
    }
    let Y = 1n;
    for (let j = 1; j < F; j++) {
      const half = totalExp[j] >>> 1;
      if (half > 0) {
        Y = (Y * modPow(fb[j].pBig, BigInt(half), n)) % n;
      }
    }
    const d1 = gcd(X >= Y ? X - Y : Y - X, n);
    if (d1 > 1n && d1 < n) return { factor: d1, polys, relations: R, fbSize: F };
    const d2 = gcd(X + Y, n);
    if (d2 > 1n && d2 < n) return { factor: d2, polys, relations: R, fbSize: F };
  }
  throw new Error('Nullspace did not yield non-trivial factor');
}

for (let t = 1; t <= 5; t++) {
  const key = generateRsaPair('128');
  const n = BigInt(key.n);
  const t0 = performance.now();
  const res = mpqsFactor(n);
  const dt = (performance.now() - t0).toFixed(1);
  const f = typeof res === 'bigint' ? res : res.factor;
  console.log(`Test ${t} (${key.bits} bits): ${dt} ms | polys=${res.polys} rels=${res.relations} fb=${res.fbSize} | match=${n % f === 0n && f > 1n && f < n}`);
}
