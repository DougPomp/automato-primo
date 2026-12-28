import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  loadCyclotomicWasm,
  setWasmProgressHandler,
  proveCyclotomicWasm,
  verifyCertificateWasm,
  aprclPlanWasm,
  aprclJacobiChunkWasm,
  aprclFinalizeWasm,
  verifyEcppChunkWasm,
} from '../dist/cyclotomic_wasm.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '..');
const wasmPath = path.join(root, 'dist', 'cyclotomic.wasm');
const certsDir = path.join(root, 'dist', 'certs');

const bytes = fs.readFileSync(wasmPath);
await loadCyclotomicWasm(bytes);
console.log(`Wasm carregado: ${(bytes.length / 1024).toFixed(1)} KB`);

function assertRealTiming(details, label) {
  assert.equal(
    /\b0\.0ms\b|\b0\.00 ms\b/.test(String(details ?? '')),
    false,
    `Timer falso detectado em ${label}: ${details}`
  );
}

// 0. Entrada negativa deve retornar status "outside" (menor_que_dois)
{
  const neg = await proveCyclotomicWasm('-7', 'aprcl');
  assert.equal(neg.status, 'outside', `Esperado outside para -7, veio: ${JSON.stringify(neg)}`);
  assert.equal(neg.reason, 'menor_que_dois', `Motivo inesperado para -7: ${neg.reason}`);
  const negPlan = await aprclPlanWasm('-7');
  assert.equal(negPlan.done, true, 'aprclPlanWasm(-7) deveria concluir imediatamente');
  assert.equal(negPlan.result?.status, 'outside', `Esperado outside em aprclPlanWasm(-7): ${JSON.stringify(negPlan)}`);
  console.log(`  [OK] Entrada negativa "-7" -> outside (${neg.reason})`);
}

// 1. Camada 0: compostos e pseudoprimos de Carmichael
for (const [n, expectedFactor] of [
  ['35', '7'],
  ['561', '3'],
  ['162401', null],
  ['1022117', '1009'],
]) {
  const res = await proveCyclotomicWasm(n, 'aprcl');
  assert.equal(res.status, 'composite', `Esperado composto para ${n}`);
  if (expectedFactor) {
    assert.ok(
      res.factor === expectedFactor || BigInt(n) % BigInt(res.factor) === 0n,
      `Fator invalido para ${n}: ${res.factor}`
    );
  }
  console.log(`  [OK] Camada 0 composto ${n} -> ${res.reason} (fator=${res.factor})`);
}

// 2. APR-CL com roundtrip de certificado em 31b, 64b, 128b, 256b, 512b e 1024b
const cert1024Json = fs.readFileSync(path.join(certsDir, 'prime_1024b_ecpp.json'), 'utf8');
const n1024 = JSON.parse(cert1024Json).n;
const aprclCases = [
  ['31b', '2147483647'],
  ['64b', ((1n << 64n) - 59n).toString()],
  ['128b', ((1n << 128n) - 159n).toString()],
  ['256b', ((1n << 256n) - 189n).toString()],
  ['512b', ((1n << 512n) - 569n).toString()],
  ['1024b', n1024],
];
for (const [label, n] of aprclCases) {
  const t0 = performance.now();
  const res = await proveCyclotomicWasm(n, 'aprcl');
  const dt = performance.now() - t0;
  assert.equal(res.status, 'prime', `APR-CL falhou em ${label}: ${JSON.stringify(res)}`);
  assert.ok(res.cert_json, `APR-CL nao emitiu cert_json em ${label}`);
  assertRealTiming(res.details, `APR-CL ${label}`);
  const ver = await verifyCertificateWasm(res.cert_json);
  assert.equal(ver.valid, true, `Verify APR-CL falhou em ${label}: ${ver.message}`);
  console.log(`  [OK] APR-CL ${label}: ${dt.toFixed(1)} ms | cert ${(res.cert_json.length / 1024).toFixed(2)} KB | verify OK`);
}

// 2b. Pipeline particionado APR-CL (plan -> chunks round-robin -> finalize) em 256b e 1.024b
for (const [label, n] of [
  ['256b', ((1n << 256n) - 189n).toString()],
  ['1024b', n1024],
]) {
  const t0 = performance.now();
  const plan = await aprclPlanWasm(n);
  assert.equal(plan.done, false, `APR-CL plan deveria particionar ${label}`);
  assert.ok(Array.isArray(plan.tasks) && plan.tasks.length > 0, `Sem tarefas em plan ${label}`);
  const shards = Math.min(4, plan.tasks.length);
  const buckets = Array.from({ length: shards }, () => []);
  for (let i = 0; i < plan.tasks.length; i++) buckets[i % shards].push(plan.tasks[i]);
  let progressTicks = 0;
  const records = [];
  const tJac = performance.now();
  for (let w = 0; w < shards; w++) {
    setWasmProgressHandler((done, total) => {
      if (done > 0 && total >= done) progressTicks++;
    });
    const chunk = await aprclJacobiChunkWasm({ n: plan.n, tasks: buckets[w] });
    setWasmProgressHandler(null);
    assert.equal(chunk.composite, false, `Chunk ${w} marcou composto em ${label}`);
    assert.ok(Array.isArray(chunk.records), `Chunk ${w} sem records em ${label}`);
    for (const r of chunk.records) records.push(r);
  }
  const jacobiMs = performance.now() - tJac;
  assert.ok(progressTicks > 0, `env.on_progress nao disparou em APR-CL particionado ${label}`);
  const fin = await aprclFinalizeWasm({
    n: plan.n,
    t: plan.t,
    setup_ms: plan.setup_ms,
    jacobi_ms: jacobiMs,
    records,
  });
  const dt = performance.now() - t0;
  assert.equal(fin.status, 'prime', `APR-CL finalize falhou em ${label}: ${JSON.stringify(fin)}`);
  assert.ok(fin.cert_json, `APR-CL finalize nao emitiu cert_json em ${label}`);
  assertRealTiming(fin.details, `APR-CL particionado ${label}`);
  const ver = await verifyCertificateWasm(fin.cert_json);
  assert.equal(ver.valid, true, `Verify APR-CL particionado falhou em ${label}: ${ver.message}`);
  console.log(`  [OK] APR-CL particionado ${label} (${shards} fatias, ${progressTicks} ticks): ${dt.toFixed(1)} ms | ${fin.details}`);
}

// 3. ECPP com roundtrip de certificado em 128b e 256b
for (const [label, n] of [
  ['128b', ((1n << 128n) - 159n).toString()],
  ['256b', ((1n << 256n) - 189n).toString()],
]) {
  const t0 = performance.now();
  const res = await proveCyclotomicWasm(n, 'ecpp');
  const dt = performance.now() - t0;
  assert.equal(res.status, 'prime', `ECPP falhou em ${label}: ${JSON.stringify(res)}`);
  assert.ok(res.cert_json, `ECPP nao emitiu cert_json em ${label}`);
  assertRealTiming(res.details, `ECPP ${label}`);
  const ver = await verifyCertificateWasm(res.cert_json);
  assert.equal(ver.valid, true, `Verify ECPP falhou em ${label}: ${ver.message}`);
  console.log(`  [OK] ECPP ${label}: ${dt.toFixed(1)} ms | cert ${(res.cert_json.length / 1024).toFixed(2)} KB | verify OK`);
}

// 4. phi-opt em M31
{
  const t0 = performance.now();
  const res = await proveCyclotomicWasm('2147483647', 'phi-opt');
  const dt = performance.now() - t0;
  assert.equal(res.status, 'prime', `phi-opt falhou em M31: ${JSON.stringify(res)}`);
  assert.ok(res.cert_json, 'phi-opt nao emitiu cert_json em M31');
  const ver = await verifyCertificateWasm(res.cert_json);
  assert.equal(ver.valid, true, `Verify phi-opt falhou em M31: ${ver.message}`);
  console.log(`  [OK] phi-opt 31b: ${dt.toFixed(1)} ms | cert ${(res.cert_json.length / 1024).toFixed(2)} KB | verify OK`);
}

// 5. Auditoria independente dos 5 certificados em dist/certs/ + rejeicao de adulteracao
for (const file of [
  'prime_128b_ecpp.json',
  'prime_256b_ecpp.json',
  'prime_512b_ecpp.json',
  'prime_1024b_ecpp.json',
  'prime_256b_aprcl.json',
]) {
  const json = fs.readFileSync(path.join(certsDir, file), 'utf8');
  const t0 = performance.now();
  const ver = await verifyCertificateWasm(json);
  const dt = performance.now() - t0;
  assert.equal(ver.valid, true, `Cert ${file} invalido: ${ver.message}`);
  console.log(`  [OK] Audit ${file}: ${dt.toFixed(1)} ms -> ${ver.message}`);
}

// Adulteracao de 1 digito em px do certificado ECPP 1024b
const tampered = cert1024Json.replace(/"px": "(\d)(\d*)"/, (_, d0, rest) => {
  const flipped = d0 === '9' ? '8' : String(Number(d0) + 1);
  return `"px": "${flipped}${rest}"`;
});
assert.notEqual(tampered, cert1024Json, 'Falha ao adulterar px');
const badVer = await verifyCertificateWasm(tampered);
assert.equal(badVer.valid, false, 'Certificado adulterado deveria falhar!');
console.log(`  [OK] Adulteracao rejeitada: ${badVer.message}`);

// 6. Auditoria ECPP particionada em 4 fatias sobre prime_1024b_ecpp.json + rejeicao de adulteracao
{
  const parsed = JSON.parse(cert1024Json);
  const totalSteps = parsed.steps.length;
  const slices = 4;
  const base = Math.floor(totalSteps / slices);
  const rem = totalSteps % slices;
  let cursor = 0;
  let checkedSum = 0;
  const ranges = [];
  const t0 = performance.now();
  for (let w = 0; w < slices; w++) {
    const size = base + (w >= slices - rem ? 1 : 0);
    const startIdx = cursor;
    const endIdx = cursor + size;
    cursor = endIdx;
    ranges.push([startIdx, endIdx]);
    const res = await verifyEcppChunkWasm(cert1024Json, startIdx, endIdx, w === 0);
    assert.equal(res.valid, true, `ECPP chunk [${startIdx},${endIdx}) falhou: ${res.message}`);
    assert.equal(res.checked, endIdx - startIdx, `Contagem inesperada no chunk [${startIdx},${endIdx}): ${res.checked}`);
    checkedSum += res.checked;
  }
  const dt = performance.now() - t0;
  assert.equal(checkedSum, totalSteps, `Soma dos passos (${checkedSum}) != total (${totalSteps})`);
  let tamperedRejected = false;
  for (let w = 0; w < slices; w++) {
    const [startIdx, endIdx] = ranges[w];
    const res = await verifyEcppChunkWasm(tampered, startIdx, endIdx, w === 0);
    if (!res.valid) {
      tamperedRejected = true;
      break;
    }
  }
  assert.equal(tamperedRejected, true, 'verifyEcppChunkWasm deveria rejeitar certificado adulterado!');
  console.log(`  [OK] ECPP verify particionado (${slices} fatias, ${checkedSum} passos): ${dt.toFixed(1)} ms + adulteracao rejeitada`);
}

console.log('checks/cyclotomic.mjs: TODAS AS ASSERCOES PASSARAM!');
