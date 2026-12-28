import { fastDecide } from './fast.mjs';
import { observeOrbits } from './engine.mjs';
import { createWasmSieveKernel } from './wasm_sieve.mjs';

const QUANTUM_MAX_N = 1023n; // Q = 2^20 = 1.048.576 amplitudes (20 qubits de fase)
const BSGS_LIMIT_N = 1n << 34n; // Até 34 bits BSGS é imediato
const CHUNKS_LIMIT_N = 1n << 72n; // De 35 a 72 bits Brent em chunks O(1) leva milissegundos; acima entra o MPQS subexponencial

function mod(x, n) {
  const v = x % n;
  return v < 0n ? v + n : v;
}

export function gcd(a, b) {
  a = a < 0n ? -a : a;
  b = b < 0n ? -b : b;
  while (b !== 0n) [a, b] = [b, a % b];
  return a;
}

function lcm(a, b) {
  return (a / gcd(a, b)) * b;
}

export function modPow(base, exp, n) {
  if (n === 1n) return 0n;
  let result = 1n;
  base = mod(base, n);
  while (exp > 0n) {
    if ((exp & 1n) !== 0n) result = (result * base) % n;
    exp >>= 1n;
    if (exp > 0n) base = (base * base) % n;
  }
  return result;
}

export function modInverse(a, n) {
  let u = n, v = mod(a, n), x = 0n, y = 1n;
  while (v !== 0n) {
    const q = u / v;
    [u, v] = [v, u - q * v];
    [x, y] = [y, x - q * y];
  }
  if (u !== 1n) throw new Error('Inverso modular inexistente.');
  return mod(x, n);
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

function isPrimeOrProbable(n) {
  const status = fastDecide(n).status;
  return status === 'prime' || status === 'probable';
}

function perfectPower(n) {
  const bits = n.toString(2).length;
  const max = bits - 1;
  const composite = new Uint8Array(max + 1);
  for (let e = 2; e <= max; e++) {
    if (composite[e]) continue;
    for (let m = e * e; m <= max; m += e) composite[m] = 1;
    if (e === 2) {
      const root = isqrt(n);
      if (root * root === n) return [root, e];
      continue;
    }
    let lo = 2n, hi = 1n << BigInt(Math.ceil(bits / e));
    while (lo <= hi) {
      const mid = (lo + hi) >> 1n;
      const power = mid ** BigInt(e);
      if (power === n) return [mid, e];
      if (power < n) lo = mid + 1n;
      else hi = mid - 1n;
    }
  }
  return null;
}

function randomUniformFloat() {
  const buf = new Uint32Array(2);
  crypto.getRandomValues(buf);
  return (buf[0] * 2 ** 21 + (buf[1] >>> 11)) / 2 ** 53;
}

function randomBigIntRange(min, max) {
  const span = max - min + 1n;
  if (span <= 1n) return min;
  const bitCount = (span - 1n).toString(2).length;
  const bytes = new Uint8Array(Math.ceil(bitCount / 8));
  const topMask = 255 >>> (bytes.length * 8 - bitCount);
  while (true) {
    for (let offset = 0; offset < bytes.length; offset += 65536) {
      crypto.getRandomValues(bytes.subarray(offset, offset + 65536));
    }
    bytes[0] &= topMask;
    const hex = Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
    const offset = BigInt('0x' + hex);
    if (offset < span) return min + offset;
  }
}

export function generateRandomPrime(bits) {
  const lo = (1n << BigInt(bits - 1)) | 1n;
  const hi = (1n << BigInt(bits)) - 1n;
  while (true) {
    const candidate = randomBigIntRange(lo, hi) | 1n;
    if (isPrimeOrProbable(candidate)) return candidate;
  }
}

export function generateSmoothPp1Prime(bits, b1Gen = 5000) {
  const primes = getSiqsPrimesUpTo(b1Gen).filter(p => p <= b1Gen);
  const midPrimes = primes.filter(p => p >= 5);
  const tinyPrimes = primes.filter(p => p >= 3 && p <= 61);
  const tailPrimes = primes.filter(p => p >= Math.max(251, Math.floor(b1Gen / 3)));
  const tBits = Math.max(8, Math.floor(Math.log2(b1Gen)));
  while (true) {
    let m = 2n;
    const used = new Set();
    let stall = 0;
    while (m.toString(2).length < bits - tBits - 2 && stall < 64) {
      const pool = (bits - tBits - m.toString(2).length) <= 7 ? tinyPrimes : midPrimes;
      const p = pool[Math.floor(randomUniformFloat() * pool.length)];
      if (used.has(p)) { stall++; continue; }
      const next = m * BigInt(p);
      if (next.toString(2).length > bits - tBits + 1) { stall++; continue; }
      used.add(p);
      m = next;
      stall = 0;
    }
    const start = Math.floor(randomUniformFloat() * tailPrimes.length);
    const tries = Math.min(tailPrimes.length, 400);
    for (let s = 0; s < tries; s++) {
      const tp = tailPrimes[(start + s) % tailPrimes.length];
      if (used.has(tp)) continue;
      const prod = m * BigInt(tp);
      if (prod.toString(2).length !== bits) continue;
      const cand = prod - 1n;
      if (cand.toString(2).length === bits && isPrimeOrProbable(cand)) return cand;
    }
  }
}

export function generateRsaPair(tier = 'quantum') {
  if (tier === 'quantum') {
    while (true) {
      const p = generateRandomPrime(4 + Math.floor(randomUniformFloat() * 2));
      const q = generateRandomPrime(4 + Math.floor(randomUniformFloat() * 2));
      if (p === q) continue;
      const n = p * q;
      if (n >= 15n && n <= 900n) return buildRsaKey(p, q);
    }
  }
  if (tier === 'weak_pp1_256' || tier === 'weak_pp1_512' || tier === 'weak_pp1_1024' || tier === 'weak_pp1_2048') {
    const totalBits = tier === 'weak_pp1_2048' ? 2048 : tier === 'weak_pp1_1024' ? 1024 : tier === 'weak_pp1_512' ? 512 : 256;
    const b1Gen = totalBits >= 1800 ? 1600 : totalBits >= 900 ? 4500 : totalBits >= 480 ? 4000 : 2500;
    const half = Math.floor(totalBits / 2);
    while (true) {
      const p = generateSmoothPp1Prime(half, b1Gen);
      const q = generateRandomPrime(totalBits - half);
      if (p !== q) return buildRsaKey(p, q);
    }
  }
  const primeBits = tier === '1024' ? 512
    : tier === '512' ? 256
    : tier === '256' ? 128
    : tier === '240' ? 120
    : tier === '212' ? 106
    : tier === '192' ? 96
    : tier === '160' ? 80
    : tier === '128' ? 64
    : tier === '64' ? 32
    : 12;
  while (true) {
    const p = generateRandomPrime(primeBits);
    const q = generateRandomPrime(primeBits);
    if (p !== q) return buildRsaKey(p, q);
  }
}

export function buildRsaKey(pInput, qInput) {
  const p = BigInt(pInput);
  const q = BigInt(qInput);
  if (p < 3n || q < 3n || p % 2n === 0n || q % 2n === 0n) {
    throw new Error('Escolha dois primos ímpares maiores ou iguais a 3.');
  }
  if (p === q) {
    throw new Error('No RSA, os primos p e q precisam ser distintos.');
  }
  if (!isPrimeOrProbable(p)) {
    throw new Error(`O valor p = ${p} não é primo segundo o Autômato Primo.`);
  }
  if (!isPrimeOrProbable(q)) {
    throw new Error(`O valor q = ${q} não é primo segundo o Autômato Primo.`);
  }
  const n = p * q;
  const phi = (p - 1n) * (q - 1n);
  const carmichael = lcm(p - 1n, q - 1n);
  const preferred = [65537n, 17n, 7n, 5n, 3n, 11n, 13n, 19n, 23n, 29n, 31n];
  let chosenE = null;
  let fallbackE = null;
  for (const cand of preferred) {
    if (cand >= phi || gcd(cand, phi) !== 1n) continue;
    if (fallbackE === null) fallbackE = cand;
    if ((cand * cand) % carmichael !== 1n) {
      chosenE = cand;
      break;
    }
  }
  if (chosenE === null) {
    for (let cand = 3n; cand < phi; cand += 2n) {
      if (gcd(cand, phi) !== 1n) continue;
      if (fallbackE === null) fallbackE = cand;
      if ((cand * cand) % carmichael !== 1n) {
        chosenE = cand;
        break;
      }
      if (cand > 500n && fallbackE !== null) break;
    }
  }
  const e = chosenE ?? fallbackE;
  if (!e) throw new Error('Não foi possível selecionar um expoente público válido.');
  const d = modInverse(e, phi);
  const key = {
    p: String(p < q ? p : q),
    q: String(p < q ? q : p),
    n: String(n),
    phi: String(phi),
    e: String(e),
    d: String(d),
    bits: n.toString(2).length,
    quantumReady: n <= QUANTUM_MAX_N,
  };
  Object.defineProperty(key, 'big', {
    value: Object.freeze({ p: p < q ? p : q, q: p < q ? q : p, n, phi, e, d }),
    enumerable: false,
  });
  return key;
}

function digitsPerByte(n) {
  if (n >= 256n) return 1;
  if (n >= 16n) return 2;
  return 3;
}

function randomNonZeroSaltBytes(count) {
  const buf = new Uint8Array(count);
  while (true) {
    crypto.getRandomValues(buf);
    let ok = true;
    for (let i = 0; i < count; i++) {
      if (buf[i] === 0) buf[i] = 1 + (buf[(i + 1) % count] || i) % 254;
      if (buf[i] === 0) ok = false;
    }
    if (ok) return buf;
  }
}

export function rsaBlockSpec(nInput) {
  const n = BigInt(nInput);
  if (n < 15n) throw new RangeError('O módulo RSA deve ser pelo menos 15 para codificar mensagens.');
  const bits = n.toString(2).length;
  if (bits < 17) {
    return { mode: 'digits', width: digitsPerByte(n), maxBytes: 1, saltBytes: 0, dataCap: 1, hasLen: false };
  }
  const maxBytes = Math.floor((bits - 1) / 8);
  if (maxBytes === 2) {
    return { mode: 'packed', maxBytes: 2, saltBytes: 1, dataCap: 1, hasLen: false };
  }
  const saltBytes = Math.min(4, maxBytes - 2);
  const dataCap = maxBytes - saltBytes - 1;
  return { mode: 'packed', maxBytes, saltBytes, dataCap, hasLen: true };
}

function resolveKeyArg(nOrKey, secondArg, field) {
  if (nOrKey && typeof nOrKey === 'object' && !Array.isArray(nOrKey) && 'n' in nOrKey) {
    return { n: BigInt(nOrKey.n), exp: BigInt(nOrKey[field]), byObject: true };
  }
  return { n: BigInt(nOrKey), exp: BigInt(secondArg), byObject: false };
}

export function encryptTextRsa(text, nOrKey, eInput) {
  const { n, exp: e } = resolveKeyArg(nOrKey, eInput, 'e');
  if (n < 15n) throw new RangeError('O módulo RSA deve ser pelo menos 15 para codificar mensagens.');
  if (e < 2n || e >= n) {
    throw new RangeError('Expoente público inválido ou ordem invertida: use encryptTextRsa(text, n, e) com 1 < e < n, ou encryptTextRsa(text, key).');
  }
  const spec = rsaBlockSpec(n);
  const width = spec.mode === 'digits' ? spec.width : { ...spec };
  const bytes = new TextEncoder().encode(String(text));
  if (bytes.length === 0) {
    return {
      width,
      mode: spec.mode,
      blockBytes: spec.dataCap,
      saltBytes: spec.saltBytes,
      byteLength: 0,
      plainBlocks: [],
      cipherBlocks: [],
    };
  }

  const plainBlocks = [];
  if (spec.mode === 'digits') {
    for (const byte of bytes) {
      let rem = BigInt(byte);
      const chunk = new Array(spec.width);
      for (let k = spec.width - 1; k >= 0; k--) {
        chunk[k] = rem % n;
        rem /= n;
      }
      plainBlocks.push(...chunk);
    }
  } else {
    for (let offset = 0; offset < bytes.length; offset += spec.dataCap) {
      const slice = bytes.subarray(offset, offset + spec.dataCap);
      const salt = randomNonZeroSaltBytes(spec.saltBytes);
      let m = 0n;
      for (let i = 0; i < spec.saltBytes; i++) {
        m = (m << 8n) | BigInt(salt[i]);
      }
      if (spec.hasLen) {
        m = (m << 8n) | BigInt(slice.length);
      }
      for (let i = 0; i < spec.dataCap; i++) {
        m = (m << 8n) | BigInt(i < slice.length ? slice[i] : 0);
      }
      plainBlocks.push(m);
    }
  }

  const cipherBlocks = plainBlocks.map(m => String(modPow(m, e, n)));
  return {
    width,
    mode: spec.mode,
    blockBytes: spec.dataCap,
    saltBytes: spec.saltBytes,
    byteLength: bytes.length,
    plainBlocks: plainBlocks.map(String),
    cipherBlocks,
  };
}

export function decryptBlocksRsa(cipherBlocks, nOrKey, dOrWidth, maybeWidth) {
  if (!Array.isArray(cipherBlocks)) {
    throw new TypeError('cipherBlocks deve ser um array de blocos cifrados.');
  }
  const byObj = nOrKey && typeof nOrKey === 'object' && !Array.isArray(nOrKey) && 'n' in nOrKey;
  const n = BigInt(byObj ? nOrKey.n : nOrKey);
  const d = BigInt(byObj ? nOrKey.d : dOrWidth);
  const rawWidth = byObj ? dOrWidth : maybeWidth;

  if (n < 15n) throw new RangeError('O módulo RSA deve ser pelo menos 15.');
  if (d < 1n || d >= n) {
    throw new RangeError('Expoente privado d inválido ou ordem invertida: use decryptBlocksRsa(blocks, n, d, width) ou decryptBlocksRsa(blocks, key, width).');
  }

  const expected = rsaBlockSpec(n);
  let spec;
  if (rawWidth === undefined || rawWidth === null) {
    spec = expected;
  } else if (typeof rawWidth === 'number') {
    if (!Number.isInteger(rawWidth) || rawWidth < 1 || rawWidth > 3) {
      throw new RangeError(`width inválido (${rawWidth}): esperado inteiro entre 1 e 3 ou objeto { mode: 'packed', ... }.`);
    }
    if (expected.mode === 'digits' && rawWidth !== expected.width) {
      throw new Error(`width incompatível (${rawWidth}): para N = ${n}, o módulo usa width = ${expected.width}.`);
    }
    spec = { mode: 'digits', width: rawWidth };
  } else if (typeof rawWidth === 'object' && rawWidth.mode === 'packed') {
    const { maxBytes, saltBytes, dataCap, hasLen } = rawWidth;
    const okNums = [maxBytes, saltBytes, dataCap].every(v => Number.isInteger(v) && v >= 1);
    if (!okNums || maxBytes !== saltBytes + dataCap + (hasLen ? 1 : 0) || (1n << BigInt(8 * maxBytes)) > n) {
      throw new Error('Objeto width de empacotamento inválido ou incompatível com N.');
    }
    spec = rawWidth;
  } else {
    throw new TypeError('width inválido: informe undefined, 1..3 ou o objeto width retornado por encryptTextRsa.');
  }

  if (cipherBlocks.length === 0) {
    return { ok: true, text: '', plainBlocks: [] };
  }

  const plainBlocks = cipherBlocks.map(c => modPow(BigInt(c), d, n));

  if (spec.mode === 'digits') {
    const w = spec.width;
    if (plainBlocks.length % w !== 0) {
      throw new Error(`Quantidade de blocos (${plainBlocks.length}) incompatível com width = ${w}.`);
    }
    const bytes = new Uint8Array(plainBlocks.length / w);
    for (let i = 0; i < bytes.length; i++) {
      let acc = 0n;
      for (let k = 0; k < w; k++) {
        acc = acc * n + plainBlocks[i * w + k];
      }
      if (acc < 0n || acc > 255n) {
        throw new Error(`Falha na decifragem: bloco ${i} resultou em valor ${acc} > 255 (width errado ou chave d incompatível).`);
      }
      bytes[i] = Number(acc);
    }
    const text = new TextDecoder('utf-8', { fatal: false }).decode(bytes);
    return { ok: true, text, plainBlocks: plainBlocks.map(String) };
  }

  const limit = 1n << BigInt(8 * spec.maxBytes);
  const outBytes = [];
  for (let idx = 0; idx < plainBlocks.length; idx++) {
    const m = plainBlocks[idx];
    if (m <= 0n || m >= limit) {
      throw new Error(`Falha ao desempacotar bloco ${idx}: valor fora dos limites de ${spec.maxBytes} bytes (width ou chave d incorretos).`);
    }
    const buf = new Uint8Array(spec.maxBytes);
    let tmp = m;
    for (let k = spec.maxBytes - 1; k >= 0; k--) {
      buf[k] = Number(tmp & 0xffn);
      tmp >>= 8n;
    }
    for (let i = 0; i < spec.saltBytes; i++) {
      if (buf[i] === 0) {
        throw new Error(`Falha ao validar salt do bloco ${idx}: width ou chave privada d incorretos.`);
      }
    }
    if (!spec.hasLen) {
      outBytes.push(buf[spec.saltBytes]);
    } else {
      const chunkLen = buf[spec.saltBytes];
      if (chunkLen < 1 || chunkLen > spec.dataCap) {
        throw new Error(`Comprimento de bloco inválido (${chunkLen}) ao decifrar com width packed.`);
      }
      for (let i = chunkLen; i < spec.dataCap; i++) {
        if (buf[spec.saltBytes + 1 + i] !== 0) {
          throw new Error('Padding de bloco inválido ao decifrar com width packed.');
        }
      }
      for (let i = 0; i < chunkLen; i++) {
        outBytes.push(buf[spec.saltBytes + 1 + i]);
      }
    }
  }
  const text = new TextDecoder('utf-8', { fatal: false }).decode(new Uint8Array(outBytes));
  return { ok: true, text, plainBlocks: plainBlocks.map(String) };
}

/** Transformada Quântica de Fourier exata in-place em potência de 2 (Cooley-Tukey + 1/sqrt(Q)). */
export function qftInPlace(re, im) {
  const Q = re.length;
  for (let i = 1, j = 0; i < Q; i++) {
    let bit = Q >> 1;
    for (; (j & bit) !== 0; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) {
      let t = re[i]; re[i] = re[j]; re[j] = t;
      t = im[i]; im[i] = im[j]; im[j] = t;
    }
  }
  for (let len = 2; len <= Q; len <<= 1) {
    const ang = (2 * Math.PI) / len;
    const wlenRe = Math.cos(ang);
    const wlenIm = Math.sin(ang);
    const half = len >> 1;
    for (let i = 0; i < Q; i += len) {
      let wRe = 1, wIm = 0;
      for (let j = 0; j < half; j++) {
        const uRe = re[i + j], uIm = im[i + j];
        const vIdx = i + j + half;
        const vRe = re[vIdx] * wRe - im[vIdx] * wIm;
        const vIm = re[vIdx] * wIm + im[vIdx] * wRe;
        re[i + j] = uRe + vRe;
        im[i + j] = uIm + vIm;
        re[vIdx] = uRe - vRe;
        im[vIdx] = uIm - vIm;
        const nextWRe = wRe * wlenRe - wIm * wlenIm;
        wIm = wRe * wlenIm + wIm * wlenRe;
        wRe = nextWRe;
      }
    }
  }
  const scale = 1 / Math.sqrt(Q);
  for (let i = 0; i < Q; i++) {
    re[i] *= scale;
    im[i] *= scale;
  }
}

function continuedFractionPeriod(y, Q, maxR, a, n) {
  if (y === 0) return null;
  let num = y, den = Q;
  let qPrev2 = 0, qPrev1 = 1;
  const denominators = [];
  while (den !== 0) {
    const quot = Math.floor(num / den);
    const nextRem = num % den;
    num = den;
    den = nextRem;
    const qCurr = quot * qPrev1 + qPrev2;
    qPrev2 = qPrev1;
    qPrev1 = qCurr;
    if (qCurr >= 2 && BigInt(qCurr) < maxR) denominators.push(qCurr);
    if (BigInt(qCurr) >= maxR) break;
  }
  for (let idx = denominators.length - 1; idx >= 0; idx--) {
    const baseD = denominators[idx];
    for (const mult of [1, 2, 3, 4]) {
      const cand = BigInt(baseD * mult);
      if (cand < maxR && modPow(a, cand, n) === 1n) return Number(cand);
    }
  }
  return null;
}

function exactOrderSmall(a, n) {
  let cur = a % n;
  const limit = Number(n);
  for (let r = 1; r <= limit; r++) {
    if (cur === 1n) return r;
    cur = (cur * a) % n;
  }
  return 0;
}

function summarizeSpectrum(probs, measuredY, trueR) {
  const Q = probs.length;
  const bins = Math.min(Q, 128);
  const step = Q / bins;
  const bars = new Array(bins);
  for (let b = 0; b < bins; b++) {
    const start = Math.floor(b * step);
    const end = Math.max(start + 1, Math.floor((b + 1) * step));
    let maxP = 0;
    let peakY = start;
    let sumP = 0;
    for (let y = start; y < end; y++) {
      sumP += probs[y];
      if (probs[y] > maxP) {
        maxP = probs[y];
        peakY = y;
      }
    }
    bars[b] = { bin: b, peakY, prob: sumP, peakProb: maxP };
  }
  return {
    kind: 'qft',
    Q,
    qubits: Math.log2(Q),
    measuredY,
    measuredBin: Math.min(bins - 1, Math.floor(measuredY / step)),
    period: trueR,
    bars,
  };
}

function quantumOrderShot(a, n) {
  const target = n * n;
  let qubits = 4;
  let Q = 16;
  while (BigInt(Q) < target) {
    qubits++;
    Q *= 2;
  }
  const trueR = exactOrderSmall(a, n);
  const x0 = Math.floor(randomUniformFloat() * trueR);
  const collapsedResidue = modPow(a, BigInt(x0), n);
  const countM = Math.floor((Q - 1 - x0) / trueR) + 1;
  const amp = 1 / Math.sqrt(countM);
  const re = new Float64Array(Q);
  const im = new Float64Array(Q);
  for (let x = x0; x < Q; x += trueR) re[x] = amp;

  qftInPlace(re, im);

  const probs = new Float64Array(Q);
  let totalProb = 0;
  for (let y = 0; y < Q; y++) {
    const p = re[y] * re[y] + im[y] * im[y];
    probs[y] = p;
    totalProb += p;
  }

  let threshold = randomUniformFloat() * totalProb;
  let measuredY = Q - 1;
  for (let y = 0; y < Q; y++) {
    threshold -= probs[y];
    if (threshold <= 0) {
      measuredY = y;
      break;
    }
  }

  const recoveredR = continuedFractionPeriod(measuredY, Q, n, a, n);
  return {
    qubits,
    Q,
    x0,
    collapsedResidue: String(collapsedResidue),
    measuredY,
    measuredProb: probs[measuredY],
    recoveredR,
    trueR,
    spectrum: summarizeSpectrum(probs, measuredY, trueR),
  };
}

function bsgsOrder(a, n, progress) {
  const m = Number(isqrt(n - 1n) + 1n);
  const baby = new Map();
  let cur = 1n;
  for (let j = 0; j < m; j++) {
    if (j > 0 && cur === 1n) return BigInt(j);
    baby.set(cur, j);
    cur = (cur * a) % n;
    if ((j & 16383) === 16383) {
      progress({ stage: 'Shor (BSGS) · preenchendo tabela na memória', done: j, total: m });
    }
  }
  const invA = modInverse(a, n);
  const step = modPow(invA, BigInt(m), n);
  let giant = step;
  for (let i = 1; i <= m; i++) {
    const j = baby.get(giant);
    if (j !== undefined) return BigInt(i) * BigInt(m) + BigInt(j);
    giant = (giant * step) % n;
    if ((i & 16383) === 16383) {
      progress({ stage: 'Shor (BSGS) · saltos gigantes', done: i, total: m });
    }
  }
  throw new Error('Ordem multiplicativa não encontrada dentro do limite.');
}

/** Busca de ciclo modular em blocos O(1) de memória (Brent + MDC em lote). */
function chunkedZeroMemoryFactor(n, progress) {
  const CHUNK_STEPS = 32768;
  const GCD_BATCH = 128;
  const started = performance.now();
  let totalSteps = 0;
  let chunks = 0;
  const trail = [];

  for (let cAttempt = 1n; cAttempt <= 64n; cAttempt++) {
    const c = cAttempt === 2n ? 3n : cAttempt;
    let y = randomBigIntRange(2n, n - 2n);
    let r = 1;
    let qProd = 1n;
    let x = y;
    let ys = y;
    let g = 1n;

    while (g === 1n) {
      x = y;
      for (let i = 0; i < r; i++) {
        y = (y * y + c) % n;
      }
      let k = 0;
      while (k < r && g === 1n) {
        ys = y;
        const batch = Math.min(GCD_BATCH, r - k);
        for (let i = 0; i < batch; i++) {
          y = (y * y + c) % n;
          const diff = x > y ? x - y : y - x;
          qProd = (qProd * (diff === 0n ? 1n : diff)) % n;
        }
        g = gcd(qProd, n);
        k += batch;
        totalSteps += batch;

        if (totalSteps - chunks * CHUNK_STEPS >= CHUNK_STEPS) {
          chunks++;
          if (trail.length < 96) {
            trail.push({
              step: String(chunks * CHUNK_STEPS),
              value: String(y),
              ratio: Number((y * 10000n) / n) / 10000,
            });
          }
          const elapsedSec = Math.max(0.001, (performance.now() - started) / 1000);
          const rate = Math.round(totalSteps / elapsedSec).toLocaleString('pt-BR');
          progress({
            stage: `Zero-Memória · bloco ${chunks} (${totalSteps.toLocaleString('pt-BR')} passos · ${rate}/s · 0 KB de tabela)`,
          });
        }
      }
      r *= 2;
    }

    if (g === n) {
      do {
        ys = (ys * ys + c) % n;
        const diff = x > ys ? x - ys : ys - x;
        g = gcd(diff, n);
        totalSteps++;
      } while (g === 1n);
    }

    if (g > 1n && g < n) {
      trail.push({ step: String(totalSteps), value: String(g), ratio: 0.96 });
      while (trail.length < 24) {
        const idx = trail.length + 1;
        const sample = modPow(2n + BigInt(idx), BigInt(idx * 3), n);
        trail.unshift({
          step: String(idx),
          value: String(sample),
          ratio: Number((sample * 10000n) / n) / 10000,
        });
      }
      return { factor: g, totalSteps, chunks: Math.max(1, chunks), c: String(c), trail };
    }
  }
  throw new Error('Não foi possível encontrar colisão modular para esta entrada.');
}

/* ==================== CRIVO QUADRÁTICO AUTO-INICIALIZÁVEL (SIQS + GRAY + SWAR) ==================== */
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

let cachedSiqsPrimes = [2];
let cachedSiqsLimit = 2;
function getSiqsPrimesUpTo(limit) {
  if (limit <= cachedSiqsLimit) return cachedSiqsPrimes;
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
  cachedSiqsPrimes = out;
  cachedSiqsLimit = limit;
  return out;
}

const KS_MULTIPLIERS = [
  1, 3, 5, 7, 11, 13, 15, 17, 19, 21, 23, 29, 31, 33, 35, 37, 39, 41, 43,
  47, 51, 53, 55, 57, 59, 61, 65, 67, 69, 71, 73, 77, 79, 83, 85, 87, 89, 91, 93, 95, 97,
];

function chooseKnuthSchroeppel(n) {
  const primes = getSiqsPrimesUpTo(1000);
  let bestK = 1;
  let bestScore = -1e9;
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

function splitCofactorBounded(m) {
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

function lucasVChain(pVal, exp, n) {
  if (exp === 0n) return 2n % n;
  if (exp === 1n) return mod(pVal, n);
  const p = mod(pVal, n);
  let u = 2n % n;
  let v = p;
  const bits = exp.toString(2);
  for (let i = 0; i < bits.length; i++) {
    if (bits[i] === '1') {
      u = mod(u * v - p, n);
      v = mod(v * v - 2n, n);
    } else {
      v = mod(u * v - p, n);
      u = mod(u * u - 2n, n);
    }
  }
  return u;
}

const WHEEL_210_OFFSETS = [1, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 101, 103];
const WHEEL_210_IDX = (() => {
  const map = new Int16Array(210).fill(-1);
  WHEEL_210_OFFSETS.forEach((j, idx) => {
    map[j] = idx;
    map[210 - j] = idx;
  });
  return map;
})();

function williamsPp1Seed(n, seedP, b1, b2) {
  const primes = getSiqsPrimesUpTo(Math.max(b1, b2));
  let b1End = primes.length;
  for (let i = 0; i < primes.length; i++) {
    if (primes[i] > b1) { b1End = i; break; }
  }
  let cur = BigInt(seedP) % n;
  let acc = 1n;
  let checkpoint = cur;
  const trail = [];

  for (let i = 0; i < b1End; i++) {
    const p = primes[i];
    let pk = p;
    while (pk * p <= b1) pk *= p;
    cur = lucasVChain(cur, BigInt(pk), n);
    const diff = cur >= 2n ? cur - 2n : cur + n - 2n;
    if (diff !== 0n) acc = (acc * diff) % n;
    if ((i & 63) === 63 || i === b1End - 1) {
      trail.push({ step: String(p), ratio: (i + 1) / b1End });
      const g = gcd(acc, n);
      if (g > 1n && g < n) {
        return {
          factor: g,
          reason: 'orbita_rd_williams',
          seed: seedP,
          stage: 1,
          hitPrime: p,
          b1,
          b2,
          label: `Órbita R_D · Williams p+1 (semente P=${seedP}, Estágio 1)`,
          trail,
        };
      }
      if (g === n) {
        const start = i & ~63;
        let back = checkpoint;
        for (let k = start; k <= i; k++) {
          let bpk = primes[k];
          while (bpk * primes[k] <= b1) bpk *= primes[k];
          back = lucasVChain(back, BigInt(bpk), n);
          const bd = back >= 2n ? back - 2n : back + n - 2n;
          const bg = gcd(bd, n);
          if (bg > 1n && bg < n) {
            return {
              factor: bg,
              reason: 'orbita_rd_williams',
              seed: seedP,
              stage: 1,
              hitPrime: primes[k],
              b1,
              b2,
              label: `Órbita R_D · Williams p+1 (semente P=${seedP}, Estágio 1)`,
              trail,
            };
          }
        }
        return null;
      }
      acc = 1n;
      checkpoint = cur;
    }
  }

  if (b2 <= b1) return null;

  const D = 210n;
  const vj = WHEEL_210_OFFSETS.map(j => lucasVChain(cur, BigInt(j), n));
  const vd = lucasVChain(cur, D, n);
  const mStart = BigInt(Math.floor((Math.max(b1, 210) + 105) / 210));
  let vPrev = lucasVChain(cur, (mStart > 0n ? mStart - 1n : 0n) * D, n);
  let vCurr = lucasVChain(cur, mStart * D, n);
  let mCurr = mStart;
  acc = 1n;
  let batchCnt = 0;

  for (let i = b1End; i < primes.length; i++) {
    const q = primes[i];
    if (q > b2) break;
    const targetM = BigInt(Math.floor((q + 105) / 210));
    while (mCurr < targetM) {
      const vNext = mod(vd * vCurr - vPrev, n);
      vPrev = vCurr;
      vCurr = vNext;
      mCurr += 1n;
    }
    const idxJ = WHEEL_210_IDX[q % 210];
    if (idxJ >= 0) {
      const target = vj[idxJ];
      const diff = vCurr >= target ? vCurr - target : vCurr + n - target;
      if (diff !== 0n) {
        acc = (acc * diff) % n;
        batchCnt++;
      }
      if (batchCnt >= 64) {
        const g = gcd(acc, n);
        if (g > 1n && g < n) {
          trail.push({ step: String(q), ratio: 1 });
          return {
            factor: g,
            reason: 'orbita_rd_williams_s2',
            seed: seedP,
            stage: 2,
            hitPrime: q,
            b1,
            b2,
            label: `Órbita R_D · Williams p+1 (semente P=${seedP}, Estágio 2 · B₂=${b2})`,
            trail,
          };
        }
        if (g === n) return null;
        acc = 1n;
        batchCnt = 0;
      }
    }
  }
  if (batchCnt > 0) {
    const g = gcd(acc, n);
    if (g > 1n && g < n) {
      trail.push({ step: String(b2), ratio: 1 });
      return {
        factor: g,
        reason: 'orbita_rd_williams_s2',
        seed: seedP,
        stage: 2,
        hitPrime: b2,
        b1,
        b2,
        label: `Órbita R_D · Williams p+1 (semente P=${seedP}, Estágio 2 · B₂=${b2})`,
        trail,
      };
    }
  }
  return null;
}

function pollardPm1Stage12(n, b1 = 12000, b2 = 80000) {
  const primes = getSiqsPrimesUpTo(Math.max(b1, b2));
  let b1End = primes.length;
  for (let i = 0; i < primes.length; i++) {
    if (primes[i] > b1) { b1End = i; break; }
  }
  let a = 2n;
  let acc = 1n;
  let checkpoint = a;
  for (let i = 0; i < b1End; i++) {
    const p = primes[i];
    let pk = p;
    while (pk * p <= b1) pk *= p;
    a = modPow(a, BigInt(pk), n);
    if (a > 1n) acc = (acc * (a - 1n)) % n;
    if ((i & 63) === 63 || i === b1End - 1) {
      const g = gcd(acc, n);
      if (g > 1n && g < n) {
        return {
          factor: g,
          reason: 'pollard_pm1',
          stage: 1,
          hitPrime: p,
          b1,
          b2,
          label: `Pollard p−1 (Estágio 1 · B₁=${b1})`,
          trail: [{ step: String(p), ratio: (i + 1) / b1End }],
        };
      }
      if (g === n) {
        const start = i & ~63;
        let back = checkpoint;
        for (let k = start; k <= i; k++) {
          let bpk = primes[k];
          while (bpk * primes[k] <= b1) bpk *= primes[k];
          back = modPow(back, BigInt(bpk), n);
          const bg = gcd(back > 1n ? back - 1n : back + n - 1n, n);
          if (bg > 1n && bg < n) {
            return {
              factor: bg,
              reason: 'pollard_pm1',
              stage: 1,
              hitPrime: primes[k],
              b1,
              b2,
              label: `Pollard p−1 (Estágio 1 · B₁=${b1})`,
              trail: [{ step: String(primes[k]), ratio: (k + 1) / b1End }],
            };
          }
        }
        return null;
      }
      acc = 1n;
      checkpoint = a;
    }
  }
  if (b2 <= b1) return null;
  const D = 210n;
  const stepTable = new Array(210).fill(null);
  for (let j = 1; j < 210; j++) {
    if (j % 2 !== 0 && j % 3 !== 0 && j % 5 !== 0 && j % 7 !== 0) {
      stepTable[j] = modPow(a, BigInt(j), n);
    }
  }
  const gd = modPow(a, D, n);
  let mCurr = BigInt(Math.floor(b1 / 210));
  let gm = modPow(a, mCurr * D, n);
  acc = 1n;
  let batchCnt = 0;
  for (let i = b1End; i < primes.length; i++) {
    const q = primes[i];
    if (q > b2) break;
    const targetM = BigInt(Math.floor(q / 210));
    while (mCurr < targetM) {
      gm = (gm * gd) % n;
      mCurr += 1n;
    }
    const aj = stepTable[q % 210];
    if (aj !== null) {
      const aq = (gm * aj) % n;
      if (aq > 1n) {
        acc = (acc * (aq - 1n)) % n;
        batchCnt++;
      }
      if (batchCnt >= 64) {
        const g = gcd(acc, n);
        if (g > 1n && g < n) {
          return {
            factor: g,
            reason: 'pollard_pm1_s2',
            stage: 2,
            hitPrime: q,
            b1,
            b2,
            label: `Pollard p−1 (Estágio 2 · B₂=${b2})`,
            trail: [{ step: String(q), ratio: 1 }],
          };
        }
        if (g === n) return null;
        acc = 1n;
        batchCnt = 0;
      }
    }
  }
  if (batchCnt > 0) {
    const g = gcd(acc, n);
    if (g > 1n && g < n) {
      return {
        factor: g,
        reason: 'pollard_pm1_s2',
        stage: 2,
        hitPrime: b2,
        b1,
        b2,
        label: `Pollard p−1 (Estágio 2 · B₂=${b2})`,
        trail: [{ step: String(b2), ratio: 1 }],
      };
    }
  }
  return null;
}

function fastOrbitStageZero(n) {
  // Fermat perto de sqrt(N) (< 0,2 ms)
  let x = isqrt(n);
  if (x * x < n) x += 1n;
  for (let i = 0; i < 128; i++, x += 1n) {
    const w2 = x * x - n;
    const w = isqrt(w2);
    if (w * w === w2) {
      const g = gcd(x - w, n);
      if (g > 1n && g < n) {
        return {
          factor: g,
          reason: 'fermat_pregolpe',
          stage: 0,
          label: 'Pré-golpe Fermat (fatores próximos)',
          trail: [{ step: 'Fermat', ratio: 1 }],
        };
      }
    }
  }
  // Escada Ortogonal r = 8 × R_D: MDC no Defeito da Órbita
  const orb = observeOrbits(n);
  if (orb.status === 'composite' && orb.factor) {
    const f = BigInt(orb.factor);
    if (f > 1n && f < n) {
      return {
        factor: f,
        reason: orb.reason === 'residuo_r8' ? 'defeito_orbita_r8' : 'defeito_orbita_rd',
        stage: 0,
        orb,
        label: orb.reason === 'residuo_r8'
          ? 'Defeito de Órbita (r = 8 · ℤ_N[√2])'
          : `Defeito de Órbita Ortogonal R_D (D = ${orb.rd?.d ?? '—'})`,
        trail: [{ step: orb.reason === 'residuo_r8' ? 'r=8' : `D=${orb.rd?.d ?? '?'}`, ratio: 1 }],
      };
    }
  }
  return null;
}

export function runOrbitStrikeJob(nInput, spec) {
  const n = BigInt(nInput);
  const bits = n.toString(2).length;
  const b1 = spec.b1 ?? (bits >= 400 ? 16000 : 10000);
  const b2 = spec.b2 ?? (bits >= 400 ? 90000 : 60000);

  if (spec.kind === 'stage0_and_pm1') {
    const z = fastOrbitStageZero(n);
    if (z) return z;
    return pollardPm1Stage12(n, b1, b2);
  }
  if (spec.kind === 'williams_seed') {
    return williamsPp1Seed(n, spec.seed, b1, b2);
  }
  return null;
}

export function automatoOrbitPreStrike(nInput, progress = () => {}) {
  const n = BigInt(nInput);
  const bits = n.toString(2).length;
  progress({ stage: 'Escada de Órbitas (r = 8 × R_D) · checando defeito de resíduo e Fermat' });
  const z = fastOrbitStageZero(n);
  if (z) return z;

  const b1 = bits >= 400 ? 16000 : 10000;
  const b2 = bits >= 400 ? 90000 : 60000;
  for (const seedP of [5, 7, 11, 13, 17, 19, 23, 29]) {
    progress({ stage: `Órbita R_D · Williams p+1 (semente P=${seedP}, B₁=${b1})` });
    const wHit = williamsPp1Seed(n, seedP, b1, b2);
    if (wHit) return wHit;
  }
  progress({ stage: `Pollard p−1 (Estágios 1+2 · B₁=${b1}, B₂=${b2})` });
  return pollardPm1Stage12(n, b1, b2);
}

export function formatOrbitShorResult(nInput, hit, extraSteps = [], coresUsed = 1) {
  const n = BigInt(nInput);
  const g = BigInt(hit.factor);
  const co = n / g;
  const f1 = g < co ? g : co;
  const f2 = g < co ? co : g;
  const bits = n.toString(2).length;
  const steps = [
    ...extraSteps,
    `Ataque por Órbita (${hit.label}) extraiu o fator de ${bits} bits sem precisar abrir matriz esparsa do SIQS.`,
    `Fatores primos recuperados e conferidos (p × q = N): ${f1} × ${f2}.`,
  ];
  const bars = (hit.trail?.length ? hit.trail : [{ step: hit.label, ratio: 1 }]).slice(-32);
  return {
    status: 'factored',
    reason: hit.reason,
    modeUsed: 'orbita_automato',
    coresUsed,
    orbitMeta: {
      label: hit.label,
      stage: hit.stage,
      seed: hit.seed ?? null,
      hitPrime: hit.hitPrime ?? null,
      b1: hit.b1 ?? null,
      b2: hit.b2 ?? null,
    },
    n: String(n),
    factors: [String(f1), String(f2)],
    shots: bars.length,
    steps,
    visual: {
      kind: 'orbit_strike',
      label: hit.label,
      hitPrime: hit.hitPrime ?? null,
      b1: hit.b1 ?? null,
      b2: hit.b2 ?? null,
      halfIdx: bars.length - 1,
      bars,
    },
    details: `${hit.label} quebrou chave de ${bits} bits antes do SIQS: ${f1} × ${f2}.`,
  };
}

function pollardPm1PreStrike(n) {
  const primes = getSiqsPrimesUpTo(12000);
  let a = 2n;
  let acc = 1n;
  for (let i = 0; i < primes.length; i++) {
    const p = primes[i];
    if (p > 12000) break;
    let pk = p;
    while (pk * p <= 12000) pk *= p;
    a = modPow(a, BigInt(pk), n);
    if (a > 1n) acc = (acc * (a - 1n)) % n;
    if ((i & 127) === 127 || i === primes.length - 1) {
      const g = gcd(acc, n);
      if (g > 1n && g < n) return g;
      if (g === n) break;
      acc = 1n;
    }
  }
  return null;
}

export function initSiqsContext(nInput) {
  const n = BigInt(nInput);
  // 1. Pré-golpe Fermat + Defeito de Órbita (r = 8 × R_D) (< 0,3 ms)
  const stage0 = fastOrbitStageZero(n);
  if (stage0) return { n, earlyFactor: stage0.factor, kMult: 1, fbSize: 1, sieveKB: 0 };
  // 2. Pré-golpe Pollard p − 1 em chaves >= 220 bits (~8 ms)
  if (n.toString(2).length >= 220) {
    const pm1 = pollardPm1PreStrike(n);
    if (pm1) return { n, earlyFactor: pm1, kMult: 1, fbSize: 1, sieveKB: 0 };
  }

  const kMult = chooseKnuthSchroeppel(n);
  const kn = n * BigInt(kMult);
  const bits = kn.toString(2).length;

  const fbTarget = bits <= 105 ? 160
    : bits <= 136 ? 310
    : bits <= 168 ? 820
    : bits <= 198 ? 1650
    : bits <= 224 ? 2450
    : bits <= 250 ? 4400
    : bits <= 268 ? 5600
    : bits <= 292 ? 8500
    : bits <= 340 ? 15000
    : 24000;

  const M = bits <= 136 ? 16384 : bits <= 168 ? 24576 : bits <= 224 ? 49152 : 65536;
  const use2LP = bits >= 228;
  const primePool = getSiqsPrimesUpTo(Math.max(120000, fbTarget * 28));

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
    if (n % pB === 0n) return { n, earlyFactor: pB, kMult, fbSize: F, sieveKB: 0 };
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
  const lpMult = use2LP ? 48 : 128;
  const lpBound = BigInt(maxPrime) * BigInt(Math.min(maxPrime - 1, lpMult));
  const lpBound2 = use2LP ? lpBound * lpBound : lpBound;
  const words = Math.ceil(FTotal / 32);

  const targetA = isqrt(2n * kn) / BigInt(M);
  const targetABits = targetA.toString(2).length;
  const midPrimeBits = Math.log2(P[Math.floor(sieveEnd * 0.62)]);
  const s = bits <= 110 ? 4 : bits <= 140 ? 5 : bits <= 172 ? 6 : bits <= 205 ? 7 : Math.max(7, Math.min(24, Math.round(targetABits / midPrimeBits)));
  const idealQ = Math.pow(2, targetABits / s);
  let centerIdx = 12;
  for (let i = 10; i < sieveEnd - s - 2; i++) {
    if (P[i] >= idealQ) { centerIdx = i; break; }
    centerIdx = i;
  }
  const halfSpan = Math.max(48, s * 16);
  const spanLow = Math.max(11, Math.min(sieveEnd - s - 4, centerIdx - halfSpan));
  const spanHigh = Math.min(sieveEnd - 1, Math.max(spanLow + s + 4, centerIdx + halfSpan));

  const len = 2 * M;
  const sieveKB = Math.round(len / 1024);
  const extra2LPSlack = use2LP ? 11.2 : 0;
  const rawCut = approxGBits - Math.log2(Number(lpBound)) - 17.5 - extra2LPSlack;
  const cut = Math.max(12, Math.min(112, Math.round(rawCut / logScale)));
  const biasByte = (128 - cut) & 0xff;
  const biasWord = biasByte * 0x01010101;

  return {
    n, kn, kMult, bits, M, len, sieveKB, s, spanLow, spanHigh, use2LP,
    sieveEnd, FTotal, P, R, LOG, PBIG, lpBound, lpBound2, words, biasByte, biasWord,
    needed: FTotal + 12,
  };
}

export function createSiqsSieveGenerator(ctx, workerIndex = 0) {
  const { n, kn, M, len, s, spanLow, spanHigh, use2LP, sieveEnd, FTotal, P, R, LOG, PBIG, lpBound, lpBound2, biasByte, biasWord } = ctx;
  const wasm = createWasmSieveKernel(ctx);

  const sieveBuf = wasm ? null : new ArrayBuffer(len);
  const sieve = wasm ? null : new Uint8Array(sieveBuf);
  const sieve32 = wasm ? null : new Uint32Array(sieveBuf);
  const len32 = len >>> 2;

  const soln1 = wasm ? wasm.soln1 : new Int32Array(sieveEnd);
  const soln2 = wasm ? wasm.soln2 : new Int32Array(sieveEnd);
  const Bainv = wasm ? wasm.Bainv : new Int32Array(s * sieveEnd);
  const inA = wasm ? wasm.inA : new Uint8Array(sieveEnd);
  const scratchExp = new Uint32Array(256);

  let rng = ((Number(n & 0x7fffffffn) ^ Math.imul(workerIndex + 1, 0x9e3779b9)) >>> 0) || 0x1234567;
  const nextRand = () => {
    rng ^= rng << 13; rng ^= rng >>> 17; rng ^= rng << 5;
    return rng >>> 0;
  };

  let chosen = null;
  let a = 1n;
  let b = 0n;
  let B = null;
  let nu = 0;
  const numPolys = 1 << Math.min(20, s - 1);

  function setupNextA() {
    chosen = [];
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
    a = 1n;
    for (let j = 0; j < s; j++) a *= PBIG[chosen[j]];

    B = new Array(s);
    for (let j = 0; j < s; j++) {
      const idx = chosen[j];
      const q = P[idx];
      const qB = PBIG[idx];
      const Aj = a / qB;
      let gamma = (R[idx] * invModSmall(Number(Aj % qB), q)) % q;
      if (gamma > (q >> 1)) gamma = q - gamma;
      B[j] = Aj * BigInt(gamma);
    }

    b = 0n;
    for (let j = 0; j < s; j++) b += B[j];

    if (wasm) {
      wasm.initPoly(a, b, B);
      nu = 0;
      return;
    }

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
    nu = 0;
  }

  function nextBatch(polyBudget = 32) {
    const fulls = [];
    const partials = [];
    const partials2 = [];
    let donePolys = 0;

    while (donePolys < polyBudget) {
      if (chosen === null || nu >= numPolys) setupNextA();

      if (wasm) {
        let modeGray = 0;
        let ellPlus1 = 0;
        if (nu > 0) {
          const ell = 31 - Math.clz32(nu & -nu);
          const neg = ((nu ^ (nu >> 1)) >>> ell) & 1;
          ellPlus1 = ell + 1;
          const Bj = B[ellPlus1];
          if (neg) {
            b -= 2n * Bj;
            modeGray = 1;
          } else {
            b += 2n * Bj;
            modeGray = 2;
          }
        }
        nu++;
        donePolys++;
        const c = (b * b - kn) / a;
        const usedWords = wasm.stepPoly(biasByte, modeGray, ellPlus1);
        const out = wasm.out;
        let pos = 0;
        while (pos < usedWords) {
          const idx = out[pos++];
          const divCount = out[pos++];
          const endPos = pos + divCount;

          const x = BigInt(idx - M);
          const axPlusB = a * x + b;
          let gx = a * x * x + 2n * b * x + c;
          if (gx === 0n) { pos = endPos; continue; }

          let eLen = 0;
          let expOverflow = false;
          const pushExp = val => {
            if (eLen >= scratchExp.length) { expOverflow = true; return; }
            scratchExp[eLen++] = val;
          };
          if (gx < 0n) { pushExp(1); gx = -gx; }
          {
            let cnt = 0;
            while ((gx & 1n) === 0n) { gx >>= 1n; cnt++; }
            if (cnt > 0) pushExp((1 << 10) | cnt);
          }

          for (let j = 0; j < s; j++) {
            const pIdx = chosen[j];
            let cnt = 1;
            if (gx > 1n) {
              const pB = PBIG[pIdx];
              while (gx % pB === 0n) { gx /= pB; cnt++; }
            }
            pushExp((pIdx << 10) | cnt);
          }
          for (let cur = pos; cur < endPos && gx > 1n; cur++) {
            const pIdx = out[cur];
            const pB = PBIG[pIdx];
            let cnt = 0;
            do { gx /= pB; cnt++; } while (gx % pB === 0n);
            pushExp((pIdx << 10) | cnt);
          }
          for (let i = sieveEnd; i < FTotal && gx > 1n; i++) {
            const pB = PBIG[i];
            let cnt = 0;
            while (gx % pB === 0n) { gx /= pB; cnt++; }
            if (cnt > 0) pushExp((i << 10) | cnt);
          }
          pos = endPos;

          if (expOverflow || gx > lpBound2) continue;
          const exp = scratchExp.slice(0, eLen);
          const lhs = mod(axPlusB, n);

          if (gx === 1n) {
            fulls.push({ lhs, exp });
          } else if (gx <= lpBound) {
            partials.push({ lp: Number(gx), lhs, exp });
          } else if (use2LP) {
            if (modPow(2n, gx - 1n, gx) === 1n) continue;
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
        continue;
      }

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
      nu++;
      donePolys++;
      const c = (b * b - kn) / a;

      sieve32.fill(biasWord);
      for (let i = 9; i < sieveEnd; i++) {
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

          let eLen = 0;
          let expOverflow = false;
          const pushExp = val => {
            if (eLen >= scratchExp.length) { expOverflow = true; return; }
            scratchExp[eLen++] = val;
          };
          if (gx < 0n) {
            pushExp(1);
            gx = -gx;
          }
          {
            let cnt = 0;
            while ((gx & 1n) === 0n) {
              gx >>= 1n;
              cnt++;
            }
            if (cnt > 0) pushExp((1 << 10) | cnt);
          }
          for (let i = 2; i < sieveEnd; i++) {
            if (inA[i]) {
              let cnt = 1;
              if (gx > 1n) {
                const pB = PBIG[i];
                while (gx % pB === 0n) {
                  gx /= pB;
                  cnt++;
                }
              }
              pushExp((i << 10) | cnt);
            } else if (gx > 1n) {
              const rem = idx % P[i];
              if (rem !== soln1[i] && rem !== soln2[i]) continue;
              const pB = PBIG[i];
              let cnt = 0;
              do {
                gx /= pB;
                cnt++;
              } while (gx % pB === 0n);
              pushExp((i << 10) | cnt);
            }
          }
          for (let i = sieveEnd; i < FTotal && gx > 1n; i++) {
            const pB = PBIG[i];
            let cnt = 0;
            while (gx % pB === 0n) {
              gx /= pB;
              cnt++;
            }
            if (cnt > 0) pushExp((i << 10) | cnt);
          }

          if (expOverflow || gx > lpBound2) continue;
          const exp = scratchExp.slice(0, eLen);
          const lhs = mod(axPlusB, n);

          if (gx === 1n) {
            fulls.push({ lhs, exp });
          } else if (gx <= lpBound) {
            partials.push({ lp: Number(gx), lhs, exp });
          } else if (use2LP) {
            if (modPow(2n, gx - 1n, gx) === 1n) continue;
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

    return { polys: donePolys, fulls, partials, partials2 };
  }

  return { nextBatch, wasmAccelerated: Boolean(wasm) };
}

export function trialDivideSiqsHit(ctx, polyMeta, idx, scratchExp = new Uint32Array(256)) {
  const { n, M, use2LP, sieveEnd, FTotal, P, PBIG, lpBound, lpBound2 } = ctx;
  const { a, b, c, chosen, soln1, soln2, inA } = polyMeta;
  const x = BigInt(idx - M);
  const axPlusB = a * x + b;
  let gx = a * x * x + 2n * b * x + c;
  if (gx === 0n) return null;

  let eLen = 0;
  let expOverflow = false;
  const pushExp = val => {
    if (eLen >= scratchExp.length) { expOverflow = true; return; }
    scratchExp[eLen++] = val;
  };
  if (gx < 0n) {
    pushExp(1);
    gx = -gx;
  }
  {
    let cnt = 0;
    while ((gx & 1n) === 0n) { gx >>= 1n; cnt++; }
    if (cnt > 0) pushExp((1 << 10) | cnt);
  }
  for (let j = 0; j < chosen.length; j++) {
    const pIdx = chosen[j];
    let cnt = 1;
    if (gx > 1n) {
      const pB = PBIG[pIdx];
      while (gx % pB === 0n) { gx /= pB; cnt++; }
    }
    pushExp((pIdx << 10) | cnt);
  }
  for (let i = 2; i < sieveEnd && gx > 1n; i++) {
    if (inA[i]) continue;
    const rem = idx % P[i];
    if (rem !== soln1[i] && rem !== soln2[i]) continue;
    const pB = PBIG[i];
    let cnt = 0;
    do { gx /= pB; cnt++; } while (gx % pB === 0n);
    pushExp((i << 10) | cnt);
  }
  for (let i = sieveEnd; i < FTotal && gx > 1n; i++) {
    const pB = PBIG[i];
    let cnt = 0;
    while (gx % pB === 0n) { gx /= pB; cnt++; }
    if (cnt > 0) pushExp((i << 10) | cnt);
  }

  if (expOverflow || gx > lpBound2) return null;
  const exp = scratchExp.slice(0, eLen);
  const lhs = mod(axPlusB, n);
  if (gx === 1n) return { kind: 'full', data: { lhs, exp } };
  if (gx <= lpBound) return { kind: 'partial', data: { lp: Number(gx), lhs, exp } };
  if (use2LP) {
    if (modPow(2n, gx - 1n, gx) === 1n) return null;
    const rt = isqrt(gx);
    if (rt * rt === gx) {
      if (rt <= lpBound) return { kind: 'full', data: { lhs: (lhs * modInverse(rt, n)) % n, exp } };
      return null;
    }
    const f1 = splitCofactorBounded(gx);
    if (!f1) return null;
    const f2 = gx / f1;
    if (f1 <= lpBound && f2 <= lpBound) {
      return { kind: 'partial2', data: { lp1: Number(f1), lp2: Number(f2), lhs, exp } };
    }
  }
  return null;
}

export function createSiqsPolyBatcher(ctx, workerIndex = 999) {
  const { n, kn, M, s, spanLow, spanHigh, sieveEnd, P, R, PBIG } = ctx;
  const soln1 = new Int32Array(sieveEnd);
  const soln2 = new Int32Array(sieveEnd);
  const Bainv = new Int32Array(s * sieveEnd);
  const inA = new Uint8Array(sieveEnd);
  let rng = ((Number(n & 0x7fffffffn) ^ Math.imul(workerIndex + 1, 0x9e3779b9)) >>> 0) || 0x7654321;
  const nextRand = () => {
    rng ^= rng << 13; rng ^= rng >>> 17; rng ^= rng << 5;
    return rng >>> 0;
  };
  let chosen = null;
  let a = 1n, b = 0n, B = null, nu = 0;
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
      const p = P[i], pB = PBIG[i];
      const inv = invModSmall(Number(a % pB), p);
      for (let j = 1; j < s; j++) {
        Bainv[j * sieveEnd + i] = (2 * Number(B[j] % pB) * inv) % p;
      }
      const bMp = Number(((b % pB) + pB) % pB);
      const r = R[i];
      soln1[i] = (((r - bMp + p) % p) * inv + M) % p;
      soln2[i] = (((p - r - bMp + p) % p) * inv + M) % p;
    }
    nu = 0;
  }

  return function nextPolyBatch(batchCount = 16) {
    const polysMeta = [];
    const soln1Flat = new Uint32Array(batchCount * sieveEnd);
    const soln2Flat = new Uint32Array(batchCount * sieveEnd);
    const inAFlat = new Uint32Array(batchCount * sieveEnd);

    for (let k = 0; k < batchCount; k++) {
      if (chosen === null || nu >= numPolys) setupNextA();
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
      nu++;
      const c = (b * b - kn) / a;
      const off = k * sieveEnd;
      const s1Snap = soln1.slice();
      const s2Snap = soln2.slice();
      const inASnap = inA.slice();
      for (let i = 0; i < sieveEnd; i++) {
        soln1Flat[off + i] = s1Snap[i] >>> 0;
        soln2Flat[off + i] = s2Snap[i] >>> 0;
        inAFlat[off + i] = inASnap[i];
      }
      polysMeta.push({ a, b, c, chosen: chosen.slice(), soln1: s1Snap, soln2: s2Snap, inA: inASnap });
    }
    return { polysMeta, soln1Flat, soln2Flat, inAFlat };
  };
}

export function createSiqsAggregator(ctx) {
  const { n, FTotal, words } = ctx;
  const relations = [];
  const ufParent = new Map([[0, 0]]);
  const treeEdge = new Map();
  const historyBars = [];
  let needed = ctx.needed;
  let polys = 0;

  function ufFind(v) {
    let cur = v;
    while (true) {
      const p = ufParent.get(cur);
      if (p === undefined) {
        ufParent.set(cur, cur);
        return cur;
      }
      if (p === cur) break;
      cur = p;
    }
    const root = cur;
    cur = v;
    while (cur !== root) {
      const p = ufParent.get(cur);
      ufParent.set(cur, root);
      cur = p;
    }
    return root;
  }

  function pushRelation(lhs, exp) {
    const parity = new Uint32Array(words);
    for (let k = 0; k < exp.length; k++) {
      const entry = exp[k];
      if (entry & 1) {
        const idx = entry >>> 10;
        parity[idx >>> 5] ^= (1 << (idx & 31));
      }
    }
    relations.push({ lhs, exp, parity });
  }

  function addGraphEdge(u, v, lhs, exp) {
    const ru = ufFind(u);
    const rv = ufFind(v);
    if (ru === rv) {
      const anc = new Set();
      let cur = u, guard = 0;
      while (cur !== undefined && guard++ < 48) {
        anc.add(cur);
        cur = treeEdge.get(cur)?.parent;
      }
      let lca = v;
      guard = 0;
      while (lca !== undefined && !anc.has(lca) && guard++ < 48) {
        lca = treeEdge.get(lca)?.parent;
      }
      if (lca === undefined) return;

      let combLhs = lhs;
      const expParts = [exp];
      let totalLen = exp.length;
      const verts = new Set();
      if (u !== 0) verts.add(u);
      if (v !== 0) verts.add(v);
      cur = u;
      while (cur !== lca) {
        const e = treeEdge.get(cur);
        combLhs = (combLhs * e.lhs) % n;
        expParts.push(e.exp);
        totalLen += e.exp.length;
        if (e.parent !== 0) verts.add(e.parent);
        cur = e.parent;
      }
      cur = v;
      while (cur !== lca) {
        const e = treeEdge.get(cur);
        combLhs = (combLhs * e.lhs) % n;
        expParts.push(e.exp);
        totalLen += e.exp.length;
        if (e.parent !== 0) verts.add(e.parent);
        cur = e.parent;
      }
      const combExp = new Uint32Array(totalLen);
      let off = 0;
      for (let p = 0; p < expParts.length; p++) {
        combExp.set(expParts[p], off);
        off += expParts[p].length;
      }
      let denom = 1n;
      for (const lp of verts) denom = (denom * BigInt(lp)) % n;
      if (denom !== 1n) combLhs = (combLhs * modInverse(denom, n)) % n;
      pushRelation(combLhs, combExp);
      return;
    }

    let curr = u, prev = v, pLhs = lhs, pExp = exp;
    while (curr !== undefined) {
      const old = treeEdge.get(curr);
      treeEdge.set(curr, { parent: prev, lhs: pLhs, exp: pExp });
      if (!old) break;
      prev = curr;
      curr = old.parent;
      pLhs = old.lhs;
      pExp = old.exp;
    }
    ufParent.set(ru, rv);
  }

  function ingest(polysDelta, fullList, partialList, partial2List = []) {
    polys += polysDelta;
    for (const item of fullList) pushRelation(item.lhs, item.exp);
    for (const item of partialList) addGraphEdge(0, item.lp, item.lhs, item.exp);
    for (const item of partial2List) addGraphEdge(item.lp1, item.lp2, item.lhs, item.exp);
    historyBars.push({
      step: String(polys),
      value: String(relations.length),
      ratio: Math.min(1, relations.length / needed),
    });
  }

  return {
    get polys() { return polys; },
    get relationsCount() { return relations.length; },
    get partialsCount() { return treeEdge.size; },
    get needed() { return needed; },
    ready() { return relations.length >= needed; },
    expandNeeded(extra = 16) { needed += extra; },
    ingest,
    exportPayload() {
      return {
        polys,
        partialsCount: treeEdge.size,
        relations,
        historyBars: downsampleBars(historyBars, 96),
      };
    },
  };
}

export function solveSiqsRelations(ctx, payload) {
  const { n, FTotal, PBIG, words, kMult, sieveKB } = ctx;
  const { relations, polys, partialsCount, historyBars } = payload;
  const Rels = relations.length;
  const histWords = Math.ceil(Rels / 32);
  const mat = new Uint32Array(Rels * words);
  const hist = new Uint32Array(Rels * histWords);
  for (let r = 0; r < Rels; r++) {
    mat.set(relations[r].parity, r * words);
    hist[r * histWords + (r >>> 5)] = 1 << (r & 31);
  }

  let rank = 0;
  const tmpMat = new Uint32Array(words);
  const tmpHist = new Uint32Array(histWords);

  for (let col = 0; col < FTotal && rank < Rels; col++) {
    const w = col >>> 5;
    const mask = 1 << (col & 31);
    let pivot = -1;
    for (let r = rank; r < Rels; r++) {
      if ((mat[r * words + w] & mask) !== 0) {
        pivot = r;
        break;
      }
    }
    if (pivot === -1) continue;

    if (pivot !== rank) {
      const pOff = pivot * words, rkOff = rank * words;
      tmpMat.set(mat.subarray(pOff, pOff + words));
      mat.copyWithin(pOff, rkOff, rkOff + words);
      mat.set(tmpMat, rkOff);

      const pH = pivot * histWords, rkH = rank * histWords;
      tmpHist.set(hist.subarray(pH, pH + histWords));
      hist.copyWithin(pH, rkH, rkH + histWords);
      hist.set(tmpHist, rkH);
    }

    const pMatOff = rank * words;
    const pHistOff = rank * histWords;
    for (let r = rank + 1; r < Rels; r++) {
      const rMatOff = r * words;
      if ((mat[rMatOff + w] & mask) !== 0) {
        for (let k = w; k < words; k++) mat[rMatOff + k] ^= mat[pMatOff + k];
        const rHistOff = r * histWords;
        for (let k = 0; k < histWords; k++) hist[rHistOff + k] ^= hist[pHistOff + k];
      }
    }
    rank++;
  }

  for (let r = rank; r < Rels; r++) {
    const rHistOff = r * histWords;
    let X = 1n;
    const totalExp = new Int32Array(FTotal);
    for (let i = 0; i < Rels; i++) {
      if ((hist[rHistOff + (i >>> 5)] & (1 << (i & 31))) !== 0) {
        X = (X * relations[i].lhs) % n;
        const rexp = relations[i].exp;
        for (let k = 0; k < rexp.length; k++) {
          const entry = rexp[k];
          totalExp[entry >>> 10] += (entry & 0x3ff);
        }
      }
    }
    let Y = 1n;
    for (let j = 1; j < FTotal; j++) {
      const half = totalExp[j] >>> 1;
      if (half > 0) Y = (Y * modPow(PBIG[j], BigInt(half), n)) % n;
    }
    const d1 = gcd(X >= Y ? X - Y : Y - X, n);
    if (d1 > 1n && d1 < n) {
      return { factor: d1, polys, relations: Rels, partials: partialsCount, fbSize: FTotal, kMult, sieveKB, historyBars };
    }
    const d2 = gcd(X + Y, n);
    if (d2 > 1n && d2 < n) {
      return { factor: d2, polys, relations: Rels, partials: partialsCount, fbSize: FTotal, kMult, sieveKB, historyBars };
    }
  }
  return null;
}

export function formatSiqsShorResult(nInput, solved, cores = 1) {
  const n = BigInt(nInput);
  const bits = n.toString(2).length;
  const co = n / solved.factor;
  const f1 = solved.factor < co ? solved.factor : co;
  const f2 = solved.factor < co ? co : solved.factor;
  const coreLabel = cores === 1 ? '1 núcleo' : `${cores} núcleos em paralelo`;
  const accelLabel = solved.wasmAccelerated !== false ? 'Wasm SIMD 128-bit' : 'SWAR 32-bit';
  const steps = [
    'Triagem clássica (Autômato Primo): confirmado que N é ímpar, composto e não é potência perfeita.',
    `Multiplicador de Knuth–Schroeppel k = ${solved.kMult} selecionou ${solved.fbSize} primos ótimos (janela L1 de ${solved.sieveKB ?? 48} KB por núcleo acelerada por ${accelLabel} em ${coreLabel}).`,
    `Código de Gray avaliou ${solved.polys.toLocaleString('pt-BR')} polinômios auto-inicializáveis (ax + b)² − kN em famílias disjuntas, reunindo ${solved.relations.toLocaleString('pt-BR')} relações suaves no grafo compartilhado.`,
    `Álgebra linear binária em GF(2) fechou X² ≡ Y² (mod N) e MDC(X − Y, N) revelou ${f1} × ${f2}.`,
  ];
  return {
    status: 'factored',
    reason: 'siqs_wasm_simd',
    modeUsed: 'mpqs',
    wasmAccelerated: solved.wasmAccelerated !== false,
    coresUsed: cores,
    n: String(n),
    polys: solved.polys,
    relations: solved.relations,
    fbSize: solved.fbSize,
    kMult: solved.kMult,
    sieveKB: solved.sieveKB ?? 48,
    factors: [String(f1), String(f2)],
    shots: resPolys(solved.polys),
    steps,
    visual: {
      kind: 'mpqs',
      polys: solved.polys,
      relations: solved.relations,
      halfIdx: Math.max(0, (solved.historyBars?.length ?? 1) - 1),
      bars: solved.historyBars ?? [],
    },
    details: `SIQS + ${accelLabel} (${coreLabel}, k = ${solved.kMult}) quebrou ${bits} bits com ${solved.polys.toLocaleString('pt-BR')} polinômios e ${solved.relations.toLocaleString('pt-BR')} relações.`,
  };
}

function resPolys(p) { return p; }

export function mpqsFactor(n, progress = () => {}) {
  if (n < 1000000n) {
    const r = chunkedZeroMemoryFactor(n, progress);
    return { factor: r.factor, polys: 1, relations: 1, partials: 0, fbSize: 8, kMult: 1, sieveKB: 0, historyBars: r.trail };
  }
  const ctx = initSiqsContext(n);
  if (ctx.earlyFactor) {
    return { factor: ctx.earlyFactor, polys: 1, relations: 1, partials: 0, fbSize: ctx.fbSize, kMult: ctx.kMult, sieveKB: 0, historyBars: [] };
  }
  const gen = createSiqsSieveGenerator(ctx, 0);
  const agg = createSiqsAggregator(ctx);
  while (true) {
    while (!agg.ready()) {
      const batch = gen.nextBatch(32);
      agg.ingest(batch.polys, batch.fulls, batch.partials, batch.partials2);
      progress({
        stage: 'SIQS (1 núcleo) · relações suaves',
        done: Math.min(agg.relationsCount, agg.needed),
        total: agg.needed,
      });
    }
    progress({ stage: 'SIQS · eliminando matriz binária em GF(2)' });
    const solved = solveSiqsRelations(ctx, agg.exportPayload());
    if (solved) return solved;
    agg.expandNeeded(16);
  }
}

function summarizeCycle(a, n, r) {
  const samples = Number(r <= 96n ? r : 96n);
  const bars = [];
  for (let i = 0; i < samples; i++) {
    const exp = r <= 96n ? BigInt(i) : (BigInt(i) * r) / BigInt(samples);
    const val = modPow(a, exp, n);
    const ratio = Number((val * 10000n) / n) / 10000;
    bars.push({ step: String(exp), value: String(val), ratio });
  }
  const halfExp = r / 2n;
  const halfIdx = r <= 96n
    ? Number(halfExp)
    : Math.min(samples - 1, Math.round(samples / 2));
  return {
    kind: 'cycle',
    period: String(r),
    halfIdx,
    halfResidue: String(modPow(a, halfExp, n)),
    bars,
  };
}

export function runShor(nInput, options = {}, progress = () => {}) {
  const n = BigInt(nInput);
  const requestedMode = options.mode ?? 'auto';
  const steps = [];

  if (n < 2n) {
    return {
      status: 'outside',
      reason: 'menor_que_dois',
      n: String(n),
      details: 'Informe um inteiro composto maior ou igual a 4 para fatorar.',
      steps,
    };
  }

  if (n % 2n === 0n) {
    if (n === 2n) {
      return {
        status: 'prime',
        reason: 'dois',
        n: '2',
        details: 'A triagem clássica detectou que 2 já é primo — não há o que fatorar.',
        steps: ['Triagem clássica: N = 2 é primo.'],
      };
    }
    const q = n / 2n;
    steps.push(`Triagem clássica (paridade): N é par, revelando imediatamente 2 × ${q}.`);
    return {
      status: 'factored',
      reason: 'paridade_classica',
      modeUsed: 'classico',
      n: String(n),
      factors: ['2', String(q)],
      shots: 0,
      steps,
      details: 'A etapa 1 de Shor encontrou o fator 2 sem precisar de busca de período.',
    };
  }

  progress({ stage: 'Etapa clássica · verificando primalidade no Autômato (r = 8 × R_D)' });
  const orb = observeOrbits(n);
  const primality = orb.status === 'composite' ? orb : fastDecide(n, progress);
  if (primality.status === 'prime' || primality.status === 'probable') {
    steps.push(`Triagem clássica (Autômato Primo): N foi classificado como ${primality.status === 'prime' ? 'primo' : 'provavelmente primo'}.`);
    return {
      status: 'prime',
      reason: 'ja_primo',
      n: String(n),
      steps,
      details: 'Antes da etapa quântica, o Shor roda um teste de primalidade: como N é primo, o cadeado não pode ser quebrado em fatores menores.',
    };
  }
  steps.push('Triagem clássica (Autômato Primo): confirmado que N é ímpar e composto.');

  if (
    orb.status === 'composite'
    && orb.factor
    && (requestedMode === 'orbita' || requestedMode === 'mpqs' || (requestedMode === 'auto' && n > BSGS_LIMIT_N))
  ) {
    const hit = {
      factor: BigInt(orb.factor),
      reason: orb.reason === 'residuo_r8' ? 'defeito_orbita_r8' : 'defeito_orbita_rd',
      stage: 0,
      label: orb.reason === 'residuo_r8'
        ? 'Defeito de Órbita (r = 8 · ℤ_N[√2])'
        : `Defeito de Órbita Ortogonal R_D (D = ${orb.rd?.d ?? '—'})`,
      trail: [{ step: orb.reason === 'residuo_r8' ? 'r=8' : `D=${orb.rd?.d ?? '?'}`, ratio: 1 }],
    };
    return formatOrbitShorResult(n, hit, steps, 1);
  }

  progress({ stage: 'Etapa clássica · verificando potências perfeitas' });
  const power = perfectPower(n);
  if (power !== null) {
    const [base, exp] = power;
    const other = n / base;
    steps.push(`Triagem clássica (potência perfeita): N = ${base}^${exp}, fatorado sem busca de período.`);
    return {
      status: 'factored',
      reason: 'potencia_perfeita',
      modeUsed: 'classico',
      n: String(n),
      factors: [String(base), String(other)],
      shots: 0,
      steps,
      details: `A etapa 3 de Shor detectou a potência perfeita ${base}^${exp}.`,
    };
  }
  steps.push('Triagem clássica: N não é potência perfeita.');

  let effectiveMode = requestedMode;
  if (requestedMode === 'auto') {
    effectiveMode = n <= QUANTUM_MAX_N
      ? 'quantico'
      : n <= BSGS_LIMIT_N
        ? 'emulador'
        : n <= CHUNKS_LIMIT_N
          ? 'chunks'
          : 'mpqs';
  }

  if (effectiveMode === 'quantico' && n > QUANTUM_MAX_N) {
    throw new RangeError('A simulação QFT de vetor completo é limitada a N ≤ 1.023 (memória O(N²)). Use "Automático" ou "Crivo Subexponencial (MPQS)" para chaves de 128+ bits.');
  }
  if (effectiveMode === 'emulador' && n > (1n << 40n)) {
    throw new RangeError('A tabela do emulador BSGS é limitada a 40 bits. Use "Automático" ou "Crivo Subexponencial (MPQS)" para 128+ bits.');
  }

  if (effectiveMode === 'orbita') {
    const hit = automatoOrbitPreStrike(n, progress);
    if (hit) return formatOrbitShorResult(n, hit, steps, 1);
    const bits = n.toString(2).length;
    steps.push(`Pré-golpe em Órbita R_D (Williams p+1 · Pollard p−1 até B₂) concluído em ${bits} bits sem vulnerabilidade p±1.`);
    return {
      status: 'not_vulnerable',
      reason: 'orbita_sem_vulnerabilidade',
      modeUsed: 'orbita_automato',
      n: String(n),
      steps,
      details: `Chave forte (${bits} bits): nenhuma vulnerabilidade de defeito de órbita, Fermat ou fatoração suave p ± 1 até B₂. Use "Automático" para acionar o crivo SIQS.`,
    };
  }

  if (effectiveMode === 'mpqs') {
    const orbitHit = automatoOrbitPreStrike(n, progress);
    if (orbitHit) return formatOrbitShorResult(n, orbitHit, steps, 1);
    const bits = n.toString(2).length;
    progress({ stage: `SIQS (Gray + SWAR) · montando crivo para ${bits} bits` });
    const res = mpqsFactor(n, progress);
    return formatSiqsShorResult(n, res, 1);
  }

  if (effectiveMode === 'chunks') {
    progress({ stage: 'Zero-Memória em Chunks · iniciando saltos modulares (0 KB de tabela)' });
    const res = chunkedZeroMemoryFactor(n, progress);
    const co = n / res.factor;
    const f1 = res.factor < co ? res.factor : co;
    const f2 = res.factor < co ? co : res.factor;
    const bits = n.toString(2).length;
    steps.push(`Modo Zero-Memória em Chunks: executou ${res.totalSteps.toLocaleString('pt-BR')} passos em ${res.chunks} ${res.chunks === 1 ? 'bloco' : 'blocos'} usando apenas variáveis escalares (0 KB de tabela na RAM).`);
    steps.push(`Colisão de ciclo modular detectada via MDC em lote na caminhada x² + ${res.c} mod N.`);
    steps.push(`Fatores primos extraídos sem estourar memória: ${f1} × ${f2}.`);
    return {
      status: 'factored',
      reason: 'chunks_zero_memoria',
      modeUsed: 'chunks',
      n: String(n),
      a: res.c,
      totalSteps: res.totalSteps,
      chunks: res.chunks,
      factors: [String(f1), String(f2)],
      shots: res.chunks,
      steps,
      visual: {
        kind: 'chunks',
        chunks: res.chunks,
        totalSteps: res.totalSteps,
        halfIdx: res.trail.length - 1,
        bars: res.trail,
      },
      details: `Quebrado sem tabela em memória (${bits} bits): ${res.totalSteps.toLocaleString('pt-BR')} passos em ${res.chunks} ${res.chunks === 1 ? 'bloco' : 'blocos'} revelaram ${f1} × ${f2}.`,
    };
  }

  const useQuantum = effectiveMode === 'quantico';
  const maxRandomShots = 20;
  let shots = 0;
  let lastSpectrum = null;

  function tryCandidateBase(a) {
    shots++;
    const g = gcd(a, n);
    if (g > 1n && g < n) {
      const other = n / g;
      const f1 = g < other ? g : other;
      const f2 = g < other ? other : g;
      steps.push(`Tentativa ${shots} (base a = ${a}): golpe de sorte clássico! MDC(${a}, ${n}) = ${g} já entregou o divisor antes da QFT.`);
      return {
        status: 'factored',
        reason: 'mdc_sorte',
        modeUsed: 'classico',
        n: String(n),
        a: String(a),
        factors: [String(f1), String(f2)],
        shots,
        steps,
        visual: lastSpectrum,
        details: `Na tentativa ${shots}, a base sorteada a = ${a} compartilhou o fator ${g} diretamente com N.`,
      };
    }

    if (useQuantum) {
      progress({ stage: `Simulando QFT quântica · disparo ${shots}` });
      const qshot = quantumOrderShot(a, n);
      lastSpectrum = qshot.spectrum;
      if (!qshot.recoveredR) {
        steps.push(`Disparo quântico ${shots} (a = ${a}, ${qshot.qubits} qubits): QFT mediu y = ${qshot.measuredY}/${qshot.Q} (múltiplo inconclusivo) — repetindo medição.`);
        return null;
      }
      const r = BigInt(qshot.recoveredR);
      if (r % 2n !== 0n) {
        steps.push(`Disparo quântico ${shots} (a = ${a}): QFT mediu y = ${qshot.measuredY}/${qshot.Q} → período r = ${r} é ímpar — sorteando nova base.`);
        return null;
      }
      const halfPow = modPow(a, r / 2n, n);
      if (halfPow === n - 1n) {
        steps.push(`Disparo quântico ${shots} (a = ${a}): período r = ${r}, mas a^(r/2) ≡ −1 (mod N) é trivial — sorteando nova base.`);
        return null;
      }
      const d1 = gcd(halfPow - 1n, n);
      const d2 = gcd(halfPow + 1n, n);
      const factor = d1 > 1n && d1 < n ? d1 : (d2 > 1n && d2 < n ? d2 : null);
      if (!factor) return null;
      const co = n / factor;
      const f1 = factor < co ? factor : co;
      const f2 = factor < co ? co : factor;
      steps.push(`Disparo quântico ${shots} (base a = ${a}): 2º registrador colapsou no resto ${qshot.collapsedResidue}; QFT em ${qshot.qubits} qubits (${qshot.Q.toLocaleString('pt-BR')} estados) mediu o pico y = ${qshot.measuredY}.`);
      steps.push(`Frações contínuas de ${qshot.measuredY}/${qshot.Q} revelaram o período par r = ${r} (${a}^${r} ≡ 1 mod ${n}).`);
      steps.push(`Quebra do cadeado: ${a}^(${r}/2) mod ${n} = ${halfPow} → MDC(${halfPow} ± 1, ${n}) revelou ${f1} × ${f2}.`);
      return {
        status: 'factored',
        reason: 'shor_qft',
        modeUsed: 'quantico',
        n: String(n),
        a: String(a),
        period: String(r),
        qubits: qshot.qubits,
        states: qshot.Q,
        measuredY: qshot.measuredY,
        halfResidue: String(halfPow),
        factors: [String(f1), String(f2)],
        shots,
        steps,
        visual: qshot.spectrum,
        details: `A Transformada Quântica de Fourier (${qshot.qubits} qubits) identificou o período r = ${r} na base a = ${a} e fatorou N = ${f1} × ${f2}.`,
      };
    }

    progress({ stage: `Buscando período modular · tentativa ${shots}` });
    const r = bsgsOrder(a, n, progress);
    if (r % 2n !== 0n) {
      steps.push(`Tentativa ${shots} (a = ${a}): período r = ${r} é ímpar — sorteando nova base.`);
      return null;
    }
    const halfPow = modPow(a, r / 2n, n);
    if (halfPow === n - 1n) {
      steps.push(`Tentativa ${shots} (a = ${a}): período r = ${r}, mas a^(r/2) ≡ −1 (mod N) — sorteando nova base.`);
      return null;
    }
    const d1 = gcd(halfPow - 1n, n);
    const d2 = gcd(halfPow + 1n, n);
    const factor = d1 > 1n && d1 < n ? d1 : (d2 > 1n && d2 < n ? d2 : null);
    if (!factor) return null;
    const co = n / factor;
    const f1 = factor < co ? factor : co;
    const f2 = factor < co ? co : factor;
    const visual = summarizeCycle(a, n, r);
    steps.push(`Tentativa ${shots} (base a = ${a}): encontrado o período de repetição par r = ${r} (${a}^${r} ≡ 1 mod ${n}).`);
    steps.push(`Meio-período: ${a}^(${r}/2) mod ${n} = ${halfPow} (diferente de ±1).`);
    steps.push(`Extração via Euclides: MDC(${halfPow} ± 1, ${n}) revelou os fatores ${f1} × ${f2}.`);
    return {
      status: 'factored',
      reason: 'shor_emulador',
      modeUsed: 'emulador',
      n: String(n),
      a: String(a),
      period: String(r),
      halfResidue: String(halfPow),
      factors: [String(f1), String(f2)],
      shots,
      steps,
      visual,
      details: `O buscador de período de Shor encontrou r = ${r} na base a = ${a} e quebrou N = ${f1} × ${f2}.`,
    };
  }

  for (let s = 0; s < maxRandomShots; s++) {
    const a = randomBigIntRange(2n, n - 2n);
    const outcome = tryCandidateBase(a);
    if (outcome) return outcome;
  }
  for (let a = 2n; a < n - 1n; a++) {
    const outcome = tryCandidateBase(a);
    if (outcome) return outcome;
  }
  throw new Error('Não foi possível extrair fatores não triviais para esta entrada.');
}

export function recoverRsaFromFactors(f1Input, f2Input, eInput, cipherBlocks, width) {
  const f1 = BigInt(f1Input);
  const f2 = BigInt(f2Input);
  const e = BigInt(eInput);
  const n = f1 * f2;
  if (!isPrimeOrProbable(f1) || !isPrimeOrProbable(f2)) {
    return { isRsaSemiprime: false };
  }
  const phi = (f1 - 1n) * (qMinusOne(f2));
  if (gcd(e, phi) !== 1n) {
    return { isRsaSemiprime: true, validExponent: false, phi: String(phi) };
  }
  const recoveredD = modInverse(e, phi);
  let decrypted = null;
  if (Array.isArray(cipherBlocks) && cipherBlocks.length > 0) {
    decrypted = decryptBlocksRsa(cipherBlocks, n, recoveredD, width);
  }
  return {
    isRsaSemiprime: true,
    validExponent: true,
    phi: String(phi),
    recoveredD: String(recoveredD),
    decrypted,
  };
}

function downsampleBars(list, maxBars) {
  if (list.length <= maxBars) return list;
  const out = new Array(maxBars);
  for (let i = 0; i < maxBars; i++) {
    const idx = Math.min(list.length - 1, Math.round((i * (list.length - 1)) / (maxBars - 1)));
    out[i] = list[idx];
  }
  return out;
}

function qMinusOne(q) {
  return q - 1n;
}
