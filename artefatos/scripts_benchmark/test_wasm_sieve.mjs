import assert from 'node:assert/strict';
import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import { createWasmSieveKernel } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/wasm_sieve.mjs';
import { initSiqsContext, generateRsaPair } from 'file:///C:/Users/Doug/.gemini/antigravity/scratch/automato-primo/dist/shor.mjs';

const key = generateRsaPair('160');
const ctx = initSiqsContext(key.n);
const kernel = createWasmSieveKernel(ctx);
assert.ok(kernel !== null, 'Wasm SIMD kernel failed to compile/validate!');
console.log('Wasm SIMD kernel validated and instantiated cleanly! Memory layout ready for FTotal =', ctx.FTotal);
