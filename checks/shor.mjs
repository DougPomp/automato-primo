// node checks/shor.mjs
import assert from 'node:assert/strict';
import { webcrypto } from 'node:crypto';
import {
  buildRsaKey,
  encryptTextRsa,
  decryptBlocksRsa,
  generateRsaPair,
  qftInPlace,
  runShor,
  recoverRsaFromFactors,
  initSiqsContext,
  createSiqsSieveGenerator,
  createSiqsAggregator,
  solveSiqsRelations,
} from '../dist/shor.mjs';

if (!globalThis.crypto?.getRandomValues) {
  Object.defineProperty(globalThis, 'crypto', { value: webcrypto, configurable: true });
}

let tests = 0;

// 1. Unitariedade da QFT exata (Teorema de Parseval)
{
  const Q = 256;
  const re = new Float64Array(Q);
  const im = new Float64Array(Q);
  const r = 4, x0 = 1;
  const M = Math.floor((Q - 1 - x0) / r) + 1;
  for (let x = x0; x < Q; x += r) re[x] = 1 / Math.sqrt(M);
  qftInPlace(re, im);
  let norm = 0;
  for (let y = 0; y < Q; y++) norm += re[y] * re[y] + im[y] * im[y];
  assert.ok(Math.abs(norm - 1) < 1e-12, `Norma da QFT: ${norm}`);
  // Para r=4 e Q=256, toda a probabilidade se concentra exatamente em y = 0, 64, 128, 192 (0.25 cada)
  for (const peak of [0, 64, 128, 192]) {
    const p = re[peak] ** 2 + im[peak] ** 2;
    assert.ok(Math.abs(p - 0.25) < 1e-12, `Pico em ${peak}: ${p}`);
  }
  tests++;
}

// 2. Criptografia RSA completa + Quebra por QFT Quântica Real em múltiplos semiprimos
const quantumPairs = [
  [3n, 5n, 'OI'],
  [3n, 7n, 'RSA'],
  [5n, 7n, 'OLA!'],
  [7n, 11n, 'SHOR 94'],
  [11n, 13n, 'SEGREDO'],
  [13n, 17n, 'PIX 500'],
];

for (const [p, q, message] of quantumPairs) {
  const key = buildRsaKey(p, q);
  assert.equal(BigInt(key.n), p * q);
  const enc = encryptTextRsa(message, key.n, key.e);
  const dec = decryptBlocksRsa(enc.cipherBlocks, key.n, key.d, enc.width);
  assert.equal(dec.text, message, `Decifragem direta falhou em N=${key.n}`);

  const shor = runShor(key.n, { mode: 'quantico' });
  assert.equal(shor.status, 'factored', `Shor QFT falhou em N=${key.n}`);
  assert.deepEqual(shor.factors.map(BigInt), [p, q]);
  assert.doesNotThrow(() => JSON.stringify(shor));

  const rec = recoverRsaFromFactors(shor.factors[0], shor.factors[1], key.e, enc.cipherBlocks, enc.width);
  assert.equal(rec.isRsaSemiprime, true);
  assert.equal(rec.decrypted.text, message, `Mensagem recuperada por Shor divergiu em N=${key.n}`);
  tests++;
}

// 3. Emulador de período de Shor (BSGS) em chaves didáticas maiores
for (const [p, q, message] of [
  [53n, 59n, 'CHAVE 3127'],
  [1009n, 1013n, 'AUTÔMATO PRIMO'],
]) {
  const key = buildRsaKey(p, q);
  const enc = encryptTextRsa(message, key.n, key.e);
  const shor = runShor(key.n, { mode: 'auto' });
  assert.equal(shor.status, 'factored');
  assert.equal(shor.modeUsed, 'emulador');
  assert.deepEqual(shor.factors.map(BigInt), [p, q]);
  const rec = recoverRsaFromFactors(shor.factors[0], shor.factors[1], key.e, enc.cipherBlocks, enc.width);
  assert.equal(rec.decrypted.text, message);
  tests++;
}

// 4. Sorteio automático de chaves (QFT, 24 bits e 64 bits em Chunks sem memória)
for (const tier of ['quantum', '24', '64']) {
  const generated = generateRsaPair(tier);
  const enc = encryptTextRsa('Douglas', generated.n, generated.e);
  const t0 = performance.now();
  const shor = runShor(generated.n, { mode: tier === '64' ? 'chunks' : 'auto' });
  const dt = (performance.now() - t0).toFixed(1);
  assert.equal(shor.status, 'factored');
  const rec = recoverRsaFromFactors(shor.factors[0], shor.factors[1], generated.e, enc.cipherBlocks, enc.width);
  assert.equal(rec.decrypted.text, 'Douglas');
  if (tier === '64') {
    console.log(`  Chave RSA de ${generated.bits} bits quebrada em ${dt} ms via Zero-Memória em Chunks (${shor.totalSteps} passos).`);
  }
  tests++;
}

// 5. Quebra real de chave RSA de 128 bits em núcleo único via Crivo Quadrático Subexponencial (MPQS)
{
  const key128 = generateRsaPair('128');
  assert.ok(key128.bits >= 127);
  const enc = encryptTextRsa('Douglas 128', key128.n, key128.e);
  const t0 = performance.now();
  const shor128 = runShor(key128.n, { mode: 'auto' });
  const dt = (performance.now() - t0).toFixed(1);
  assert.equal(shor128.status, 'factored');
  assert.equal(shor128.modeUsed, 'mpqs');
  const rec = recoverRsaFromFactors(shor128.factors[0], shor128.factors[1], key128.e, enc.cipherBlocks, enc.width);
  assert.equal(rec.decrypted.text, 'Douglas 128');
  console.log(`  Chave RSA de ${key128.bits} bits quebrada em ${dt} ms via SIQS de núcleo único (${shor128.polys} polinômios).`);
  tests++;
}

// 6. Quebra real de chave RSA de 160 bits (49 dígitos) em núcleo único via SIQS (Gray + SWAR)
{
  const key160 = generateRsaPair('160');
  assert.ok(key160.bits >= 159);
  const enc = encryptTextRsa('Douglas 160', key160.n, key160.e);
  const t0 = performance.now();
  const shor160 = runShor(key160.n, { mode: 'auto' });
  const dt = (performance.now() - t0).toFixed(1);
  assert.equal(shor160.status, 'factored');
  assert.equal(shor160.modeUsed, 'mpqs');
  assert.equal(shor160.wasmAccelerated, true, 'Kernel WebAssembly SIMD 128-bit deve estar ativo');
  const rec = recoverRsaFromFactors(shor160.factors[0], shor160.factors[1], key160.e, enc.cipherBlocks, enc.width);
  assert.equal(rec.decrypted.text, 'Douglas 160');
  console.log(`  Chave RSA de ${key160.bits} bits quebrada em ${dt} ms via SIQS Wasm SIMD de núcleo único (${shor160.polys} polinômios).`);
  tests++;
}

// 7. Validação do agregador SIQS paralelo (2 fluxos independentes compartilhando o pool de parciais)
{
  const key160p = generateRsaPair('160');
  const ctx = initSiqsContext(key160p.n);
  const g0 = createSiqsSieveGenerator(ctx, 0);
  const g1 = createSiqsSieveGenerator(ctx, 1);
  const agg = createSiqsAggregator(ctx);
  while (!agg.ready()) {
    const b0 = g0.nextBatch(16);
    agg.ingest(b0.polys, b0.fulls, b0.partials);
    if (agg.ready()) break;
    const b1 = g1.nextBatch(16);
    agg.ingest(b1.polys, b1.fulls, b1.partials);
  }
  const solved = solveSiqsRelations(ctx, agg.exportPayload());
  assert.ok(solved && BigInt(key160p.n) % solved.factor === 0n);
  tests++;
}

// 8. Geração, cifragem/decifragem e inicialização SIQS sem overflow em chave comercial histórica de 512 bits (155 dígitos)
{
  const key512 = generateRsaPair('512');
  assert.ok(key512.bits >= 511 && key512.bits <= 512);
  const enc = encryptTextRsa('Douglas 512', key512.n, key512.e);
  const dec = decryptBlocksRsa(enc.cipherBlocks, key512.n, key512.d, enc.width);
  assert.equal(dec.text, 'Douglas 512');
  const ctx512 = initSiqsContext(key512.n);
  assert.ok(!ctx512.earlyFactor && ctx512.FTotal >= 3000);
  const gen512 = createSiqsSieveGenerator(ctx512, 0);
  const b512 = gen512.nextBatch(16);
  assert.equal(b512.polys, 16);
  tests++;
}

// 5. Casos de triagem clássica (primos, pares e potências perfeitas)
assert.equal(runShor(1009n).status, 'prime');
assert.equal(runShor(2n).status, 'prime');
assert.deepEqual(runShor(46n).factors, ['2', '23']);
assert.deepEqual(runShor(27n).factors, ['3', '9']);
tests += 4;

// 9. Pré-golpe por Órbitas (r = 8 × R_D MDC no defeito + Williams p+1 em R_D até 1024 bits!)
{
  const orbR8 = runShor(1022117n, { mode: 'orbita' });
  assert.equal(orbR8.status, 'factored');
  assert.equal(orbR8.reason, 'defeito_orbita_r8');
  assert.deepEqual(orbR8.factors, ['1009', '1013']);
  tests++;

  const orbRd = runShor(663805468801n, { mode: 'auto' });
  assert.equal(orbRd.status, 'factored');
  assert.equal(orbRd.reason, 'defeito_orbita_rd');
  assert.deepEqual(orbRd.factors, ['4801', '138264001']);
  tests++;

  for (const tier of ['weak_pp1_256', 'weak_pp1_512', 'weak_pp1_1024', 'weak_pp1_2048']) {
    const key = generateRsaPair(tier);
    const enc = encryptTextRsa(`ÓRBITA ${tier}`, key.n, key.e);
    const t0 = performance.now();
    const res = runShor(key.n, { mode: 'auto' });
    const dt = (performance.now() - t0).toFixed(1);
    assert.equal(res.status, 'factored', `Órbita R_D falhou em ${tier}`);
    assert.equal(res.modeUsed, 'orbita_automato');
    assert.equal(BigInt(res.factors[0]) * BigInt(res.factors[1]), BigInt(key.n));
    const rec = recoverRsaFromFactors(res.factors[0], res.factors[1], key.e, enc.cipherBlocks, enc.width);
    assert.equal(rec.decrypted.text, `ÓRBITA ${tier}`);
    console.log(`  Chave RSA (${key.bits} bits, p+1 suave) quebrada em ${dt} ms via ${res.orbitMeta.label}.`);
    tests++;
  }

  // Inicialização SIQS em chave forte de 1024 bits sem overflow de limbs Wasm
  const key1024Strong = generateRsaPair('1024');
  assert.ok(key1024Strong.bits >= 1023 && key1024Strong.bits <= 1024);
  const ctx1024 = initSiqsContext(key1024Strong.n);
  assert.ok(!ctx1024.earlyFactor && ctx1024.FTotal >= 10000);
  const gen1024 = createSiqsSieveGenerator(ctx1024, 0);
  const b1024 = gen1024.nextBatch(4);
  assert.equal(b1024.polys, 4);
  tests++;
}

// 10. Empacotamento RSA multi-byte com salt aleatório (anti-ECB 1:1) e ergonomia de API
{
  const repeated = 'AAAA BBBB AAAA'; // 14 bytes idênticos repetidos
  for (const [tier, maxExpectedBlocks] of [
    ['32', 14],
    ['64', 7],
    ['128', 2],
    ['256', 1],
  ]) {
    const key = tier === '32'
      ? buildRsaKey(65521n, 65519n)
      : generateRsaPair(tier);
    const enc1 = encryptTextRsa(repeated, key); // atalho com objeto key
    const enc2 = encryptTextRsa(repeated, key.n, key.e);
    assert.equal(enc1.mode, 'packed');
    assert.ok(enc1.cipherBlocks.length <= maxExpectedBlocks, `${tier}b: blocos=${enc1.cipherBlocks.length}`);
    // Sem vazamento 1:1 nem entre repetições na mesma mensagem nem entre execuções
    assert.notDeepEqual(enc1.cipherBlocks, enc2.cipherBlocks, `${tier}b deve aleatorizar blocos via salt`);
    if (enc1.cipherBlocks.length > 2) {
      const uniqueBlocks = new Set(enc1.cipherBlocks);
      assert.ok(uniqueBlocks.size >= enc1.cipherBlocks.length - 1, `${tier}b sem codebook ECB (${uniqueBlocks.size}/${enc1.cipherBlocks.length})`);
    }
    const dec = decryptBlocksRsa(enc1.cipherBlocks, key, enc1.width);
    assert.equal(dec.text, repeated);
    // big non-enumerable mantido sem quebrar JSON.stringify
    assert.equal((key.big.e * key.big.d) % key.big.phi, 1n);
    assert.equal(JSON.parse(JSON.stringify(key)).big, undefined);
    tests++;
  }

  // Validações explícitas de erro (nunca silêncio em width/ordem invertida)
  const smallKey = buildRsaKey(5n, 7n); // width = 2
  const smallEnc = encryptTextRsa('OK', smallKey);
  assert.throws(() => decryptBlocksRsa(smallEnc.cipherBlocks, smallKey.n, smallKey.d, 1), /width/i);
  assert.throws(() => decryptBlocksRsa(smallEnc.cipherBlocks, smallKey.n, smallKey.d, 99), /width/i);

  const k128 = generateRsaPair('128');
  assert.throws(() => encryptTextRsa('OI', k128.e, k128.n), /invertida|Inválido/i);
  const enc128 = encryptTextRsa('AAAA BBBB AAAA', k128);
  assert.throws(() => decryptBlocksRsa(enc128.cipherBlocks, k128.n, k128.d, 1), /Falha|width/i);
  tests += 4;
}

console.log(`OK — ${tests} verificações completas de RSA, QFT quântica, Órbitas R_D e Algoritmo de Shor.`);
