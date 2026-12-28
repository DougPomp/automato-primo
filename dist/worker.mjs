import {
  decide,
  observeOrbits,
  preparePolynomialJob,
  runPolynomialShard,
} from './engine.mjs';
import { fastDecide, grhDecide } from './fast.mjs';
import { mapCells } from './mapa.mjs';
import { proveCyclotomicWasm, verifyCertificateWasm } from './cyclotomic_wasm.mjs?v=20';
import {
  runShor,
  recoverRsaFromFactors,
  initSiqsContext,
  createSiqsSieveGenerator,
  solveSiqsRelations,
  formatSiqsShorResult,
  runOrbitStrikeJob,
} from './shor.mjs';

let activeSieveId = 0;
let activePolyId = 0;
let activeOrbitId = 0;

self.onmessage = async ({ data }) => {
  const { id, task = 'primality', n: raw, method } = data;

  if (task === 'siqs_stop') {
    if (activeSieveId === id) activeSieveId = 0;
    return;
  }
  if (task === 'poly_stop') {
    if (activePolyId === id) activePolyId = 0;
    return;
  }
  if (task === 'orbit_stop') {
    if (activeOrbitId === id) activeOrbitId = 0;
    return;
  }

  const started = performance.now();
  let lastUpdate = -Infinity;
  let lastStage = '';
  const progress = (event) => {
    const now = performance.now();
    if (event.stage === lastStage && now - lastUpdate < 100) return;
    lastStage = event.stage;
    lastUpdate = now;
    self.postMessage({ type: 'progress', id, ...event, elapsed: now - started });
  };

  try {
    if (task === 'wasm_verify') {
      progress({ stage: 'Auditando certificado em Rust WebAssembly…' });
      const verification = await verifyCertificateWasm(data.json);
      self.postMessage({
        type: 'cert_verified',
        id,
        verification,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_prove') {
      const n = BigInt(raw);
      let result;
      let orbits = null;
      if (n < 2n) {
        result = { status: 'outside', reason: 'menor_que_dois', details: 'A primalidade está definida para inteiros a partir de 2.', certJson: null };
      } else if (n === 2n) {
        result = { status: 'prime', reason: 'dois', details: '2 é o único número primo par.', certJson: null };
      } else if (n % 2n === 0n) {
        result = { status: 'composite', reason: 'par', details: 'O número é par e maior que 2.', factor: '2', certJson: null };
      } else {
        progress({ stage: 'Calculando escada de órbitas (r = 8 e R_D)' });
        orbits = observeOrbits(n);
        if (orbits.status === 'composite') {
          result = { ...orbits, certJson: null };
        } else {
          const label = method === 'ecpp' ? 'ECPP (420 polinômios de Hilbert)' : method === 'phi-opt' ? 'Ciclotômico Φᵣ assimétrico' : 'APR-CL (Somas de Jacobi)';
          progress({ stage: `Executando ${label} em Rust WebAssembly…` });
          const wasmRes = await proveCyclotomicWasm(n.toString(), method);
          result = {
            status: wasmRes.status,
            reason: wasmRes.reason,
            details: wasmRes.details,
            ...(wasmRes.factor ? { factor: wasmRes.factor } : {}),
            certJson: wasmRes.cert_json || null,
          };
        }
      }
      progress({ stage: 'Calculando os resíduos do mapa' });
      const map = mapCells(n);
      self.postMessage({
        type: 'result',
        id,
        result: {
          ...result,
          ...(orbits ? { orbits } : {}),
          n: n.toString(),
          method,
          map,
          bases: 0,
          elapsed: performance.now() - started,
        },
      });
      return;
    }

    if (task === 'siqs_sieve') {
      activeSieveId = id;
      const ctx = initSiqsContext(raw);
      if (ctx.earlyFactor) {
        activeSieveId = 0;
        self.postMessage({ type: 'siqs_early', id, factor: String(ctx.earlyFactor), kMult: ctx.kMult, fbSize: ctx.fbSize });
        return;
      }
      const gen = createSiqsSieveGenerator(ctx, data.workerIndex ?? 0);
      const channel = new MessageChannel();
      const pump = () => {
        if (activeSieveId !== id) return;
        try {
          const batch = gen.nextBatch(64);
          if (activeSieveId !== id) return;
          self.postMessage({
            type: 'siqs_batch',
            id,
            workerIndex: data.workerIndex ?? 0,
            polys: batch.polys,
            fulls: batch.fulls,
            partials: batch.partials,
            partials2: batch.partials2,
          });
          channel.port2.postMessage(null);
        } catch {
          activeSieveId = 0;
          self.postMessage({ type: 'error', id, details: 'Falha durante a peneira paralela do SIQS.' });
        }
      };
      channel.port1.onmessage = pump;
      pump();
      return;
    }

    if (task === 'siqs_solve') {
      activeSieveId = 0;
      const ctx = initSiqsContext(raw);
      const solved = solveSiqsRelations(ctx, data.payload);
      if (!solved) {
        self.postMessage({ type: 'siqs_retry', id });
        return;
      }
      const shorResult = formatSiqsShorResult(raw, solved, data.cores ?? 2);
      let rsaRecovery = null;
      if (data.rsa?.e && String(data.rsa.n) === shorResult.n) {
        rsaRecovery = recoverRsaFromFactors(
          shorResult.factors[0],
          shorResult.factors[1],
          data.rsa.e,
          data.rsa.cipherBlocks,
          data.rsa.width,
        );
      }
      self.postMessage({
        type: 'result',
        id,
        result: { ...shorResult, rsaRecovery, elapsed: data.totalElapsed ?? (performance.now() - started) },
      });
      return;
    }

    if (task === 'orbit_strike_seed') {
      activeOrbitId = id;
      const hit = runOrbitStrikeJob(raw, data.spec);
      if (activeOrbitId !== id) return;
      if (hit) {
        self.postMessage({ type: 'orbit_hit', id, hit: { ...hit, factor: String(hit.factor) } });
      } else {
        self.postMessage({ type: 'orbit_miss', id });
      }
      return;
    }

    if (task === 'shor') {
      const shorResult = runShor(raw, { mode: data.mode ?? 'auto' }, progress);
      let rsaRecovery = null;
      if (shorResult.status === 'factored' && data.rsa?.e && String(data.rsa.n) === shorResult.n) {
        rsaRecovery = recoverRsaFromFactors(
          shorResult.factors[0],
          shorResult.factors[1],
          data.rsa.e,
          data.rsa.cipherBlocks,
          data.rsa.width,
        );
      }
      self.postMessage({
        type: 'result',
        id,
        result: { ...shorResult, rsaRecovery, elapsed: performance.now() - started },
      });
      return;
    }

    if (task === 'poly_prepare') {
      activePolyId = id;
      const n = BigInt(raw);
      const map = mapCells(n);
      if (n < 2n) {
        self.postMessage({
          type: 'poly_ready',
          id,
          immediate: { status: 'outside', reason: 'menor_que_dois', details: 'A primalidade está definida para inteiros a partir de 2.', n: n.toString(), method, map, bases: 0, elapsed: performance.now() - started },
        });
        return;
      }
      if (n === 2n) {
        self.postMessage({
          type: 'poly_ready',
          id,
          immediate: { status: 'prime', reason: 'dois', details: '2 é o único número primo par.', n: n.toString(), method, map, bases: 0, elapsed: performance.now() - started },
        });
        return;
      }
      if (n % 2n === 0n) {
        self.postMessage({
          type: 'poly_ready',
          id,
          immediate: { status: 'composite', reason: 'par', details: 'O número é par e maior que 2.', factor: '2', n: n.toString(), method, map, bases: 0, elapsed: performance.now() - started },
        });
        return;
      }
      progress({ stage: 'Calculando escada de órbitas (r = 8 e R_D)' });
      const orbits = observeOrbits(n);
      if (orbits.status === 'composite') {
        self.postMessage({
          type: 'poly_ready',
          id,
          immediate: { ...orbits, orbits, n: n.toString(), method, map, bases: 0, elapsed: performance.now() - started },
        });
        return;
      }
      const prep = preparePolynomialJob(n, method, progress);
      if (prep.immediate) {
        self.postMessage({
          type: 'poly_ready',
          id,
          immediate: { ...prep.immediate, orbits, n: n.toString(), method, map, bases: prep.immediate.bases ?? 0, elapsed: performance.now() - started },
        });
        return;
      }
      self.postMessage({ type: 'poly_ready', id, spec: prep.spec, orbits, map });
      return;
    }

    if (task === 'poly_shard') {
      activePolyId = id;
      let shardReported = 0;
      const run = runPolynomialShard(data.spec, data.start, data.end, (ev) => {
        if (activePolyId !== id) return;
        if (ev.stage === 'Testando congruências polinomiais') {
          const delta = ev.done - shardReported;
          shardReported = ev.done;
          if (delta > 0) self.postMessage({ type: 'poly_tick', id, delta });
        } else {
          progress(ev);
        }
      });
      if (activePolyId !== id) return;
      if (run.defect) {
        self.postMessage({ type: 'poly_defect', id, defect: run.defect });
      } else {
        const remaining = (data.end - data.start) - shardReported;
        if (remaining > 0) self.postMessage({ type: 'poly_tick', id, delta: remaining });
        self.postMessage({ type: 'poly_shard_done', id, start: data.start, end: data.end });
      }
      return;
    }

    const n = BigInt(raw);
    let result;
    let orbits = null;
    if (n < 2n) {
      result = { status: 'outside', reason: 'menor_que_dois', details: 'A primalidade está definida para inteiros a partir de 2.' };
    } else if (n === 2n) {
      result = { status: 'prime', reason: 'dois', details: '2 é o único número primo par.' };
    } else if (n % 2n === 0n) {
      result = { status: 'composite', reason: 'par', details: 'O número é par e maior que 2.', factor: '2' };
    } else {
      progress({ stage: 'Calculando escada de órbitas (r = 8 e R_D)' });
      orbits = observeOrbits(n);
      if (orbits.status === 'composite') {
        result = orbits;
      } else if (method === 'rapido') {
        result = fastDecide(n, progress);
      } else if (method === 'grh') {
        result = grhDecide(n, progress);
      } else {
        result = decide(n, method, progress);
      }
    }
    progress({ stage: 'Calculando os resíduos do mapa' });
    const map = mapCells(n);
    self.postMessage({
      type: 'result',
      id,
      result: {
        ...result,
        ...(orbits ? { orbits } : {}),
        n: n.toString(),
        method,
        map,
        bases: result.bases ?? 0,
        elapsed: performance.now() - started,
      },
    });
  } catch (error) {
    const resource = error instanceof RangeError || /allocat|memory|memória|limite|grande demais|índice|recursos/i.test(error?.message ?? '');
    const details = resource
      ? 'O cálculo excedeu os recursos disponíveis neste navegador. Nenhum veredito foi emitido.'
      : 'O cálculo foi interrompido por uma falha. Nenhum veredito foi emitido.';
    self.postMessage({ type: 'error', id, details });
  }
};
