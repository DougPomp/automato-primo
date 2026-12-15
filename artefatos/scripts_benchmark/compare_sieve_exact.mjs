import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import { generateRsaPair, initSiqsContext, createSiqsSieveGenerator } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

// Compare current Wasm generator vs pure-JS fallback (by temporarily hiding WebAssembly)
for (const tier of ['160', '212', '240', '256']) {
  const key = generateRsaPair(tier);
  const ctx = initSiqsContext(key.n);

  const genWasm = createSiqsSieveGenerator(ctx, 0);
  genWasm.nextBatch(32);
  const t0 = performance.now();
  const bw = genWasm.nextBatch(256);
  const dtWasm = performance.now() - t0;

  const savedWA = globalThis.WebAssembly;
  globalThis.WebAssembly = undefined;
  const genJs = createSiqsSieveGenerator(ctx, 0);
  globalThis.WebAssembly = savedWA;

  genJs.nextBatch(32);
  const t1 = performance.now();
  const bj = genJs.nextBatch(256);
  const dtJs = performance.now() - t1;

  console.log(
    `Tier ${tier} (FB=${ctx.sieveEnd}, len=${ctx.len}): ` +
    `Wasm=${dtWasm.toFixed(1)}ms (rels=${bw.fulls.length}+${bw.partials.length}+${bw.partials2.length}) vs ` +
    `JS=${dtJs.toFixed(1)}ms (rels=${bj.fulls.length}+${bj.partials.length}+${bj.partials2.length}) | ` +
    `Speedup=${(dtJs / dtWasm).toFixed(2)}x`
  );
}
