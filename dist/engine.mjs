/** Motor local exato. As entradas aritméticas e os coeficientes usam BigInt.
 * Os índices dos vetores são Number com verificações de representabilidade.
 * decide() é síncrono para execução em Web Worker; a política r8 fica a cargo
 * do chamador. Nenhuma função converte um resíduo zero de r8 em primalidade.
 */
const TARGET8 = [
  [1n, 0n], [-1n, 1n], [1n, -1n], [-1n, 0n],
  [-1n, 0n], [1n, -1n], [-1n, 1n], [1n, 0n],
];

function requireInteger(n) {
  if (typeof n !== "bigint") throw new TypeError("Informe N como um inteiro BigInt.");
}

function mod(x, n) {
  const value = x % n;
  return value < 0n ? value + n : value;
}

export function observeR8(n) {
  requireInteger(n);
  if (n < 3n || n % 2n === 0n) {
    return {status: "outside", reason: "dominio_r8", residual: [], r: 8,
      details: "O observador r=8 aceita N ímpar a partir de 3."};
  }
  const k = (n - 1n) / 2n;
  let a = 1n, b = 0n;
  for (const bit of k.toString(2)) {
    [a, b] = [(a*a + 2n*b*b) % n, (2n*a*b) % n];
    if (bit === "1") [a, b] = [(2n*a + 2n*b) % n, (a + 2n*b) % n];
  }
  const [h0, h1] = TARGET8[Number(k % 8n)];
  const u = mod(a - h0, n), v = mod(b - h1, n);
  const silent = u === 0n && v === 0n;
  return {status: silent ? "inconclusive" : "composite",
    reason: silent ? "silencio_r8" : "residuo_r8", residual: [String(u), String(v)], r: 8,
    details: silent ? "O resíduo (0, 0) deixa a primalidade em aberto." :
      `O resíduo (${u}, ${v}) em r=8 prova que N é composto.`};
}

function gcd(a, b) {
  while (b !== 0n) [a, b] = [b, a % b];
  return a;
}

function inverse(a, n) {
  let u = n, v = a, x = 0n, y = 1n;
  while (v !== 0n) {
    const q = u / v;
    [u, v] = [v, u - q*v];
    [x, y] = [y, x - q*y];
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
  let x = 1n << BigInt(Math.ceil(n.toString(2).length/2));
  while (true) {
    const y = (x + n / x) >> 1n;
    if (y >= x) return x;
    x = y;
  }
}

function perfectPower(n, progress) {
  const bits = n.toString(2).length;
  const max = bits - 1;
  progress({stage: "Buscando potências perfeitas", done: 0, total: max});
  const composite = new Uint8Array(max + 1);
  for (let e = 2; e <= max; e++) {
    if (composite[e]) continue;
    progress({stage: "Buscando potências perfeitas", done: e, total: max});
    for (let m = e*e; m <= max; m += e) composite[m] = 1;
    if (e === 2) {
      const root = isqrt(n);
      if (root*root === n) return [root, e];
      continue;
    }
    let lo = 2n, hi = 1n << BigInt(Math.ceil(bits/e));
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
  // Number é exato para produtos inteiros inferiores a 2^53. Acima dessa
  // faixa a recorrência usa BigInt, inclusive na busca da ordem.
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
  // ord_r(N) <= phi(r) <= r-1; para r par phi(r) <= r/2.
  let r = safeIndex(even ? 2*(threshold + 1) : threshold + 2);
  while (true) {
    progress({stage: "Buscando o módulo cíclico", done: r});
    if (validOrder(n, r, threshold)) return r;
    r = safeIndex(r + (even ? 2 : 1));
  }
}

function totient(r) {
  let remaining = r, phi = r;
  for (let p = 2; p <= remaining/p; p = p === 2 ? 3 : p + 2) {
    if (remaining % p !== 0) continue;
    phi -= phi/p;
    while (remaining % p === 0) remaining /= p;
  }
  return remaining > 1 ? phi - phi/remaining : phi;
}

function squareCyclicSafe(coef, n) {
  // Quando r(n−1)^2 <= 2^53−1, toda soma parcial de produtos cabe com
  // exatidão inteira em IEEE-754 sem empacotamento hexadecimal.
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
  // Kronecker em base B=16^width > r(n−1)^2. Cada dígito do quadrado
  // guarda uma soma de produtos sem transporte ao dígito vizinho.
  const r = coef.length;
  const digits = new Array(r);
  for (let j = 0; j < r; j++) digits[r - j - 1] = coef[j].toString(16).padStart(width, "0");
  const packed = BigInt("0x" + digits.join(""));
  const span = r*width;
  const product = (packed*packed).toString(16).padStart(2*span, "0");
  const result = new Array(r);
  for (let j = 0, end = 2*span; j < r; j++, end -= width) {
    const low = BigInt("0x" + product.slice(end - width, end));
    const high = BigInt("0x" + product.slice(end - span - width, end - span));
    result[j] = (low + high) % n;
  }
  return result;
}

function witness(n, r, a, bits, width, useSafeFloat, onBit) {
  let coef = new Array(r).fill(0n);
  coef[0] = a; coef[1] = 1n;
  for (let i = 1; i < bits.length; i++) {
    coef = useSafeFloat ? squareCyclicSafe(coef, n) : squareCyclic(coef, n, width);
    if (bits[i] === "1") {
      let previous = coef[r - 1];
      for (let j = 0; j < r; j++) {
        const value = coef[j];
        coef[j] = (a*value + previous) % n;
        previous = value;
      }
    }
    if ((i & 7) === 0) onBit(i);
  }
  const shift = Number(n % BigInt(r));
  coef[0] = mod(coef[0] - a, n);
  coef[shift] = mod(coef[shift] - 1n, n);
  for (let j = 0; j < r; j++) {
    if (coef[j] !== 0n) return {cell: j, residue: coef[j].toString()};
  }
  return null;
}

function reciprocalPlan(n, r, ell, progress) {
  const known = new Set([0n]);
  const bases = [];
  for (let a = 2; a <= ell + 1; a++) {
    const base = BigInt(a);
    if (known.has(base)) continue;
    progress({stage: "Conferindo bases recíprocas", done: Math.min(known.size-1, ell), total: ell});
    const partner = inverse(base, n);
    // Acumula o produto módulo N para executar um único MDC por candidata;
    // só varre individualmente se algum fator comum com N for detectado.
    let product = (base*base - 1n) % n;
    for (let j = 0; j < bases.length; j++) {
      product = (product * ((base*bases[j] - 1n) % n)) % n;
    }
    if (gcd(product, n) !== 1n) {
      for (let j = 0; j <= bases.length; j++) {
        const b = j === bases.length ? base : bases[j];
        const divisor = gcd(base*b - 1n, n);
        if (divisor > 1n && divisor < n)
          return {early: {status: "composite", reason: "colisao_reciproca",
            details: `O MDC de ${base} × ${b} − 1 com N revelou o fator ${divisor}.`,
            r, bases: 0, factor: String(divisor), ell}};
      }
    }
    const residue = modPow(base, n - 1n, n);
    if (residue !== 1n)
      return {early: {status: "composite", reason: "fermat",
        details: `Na base ${a}, a potência a^(N−1) deixou resto ${residue} módulo N.`,
        r, bases: 0, a, residue: String(residue), ell}};
    bases.push(base);
    known.add(base);
    known.add(partner);
    if (known.size >= ell + 1) break;
  }
  if (known.size < ell + 1) throw new Error("Cobertura de constantes insuficiente para a decisão.");
  return {bases, covered: known.size};
}

export function decide(n, method, progress = () => {}) {
  requireInteger(n);
  if (!["reciprocos", "aks", "sinais"].includes(method)) throw new Error("Método desconhecido.");
  if (n < 2n) return {status: "outside", reason: "menor_que_dois",
    details: "A primalidade está definida para os inteiros a partir de 2.", bases: 0};
  if (n % 2n === 0n) {
    if (n === 2n) return {status: "prime", reason: "dois", details: "2 é primo.", bases: 0};
    return {status: "composite", reason: "divisor", details: "N é par e maior que 2.",
      bases: 0, factor: "2"};
  }
  const power = perfectPower(n, progress);
  if (power !== null) {
    const [base, exponent] = power;
    return {status: "composite", reason: "potencia_perfeita", details: `N é igual a ${base}^${exponent}.`,
      bases: 0, factor: String(base), exponent};
  }
  const evenRing = method === "sinais";
  const bits = n.toString(2);
  const L = (n - 1n).toString(2).length;
  const L2 = safeIndex(L*L);
  const r = chooseModulus(n, L2, evenRing, progress);
  const last = n - 1n < BigInt(r) ? Number(n - 1n) : r;
  for (let a = 2; a <= last; a++) {
    progress({stage: "Verificando divisores", done: a, total: last});
    const d = gcd(n, BigInt(a));
    if (d > 1n && d < n)
      return {status: "composite", reason: "divisor", details: `MDC(N, ${a}) = ${d}.`,
        r, bases: 0, factor: String(d)};
  }
  if (n <= BigInt(r))
    return {status: "prime", reason: "divisores_esgotados",
      details: `N ≤ r e todos os candidatos de 2 a N−1 foram eliminados.`, r, bases: 0};
  const phi = totient(r);
  const ell = safeIndex(Number(isqrt(BigInt(phi) * BigInt(L2))));
  let plan = null, covered = null;
  let total = evenRing ? Math.ceil(ell/2) : ell;
  if (method === "reciprocos") {
    const prepared = reciprocalPlan(n, r, ell, progress);
    if (prepared.early) return prepared.early;
    plan = prepared.bases;
    covered = prepared.covered;
    total = plan.length;
  }
  const maxProduct = BigInt(r) * (n - 1n)**2n;
  const width = maxProduct.toString(16).length;
  const useSafeFloat = r <= 512 && maxProduct <= BigInt(Number.MAX_SAFE_INTEGER);
  progress({stage: "Testando congruências polinomiais", done: 0, total});
  for (let i = 0; i < total; i++) {
    const a = plan ? plan[i] : BigInt(i + 1);
    const showBits = done => {
      if (bits.length >= 32) progress({
        stage: `Testando congruências polinomiais · base ${i + 1} de ${total} · etapas concluídas`,
        done, total: bits.length - 1,
      });
    };
    const w = witness(n, r, a, bits, width, useSafeFloat, showBits);
    progress({stage: "Testando congruências polinomiais", done: i + 1, total});
    if (w) return {status: "composite", reason: "defeito_polinomial",
      details: `A base ${a} produziu o resíduo ${w.residue} na célula ${w.cell} em r=${r}.`,
      r, bases: i + 1, a: Number(a), ...w, ell};
  }
  if (method === "reciprocos")
    return {status: "prime", reason: "congruencias_reciprocas",
      details: `${total} bases verificadas certificaram ${covered} constantes distintas em r=${r}.`,
      r, bases: total, covered, ell};
  if (evenRing)
    return {status: "prime", reason: "congruencias_aks_simetricas",
      details: `${total} bases positivas passaram em r=${r}. A simetria também certificou suas ${total} negativas.`,
      r, bases: total, ell};
  return {status: "prime", reason: "congruencias_aks",
    details: `Todas as ${ell} congruências do AKS passaram no anel de ${r} células.`,
    r, bases: total, ell};
}
