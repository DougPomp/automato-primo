import { webcrypto } from 'node:crypto';
if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}
import { generateRsaPair, gcd, modPow, modInverse } from '../scratch/Automato_Primo_v2/dist/engine.mjs';
