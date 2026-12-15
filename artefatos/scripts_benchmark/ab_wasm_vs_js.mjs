import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import { createWasmSieveKernel } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/wasm_sieve.mjs';
import { generateRsaPair, initSiqsContext, createSiqsSieveGenerator } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

for (const tier of ['160', '212', '256']) {
  const key = generateRsaPair(tier);
  const ctx = initSiqsContext(key.n);
  const gen = createSiqsSieveGenerator(ctx, 0);
  // Warmup
  gen.nextBatch(16);
  const t0 = performance.now();
  const b = gen.nextBatch(256);
  const dt = performance.now() - t0;

  // Also time raw wasm.stepPoly alone for 256 calls!
  const wasm = createWasmSieveKernel(ctx);
  wasm.inA.fill(0);
  for (let i = 2; i < ctx.sieveEnd; i++) {
    wasm.soln1[i] = i % ctx.P[i];
    wasm.soln2[i] = (i * 3) % ctx.P[i];
  }
  let totalWords = 0;
  const tw0 = performance.now();
  for (let p = 0; p < 256; p++) {
    totalWords += wasm.stepPoly(ctx.biasByte, p === 0 ? 0 : 1, 1);
  }
  const tw = performance.now() - tw0;

  console.log(
    `Tier ${tier} (bits=${ctx.bits}, FB=${ctx.sieveEnd}, len=${ctx.len}, 2LP=${ctx.use2LP}): ` +
    `256 polys total=${dt.toFixed(1)}ms (${(256000 / dt).toFixed(0)} poly/s/core) | ` +
    `raw Wasm stepPoly=${tw.toFixed(1)}ms, JS BigInt post=${(dt - tw).toFixed(1)}ms | ` +
    `outWords/poly=${(totalWords / 256).toFixed(1)} | fulls=${b.fulls.length} p1=${b.partials.length} p2=${b.partials2.length}`
  );
}
