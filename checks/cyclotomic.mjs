import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import {
  loadCyclotomicWasm,
  setWasmProgressHandler,
  proveCyclotomicWasm,
  verifyCertificateWasm,
  aprclPlanWasm,
  aprclJacobiChunkWasm,
  aprclStep5ChunkWasm,
  aprclFinalizeWasm,
  verifyEcppChunkWasm,
  verifyAprclChunkWasm,
  verifyAprclChunkExWasm,
  verifyAprclStep5ChunkWasm,
  ecppPreflightWasm,
  ecppSearchChunkWasm,
  ecppBuildStepWasm,
  ecppFinalizeWasm,
} from '../dist/cyclotomic_wasm.mjs';
import { runShor } from '../dist/shor.mjs';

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

// 5. Auditoria independente dos 8 certificados em dist/certs/ + rejeicao de adulteracao
// (Por padrao, prime_2048b_aprcl.json roda via fatia rapida na secao 11; defina FULL_2048B=1 para auditoria 100% exaustiva 1-thread.)
const full2048b = process.env.FULL_2048B === '1';
for (const file of [
  'prime_128b_ecpp.json',
  'prime_256b_ecpp.json',
  'prime_512b_ecpp.json',
  'prime_1024b_ecpp.json',
  'prime_2048b_ecpp.json',
  'prime_256b_aprcl.json',
  ...(full2048b ? ['prime_2048b_aprcl.json'] : []),
  'prime_19937b_mersenne.json',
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

// 7. Auditoria APR-CL particionada em 4 fatias sobre prime_256b_aprcl.json + adulteracao + faixa invalida
{
  const aprcl256Json = fs.readFileSync(path.join(certsDir, 'prime_256b_aprcl.json'), 'utf8');
  const parsed = JSON.parse(aprcl256Json);
  const totalChecks = parsed.checks.length;
  const slices = 4;
  const base = Math.floor(totalChecks / slices);
  const rem = totalChecks % slices;
  let cursor = 0;
  let checkedSum = 0;
  const t0 = performance.now();
  for (let w = 0; w < slices; w++) {
    const size = base + (w >= slices - rem ? 1 : 0);
    const startIdx = cursor;
    const endIdx = cursor + size;
    cursor = endIdx;
    const res = await verifyAprclChunkWasm(aprcl256Json, startIdx, endIdx, w === 0);
    assert.equal(res.valid, true, `APR-CL chunk [${startIdx},${endIdx}) falhou: ${res.message}`);
    assert.equal(res.checked, endIdx - startIdx, `Contagem inesperada no chunk APR-CL [${startIdx},${endIdx}): ${res.checked}`);
    checkedSum += res.checked;
  }
  const dt = performance.now() - t0;
  assert.equal(checkedSum, totalChecks, `Soma APR-CL (${checkedSum}) != total (${totalChecks})`);

  const badAprcl = aprcl256Json.replace(/"root_h": (\d)(\d*)/, (_, d0, rest) => `"root_h": ${d0 === '9' ? '8' : Number(d0) + 1}${rest}`);
  let aprclTamperRejected = false;
  for (let w = 0; w < slices; w++) {
    const startIdx = Math.floor((w * totalChecks) / slices);
    const endIdx = Math.floor(((w + 1) * totalChecks) / slices);
    const res = await verifyAprclChunkWasm(badAprcl, startIdx, endIdx, w === 0);
    if (!res.valid) { aprclTamperRejected = true; break; }
  }
  assert.equal(aprclTamperRejected, true, 'verifyAprclChunkWasm deveria rejeitar adulteracao!');
  const badRange = await verifyAprclChunkWasm(aprcl256Json, 10, 5, false);
  assert.equal(badRange.valid, false, 'verifyAprclChunkWasm deveria rejeitar intervalo invertido!');
  console.log(`  [OK] APR-CL verify particionado (${slices} fatias, ${checkedSum} somas): ${dt.toFixed(1)} ms + adulteracao/faixa rejeitadas`);
}

// 8. Regressoes de seguranca PoC4..PoC8 + bases duplicadas em phi-opt
{
  const ecpp128Json = fs.readFileSync(path.join(certsDir, 'prime_128b_ecpp.json'), 'utf8');
  const ecpp128Obj = JSON.parse(ecpp128Json);

  // PoC4: steps vazio com meta=0
  const poc4 = JSON.stringify({ ...ecpp128Obj, steps: [], step_count: 0 });
  const r4 = await verifyEcppChunkWasm(poc4, 0, 0, false);
  assert.equal(r4.valid, false, `PoC4 deveria falhar: ${JSON.stringify(r4)}`);

  // PoC5: intervalo invertido em certificado 1024b adulterado
  const r5 = await verifyEcppChunkWasm(tampered, 99, 5, false);
  assert.equal(r5.valid, false, `PoC5 deveria falhar: ${JSON.stringify(r5)}`);

  // PoC6: chave duplicada "n": "91" apos "steps"
  const poc6 = ecpp128Json
    .replace(/"n": "\d+",\s*/, '')
    .replace(/\}\s*$/, ',\n  "n": "91"\n}');
  const r6 = await verifyCertificateWasm(poc6);
  assert.equal(r6.valid, false, `PoC6 deveria falhar: ${JSON.stringify(r6)}`);

  // PoC7: aprclFinalizeWasm com composto 60b e record forjado
  const forgedRec = [{ p: 2, k: 1, q: 3, extra: false, root_h: null, primitive: true, u_neg_one: true }];
  const r7 = await aprclFinalizeWasm({
    n: (1000000007n * 1000000009n).toString(),
    t: 2,
    setup_ms: 0.1,
    jacobi_ms: 0.1,
    records: forgedRec,
  });
  assert.notEqual(r7.status, 'prime', `PoC7 nao pode retornar prime: ${JSON.stringify(r7)}`);

  // PoC8: aprclFinalizeWasm com N=91 composto e record forjado
  const r8 = await aprclFinalizeWasm({
    n: '91',
    t: 2,
    setup_ms: 0.1,
    jacobi_ms: 0.1,
    records: forgedRec,
  });
  assert.notEqual(r8.status, 'prime', `PoC8 nao pode retornar prime: ${JSON.stringify(r8)}`);

  // phi-opt com bases duplicadas ["2","2",...]
  const phiRes = await proveCyclotomicWasm('2147483647', 'phi-opt');
  const phiDup = phiRes.cert_json.replace('"bases": ["1", "2"', '"bases": ["2", "2"');
  assert.notEqual(phiDup, phiRes.cert_json, 'Falha ao criar base duplicada em phi-opt');
  const rDup = await verifyCertificateWasm(phiDup);
  assert.equal(rDup.valid, false, `phi-opt com bases duplicadas deveria falhar: ${JSON.stringify(rDup)}`);

  // Regressao do botao cert-tamper-btn nos 4 schemas (ecpp, aprcl, phi-opt, special)
  const appSrc = fs.readFileSync(path.join(root, 'dist', 'app.mjs'), 'utf8');
  const tamperBlock = appSrc.match(/\$\('cert-tamper-btn'\)\?\.addEventListener\('click',\s*\(\)\s*=>\s*\{([\s\S]*?)\$\('cert-json-input'\)\.value = tampered;/);
  assert.ok(tamperBlock, 'Bloco cert-tamper-btn nao encontrado em dist/app.mjs');
  const applyTamper = new Function('cur', `${tamperBlock[1].replace(/const cur =[\s\S]*?return;\s*\}/, '')} return tampered;`);
  const specialM19937Json = fs.readFileSync(path.join(certsDir, 'prime_19937b_mersenne.json'), 'utf8');
  for (const [label, src] of [
    ['ecpp_1024', cert1024Json],
    ['aprcl_256', fs.readFileSync(path.join(certsDir, 'prime_256b_aprcl.json'), 'utf8')],
    ['phi_opt_M31', phiRes.cert_json],
    ['special_M19937', specialM19937Json],
  ]) {
    const tJson = applyTamper(src);
    assert.notEqual(tJson, src, `Tamper nao modificou ${label}`);
    const tv = await verifyCertificateWasm(tJson);
    assert.equal(tv.valid, false, `Tamper deveria ser rejeitado em ${label}: ${JSON.stringify(tv)}`);
  }
  console.log('  [OK] Seguranca PoC4..PoC8 + bases duplicadas phi-opt + cert-tamper-btn (4 schemas)');
}

// 9. Regressoes web-ui: formatN O(L) (50k digitos < 50 ms) e QFT 15 sem undefined qubits
{
  const appSrc = fs.readFileSync(path.join(root, 'dist', 'app.mjs'), 'utf8');
  const fmtMatch = appSrc.match(/function formatN\(n\)\s*\{[\s\S]*?\n\}/);
  assert.ok(fmtMatch, 'formatN nao encontrado em dist/app.mjs');
  assert.equal(/\\B\(\?=/.test(fmtMatch[0]), false, 'formatN ainda usa regex O(L^2)');
  const formatN = new Function('integers', `${fmtMatch[0]}; return formatN;`)(new Intl.NumberFormat('pt-BR'));
  assert.equal(formatN('1022117'), '1.022.117');
  const big50k = '1' + '0'.repeat(49998) + '7';
  const t0 = performance.now();
  const formatted = formatN(big50k);
  const dt = performance.now() - t0;
  assert.ok(dt < 50, `formatN(50k) lento demais: ${dt.toFixed(1)} ms`);
  assert.equal(formatted.startsWith('10.000.') && formatted.endsWith('.007'), true);

  for (let i = 0; i < 20; i++) {
    const s = runShor(15n, { mode: 'quantico' });
    assert.equal(s.status, 'factored');
    if (s.modeUsed === 'quantico') {
      assert.equal(typeof s.qubits, 'number', `QFT 15 sem qubits: ${JSON.stringify(s)}`);
    } else {
      assert.equal(s.reason, 'mdc_sorte', `Modo inesperado em N=15: ${JSON.stringify(s)}`);
    }
  }
  console.log(`  [OK] formatN(50k)=${dt.toFixed(2)} ms + QFT 15 (20 runs sem undefined qubits)`);
}

// 10. Regressao de seguranca serve.mjs (URI invalida -> 400, traversal -> 403, headers)
{
  const proc = spawn(process.execPath, [path.join(root, 'serve.mjs')], { stdio: ['ignore', 'pipe', 'pipe'] });
  try {
    const port = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('Timeout ao subir serve.mjs')), 5000);
      proc.stdout.on('data', chunk => {
        const m = chunk.toString().match(/http:\/\/127\.0\.0\.1:(\d+)/);
        if (m) { clearTimeout(timer); resolve(Number(m[1])); }
      });
      proc.on('exit', code => { clearTimeout(timer); reject(new Error(`serve.mjs encerrou (${code})`)); });
    });
    const reqStatus = reqPath => new Promise((resolve, reject) => {
      const req = http.request({ host: '127.0.0.1', port, path: reqPath, method: 'GET' }, res => {
        res.resume();
        res.on('end', () => resolve({ status: res.statusCode, headers: res.headers }));
      });
      req.on('error', reject);
      req.end();
    });
    const ok = await reqStatus('/');
    assert.equal(ok.status, 200);
    assert.equal(ok.headers['x-content-type-options'], 'nosniff');
    assert.equal(ok.headers['referrer-policy'], 'no-referrer');
    const badUri = await reqStatus('/%E0%A4%A');
    assert.equal(badUri.status, 400, `Esperado 400 para URI invalida, veio ${badUri.status}`);
    const trav = await reqStatus('/../README.md');
    assert.equal(trav.status, 403, `Esperado 403 para traversal, veio ${trav.status}`);
    console.log(`  [OK] serve.mjs (porta ${port}): headers OK, /%E0%A4%A -> 400, /../README.md -> 403`);
  } finally {
    proc.kill();
  }
}

// 11. v9.0.0: Auditoria paralela em prime_2048b_ecpp.json e prime_2048b_aprcl.json (Jacobi + Passo 5)
{
  const ecpp2048Json = fs.readFileSync(path.join(certsDir, 'prime_2048b_ecpp.json'), 'utf8');
  const ecpp2048Obj = JSON.parse(ecpp2048Json);
  const totalSteps = ecpp2048Obj.steps.length;
  const slices = 4;
  const base = Math.floor(totalSteps / slices);
  const rem = totalSteps % slices;
  let cursor = 0;
  let checkedSum = 0;
  const t0 = performance.now();
  for (let w = 0; w < slices; w++) {
    const size = base + (w >= slices - rem ? 1 : 0);
    const startIdx = cursor;
    const endIdx = cursor + size;
    cursor = endIdx;
    const res = await verifyEcppChunkWasm(ecpp2048Json, startIdx, endIdx, w === 0);
    assert.equal(res.valid, true, `ECPP 2048b chunk [${startIdx},${endIdx}) falhou: ${res.message}`);
    checkedSum += res.checked;
  }
  const dtEcpp = performance.now() - t0;
  assert.equal(checkedSum, totalSteps, `ECPP 2048b checked (${checkedSum}) != total (${totalSteps})`);
  console.log(`  [OK] ECPP 2048b verify particionado (${slices} fatias, ${checkedSum} passos): ${dtEcpp.toFixed(1)} ms`);

  const aprcl2048Json = fs.readFileSync(path.join(certsDir, 'prime_2048b_aprcl.json'), 'utf8');
  const aprcl2048Obj = JSON.parse(aprcl2048Json);
  const totalChecks = aprcl2048Obj.checks.length;
  const tVal = aprcl2048Obj.t;
  if (full2048b) {
    let cSum = 0;
    cursor = 0;
    const cBase = Math.floor(totalChecks / slices);
    const cRem = totalChecks % slices;
    const t1 = performance.now();
    for (let w = 0; w < slices; w++) {
      const size = cBase + (w >= slices - cRem ? 1 : 0);
      const startIdx = cursor;
      const endIdx = cursor + size;
      cursor = endIdx;
      const res = await verifyAprclChunkExWasm(aprcl2048Json, startIdx, endIdx, w === 0, false);
      assert.equal(res.valid, true, `APR-CL 2048b chunk_ex [${startIdx},${endIdx}) falhou: ${res.message}`);
      cSum += res.checked;
    }
    assert.equal(cSum, totalChecks, `APR-CL 2048b checked (${cSum}) != total (${totalChecks})`);
    const sBase = Math.floor((tVal - 1) / slices);
    const sRem = (tVal - 1) % slices;
    let sCursor = 1;
    for (let w = 0; w < slices; w++) {
      const size = sBase + (w < sRem ? 1 : 0);
      const sStart = sCursor;
      const sEnd = sCursor + size;
      sCursor = sEnd;
      const sr = await verifyAprclStep5ChunkWasm(aprcl2048Json, sStart, sEnd);
      assert.equal(sr.valid, true, `APR-CL 2048b step5 [${sStart},${sEnd}) falhou: ${sr.message}`);
    }
    assert.equal(sCursor, tVal, `APR-CL 2048b step5 cobertura (${sCursor}) != t (${tVal})`);
    const dtAprcl = performance.now() - t1;
    console.log(`  [OK] APR-CL 2048b verify particionado COMPLETO (${slices} fatias, ${cSum} somas + step5 t=${tVal}): ${dtAprcl.toFixed(1)} ms`);
  } else {
    const t1 = performance.now();
    const cRes = await verifyAprclChunkExWasm(aprcl2048Json, 0, 8, false, false);
    assert.equal(cRes.valid, true, `APR-CL 2048b chunk_ex [0,8) falhou: ${cRes.message}`);
    assert.equal(cRes.checked, 8, `Esperado checked=8 em APR-CL 2048b [0,8), veio ${cRes.checked}`);
    const sRes = await verifyAprclStep5ChunkWasm(aprcl2048Json, 1, 8192);
    assert.equal(sRes.valid, true, `APR-CL 2048b step5 [1,8192) falhou: ${sRes.message}`);
    const tampered2048 = aprcl2048Json.replace(/"root_h": (\d)(\d*)/, (_, d0, rest) => `"root_h": ${d0 === '9' ? '8' : Number(d0) + 1}${rest}`);
    assert.notEqual(tampered2048, aprcl2048Json, 'Falha ao adulterar prime_2048b_aprcl.json');
    const badChunk = await verifyAprclChunkExWasm(tampered2048, 0, 8, false, false);
    assert.equal(badChunk.valid, false, 'APR-CL 2048b chunk_ex [0,8) deveria rejeitar adulteracao de 1 digito!');
    const dtAprcl = performance.now() - t1;
    console.log(`  [OK] APR-CL 2048b verify fatia rapida ([0,8) + step5 [1,8192) + tamper): ${dtAprcl.toFixed(1)} ms (use FULL_2048B=1 para 100%)`);
  }
}

// 12. v9.0.0: Provas special em Wasm (Mersenne, Fermat/Pepin, Proth, LLR)
{
  const specialCases = [
    ['M_1279', ((1n << 1279n) - 1n).toString(), 'prime'],
    ['M_19937', ((1n << 19937n) - 1n).toString(), 'prime'],
    ['M_11', ((1n << 11n) - 1n).toString(), 'composite'],
    ['M_23', ((1n << 23n) - 1n).toString(), 'composite'],
    ['M_67', ((1n << 67n) - 1n).toString(), 'composite'],
    ['F_4', ((1n << 16n) + 1n).toString(), 'prime'],
    ['F_5', ((1n << 32n) + 1n).toString(), 'composite'],
    ['Proth_3*2^30+1', (3n * (1n << 30n) + 1n).toString(), 'prime'],
    ['Proth_3*2^16+1', (3n * (1n << 16n) + 1n).toString(), 'composite'],
    ['LLR_3*2^34-1', (3n * (1n << 34n) - 1n).toString(), 'prime'],
    ['LLR_3*2^30-1', (3n * (1n << 30n) - 1n).toString(), 'composite'],
  ];
  for (const [label, nStr, expected] of specialCases) {
    let ticks = 0;
    setWasmProgressHandler((d, t) => { if (d > 0 && t >= d) ticks++; });
    const t0 = performance.now();
    const res = await proveCyclotomicWasm(nStr, 'special');
    const dt = performance.now() - t0;
    setWasmProgressHandler(null);
    assert.equal(res.status, expected, `Special ${label} esperado ${expected}, veio: ${JSON.stringify(res)}`);
    if (expected === 'prime') {
      assert.ok(res.cert_json, `Special ${label} nao emitiu cert_json`);
      const ver = await verifyCertificateWasm(res.cert_json);
      assert.equal(ver.valid, true, `Verify special ${label} falhou: ${ver.message}`);
      if (label === 'M_19937') {
        assert.ok(ticks > 0, 'M_19937 deveria reportar progresso via env.on_progress');
      }
      console.log(`  [OK] Special ${label}: ${dt.toFixed(1)} ms | prime | ticks=${ticks} | verify OK`);
    } else {
      console.log(`  [OK] Special ${label}: ${dt.toFixed(1)} ms | composite (${res.reason})`);
    }
  }
}

// 13. v9.0.0: Testes adversariais (step5_ranges, ecppFinalize, JSON malformado/duplicado em special)
{
  // 13a. Rejeicao de step5_ranges com lacuna e fora de [1, t) em aprclFinalizeWasm
  const n256 = ((1n << 256n) - 189n).toString();
  const plan = await aprclPlanWasm(n256);
  assert.equal(plan.done, false);
  const fullChunk = await aprclJacobiChunkWasm({ n: plan.n, tasks: plan.tasks });
  assert.equal(fullChunk.composite, false);
  // Verifica caminho feliz com step5_ranges completo via aprclStep5ChunkWasm
  const sMid = Math.floor(plan.t / 2);
  const st1 = await aprclStep5ChunkWasm({ n: plan.n, t: plan.t, start_i: 1, end_i: sMid });
  const st2 = await aprclStep5ChunkWasm({ n: plan.n, t: plan.t, start_i: sMid, end_i: plan.t });
  assert.equal(st1.composite, false);
  assert.equal(st2.composite, false);
  const okStep5 = await aprclFinalizeWasm({
    n: plan.n,
    t: plan.t,
    setup_ms: plan.setup_ms,
    jacobi_ms: 1.0,
    step5_ms: 1.0,
    step5_ranges: [[1, sMid], [sMid, plan.t]],
    records: fullChunk.records,
  });
  assert.equal(okStep5.status, 'prime', `step5_ranges completo deveria provar primo: ${JSON.stringify(okStep5)}`);
  // Lacuna [1, 100) + [101, t)
  const gapRes = await aprclFinalizeWasm({
    n: plan.n,
    t: plan.t,
    setup_ms: plan.setup_ms,
    jacobi_ms: 1.0,
    step5_ms: 1.0,
    step5_ranges: [[1, 100], [101, plan.t]],
    records: fullChunk.records,
  });
  assert.notEqual(gapRes.status, 'prime', `step5_ranges com lacuna nao pode retornar prime: ${JSON.stringify(gapRes)}`);
  // Fora de faixa [1, t + 1)
  const oorRes = await aprclFinalizeWasm({
    n: plan.n,
    t: plan.t,
    setup_ms: plan.setup_ms,
    jacobi_ms: 1.0,
    step5_ms: 1.0,
    step5_ranges: [[1, plan.t + 1]],
    records: fullChunk.records,
  });
  assert.notEqual(oorRes.status, 'prime', `step5_ranges fora de [1,t) nao pode retornar prime: ${JSON.stringify(oorRes)}`);

  // 13b. ecppFinalizeWasm: cadeia quebrada, ultimo q != base_prime, base_prime composto e > 64b
  const ecpp256Obj = JSON.parse(fs.readFileSync(path.join(certsDir, 'prime_256b_ecpp.json'), 'utf8'));
  const brokenSteps = structuredClone(ecpp256Obj.steps);
  brokenSteps[0].q = (BigInt(brokenSteps[0].q) + 2n).toString();
  const fBroken = await ecppFinalizeWasm({
    n: ecpp256Obj.n,
    steps: brokenSteps,
    base_prime: ecpp256Obj.base_prime,
    prove_ms: 1.0,
  });
  assert.notEqual(fBroken.status, 'prime', `ecppFinalize deveria rejeitar cadeia quebrada: ${JSON.stringify(fBroken)}`);

  const fBaseMismatch = await ecppFinalizeWasm({
    n: ecpp256Obj.n,
    steps: ecpp256Obj.steps,
    base_prime: (BigInt(ecpp256Obj.base_prime) + 2n).toString(),
    prove_ms: 1.0,
  });
  assert.notEqual(fBaseMismatch.status, 'prime', `ecppFinalize deveria rejeitar q != base_prime: ${JSON.stringify(fBaseMismatch)}`);

  const fBaseComp = await ecppFinalizeWasm({
    n: '91',
    steps: [],
    base_prime: '91',
    prove_ms: 1.0,
  });
  assert.notEqual(fBaseComp.status, 'prime', `ecppFinalize deveria rejeitar base_prime composto: ${JSON.stringify(fBaseComp)}`);

  const bigBase = ((1n << 127n) - 1n).toString();
  const fBaseBig = await ecppFinalizeWasm({
    n: bigBase,
    steps: [],
    base_prime: bigBase,
    prove_ms: 1.0,
  });
  assert.notEqual(fBaseBig.status, 'prime', `ecppFinalize deveria rejeitar base_prime > 64b: ${JSON.stringify(fBaseBig)}`);

  // 13c. JSON malformado / chave duplicada em method: "special"
  const m19937Json = fs.readFileSync(path.join(certsDir, 'prime_19937b_mersenne.json'), 'utf8');
  const dupSpecial = m19937Json.replace(/\}\s*$/, ',\n  "form": "mersenne"\n}');
  const rDupSpec = await verifyCertificateWasm(dupSpecial);
  assert.equal(rDupSpec.valid, false, `special com chave duplicada deveria falhar: ${JSON.stringify(rDupSpec)}`);
  const badJsonSpec = m19937Json.slice(0, m19937Json.length - 10);
  const rBadSpec = await verifyCertificateWasm(badJsonSpec);
  assert.equal(rBadSpec.valid, false, `special malformado deveria falhar: ${JSON.stringify(rBadSpec)}`);
  const trailingSpec = m19937Json + ' garbage';
  const rTrailSpec = await verifyCertificateWasm(trailingSpec);
  assert.equal(rTrailSpec.valid, false, `special com trailing garbage deveria falhar: ${JSON.stringify(rTrailSpec)}`);

  console.log('  [OK] Adversarial: step5_ranges (OK/gap/oor), ecppFinalize (cadeia/mismatch/comp/bigBase), special JSON dup/malformado/trailing');
}

// 14. v9.0.0: Pipeline completo ecppPreflight -> Search -> BuildStep -> Finalize em 2^256 - 189
{
  const n256 = ((1n << 256n) - 189n).toString();
  const t0 = performance.now();
  const pre = await ecppPreflightWasm(n256);
  assert.equal(pre.done, false, `ecppPreflight(256b) deveria retornar done:false: ${JSON.stringify(pre)}`);
  assert.equal(pre.total_discs, 1638, `total_discs esperado 1638, veio ${pre.total_discs}`);
  let cur = pre.n;
  const steps = [];
  let depth = 0;
  while (BigInt(cur).toString(2).length > 64) {
    assert.ok(++depth <= 64, `ECPP 256b excedeu 64 etapas em ${cur}`);
    const search = await ecppSearchChunkWasm({
      n: cur,
      start_idx: 0,
      end_idx: pre.total_discs,
      phase2_budget: false,
    });
    let hits = search.hits || [];
    if (hits.length === 0) {
      const s2 = await ecppSearchChunkWasm({
        n: cur,
        start_idx: 0,
        end_idx: pre.total_discs,
        phase2_budget: true,
      });
      hits = s2.hits || [];
    }
    assert.ok(hits.length > 0, `Sem hits ECPP para ${cur}`);
    hits.sort((a, b) => (b.k_bits - a.k_bits) || (a.deg - b.deg));
    const built = await ecppBuildStepWasm({
      n: cur,
      cands: hits.slice(0, 12).map(h => ({ m: h.m, q: h.q, disc_idx: h.disc_idx })),
    });
    assert.equal(built.found, true, `ecppBuildStep falhou na etapa ${depth}: ${JSON.stringify(built)}`);
    steps.push(built.step);
    cur = built.step.q;
  }
  const proveMs = performance.now() - t0;
  const fin = await ecppFinalizeWasm({
    n: pre.n,
    steps,
    base_prime: cur,
    prove_ms: proveMs,
  });
  assert.equal(fin.status, 'prime', `ecppFinalize(256b) falhou: ${JSON.stringify(fin)}`);
  assert.ok(fin.cert_json, 'ecppFinalize(256b) nao emitiu cert_json');
  const ver = await verifyCertificateWasm(fin.cert_json);
  assert.equal(ver.valid, true, `Verify do cert ECPP multi-step falhou: ${ver.message}`);
  console.log(`  [OK] ECPP pipeline multi-step 256b (${steps.length} etapas, base ${BigInt(cur).toString(2).length}b): ${proveMs.toFixed(1)} ms | verify OK`);
}

// 13. Regressao: todo `type: '...'` emitido por worker.mjs deve ter ouvinte em app.mjs
{
  const workerSrc = fs.readFileSync(path.join(root, 'dist', 'worker.mjs'), 'utf8');
  const appSrc = fs.readFileSync(path.join(root, 'dist', 'app.mjs'), 'utf8');
  const emitted = new Set([...workerSrc.matchAll(/\btype:\s*'([^']+)'/g)].map(m => m[1]));
  const handled = new Set([...appSrc.matchAll(/\bdata\.type\s*===\s*'([^']+)'/g)].map(m => m[1]));
  assert.ok(emitted.size >= 20, `Poucos tipos de mensagem detectados em worker.mjs: ${emitted.size}`);
  const missing = [...emitted].filter(t => !handled.has(t));
  assert.deepEqual(missing, [], `Mensagens emitidas por worker.mjs sem ouvinte em app.mjs: ${missing.join(', ')}`);
  console.log(`  [OK] Contrato Worker<->App: ${emitted.size}/${emitted.size} tipos de mensagem cobertos`);
}

console.log('checks/cyclotomic.mjs: TODAS AS ASSERCOES PASSARAM!');
