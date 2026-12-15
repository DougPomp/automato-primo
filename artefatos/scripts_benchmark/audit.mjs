import { decide, observeR8 } from './Automato_Primo_v2/dist/engine.mjs';
import { fastDecide } from './Automato_Primo_v2/dist/fast.mjs';
import { mapCells } from './Automato_Primo_v2/dist/mapa.mjs';
import { webcrypto } from 'node:crypto';
import assert from 'node:assert/strict';

if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}

console.log('--- 1. Adversarial & Reference Inputs ---');
for (const n of [35n, 1009n, 15841n, 162401n, 663805468801n, 1009n * 1013n]) {
  const r8 = observeR8(n);
  console.log(`\nN = ${n}: r8 => ${r8.status} (${r8.reason}) residual=[${r8.residual}]`);
  for (const m of ['reciprocos', 'aks', 'sinais']) {
    const t0 = performance.now();
    const res = decide(n, m);
    const dt = (performance.now() - t0).toFixed(2);
    console.log(`  ${m.padEnd(11)} | ${dt.padStart(8)} ms | status=${res.status} reason=${res.reason} r=${res.r} ell=${res.ell} bases=${res.bases} factor=${res.factor ?? '-'}`);
  }
  const tFast = performance.now();
  const rf = fastDecide(n);
  console.log(`  ${'rapido'.padEnd(11)} | ${(performance.now() - tFast).toFixed(2).padStart(8)} ms | status=${rf.status} reason=${rf.reason} bases=${rf.bases} factor=${rf.factor ?? '-'}`);
}

console.log('\n--- 2. Benchmarks on Primes of Increasing Size ---');
for (const n of [101n, 1009n, 10007n, 65537n]) {
  console.log(`\nPrime N = ${n} (${n.toString(2).length} bits):`);
  for (const m of ['reciprocos', 'sinais', 'aks']) {
    const stages = {};
    let lastStage = null, stageStart = performance.now();
    const t0 = performance.now();
    const res = decide(n, m, ev => {
      const now = performance.now();
      if (lastStage && lastStage !== ev.stage) {
        stages[lastStage] = (stages[lastStage] ?? 0) + (now - stageStart);
        stageStart = now;
      } else if (!lastStage) {
        stageStart = now;
      }
      lastStage = ev.stage;
    });
    const tEnd = performance.now();
    if (lastStage) stages[lastStage] = (stages[lastStage] ?? 0) + (tEnd - stageStart);
    console.log(`  ${m.padEnd(11)}: ${(tEnd - t0).toFixed(1).padStart(8)} ms | r=${res.r}, ell=${res.ell}, bases=${res.bases} | stages=${JSON.stringify(Object.fromEntries(Object.entries(stages).map(([k,v])=>[k, +v.toFixed(1)])))}`);
  }
}

console.log('\n--- 3. Testing mapCells(n) around 48! boundaries and composites ---');
let fact48 = 1n;
for (let k = 2n; k <= 48n; k++) fact48 *= k;

function exactBinomModN(n, k) {
  // Compute C(n, k) mod n directly for small k using exact BigInt product for moderate n,
  // or using Lucas/CRT check: C(n, k) = prod_{j=0}^{k-1} (n - j) / k!
  // Reduce n mod (k! * n) so prod is exact and small!
  let kfact = 1n;
  for (let j = 2n; j <= BigInt(k); j++) kfact *= j;
  const modNK = n * kfact;
  let num = 1n;
  for (let j = 0n; j < BigInt(k); j++) {
    num = (num * ((n - j) % modNK + modNK)) % modNK;
  }
  return (num / kfact) % n;
}

for (const offset of [-5n, -2n, -1n, 0n, 1n, 2n, 3n, 5n, 47n, 48n, 49n]) {
  const n = fact48 + offset;
  const mapped = mapCells(n);
  assert.equal(mapped.cells.length, 48);
  for (const cell of mapped.cells) {
    const expected = exactBinomModN(n, cell.index);
    assert.equal(BigInt(cell.value), expected, `Mismatch at offset=${offset}, k=${cell.index}`);
  }
}
console.log('mapCells verified exact across 48! + [-5..49] for all 48 cells!');

console.log('\n--- 4. Testing observeR8 pseudoprime density up to 100,000 ---');
function isPrime(n) {
  if (n < 2n) return false;
  if (n % 2n === 0n) return n === 2n;
  for (let d = 3n; d * d <= n; d += 2n) if (n % d === 0n) return false;
  return true;
}
const r8Pseudoprimes = [];
for (let n = 3n; n <= 200000n; n += 2n) {
  const obs = observeR8(n);
  const p = isPrime(n);
  if (p) assert.equal(obs.status, 'inconclusive', `Prime ${n} rejected by observeR8!`);
  else if (obs.status === 'inconclusive') r8Pseudoprimes.push(n);
}
console.log(`Odd composites <= 200,000 passing observeR8: ${r8Pseudoprimes.length} -> [${r8Pseudoprimes.join(', ')}]`);

console.log('\n--- 5. Testing fastDecide on Mersenne and large inputs ---');
for (const exp of [61n, 67n, 89n, 107n, 127n, 257n, 521n]) {
  const m = (1n << exp) - 1n;
  const t0 = performance.now();
  const res = fastDecide(m);
  console.log(`  2^${exp}-1: ${(performance.now() - t0).toFixed(2)} ms -> ${res.status} (${res.reason}, factor=${res.factor ?? '-'})`);
}
