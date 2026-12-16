import { drawPascal, renderOrbitGeometry } from './mapa.mjs';
import { formatPolynomialPrimeResult } from './engine.mjs';
import {
  buildRsaKey,
  encryptTextRsa,
  generateRsaPair,
  initSiqsContext,
  createSiqsAggregator,
  formatSiqsShorResult,
  formatOrbitShorResult,
  recoverRsaFromFactors,
} from './shor.mjs';
import { fastDecide } from './fast.mjs';

const $ = id => document.getElementById(id);
const form = $('test-form');
const input = $('number');
const methodSelect = $('method');
const history = [];
const integers = new Intl.NumberFormat('pt-BR');
const methods = {
  rapido: 'Teste rápido',
  grh: 'Miller–Bach · GRH (2026)',
  ciclotomico: 'Ciclotômico Φᵣ · Lenstra',
  reciprocos: 'Pares recíprocos',
  aks: 'AKS clássico',
  sinais: 'Sinais opostos',
};
const statusText = {
  prime: 'Primo', probable: 'Provavelmente primo', composite: 'Composto', outside: 'Fora do domínio',
  running: 'Calculando', cancelled: 'Cancelado', error: 'Cálculo interrompido',
};
const statusIcon = { prime: 'prime', composite: 'composite', running: 'clock' };
const presetButtons = [...document.querySelectorAll('[data-example]')];
const rsaPresetButtons = [...document.querySelectorAll('[data-rsa]')];

let workerPool = [];
let activeJob = null;
let clock = null;
let nextRunId = 0;

let currentRsa = null;
let secretVisible = false;
let lastShorVisual = null;

function formatN(n) {
  return integers.format(BigInt(n));
}

function duration(ms) {
  if (ms < 0.1) return '< 0,1 ms';
  const seconds = ms >= 1000;
  const value = seconds ? ms / 1000 : ms;
  return value.toLocaleString('pt-BR', { maximumFractionDigits: seconds || ms < 10 ? 1 : 0 }) + (seconds ? ' s' : ' ms');
}

function parseInteger(text) {
  const value = text.trim();
  if (!/^[+-]?(?:\d+|\d{1,3}(?:\.\d{3})+)$/.test(value)) {
    throw new Error('Digite um inteiro em formato decimal. Exemplos: 35, −7 ou 15.841.');
  }
  return BigInt(value.replaceAll('.', '')).toString();
}

/* ==================== NAVEGAÇÃO ENTRE ABAS ==================== */
function switchTab(tab) {
  const isShor = tab === 'shor';
  $('view-primality').hidden = isShor;
  $('view-shor').hidden = !isShor;
  $('nav-primality').classList.toggle('nav-current', !isShor);
  $('nav-shor').classList.toggle('nav-current', isShor);
  if (isShor) {
    $('nav-primality').removeAttribute('aria-current');
    $('nav-shor').setAttribute('aria-current', 'page');
    requestAnimationFrame(() => drawShorVisual(lastShorVisual));
  } else {
    $('nav-shor').removeAttribute('aria-current');
    $('nav-primality').setAttribute('aria-current', 'page');
  }
}

$('nav-primality').addEventListener('click', () => switchTab('primality'));
$('nav-shor').addEventListener('click', () => switchTab('shor'));
$('brand-home').addEventListener('click', event => {
  event.preventDefault();
  switchTab('primality');
});

/* ==================== WORKER COMPARTILHADO ==================== */
function finishRun() {
  clearInterval(clock);
  clock = null;
  activeJob = null;
  runButton(false);
  shorRunButton(false);
}

function stopParallelSignals(id) {
  for (const w of workerPool) {
    try { w.postMessage({ id, task: 'siqs_stop' }); } catch {}
    try { w.postMessage({ id, task: 'poly_stop' }); } catch {}
    try { w.postMessage({ id, task: 'orbit_stop' }); } catch {}
  }
}

function destroyWorker() {
  for (const w of workerPool) {
    try { w.terminate(); } catch {}
  }
  workerPool = [];
}

function abortActive() {
  if (activeJob) {
    if (activeJob.parallel) stopParallelSignals(activeJob.id);
    destroyWorker();
  }
  finishRun();
}

function stopActive(state, details, killWorker = true) {
  const job = activeJob;
  if (!job) return;
  if (job.parallel) stopParallelSignals(job.id);
  if (killWorker) destroyWorker();
  finishRun();
  const elapsed = duration(performance.now() - job.started);
  if (job.kind === 'primality') {
    panel(state, job.n, details);
    evidence();
    $('result-method').textContent = methods[job.method];
    $('duration').textContent = elapsed;
    blankMap(job.n, state === 'cancelled' ? 'Cálculo cancelado.' : 'Mapa indisponível para esta execução.');
  } else {
    shorPanel(state, job.n, state === 'cancelled' ? 'Cancelado' : 'Interrompido', details, 'info');
    $('shor-duration').textContent = elapsed;
  }
}

function handleWorkerMessage(worker, { data }) {
  if (!workerPool.includes(worker) || !activeJob || data.id !== activeJob.id) return;

  if (data.type === 'siqs_early') {
    const job = activeJob;
    stopParallelSignals(job.id);
    const shorResult = formatSiqsShorResult(job.n, {
      factor: BigInt(data.factor),
      polys: 1,
      relations: 1,
      partials: 0,
      fbSize: data.fbSize ?? 1,
      kMult: data.kMult ?? 1,
      sieveKB: 0,
      historyBars: [],
    }, job.cores);
    let rsaRecovery = null;
    if (job.rsa?.e && String(job.rsa.n) === shorResult.n) {
      rsaRecovery = recoverRsaFromFactors(shorResult.factors[0], shorResult.factors[1], job.rsa.e, job.rsa.cipherBlocks, job.rsa.width);
    }
    finishRun();
    showShorResult({ ...shorResult, rsaRecovery, elapsed: performance.now() - job.started });
    return;
  }

  if (data.type === 'siqs_batch' && activeJob.agg && !activeJob.solving) {
    const job = activeJob;
    job.agg.ingest(data.polys, data.fulls, data.partials, data.partials2);
    const now = performance.now();
    if (now - job.lastUiUpdate >= 100) {
      job.lastUiUpdate = now;
      const sec = Math.max(0.05, (now - job.started) / 1000);
      const rate = Math.round(job.agg.polys / sec);
      const rels = Math.min(job.agg.relationsCount, job.agg.needed);
      const pct = ((rels / job.agg.needed) * 100).toFixed(1);
      $('shor-description').textContent =
        `SIQS (${job.cores} threads) · ${formatN(rels)}/${formatN(job.agg.needed)} (${pct}%) · ${formatN(job.agg.polys)} pol (${formatN(rate)}/s)`;
    }
    if (job.agg.ready()) {
      job.solving = true;
      stopParallelSignals(job.id);
      $('shor-description').textContent = `SIQS Paralelo (${job.cores} núcleos) · eliminando matriz binária em GF(2)…`;
      workerPool[0].postMessage({
        id: job.id,
        task: 'siqs_solve',
        n: job.n,
        cores: job.cores,
        rsa: job.rsa,
        totalElapsed: performance.now() - job.started,
        payload: job.agg.exportPayload(),
      });
    }
    return;
  }

  if (data.type === 'siqs_retry' && activeJob.agg) {
    const job = activeJob;
    job.agg.expandNeeded(16);
    job.solving = false;
    job.retryRound = (job.retryRound ?? 0) + 1;
    for (let w = 0; w < job.cores; w++) {
      workerPool[w].postMessage({
        id: job.id,
        task: 'siqs_sieve',
        n: job.n,
        workerIndex: job.retryRound * job.cores + w,
      });
    }
    return;
  }

  if (data.type === 'orbit_hit' && activeJob.orbit) {
    const job = activeJob;
    stopParallelSignals(job.id);
    const shorResult = formatOrbitShorResult(job.n, data.hit, [], job.orbit.workers);
    let rsaRecovery = null;
    if (job.rsa?.e) {
      rsaRecovery = recoverRsaFromFactors(shorResult.factors[0], shorResult.factors[1], job.rsa.e, job.rsa.cipherBlocks, job.rsa.width);
    }
    const elapsed = performance.now() - job.started;
    finishRun();
    showShorResult({ ...shorResult, rsaRecovery, elapsed });
    return;
  }

  if (data.type === 'orbit_miss' && activeJob.orbit) {
    const job = activeJob;
    job.orbit.remaining--;
    if (job.orbit.remaining <= 0) {
      job.orbit = null;
      if (job.mode === 'orbita') {
        const bits = BigInt(job.n).toString(2).length;
        const elapsed = performance.now() - job.started;
        finishRun();
        showShorResult({
          status: 'not_vulnerable',
          reason: 'orbita_sem_vulnerabilidade',
          modeUsed: 'orbita_automato',
          n: job.n,
          steps: [`Escada R_D · Williams p+1 e Pollard p−1 concluídos em ${bits} bits (${job.cores} núcleos): nenhuma vulnerabilidade p±1/defeito detectada.`],
          details: `Chave forte (${bits} bits): nenhuma vulnerabilidade p ± 1 ou defeito de órbita até B₂. Use "Automático" para acionar o crivo SIQS.`,
          elapsed,
        });
        return;
      }
      launchParallelSiqs(job);
    }
    return;
  }

  if (data.type === 'poly_ready' && activeJob.kind === 'primality') {
    const job = activeJob;
    if (data.immediate) {
      finishRun();
      const res = data.immediate;
      showResult(res);
      const earlier = history.findIndex(h => h.n === res.n && h.method === res.method);
      if (earlier >= 0) history.splice(earlier, 1);
      history.unshift(res);
      history.splice(5);
      showHistory();
      return;
    }
    const { spec, orbits, map } = data;
    const maxWorkers = Math.min(navigator.hardwareConcurrency || 4, 16, spec.total);
    const workers = spec.total >= 8 ? Math.max(1, maxWorkers) : 1;
    job.poly = { spec, orbits, map, workers, done: 0, remainingShards: workers };
    job.parallel = workers > 1;
    const pool = ensureWorkerPool(workers);
    const step = Math.ceil(spec.total / workers);
    $('result-description').textContent = `Distribuindo ${formatN(spec.total)} bases em ${workers} ${workers === 1 ? 'núcleo' : 'núcleos'} (r = ${spec.r})…`;
    for (let w = 0; w < workers; w++) {
      const start = w * step;
      const end = Math.min(spec.total, start + step);
      if (start >= end) {
        job.poly.remainingShards--;
        continue;
      }
      pool[w].postMessage({ id: job.id, task: 'poly_shard', spec, start, end });
    }
    return;
  }

  if (data.type === 'poly_tick' && activeJob.poly) {
    const p = activeJob.poly;
    p.done = Math.min(p.spec.total, p.done + data.delta);
    $('result-description').textContent =
      `${p.spec.cyclotomic ? `Ciclotômico Φ_${p.spec.r}` : `Anel r = ${p.spec.r}`} (${p.workers} núcleos) · ${formatN(p.done)} de ${formatN(p.spec.total)} bases`;
    return;
  }

  if (data.type === 'poly_defect' && activeJob.poly) {
    const job = activeJob;
    const p = job.poly;
    stopParallelSignals(job.id);
    const res = {
      ...data.defect,
      orbits: p.orbits,
      n: String(p.spec.n),
      method: job.method,
      map: p.map,
      workers: p.workers,
      elapsed: performance.now() - job.started,
    };
    finishRun();
    showResult(res);
    const earlier = history.findIndex(h => h.n === res.n && h.method === res.method);
    if (earlier >= 0) history.splice(earlier, 1);
    history.unshift(res);
    history.splice(5);
    showHistory();
    return;
  }

  if (data.type === 'poly_shard_done' && activeJob.poly) {
    const job = activeJob;
    const p = job.poly;
    p.remainingShards--;
    if (p.remainingShards <= 0) {
      const primeCore = formatPolynomialPrimeResult(p.spec, p.workers);
      const res = {
        ...primeCore,
        orbits: p.orbits,
        n: String(p.spec.n),
        method: job.method,
        map: p.map,
        elapsed: performance.now() - job.started,
      };
      finishRun();
      showResult(res);
      const earlier = history.findIndex(h => h.n === res.n && h.method === res.method);
      if (earlier >= 0) history.splice(earlier, 1);
      history.unshift(res);
      history.splice(5);
      showHistory();
    }
    return;
  }

  if (data.type === 'progress') {
    const count = data.total === undefined ? '' : ` · ${formatN(data.done)} de ${formatN(data.total)}`;
    if (activeJob.kind === 'primality') {
      $('result-description').textContent = data.stage + count;
    } else {
      $('shor-description').textContent = data.stage + count;
    }
  } else if (data.type === 'error') {
    stopActive('error', data.details, false);
  } else if (data.type === 'result') {
    const kind = activeJob.kind;
    const { result } = data;
    finishRun();
    if (kind === 'primality') {
      showResult(result);
      const earlier = history.findIndex(h => h.n === result.n && h.method === result.method);
      if (earlier >= 0) history.splice(earlier, 1);
      history.unshift(result);
      history.splice(5);
      showHistory();
    } else {
      showShorResult(result);
    }
  }
}

function ensureWorkerPool(count = 1) {
  while (workerPool.length < count) {
    const worker = new Worker(new URL('./worker.mjs?v=17', import.meta.url), { type: 'module' });
    worker.addEventListener('message', event => handleWorkerMessage(worker, event));
    const interrupted = () => {
      if (workerPool.includes(worker) && activeJob) {
        stopActive('error', 'O navegador interrompeu a execução. Nenhum veredito foi emitido.', true);
      } else {
        destroyWorker();
      }
    };
    worker.addEventListener('error', interrupted);
    worker.addEventListener('messageerror', interrupted);
    workerPool.push(worker);
  }
  return workerPool;
}

function ensureWorker() {
  return ensureWorkerPool(1)[0];
}

/* ==================== ABA 1: PRIMALIDADE ==================== */
function syncPresets(currentN = null) {
  for (const button of presetButtons) {
    button.setAttribute('aria-pressed', String(currentN !== null && button.dataset.example === currentN));
  }
}

function currentInputBits() {
  try {
    const val = BigInt(parseInteger(input.value.replace(/^\s*−/, '-')));
    return val > 0n ? val.toString(2).length : 0;
  } catch {
    return 0;
  }
}

function updateHint() {
  const m = methodSelect.value;
  if (m === 'rapido') {
    $('method-hint').textContent = 'Escada de órbitas (r = 8 e R_D) + resultado exato até 64 bits. Acima disso, 32 rodadas aleatórias ou Lucas–Lehmer.';
    return;
  }
  if (m === 'grh') {
    $('method-hint').textContent = 'Prova determinística polinomial sem sorteio (teorema de Miller–Bach até 2·ln²N sob a Hipótese de Riemann Generalizada).';
    return;
  }
  const bits = currentInputBits();
  if (m === 'ciclotomico') {
    const est = bits > 48
      ? ` ⚠ Alto custo (${bits} bits): prova incondicional em JS pode levar minutos ou horas; prefira "Teste rápido" (exato ≤ 64b), "Miller–Bach · GRH" ou --automato na GPU.`
      : bits >= 35
        ? ` Aviso (${bits} bits): prova incondicional pode levar dezenas de segundos; use "Teste rápido" ou "Miller–Bach · GRH" para resposta imediata.`
        : bits >= 25
          ? ` Estimativa (${bits} bits): ~0,5–3 s em paralelo no navegador.`
          : bits > 0
            ? ` Estimativa (${bits} bits): instantâneo (< 0,2 s).`
            : '';
    $('method-hint').textContent = 'Anel ciclotômico irredutível Φᵣ(X) + cota de Lenstra + Pares Recíprocos em múltiplos núcleos do navegador.' + est;
    return;
  }
  const est = bits > 28
    ? ` ⚠ Alto custo (${bits} bits): o anel Xʳ − 1 cresce rápido e pode levar minutos ou horas; prefira "Ciclotômico Φᵣ", "Teste rápido" ou "Miller–Bach · GRH".`
    : bits >= 19
      ? ` Aviso (${bits} bits): o anel Xʳ − 1 pode levar vários segundos a minutos; "Ciclotômico Φᵣ" é até 24× mais compacto.`
      : bits > 0
        ? ` Estimativa (${bits} bits): rápido (< 1 s).`
        : '';
  $('method-hint').textContent = 'Prova exata incondicional distribuída em paralelo pelos núcleos do navegador.' + est;
}

function clearError() {
  $('input-error').textContent = '';
  $('input-error').hidden = true;
  input.removeAttribute('aria-invalid');
}

function runButton(running) {
  $('run').dataset.running = String(running);
  $('run-label').textContent = running ? 'Cancelar' : 'Executar teste';
  $('run-icon').setAttribute('href', running ? '#i-stop' : '#i-play');
  $('run').setAttribute('aria-label', running ? 'Cancelar o cálculo em andamento' : 'Executar teste');
}

function panel(state, n, description) {
  $('result-panel').dataset.state = state;
  $('result-panel').setAttribute('aria-busy', String(state === 'running'));
  $('verdict').textContent = statusText[state];
  $('result-n').textContent = 'N = ' + formatN(n);
  $('result-description').textContent = description;
  $('result-icon').setAttribute('href', '#i-' + (statusIcon[state] ?? 'info'));
  $('switch-fast').hidden = state !== 'running' || activeJob?.method === 'rapido';
}

function evidence(text = '') {
  $('evidence').textContent = text;
  $('evidence').hidden = !text;
}

function blankMap(n, summary) {
  $('cell-grid').replaceChildren();
  $('cell-info').textContent = '';
  $('map-n').textContent = 'N = ' + formatN(n);
  $('map-summary').textContent = summary;
  renderOrbitGeometry($('orbit-svg'), String(n), null);
  $('orbit-tag').textContent = 'r = 8 · R_D';
  $('orbit-summary').textContent = 'Calculando a trajetória modular nas órbitas...';
}

function renderMap(n, map) {
  const grid = $('cell-grid');
  grid.replaceChildren();
  $('map-n').textContent = 'N = ' + formatN(n);
  if (map.cells.length === 0) {
    $('map-summary').textContent = 'Não há coeficientes internos para esta entrada.';
    $('cell-info').textContent = '';
    return;
  }
  const count = map.cells.length;
  const total = formatN(map.total);
  const active = map.cells.filter(c => c.value !== '0').length;
  const scope = map.truncated
    ? `Primeiras ${count} de ${total} células`
    : count === 1 ? '1 célula de 1' : `${count} de ${total} células`;
  const activity = active ? `${active} ${active === 1 ? 'ativa' : 'ativas'}` : 'todos os resíduos exibidos são zero';
  $('map-summary').textContent = `${scope} · ${activity}.`;
  let selected;
  function select(button, cell) {
    if (selected) {
      selected.classList.remove('selected');
      selected.setAttribute('aria-pressed', 'false');
    }
    selected = button;
    button.classList.add('selected');
    button.setAttribute('aria-pressed', 'true');
    $('cell-info').textContent = `Célula ${cell.index} · resíduo ${formatN(cell.value)}${map.first?.index === cell.index ? ' · primeira ativa' : ''}`;
  }
  let initial;
  const cells = document.createDocumentFragment();
  for (const cell of map.cells) {
    const button = document.createElement('button');
    const first = map.first?.index === cell.index;
    button.type = 'button';
    button.className = 'cell';
    if (cell.value !== '0') button.classList.add('active');
    if (first) button.classList.add('first');
    button.setAttribute('aria-label', `Célula ${cell.index}, resíduo ${formatN(cell.value)}${first ? ', primeira ativa' : ''}`);
    button.setAttribute('aria-pressed', 'false');
    button.textContent = cell.value.length > 4 ? cell.value.slice(0, 3) + '…' : cell.value;
    button.title = button.getAttribute('aria-label');
    button.addEventListener('click', () => select(button, cell));
    button.addEventListener('focus', () => select(button, cell));
    if (first || (!map.first && cell.index === 1)) initial = [button, cell];
    cells.append(button);
  }
  grid.append(cells);
  if (initial) select(...initial);
}

function methodLabel(result) {
  if (result.reason === 'mr64') return 'Miller–Rabin · 64 bits';
  if (result.reason === 'mr32') return 'Miller–Rabin · bases aleatórias';
  if (result.reason === 'miller_bach_grh' || result.reason === 'grh_witness' || result.reason === 'grh_divisor') return 'Miller–Bach · GRH';
  if (result.reason === 'lucas_lehmer') return 'Lucas–Lehmer';
  if (result.reason === 'fast_small') return 'Verificação direta';
  if (result.reason === 'residuo_r8') return result.factor ? 'Órbita r = 8 · Fator MDC' : 'Observador r = 8';
  if (result.reason === 'residuo_orbita_d' || result.reason === 'divisor_orbita_d') return 'Órbita Ortogonal R_D';
  if (result.reason === 'potencia_perfeita_orbita') return 'Quadrado Perfeito · Órbita';
  if (result.reason === 'congruencias_ciclotomicas') return result.workers > 1 ? `Ciclotômico Φᵣ · ${result.workers} núcleos` : 'Ciclotômico Φᵣ · Lenstra';
  if (['dois', 'par', 'menor_que_dois'].includes(result.reason)) return 'Verificação direta';
  return methods[result.method] ?? 'Autômato Primo';
}

function showResult(result) {
  const { status, n, details, map } = result;
  panel(status, n, details);
  evidence();
  if (status === 'composite') {
    const value = BigInt(n);
    const candidate = BigInt(map.first?.index ?? result.factor ?? 0);
    if (candidate > 1n && candidate < value && value % candidate === 0n) {
      evidence(`${formatN(n)} = ${formatN(candidate)} × ${formatN(value / candidate)}`);
    }
  }
  $('duration').textContent = duration(result.elapsed);
  $('result-method').textContent = methodLabel(result);
  renderMap(n, map);
  renderOrbitGeometry($('orbit-svg'), n, result);
  const tagParts = ['r = 8'];
  if (result.orbits?.rd?.d) tagParts.push(`R_D (D=${result.orbits.rd.d})`);
  if (result.r && result.r !== 8) tagParts.push(result.reason === 'congruencias_ciclotomicas' ? `Φ_${result.r}` : `r = ${result.r}`);
  $('orbit-tag').textContent = tagParts.join(' · ');
  $('orbit-summary').textContent = result.orbits?.details || details;
}

function showHistory() {
  const list = $('history');
  list.replaceChildren();
  $('history-empty').hidden = history.length > 0;
  $('clear-history').disabled = history.length === 0;
  for (const result of history) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'history-item';
    button.dataset.state = result.status;
    for (const [style, text] of [
      ['n', formatN(result.n)], ['status', statusText[result.status]], ['meta', methodLabel(result) + ' · ' + duration(result.elapsed)],
    ]) {
      const span = document.createElement('span');
      span.className = 'history-' + style;
      span.textContent = text;
      button.append(span);
    }
    button.addEventListener('click', () => {
      abortActive();
      clearError();
      input.value = formatN(result.n);
      syncPresets(result.n);
      methodSelect.value = result.method;
      updateHint();
      showResult(result);
    });
    list.append(button);
  }
}

function startPrimality() {
  let n;
  try {
    n = parseInteger(input.value.replace(/^\s*−/, '-'));
  } catch (error) {
    $('input-error').textContent = error.message;
    $('input-error').hidden = false;
    input.setAttribute('aria-invalid', 'true');
    input.focus();
    return;
  }
  abortActive();
  clearError();
  syncPresets(n);
  const method = methodSelect.value;
  const id = ++nextRunId;
  activeJob = { id, kind: 'primality', n, method, started: performance.now() };
  panel('running', n, 'Iniciando o cálculo local…');
  evidence();
  $('duration').textContent = '…';
  $('result-method').textContent = methods[method];
  blankMap(n, 'Aguardando os resíduos desta execução.');
  runButton(true);
  clock = setInterval(() => {
    if (activeJob?.kind === 'primality') $('duration').textContent = duration(performance.now() - activeJob.started);
  }, 500);
  try {
    const useMultiWorker = ['ciclotomico', 'reciprocos', 'aks', 'sinais'].includes(method);
    ensureWorker().postMessage({ id, task: useMultiWorker ? 'poly_prepare' : 'primality', n, method });
  } catch {
    stopActive('error', 'O navegador não conseguiu iniciar o cálculo local. Nenhum veredito foi emitido.', true);
  }
}

form.addEventListener('submit', event => {
  event.preventDefault();
  if (activeJob?.kind === 'primality') stopActive('cancelled', 'Você cancelou o cálculo antes do veredito.', true);
  else startPrimality();
});
input.addEventListener('input', () => {
  clearError();
  try {
    syncPresets(parseInteger(input.value.replace(/^\s*−/, '-')));
  } catch {
    syncPresets(null);
  }
  updateHint();
});
methodSelect.addEventListener('change', updateHint);
$('switch-fast').addEventListener('click', () => {
  if (activeJob?.kind !== 'primality') return;
  input.value = formatN(activeJob.n);
  methodSelect.value = 'rapido';
  updateHint();
  startPrimality();
});
presetButtons.forEach(button => button.addEventListener('click', () => {
  input.value = formatN(button.dataset.example);
  updateHint();
  startPrimality();
}));
$('clear-history').addEventListener('click', () => {
  history.length = 0;
  showHistory();
});

/* ==================== ABA 2: LABORATÓRIO RSA & SHOR ==================== */
function updateShorHint() {
  const mode = $('shor-mode').value;
  $('shor-hint').textContent = mode === 'quantico'
    ? 'Simula o vetor de estado completo da QFT (exige memória O(N²), disponível até N = 1.023).'
    : mode === 'emulador'
      ? 'Usa tabela Baby-Step Giant-Step na memória para encontrar o período até 40 bits.'
      : mode === 'chunks'
        ? 'Processa blocos sequenciais com memória constante O(1) (0 KB de tabela): ótimo até ~72 bits.'
        : mode === 'orbita'
          ? 'Executa a Escada de Órbitas (r = 8 × R_D) + Williams p+1 (estágios 1+2 no anel R_D) e Pollard p−1 em paralelo: quebra chaves 256–1024+ bits p±1 suaves em milissegundos.'
          : mode === 'mpqs'
            ? 'Pré-golpe em Órbita R_D + SIQS Wasm SIMD 128-bit paralelo em múltiplos núcleos.'
            : 'Escolhe automaticamente: QFT (≤ 10b), BSGS (≤ 34b), Chunks (≤ 72b), Pré-golpe em Órbitas R_D (milissegundos em p±1/defeito até 1024+ bits) e SIQS Wasm SIMD.';
}

function syncRsaPresets(pStr, qStr) {
  const key = `${pStr},${qStr}`;
  const rev = `${qStr},${pStr}`;
  for (const btn of rsaPresetButtons) {
    btn.setAttribute('aria-pressed', String(btn.dataset.rsa === key || btn.dataset.rsa === rev));
  }
}

function renderSecretState() {
  if (!currentRsa) return;
  const out = $('rsa-private-out');
  if (secretVisible) {
    out.textContent = `p = ${formatN(currentRsa.p)} · q = ${formatN(currentRsa.q)} · d = ${formatN(currentRsa.d)}`;
    out.classList.remove('muted-val');
    $('toggle-secret').textContent = 'Ocultar segredo';
  } else {
    out.textContent = 'Oculta para simular o atacante';
    out.classList.add('muted-val');
    $('toggle-secret').textContent = 'Revelar segredo';
  }
}

function resetShorPendingState(n) {
  abortActive();
  shorPanel('outside', n, 'Cadeado fechado', 'Pacote cifrado pronto. Clique em “Quebrar com Shor” para iniciar o ataque e tentar recuperar a mensagem.', 'lock');
  $('shor-duration').textContent = '—';
  $('shor-factors').hidden = true;
  $('shor-unlocked').hidden = true;
  $('shor-method-out').textContent = 'Aguardando ataque';
  $('shor-vis-tag').textContent = `N = ${formatN(n)}`;
  $('shor-vis-summary').textContent = 'O gráfico será preenchido quando você executar o ataque em “Quebrar com Shor”.';
  $('shor-vis-info').textContent = 'Segredo protegido até o início do ataque.';
  $('shor-steps').replaceChildren();
  drawShorVisual(null);
}

function refreshRsaLock(resetAttackView = true) {
  $('rsa-error').hidden = true;
  $('rsa-error').textContent = '';
  try {
    const p = parseInteger($('rsa-p').value);
    const q = parseInteger($('rsa-q').value);
    const key = buildRsaKey(p, q);
    const msg = $('rsa-msg').value || 'RSA';
    const enc = encryptTextRsa(msg, key.n, key.e);
    currentRsa = { ...key, message: msg, ...enc };
    syncRsaPresets(key.p, key.q);
    $('rsa-public-out').textContent = `N = ${formatN(key.n)} (${key.bits} bits) · e = ${formatN(key.e)}`;
    const preview = enc.cipherBlocks.slice(0, 12).map(formatN).join(', ');
    $('rsa-cipher-out').textContent = enc.cipherBlocks.length > 0
      ? `[${preview}${enc.cipherBlocks.length > 12 ? ', …' : ''}]`
      : '—';
    $('rsa-cipher-meta').textContent = enc.mode === 'packed'
      ? `${enc.cipherBlocks.length} ${enc.cipherBlocks.length === 1 ? 'bloco' : 'blocos'} · até ${enc.blockBytes} B/bloco + salt ${enc.saltBytes}B`
      : `${enc.cipherBlocks.length} ${enc.cipherBlocks.length === 1 ? 'bloco' : 'blocos'} · didático (1 B/bloco, sem padding)`;
    renderSecretState();
    $('shor-n').value = formatN(key.n);
    if (resetAttackView) resetShorPendingState(key.n);
  } catch (err) {
    $('rsa-error').textContent = err.message;
    $('rsa-error').hidden = false;
  }
}

function shorRunButton(running) {
  $('shor-run').dataset.running = String(running);
  $('shor-run-label').textContent = running ? 'Cancelar' : 'Quebrar com Shor';
  $('shor-run-icon').setAttribute('href', running ? '#i-stop' : '#i-play');
}

function shorPanel(state, n, verdictText, desc, iconName) {
  $('shor-result-panel').dataset.state = state;
  $('shor-result-panel').setAttribute('aria-busy', String(state === 'running'));
  $('shor-result-n').textContent = 'N = ' + formatN(n);
  $('shor-verdict').textContent = verdictText;
  $('shor-description').textContent = desc;
  $('shor-result-icon').setAttribute('href', '#i-' + iconName);
}

function drawShorVisual(visual) {
  lastShorVisual = visual;
  const canvas = $('shor-canvas');
  const ctx = canvas?.getContext?.('2d');
  if (!ctx) return;
  const bounds = canvas.getBoundingClientRect();
  if (!bounds.width || !bounds.height) return;
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.round(bounds.width * dpr);
  canvas.height = Math.round(bounds.height * dpr);
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  const padX = Math.round(14 * dpr);
  const padTop = Math.round(14 * dpr);
  const padBottom = Math.round(18 * dpr);
  const plotW = canvas.width - 2 * padX;
  const plotH = canvas.height - padTop - padBottom;

  // Linha de base
  ctx.fillStyle = 'rgba(160, 174, 162, 0.22)';
  ctx.fillRect(padX, padTop + plotH, plotW, Math.max(1, Math.round(dpr)));

  if (!visual || !visual.bars?.length) return;

  const bars = visual.bars;
  const count = bars.length;
  const stepX = plotW / count;
  const barW = Math.max(Math.round(1.5 * dpr), Math.floor(stepX * 0.72));

  if (visual.kind === 'qft') {
    const maxP = Math.max(...bars.map(b => b.prob), 1e-9);
    for (let i = 0; i < count; i++) {
      const ratio = bars[i].prob / maxP;
      const h = Math.max(bars[i].prob > maxP * 0.01 ? Math.round(2 * dpr) : 0, Math.round(ratio * plotH));
      const x = Math.round(padX + i * stepX);
      const y = padTop + plotH - h;
      const isMeasured = i === visual.measuredBin;
      ctx.fillStyle = isMeasured ? '#eec18b' : ratio > 0.35 ? '#c2f780' : '#567539';
      ctx.fillRect(x, y, barW, h);
    }
  } else {
    for (let i = 0; i < count; i++) {
      const ratio = bars[i].ratio;
      const h = Math.max(Math.round(2 * dpr), Math.round(ratio * plotH));
      const x = Math.round(padX + i * stepX);
      const y = padTop + plotH - h;
      const isHalf = i === visual.halfIdx;
      ctx.fillStyle = isHalf ? '#eec18b' : '#7ba449';
      ctx.fillRect(x, y, barW, h);
    }
  }
}

function showShorResult(result) {
  $('shor-duration').textContent = duration(result.elapsed);
  $('shor-factors').hidden = true;
  $('shor-unlocked').hidden = true;

  const stepList = $('shor-steps');
  stepList.replaceChildren();
  for (const s of result.steps ?? []) {
    const li = document.createElement('li');
    li.textContent = s;
    stepList.append(li);
  }

  if (result.status === 'factored') {
    shorPanel('prime', result.n, 'Cadeado quebrado', result.details, 'unlock');
    $('shor-factors').textContent = `${formatN(result.n)} = ${formatN(result.factors[0])} × ${formatN(result.factors[1])}`;
    $('shor-factors').hidden = false;

    const modeName = result.modeUsed === 'quantico'
      ? `QFT Quântica · ${result.qubits} qubits`
      : result.modeUsed === 'orbita_automato'
        ? `${result.orbitMeta?.label ?? 'Órbita R_D'} (${result.coresUsed > 1 ? result.coresUsed + ' núcleos' : '1 núcleo'})`
        : result.modeUsed === 'mpqs'
          ? `SIQS Wasm SIMD (${result.coresUsed && result.coresUsed > 1 ? result.coresUsed + ' núcleos' : '1 núcleo'}) · ${formatN(result.polys)} pol.`
          : result.modeUsed === 'chunks'
            ? `Zero-Memória em Chunks · ${formatN(result.chunks)} ${result.chunks === 1 ? 'bloco' : 'blocos'}`
            : result.modeUsed === 'emulador'
              ? 'Emulador de período (BSGS)'
              : 'Triagem clássica de Shor';
    $('shor-method-out').textContent = modeName;

    if (result.rsaRecovery?.isRsaSemiprime && result.rsaRecovery.validExponent) {
      $('shor-recovered-d').textContent = `φ(N) = ${formatN(result.rsaRecovery.phi)} · chave privada descoberta d = ${formatN(result.rsaRecovery.recoveredD)}`;
      if (result.rsaRecovery.decrypted?.ok) {
        $('shor-recovered-msg').textContent = `Mensagem revelada: “${result.rsaRecovery.decrypted.text}”`;
      } else {
        $('shor-recovered-msg').textContent = 'Chave privada reconstruída com sucesso.';
      }
      $('shor-unlocked').hidden = false;
    }

    if (result.visual?.kind === 'qft') {
      $('shor-vis-tag').textContent = `Q = ${formatN(result.visual.Q)} · r = ${formatN(result.visual.period)}`;
      $('shor-vis-summary').textContent = `Distribuição de probabilidade após a QFT (${result.visual.qubits} qubits): ${result.visual.period} picos de interferência construtiva.`;
      $('shor-vis-info').textContent = `Estado medido y = ${formatN(result.visual.measuredY)} de ${formatN(result.visual.Q)} · base a = ${formatN(result.a)}`;
      drawShorVisual(result.visual);
    } else if (result.visual?.kind === 'orbit_strike') {
      $('shor-vis-tag').textContent = result.orbitMeta?.hitPrime ? `Primo suave ${formatN(result.orbitMeta.hitPrime)}` : 'Estágio 0 (MDC)';
      $('shor-vis-summary').textContent = `Varredura nas órbitas quadráticas (r = 8 × R_D · Williams p+1 / Pollard p−1) antes de iniciar o crivo.`;
      $('shor-vis-info').textContent = `${result.orbitMeta?.label ?? 'Órbita R_D'} capturou o divisor sem abrir matriz esparsa!`;
      drawShorVisual(result.visual);
    } else if (result.visual?.kind === 'mpqs') {
      $('shor-vis-tag').textContent = `${formatN(result.visual.relations)} relações · ${result.sieveKB} KB/núcleo`;
      $('shor-vis-summary').textContent = `Acúmulo de congruências suaves no pool compartilhado do SIQS até fechar o sistema linear em GF(2).`;
      $('shor-vis-info').textContent = `${formatN(result.visual.polys)} polinômios peneirados · base de ${formatN(result.fbSize)} primos · ${result.coresUsed ?? 1} ${(result.coresUsed ?? 1) === 1 ? 'núcleo' : 'núcleos'}.`;
      drawShorVisual(result.visual);
    } else if (result.visual?.kind === 'chunks') {
      $('shor-vis-tag').textContent = `${formatN(result.visual.totalSteps)} passos · 0 KB`;
      $('shor-vis-summary').textContent = `Amostras dos blocos processados em memória constante O(1), sem armazenar vetor de estados ou tabela.`;
      $('shor-vis-info').textContent = `Colisão modular alcançada no passo ${formatN(result.visual.totalSteps)} (${formatN(result.visual.chunks)} ${result.visual.chunks === 1 ? 'bloco' : 'blocos'}).`;
      drawShorVisual(result.visual);
    } else if (result.visual?.kind === 'cycle') {
      $('shor-vis-tag').textContent = `r = ${formatN(result.visual.period)}`;
      $('shor-vis-summary').textContent = ` Ciclo modular de aˣ mod N ao longo do período r = ${formatN(result.visual.period)}.`;
      $('shor-vis-info').textContent = `Marco em destaque: a^(r/2) mod N = ${formatN(result.visual.halfResidue)} · base a = ${formatN(result.a)}`;
      drawShorVisual(result.visual);
    } else {
      $('shor-vis-tag').textContent = 'Clássico';
      $('shor-vis-summary').textContent = 'Fatorado diretamente na triagem clássica de Shor, sem necessidade de busca de período.';
      $('shor-vis-info').textContent = 'Nenhum disparo de QFT foi necessário.';
      drawShorVisual(null);
    }
  } else if (result.status === 'not_vulnerable') {
    shorPanel('outside', result.n, 'Chave forte nas órbitas', result.details, 'lock');
    $('shor-method-out').textContent = 'Órbita R_D · Williams p+1 & Pollard p−1';
    $('shor-vis-tag').textContent = 'Resistente p±1';
    $('shor-vis-summary').textContent = 'Fatores de p ± 1 acima do limite B₂ testado no navegador.';
    $('shor-vis-info').textContent = 'Para chaves fortes até ~240 bits, mude o motor para Automático (SIQS Wasm SIMD).';
    drawShorVisual(null);
  } else if (result.status === 'prime') {
    shorPanel('prime_input', result.n, 'Entrada já é prima', result.details, 'prime');
    $('shor-method-out').textContent = 'Triagem clássica (Autômato Primo)';
    $('shor-vis-tag').textContent = 'Indivisível';
    $('shor-vis-summary').textContent = 'Números primos não possuem fatores menores para extrair via Shor.';
    $('shor-vis-info').textContent = 'Barreira detectada pelo Autômato Primo antes da QFT.';
    drawShorVisual(null);
  } else {
    shorPanel('outside', result.n, 'Fora do domínio', result.details, 'info');
    $('shor-method-out').textContent = 'Verificação direta';
    drawShorVisual(null);
  }
}

function resolveCoreCount() {
  const val = $('shor-cores').value;
  if (val === 'max') return Math.max(2, Math.min(64, navigator.hardwareConcurrency || 8));
  return Math.max(1, Number(val) || 1);
}

function launchParallelSiqs(job) {
  const nBig = BigInt(job.n);
  const ctx = initSiqsContext(nBig);
  if (ctx.earlyFactor) {
    const shorResult = formatSiqsShorResult(job.n, {
      factor: ctx.earlyFactor,
      polys: 1,
      relations: 1,
      partials: 0,
      fbSize: ctx.fbSize,
      kMult: ctx.kMult,
      sieveKB: 0,
      historyBars: [],
    }, job.cores);
    let rsaRecovery = null;
    if (job.rsa?.e) {
      rsaRecovery = recoverRsaFromFactors(shorResult.factors[0], shorResult.factors[1], job.rsa.e, job.rsa.cipherBlocks, job.rsa.width);
    }
    const elapsed = performance.now() - job.started;
    finishRun();
    showShorResult({ ...shorResult, rsaRecovery, elapsed });
    return;
  }

  job.agg = createSiqsAggregator(ctx);
  shorPanel('running', job.n, 'Atacando…', `Iniciando SIQS paralelo em ${job.cores} núcleos…`, 'clock');
  try {
    const pool = ensureWorkerPool(job.cores);
    for (let w = 0; w < job.cores; w++) {
      pool[w].postMessage({ id: job.id, task: 'siqs_sieve', n: job.n, workerIndex: w });
    }
  } catch {
    stopActive('error', 'Não foi possível iniciar o pool paralelo de Web Workers.', true);
  }
}

function startShor() {
  $('shor-error').hidden = true;
  $('shor-error').textContent = '';
  let n;
  try {
    n = parseInteger($('shor-n').value.replace(/^\s*−/, '-'));
  } catch (err) {
    $('shor-error').textContent = err.message;
    $('shor-error').hidden = false;
    $('shor-n').focus();
    return;
  }

  abortActive();
  const mode = $('shor-mode').value;
  const cores = resolveCoreCount();
  const id = ++nextRunId;
  const rsaPayload = currentRsa && currentRsa.n === n
    ? { n: currentRsa.n, e: currentRsa.e, cipherBlocks: currentRsa.cipherBlocks, width: currentRsa.width }
    : null;

  const nBig = BigInt(n);
  const wantParallelOrbit = cores > 1
    && nBig > (1n << 72n)
    && nBig % 2n !== 0n
    && (mode === 'auto' || mode === 'mpqs' || mode === 'orbita')
    && !['prime', 'probable'].includes(fastDecide(nBig).status);

  if (wantParallelOrbit) {
    const orbitSpecs = [
      { kind: 'stage0_and_pm1' },
      { kind: 'williams_seed', seed: 5 },
      { kind: 'williams_seed', seed: 7 },
      { kind: 'williams_seed', seed: 11 },
      { kind: 'williams_seed', seed: 13 },
      { kind: 'williams_seed', seed: 17 },
      { kind: 'williams_seed', seed: 19 },
    ];
    const usedWorkers = Math.min(cores, orbitSpecs.length);
    activeJob = {
      id,
      kind: 'shor',
      n,
      mode,
      cores,
      parallel: true,
      orbit: { workers: usedWorkers, remaining: orbitSpecs.length },
      rsa: rsaPayload,
      solving: false,
      lastUiUpdate: 0,
      started: performance.now(),
    };
    shorPanel('running', n, 'Atacando…', `Escada de Órbitas R_D · Williams p+1 & Pollard p−1 em ${usedWorkers} núcleos…`, 'clock');
    $('shor-factors').hidden = true;
    $('shor-unlocked').hidden = true;
    $('shor-duration').textContent = '…';
    shorRunButton(true);
    clock = setInterval(() => {
      if (activeJob?.kind === 'shor') $('shor-duration').textContent = duration(performance.now() - activeJob.started);
    }, 100);

    try {
      const pool = ensureWorkerPool(Math.max(cores, usedWorkers));
      for (let i = 0; i < orbitSpecs.length; i++) {
        pool[i % usedWorkers].postMessage({ id, task: 'orbit_strike_seed', n, spec: orbitSpecs[i] });
      }
    } catch {
      stopActive('error', 'Não foi possível iniciar o pool paralelo de Web Workers.', true);
    }
    return;
  }

  activeJob = { id, kind: 'shor', n, mode, cores: 1, parallel: false, started: performance.now() };
  shorPanel('running', n, 'Atacando…', 'Executando triagem clássica e busca de período…', 'clock');
  $('shor-factors').hidden = true;
  $('shor-unlocked').hidden = true;
  $('shor-duration').textContent = '…';
  shorRunButton(true);
  clock = setInterval(() => {
    if (activeJob?.kind === 'shor') $('shor-duration').textContent = duration(performance.now() - activeJob.started);
  }, 300);

  try {
    ensureWorker().postMessage({ id, task: 'shor', n, mode, rsa: rsaPayload });
  } catch {
    stopActive('error', 'Não foi possível iniciar o Web Worker para o ataque de Shor.', true);
  }
}

$('rsa-form').addEventListener('submit', event => {
  event.preventDefault();
  refreshRsaLock(true);
});
$('rsa-msg').addEventListener('input', () => refreshRsaLock(true));
rsaPresetButtons.forEach(btn => btn.addEventListener('click', () => {
  const [p, q] = btn.dataset.rsa.split(',');
  $('rsa-p').value = formatN(p);
  $('rsa-q').value = formatN(q);
  refreshRsaLock(true);
}));
for (const [id, tier] of [
  ['rsa-rand-quantum', 'quantum'],
  ['rsa-rand-128', '128'],
  ['rsa-rand-160', '160'],
  ['rsa-rand-212', '212'],
  ['rsa-rand-240', '240'],
  ['rsa-rand-256', '256'],
  ['rsa-rand-512', '512'],
  ['rsa-weak-256', 'weak_pp1_256'],
  ['rsa-weak-512', 'weak_pp1_512'],
  ['rsa-weak-1024', 'weak_pp1_1024'],
]) {
  $(id)?.addEventListener('click', () => {
    const pair = generateRsaPair(tier);
    $('rsa-p').value = formatN(pair.p);
    $('rsa-q').value = formatN(pair.q);
    refreshRsaLock(true);
  });
}
$('toggle-secret').addEventListener('click', () => {
  secretVisible = !secretVisible;
  renderSecretState();
});
$('inspect-n').addEventListener('click', () => {
  if (!currentRsa) return;
  input.value = formatN(currentRsa.n);
  switchTab('primality');
  startPrimality();
});
$('shor-mode').addEventListener('change', updateShorHint);
$('shor-form').addEventListener('submit', event => {
  event.preventDefault();
  if (activeJob?.kind === 'shor') stopActive('cancelled', 'Você interrompeu o ataque de Shor.', true);
  else startShor();
});
window.addEventListener('resize', () => {
  if (!$('view-shor').hidden && lastShorVisual) drawShorVisual(lastShorVisual);
});

/* ==================== MODAL DE AJUDA & INICIALIZAÇÃO ==================== */
const help = $('help');
$('open-help')?.addEventListener('click', () => { if (!help.open) help.showModal(); });
$('close-help').addEventListener('click', () => help.close());
help.addEventListener('click', event => {
  if (event.target !== help) return;
  const bounds = help.getBoundingClientRect();
  if (event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top || event.clientY > bounds.bottom) help.close();
});

drawPascal($('hero-art'));
methodSelect.value = 'rapido';
updateHint();
updateShorHint();
showHistory();
input.value = '35';
if (location.hash === '#rsa-shor') {
  refreshRsaLock(true);
  switchTab('shor');
} else {
  refreshRsaLock(false);
  resetShorPendingState(currentRsa?.n ?? '35');
  startPrimality();
}
