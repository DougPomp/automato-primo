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

const SMALL_PRIMES = (() => {
  const limit = 100000;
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
  return out;
})();

const KS_CANDIDATES = [
  1, 3, 5, 7, 11, 13, 15, 17, 19, 21, 23, 29, 31, 33, 35, 37, 39, 41, 43,
  47, 51, 53, 55, 57, 59, 61, 65, 67, 69, 71, 73, 77, 79, 83, 85, 87, 89, 91, 93, 95, 97,
];

function chooseKnuthSchroeppel(n) {
  let bestK = 1;
  let bestScore = -1e9;
  for (const k of KS_CANDIDATES) {
    const kn = n * BigInt(k);
    let score = -0.5 * Math.log(k);
    const mod8 = Number(kn & 7n);
    if (mod8 === 1) score += 2.0 * Math.LN2;
    else if (mod8 === 5) score += 1.0 * Math.LN2;
    else score += 0.5 * Math.LN2;

    for (let idx = 1; idx < 45; idx++) {
      const p = SMALL_PRIMES[idx];
      const rem = Number(kn % BigInt(p));
      if (rem === 0) score += Math.log(p) / p;
      else if (powModSmall(rem, (p - 1) >> 1, p) === 1) score += (2 * Math.log(p)) / (p - 1);
    }
    if (score > bestScore) {
      bestScore = score;
      bestK = k;
    }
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

// Quick probable-prime check for 2LP cofactor < 2^46 using BigInt 2-base MR
function isCofactorPrime(m) {
  if ((m & 1n) === 0n) return m === 2n;
  let d = m - 1n;
  let s = 0;
  while ((d & 1n) === 0n) { d >>= 1n; s++; }
  outer: for (const a of [2n, 3n]) {
    if (m <= a) return true;
    let x = modPow(a, d, m);
    if (x === 1n || x === m - 1n) continue;
    for (let r = 1; r < s; r++) {
      x = (x * x) % m;
      if (x === m - 1n) continue outer;
      if (x === 1n) return false;
    }
    return false;
  }
  return true;
}

function splitCofactor(m) {
  if ((m & 1n) === 0n) return 2n;
  for (let c = 1n; c <= 16n; c++) {
    let x = 2n, y = 2n, d = 1n;
    let q = 1n;
    while (d === 1n) {
      for (let i = 0; i < 16; i++) {
        x = (x * x + c) % m;
        y = (y * y + c) % m;
        y = (y * y + c) % m;
        const diff = x > y ? x - y : y - x;
        if (diff !== 0n) q = (q * diff) % m;
      }
      d = gcd(q, m);
    }
    if (d > 1n && d < m) return d;
    // Fallback step-by-step for this c
    x = 2n; y = 2n; d = 1n;
    while (d === 1n) {
      x = (x * x + c) % m;
      y = (y * y + c) % m;
      y = (y * y + c) % m;
      d = gcd(x > y ? x - y : y - x, m);
    }
    if (d > 1n && d < m) return d;
  }
  return null;
}

export function siqs2lpFactor(n) {
  const kMult = chooseKnuthSchroeppel(n);
  const kn = n * BigInt(kMult);
  const bits = kn.toString(2).length;

  const fbTarget = bits <= 105 ? 160 : bits <= 136 ? 320 : bits <= 168 ? 780 : 1500;
  const M = bits <= 136 ? 16384 : 32768; // 32 KB or 64 KB Uint8Array — fits 100% in L1/L2 cache!
  const use2LP = bits >= 140;

  const fbP = new Int32Array(fbTarget);
  const fbR = new Int32Array(fbTarget);
  const fbLog = new Uint8Array(fbTarget);
  const fbBig = new Array(fbTarget);

  fbP[0] = -1; fbBig[0] = -1n;
  fbP[1] = 2;  fbBig[1] = 2n; fbR[1] = 1; fbLog[1] = 2;

  let F = 2;
  for (let pIdx = 1; F < fbTarget && pIdx < SMALL_PRIMES.length; pIdx++) {
    const p = SMALL_PRIMES[pIdx];
    const pB = BigInt(p);
    if (n % pB === 0n) return { factor: pB, polys: 0, relations: 1, fbSize: F, kMult };
    const rem = Number(kn % pB);
    if (rem === 0) continue;
    if (powModSmall(rem, (p - 1) >> 1, p) === 1) {
      fbP[F] = p;
      fbBig[F] = pB;
      fbR[F] = tonelliShanksSmall(rem, p);
      fbLog[F] = Math.round(Math.log2(p) * 2); // scaled by 2 so max sum ~ 200 < 255 in Uint8Array!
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
  const lpMult = use2LP ? 64 : 100;
  const lpBound = BigInt(maxPrime) * BigInt(lpMult);
  const lpBound2 = use2LP ? lpBound * lpBound : lpBound;
  const maxPrimeSq = BigInt(maxPrime) * BigInt(maxPrime);
  const words = Math.ceil(FTotal / 32);

  const targetA = isqrt(2n * kn) / BigInt(M);
  const s = bits <= 110 ? 4 : bits <= 140 ? 5 : bits <= 172 ? 6 : 7;
  const idealQ = Math.pow(Number(targetA), 1 / s);
  let centerIdx = 12;
  for (let i = 10; i < sieveEnd - s - 2; i++) {
    if (P[i] >= idealQ) { centerIdx = i; break; }
    centerIdx = i;
  }
  const spanLow = Math.max(8, centerIdx - 30);
  const spanHigh = Math.min(sieveEnd - 1, centerIdx + 38);

  const sieve = new Uint8Array(2 * M);
  const soln1 = new Int32Array(sieveEnd);
  const soln2 = new Int32Array(sieveEnd);
  const Bainv = new Int32Array(s * sieveEnd);
  const inA = new Uint8Array(sieveEnd);

  const approxGBits = bits / 2 + Math.log2(M) - 0.5;
  const slackBits = use2LP ? Math.log2(Number(lpBound2)) * 0.86 : Math.log2(Number(lpBound));
  const cut = Math.max(20, Math.round((approxGBits - slackBits - 15.5) * 2));

  const relations = [];
  // Graph for 1LP + 2LP: tree parent map!
  // Each vertex v (0 is root, or large prime Number) has:
  // ufParent.get(v), treeParent.get(v) -> { to, lhs, exp, lpBig }
  const ufParent = new Map([[0, 0]]);
  const treeEdge = new Map(); // node -> { parent, lhs, exp, weightPrime }
  let cycles2LP = 0;

  function ufFind(v) {
    let cur = v;
    while (true) {
      const p = ufParent.get(cur);
      if (p === undefined) {
        ufParent.set(cur, cur);
        return cur;
      }
      if (p === cur) return cur;
      cur = p;
    }
  }

  function addGraphEdge(u, v, lhs, exp) {
    const ru = ufFind(u);
    const rv = ufFind(v);
    if (ru === rv) {
      // Extract unique path from u to lca and v to lca in treeEdge!
      const ancestorsU = new Map();
      let cur = u;
      let steps = 0;
      while (cur !== undefined && steps < 32) {
        ancestorsU.set(cur, steps++);
        cur = treeEdge.get(cur)?.parent;
      }
      let lca = v;
      steps = 0;
      while (!ancestorsU.has(lca) && steps < 32) {
        lca = treeEdge.get(lca)?.parent;
        steps++;
      }
      if (lca === undefined) return;

      let combLhs = lhs;
      const combExp = exp.slice();
      // Multiply primes along internal vertices!
      // Notice: each edge (a -- b) represents lhs_e^2 === FB_e * a * b (with vertex 0 meaning factor 1)!
      // In any cycle v_0 - v_1 - ... - v_k - v_0, EVERY non-zero vertex v_m appears in EXACTLY TWO incident edges,
      // contributing v_m^2 to the RHS, so dividing combLhs by v_m once per non-zero cycle vertex cancels ALL large primes!!
      const cycleVertices = new Set();
      if (u !== 0) cycleVertices.add(u);
      if (v !== 0) cycleVertices.add(v);

      cur = u;
      while (cur !== lca) {
        const edge = treeEdge.get(cur);
        combLhs = (combLhs * edge.lhs) % n;
        for (let i = 0; i < FTotal; i++) combExp[i] += edge.exp[i];
        if (edge.parent !== 0) cycleVertices.add(edge.parent);
        cur = edge.parent;
      }
      cur = v;
      while (cur !== lca) {
        const edge = treeEdge.get(cur);
        combLhs = (combLhs * edge.lhs) % n;
        for (let i = 0; i < FTotal; i++) combExp[i] += edge.exp[i];
        if (edge.parent !== 0) cycleVertices.add(edge.parent);
        cur = edge.parent;
      }

      let denom = 1n;
      for (const lp of cycleVertices) {
        denom = (denom * BigInt(lp)) % n;
      }
      if (denom !== 1n) {
        combLhs = (combLhs * modInverse(denom, n)) % n;
      }
      const parity = new Uint32Array(words);
      for (let i = 0; i < FTotal; i++) {
        if (combExp[i] & 1) parity[i >>> 5] |= (1 << (i & 31));
      }
      relations.push({ lhs: combLhs, exp: combExp, parity });
      cycles2LP++;
      return;
    }

    // Re-root smaller tree or root from u -> v so treeEdge stays directed toward component root!
    // Re-root u's path up to ru so u becomes the root of its component, then set treeEdge[u] = { parent: v, lhs, exp }!
    let curr = u;
    let prev = v;
    let prevLhs = lhs;
    let prevExp = exp;
    while (curr !== undefined) {
      const oldEdge = treeEdge.get(curr);
      treeEdge.set(curr, { parent: prev, lhs: prevLhs, exp: prevExp });
      if (!oldEdge) break;
      prev = curr;
      curr = oldEdge.parent;
      prevLhs = oldEdge.lhs;
      prevExp = oldEdge.exp;
    }
    ufParent.set(ru, rv);
  }

  let needed = FTotal + 12;
  let polys = 0;
  let aCount = 0;

  let rng = (Number(n & 0x7fffffffn) ^ 0x9e3779b9) >>> 0;
  const nextRand = () => {
    rng ^= rng << 13; rng ^= rng >>> 17; rng ^= rng << 5;
    return rng >>> 0;
  };

  while (true) {
    while (relations.length < needed) {
      const chosen = [];
      inA.fill(0);
      const poolLen = spanHigh - spanLow + 1;
      while (chosen.length < s) {
        const idx = spanLow + (nextRand() % poolLen);
        if (!inA[idx]) {
          inA[idx] = 1;
          chosen.push(idx);
        }
      }
      chosen.sort((u, v) => u - v);
      aCount++;

      let a = 1n;
      for (let j = 0; j < s; j++) a *= PBIG[chosen[j]];

      const B = new Array(s);
      for (let j = 0; j < s; j++) {
        const idx = chosen[j];
        const q = P[idx];
        const qB = PBIG[idx];
        const Aj = a / qB;
        let gamma = (R[idx] * invModSmall(Number(Aj % qB), q)) % q;
        if (gamma > (q >> 1)) gamma = q - gamma;
        B[j] = Aj * BigInt(gamma);
      }

      let b = 0n;
      for (let j = 0; j < s; j++) b += B[j];

      for (let i = 2; i < sieveEnd; i++) {
        if (inA[i]) continue;
        const p = P[i];
        const pB = PBIG[i];
        const inv = invModSmall(Number(a % pB), p);
        for (let j = 1; j < s; j++) {
          Bainv[j * sieveEnd + i] = (2 * Number(B[j] % pB) * inv) % p;
        }
        const bMp = Number(((b % pB) + pB) % pB);
        const r = R[i];
        soln1[i] = (((r - bMp + p) % p) * inv + M) % p;
        soln2[i] = (((p - r - bMp + p) % p) * inv + M) % p;
      }

      const numPolys = 1 << (s - 1);
      const len = 2 * M;

      for (let nu = 0; nu < numPolys && relations.length < needed; nu++) {
        if (nu > 0) {
          const ell = 31 - Math.clz32(nu & -nu);
          const gray = nu ^ (nu >> 1);
          const neg = (gray >>> ell) & 1;
          const Bj = B[ell + 1];
          const rowOff = (ell + 1) * sieveEnd;
          if (neg) {
            b -= 2n * Bj;
            for (let i = 2; i < sieveEnd; i++) {
              if (inA[i]) continue;
              const p = P[i];
              const d = Bainv[rowOff + i];
              let s1 = soln1[i] + d; if (s1 >= p) s1 -= p; soln1[i] = s1;
              let s2 = soln2[i] + d; if (s2 >= p) s2 -= p; soln2[i] = s2;
            }
          } else {
            b += 2n * Bj;
            for (let i = 2; i < sieveEnd; i++) {
              if (inA[i]) continue;
              const p = P[i];
              const d = Bainv[rowOff + i];
              let s1 = soln1[i] - d; if (s1 < 0) s1 += p; soln1[i] = s1;
              let s2 = soln2[i] - d; if (s2 < 0) s2 += p; soln2[i] = s2;
            }
          }
        }
        polys++;
        const c = (b * b - kn) / a;

        sieve.fill(0);
        for (let i = 7; i < sieveEnd; i++) {
          if (inA[i]) continue;
          const p = P[i];
          const logp = LOG[i];
          let x1 = soln1[i];
          let x2 = soln2[i];
          const p4 = p << 2;
          const stop = len - p4;
          for (; x1 < stop; x1 += p4) {
            sieve[x1] += logp;
            sieve[x1 + p] += logp;
            sieve[x1 + (p << 1)] += logp;
            sieve[x1 + p * 3] += logp;
          }
          for (; x1 < len; x1 += p) sieve[x1] += logp;
          if (x2 !== soln1[i]) {
            for (; x2 < stop; x2 += p4) {
              sieve[x2] += logp;
              sieve[x2 + p] += logp;
              sieve[x2 + (p << 1)] += logp;
              sieve[x2 + p * 3] += logp;
            }
            for (; x2 < len; x2 += p) sieve[x2] += logp;
          }
        }

        for (let idx = 0; idx < len; idx++) {
          if (sieve[idx] < cut) continue;
          const x = BigInt(idx - M);
          const axPlusB = a * x + b;
          let gx = a * x * x + 2n * b * x + c;
          if (gx === 0n) continue;

          const exp = new Int32Array(FTotal);
          if (gx < 0n) {
            exp[0] = 1;
            gx = -gx;
          }
          while ((gx & 1n) === 0n) {
            gx >>= 1n;
            exp[1]++;
          }
          for (let i = 2; i < sieveEnd; i++) {
            if (inA[i]) {
              const pB = PBIG[i];
              while (gx % pB === 0n) {
                gx /= pB;
                exp[i]++;
              }
            } else {
              const rem = idx % P[i];
              if (rem !== soln1[i] && rem !== soln2[i]) continue;
              const pB = PBIG[i];
              do {
                gx /= pB;
                exp[i]++;
              } while (gx % pB === 0n);
            }
            if (gx === 1n) break;
          }
          for (let i = sieveEnd; i < FTotal && gx > 1n; i++) {
            const pB = PBIG[i];
            while (gx % pB === 0n) {
              gx /= pB;
              exp[i]++;
            }
          }

          if (gx > lpBound2) continue;

          for (let j = 0; j < s; j++) exp[chosen[j]]++;
          const lhs = ((axPlusB % n) + n) % n;

          if (gx === 1n) {
            const parity = new Uint32Array(words);
            for (let i = 0; i < FTotal; i++) {
              if (exp[i] & 1) parity[i >>> 5] |= (1 << (i & 31));
            }
            relations.push({ lhs, exp, parity });
            if (relations.length >= needed) break;
          } else if (gx <= lpBound) {
            // 1LP: guaranteed prime since gx < maxPrime^2 when lpBound <= maxPrime^2, or check if > maxPrimeSq
            if (gx > maxPrimeSq && !isCofactorPrime(gx)) {
              if (!use2LP) continue;
              const f1 = splitCofactor(gx);
              if (!f1) continue;
              const f2 = gx / f1;
              if (f1 === f2) {
                const invF = modInverse(f1, n);
                const parity = new Uint32Array(words);
                for (let i = 0; i < FTotal; i++) if (exp[i] & 1) parity[i >>> 5] |= (1 << (i & 31));
                relations.push({ lhs: (lhs * invF) % n, exp, parity });
              } else {
                addGraphEdge(Number(f1), Number(f2), lhs, exp);
              }
            } else {
              addGraphEdge(0, Number(gx), lhs, exp);
            }
            if (relations.length >= needed) break;
          } else if (use2LP) {
            // lpBound < gx <= lpBound2: only useful if composite = f1 * f2 with both <= lpBound!
            if (isCofactorPrime(gx)) continue;
            const f1 = splitCofactor(gx);
            if (!f1) continue;
            const f2 = gx / f1;
            if (f1 > lpBound || f2 > lpBound) continue;
            // Since f1, f2 > maxPrime and maxPrime > 4096 while lpBound = 64*maxPrime < maxPrime^2,
            // BOTH f1 and f2 are guaranteed prime!
            if (f1 === f2) {
              const invF = modInverse(f1, n);
              const parity = new Uint32Array(words);
              for (let i = 0; i < FTotal; i++) if (exp[i] & 1) parity[i >>> 5] |= (1 << (i & 31));
              relations.push({ lhs: (lhs * invF) % n, exp, parity });
            } else {
              addGraphEdge(Number(f1), Number(f2), lhs, exp);
            }
            if (relations.length >= needed) break;
          }
        }
      }
    }

    const Rels = relations.length;
    const mat = relations.map(r => r.parity.slice());
    const history = Array.from({ length: Rels }, (_, i) => 1n << BigInt(i));
    const usedPivot = new Uint8Array(Rels);

    for (let col = 0; col < FTotal; col++) {
      const w = col >>> 5;
      const mask = 1 << (col & 31);
      let pivot = -1;
      for (let row = 0; row < Rels; row++) {
        if (!usedPivot[row] && (mat[row][w] & mask) !== 0) {
          pivot = row;
          break;
        }
      }
      if (pivot === -1) continue;
      usedPivot[pivot] = 1;
      const pRow = mat[pivot];
      const pHist = history[pivot];
      for (let row = 0; row < Rels; row++) {
        if (row !== pivot && (mat[row][w] & mask) !== 0) {
          const rRow = mat[row];
          for (let k = 0; k < words; k++) rRow[k] ^= pRow[k];
          history[row] ^= pHist;
        }
      }
    }

    for (let row = 0; row < Rels; row++) {
      if (usedPivot[row]) continue;
      const mask = history[row];
      let X = 1n;
      const totalExp = new Int32Array(FTotal);
      for (let i = 0; i < Rels; i++) {
        if (((mask >> BigInt(i)) & 1n) !== 0n) {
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
      if (d1 > 1n && d1 < n) return { factor: d1, polys, aCount, relations: Rels, cycles2LP, fbSize: FTotal, kMult };
      const d2 = gcd(X + Y, n);
      if (d2 > 1n && d2 < n) return { factor: d2, polys, aCount, relations: Rels, cycles2LP, fbSize: FTotal, kMult };
    }

    needed += 16;
  }
}

console.log('=== 128-bit SIQS+2LP ===');
for (let t = 1; t <= 3; t++) {
  const n = generateRandomPrime(64) * generateRandomPrime(64);
  const t0 = performance.now();
  const res = siqs2lpFactor(n);
  console.log(`  128b #${t}: ${(performance.now() - t0).toFixed(1)} ms | k=${res.kMult} polys=${res.polys} cycles=${res.cycles2LP} | ok=${n % res.factor === 0n}`);
}

console.log('\n=== 160-bit SIQS+2LP ===');
for (let t = 1; t <= 4; t++) {
  const n = generateRandomPrime(80) * generateRandomPrime(80);
  const t0 = performance.now();
  const res = siqs2lpFactor(n);
  console.log(`  160b #${t}: ${(performance.now() - t0).toFixed(1)} ms | k=${res.kMult} polys=${res.polys} cycles=${res.cycles2LP} | ok=${n % res.factor === 0n}`);
}

console.log('\n=== 192-bit SIQS+2LP ===');
{
  const n = generateRandomPrime(96) * generateRandomPrime(96);
  const t0 = performance.now();
  const res = siqs2lpFactor(n);
  console.log(`  192b #1: ${(performance.now() - t0).toFixed(1)} ms | k=${res.kMult} polys=${res.polys} cycles=${res.cycles2LP} | ok=${n % res.factor === 0n}`);
}
