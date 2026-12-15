import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import { generateRsaPair, initSiqsContext, createSiqsSieveGenerator } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

const key = generateRsaPair('256');
const baseCtx = initSiqsContext(key.n);

for (const slackDelta of [0, 4, 7, 10, 13]) {
  const cut = Math.max(12, Math.min(112, Math.round((
    (baseCtx.bits / 2 + Math.log2(baseCtx.M) - 0.5)
    - Math.log2(Number(baseCtx.lpBound))
    - 17.5 - 7.0 - slackDelta
  ) / 2)));
  const biasByte = (128 - cut) & 0xff;
  const ctx = { ...baseCtx, biasByte };
  const gen = createSiqsSieveGenerator(ctx, 0);
  gen.nextBatch(32);
  const t0 = performance.now();
  const b = gen.nextBatch(256);
  const dt = performance.now() - t0;
  const totEdges = b.fulls.length + b.partials.length + b.partials2.length;
  console.log(
    `slackDelta=+${slackDelta} (cut=${cut}): dt=${dt.toFixed(1)}ms | ` +
    `fulls=${b.fulls.length} p1=${b.partials.length} p2=${b.partials2.length} | ` +
    `edges/sec/core=${(totEdges * 1000 / dt).toFixed(1)}`
  );
}
