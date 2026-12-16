// Execute a partir de qualquer diretório: node checks/math.mjs (Node 18+).
import assert from 'node:assert/strict';
import {
  decide,
  observeR8,
  observeOrbits,
  preparePolynomialJob,
  runPolynomialShard,
  formatPolynomialPrimeResult,
} from '../dist/engine.mjs';

const methods = ['ciclotomico', 'aks', 'sinais', 'reciprocos'];
let decisions = 0;
let observerChecks = 0;

function byTrialDivision(n) {
  if (n < 2n) return 'outside';
  for (let d = 2n; d * d <= n; d++) {
    if (n % d === 0n) return 'composite';
  }
  return 'prime';
}

function checkDecision(n, method, expected, progress) {
  const result = decide(n, method, progress);
  const context = `${method}, N=${n}`;
  assert.equal(result.status, expected, context);
  assert.equal(typeof result.reason, 'string', context);
  assert.ok(result.reason.length > 0, context);
  assert.equal(typeof result.details, 'string', context);
  assert.ok(result.details.length > 0, context);
  assert.ok(Number.isSafeInteger(result.bases) && result.bases >= 0, context);
  if (result.r != null) {
    assert.ok(Number.isSafeInteger(result.r) && result.r >= 2, context);
    if (method === 'sinais') assert.equal(result.r % 2, 0, context);
  }
  if (result.factor != null) {
    assert.equal(typeof result.factor, 'string', context);
    const f = BigInt(result.factor);
    assert.equal(result.status, 'composite', context);
    assert.ok(f > 1n && f < n && n % f === 0n, context);
  }
  assert.doesNotThrow(() => JSON.stringify(result), context);
  decisions++;
  return result;
}

// Não usa compressão quadrática ou empacotamento de coeficientes.
function denseR8(n) {
  function multiply(a, b) {
    const out = Array(8).fill(0n);
    for (let i = 0; i < 8; i++) {
      for (let j = 0; j < 8; j++) out[(i + j) % 8] += a[i] * b[j];
    }
    return out.map(x => x % n);
  }
  let x = [1n, 1n, 0n, 0n, 0n, 0n, 0n, 0n];
  let y = [1n, 0n, 0n, 0n, 0n, 0n, 0n, 0n];
  for (let k = n; k > 0n; k >>= 1n) {
    if (k & 1n) y = multiply(y, x);
    x = multiply(x, x);
  }
  y[0] -= 1n;
  y[Number(n % 8n)] -= 1n;
  return y.map(v => (v + n) % n);
}

for (let n = -3n; n <= 150n; n++) {
  const expected = byTrialDivision(n);
  for (const method of methods) checkDecision(n, method, expected);
}

// Equivalência em 4 shards paralelos e primos maiores no anel ciclotômico Φᵣ
for (const p of [10007n, 65537n, 1000003n]) {
  const res = checkDecision(p, 'ciclotomico', 'prime');
  assert.equal(res.reason, 'congruencias_ciclotomicas');
  assert.ok(res.r < 100, `Anel ciclotômico compacto esperado para ${p}, veio r=${res.r}`);
}
{
  const prep = preparePolynomialJob(65537n, 'ciclotomico');
  assert.ok(prep.spec && prep.spec.total > 8);
  const { spec } = prep;
  const step = Math.ceil(spec.total / 4);
  let totalTested = 0;
  for (let w = 0; w < 4; w++) {
    const start = w * step;
    const end = Math.min(spec.total, start + step);
    const out = runPolynomialShard(spec, start, end);
    assert.ok(!out.defect, 'Nenhum defeito em primo no sharding paralelo');
    totalTested += out.completed;
  }
  assert.equal(totalTested, spec.total);
  const primeObj = formatPolynomialPrimeResult(spec, 4);
  assert.equal(primeObj.status, 'prime');
  assert.equal(primeObj.workers, 4);
}

// Controles dos ciclos anteriores mais o semiprimo que alcança a etapa polinomial.
const adversaries = [15841n, 162401n, 663805468801n, 1009n * 1013n];
for (const n of adversaries) {
  const expected = byTrialDivision(n);
  assert.equal(expected, 'composite');
  for (const method of methods) {
    const result = checkDecision(n, method, expected);
    if (n === 663805468801n && method === 'reciprocos') {
      assert.equal(result.reason, 'colisao_reciproca');
      assert.equal(BigInt(result.factor), 4801n);
      assert.equal(result.bases, 0);
    }
    if (n === 1009n * 1013n) {
      if (method === 'reciprocos') {
        assert.equal(result.reason, 'fermat');
        assert.equal(result.bases, 0);
      } else if (method === 'ciclotomico') {
        assert.equal(result.reason, 'divisor');
        assert.equal(BigInt(result.factor), 1009n);
      } else {
        assert.equal(result.reason, 'defeito_polinomial');
        assert.equal(result.bases, 1);
      }
    }
  }
}

// Sensíveis a arredondamento IEEE-754. O quadrado de 2^61−1 tem 122 bits.
const mersenne61 = (1n << 61n) - 1n;
const high = [
  [(1n << 53n) + 2n, 2n],
  [(1n << 53n) + 1n, 3n],
  [(1n << 53n) + 3n, 5n],
  [mersenne61 * mersenne61, mersenne61],
  [3n ** 41n, 3n],
];
for (const [n, divisor] of high) {
  assert.ok(n > BigInt(Number.MAX_SAFE_INTEGER) && n % divisor === 0n);
  for (const method of methods) checkDecision(n, method, 'composite');
}

// Atalho de paridade em O(1) para pares gigantes nos três métodos e progresso intra-base (>= 32 bits).
for (const method of methods) {
  const hugeEven = (1n << 2048n) + 2n;
  const evenResult = checkDecision(hugeEven, method, 'composite');
  assert.equal(evenResult.factor, '2');
}
{
  const semi33 = 65537n * 65539n; // 33 bits, ambos fatores primos > r
  const events = [];
  const res = checkDecision(semi33, 'aks', 'composite', ev => events.push(ev));
  assert.equal(res.reason, 'defeito_polinomial');
  assert.ok(events.some(ev => ev.stage.includes('etapas concluídas')), 'Progresso intra-base em >= 32 bits');
}

// Prova independente conhecida do controle primo grande pelo teste de Lucas–Lehmer
// para o expoente primo 61. O observador deve ser inconclusivo para esse primo.
let lucasLehmer = 4n;
for (let i = 0; i < 59; i++) lucasLehmer = (lucasLehmer * lucasLehmer - 2n) % mersenne61;
assert.equal(lucasLehmer, 0n);

// Ordem > ceil(log2 N)^2 e número de congruências em um primo que exige polinômios.
function order(base, modulus) {
  let current = 1n;
  for (let k = 1; k < modulus; k++) {
    current = current * base % BigInt(modulus);
    if (current === 1n) return k;
  }
  return 0;
}
for (const method of methods) {
  const n = 1009n;
  const progress = [];
  const result = checkDecision(n, method, byTrialDivision(n), event => progress.push(event));
  const r = result.r;
  if (method === 'ciclotomico') {
    assert.ok(r >= 3 && r < 20, `Ciclotômico deve escolher anel pequeno em N=1009, veio r=${r}`);
    assert.equal(result.ringDegree, r - 1);
    assert.ok(result.order >= 2 && result.bases > 0);
  } else {
    assert.ok(order(n, r) > 100);
    for (let s = 2; s < r; s += method === 'sinais' ? 2 : 1) assert.ok(order(n, s) <= 100);
    const phi = Array.from({length: r - 1}, (_, i) => order(BigInt(i+1), r)).filter(v => v > 0).length;
    const ell = Math.floor(Math.sqrt(100 * phi));
    assert.equal(result.bases, method === 'aks' ? ell : Math.ceil(ell / 2));
  }
  assert.ok(progress.length > 0, `${method} não emitiu progresso para N=1009`);
  let previous;
  for (const event of progress) {
    assert.ok(typeof event.stage === 'string' && event.stage.length > 0);
    if (event.total != null) {
      assert.ok(Number.isSafeInteger(event.total) && Number.isSafeInteger(event.done));
      assert.ok(event.done >= 0 && event.done <= event.total);
      if (previous?.stage === event.stage && previous.total === event.total) {
        assert.ok(event.done >= previous.done);
      }
    }
    previous = event;
  }
}

for (const n of [-7n, 0n, 1n, 2n, 4n, high[0][0]]) {
  const result = observeR8(n);
  assert.equal(result.status, 'outside');
  assert.deepEqual(result.residual, []);
  observerChecks++;
}
const oddNumbers = [
  ...Array.from({length: 127}, (_, i) => 3n + 2n * BigInt(i)),
  1009n, ...adversaries, ...high.slice(1).map(([n]) => n), mersenne61,
];
for (const n of oddNumbers) {
  const full = denseR8(n);
  const zero = full.every(x => x === 0n);
  const result = observeR8(n);
  assert.equal(result.r, 8);
  assert.equal(result.status, zero ? 'inconclusive' : 'composite', `r=8 em ${n}`);
  assert.equal(result.residual.length, 2);
  assert.equal(result.residual.every(v => BigInt(v) === 0n), zero);
  for (const v of result.residual) assert.ok(BigInt(v) >= 0n && BigInt(v) < n);
  observerChecks++;
}

// Verificação exaustiva da Escada de Órbitas Ortogonais (r=8 + R_D) até 50.000 + extração MDC
const orbitLimit = 50001;
const sieveComp = new Uint8Array(orbitLimit + 1);
for (let i = 2; i * i <= orbitLimit; i++) {
  if (!sieveComp[i]) {
    for (let j = i * i; j <= orbitLimit; j += i) sieveComp[j] = 1;
  }
}
let orbitPrimes = 0;
let orbitComposites = 0;
let orbitFactored = 0;
for (let x = 3; x <= orbitLimit; x += 2) {
  const nb = BigInt(x);
  const res = observeOrbits(nb);
  if (sieveComp[x] === 0) {
    assert.equal(res.status, 'inconclusive', `Falso composto em primo ${x}`);
    orbitPrimes++;
  } else {
    assert.equal(res.status, 'composite', `Composto sobreviveu à escada ortogonal até 50k: ${x}`);
    orbitComposites++;
    if (res.factor) {
      const f = BigInt(res.factor);
      assert.ok(f > 1n && f < nb && nb % f === 0n);
      orbitFactored++;
    }
  }
}
for (const adv of [15841n, 162401n, 663805468801n, 1022117n]) {
  const res = observeOrbits(adv);
  assert.equal(res.status, 'composite', `Adversário ${adv} deve ser capturado pela escada ortogonal`);
  if (adv === 1022117n || adv === 663805468801n) {
    assert.ok(res.factor, `Esperava extração de fator por MDC em ${adv}`);
    const f = BigInt(res.factor);
    assert.ok(f > 1n && f < adv && adv % f === 0n);
  }
}
assert.equal(observeOrbits(mersenne61).status, 'inconclusive', 'Mersenne 61 deve silenciar em ambas as órbitas');

// Ergonomia de API: aceita strings decimais inteiras e orienta corretamente quando 'rapido'/'grh' são passados a decide()
assert.equal(decide('35', 'ciclotomico').status, 'composite');
assert.throws(() => decide(35n, 'rapido'), /fast\.mjs/);
assert.throws(() => decide(35n, 'grh'), /fast\.mjs/);

console.log(`OK — ${decisions + 3} decisões exatas, ${observerChecks} sonda r=8, ${orbitPrimes + orbitComposites + 5} escada ortogonal (${orbitFactored} fatorados direto via MDC!).`);
