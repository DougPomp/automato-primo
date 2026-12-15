import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import os from 'node:os';
import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import { generateRandomPrime, gcd, modPow, modInverse } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

function powModSmall(base, exp, m) {
  let res = 1;
  let b = ((base % m) + m) % m;
  let e = exp;
  while (e > 0) {
    if (e & 1) res = (res * b) % m;
    b = (b * b) % m;
    e = Math.floor(e / 2);
  }
  return res;
}

function invModSmall(a, m) {
  let u = m, v = ((a % m) + m) % m, x = 0, y = 1;
  while (v !== 0) {
    const q = (u / v) | 0;
    const r = u - q * v; u = v; v = r;
    const nx = x - q * y; x = y; y = nx;
  }
  return x < 0 ? x + m : x;
}

function tonelliShanksSmall(nModP, p) {
  if (p === 2) return nModP & 1;
  if ((p & 3) === 3) return powModSmall(nModP, (p + 1) >> 2, p);
  let q = p - 1, s = 0;
  while ((q & 1) === 0) { q >>= 1; s++; }
  let z = 2;
  while (powModSmall(z, (p - 1) >> 1, p) !== p - 1) z++;
  let m = s;
  let c = powModSmall(z, q, p);
  let t = powModSmall(nModP, q, p);
  let r = powModSmall(nModP, (q + 1) >> 1, p);
  while (t !== 1) {
    let i = 1, temp = (t * t) % p;
    while (temp !== 1) { temp = (temp * temp) % p; i++; }
    const b = powModSmall(c, 1 << (m - i - 1), p);
    m = i;
    c = (b * b) % p;
    t = (t * c) % p;
    r = (r * b) % p;
  }
  return r;
}

let cachedPrimes = [2];
let cachedLimit = 2;
function getPrimesUpTo(limit) {
  if (limit <= cachedLimit) return cachedPrimes;
  const comp = new Uint8Array(limit + 1);
  const out = [2];
  for (let i = 3; i <= limit; i += 2) {
    if (!comp[i]) {
      out.push(i);
      if (i * i <= limit) {
        for (let j = i * i; j <= limit; j += 2 * i) comp[j] = 1;
      }
    }
  }
  cachedPrimes = out;
  cachedLimit = limit;
  return out;
}

const KS_MULTIPLIERS = [
  1, 3, 5, 7, 11, 13, 15, 17, 19, 21, 23, 29, 31, 33, 35, 37, 39, 41, 43,
  47, 51, 53, 55, 57, 59, 61, 65, 67, 69, 71, 73, 77, 79, 83, 85, 87, 89, 91, 93, 95, 97,
];

function chooseKnuthSchroeppel(n) {
  const primes = getPrimesUpTo(1000);
  let bestK = 1, bestScore = -1e9;
  for (const k of KS_MULTIPLIERS) {
    const kn = n * BigInt(k);
    let score = -0.5 * Math.log(k);
    const mod8 = Number(kn & 7n);
    if (mod8 === 1) score += 2.0 * Math.LN2;
    else if (mod8 === 5) score += 1.0 * Math.LN2;
    else score += 0.5 * Math.LN2;
    for (let idx = 1; idx < 45; idx++) {
      const p = primes[idx];
      const rem = Number(kn % BigInt(p));
      if (rem === 0) score += Math.log(p) / p;
      else if (powModSmall(rem, (p - 1) >> 1, p) === 1) score += (2 * Math.log(p)) / (p - 1);
    }
    if (score > bestScore) { bestScore = score; bestK = k; }
  }
  return bestK;
}

function isqrt(n) {
  if (n < 2n) return n;
  let x = 1n << BigInt(Math.ceil(n.toString(2).length / 2));
  while (true) {
    const y = (x + n / x) >> 1n;
    if (y >= x) return x;
    x = y;
  }
}

function splitCofactorBounded(m) {
  // Bounded Pollard-Brent (max 512 steps) — never hangs!
  for (let c = 1n; c <= 5n; c += 2n) {
    let y = 2n, r = 1, q = 1n, x = 2n, ys = 2n, g = 1n, steps = 0;
    while (g === 1n && steps < 512) {
      x = y;
      for (let i = 0; i < r; i++) y = (y * y + c) % m;
      let k = 0;
      while (k < r && g === 1n && steps < 512) {
        ys = y;
        const lim = Math.min(32, r - k);
        for (let i = 0; i < lim; i++) {
          y = (y * y + c) % m;
          const d = x > y ? x - y : y - x;
          if (d !== 0n) q = (q * d) % m;
        }
        g = gcd(q, m);
        k += lim;
        steps += lim;
      }
      r <<= 1;
    }
    if (g === m) {
      do {
        ys = (ys * ys + c) % m;
        g = gcd(x > ys ? x - ys : ys - x, m);
        steps++;
      } while (g === 1n && steps < 640);
    }
    if (g > 1n && g < m) return g;
  }
  return null;
}

function initCtx(nInput) {
  const n = BigInt(nInput);
  const kMult = chooseKnuthSchroeppel(n);
  const kn = n * BigInt(kMult);
  const bits = kn.toString(2).length;

  const fbTarget = bits <= 105 ? 160
    : bits <= 136 ? 310
    : bits <= 168 ? 820
    : bits <= 198 ? 1600
    : bits <= 222 ? 2500
    : bits <= 250 ? 4500
    : bits <= 280 ? 8000
    : 18000;

  const M = bits <= 136 ? 16384 : bits <= 172 ? 24576 : bits <= 222 ? 49152 : 65536;
  const use2LP = bits >= 190;

  const primePoolLimit = Math.max(120000, fbTarget * 28);
  const primePool = getPrimesUpTo(primePoolLimit);

  const approxGBits = bits / 2 + Math.log2(M) - 0.5;
  const logScale = Math.max(1, Math.ceil((approxGBits - 8) / 108));

  const fbP = new Int32Array(fbTarget);
  const fbR = new Int32Array(fbTarget);
  const fbLog = new Uint8Array(fbTarget);
  const fbBig = new Array(fbTarget);
  fbP[0] = -1; fbBig[0] = -1n;
  fbP[1] = 2;  fbBig[1] = 2n; fbR[1] = 1; fbLog[1] = 1;

  let F = 2;
  for (let pIdx = 1; F < fbTarget && pIdx < primePool.length; pIdx++) {
    const p = primePool[pIdx];
    const pB = BigInt(p);
    const rem = Number(kn % pB);
    if (rem === 0) continue;
    if (powModSmall(rem, (p - 1) >> 1, p) === 1) {
      fbP[F] = p;
      fbBig[F] = pB;
      fbR[F] = tonelliShanksSmall(rem, p);
      fbLog[F] = Math.max(1, Math.round(Math.log2(p) / logScale));
      F++;
    }
  }

  const kPrimes = [];
  {
    let remK = kMult;
    for (let d = 3; d <= remK; d += 2) {
      if (remK % d === 0) {
        kPrimes.push(d);
        while (remK % d === 0) remK /= d;
      }
    }
  }
  const sieveEnd = F;
  const FTotal = sieveEnd + kPrimes.length;
  const P = new Int32Array(FTotal);
  const R = new Int32Array(FTotal);
  const LOG = new Uint8Array(FTotal);
  const PBIG = new Array(FTotal);
  for (let i = 0; i < sieveEnd; i++) {
    P[i] = fbP[i]; R[i] = fbR[i]; LOG[i] = fbLog[i]; PBIG[i] = fbBig[i];
  }
  for (let j = 0; j < kPrimes.length; j++) {
    P[sieveEnd + j] = kPrimes[j];
    PBIG[sieveEnd + j] = BigInt(kPrimes[j]);
  }

  const maxPrime = P[sieveEnd - 1];
  const lpMult = use2LP ? 64 : 128;
  const lpBound = BigInt(maxPrime) * BigInt(Math.min(maxPrime - 1, lpMult));
  const lpBound2 = use2LP ? lpBound * lpBound : lpBound;
  const words = Math.ceil(FTotal / 32);

  const targetA = isqrt(2n * kn) / BigInt(M);
  const targetABits = targetA.toString(2).length;
  const midPrimeBits = Math.log2(P[Math.floor(sieveEnd * 0.6)]);
  const s = bits <= 110 ? 4 : bits <= 140 ? 5 : bits <= 172 ? 6 : bits <= 205 ? 7 : Math.max(7, Math.min(24, Math.round(targetABits / midPrimeBits)));
  const idealQ = Math.pow(2, targetABits / s);
  let centerIdx = 12;
  for (let i = 10; i < sieveEnd - s - 2; i++) {
    if (P[i] >= idealQ) { centerIdx = i; break; }
    centerIdx = i;
  }
  const halfSpan = Math.max(36, s * 5);
  const spanLow = Math.max(8, Math.min(sieveEnd - s - 4, centerIdx - halfSpan));
  const spanHigh = Math.min(sieveEnd - 1, Math.max(spanLow + s + 4, centerIdx + halfSpan));

  const len = 2 * M;
  const extra2LPSlack = use2LP ? Math.min(8.5, Math.log2(lpMult) + 1.5) : 0;
  const rawCut = approxGBits - Math.log2(Number(lpBound)) - 17.5 - extra2LPSlack;
  const cut = Math.max(12, Math.min(112, Math.round(rawCut / logScale)));
  const biasWord = ((128 - cut) & 0xff) * 0x01010101;

  return {
    n, kn, kMult, bits, M, len, s, spanLow, spanHigh, use2LP,
    sieveEnd, FTotal, P, R, LOG, PBIG, lpBound, lpBound2, words, biasWord,
    needed: FTotal + 12,
  };
}

function makeGenerator(ctx, workerIndex) {
  const { n, kn, M, len, s, spanLow, spanHigh, use2LP, sieveEnd, FTotal, P, R, LOG, PBIG, lpBound, lpBound2, biasWord } = ctx;
  const sieveBuf = new ArrayBuffer(len);
  const sieve = new Uint8Array(sieveBuf);
  const sieve32 = new Uint32Array(sieveBuf);
  const len32 = len >>> 2;
  const soln1 = new Int32Array(sieveEnd);
  const soln2 = new Int32Array(sieveEnd);
  const Bainv = new Int32Array(s * sieveEnd);
  const inA = new Uint8Array(sieveEnd);

  let rng = ((Number(n & 0x7fffffffn) ^ Math.imul(workerIndex + 1, 0x9e3779b9)) >>> 0) || 0x1234567;
  const nextRand = () => { rng ^= rng << 13; rng ^= rng >>> 17; rng ^= rng << 5; return rng >>> 0; };

  let chosen = null, a = 1n, b = 0n, B = null, nu = 0;
  const numPolys = 1 << Math.min(20, s - 1);

  function setupNextA() {
    chosen = [];
    inA.fill(0);
    const poolLen = spanHigh - spanLow + 1;
    while (chosen.length < s) {
      const idx = spanLow + (nextRand() % poolLen);
      if (!inA[idx]) { inA[idx] = 1; chosen.push(idx); }
    }
    chosen.sort((u, v) => u - v);
    a = 1n;
    for (let j = 0; j < s; j++) a *= PBIG[chosen[j]];
    B = new Array(s);
    for (let j = 0; j < s; j++) {
      const idx = chosen[j], q = P[idx], qB = PBIG[idx], Aj = a / qB;
      let gamma = (R[idx] * invModSmall(Number(Aj % qB), q)) % q;
      if (gamma > (q >> 1)) gamma = q - gamma;
      B[j] = Aj * BigInt(gamma);
    }
    b = 0n;
    for (let j = 0; j < s; j++) b += B[j];
    for (let i = 2; i < sieveEnd; i++) {
      if (inA[i]) continue;
      const p = P[i], pB = PBIG[i], inv = invModSmall(Number(a % pB), p);
      for (let j = 1; j < s; j++) Bainv[j * sieveEnd + i] = (2 * Number(B[j] % pB) * inv) % p;
      const bMp = Number(((b % pB) + pB) % pB), r = R[i];
      soln1[i] = (((r - bMp + p) % p) * inv + M) % p;
      soln2[i] = (((p - r - bMp + p) % p) * inv + M) % p;
    }
    nu = 0;
  }

  return {
    nextBatch(polyBudget = 64) {
      const fulls = [], partials1 = [], partials2 = [];
      let done = 0;
      while (done < polyBudget) {
        if (chosen === null || nu >= numPolys) setupNextA();
        if (nu > 0) {
          const ell = 31 - Math.clz32(nu & -nu);
          const neg = ((nu ^ (nu >> 1)) >>> ell) & 1;
          const Bj = B[ell + 1], rowOff = (ell + 1) * sieveEnd;
          if (neg) {
            b -= 2n * Bj;
            for (let i = 2; i < sieveEnd; i++) {
              if (inA[i]) continue;
              const p = P[i], d = Bainv[rowOff + i];
              let s1 = soln1[i] + d; if (s1 >= p) s1 -= p; soln1[i] = s1;
              let s2 = soln2[i] + d; if (s2 >= p) s2 -= p; soln2[i] = s2;
            }
          } else {
            b += 2n * Bj;
            for (let i = 2; i < sieveEnd; i++) {
              if (inA[i]) continue;
              const p = P[i], d = Bainv[rowOff + i];
              let s1 = soln1[i] - d; if (s1 < 0) s1 += p; soln1[i] = s1;
              let s2 = soln2[i] - d; if (s2 < 0) s2 += p; soln2[i] = s2;
            }
          }
        }
        nu++; done++;
        const c = (b * b - kn) / a;
        sieve32.fill(biasWord);
        for (let i = 9; i < sieveEnd; i++) {
          if (inA[i]) continue;
          const p = P[i], logp = LOG[i], p4 = p << 2, stop = len - p4;
          let x1 = soln1[i], x2 = soln2[i];
          for (; x1 < stop; x1 += p4) {
            sieve[x1] += logp; sieve[x1 + p] += logp; sieve[x1 + (p << 1)] += logp; sieve[x1 + p * 3] += logp;
          }
          for (; x1 < len; x1 += p) sieve[x1] += logp;
          if (x2 !== soln1[i]) {
            for (; x2 < stop; x2 += p4) {
              sieve[x2] += logp; sieve[x2 + p] += logp; sieve[x2 + (p << 1)] += logp; sieve[x2 + p * 3] += logp;
            }
            for (; x2 < len; x2 += p) sieve[x2] += logp;
          }
        }
        for (let w = 0; w < len32; w++) {
          if ((sieve32[w] & 0x80808080) === 0) continue;
          const baseIdx = w << 2;
          for (let sub = 0; sub < 4; sub++) {
            if ((sieve[baseIdx + sub] & 0x80) === 0) continue;
            const idx = baseIdx + sub;
            const x = BigInt(idx - M);
            const axPlusB = a * x + b;
            let gx = a * x * x + 2n * b * x + c;
            if (gx === 0n) continue;
            const exp = new Int32Array(FTotal);
            if (gx < 0n) { exp[0] = 1; gx = -gx; }
            while ((gx & 1n) === 0n) { gx >>= 1n; exp[1]++; }
            for (let i = 2; i < sieveEnd; i++) {
              if (inA[i]) {
                const pB = PBIG[i];
                while (gx % pB === 0n) { gx /= pB; exp[i]++; }
              } else {
                const rem = idx % P[i];
                if (rem !== soln1[i] && rem !== soln2[i]) continue;
                const pB = PBIG[i];
                do { gx /= pB; exp[i]++; } while (gx % pB === 0n);
              }
              if (gx === 1n) break;
            }
            for (let i = sieveEnd; i < FTotal && gx > 1n; i++) {
              const pB = PBIG[i];
              while (gx % pB === 0n) { gx /= pB; exp[i]++; }
            }
            if (gx > lpBound2) continue;
            for (let j = 0; j < s; j++) exp[chosen[j]]++;
            const lhs = ((axPlusB % n) + n) % n;

            if (gx === 1n) {
              fulls.push({ lhs, exp });
            } else if (gx <= lpBound) {
              partials1.push({ lp: Number(gx), lhs, exp });
            } else if (use2LP) {
              if (modPow(2n, gx - 1n, gx) === 1n) continue; // Likely single prime > lpBound
              const rt = isqrt(gx);
              if (rt * rt === gx) {
                if (rt <= lpBound) fulls.push({ lhs: (lhs * modInverse(rt, n)) % n, exp });
                continue;
              }
              const f1 = splitCofactorBounded(gx);
              if (!f1) continue;
              const f2 = gx / f1;
              if (f1 <= lpBound && f2 <= lpBound) {
                partials2.push({ lp1: Number(f1), lp2: Number(f2), lhs, exp });
              }
            }
          }
        }
      }
      return { polys: done, fulls, partials1, partials2 };
    },
  };
}

function makeAggregator(ctx) {
  const { n, FTotal, words } = ctx;
  const relations = [];
  const ufParent = new Map([[0, 0]]);
  const treeEdge = new Map();
  let polys = 0, cycles = 0;

  function ufFind(v) {
    let cur = v;
    while (true) {
      const p = ufParent.get(cur);
      if (p === undefined) { ufParent.set(cur, cur); return cur; }
      if (p === cur) return cur;
      cur = p;
    }
  }

  function pushRel(lhs, exp) {
    const parity = new Uint32Array(words);
    for (let i = 0; i < FTotal; i++) if (exp[i] & 1) parity[i >>> 5] |= (1 << (i & 31));
    relations.push({ lhs, exp, parity });
  }

  function addEdge(u, v, lhs, exp) {
    const ru = ufFind(u), rv = ufFind(v);
    if (ru === rv) {
      const anc = new Set();
      let cur = u, guard = 0;
      while (cur !== undefined && guard++ < 48) {
        anc.add(cur);
        cur = treeEdge.get(cur)?.parent;
      }
      let lca = v; guard = 0;
      while (lca !== undefined && !anc.has(lca) && guard++ < 48) {
        lca = treeEdge.get(lca)?.parent;
      }
      if (lca === undefined) return;
      let combLhs = lhs;
      const combExp = exp.slice();
      const verts = new Set();
      if (u !== 0) verts.add(u);
      if (v !== 0) verts.add(v);
      cur = u;
      while (cur !== lca) {
        const e = treeEdge.get(cur);
        combLhs = (combLhs * e.lhs) % n;
        for (let i = 0; i < FTotal; i++) combExp[i] += e.exp[i];
        if (e.parent !== 0) verts.add(e.parent);
        cur = e.parent;
      }
      cur = v;
      while (cur !== lca) {
        const e = treeEdge.get(cur);
        combLhs = (combLhs * e.lhs) % n;
        for (let i = 0; i < FTotal; i++) combExp[i] += e.exp[i];
        if (e.parent !== 0) verts.add(e.parent);
        cur = e.parent;
      }
      let denom = 1n;
      for (const lp of verts) denom = (denom * BigInt(lp)) % n;
      if (denom !== 1n) combLhs = (combLhs * modInverse(denom, n)) % n;
      pushRel(combLhs, combExp);
      cycles++;
      return;
    }
    // Re-root u component at u and link u -> v
    let curr = u, prev = v, pLhs = lhs, pExp = exp;
    while (curr !== undefined) {
      const old = treeEdge.get(curr);
      treeEdge.set(curr, { parent: prev, lhs: pLhs, exp: pExp });
      if (!old) break;
      prev = curr; curr = old.parent; pLhs = old.lhs; pExp = old.exp;
    }
    ufParent.set(ru, rv);
  }

  return {
    ingest(b) {
      polys += b.polys;
      for (const f of b.fulls) pushRel(f.lhs, f.exp);
      for (const p1 of b.partials1) addEdge(0, p1.lp, p1.lhs, p1.exp);
      for (const p2 of b.partials2) addEdge(p2.lp1, p2.lp2, p2.lhs, p2.exp);
    },
    get relations() { return relations; },
    get polys() { return polys; },
    get cycles() { return cycles; },
    ready() { return relations.length >= ctx.needed; },
  };
}

function solveZeroGC(ctx, relations) {
  const { n, FTotal, PBIG, words } = ctx;
  const Rels = relations.length;
  const histWords = Math.ceil(Rels / 32);
  const mat = new Uint32Array(Rels * words);
  const hist = new Uint32Array(Rels * histWords);
  for (let r = 0; r < Rels; r++) {
    mat.set(relations[r].parity, r * words);
    hist[r * histWords + (r >>> 5)] = 1 << (r & 31);
  }
  const used = new Uint8Array(Rels);
  for (let col = 0; col < FTotal; col++) {
    const w = col >>> 5, mask = 1 << (col & 31);
    let pivot = -1;
    for (let r = 0; r < Rels; r++) {
      if (!used[r] && (mat[r * words + w] & mask) !== 0) { pivot = r; break; }
    }
    if (pivot === -1) continue;
    used[pivot] = 1;
    const pMatOff = pivot * words, pHistOff = pivot * histWords;
    for (let r = 0; r < Rels; r++) {
      if (r !== pivot && (mat[r * words + w] & mask) !== 0) {
        const rMatOff = r * words, rHistOff = r * histWords;
        for (let k = 0; k < words; k++) mat[rMatOff + k] ^= mat[pMatOff + k];
        for (let k = 0; k < histWords; k++) hist[rHistOff + k] ^= hist[pHistOff + k];
      }
    }
  }
  for (let r = 0; r < Rels; r++) {
    if (used[r]) continue;
    const rHistOff = r * histWords;
    let X = 1n;
    const totalExp = new Int32Array(FTotal);
    for (let i = 0; i < Rels; i++) {
      if ((hist[rHistOff + (i >>> 5)] & (1 << (i & 31))) !== 0) {
        X = (X * relations[i].lhs) % n;
        const rexp = relations[i].exp;
        for (let j = 0; j < FTotal; j++) totalExp[j] += rexp[j];
      }
    }
    let Y = 1n;
    for (let j = 1; j < FTotal; j++) {
      const half = totalExp[j] >>> 1;
      if (half > 0) Y = (Y * modPow(PBIG[j], BigInt(half), n)) % n;
    }
    const d1 = gcd(X >= Y ? X - Y : Y - X, n);
    if (d1 > 1n && d1 < n) return d1;
    const d2 = gcd(X + Y, n);
    if (d2 > 1n && d2 < n) return d2;
  }
  return null;
}

if (!isMainThread) {
  const ctx = initCtx(workerData.n);
  const gen = makeGenerator(ctx, workerData.workerIndex);
  let active = true;
  parentPort.on('message', m => { if (m === 'stop') active = false; });
  function step() {
    if (!active) return;
    parentPort.postMessage(gen.nextBatch(32));
    setImmediate(step);
  }
  step();
} else {
  const CORES = os.cpus().length;
  async function benchBits(primeBits) {
    const n = generateRandomPrime(primeBits) * generateRandomPrime(primeBits);
    const bits = n.toString(2).length;
    const t0 = performance.now();
    const ctx = initCtx(n);
    const agg = makeAggregator(ctx);
    const workers = Array.from({ length: CORES }, (_, idx) =>
      new Worker(new URL(import.meta.url), { workerData: { n: String(n), workerIndex: idx } })
    );
    await new Promise(resolve => {
      let done = false;
      for (const w of workers) {
        w.on('message', b => {
          if (done) return;
          agg.ingest(b);
          if (agg.ready()) {
            done = true;
            for (const wk of workers) wk.terminate();
            const tSolve0 = performance.now();
            const factor = solveZeroGC(ctx, agg.relations);
            const tEnd = performance.now();
            console.log(`${bits} bits (${CORES} threads, 2LP): total=${((tEnd - t0) / 1000).toFixed(2)}s | solve=${(tEnd - tSolve0).toFixed(0)}ms | polys=${agg.polys} | rels=${agg.relations.length} (cycles=${agg.cycles}) | ok=${factor !== null && n % factor === 0n}`);
            resolve();
          }
        });
      }
    });
  }

  await benchBits(106); // 212 bits
  await benchBits(120); // 240 bits
  await benchBits(128); // 256 bits!
}
