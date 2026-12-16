// node checks/fast.mjs
import assert from 'node:assert/strict';
import { webcrypto } from 'node:crypto';
import { fastDecide, grhDecide } from '../dist/fast.mjs';

// Em versões antigas do Node, a mesma API do navegador só está no módulo crypto.
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}

let checks = 0;
function check(n, status, progress) {
  const result = fastDecide(n, progress);
  assert.equal(result.status, status, `Classificação de ${n}`);
  assert.ok(result.reason && result.details, `Evidência de ${n}`);
  if (result.factor != null) {
    assert.equal(typeof result.factor, 'string', `Tipo do divisor de ${n}`);
    const f = BigInt(result.factor);
    assert.ok(f > 1n && f < n && n % f === 0n, `Divisor de ${n}`);
    assert.equal(result.status, 'composite');
  }
  assert.doesNotThrow(() => JSON.stringify(result), `Serialização JSON de ${n}`);
  checks++;
  return result;
}

function byDivision(n) {
  if (n < 2n) return 'outside';
  for (let d = 2n; d * d <= n; d++) if (n % d === 0n) return 'composite';
  return 'prime';
}

for (let n = -3n; n <= 2500n; n++) check(n, byDivision(n));

// Compostos que passam em várias bases de Miller–Rabin, sem divisores pequenos.
for (const n of [3215031751n, 341550071728321n, 3825123056546413051n]) {
  check(n, 'composite');
}

const two64 = 1n << 64n;
check(two64 - 59n, 'prime');
check(two64 - 1n, 'composite');
check(two64, 'composite');
// Primeiro primo acima de 2^64. Controla a fronteira entre os dois vereditos.
check(two64 + 13n, 'probable');
const even = check((1n << 200n) + 2n, 'composite');
assert.equal(BigInt(even.factor), 2n);

for (const exponent of [127n, 521n]) check((1n << exponent) - 1n, 'prime');
// 67 é primo mas 2^67−1 é composto. Checa a prova antes do veredito.
check((1n << 67n) - 1n, 'composite');
check((1n << 65n) - 1n, 'composite');

const updates = [];
const probable = check((1n << 255n) - 19n, 'probable', event => updates.push(event));
assert.equal(probable.bases, 32);
assert.ok(updates.length > 0, 'Teste probabilístico grande deve informar progresso');
for (const event of updates) {
  assert.ok(event.stage, 'Identificação da etapa em andamento');
  if (event.total != null) {
    assert.ok(Number.isSafeInteger(event.done) && Number.isSafeInteger(event.total));
    assert.ok(0 <= event.done && event.done <= event.total);
  }
}
// Prova determinística Miller–Bach sob GRH acima de 2^64 (ex.: primo de 255 bits de Curve25519 = 2^255 − 19).
{
  const curve25519p = (1n << 255n) - 19n;
  const grhPrime = grhDecide(curve25519p);
  assert.equal(grhPrime.status, 'prime');
  assert.equal(grhPrime.reason, 'miller_bach_grh');
  assert.doesNotThrow(() => JSON.stringify(grhPrime));
  const grhComp = grhDecide(two64 + 15n);
  assert.equal(grhComp.status, 'composite');
  assert.equal(fastDecide('1022117').status, 'composite');
  assert.equal(grhDecide('1009').status, 'prime');
  checks += 4;
}
console.log(`OK — ${checks} verificações do modo rápido e Miller–Bach (GRH).`);
