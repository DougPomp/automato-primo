import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import {
  generateRsaPair,
  mpqsFactor,
  initSiqsContext,
  createSiqsSieveGenerator,
  createSiqsAggregator,
  solveSiqsRelations,
} from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

if (!isMainThread) {
  const ctx = initSiqsContext(workerData.n);
  const gen = createSiqsSieveGenerator(ctx, workerData.workerIndex);
  let running = true;
  parentPort.on('message', msg => { if (msg === 'stop') running = false; });
  function loop() {
    if (!running) return;
    const b = gen.nextBatch(16);
    parentPort.postMessage(b);
    setImmediate(loop);
  }
  loop();
} else {
  const key = generateRsaPair('192');
  console.log(`Testing same 192-bit RSA key (${key.bits} bits): N = ${key.n}`);

  const t1 = performance.now();
  const r1 = mpqsFactor(BigInt(key.n));
  const dt1 = performance.now() - t1;
  console.log(`  1 Core : ${(dt1 / 1000).toFixed(2)} s (${r1.polys} polys)`);

  const t2 = performance.now();
  const ctx = initSiqsContext(key.n);
  const agg = createSiqsAggregator(ctx);
  const workers = [0, 1].map(idx => new Worker(new URL(import.meta.url), { workerData: { n: key.n, workerIndex: idx } }));
  await new Promise(resolve => {
    let done = false;
    for (const w of workers) {
      w.on('message', b => {
        if (done) return;
        agg.ingest(b.polys, b.fulls, b.partials);
        if (agg.ready()) {
          done = true;
          for (const wk of workers) wk.terminate();
          const solved = solveSiqsRelations(ctx, agg.exportPayload());
          const dt2 = performance.now() - t2;
          console.log(`  2 Cores: ${(dt2 / 1000).toFixed(2)} s (${solved.polys} polys) -> Speedup = ${(dt1 / dt2).toFixed(2)}x`);
          resolve();
        }
      });
    }
  });
}
