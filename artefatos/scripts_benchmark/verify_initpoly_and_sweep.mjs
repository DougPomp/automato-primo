import assert from 'node:assert/strict';
import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import { createWasmSieveKernel } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/wasm_sieve.mjs';
import { generateRsaPair, initSiqsContext } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

function invModSmall(a, m) {
  let u = m, v = ((a % m) + m) % m, x = 0, y = 1;
  while (v !== 0) {
    const q = (u / v) | 0;
    const r = u - q * v; u = v; v = r;
    const nx = x - q * y; x = y; y = nx;
  }
  return x < 0 ? x + m : x;
}

// 1. Verify exact bit-for-bit match of Wasm initPoly vs JS setupNextA on 256-bit RSA!
{
  const key = generateRsaPair('256');
  const ctx = initSiqsContext(key.n);
  const wasm = createWasmSieveKernel(ctx);
  assert.ok(wasm !== null, 'Wasm kernel failed to validate');

  const chosen = [];
  wasm.inA.fill(0);
  for (let j = 0; j < ctx.s; j++) {
    const idx = ctx.spanLow + j * 3;
    wasm.inA[idx] = 1;
    chosen.push(idx);
  }
  let a = 1n;
  for (let j = 0; j < ctx.s; j++) a *= ctx.PBIG[chosen[j]];
  const B = new Array(ctx.s);
  for (let j = 0; j < ctx.s; j++) {
    const idx = chosen[j];
    const q = ctx.P[idx], qB = ctx.PBIG[idx];
    const Aj = a / qB;
    let gamma = (ctx.R[idx] * invModSmall(Number(Aj % qB), q)) % q;
    if (gamma > (q >> 1)) gamma = q - gamma;
    B[j] = Aj * BigInt(gamma);
  }
  let b = 0n;
  for (let j = 0; j < ctx.s; j++) b += B[j];

  const t0 = performance.now();
  for (let rep = 0; rep < 50; rep++) wasm.initPoly(a, b, B);
  const dtWasm = (performance.now() - t0) / 50;

  // Compute JS reference
  const refS1 = new Int32Array(ctx.sieveEnd);
  const refS2 = new Int32Array(ctx.sieveEnd);
  const refBainv = new Int32Array(ctx.s * ctx.sieveEnd);
  const t1 = performance.now();
  for (let rep = 0; rep < 50; rep++) {
    for (let i = 2; i < ctx.sieveEnd; i++) {
      if (wasm.inA[i]) continue;
      const p = ctx.P[i], pB = ctx.PBIG[i];
      const inv = invModSmall(Number(a % pB), p);
      for (let j = 1; j < ctx.s; j++) {
        refBainv[j * ctx.sieveEnd + i] = (2 * Number(B[j] % pB) * inv) % p;
      }
      const bMp = Number(((b % pB) + pB) % pB);
      const r = ctx.R[i];
      refS1[i] = (((r - bMp + p) % p) * inv + ctx.M) % p;
      refS2[i] = (((p - r - bMp + p) % p) * inv + ctx.M) % p;
    }
  }
  const dtJs = (performance.now() - t1) / 50;

  for (let i = 2; i < ctx.sieveEnd; i++) {
    if (wasm.inA[i]) continue;
    assert.equal(wasm.soln1[i], refS1[i], `Mismatch soln1[${i}]`);
    assert.equal(wasm.soln2[i], refS2[i], `Mismatch soln2[${i}]`);
    for (let j = 1; j < ctx.s; j++) {
      assert.equal(wasm.Bainv[j * ctx.sieveEnd + i], refBainv[j * ctx.sieveEnd + i], `Mismatch Bainv[${j},${i}]`);
    }
  }
  console.log(`EXACT MATCH on all ${ctx.sieveEnd} primes! initPoly: JS=${dtJs.toFixed(2)}ms vs Wasm64=${dtWasm.toFixed(2)}ms (${(dtJs / dtWasm).toFixed(1)}x faster!)`);
}
