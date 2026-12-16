/** Motor local exato do Autômato Primo.
 * As entradas aritméticas e os coeficientes usam BigInt.
 * Inclui: Sonda r=8 em Z_N[√2], Escada de Órbitas Ortogonais R_D (anti-Carmichael),
 * extração direta de fatores via MDC no defeito da órbita, provas determinísticas
 * polinomiais (Ciclotômico Φ_r com cota de Lenstra + Pares Recíprocos, AKS e Sinais)
 * e fatiamento paralelo (preparePolynomialJob / runPolynomialShard).
 */
const TARGET8 = [
  [1n, 0n], [-1n, 1n], [1n, -1n], [-1n, 0n],
  [-1n, 0n], [1n, -1n], [-1n, 1n], [1n, 0n],
];

function coerceInteger(n) {
  if (typeof n === "bigint") return n;
  if (typeof n === "number" && Number.isSafeInteger(n)) return BigInt(n);
  if (typeof n === "string" && /^[+-]?\d+$/.test(n.trim())) return BigInt(n.trim());
  throw new TypeError("Informe N como BigInt, inteiro seguro ou string decimal inteira.");
}

function mod(x, n) {
  const value = x % n;
  return value < 0n ? value + n : value;
}

function gcd(a, b) {
  while (b !== 0n) [a, b] = [b, a % b];
  return a < 0n ? -a : a;
}

function extractDefectFactor(n, candidates) {
  for (const cand of candidates) {
    const rem = mod(cand, n);
    if (rem === 0n) continue;
    const g = gcd(rem, n);
    if (g > 1n && g < n) return String(g);
  }
  return null;
}

function isIntSquare(m) {
  const r = Math.floor(Math.sqrt(m));
  return r * r === m;
}

function jacobiSymbol(aSigned, nOdd) {
  let a = mod(aSigned, nOdd);
  let n = nOdd;
  let result = 1;
  while (a !== 0n) {
    while ((a & 1n) === 0n) {
      a >>= 1n;
      const nMod8 = Number(n & 7n);
      if (nMod8 === 3 || nMod8 === 5) result = -result;
    }
    const tmp = a;
    a = n;
    n = tmp;
    if ((a & 3n) === 3n && (n & 3n) === 3n) result = -result;
    a %= n;
  }
  return n === 1n ? result : 0;
}

export function observeR8(nInput) {
  const n = coerceInteger(nInput);
  if (n < 3n || n % 2n === 0n) {
    return {
      status: "outside",
      reason: "dominio_r8",
      residual: [],
      r: 8,
      details: "O observador r=8 aceita N ímpar a partir de 3.",
    };
  }
  const k = (n - 1n) / 2n;
  let a = 1n, b = 0n;
  for (const bit of k.toString(2)) {
    [a, b] = [(a * a + 2n * b * b) % n, (2n * a * b) % n];
    if (bit === "1") [a, b] = [(2n * a + 2n * b) % n, (a + 2n * b) % n];
  }
  const kMod8 = Number(k % 8n);
  const [h0, h1] = TARGET8[kMod8];
  const u = mod(a - h0, n), v = mod(b - h1, n);
  const silent = u === 0n && v === 0n;
  const orbit = {
    kMod8,
    actual: [String(mod(a, n)), String(mod(b, n))],
    target: [String(mod(h0, n)), String(mod(h1, n))],
  };
  if (silent) {
    return {
      status: "inconclusive",
      reason: "silencio_r8",
      residual: ["0", "0"],
      r: 8,
      orbit,
      details: "O resíduo (0, 0) deixa a primalidade em aberto.",
    };
  }
  const normVal = a * a - 2n * b * b;
  const factor = extractDefectFactor(n, [u, v, normVal - 1n, normVal + 1n]);
  return {
    status: "composite",
    reason: "residuo_r8",
    residual: [String(u), String(v)],
    r: 8,
    orbit,
    ...(factor ? { factor } : {}),
    details: factor
      ? `O resíduo (${u}, ${v}) em r=8 prova que N é composto e o MDC revelou o fator ${factor}.`
      : `O resíduo (${u}, ${v}) em r=8 prova que N é composto.`,
  };
}

/**
 * Escada de Órbitas Ortogonais Anti-Carmichael:
 * Combina o anel r = 8 em Z_N[√2] com um anel quadrático ortogonal R_D = Z_N[X]/(X^2 - X + Q)
 * escolhido pela sequência de Selfridge tal que o símbolo de Jacobi (D/N) = -1,
 * verificando a simetria conjugada de Frobenius X^N ≡ 1 - X (mod R_D, N) e extraindo
 * fatores não triviais diretamente do defeito via MDC.
 */
export function observeOrbits(nInput) {
  const n = coerceInteger(nInput);
  const r8 = observeR8(n);
  if (r8.status === "outside") return { ...r8, r8, rd: null };
  if (r8.status === "composite") return { ...r8, r8, rd: null };

  const root = isqrt(n);
  if (root * root === n) {
    return {
      status: "composite",
      reason: "potencia_perfeita_orbita",
      factor: String(root),
      r: 8,
      residual: ["0", "0"],
      details: `N é quadrado perfeito (${root}²), detectado na camada de órbitas.`,
      r8,
      rd: { status: "composite", kind: "square", factor: String(root) },
    };
  }

  let m = 5, D = 5, Q = -1;
  while (true) {
    if (!isIntSquare(m)) {
      D = m % 4 === 1 ? m : -m;
      Q = (1 - D) / 4;
      const absD = BigInt(Math.abs(D));
      const absQ = BigInt(Math.abs(Q));
      const gd = gcd(absD, n);
      if (gd > 1n && gd < n) {
        return {
          status: "composite",
          reason: "divisor_orbita_d",
          factor: String(gd),
          d: D,
          q: Q,
          r: 8,
          residual: [String(absD), "0"],
          details: `O discriminante D = ${D} da órbita ortogonal compartilhou o fator ${gd} com N.`,
          r8,
          rd: { status: "composite", d: D, q: Q, factor: String(gd) },
        };
      }
      const gq = absQ > 0n ? gcd(absQ, n) : 1n;
      if (gq > 1n && gq < n) {
        return {
          status: "composite",
          reason: "divisor_orbita_d",
          factor: String(gq),
          d: D,
          q: Q,
          r: 8,
          residual: ["0", String(absQ)],
          details: `O parâmetro Q = ${Q} da órbita ortogonal compartilhou o fator ${gq} com N.`,
          r8,
          rd: { status: "composite", d: D, q: Q, factor: String(gq) },
        };
      }
      if (gd === 1n && gq === 1n && jacobiSymbol(BigInt(D), n) === -1) break;
    }
    m += 2;
  }

  const Qb = BigInt(Q);
  const bits = n.toString(2);
  let c0 = 0n, c1 = 1n; // base X = 0 + 1*X mod (X^2 - X + Q)
  for (let i = 1; i < bits.length; i++) {
    const nc0 = mod(c0 * c0 - Qb * c1 * c1, n);
    const nc1 = mod(2n * c0 * c1 + c1 * c1, n);
    c0 = nc0;
    c1 = nc1;
    if (bits[i] === "1") {
      const mc0 = mod(-Qb * c1, n);
      const mc1 = mod(c0 + c1, n);
      c0 = mc0;
      c1 = mc1;
    }
  }

  const target1 = n - 1n;
  const uD = mod(c0 - 1n, n);
  const vD = mod(c1 + 1n, n);
  const silent = uD === 0n && vD === 0n;
  if (silent) {
    return {
      status: "inconclusive",
      reason: "silencio_orbitas",
      d: D,
      q: Q,
      r: 8,
      residual: ["0", "0"],
      details: `Ressonância completa nas duas órbitas ortogonais (r=8 e R_D com D=${D}).`,
      r8,
      rd: {
        status: "inconclusive",
        d: D,
        q: Q,
        actual: [String(c0), String(c1)],
        target: ["1", String(target1)],
        residual: ["0", "0"],
      },
    };
  }

  const factor = extractDefectFactor(n, [uD, vD, c0, c1 - target1]);
  return {
    status: "composite",
    reason: "residuo_orbita_d",
    d: D,
    q: Q,
    r: 8,
    residual: [String(uD), String(vD)],
    ...(factor ? { factor } : {}),
    details: factor
      ? `Silêncio em r=8 quebrado pela órbita ortogonal R_D (D=${D}): resíduo (${uD}, ${vD}) revelou o fator ${factor}.`
      : `Silêncio em r=8 quebrado pela órbita ortogonal R_D (D=${D}): desvio (${uD}, ${vD}) em X^N ≢ 1 − X prova que N é composto.`,
    r8,
    rd: {
      status: "composite",
      d: D,
      q: Q,
      actual: [String(c0), String(c1)],
      target: ["1", String(target1)],
      residual: [String(uD), String(vD)],
      ...(factor ? { factor } : {}),
    },
  };
}

function inverse(a, n) {
  let u = n, v = a, x = 0n, y = 1n;
  while (v !== 0n) {
    const q = u / v;
    [u, v] = [v, u - q * v];
    [x, y] = [y, x - q * y];
  }
  if (u !== 1n) throw new Error("Não há inverso modular para esta constante.");
  return mod(x, n);
}

function modPow(base, exp, n) {
  let result = 1n;
  while (exp > 0n) {
    if ((exp & 1n) !== 0n) result = (result * base) % n;
    exp >>= 1n;
    if (exp > 0n) base = (base * base) % n;
  }
  return result;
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

function isSmallPrime(r) {
  if (r < 2) return false;
  if (r === 2) return true;
  if (r % 2 === 0) return false;
  for (let d = 3; d * d <= r; d += 2) {
    if (r % d === 0) return false;
  }
  return true;
}

function orderModR(n, r) {
  const modR = BigInt(r);
  const step = Number(n % modR);
  let cur = 1;
  for (let k = 1; k < r; k++) {
    cur = (cur * step) % r;
    if (cur === 1) return k;
  }
  return 0;
}

function perfectPower(n, progress) {
  const bits = n.toString(2).length;
  const max = bits - 1;
  progress({ stage: "Buscando potências perfeitas", done: 0, total: max });
  const composite = new Uint8Array(max + 1);
  for (let e = 2; e <= max; e++) {
    if (composite[e]) continue;
    progress({ stage: "Buscando potências perfeitas", done: e, total: max });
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

function safeIndex(value) {
  if (!Number.isSafeInteger(value) || value < 0)
    throw new RangeError("Este cálculo excede os índices inteiros exatos do navegador.");
  return value;
}

function validOrder(n, r, threshold) {
  const modulus = BigInt(r);
  if (gcd(n, modulus) !== 1n) return false;
  const step = n % modulus;
  if (r <= 94906265) {
    const smallStep = Number(step);
    let residue = 1;
    for (let j = 0; j < threshold; j++) {
      residue = (residue * smallStep) % r;
      if (residue === 1) return false;
    }
  } else {
    let residue = 1n;
    for (let j = 0; j < threshold; j++) {
      residue = (residue * step) % modulus;
      if (residue === 1n) return false;
    }
  }
  return true;
}

function chooseModulus(n, threshold, even, progress) {
  let r = safeIndex(even ? 2 * (threshold + 1) : threshold + 2);
  while (true) {
    progress({ stage: "Buscando o módulo cíclico", done: r });
    if (validOrder(n, r, threshold)) return r;
    r = safeIndex(r + (even ? 2 : 1));
  }
}

function chooseReferencePrimeModulus(n, threshold, progress) {
  let r = safeIndex(Math.max(3, threshold + 2));
  if (r % 2 === 0 && r > 2) r++;
  while (true) {
    progress({ stage: "Buscando o anel ciclotômico ótimo", done: r });
    if (isSmallPrime(r) && validOrder(n, r, threshold)) return r;
    r = safeIndex(r + (r === 2 ? 1 : 2));
  }
}

function totient(r) {
  let remaining = r, phi = r;
  for (let p = 2; p <= remaining / p; p = p === 2 ? 3 : p + 2) {
    if (remaining % p !== 0) continue;
    phi -= phi / p;
    while (remaining % p === 0) remaining /= p;
  }
  return remaining > 1 ? phi - phi / remaining : phi;
}

// Verifica exatamente em BigInt se binom(t1 + c - 1, t1 - 1) > N^(aBox + bBox).
function satisfiesLenstraExact(n, nLog2, t1List, c) {
  const cBig = BigInt(c);
  for (const t1 of t1List) {
    const aBox = Math.floor(Math.sqrt(t1));
    const bBox = Math.floor(t1 / (aBox + 1));
    const exp = aBox + bBox;
    // Pré-filtro logarítmico rápido com folga conservadora antes de exatidão em BigInt
    let approxLog2 = 0;
    for (let j = 1; j <= t1 - 1; j++) {
      approxLog2 += Math.log2((c + j) / j);
    }
    if (approxLog2 < exp * nLog2 - 2.0) return false;

    let binom = 1n;
    const target = n ** BigInt(exp);
    for (let j = 1; j <= t1 - 1; j++) {
      binom = (binom * (cBig + BigInt(j))) / BigInt(j);
      if (binom > target) break;
    }
    if (binom <= target) return false;
  }
  return true;
}

function chooseCyclotomicParameters(n, L, progress) {
  const L2 = safeIndex(L * L);
  const rRef = chooseReferencePrimeModulus(n, L2, progress);
  const nLog2 = Math.log2(Number(n > (1n << 500n) ? (n >> BigInt(n.toString(2).length - 500)) : n)) +
    Math.max(0, n.toString(2).length - 500);
  const maxCheck = Math.min(rRef, 257);

  let best = null;
  const maxFloat = BigInt(Number.MAX_SAFE_INTEGER);
  const nMinusOneSq = (n - 1n) ** 2n;

  const tryCandidate = (r) => {
    if (BigInt(r) >= n) {
      best = { r, order: 1, ell: 0, exhaust: true, cost: 0 };
      return true;
    }
    if (gcd(n, BigInt(r)) !== 1n) {
      best = { r, order: 1, ell: 0, factorCandidate: r, cost: 0 };
      return true;
    }
    const t = orderModR(n, r);
    if (t < 2) return false;
    const t1List = [];
    for (let t1 = t; t1 <= r - 1; t1 += t) {
      if ((r - 1) % t1 === 0) t1List.push(t1);
    }
    if (t1List.length === 0) return false;
    const maxC = 40000;
    if (!satisfiesLenstraExact(n, nLog2, t1List, maxC)) return false;

    let lo = 2, hi = maxC;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (satisfiesLenstraExact(n, nLog2, t1List, mid)) hi = mid;
      else lo = mid + 1;
    }
    const ell = lo - 1;
    const basesEst = Math.ceil(ell / 2);
    const fastFloat = r <= 512 && BigInt(r) * nMinusOneSq <= maxFloat;
    const perBaseCost = fastFloat ? r * r : r * 20;
    const cost = perBaseCost * Math.max(1, basesEst);
    if (!best || cost < best.cost) {
      best = { r, order: t, ell, cost };
    }
    return false;
  };

  for (let r = 3; r <= maxCheck; r += r === 2 ? 1 : 2) {
    if (!isSmallPrime(r)) continue;
    progress({ stage: "Otimizando anel ciclotômico Φᵣ", done: r, total: maxCheck });
    if (tryCandidate(r)) break;
  }
  if (!best || (!best.exhaust && !best.factorCandidate && rRef > maxCheck)) {
    if (rRef > maxCheck) tryCandidate(rRef);
  }
  if (!best) {
    const phi = rRef - 1;
    const ell = safeIndex(Number(isqrt(BigInt(phi) * BigInt(L2))));
    return { r: rRef, order: orderModR(n, rRef), ell };
  }
  return best;
}

function squareCyclicSafe(coef, n) {
  const r = coef.length;
  const modulus = Number(n);
  const c = new Float64Array(r);
  for (let i = 0; i < r; i++) c[i] = Number(coef[i]);
  const out = new Float64Array(r);
  for (let i = 0; i < r; i++) {
    const ci = c[i];
    if (ci === 0) continue;
    out[(2 * i) % r] += ci * ci;
    const twoCi = 2 * ci;
    for (let j = i + 1; j < r; j++) {
      out[(i + j) % r] += twoCi * c[j];
    }
  }
  const result = new Array(r);
  for (let i = 0; i < r; i++) result[i] = BigInt(out[i] % modulus);
  return result;
}

function squareCyclic(coef, n, width) {
  const r = coef.length;
  const digits = new Array(r);
  for (let j = 0; j < r; j++) digits[r - j - 1] = coef[j].toString(16).padStart(width, "0");
  const packed = BigInt("0x" + digits.join(""));
  const span = r * width;
  const product = (packed * packed).toString(16).padStart(2 * span, "0");
  const result = new Array(r);
  for (let j = 0, end = 2 * span; j < r; j++, end -= width) {
    const low = BigInt("0x" + product.slice(end - width, end));
    const high = BigInt("0x" + product.slice(end - span - width, end - span));
    result[j] = (low + high) % n;
  }
  return result;
}

function witness(n, r, a, bits, width, useSafeFloat, cyclotomic, onBit) {
  let coef = new Array(r).fill(0n);
  coef[0] = a;
  coef[1] = 1n;
  for (let i = 1; i < bits.length; i++) {
    coef = useSafeFloat ? squareCyclicSafe(coef, n) : squareCyclic(coef, n, width);
    if (bits[i] === "1") {
      let previous = coef[r - 1];
      for (let j = 0; j < r; j++) {
        const value = coef[j];
        coef[j] = (a * value + previous) % n;
        previous = value;
      }
    }
    if ((i & 7) === 0) onBit(i);
  }
  const shift = Number(n % BigInt(r));
  coef[0] = mod(coef[0] - a, n);
  coef[shift] = mod(coef[shift] - 1n, n);

  if (cyclotomic) {
    const top = coef[r - 1];
    const defects = [];
    let firstCell = -1;
    let firstRes = "";
    for (let j = 0; j < r - 1; j++) {
      const diff = mod(coef[j] - top, n);
      if (diff !== 0n) {
        if (firstCell < 0) {
          firstCell = j;
          firstRes = diff.toString();
        }
        if (defects.length < 16) defects.push(diff);
      }
    }
    if (firstCell >= 0) {
      const factor = extractDefectFactor(n, defects);
      return { cell: firstCell, residue: firstRes, ...(factor ? { factor } : {}) };
    }
    return null;
  }

  const defects = [];
  let firstCell = -1;
  let firstRes = "";
  for (let j = 0; j < r; j++) {
    if (coef[j] !== 0n) {
      if (firstCell < 0) {
        firstCell = j;
        firstRes = coef[j].toString();
      }
      if (defects.length < 16) defects.push(coef[j]);
    }
  }
  if (firstCell >= 0) {
    const factor = extractDefectFactor(n, defects);
    return { cell: firstCell, residue: firstRes, ...(factor ? { factor } : {}) };
  }
  return null;
}

function reciprocalPlan(n, r, ell, progress) {
  const known = new Set([0n]);
  const bases = [];
  for (let a = 2; a <= ell + 1; a++) {
    const base = BigInt(a);
    if (known.has(base)) continue;
    progress({ stage: "Conferindo bases recíprocas", done: Math.min(known.size - 1, ell), total: ell });
    const partner = inverse(base, n);
    let product = (base * base - 1n) % n;
    for (let j = 0; j < bases.length; j++) {
      product = (product * ((base * bases[j] - 1n) % n)) % n;
    }
    if (gcd(product, n) !== 1n) {
      for (let j = 0; j <= bases.length; j++) {
        const b = j === bases.length ? base : bases[j];
        const divisor = gcd(base * b - 1n, n);
        if (divisor > 1n && divisor < n)
          return {
            early: {
              status: "composite",
              reason: "colisao_reciproca",
              details: `O MDC de ${base} × ${b} − 1 com N revelou o fator ${divisor}.`,
              r,
              bases: 0,
              factor: String(divisor),
              ell,
            },
          };
      }
    }
    const residue = modPow(base, n - 1n, n);
    if (residue !== 1n) {
      const factor = extractDefectFactor(n, [residue - 1n]);
      return {
        early: {
          status: "composite",
          reason: "fermat",
          details: factor
            ? `Na base ${a}, a^(N−1) deixou resto ${residue} e o MDC revelou o fator ${factor}.`
            : `Na base ${a}, a potência a^(N−1) deixou resto ${residue} módulo N.`,
          r,
          bases: 0,
          a,
          residue: String(residue),
          ...(factor ? { factor } : {}),
          ell,
        },
      };
    }
    bases.push(base);
    known.add(base);
    known.add(partner);
    if (known.size >= ell + 1) break;
  }
  if (known.size < ell + 1) throw new Error("Cobertura de constantes insuficiente para a decisão.");
  return { bases, covered: known.size };
}

/**
 * Prepara especificação determinística completa de prova polinomial para execução direta
 * ou distribuída entre múltiplos Web Workers (preparePolynomialJob + runPolynomialShard).
 */
export function preparePolynomialJob(nInput, method, progress = () => {}) {
  const n = coerceInteger(nInput);
  if (method === "rapido" || method === "grh") {
    throw new Error(
      `O método '${method}' não é uma prova polinomial em engine.mjs: use fastDecide(n) ou grhDecide(n) de './fast.mjs'. Métodos válidos aqui: 'ciclotomico', 'reciprocos', 'aks', 'sinais'.`
    );
  }
  if (!["ciclotomico", "reciprocos", "aks", "sinais"].includes(method)) {
    throw new Error(
      `Método '${method}' desconhecido. Use 'ciclotomico', 'reciprocos', 'aks' ou 'sinais' (ou fastDecide/grhDecide em './fast.mjs').`
    );
  }
  if (n < 2n) {
    return {
      immediate: {
        status: "outside",
        reason: "menor_que_dois",
        details: "A primalidade está definida para os inteiros a partir de 2.",
        bases: 0,
      },
    };
  }
  if (n % 2n === 0n) {
    if (n === 2n) return { immediate: { status: "prime", reason: "dois", details: "2 é primo.", bases: 0 } };
    return { immediate: { status: "composite", reason: "divisor", details: "N é par e maior que 2.", bases: 0, factor: "2" } };
  }
  const power = perfectPower(n, progress);
  if (power !== null) {
    const [base, exponent] = power;
    return {
      immediate: {
        status: "composite",
        reason: "potencia_perfeita",
        details: `N é igual a ${base}^${exponent}.`,
        bases: 0,
        factor: String(base),
        exponent,
      },
    };
  }

  const bits = n.toString(2);
  const L = (n - 1n).toString(2).length;
  const L2 = safeIndex(L * L);
  const cyclotomic = method === "ciclotomico";
  const evenRing = method === "sinais";

  let r, phi, ell, order = null;
  if (cyclotomic) {
    const params = chooseCyclotomicParameters(n, L, progress);
    r = params.r;
    order = params.order;
    ell = params.ell;
    phi = r - 1;
  } else {
    r = chooseModulus(n, L2, evenRing, progress);
    phi = totient(r);
    ell = safeIndex(Number(isqrt(BigInt(phi) * BigInt(L2))));
  }

  const trialLimit = cyclotomic ? Math.max(r, ell + 1) : r;
  const last = n - 1n < BigInt(trialLimit) ? Number(n - 1n) : trialLimit;
  for (let a = 2; a <= last; a++) {
    progress({ stage: "Verificando divisores", done: a, total: last });
    const d = gcd(n, BigInt(a));
    if (d > 1n && d < n) {
      return {
        immediate: {
          status: "composite",
          reason: "divisor",
          details: `MDC(N, ${a}) = ${d}.`,
          r,
          bases: 0,
          factor: String(d),
        },
      };
    }
  }
  if (n <= BigInt(trialLimit)) {
    return {
      immediate: {
        status: "prime",
        reason: "divisores_esgotados",
        details: `N ≤ ${trialLimit} e todos os candidatos de 2 a N−1 foram eliminados.`,
        r,
        bases: 0,
      },
    };
  }

  let plan = null;
  let covered = null;
  let total = evenRing ? Math.ceil(ell / 2) : ell;
  if (method === "reciprocos" || cyclotomic) {
    const prepared = reciprocalPlan(n, r, ell, progress);
    if (prepared.early) return { immediate: prepared.early };
    plan = prepared.bases;
    covered = prepared.covered;
    total = plan.length;
  }

  const maxProduct = BigInt(r) * (n - 1n) ** 2n;
  const width = maxProduct.toString(16).length;
  const useSafeFloat = r <= 512 && maxProduct <= BigInt(Number.MAX_SAFE_INTEGER);

  return {
    spec: {
      n,
      method,
      cyclotomic,
      evenRing,
      bits,
      r,
      ringDegree: cyclotomic ? r - 1 : r,
      order,
      ell,
      plan,
      covered,
      total,
      width,
      useSafeFloat,
    },
  };
}

export function runPolynomialShard(spec, startIdx = 0, endIdx = spec.total, progress = () => {}) {
  const { n, cyclotomic, bits, r, plan, total, width, useSafeFloat } = spec;
  const from = Math.max(0, startIdx);
  const to = Math.min(total, endIdx);
  for (let i = from; i < to; i++) {
    const a = plan ? plan[i] : BigInt(i + 1);
    const showBits = done => {
      if (bits.length >= 32) {
        progress({
          stage: `Testando congruências ${cyclotomic ? "ciclotômicas" : "polinomiais"} · base ${i + 1} de ${total} · etapas concluídas`,
          done,
          total: bits.length - 1,
        });
      }
    };
    const w = witness(n, r, a, bits, width, useSafeFloat, cyclotomic, showBits);
    progress({ stage: "Testando congruências polinomiais", done: i - from + 1, total: to - from, globalBase: i + 1 });
    if (w) {
      const ringName = cyclotomic ? `Φ_${r} (grau ${r - 1})` : `r=${r}`;
      return {
        defect: {
          status: "composite",
          reason: "defeito_polinomial",
          details: w.factor
            ? `A base ${a} produziu resíduo ${w.residue} na célula ${w.cell} (${ringName}) e o MDC revelou o fator ${w.factor}.`
            : `A base ${a} produziu o resíduo ${w.residue} na célula ${w.cell} em ${ringName}.`,
          r,
          ringDegree: cyclotomic ? r - 1 : r,
          bases: i + 1,
          a: Number(a),
          ...w,
          ell: spec.ell,
        },
      };
    }
  }
  return { completed: to - from };
}

export function formatPolynomialPrimeResult(spec, workers = 1) {
  const { method, cyclotomic, evenRing, r, ringDegree, order, total, covered, ell } = spec;
  const parallelTag = workers > 1 ? ` · em ${workers} núcleos` : "";
  if (cyclotomic) {
    return {
      status: "prime",
      reason: "congruencias_ciclotomicas",
      details: `${total} bases recíprocas certificaram ${covered} constantes no anel ciclotômico Φ_${r} (grau ${ringDegree}, ord_${r}(N)=${order}${parallelTag}).`,
      r,
      ringDegree,
      order,
      bases: total,
      covered,
      ell,
      workers,
    };
  }
  if (method === "reciprocos") {
    return {
      status: "prime",
      reason: "congruencias_reciprocas",
      details: `${total} bases verificadas certificaram ${covered} constantes distintas em r=${r}${parallelTag}.`,
      r,
      bases: total,
      covered,
      ell,
      workers,
    };
  }
  if (evenRing) {
    return {
      status: "prime",
      reason: "congruencias_aks_simetricas",
      details: `${total} bases positivas passaram em r=${r}. A simetria também certificou suas ${total} negativas${parallelTag}.`,
      r,
      bases: total,
      ell,
      workers,
    };
  }
  return {
    status: "prime",
    reason: "congruencias_aks",
    details: `Todas as ${ell} congruências do AKS passaram no anel de ${r} células${parallelTag}.`,
    r,
    bases: total,
    ell,
    workers,
  };
}

export function decide(n, method, progress = () => {}) {
  const prep = preparePolynomialJob(n, method, progress);
  if (prep.immediate) return prep.immediate;
  const { spec } = prep;
  progress({ stage: "Testando congruências polinomiais", done: 0, total: spec.total });
  const run = runPolynomialShard(spec, 0, spec.total, progress);
  if (run.defect) return run.defect;
  return formatPolynomialPrimeResult(spec, 1);
}
