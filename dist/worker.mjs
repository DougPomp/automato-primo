import { decide, observeR8 } from './engine.mjs';
import { fastDecide, grhDecide } from './fast.mjs';
import { mapCells } from './mapa.mjs';
import {
  runShor,
  recoverRsaFromFactors,
  initSiqsContext,
  createSiqsSieveGenerator,
  solveSiqsRelations,
  formatSiqsShorResult,
} from './shor.mjs';

let activeSieveId = 0;

self.onmessage = ({ data }) => {
  const { id, task = 'primality', n: raw, method } = data;

  if (task === 'siqs_stop') {
    if (activeSieveId === id) activeSieveId = 0;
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
        } catch (err) {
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

    const n = BigInt(raw);
    let result;
    if (n < 2n) {
      result = { status: 'outside', reason: 'menor_que_dois', details: 'A primalidade está definida para inteiros a partir de 2.' };
    } else if (n === 2n) {
      result = { status: 'prime', reason: 'dois', details: '2 é o único número primo par.' };
    } else if (n % 2n === 0n) {
      result = { status: 'composite', reason: 'par', details: 'O número é par e maior que 2.', factor: '2' };
    } else if (method === 'rapido' && n >= (1n << 64n)) {
      result = fastDecide(n, progress);
    } else if (method === 'grh' && n >= (1n << 64n)) {
      result = grhDecide(n, progress);
    } else {
      progress({ stage: 'Calculando o observador r = 8' });
      const observation = observeR8(n);
      if (observation.status === 'composite') result = observation;
      else if (method === 'rapido') result = fastDecide(n, progress);
      else if (method === 'grh') result = grhDecide(n, progress);
      else result = decide(n, method, progress);
    }
    progress({ stage: 'Calculando os resíduos do mapa' });
    const map = mapCells(n);
    self.postMessage({ type: 'result', id, result: {
      ...result, n: n.toString(), method, map, bases: result.bases ?? 0, elapsed: performance.now() - started,
    } });
  } catch (error) {
    const resource = error instanceof RangeError || /allocat|memory|memória|limite|grande demais|índice|recursos/i.test(error?.message ?? '');
    const details = resource
      ? 'O cálculo excedeu os recursos disponíveis neste navegador. Nenhum veredito foi emitido.'
      : 'O cálculo foi interrompido por uma falha. Nenhum veredito foi emitido.';
    self.postMessage({ type: 'error', id, details });
  }
};
