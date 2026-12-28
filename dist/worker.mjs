import {
  decide,
  observeOrbits,
  preparePolynomialJob,
  runPolynomialShard,
} from './engine.mjs';
import { fastDecide, grhDecide } from './fast.mjs';
import { mapCells } from './mapa.mjs';
import {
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
  setWasmProgressHandler,
  setWasmModule,
} from './cyclotomic_wasm.mjs?v=26';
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
let activeAprclId = 0;

self.onmessage = async ({ data }) => {
  const { id, task = 'primality', n: raw, method } = data;
  if (data.wasmModule) {
    setWasmModule(data.wasmModule);
  }
  if (task === 'init_wasm') {
    return;
  }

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
  if (task === 'aprcl_stop') {
    if (activeAprclId === id) activeAprclId = 0;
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

    if (task === 'wasm_verify_ecpp_chunk') {
      const verification = await verifyEcppChunkWasm(
        data.json,
        data.startIdx,
        data.endIdx,
        Boolean(data.checkMetaAndBase),
      );
      self.postMessage({
        type: 'cert_chunk_verified',
        id,
        kind: 'ecpp',
        workerIndex: data.workerIndex ?? 0,
        verification,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_verify_aprcl_chunk') {
      const verification = await verifyAprclChunkWasm(
        data.json,
        data.startIdx,
        data.endIdx,
        Boolean(data.checkMetaAndStep5),
      );
      self.postMessage({
        type: 'cert_chunk_verified',
        id,
        kind: 'aprcl',
        workerIndex: data.workerIndex ?? 0,
        verification,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_verify_aprcl_chunk_ex') {
      const verification = await verifyAprclChunkExWasm(
        data.json,
        data.startIdx,
        data.endIdx,
        Boolean(data.checkMeta),
        Boolean(data.runStep5),
      );
      self.postMessage({
        type: 'cert_chunk_verified',
        id,
        kind: 'aprcl',
        workerIndex: data.workerIndex ?? 0,
        verification,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_verify_aprcl_step5_chunk') {
      const verification = await verifyAprclStep5ChunkWasm(
        data.json,
        data.startI,
        data.endI,
      );
      self.postMessage({
        type: 'cert_step5_chunk_verified',
        id,
        workerIndex: data.workerIndex ?? 0,
        verification,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_ecpp_preflight') {
      const n = BigInt(raw);
      const bits = n > 0n ? n.toString(2).length : 0;
      let orbits = null;
      const map = mapCells(n);
      if (n >= 3n && n % 2n !== 0n && bits <= 4096) {
        progress({ stage: 'Calculando escada de órbitas (r = 8 e R_D)' });
        orbits = observeOrbits(n);
        if (orbits.status === 'composite') {
          self.postMessage({
            type: 'ecpp_preflight_ready',
            id,
            preflight: {
              done: true,
              result: { ...orbits, cert_json: null },
            },
            orbits,
            map,
          });
          return;
        }
      } else if (bits > 4096) {
        orbits = {
          status: 'skipped_large',
          details: 'Camada 0 delegada ao motor Rust Wasm para entrada > 4.096 bits.',
        };
      }
      progress({ stage: 'Preparando busca ECPP (1.638 discriminantes Hilbert + Weber)…' });
      const preflight = await ecppPreflightWasm(n.toString());
      self.postMessage({
        type: 'ecpp_preflight_ready',
        id,
        preflight,
        orbits,
        map,
      });
      return;
    }

    if (task === 'wasm_ecpp_search_chunk') {
      const result = await ecppSearchChunkWasm({
        n: data.n,
        start_idx: data.startIdx,
        end_idx: data.endIdx,
        phase2_budget: Boolean(data.phase2Budget),
      });
      self.postMessage({
        type: 'ecpp_search_done',
        id,
        seq: data.seq,
        workerIndex: data.workerIndex ?? 0,
        result,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_ecpp_build_step') {
      const result = await ecppBuildStepWasm({
        n: data.n,
        cands: data.cands,
      });
      self.postMessage({
        type: 'ecpp_step_built',
        id,
        seq: data.seq,
        result,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_ecpp_finalize') {
      progress({ stage: 'Validando cadeia ECPP e base APR-CL…' });
      const result = await ecppFinalizeWasm({
        n: data.n,
        steps: data.steps,
        base_prime: data.basePrime,
        prove_ms: data.proveMs,
      });
      self.postMessage({
        type: 'ecpp_finalized',
        id,
        result: {
          status: result.status,
          reason: result.reason,
          details: result.details,
          ...(result.factor ? { factor: result.factor } : {}),
          certJson: result.cert_json || null,
          n: data.n,
          method: 'ecpp',
          bases: 0,
        },
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_aprcl_plan') {
      const n = BigInt(raw);
      if (n < 2n) {
        self.postMessage({
          type: 'aprcl_plan_ready',
          id,
          immediate: {
            status: 'outside',
            reason: 'menor_que_dois',
            details: 'A primalidade está definida para inteiros a partir de 2.',
            certJson: null,
            n: n.toString(),
            method: 'aprcl',
            map: mapCells(n),
            bases: 0,
            elapsed: performance.now() - started,
          },
        });
        return;
      }
      if (n === 2n) {
        self.postMessage({
          type: 'aprcl_plan_ready',
          id,
          immediate: {
            status: 'prime',
            reason: 'dois',
            details: '2 é o único número primo par.',
            certJson: null,
            n: n.toString(),
            method: 'aprcl',
            map: mapCells(n),
            bases: 0,
            elapsed: performance.now() - started,
          },
        });
        return;
      }
      if (n % 2n === 0n) {
        self.postMessage({
          type: 'aprcl_plan_ready',
          id,
          immediate: {
            status: 'composite',
            reason: 'par',
            details: 'O número é par e maior que 2.',
            factor: '2',
            certJson: null,
            n: n.toString(),
            method: 'aprcl',
            map: mapCells(n),
            bases: 0,
            elapsed: performance.now() - started,
          },
        });
        return;
      }
      progress({ stage: 'Calculando escada de órbitas (r = 8 e R_D)' });
      const orbits = observeOrbits(n);
      const map = mapCells(n);
      if (orbits.status === 'composite') {
        self.postMessage({
          type: 'aprcl_plan_ready',
          id,
          immediate: {
            ...orbits,
            orbits,
            certJson: null,
            n: n.toString(),
            method: 'aprcl',
            map,
            bases: 0,
            elapsed: performance.now() - started,
          },
        });
        return;
      }
      progress({ stage: 'Planejando somas de Jacobi (APR-CL Wasm)…' });
      const plan = await aprclPlanWasm(n.toString());
      if (plan.done) {
        const r = plan.result;
        self.postMessage({
          type: 'aprcl_plan_ready',
          id,
          immediate: {
            status: r.status,
            reason: r.reason,
            details: r.details,
            ...(r.factor ? { factor: r.factor } : {}),
            certJson: r.cert_json || null,
            orbits,
            n: n.toString(),
            method: 'aprcl',
            map,
            bases: 0,
            elapsed: performance.now() - started,
          },
        });
        return;
      }
      self.postMessage({
        type: 'aprcl_plan_ready',
        id,
        plan,
        orbits,
        map,
      });
      return;
    }

    if (task === 'wasm_aprcl_jacobi_chunk') {
      activeAprclId = id;
      let reported = 0;
      let lastTick = 0;
      setWasmProgressHandler((done, total) => {
        if (activeAprclId !== id) return;
        const delta = done - reported;
        if (delta <= 0) return;
        const now = performance.now();
        if (done < total && done > 1 && now - lastTick < 40) return;
        reported = done;
        lastTick = now;
        self.postMessage({
          type: 'aprcl_tick',
          id,
          workerIndex: data.workerIndex ?? 0,
          delta,
        });
      });
      let chunkRes;
      try {
        chunkRes = await aprclJacobiChunkWasm({
          n: data.n,
          tasks: data.tasks,
        });
      } finally {
        setWasmProgressHandler(null);
      }
      if (activeAprclId !== id) return;
      const expectedTotal = Array.isArray(data.tasks) ? data.tasks.length : 0;
      if (!chunkRes.composite && expectedTotal > reported) {
        self.postMessage({
          type: 'aprcl_tick',
          id,
          workerIndex: data.workerIndex ?? 0,
          delta: expectedTotal - reported,
        });
      }
      self.postMessage({
        type: 'aprcl_chunk_done',
        id,
        workerIndex: data.workerIndex ?? 0,
        result: chunkRes,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_aprcl_step5_chunk') {
      activeAprclId = id;
      let lastTick = 0;
      setWasmProgressHandler((done, total) => {
        if (activeAprclId !== id) return;
        const now = performance.now();
        if (done < total && done > 1 && now - lastTick < 50) return;
        lastTick = now;
        self.postMessage({
          type: 'aprcl_step5_tick',
          id,
          workerIndex: data.workerIndex ?? 0,
          done,
          total,
        });
      });
      let chunkRes;
      try {
        chunkRes = await aprclStep5ChunkWasm({
          n: data.n,
          t: data.t,
          start_i: data.startI,
          end_i: data.endI,
        });
      } finally {
        setWasmProgressHandler(null);
      }
      if (activeAprclId !== id) return;
      self.postMessage({
        type: 'aprcl_step5_chunk_done',
        id,
        workerIndex: data.workerIndex ?? 0,
        result: chunkRes,
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_aprcl_finalize') {
      progress({ stage: 'Finalizando prova APR-CL (Passos 4 e 5)…' });
      const payload = {
        n: data.n,
        t: data.t,
        setup_ms: data.setup_ms,
        jacobi_ms: data.jacobi_ms,
        records: data.records,
      };
      if (Array.isArray(data.step5_ranges)) {
        payload.step5_ranges = data.step5_ranges;
      }
      if (typeof data.step5_ms === 'number') {
        payload.step5_ms = data.step5_ms;
      }
      const wasmRes = await aprclFinalizeWasm(payload);
      self.postMessage({
        type: 'aprcl_finalized',
        id,
        result: {
          status: wasmRes.status,
          reason: wasmRes.reason,
          details: wasmRes.details,
          ...(wasmRes.factor ? { factor: wasmRes.factor } : {}),
          certJson: wasmRes.cert_json || null,
          n: data.n,
          method: 'aprcl',
          bases: 0,
        },
        elapsed: performance.now() - started,
      });
      return;
    }

    if (task === 'wasm_prove') {
      const n = BigInt(raw);
      const bits = n > 0n ? n.toString(2).length : 0;
      let result;
      let orbits = null;
      if (n < 2n) {
        result = { status: 'outside', reason: 'menor_que_dois', details: 'A primalidade está definida para inteiros a partir de 2.', certJson: null };
      } else if (n === 2n) {
        result = { status: 'prime', reason: 'dois', details: '2 é o único número primo par.', certJson: null };
      } else if (n % 2n === 0n) {
        result = { status: 'composite', reason: 'par', details: 'O número é par e maior que 2.', factor: '2', certJson: null };
      } else {
        if (method === 'special' || bits > 4096) {
          orbits = {
            status: 'skipped_large',
            details: 'Camada 0 delegada ao motor Rust Wasm para entrada de forma especial / >4.096 bits.',
          };
        } else {
          progress({ stage: 'Calculando escada de órbitas (r = 8 e R_D)' });
          orbits = observeOrbits(n);
        }
        if (orbits.status === 'composite') {
          result = { ...orbits, certJson: null };
        } else {
          const label = method === 'special'
            ? 'Formas Especiais (Mersenne / Proth / Pépin / LLR)'
            : method === 'ecpp'
              ? 'ECPP (1.638 discriminantes Hilbert + Weber)'
              : method === 'phi-opt'
                ? 'Ciclotômico Φᵣ assimétrico'
                : 'APR-CL (Somas de Jacobi)';
          progress({ stage: `Executando ${label} em Rust WebAssembly…` });
          let lastTick = 0;
          setWasmProgressHandler((done, total) => {
            const now = performance.now();
            if (done < total && done > 1 && now - lastTick < 50) return;
            lastTick = now;
            self.postMessage({
              type: 'progress',
              id,
              stage: `${label} (Rust Wasm)`,
              done,
              total,
              elapsed: now - started,
            });
          });
          let wasmRes;
          try {
            wasmRes = await proveCyclotomicWasm(n.toString(), method);
          } finally {
            setWasmProgressHandler(null);
          }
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
