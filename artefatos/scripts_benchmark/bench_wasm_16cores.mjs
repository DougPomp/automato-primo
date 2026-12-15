import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import { webcrypto } from 'node:crypto';
import os from 'node:os';
import { fileURLToPath } from 'node:url';

if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}

import {
  generateRsaPair,
  initSiqsContext,
  createSiqsSieveGenerator,
  createSiqsAggregator,
  solveSiqsRelations,
} from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

const selfPath = fileURLToPath(import.meta.url);

if (!isMainThread) {
  const { nStr, workerIndex } = workerData;
  const ctx = initSiqsContext(nStr);
  const gen = createSiqsSieveGenerator(ctx, workerIndex);
  parentPort.postMessage({ type: 'ready', wasmAccelerated: gen.wasmAccelerated });

  let running = true;
  parentPort.on('message', msg => {
    if (msg === 'stop') running = false;
  });

  function loop() {
    if (!running) return;
    const b = gen.nextBatch(64);
    parentPort.postMessage({ type: 'batch', ...b });
    setImmediate(loop);
  }
  loop();
} else {
  const threads = Math.min(16, os.cpus().length);

  async function benchTier(tierOrN, label, isExact = false) {
    const key = isExact
      ? { n: tierOrN, bits: BigInt(tierOrN).toString(2).length }
      : generateRsaPair(tierOrN);
    const t0 = performance.now();
    const ctx = initSiqsContext(key.n);
    if (ctx.earlyFactor) {
      console.log(`[${label}] Early factor in ${(performance.now() - t0).toFixed(1)} ms`);
      return;
    }
    const agg = createSiqsAggregator(ctx);
    const workers = [];
    let wasmCount = 0;

    await new Promise((resolve, reject) => {
      let stopped = false;
      for (let i = 0; i < threads; i++) {
        const w = new Worker(selfPath, { workerData: { nStr: key.n, workerIndex: i } });
        workers.push(w);
        w.on('message', msg => {
          if (stopped) return;
          if (msg.type === 'ready') {
            if (msg.wasmAccelerated) wasmCount++;
            return;
          }
          if (msg.type === 'batch') {
            agg.ingest(msg.polys, msg.fulls, msg.partials, msg.partials2);
            if (agg.ready()) {
              stopped = true;
              resolve();
            }
          }
        });
        w.on('error', reject);
      }
    });

    const tSieve = performance.now() - t0;
    for (const w of workers) {
      w.postMessage('stop');
      w.terminate();
    }

    const tSolve0 = performance.now();
    const solved = solveSiqsRelations(ctx, agg.exportPayload());
    const tSolve = performance.now() - tSolve0;
    const totalMs = performance.now() - t0;

    const nBig = BigInt(key.n);
    const ok = solved && nBig % solved.factor === 0n && solved.factor > 1n && solved.factor < nBig;
    console.log(
      `[${label}] ${key.bits} bits | Threads=${threads} (WasmSIMD=${wasmCount}/${threads}) | ` +
      `Total=${(totalMs / 1000).toFixed(2)}s (Sieve=${(tSieve / 1000).toFixed(2)}s, LA=${(tSolve / 1000).toFixed(2)}s) | ` +
      `k=${ctx.kMult} FB=${ctx.FTotal} polys=${agg.polys} rels=${agg.relationsCount} | ok=${Boolean(ok)}`
    );
  }

  console.log(`=== Benchmark SIQS + WebAssembly SIMD 128-bit Zero-Branch (${threads} threads) ===`);
  await benchTier('212', '212b #1');
  await benchTier('33062547644864169590385224505125030289665104742973447792110351610646928608549', '256b Exato', true);
  await benchTier('256', '256b Sorteio');
}
