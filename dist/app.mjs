import { initTourView } from './tour.mjs?v=26';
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
import { detectWebGpu, createWebGpuSiqsDriver } from './webgpu_sieve.mjs';
import { loadCyclotomicModule } from './cyclotomic_wasm.mjs?v=26';

const $ = id => document.getElementById(id);
const form = $('test-form');
const input = $('number');
const methodSelect = $('method');
const history = [];
const integers = new Intl.NumberFormat('pt-BR');
const methods = {
  rapido: 'Teste rápido',
  grh: 'Miller–Bach · GRH (2026)',
  aprcl: 'APR-CL · Rust Wasm',
  ecpp: 'ECPP · Rust Wasm',
  special: 'Formas Especiais · Rust Wasm',
  'phi-opt': 'Ciclotômico Φᵣ · Rust Wasm',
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

let workerPool = [];
const workerHasWasm = new WeakSet();
let sharedWasmModule = null;
let sharedWasmModulePromise = null;
let webGpuInitStarted = false;
let activeJob = null;
let clock = null;
let nextRunId = 0;
let gpuInfo = { supported: false, name: null, device: null, reason: null };

let currentRsa = null;
let secretVisible = false;
let lastShorVisual = null;
let activeScenario = 'orbit';
let activeTab = 'tour';
let labFirstVisit = true;
let labReplay = null;
let lastLabResult = null;
let animClock = 0;
let lastFrameMs = performance.now();

const tourController = initTourView();

function escapeHtml(str) {
  return String(str ?? '')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

function formatN(n) {
  const raw = String(n);
  const neg = raw.startsWith('-');
  const s = neg ? raw.slice(1) : raw;
  if (s.length <= 28) return integers.format(BigInt(raw));
  const first = s.length % 3 || 3;
  const parts = [s.slice(0, first)];
  for (let i = first; i < s.length; i += 3) {
    parts.push(s.slice(i, i + 3));
  }
  return (neg ? '-' : '') + parts.join('.');
}

function formatShort(n) {
  const s = String(n);
  return s.length <= 20 ? formatN(s) : s.slice(0, 11) + '…' + s.slice(-8);
}

function duration(ms) {
  if (ms < 0.1) return '< 0,1 ms';
  const seconds = ms >= 1000;
  const value = seconds ? ms / 1000 : ms;
  return value.toLocaleString('pt-BR', { maximumFractionDigits: seconds || ms < 10 ? 1 : 0 }) + (seconds ? ' s' : ' ms');
}

const MAX_EXPR_BITS = 131_072;
const MAX_EXPR_DEPTH = 64;

function bitLenBigInt(v) {
  const abs = v < 0n ? -v : v;
  return abs === 0n ? 0 : abs.toString(2).length;
}

function assertExprBits(v) {
  if (bitLenBigInt(v) > MAX_EXPR_BITS) {
    throw new Error('Expressão excede o limite seguro de 131.072 bits.');
  }
  return v;
}

function parseMathExpr(text) {
  const src = String(text ?? '').replaceAll('−', '-').replaceAll('×', '*').replaceAll('**', '^');
  if (!src.trim()) {
    throw new Error('Digite um inteiro ou expressão matemática (ex.: 35, −7, 2^19937 - 1).');
  }
  const tokens = [];
  let i = 0;
  while (i < src.length) {
    const ch = src[i];
    if (/\s/.test(ch)) { i++; continue; }
    if (ch >= '0' && ch <= '9') {
      let digits = '';
      while (i < src.length && ((src[i] >= '0' && src[i] <= '9') || src[i] === '.' || src[i] === '_')) {
        if (src[i] >= '0' && src[i] <= '9') digits += src[i];
        i++;
      }
      if (digits.length > 42000) {
        throw new Error('Expressão excede o limite seguro de 131.072 bits.');
      }
      const val = BigInt(digits);
      assertExprBits(val);
      tokens.push({ kind: 'num', value: val });
      continue;
    }
    if ('+-*^()'.includes(ch)) {
      tokens.push({ kind: 'op', value: ch });
      i++;
      continue;
    }
    throw new Error(`Símbolo inválido "${ch}". Use inteiros decimais, +, -, *, ^ e parênteses.`);
  }
  if (tokens.length === 0) {
    throw new Error('Digite um inteiro ou expressão matemática (ex.: 35, −7, 2^19937 - 1).');
  }

  let pos = 0;
  let depth = 0;
  const peek = () => tokens[pos] || null;
  const consume = () => tokens[pos++];

  function parsePrimary() {
    const tok = peek();
    if (!tok) throw new Error('Expressão incompleta.');
    if (tok.kind === 'num') {
      consume();
      return tok.value;
    }
    if (tok.kind === 'op' && tok.value === '(') {
      if (++depth > MAX_EXPR_DEPTH) throw new Error('Aninhamento excessivo de parênteses.');
      consume();
      const val = parseExpr();
      const close = peek();
      if (!close || close.kind !== 'op' || close.value !== ')') {
        throw new Error('Parêntese "(" sem fechamento ")".');
      }
      consume();
      depth--;
      return val;
    }
    throw new Error(`Token inesperado "${tok.value}" na expressão.`);
  }

  function parsePower() {
    const base = parsePrimary();
    const tok = peek();
    if (tok && tok.kind === 'op' && tok.value === '^') {
      consume();
      const exp = parseUnary();
      if (exp < 0n) throw new Error('Expoente negativo não é suportado para inteiros.');
      if (exp === 0n) return 1n;
      if (base === 0n) return 0n;
      if (base === 1n) return 1n;
      if (base === -1n) return (exp & 1n) === 0n ? 1n : -1n;
      const bBits = BigInt(bitLenBigInt(base));
      if (exp > BigInt(MAX_EXPR_BITS) || (bBits - 1n) * exp > BigInt(MAX_EXPR_BITS)) {
        throw new Error('Expressão excede o limite seguro de 131.072 bits.');
      }
      return assertExprBits(base ** exp);
    }
    return base;
  }

  function parseUnary() {
    const tok = peek();
    if (tok && tok.kind === 'op' && (tok.value === '+' || tok.value === '-')) {
      if (++depth > MAX_EXPR_DEPTH) throw new Error('Expressão muito profunda.');
      consume();
      const val = parseUnary();
      depth--;
      return tok.value === '-' ? -val : val;
    }
    return parsePower();
  }

  function parseTerm() {
    let val = parseUnary();
    while (peek()?.kind === 'op' && peek().value === '*') {
      consume();
      const rhs = parseUnary();
      val = assertExprBits(val * rhs);
    }
    return val;
  }

  function parseExpr() {
    let val = parseTerm();
    while (peek()?.kind === 'op' && (peek().value === '+' || peek().value === '-')) {
      const op = consume().value;
      const rhs = parseTerm();
      val = assertExprBits(op === '+' ? val + rhs : val - rhs);
    }
    return val;
  }

  const result = parseExpr();
  if (pos < tokens.length) {
    throw new Error(`Token inesperado "${tokens[pos].value}" ao final da expressão.`);
  }
  return assertExprBits(result);
}

function parseInteger(text) {
  return parseMathExpr(text).toString();
}

function isSmallOddPrimeNum(m) {
  if (m < 3 || m % 2 === 0) return false;
  for (let d = 3; d * d <= m; d += 2) {
    if (m % d === 0) return false;
  }
  return true;
}

function detectSpecialFormClient(n) {
  if (typeof n !== 'bigint' || n < 3n || (n & 1n) === 0n) return null;
  if (((n + 1n) & n) === 0n) {
    const p = n.toString(2).length;
    if (isSmallOddPrimeNum(p)) {
      return { kind: 'mersenne', label: `Mersenne M_${p} (2^${p} − 1)` };
    }
  }
  const nm1 = n - 1n;
  if (nm1 >= 4n && (nm1 & (nm1 - 1n)) === 0n) {
    const e = nm1.toString(2).length - 1;
    if ((e & (e - 1)) === 0) {
      const m = Math.round(Math.log2(e));
      return { kind: 'pepin', label: `Fermat / Pépin F_${m} (2^(2^${m}) + 1)` };
    }
  }
  const nm1Bin = nm1.toString(2);
  const tzP = nm1Bin.length - 1 - nm1Bin.lastIndexOf('1');
  if (tzP >= 1) {
    const kP = nm1 >> BigInt(tzP);
    if (kP > 0n && kP < (1n << BigInt(tzP))) {
      return { kind: 'proth', label: `Proth (${kP.toString().length > 10 ? `${kP.toString().slice(0, 8)}…` : kP}·2^${tzP} + 1)` };
    }
  }
  const np1 = n + 1n;
  const np1Bin = np1.toString(2);
  const tzL = np1Bin.length - 1 - np1Bin.lastIndexOf('1');
  if (tzL >= 3) {
    const kL = np1 >> BigInt(tzL);
    if (kL > 0n && kL < (1n << BigInt(tzL))) {
      return { kind: 'llr', label: `LLR (${kL.toString().length > 10 ? `${kL.toString().slice(0, 8)}…` : kL}·2^${tzL} − 1)` };
    }
  }
  return null;
}

function isPlainIntegerInput(rawText) {
  return /^\s*[-−]?[\d.\s]+$/.test(String(rawText ?? ''));
}

function groupDigitsWithDots(digits) {
  return digits.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}

function applyPlainIntegerMask(el) {
  const val = el.value;
  const m = /^(\s*)([-−]?)([\d.\s]+)$/.exec(val);
  if (!m) return;
  const rawDigits = m[3].replace(/[^\d]/g, '');
  if (!rawDigits) return;
  const sign = m[2] ? '-' : '';
  const formatted = sign + groupDigitsWithDots(rawDigits);
  if (formatted === val) return;

  const sel = typeof el.selectionStart === 'number' ? el.selectionStart : val.length;
  const before = val.slice(0, sel);
  const digitsBefore = before.replace(/[^\d]/g, '').length;
  el.value = formatted;

  let newPos = 0;
  if (digitsBefore === 0 && sign && /^[-−]/.test(before.trimStart())) {
    newPos = 1;
  } else if (digitsBefore > 0) {
    let seen = 0;
    for (let i = 0; i < formatted.length; i += 1) {
      if (formatted[i] >= '0' && formatted[i] <= '9') {
        seen += 1;
        if (seen === digitsBefore) { newPos = i + 1; break; }
      }
    }
    if (seen < digitsBefore) newPos = formatted.length;
  }
  try { el.setSelectionRange(newPos, newPos); } catch {}
}

function detectCompactPowerForm(n) {
  if (typeof n !== 'bigint' || n <= 0n) return null;
  const bits = n.toString(2).length;
  const dec = n.toString();
  if (dec.length < 15 && bits < 50) return null;

  // 1. Exact power of 2
  if ((n & (n - 1n)) === 0n) {
    return `2^${bits - 1}`;
  }
  // 2. Near power of 2: 2^b - hi or 2^(b-1) + lo (offset <= 1e9)
  const MAX_OFF = 1_000_000_000n;
  if (bits <= MAX_EXPR_BITS) {
    const hiPow = 1n << BigInt(bits);
    const hi = hiPow - n;
    if (hi > 0n && hi <= MAX_OFF) return `2^${bits} - ${hi}`;
    const loPow = 1n << BigInt(bits - 1);
    const lo = n - loPow;
    if (lo > 0n && lo <= MAX_OFF) return `2^${bits - 1} + ${lo}`;
  }
  // 3. Exact or near power of 10 (m >= 15, |c| <= 1e9)
  const exp = dec.length - 1;
  if (exp >= 15) {
    const p10Lo = 10n ** BigInt(exp);
    const lo10 = n - p10Lo;
    if (lo10 === 0n) return `10^${exp}`;
    if (lo10 > 0n && lo10 <= MAX_OFF) return `10^${exp} + ${lo10}`;
    const p10Hi = p10Lo * 10n;
    const hi10 = p10Hi - n;
    if (hi10 > 0n && hi10 <= MAX_OFF) return `10^${exp + 1} - ${hi10}`;
  }
  // 4. Exact Proth / LLR compact form: k * 2^m ± 1 (k <= 1e6, m >= 32)
  const MAX_K = 1_000_000n;
  const countTrailingZeros = (v) => {
    const bin = v.toString(2);
    const idx = bin.lastIndexOf('1');
    return idx === -1 ? 0 : bin.length - 1 - idx;
  };
  const nm1 = n - 1n;
  if (nm1 > 0n) {
    const tz = countTrailingZeros(nm1);
    if (tz >= 32) {
      const k = nm1 >> BigInt(tz);
      if (k >= 1n && k <= MAX_K) return `${k}*2^${tz} + 1`;
    }
  }
  const np1 = n + 1n;
  const tzL = countTrailingZeros(np1);
  if (tzL >= 32) {
    const k = np1 >> BigInt(tzL);
    if (k >= 1n && k <= MAX_K) return `${k}*2^${tzL} - 1`;
  }
  return null;
}

function formatMagnitudePreview(n) {
  const abs = n < 0n ? -n : n;
  const s = abs.toString();
  if (s.length < 10) return null;
  const exp = s.length - 1;
  const mant = `${s[0]},${s.slice(1, 3).padEnd(2, '0')}`;
  const head = s.slice(0, 15);
  const log2Approx = Math.log2(Number(head)) + (s.length - head.length) * Math.LOG2E * Math.LN10;
  const pow2Str = Number.isFinite(log2Approx)
    ? (Math.abs(log2Approx - Math.round(log2Approx)) < 0.08
      ? integers.format(Math.round(log2Approx))
      : log2Approx.toLocaleString('pt-BR', { minimumFractionDigits: 1, maximumFractionDigits: 1 }))
    : integers.format(abs.toString(2).length);
  return `≈ ${n < 0n ? '−' : ''}${mant} × 10^${integers.format(exp)} (≈ 2^${pow2Str})`;
}

function updateExprPreview() {
  const el = $('expr-preview');
  if (!el) return;
  const rawText = input.value.trim();
  const hasExprOps = /[+*×^()]/.test(rawText) || /[-−]/.test(rawText.replace(/^\s*[-−+]/, ''));
  try {
    const n = parseMathExpr(rawText);
    const abs = n < 0n ? -n : n;
    const bits = abs > 0n ? abs.toString(2).length : 0;
    const digits = abs.toString().length;
    const spec = detectSpecialFormClient(n);
    if (!hasExprOps && digits < 10 && bits < 64 && !spec) {
      el.hidden = true;
      el.classList.remove('is-special');
      el.textContent = '';
      return;
    }
    const parts = [`= ${integers.format(bits)} bits`, `${integers.format(digits)} ${digits === 1 ? 'dígito' : 'dígitos'}`];
    const mag = formatMagnitudePreview(n);
    if (mag) parts.push(mag);
    let baseMsg = parts.join(' · ');
    if (spec) {
      baseMsg += ` · Forma especial: ${spec.label} — recomendamos "Formas Especiais (Rust Wasm)".`;
      el.classList.add('is-special');
    } else {
      el.classList.remove('is-special');
    }

    el.replaceChildren();
    const span = document.createElement('span');
    span.textContent = baseMsg;
    el.appendChild(span);

    const compactExpr = !hasExprOps ? detectCompactPowerForm(n) : null;
    if (compactExpr) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'expr-toggle-btn';
      btn.textContent = `Compactar: ${compactExpr}`;
      btn.addEventListener('click', () => {
        input.value = compactExpr;
        clearError();
        try { syncPresets(n.toString()); } catch {}
        updateExprPreview();
        updateHint();
      });
      el.appendChild(btn);
    } else if (hasExprOps && digits <= 2000 && abs > 0n) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'expr-toggle-btn';
      btn.textContent = 'Ver dígitos completos';
      btn.addEventListener('click', () => {
        input.value = formatN(n.toString());
        clearError();
        try { syncPresets(n.toString()); } catch {}
        updateExprPreview();
        updateHint();
      });
      el.appendChild(btn);
    }
    el.hidden = false;
  } catch {
    el.hidden = true;
    el.classList.remove('is-special');
    el.textContent = '';
  }
}

async function ensureSharedWasmModule() {
  if (sharedWasmModule) return sharedWasmModule;
  if (!sharedWasmModulePromise) {
    sharedWasmModulePromise = loadCyclotomicModule().then(mod => {
      sharedWasmModule = mod;
      return mod;
    }).catch(err => {
      sharedWasmModulePromise = null;
      throw err;
    });
  }
  return sharedWasmModulePromise;
}

function postWasmTask(worker, msg) {
  if (sharedWasmModule && !workerHasWasm.has(worker)) {
    workerHasWasm.add(worker);
    worker.postMessage({ ...msg, wasmModule: sharedWasmModule });
  } else {
    worker.postMessage(msg);
  }
}

/* ==================== WEBGPU DETECTION (LAZY) ==================== */
async function initHardwareStatus() {
  const cb = $('shor-webgpu');
  const badge = $('gpu-badge');
  const topStatus = $('hw-status');
  const topText = $('hw-status-text');
  const onLost = (lostInfo) => {
    cb.checked = false;
    cb.disabled = true;
    badge.textContent = 'CPU Wasm SIMD (GPU perdida)';
    badge.classList.remove('is-gpu');
    badge.title = lostInfo?.message || 'Dispositivo WebGPU perdido.';
    topStatus.classList.remove('has-gpu');
    topText.textContent = 'Execução local';
  };
  gpuInfo = await detectWebGpu(onLost);
  if (gpuInfo.supported) {
    cb.disabled = false;
    cb.checked = true;
    const shortName = gpuInfo.name.length > 26 ? gpuInfo.name.slice(0, 24) + '…' : gpuInfo.name;
    badge.textContent = `WebGPU: ${shortName}`;
    badge.classList.add('is-gpu');
    topStatus.classList.add('has-gpu');
    topText.textContent = 'GPU WebGPU';
  } else {
    cb.checked = false;
    cb.disabled = true;
    badge.textContent = 'CPU Wasm SIMD (sem WebGPU)';
    badge.title = gpuInfo.reason || 'WebGPU indisponível neste navegador.';
    topText.textContent = 'Execução local';
  }
}

/* ==================== NAVEGAÇÃO ENTRE ABAS ==================== */
function switchTab(tab) {
  activeTab = tab;
  $('view-tour').hidden = tab !== 'tour';
  $('view-primality').hidden = tab !== 'primality';
  $('view-shor').hidden = tab !== 'shor';
  const navMap = { tour: 'nav-tour', primality: 'nav-primality', shor: 'nav-shor' };
  for (const [k, id] of Object.entries(navMap)) {
    const el = $(id);
    const active = k === tab;
    el.classList.toggle('nav-current', active);
    if (active) el.setAttribute('aria-current', 'page');
    else el.removeAttribute('aria-current');
  }
  if (tab === 'primality' && labFirstVisit) {
    labFirstVisit = false;
    startPrimality();
  }
  if (tab === 'shor') {
    if (!webGpuInitStarted) {
      webGpuInitStarted = true;
      initHardwareStatus();
    }
    requestAnimationFrame(() => drawShorVisual(lastShorVisual));
  }
}

$('nav-tour').addEventListener('click', () => switchTab('tour'));
$('nav-primality').addEventListener('click', () => switchTab('primality'));
$('nav-shor').addEventListener('click', () => switchTab('shor'));
$('brand-home').addEventListener('click', event => {
  event.preventDefault();
  switchTab('tour');
});

/* ==================== WORKER POOL & GPU CLEANUP ==================== */
function destroyGpuDriver(job = activeJob) {
  if (job?.gpuDriver) {
    try { job.gpuDriver.destroy(); } catch {}
    job.gpuDriver = null;
  }
}

function finishRun() {
  clearInterval(clock);
  clock = null;
  destroyGpuDriver(activeJob);
  activeJob = null;
  runButton(false);
  shorRunButton(false);
  $('shor-progress-wrap').hidden = true;
}

function stopParallelSignals(id) {
  for (const w of workerPool) {
    try { w.postMessage({ id, task: 'siqs_stop' }); } catch {}
    try { w.postMessage({ id, task: 'poly_stop' }); } catch {}
    try { w.postMessage({ id, task: 'orbit_stop' }); } catch {}
    try { w.postMessage({ id, task: 'aprcl_stop' }); } catch {}
  }
}

function hideCertExportBar() {
  const certBar = $('cert-export-bar');
  if (!certBar) return;
  certBar.hidden = true;
  delete certBar.dataset.certJson;
  delete certBar.dataset.certName;
}

function destroyWorker() {
  for (const w of workerPool) {
    try { w.terminate(); } catch {}
  }
  workerPool = [];
}

function abortActive() {
  labReplay = null;
  hideCertExportBar();
  if (activeJob) {
    destroyGpuDriver(activeJob);
    if (activeJob.parallel) stopParallelSignals(activeJob.id);
    destroyWorker();
  }
  finishRun();
}

function stopActive(state, details, killWorker = true) {
  const job = activeJob;
  if (!job) return;
  destroyGpuDriver(job);
  if (job.parallel) stopParallelSignals(job.id);
  if (killWorker) destroyWorker();
  finishRun();
  const elapsed = duration(performance.now() - job.started);
  if (job.kind === 'primality') {
    hideCertExportBar();
    panel(state, job.n, details);
    evidence();
    $('result-method').textContent = methods[job.method];
    $('duration').textContent = elapsed;
    $('lab-progress-wrap').hidden = true;
    $('lab-skip-anim').hidden = true;
  } else {
    shorPanel(state, job.n, state === 'cancelled' ? 'Cancelado' : 'Interrompido', details, 'info');
    $('shor-duration').textContent = elapsed;
  }
}

function updateSiqsTelemetry(job) {
  const now = performance.now();
  if (now - job.lastUiUpdate < 110) return;
  job.lastUiUpdate = now;
  const sec = Math.max(0.05, (now - job.started) / 1000);
  const cpuRate = Math.round((job.cpuPolys || 0) / sec);
  const gpuRate = Math.round((job.gpuPolys || 0) / sec);
  const totalRate = cpuRate + gpuRate;
  const rels = Math.min(job.agg.relationsCount, job.agg.needed);
  const pct = Math.min(99.5, (rels / Math.max(1, job.agg.needed)) * 100);
  const bits = BigInt(job.n).toString(2).length;
  const srcLabel = job.gpuActive
    ? `SIQS Híbrido: GPU ${formatN(gpuRate)} + CPU ${formatN(cpuRate)} pol./s`
    : `SIQS (${job.cores} núcleos): ${formatN(totalRate)} pol./s`;
  const frontierNote = bits >= 500
    ? ` · Chave forte (${bits}b): barreira subexponencial real; cancele quando desejar.`
    : '';
  $('shor-description').textContent = `${srcLabel} · ${formatN(rels)}/${formatN(job.agg.needed)} relações (${pct.toFixed(1)}%)${frontierNote}`;
  $('shor-progress-wrap').hidden = false;
  $('shor-progress-label').textContent = `${srcLabel} · ${formatN(job.agg.polys)} pol. peneirados`;
  $('shor-progress-pct').textContent = pct.toFixed(1) + '%';
  $('shor-progress-bar').style.width = pct.toFixed(1) + '%';
}

function handleSiqsBatch(job, source, polys, fulls, partials, partials2) {
  if (!activeJob || activeJob.id !== job.id || !job.agg || job.solving) return;
  if (source === 'gpu') job.gpuPolys = (job.gpuPolys || 0) + polys;
  else job.cpuPolys = (job.cpuPolys || 0) + polys;
  job.agg.ingest(polys, fulls, partials, partials2);
  updateSiqsTelemetry(job);

  if (job.agg.ready()) {
    job.solving = true;
    destroyGpuDriver(job);
    stopParallelSignals(job.id);
    $('shor-description').textContent = `Resolvendo matriz binária em GF(2) (${formatN(job.agg.relationsCount)} relações)…`;
    $('shor-progress-label').textContent = 'Eliminação de Gauss em GF(2)…';
    $('shor-progress-pct').textContent = '99%';
    $('shor-progress-bar').style.width = '99%';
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
}

function handleWorkerMessage(worker, { data }) {
  if (!workerPool.includes(worker) || !activeJob || data.id !== activeJob.id) return;

  if (data.type === 'siqs_early') {
    const job = activeJob;
    destroyGpuDriver(job);
    stopParallelSignals(job.id);
    const shorResult = formatSiqsShorResult(job.n, {
      factor: BigInt(data.factor), polys: 1, relations: 1, partials: 0,
      fbSize: data.fbSize ?? 1, kMult: data.kMult ?? 1, sieveKB: 0, historyBars: [],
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
    handleSiqsBatch(activeJob, 'cpu', data.polys, data.fulls, data.partials, data.partials2);
    return;
  }

  if (data.type === 'siqs_retry' && activeJob.agg) {
    const job = activeJob;
    job.agg.expandNeeded(16);
    job.solving = false;
    job.retryRound = (job.retryRound ?? 0) + 1;
    for (let w = 0; w < job.cores; w++) {
      workerPool[w].postMessage({
        id: job.id, task: 'siqs_sieve', n: job.n, workerIndex: job.retryRound * job.cores + w,
      });
    }
    return;
  }

  if (data.type === 'orbit_hit' && activeJob.orbit) {
    const job = activeJob;
    stopParallelSignals(job.id);
    destroyWorker();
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
          details: `Chave forte (${bits} bits): nenhuma vulnerabilidade p ± 1 ou defeito de órbita até B₂. Use "Automático" ou "SIQS Híbrido" para iniciar o crivo.`,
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
      saveAndPresentPrimality(data.immediate);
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
      if (start >= end) { job.poly.remainingShards--; continue; }
      pool[w].postMessage({ id: job.id, task: 'poly_shard', spec, start, end });
    }
    return;
  }

  if (data.type === 'poly_tick' && activeJob.poly) {
    const p = activeJob.poly;
    p.done = Math.min(p.spec.total, p.done + data.delta);
    const pct = Math.min(100, (p.done / Math.max(1, p.spec.total)) * 100);
    $('result-description').textContent = `${p.spec.cyclotomic ? `Ciclotômico Φ_${p.spec.r}` : `Anel r = ${p.spec.r}`} (${p.workers} núcleos) · ${formatN(p.done)} de ${formatN(p.spec.total)} bases`;
    $('lab-progress-wrap').hidden = false;
    $('lab-progress-label').textContent = `Camada 4/4 · Verificando bases em paralelo…`;
    $('lab-progress-pct').textContent = pct.toFixed(0) + '%';
    $('lab-progress-bar').style.width = pct.toFixed(1) + '%';
    return;
  }

  if (data.type === 'poly_defect' && activeJob.poly) {
    const job = activeJob;
    const p = job.poly;
    stopParallelSignals(job.id);
    const res = {
      ...data.defect, orbits: p.orbits, n: String(p.spec.n), method: job.method,
      map: p.map, workers: p.workers, elapsed: performance.now() - job.started,
    };
    finishRun();
    saveAndPresentPrimality(res);
    return;
  }

  if (data.type === 'poly_shard_done' && activeJob.poly) {
    const job = activeJob;
    const p = job.poly;
    p.remainingShards--;
    if (p.remainingShards <= 0) {
      const primeCore = formatPolynomialPrimeResult(p.spec, p.workers);
      const res = {
        ...primeCore, orbits: p.orbits, n: String(p.spec.n), method: job.method,
        map: p.map, elapsed: performance.now() - job.started,
      };
      finishRun();
      saveAndPresentPrimality(res);
    }
    return;
  }

  if (data.type === 'aprcl_plan_ready' && activeJob.kind === 'primality') {
    const job = activeJob;
    if (data.immediate) {
      finishRun();
      saveAndPresentPrimality(data.immediate);
      return;
    }
    const { plan, orbits, map } = data;
    const tasks = Array.isArray(plan.tasks) ? plan.tasks : [];
    const total = tasks.length;
    if (total === 0) {
      job.aprcl = { plan, orbits, map, workers: 1, total: 0, done: 0, remaining: 0, jacobiStarted: performance.now(), records: [], aborted: false };
      workerPool[0].postMessage({
        id: job.id,
        task: 'wasm_aprcl_finalize',
        n: plan.n,
        t: plan.t,
        setup_ms: plan.setup_ms,
        jacobi_ms: 0,
        records: [],
      });
      return;
    }
    const workers = Math.max(1, Math.min(navigator.hardwareConcurrency || 4, 12, total));
    const buckets = Array.from({ length: workers }, () => []);
    for (let i = 0; i < total; i++) {
      buckets[i % workers].push(tasks[i]);
    }
    job.aprcl = {
      plan,
      orbits,
      map,
      workers,
      total,
      done: 0,
      remaining: workers,
      jacobiStarted: performance.now(),
      records: [],
      aborted: false,
    };
    job.parallel = workers > 1;
    const wLabel = `${workers} ${workers === 1 ? 'núcleo' : 'núcleos'}`;
    const initMsg = `Camada 4/4 · APR-CL Wasm (${wLabel}) · 0 / ${formatN(total)} somas de Jacobi · 0%`;
    $('lab-progress-wrap').hidden = false;
    $('lab-progress-label').textContent = initMsg;
    $('lab-progress-pct').textContent = '0%';
    $('lab-progress-bar').style.width = '0%';
    $('result-description').textContent = initMsg;
    const pool = ensureWorkerPool(workers);
    for (let w = 0; w < workers; w++) {
      postWasmTask(pool[w], {
        id: job.id,
        task: 'wasm_aprcl_jacobi_chunk',
        workerIndex: w,
        n: plan.n,
        tasks: buckets[w],
      });
    }
    return;
  }

  if (data.type === 'aprcl_tick' && activeJob.aprcl && !activeJob.aprcl.aborted) {
    const ap = activeJob.aprcl;
    ap.done = Math.min(ap.total, ap.done + data.delta);
    const ratio = (ap.done / Math.max(1, ap.total)) * 100;
    const pct = Math.min(100, Math.round(ratio));
    const wLabel = `${ap.workers} ${ap.workers === 1 ? 'núcleo' : 'núcleos'}`;
    const msg = `Camada 4/4 · APR-CL Wasm (${wLabel}) · ${formatN(ap.done)} / ${formatN(ap.total)} somas de Jacobi · ${pct}%`;
    $('lab-progress-wrap').hidden = false;
    $('lab-progress-label').textContent = msg;
    $('lab-progress-pct').textContent = `${pct}%`;
    $('lab-progress-bar').style.width = `${Math.min(100, ratio).toFixed(1)}%`;
    $('result-description').textContent = msg;
    return;
  }

  if (data.type === 'aprcl_chunk_done' && activeJob.aprcl && !activeJob.aprcl.aborted) {
    const job = activeJob;
    const ap = job.aprcl;
    const res = data.result;
    if (res.composite) {
      ap.aborted = true;
      destroyWorker();
      const finalRes = {
        status: 'composite',
        reason: res.reason || 'aprcl_jacobi',
        details: res.details || 'Teste de somas de Jacobi detectou número composto.',
        ...(res.factor ? { factor: res.factor } : {}),
        certJson: null,
        orbits: ap.orbits,
        n: ap.plan.n,
        method: 'aprcl',
        map: ap.map,
        workers: ap.workers,
        bases: 0,
        elapsed: performance.now() - job.started,
      };
      finishRun();
      saveAndPresentPrimality(finalRes);
      return;
    }
    if (Array.isArray(res.records)) {
      for (const rec of res.records) ap.records.push(rec);
    }
    ap.remaining--;
    if (ap.remaining <= 0) {
      const jacobiMs = performance.now() - ap.jacobiStarted;
      const wLabel = `${ap.workers} ${ap.workers === 1 ? 'núcleo' : 'núcleos'}`;
      if (ap.plan.t > 100_000) {
        const totalI = ap.plan.t - 1;
        const base = Math.floor(totalI / ap.workers);
        const rem = totalI % ap.workers;
        let cursor = 1;
        ap.jacobiMs = jacobiMs;
        ap.step5 = {
          started: performance.now(),
          remaining: ap.workers,
          total: totalI,
          doneByWorker: new Array(ap.workers).fill(0),
          spanByWorker: new Array(ap.workers).fill(0),
          ranges: [],
        };
        const msg = `Camada 4/4 · APR-CL Wasm (${wLabel}) · Passo 5 · potências N^i mod e(t) · 0 / ${formatN(totalI)} · 0%`;
        $('lab-progress-label').textContent = msg;
        $('lab-progress-pct').textContent = '0%';
        $('lab-progress-bar').style.width = '0%';
        $('result-description').textContent = msg;
        for (let w = 0; w < ap.workers; w++) {
          const size = base + (w < rem ? 1 : 0);
          const startI = cursor;
          const endI = cursor + size;
          cursor = endI;
          ap.step5.spanByWorker[w] = size;
          postWasmTask(workerPool[w], {
            id: job.id,
            task: 'wasm_aprcl_step5_chunk',
            workerIndex: w,
            n: ap.plan.n,
            t: ap.plan.t,
            startI,
            endI,
          });
        }
        return;
      }
      $('lab-progress-label').textContent = `Camada 4/4 · APR-CL Wasm (${wLabel}) · Finalizando prova (Passos 4 e 5)…`;
      $('lab-progress-pct').textContent = '99%';
      $('lab-progress-bar').style.width = '99%';
      $('result-description').textContent = 'Finalizando prova APR-CL (Passo 4 e Passo 5)…';
      postWasmTask(workerPool[0], {
        id: job.id,
        task: 'wasm_aprcl_finalize',
        n: ap.plan.n,
        t: ap.plan.t,
        setup_ms: ap.plan.setup_ms,
        jacobi_ms: jacobiMs,
        records: ap.records,
      });
    }
    return;
  }

  if (data.type === 'aprcl_step5_tick' && activeJob.aprcl?.step5 && !activeJob.aprcl.aborted) {
    const ap = activeJob.aprcl;
    const s5 = ap.step5;
    const idx = data.workerIndex ?? 0;
    const span = s5.spanByWorker[idx] ?? 0;
    s5.doneByWorker[idx] = Math.min(span, Math.max(s5.doneByWorker[idx] ?? 0, data.done ?? 0));
    const totalDone = s5.doneByWorker.reduce((a, b) => a + b, 0);
    const ratio = Math.min(100, (totalDone / Math.max(1, s5.total)) * 100);
    const pct = Math.round(ratio);
    const wLabel = `${ap.workers} ${ap.workers === 1 ? 'núcleo' : 'núcleos'}`;
    const msg = `Camada 4/4 · APR-CL Wasm (${wLabel}) · Passo 5 · potências N^i mod e(t) · ${formatN(totalDone)} / ${formatN(s5.total)} · ${pct}%`;
    $('lab-progress-label').textContent = msg;
    $('lab-progress-pct').textContent = `${pct}%`;
    $('lab-progress-bar').style.width = `${ratio.toFixed(1)}%`;
    $('result-description').textContent = msg;
    return;
  }

  if (data.type === 'aprcl_step5_chunk_done' && activeJob.aprcl?.step5 && !activeJob.aprcl.aborted) {
    const job = activeJob;
    const ap = job.aprcl;
    const s5 = ap.step5;
    const res = data.result;
    if (res.composite) {
      ap.aborted = true;
      destroyWorker();
      const finalRes = {
        status: 'composite',
        reason: 'aprcl_step5',
        details: res.factor
          ? `Passo 5 APR-CL revelou divisor não trivial ${res.factor} (i = ${res.i}).`
          : `Passo 5 APR-CL detectou número composto (i = ${res.i}).`,
        ...(res.factor ? { factor: res.factor } : {}),
        certJson: null,
        orbits: ap.orbits,
        n: ap.plan.n,
        method: 'aprcl',
        map: ap.map,
        workers: ap.workers,
        bases: 0,
        elapsed: performance.now() - job.started,
      };
      finishRun();
      saveAndPresentPrimality(finalRes);
      return;
    }
    const idx = data.workerIndex ?? 0;
    s5.doneByWorker[idx] = s5.spanByWorker[idx] ?? 0;
    s5.ranges.push([res.start_i, res.end_i]);
    s5.remaining--;
    if (s5.remaining <= 0) {
      const step5Ms = performance.now() - s5.started;
      s5.ranges.sort((a, b) => a[0] - b[0]);
      const wLabel = `${ap.workers} ${ap.workers === 1 ? 'núcleo' : 'núcleos'}`;
      $('lab-progress-label').textContent = `Camada 4/4 · APR-CL Wasm (${wLabel}) · Emitindo certificado…`;
      $('lab-progress-pct').textContent = '99%';
      $('lab-progress-bar').style.width = '99%';
      postWasmTask(workerPool[0], {
        id: job.id,
        task: 'wasm_aprcl_finalize',
        n: ap.plan.n,
        t: ap.plan.t,
        setup_ms: ap.plan.setup_ms,
        jacobi_ms: ap.jacobiMs,
        step5_ms: step5Ms,
        step5_ranges: s5.ranges,
        records: ap.records,
      });
    }
    return;
  }

  if (data.type === 'aprcl_finalized' && activeJob.aprcl) {
    const job = activeJob;
    const ap = job.aprcl;
    const finalRes = {
      ...data.result,
      orbits: ap.orbits,
      map: ap.map,
      workers: ap.workers,
      elapsed: performance.now() - job.started,
    };
    finishRun();
    saveAndPresentPrimality(finalRes);
    return;
  }

  if (data.type === 'ecpp_preflight_ready' && activeJob.kind === 'primality') {
    const job = activeJob;
    if (data.preflight.done) {
      const r = data.preflight.result;
      finishRun();
      saveAndPresentPrimality({
        status: r.status,
        reason: r.reason,
        details: r.details,
        ...(r.factor ? { factor: r.factor } : {}),
        certJson: r.cert_json || null,
        orbits: data.orbits,
        n: job.n,
        method: 'ecpp',
        map: data.map,
        bases: 0,
        elapsed: performance.now() - job.started,
      });
      return;
    }
    const workers = Math.max(1, Math.min(navigator.hardwareConcurrency || 4, 12));
    const rootBits = BigInt(data.preflight.n).toString(2).length;
    job.ecpp = {
      totalDiscs: data.preflight.total_discs,
      orbits: data.orbits,
      map: data.map,
      workers,
      rootN: data.preflight.n,
      rootBits,
      curN: data.preflight.n,
      steps: [],
      seq: 0,
      phase2: false,
      remaining: 0,
      hits: [],
      aborted: false,
      depthLimit: 512,
      backtracks: 0,
    };
    job.parallel = workers > 1;
    ensureWorkerPool(workers);
    dispatchEcppSearch(job, false);
    return;
  }

  if (data.type === 'ecpp_search_done' && activeJob.ecpp && !activeJob.ecpp.aborted) {
    const job = activeJob;
    const ep = job.ecpp;
    if (data.seq !== ep.seq) return;
    if (Array.isArray(data.result?.hits)) {
      for (const h of data.result.hits) ep.hits.push(h);
    }
    ep.remaining--;
    if (ep.remaining > 0) return;
    if (ep.hits.length === 0) {
      if (!ep.phase2) {
        dispatchEcppSearch(job, true);
        return;
      }
      stopActive('error', `ECPP não encontrou curva CM válida na etapa ${ep.steps.length + 1} (${BigInt(ep.curN).toString(2).length} bits).`, true);
      return;
    }
    ep.hits.sort((a, b) => (b.k_bits - a.k_bits) || (a.deg - b.deg));
    const cands = ep.hits.slice(0, 16).map(h => ({ m: h.m, q: h.q, disc_idx: h.disc_idx }));
    const curBits = BigInt(ep.curN).toString(2).length;
    $('result-description').textContent = `ECPP · Etapa ${ep.steps.length + 1}: construindo curva CM (${curBits}b, ${ep.hits.length} candidatos)…`;
    postWasmTask(workerPool[0], {
      id: job.id,
      task: 'wasm_ecpp_build_step',
      seq: ep.seq,
      n: ep.curN,
      cands,
    });
    return;
  }

  if (data.type === 'ecpp_step_built' && activeJob.ecpp && !activeJob.ecpp.aborted) {
    const job = activeJob;
    const ep = job.ecpp;
    if (data.seq !== ep.seq) return;
    if (!data.result?.found) {
      if (!ep.phase2) {
        dispatchEcppSearch(job, true);
        return;
      }
      stopActive('error', `ECPP não conseguiu validar curva/ponto na etapa ${ep.steps.length + 1}.`, true);
      return;
    }
    const step = data.result.step;
    const prevBits = BigInt(ep.curN).toString(2).length;
    ep.steps.push(step);
    ep.curN = step.q;
    const qBits = BigInt(step.q).toString(2).length;
    const span = Math.max(1, ep.rootBits - 64);
    const pct = Math.min(98, Math.max(1, Math.round(((ep.rootBits - qBits) / span) * 100)));
    const wLabel = `${ep.workers} ${ep.workers === 1 ? 'núcleo' : 'núcleos'}`;
    const msg = `Camada 4/4 · ECPP Wasm (${wLabel}) · Etapa ${ep.steps.length}: ${prevBits}b → ${qBits}b (D = ${step.d}) · ${pct}%`;
    $('lab-progress-wrap').hidden = false;
    $('lab-progress-label').textContent = msg;
    $('lab-progress-pct').textContent = `${pct}%`;
    $('lab-progress-bar').style.width = `${pct}%`;
    $('result-description').textContent = msg;

    if (qBits <= 64) {
      $('lab-progress-label').textContent = `Camada 4/4 · ECPP Wasm (${wLabel}) · Finalizando cadeia (${ep.steps.length} etapas) + base APR-CL…`;
      $('lab-progress-pct').textContent = '99%';
      $('lab-progress-bar').style.width = '99%';
      postWasmTask(workerPool[0], {
        id: job.id,
        task: 'wasm_ecpp_finalize',
        n: ep.rootN,
        steps: ep.steps,
        basePrime: step.q,
        proveMs: performance.now() - job.started,
      });
      return;
    }
    if (ep.steps.length >= ep.depthLimit) {
      stopActive('error', `Limite de profundidade ECPP (${ep.depthLimit} etapas) atingido.`, true);
      return;
    }
    dispatchEcppSearch(job, false);
    return;
  }

  if (data.type === 'ecpp_finalized' && activeJob.ecpp) {
    const job = activeJob;
    const ep = job.ecpp;
    const finalRes = {
      ...data.result,
      orbits: ep.orbits,
      map: ep.map,
      workers: ep.workers,
      elapsed: performance.now() - job.started,
    };
    finishRun();
    saveAndPresentPrimality(finalRes);
    return;
  }

  if (data.type === 'progress') {
    const count = data.total === undefined ? '' : ` · ${formatN(data.done)} de ${formatN(data.total)}`;
    const msg = data.stage + count;
    if (activeJob.kind === 'primality') {
      $('result-description').textContent = msg;
      if (data.total > 0) {
        const ratio = Math.min(100, (data.done / data.total) * 100);
        $('lab-progress-wrap').hidden = false;
        $('lab-progress-label').textContent = `Camada 4/4 · ${msg}`;
        $('lab-progress-pct').textContent = `${Math.round(ratio)}%`;
        $('lab-progress-bar').style.width = `${ratio.toFixed(1)}%`;
      }
    } else {
      $('shor-description').textContent = msg;
    }
  } else if (data.type === 'error') {
    stopActive('error', data.details, Boolean(activeJob?.parallel));
  } else if (data.type === 'result') {
    const kind = activeJob.kind;
    const { result } = data;
    finishRun();
    if (kind === 'primality') saveAndPresentPrimality(result);
    else showShorResult(result);
  }
}

function dispatchEcppSearch(job, phase2) {
  const ep = job.ecpp;
  ep.seq++;
  ep.phase2 = phase2;
  ep.hits = [];
  ep.remaining = ep.workers;
  const curBits = BigInt(ep.curN).toString(2).length;
  const wLabel = `${ep.workers} ${ep.workers === 1 ? 'núcleo' : 'núcleos'}`;
  const msg = `Camada 4/4 · ECPP Wasm (${wLabel}) · Etapa ${ep.steps.length + 1}: buscando curva CM (${curBits} bits${phase2 ? ', Fase 2 + ECM' : ''})…`;
  $('lab-progress-wrap').hidden = false;
  $('lab-progress-label').textContent = msg;
  $('result-description').textContent = msg;
  const total = ep.totalDiscs;
  const base = Math.floor(total / ep.workers);
  const rem = total % ep.workers;
  let cursor = 0;
  for (let w = 0; w < ep.workers; w++) {
    const size = base + (w < rem ? 1 : 0);
    const startIdx = cursor;
    const endIdx = cursor + size;
    cursor = endIdx;
    postWasmTask(workerPool[w], {
      id: job.id,
      task: 'wasm_ecpp_search_chunk',
      workerIndex: w,
      seq: ep.seq,
      n: ep.curN,
      startIdx,
      endIdx,
      phase2Budget: phase2,
    });
  }
}

function ensureWorkerPool(count = 1) {
  while (workerPool.length < count) {
    const worker = new Worker(new URL('./worker.mjs?v=26', import.meta.url), { type: 'module' });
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

/* ==================== ABA 2: LABORATÓRIO ANIMADO EM 4 CAMADAS ==================== */
const presetValueMap = new Map();
function presetDecimalValue(btn) {
  if (!presetValueMap.has(btn)) {
    try {
      presetValueMap.set(btn, parseInteger(btn.dataset.example));
    } catch {
      presetValueMap.set(btn, null);
    }
  }
  return presetValueMap.get(btn);
}

function syncPresets(currentN = null) {
  for (const btn of presetButtons) {
    const match = currentN !== null && (btn.dataset.example === currentN || presetDecimalValue(btn) === currentN);
    btn.setAttribute('aria-pressed', String(match));
  }
}

function currentInputBits() {
  try {
    const val = BigInt(parseInteger(input.value.replace(/^\s*−/, '-')));
    return val > 0n ? val.toString(2).length : 0;
  } catch { return 0; }
}

function updateHint() {
  const m = methodSelect.value;
  if (m === 'rapido') {
    $('method-hint').textContent = 'Escada de órbitas (r = 8 e R_D) + resultado exato até 64 bits. Acima disso, 32 rodadas aleatórias ou Lucas–Lehmer.';
    return;
  }
  if (m === 'grh') {
    $('method-hint').textContent = 'Prova determinística polinomial sem sorteio (Miller–Bach até 2·ln²N sob a Hipótese de Riemann Generalizada).';
    return;
  }
  const bits = currentInputBits();
  if (m === 'special') {
    $('method-hint').textContent = 'Provas determinísticas em Rust Wasm para Mersenne (Lucas–Lehmer com Toom-3 + Goldilocks NTT), Proth, Pépin/Fermat e LLR (Riesel) até 100.000+ bits.';
    return;
  }
  if (m === 'aprcl') {
    const est = bits > 1500
      ? ` Estimativa (${bits}b): ~5–30 s em Rust Wasm paralelo.`
      : bits > 700
        ? ` Estimativa (${bits}b): ~2–6 s em Rust Wasm paralelo.`
        : bits > 300
          ? ` Estimativa (${bits}b): ~0,2–1,5 s em Rust Wasm paralelo.`
          : ' Estimativa: instantâneo (< 100 ms) em Rust Wasm.';
    $('method-hint').textContent = 'APR-CL v3 por Somas de Jacobi em ℤ_N[ζ_{p^k}] (incondicional, sem GRH) compilado para WebAssembly multi-worker.' + est;
    return;
  }
  if (m === 'ecpp') {
    const est = bits > 1500
      ? ` Aviso (${bits}b): ECPP em Wasm pode levar minutos; para auditar 2.048b rapidamente use o Auditor abaixo ou APR-CL.`
      : bits > 700
        ? ` Estimativa (${bits}b): ~10–60 s em Rust Wasm multi-worker.`
        : bits > 300
          ? ` Estimativa (${bits}b): ~1–10 s em Rust Wasm multi-worker.`
          : ' Estimativa: fração de segundo gerando cadeia compacta de curvas CM.';
    $('method-hint').textContent = 'ECPP Atkin–Morain / Goldwasser–Kilian com 1.638 discriminantes (Hilbert + Weber) e ECM em Rust WebAssembly multi-worker.' + est;
    return;
  }
  if (m === 'phi-opt') {
    const est = bits > 40 ? ` ⚠ Alto custo (${bits}b): prefira APR-CL acima de 40 bits.` : '';
    $('method-hint').textContent = 'Anel ciclotômico irredutível Φᵣ(X) com cota combinatória assimétrica (p < √N) e pares recíprocos em Rust Wasm.' + est;
    return;
  }
  if (m === 'ciclotomico') {
    const est = bits > 48
      ? ` ⚠ Alto custo (${bits} bits): prova incondicional em JS pode levar minutos ou horas; prefira "Teste rápido" ou "Miller–Bach · GRH".`
      : bits >= 35
        ? ` Aviso (${bits} bits): prova incondicional pode levar dezenas de segundos.`
        : bits >= 25
          ? ` Estimativa (${bits} bits): ~0,5–3 s em paralelo no navegador.`
          : bits > 0 ? ` Estimativa (${bits} bits): instantâneo (< 0,2 s).` : '';
    $('method-hint').textContent = 'Anel ciclotômico irredutível Φᵣ(X) + cota de Lenstra + Pares Recíprocos em múltiplos núcleos.' + est;
    return;
  }
  $('method-hint').textContent = `Prova exata incondicional distribuída em paralelo pelos núcleos do navegador${bits > 28 ? ` (⚠ ${bits} bits pode demorar)` : ''}.`;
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
}

function renderNChip(el, prefix, n) {
  if (!el) return;
  const raw = String(n);
  const absLen = raw.startsWith('-') ? raw.length - 1 : raw.length;
  if (absLen < 24) {
    el.textContent = prefix + formatN(raw);
    return;
  }
  const chip = document.createElement('span');
  chip.className = 'num-tip mono';
  chip.tabIndex = 0;
  chip.dataset.full = raw;
  chip.dataset.digits = String(absLen);
  chip.setAttribute('aria-label', `${absLen} dígitos: ${raw.slice(0, 7)}…${raw.slice(-5)}. Passe o mouse ou clique para ver completo.`);
  chip.textContent = `${raw.slice(0, 7)}…${raw.slice(-5)} (${integers.format(absLen)} díg.)`;
  el.replaceChildren(document.createTextNode(prefix), chip);
}

function panel(state, n, description) {
  $('result-panel').dataset.state = state;
  $('result-panel').setAttribute('aria-busy', String(state === 'running'));
  $('verdict').textContent = statusText[state];
  renderNChip($('result-n'), 'N = ', n);
  renderCompactText($('result-description'), description);
  $('result-icon').setAttribute('href', '#i-' + (statusIcon[state] ?? 'info'));
  $('switch-fast').hidden = state !== 'running' || activeJob?.method === 'rapido';
}

function evidence(text = '') {
  renderCompactText($('evidence'), text);
  $('evidence').hidden = !text;
}

/* ==================== RESUMO + TOOLTIP DE NÚMEROS GRANDES ==================== */
const LONG_NUM_RE = /\d{1,3}(?:\.\d{3}){6,}|\d{18,}/g;
let tipHideTimer = null;
let activeTipChip = null;

function renderCompactText(el, rawText) {
  if (!el) return;
  const text = String(rawText ?? '');
  LONG_NUM_RE.lastIndex = 0;
  if (!LONG_NUM_RE.test(text)) {
    el.textContent = text;
    return;
  }
  LONG_NUM_RE.lastIndex = 0;
  const frag = document.createDocumentFragment();
  let last = 0;
  let match;
  while ((match = LONG_NUM_RE.exec(text)) !== null) {
    if (match.index > last) frag.append(document.createTextNode(text.slice(last, match.index)));
    const token = match[0];
    const raw = token.replaceAll('.', '');
    if (raw.length >= 18) {
      const chip = document.createElement('span');
      chip.className = 'num-tip mono';
      chip.tabIndex = 0;
      chip.dataset.full = raw;
      chip.dataset.digits = String(raw.length);
      chip.setAttribute('aria-label', `${raw.length} dígitos: ${raw.slice(0, 7)}…${raw.slice(-5)}. Passe o mouse ou clique para ver completo.`);
      chip.textContent = `${raw.slice(0, 7)}…${raw.slice(-5)}`;
      frag.append(chip);
    } else {
      frag.append(document.createTextNode(token));
    }
    last = match.index + token.length;
  }
  if (last < text.length) frag.append(document.createTextNode(text.slice(last)));
  el.replaceChildren(frag);
}

function positionNumTooltip(chip) {
  const tip = $('num-tooltip');
  if (!tip || tip.hidden || !chip) return;
  const rect = chip.getBoundingClientRect();
  const margin = 12;
  const gap = 8;
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const tw = tip.offsetWidth;
  const th = tip.offsetHeight;
  let left = rect.left + rect.width / 2 - tw / 2;
  left = Math.max(margin, Math.min(left, vw - tw - margin));
  let top = rect.top - th - gap;
  if (top < margin) top = Math.min(rect.bottom + gap, vh - th - margin);
  if (top < margin) top = margin;
  tip.style.left = `${Math.round(left)}px`;
  tip.style.top = `${Math.round(top)}px`;
}

function showNumTooltip(chip) {
  const tip = $('num-tooltip');
  if (!tip || !chip?.dataset?.full) return;
  clearTimeout(tipHideTimer);
  tipHideTimer = null;
  activeTipChip = chip;
  $('num-tooltip-meta').textContent = `${chip.dataset.digits} dígitos`;
  $('num-tooltip-val').textContent = chip.dataset.full;
  $('num-tooltip-copy').textContent = 'Copiar';
  tip.hidden = false;
  positionNumTooltip(chip);
}

function hideNumTooltip(immediate = false) {
  const tip = $('num-tooltip');
  if (!tip) return;
  clearTimeout(tipHideTimer);
  const doHide = () => {
    tip.hidden = true;
    activeTipChip = null;
  };
  if (immediate) doHide();
  else tipHideTimer = setTimeout(doHide, 180);
}

document.addEventListener('mouseover', e => {
  const chip = e.target?.closest?.('.num-tip');
  if (chip) showNumTooltip(chip);
  else if (e.target?.closest?.('#num-tooltip')) clearTimeout(tipHideTimer);
});
document.addEventListener('mouseout', e => {
  const fromTip = e.target?.closest?.('.num-tip, #num-tooltip');
  if (!fromTip) return;
  const toTip = e.relatedTarget?.closest?.('.num-tip, #num-tooltip');
  if (!toTip) hideNumTooltip(false);
});
document.addEventListener('focusin', e => {
  const chip = e.target?.closest?.('.num-tip');
  if (chip) showNumTooltip(chip);
});
document.addEventListener('focusout', e => {
  const fromTip = e.target?.closest?.('.num-tip, #num-tooltip');
  if (!fromTip) return;
  const toTip = e.relatedTarget?.closest?.('.num-tip, #num-tooltip');
  if (!toTip) hideNumTooltip(false);
});
document.addEventListener('click', e => {
  const chip = e.target?.closest?.('.num-tip');
  if (chip) {
    if (activeTipChip === chip && !$('num-tooltip').hidden) hideNumTooltip(true);
    else showNumTooltip(chip);
    return;
  }
  if (!e.target?.closest?.('#num-tooltip')) hideNumTooltip(true);
});
document.addEventListener('keydown', e => {
  if (e.key === 'Escape') hideNumTooltip(true);
});
window.addEventListener('resize', () => {
  if (activeTipChip && !$('num-tooltip').hidden) positionNumTooltip(activeTipChip);
});
window.addEventListener('scroll', () => {
  if (activeTipChip && !$('num-tooltip').hidden) positionNumTooltip(activeTipChip);
}, { passive: true });
$('num-tooltip-copy')?.addEventListener('click', async e => {
  e.stopPropagation();
  const full = $('num-tooltip-val')?.textContent || '';
  if (!full) return;
  try {
    await navigator.clipboard.writeText(full);
    $('num-tooltip-copy').textContent = 'Copiado!';
    setTimeout(() => { $('num-tooltip-copy').textContent = 'Copiar'; }, 1400);
  } catch {
    $('num-tooltip-copy').textContent = 'Erro';
  }
});

function methodLabel(result) {
  if (result.reason === 'mr64') return 'Miller–Rabin · 64 bits';
  if (result.reason === 'mr32') return 'Miller–Rabin · 32 bases';
  if (result.reason === 'miller_bach_grh' || result.reason === 'grh_witness' || result.reason === 'grh_divisor') return 'Miller–Bach · GRH';
  if (result.reason === 'lucas_lehmer') return 'Lucas–Lehmer';
  if (result.reason === 'fast_small') return 'Verificação direta';
  if (result.reason === 'residuo_r8') return result.factor ? 'Órbita r = 8 · Fator MDC' : 'Observador r = 8';
  if (result.reason === 'residuo_orbita_d' || result.reason === 'divisor_orbita_d' || result.reason === 'orbita_rd') return 'Órbita Ortogonal R_D';
  if (result.reason === 'orbita_r8') return result.factor ? 'Órbita r = 8 · Fator MDC' : 'Observador r = 8';
  if (result.reason === 'aprcl_jacobi') return result.workers > 1 ? `APR-CL · ${result.workers} núcleos Wasm` : 'APR-CL · Rust Wasm';
  if (result.reason === 'ecpp_cm') return result.workers > 1 ? `ECPP · ${result.workers} núcleos Wasm` : 'ECPP · Rust Wasm';
  if (result.reason === 'special_form' || result.reason === 'mersenne_ll' || result.reason === 'proth' || result.reason === 'pepin' || result.reason === 'llr') return 'Formas Especiais · Rust Wasm';
  if (result.reason === 'poly_cert') return 'Ciclotômico Φᵣ · Wasm';
  if (result.reason === 'potencia_perfeita_orbita') return 'Quadrado Perfeito · Órbita';
  if (result.reason === 'congruencias_ciclotomicas') return result.workers > 1 ? `Ciclotômico Φᵣ · ${result.workers} núcleos` : 'Ciclotômico Φᵣ · Lenstra';
  if (['dois', 'par', 'menor_que_dois'].includes(result.reason)) return 'Verificação direta';
  return methods[result.method] ?? 'Autômato Primo';
}

function buildLabStages(result) {
  const n = BigInt(result.n);
  const map = result.map;
  const s1Found = map?.first && n % BigInt(map.first.index) === 0n && BigInt(map.first.index) < n;
  const r8 = result.orbits?.r8;
  const rd = result.orbits?.rd;
  const r8Hit = r8?.status === 'composite';
  const rdHit = rd?.status === 'composite';

  const s1 = {
    num: 'CAMADA 1', name: 'Janela de Pascal (1..48)',
    status: s1Found ? 'hit' : (n < 2n ? 'skip' : 'pass'),
    badge: s1Found ? `Divisor ${map.first.index}!` : (n < 2n ? '—' : 'Silêncio (0)'),
    body: s1Found ? `Célula k = ${map.first.index} revelou o resíduo ${formatShort(map.first.value)}.` : 'Todas as 48 células visíveis zeraram.',
  };
  const s2 = {
    num: 'CAMADA 2', name: 'Anel r = 8 · ℤ_N[√2]',
    status: r8Hit ? 'hit' : (!r8 || r8.status === 'outside' ? 'skip' : 'pass'),
    badge: r8Hit ? (r8.factor ? `MDC = ${formatShort(r8.factor)}` : 'Defeito!') : (!r8 || r8.status === 'outside' ? '—' : 'Silêncio (0,0)'),
    body: r8Hit ? (r8.factor ? `Defeito quebrou simetria e MDC extraiu ${formatShort(r8.factor)}.` : 'Resíduo não nulo em ℤ_N[√2] prova que N é composto.')
      : (!r8 || r8.status === 'outside' ? 'Requer N ímpar ≥ 3.' : `Alvo atingido (k mod 8 = ${r8.orbit?.kMod8 ?? 0}).`),
  };
  const s3 = {
    num: 'CAMADA 3', name: 'Anel Ortogonal R_D',
    status: !rd ? 'skip' : (rdHit ? 'hit' : 'pass'),
    badge: !rd ? 'Poupada' : (rdHit ? `Pego! D=${rd.d ?? '?'}` : `Silêncio D=${rd.d ?? '?'}`),
    body: !rd ? 'Poupada: camada anterior decidiu.' : (rdHit ? `X^N ≢ 1 − X falhou com D = ${rd.d ?? '?'} (Jacobi −1).` : `Sobreviveu à checagem anti-Carmichael (D = ${rd.d ?? '?'}).`),
  };
  const s4Done = !r8Hit && !rdHit && n >= 2n && (n === 2n || n % 2n !== 0n);
  const s4 = {
    num: 'CAMADA 4', name: !s4Done ? (methods[result.method] ?? 'Validação final') : methodLabel(result),
    status: !s4Done ? 'skip' : (result.status === 'composite' ? 'hit' : 'pass'),
    badge: !s4Done ? 'Poupada' : (result.status === 'composite' ? 'Composto' : 'Validado'),
    body: !s4Done ? 'Poupada: camada anterior decidiu.' : (result.reason === 'congruencias_ciclotomicas' ? `Anel Φ_${result.r} validado (${result.workers ?? 1} núcleo(s)).` : result.details),
  };
  return [s1, s2, s3, s4];
}

function paintLabStageCards(stages, activeIdx = -1, pct4 = 100) {
  $('lab-pipeline').innerHTML = stages.map((st, idx) => {
    const isCurrent = idx === activeIdx;
    const isPending = activeIdx >= 0 && idx > activeIdx;
    const shown = isCurrent ? 'running' : (isPending ? 'pending' : st.status);
    const badge = isCurrent ? 'Executando…' : (isPending ? 'Aguardando' : st.badge);
    const bar = (idx === 3 && isCurrent)
      ? `<div class="progress-track" style="height:4px;margin-top:4px"><div style="width:${Math.round(pct4)}%"></div></div>`
      : '';
    const desc = isCurrent ? 'Executando esta etapa agora…' : (isPending ? 'Na fila do pipeline…' : st.body);
    return `<div class="pipe-card ${isCurrent ? 'is-running' : (shown === 'hit' ? 'is-hit' : '')} ${isPending ? 'is-pending' : ''}">
      <div class="pipe-head"><span class="pipe-num">${escapeHtml(st.num)}</span><span class="pipe-badge ${escapeHtml(shown)}">${escapeHtml(badge)}</span></div>
      <strong>${escapeHtml(st.name)}</strong>
      <p>${escapeHtml(desc)}</p>${bar}
    </div>`;
  }).join('');
}

function renderLabRadarSvg(result, animState = null) {
  const svg = $('orbit-svg');
  if (!svg) return;
  const r8 = result.orbits?.r8;
  const rd = result.orbits?.rd;
  const r8Hit = r8?.status === 'composite';
  const rdHit = rd?.status === 'composite';
  const cx1 = 145, cy1 = 126, R = 74, cx2 = 415, cy2 = 126;
  const isAnim = animState !== null;
  const phase = isAnim ? animState.phase : 4;
  const p = isAnim ? animState.phasePct : 1;
  const kMod8 = r8?.orbit?.kMod8 ?? 0;

  let out = `<text x="${cx1}" y="24" text-anchor="middle" font-size="13" font-weight="600" fill="#f0f1ee">Anel r = 8 · ℤ_N[√2]</text>`;
  out += `<circle cx="${cx1}" cy="${cy1}" r="${R}" fill="none" stroke="#2b2f30" stroke-width="1.5" />`;
  for (let i = 0; i < 8; i++) {
    const ang = i * (Math.PI * 2 / 8) - Math.PI / 2;
    const hitT = r8 && kMod8 === i && phase >= 2;
    out += `<circle cx="${(cx1 + Math.cos(ang) * R).toFixed(1)}" cy="${(cy1 + Math.sin(ang) * R).toFixed(1)}" r="${hitT ? 7 : 4}" fill="${hitT ? '#86e391' : '#141719'}" stroke="${hitT ? '#86e391' : '#383f41'}" stroke-width="1.5" />`;
  }

  if (phase === 1) {
    out += `<text x="${cx1}" y="${cy1 + 4}" text-anchor="middle" font-size="12" fill="#9ea5a0">Aguardando</text>`;
    out += `<text x="${cx1}" y="226" text-anchor="middle" font-size="12" fill="#9ea5a0">Aguardando Pascal</text>`;
  } else if (phase === 2 && r8 && r8.status !== 'outside') {
    const tAng = kMod8 * (Math.PI * 2 / 8) - Math.PI / 2;
    const finalAng = r8Hit ? tAng + 0.95 : tAng;
    const curAng = finalAng - (1 - p) * (1.65 * Math.PI * 2);
    const px = cx1 + Math.cos(curAng) * (R - 4), py = cy1 + Math.sin(curAng) * (R - 4);
    const col = r8Hit && p > 0.78 ? '#eec18b' : '#c2f780';
    out += `<line x1="${cx1}" y1="${cy1}" x2="${px.toFixed(1)}" y2="${py.toFixed(1)}" stroke="${col}" stroke-width="2.5" stroke-linecap="round" />`;
    out += `<circle cx="${px.toFixed(1)}" cy="${py.toFixed(1)}" r="7" fill="${col}" /><circle cx="${px.toFixed(1)}" cy="${py.toFixed(1)}" r="13" fill="${col}" opacity="0.22" />`;
    out += `<circle cx="${cx1}" cy="${cy1}" r="4" fill="#f0f1ee" />`;
    out += `<text x="${cx1}" y="226" text-anchor="middle" font-size="12" font-weight="600" fill="${col}">Girando órbita r = 8 (${Math.round(p * 100)}%)</text>`;
  } else if (r8 && r8.status !== 'outside') {
    const tAng = kMod8 * (Math.PI * 2 / 8) - Math.PI / 2;
    out += `<line x1="${cx1}" y1="${cy1}" x2="${(cx1 + Math.cos(tAng) * (R - 10)).toFixed(1)}" y2="${(cy1 + Math.sin(tAng) * (R - 10)).toFixed(1)}" stroke="#86e391" stroke-width="2.5" stroke-linecap="round" />`;
    if (r8Hit) {
      const dAng = tAng + 0.95;
      const dx = cx1 + Math.cos(dAng) * (R - 6), dy = cy1 + Math.sin(dAng) * (R - 6);
      out += `<line x1="${cx1}" y1="${cy1}" x2="${dx.toFixed(1)}" y2="${dy.toFixed(1)}" stroke="#eec18b" stroke-width="2.5" stroke-dasharray="5 3" />`;
      out += `<circle cx="${dx.toFixed(1)}" cy="${dy.toFixed(1)}" r="5.5" fill="#eec18b" />`;
    }
    out += `<circle cx="${cx1}" cy="${cy1}" r="4" fill="#f0f1ee" />`;
    out += `<text x="${cx1}" y="226" text-anchor="middle" font-size="12" font-weight="600" fill="${r8Hit ? '#eec18b' : '#86e391'}">${r8Hit ? (r8.factor ? `MDC extraiu ${formatShort(r8.factor)}!` : 'Defeito! Composto') : 'Silêncio (0, 0)'}</text>`;
  } else {
    out += `<text x="${cx1}" y="226" text-anchor="middle" font-size="12" fill="#9ea5a0">Fora do domínio</text>`;
  }

  out += `<line x1="226" y1="${cy1}" x2="334" y2="${cy1}" stroke="#2b2f30" stroke-width="1.5" stroke-dasharray="5 5" />`;
  if (phase === 3 && p < 0.32 && rd) {
    const bx = 226 + (334 - 226) * (p / 0.32);
    out += `<circle cx="${bx.toFixed(1)}" cy="${cy1}" r="5.5" fill="#c2f780" />`;
  }

  out += `<text x="${cx2}" y="24" text-anchor="middle" font-size="13" font-weight="600" fill="#f0f1ee">Anel Ortogonal R_D ${result.reason === 'congruencias_ciclotomicas' ? '+ Φᵣ' : ''}</text>`;
  out += `<circle cx="${cx2}" cy="${cy2}" r="${R}" fill="none" stroke="#2b2f30" stroke-width="1.5" />`;
  out += `<ellipse cx="${cx2}" cy="${cy2}" rx="${R}" ry="36" fill="none" stroke="${rdHit && phase >= 3 ? '#eec18b' : '#c2f780'}" stroke-width="1.5" opacity="0.6" />`;
  out += `<ellipse cx="${cx2}" cy="${cy2}" rx="36" ry="${R}" fill="none" stroke="#2b2f30" stroke-width="1.2" opacity="0.6" />`;

  if (phase < 3) {
    out += `<text x="${cx2}" y="${cy2 + 4}" text-anchor="middle" font-size="12" fill="#9ea5a0">${!rd && phase >= 3 ? 'Poupada' : 'Em espera'}</text>`;
    out += `<text x="${cx2}" y="226" text-anchor="middle" font-size="12" fill="#9ea5a0">${phase === 1 ? '—' : 'Aguardando r = 8'}</text>`;
  } else if (phase === 3 && rd) {
    const orbP = Math.max(0, (p - 0.2) / 0.8);
    const a1 = orbP * Math.PI * 2.2;
    const a2 = rdHit ? -orbP * Math.PI * 1.45 + 1.2 : -orbP * Math.PI * 2.2;
    out += `<circle cx="${(cx2 + Math.cos(a1) * R).toFixed(1)}" cy="${(cy2 + Math.sin(a1) * 36).toFixed(1)}" r="6" fill="#c2f780" />`;
    out += `<circle cx="${(cx2 + Math.cos(a2) * R).toFixed(1)}" cy="${(cy2 + Math.sin(a2) * 36).toFixed(1)}" r="6" fill="${rdHit && orbP > 0.7 ? '#eec18b' : '#86e391'}" />`;
    out += `<circle cx="${cx2}" cy="${cy2}" r="4" fill="#f0f1ee" />`;
    out += `<text x="${cx2}" y="226" text-anchor="middle" font-size="12" font-weight="600" fill="#c2f780">Testando R_D (D = ${rd.d ?? '?'}) · ${Math.round(orbP * 100)}%</text>`;
  } else if (phase === 4 && isAnim && animState.showStage4Ring) {
    const circ = 2 * Math.PI * 46;
    out += `<circle cx="${cx2}" cy="${cy2}" r="46" fill="#141719" stroke="#2b2f30" stroke-width="4" />`;
    out += `<circle cx="${cx2}" cy="${cy2}" r="46" fill="none" stroke="#86e391" stroke-width="4.5" stroke-dasharray="${(circ * p).toFixed(1)} ${circ.toFixed(1)}" transform="rotate(-90 ${cx2} ${cy2})" />`;
    out += `<text x="${cx2}" y="${cy2 + 4}" text-anchor="middle" font-size="13" font-weight="700" fill="#86e391">${Math.round(p * 100)}%</text>`;
    out += `<text x="${cx2}" y="226" text-anchor="middle" font-size="12" font-weight="600" fill="#86e391">Certificando Camada 4…</text>`;
  } else {
    if (rd) {
      out += `<line x1="${cx2}" y1="${cy2}" x2="${(cx2 + R * 0.68).toFixed(1)}" y2="${cy2 - 22}" stroke="#86e391" stroke-width="2.2" />`;
      out += `<circle cx="${(cx2 + R * 0.68).toFixed(1)}" cy="${cy2 - 22}" r="5" fill="#86e391" />`;
      if (rdHit) {
        out += `<line x1="${cx2}" y1="${cy2}" x2="${(cx2 - R * 0.56).toFixed(1)}" y2="${cy2 + 34}" stroke="#eec18b" stroke-width="2.5" stroke-dasharray="5 3" />`;
        out += `<circle cx="${(cx2 - R * 0.56).toFixed(1)}" cy="${cy2 + 34}" r="6" fill="#eec18b" />`;
      }
    }
    out += `<circle cx="${cx2}" cy="${cy2}" r="4" fill="#f0f1ee" />`;
    out += `<text x="${cx2}" y="226" text-anchor="middle" font-size="12" font-weight="600" fill="${rd ? (rdHit ? '#eec18b' : '#86e391') : '#9ea5a0'}">${!rd ? 'Poupada (pego em r=8)' : rdHit ? `D=${rd.d ?? '?'} · Composto!` : `D=${rd.d ?? '?'} · Silêncio (0,0)`}</text>`;
  }
  svg.innerHTML = out;
}

function createCellButtons(map) {
  const grid = $('cell-grid');
  grid.replaceChildren();
  const list = [];
  for (const cell of map.cells) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'cell';
    btn.textContent = '·';
    btn.addEventListener('click', () => {
      renderCompactText($('cell-info'), `Célula k = ${cell.index} · resíduo = ${formatN(cell.value)}${map.first?.index === cell.index ? ' · primeira ativa' : ''}`);
    });
    grid.append(btn);
    list.push({ btn, cell });
  }
  return list;
}

function revealCell(item, isFirst, isCursor) {
  const { btn, cell } = item;
  const active = cell.value !== '0';
  btn.textContent = cell.value.length > 4 ? cell.value.slice(0, 3) + '…' : cell.value;
  btn.classList.toggle('cell-cursor', isCursor);
  btn.classList.toggle('active', active);
  btn.classList.toggle('first', isFirst);
}

function finalizePrimality(res) {
  labReplay = null;
  $('lab-skip-anim').hidden = true;
  $('lab-progress-wrap').hidden = true;
  const { result, stages, cellButtons } = res;
  panel(result.status, result.n, result.details);
  evidence();
  if (result.status === 'composite') {
    const value = BigInt(result.n);
    const candidate = BigInt(result.map?.first?.index ?? result.factor ?? 0);
    if (candidate > 1n && candidate < value && value % candidate === 0n) {
      evidence(`${result.n} = ${candidate} × ${value / candidate}`);
    }
  }
  $('duration').textContent = `Cálculo real: ${duration(result.elapsed)}`;
  $('result-method').textContent = methodLabel(result);
  renderNChip($('map-n'), 'N = ', result.n);
  const act = result.map.cells.filter(c => c.value !== '0').length;
  $('map-summary').textContent = result.map.cells.length === 0
    ? 'Sem coeficientes internos para esta entrada.'
    : act ? `${act} célula(s) ativa(s) · primeira: k = ${result.map.first.index}.`
      : 'Todos os resíduos exibidos (1..48) são zero.';
  for (const item of cellButtons) revealCell(item, result.map.first?.index === item.cell.index, false);
  if (cellButtons.length > 0) {
    const fc = result.map.first ?? result.map.cells[0];
    renderCompactText($('cell-info'), `Célula k = ${fc.index} · resíduo = ${formatN(fc.value)}${result.map.first ? ' · primeira ativa' : ''}`);
  }
  const certBar = $('cert-export-bar');
  if (result.certJson) {
    certBar.hidden = false;
    const kb = (result.certJson.length / 1024).toFixed(2).replace('.', ',');
    $('cert-export-info').textContent = `${methodLabel(result)} · ${kb} KB JSON (schema automato-primo-cert-v1)`;
    certBar.dataset.certJson = result.certJson;
    certBar.dataset.certName = `automato_${result.method}_${BigInt(result.n).toString(2).length}b.json`;
  } else {
    certBar.hidden = true;
    delete certBar.dataset.certJson;
  }
  paintLabStageCards(stages, -1, 100);
  const tagParts = ['r = 8'];
  if (result.orbits?.rd?.d) tagParts.push(`D = ${result.orbits.rd.d}`);
  if (result.r && result.r !== 8) tagParts.push(result.reason === 'congruencias_ciclotomicas' ? `Φ_${result.r}` : `r = ${result.r}`);
  $('orbit-tag').textContent = tagParts.join(' · ');
  renderCompactText($('orbit-summary'), result.orbits?.details || result.details);
  renderLabRadarSvg(result, null);
}

function tickLabReplay(dt) {
  const rp = labReplay;
  if (!rp) return;
  rp.elapsed += dt;
  const { result, stages, cellButtons } = rp.res;
  const D1 = cellButtons.length > 0 ? 1.85 : 0.35;
  const D2 = (result.orbits?.r8 && result.orbits.r8.status !== 'outside') ? 1.6 : 0.3;
  const D3 = result.orbits?.rd ? 1.6 : 0;
  const D4 = (!result.orbits?.rd && result.orbits?.r8?.status === 'composite') || result.orbits?.rd?.status === 'composite' || BigInt(result.n) < 3n || BigInt(result.n) % 2n === 0n ? 0 : 1.1;
  const total = D1 + D2 + D3 + D4;
  const e = rp.elapsed;
  const pct = Math.min(100, (e / Math.max(0.1, total)) * 100);
  $('lab-progress-bar').style.width = pct.toFixed(1) + '%';
  $('lab-progress-pct').textContent = Math.round(pct) + '%';

  if (e >= total) { finalizePrimality(rp.res); return; }

  if (e < D1) {
    const p1 = Math.min(1, e / D1);
    const rev = Math.min(cellButtons.length, Math.floor(p1 * cellButtons.length) + 1);
    $('lab-progress-label').textContent = `Camada 1/4 · Varrendo linha de Pascal (k = ${Math.max(1, rev)} de ${cellButtons.length})…`;
    $('verdict').textContent = 'Analisando Camada 1…';
    $('result-description').textContent = `Observando C(N, k) mod N de k = 1 até ${cellButtons.length}.`;
    if (rp.lastIdx !== rev - 1) {
      for (let i = Math.max(0, rp.lastIdx); i < rev; i++) {
        const it = cellButtons[i];
        if (!it) continue;
        revealCell(it, result.map.first?.index === it.cell.index, i === rev - 1);
        if (it.cell.value !== '0') {
          it.btn.classList.remove('cell-flash'); void it.btn.offsetWidth; it.btn.classList.add('cell-flash');
        }
      }
      if (rev > 0) {
        const fc = cellButtons[rev - 1].cell;
        $('cell-info').textContent = `Varrendo k = ${fc.index} · resíduo = ${formatN(fc.value)}`;
      }
      rp.lastIdx = rev - 1;
    }
    paintLabStageCards(stages, 0, 0);
    renderLabRadarSvg(result, { phase: 1, phasePct: p1, showStage4Ring: false });
  } else if (e < D1 + D2) {
    if (!rp.cellsDone) {
      rp.cellsDone = true;
      for (const it of cellButtons) revealCell(it, result.map.first?.index === it.cell.index, false);
    }
    const p2 = Math.min(1, (e - D1) / D2);
    $('lab-progress-label').textContent = 'Camada 2/4 · Girando órbita r = 8 em ℤ_N[√2]…';
    $('verdict').textContent = 'Analisando Camada 2 (r = 8)…';
    $('result-description').textContent = 'Executando exponenciação rápida e checando MDC sobre o resíduo.';
    paintLabStageCards(stages, 1, 0);
    renderLabRadarSvg(result, { phase: 2, phasePct: p2, showStage4Ring: false });
  } else if (D3 > 0 && e < D1 + D2 + D3) {
    const p3 = Math.min(1, (e - D1 - D2) / D3);
    $('lab-progress-label').textContent = `Camada 3/4 · Testando anel ortogonal R_D (D = ${result.orbits.rd.d})…`;
    $('verdict').textContent = 'Analisando Camada 3 (R_D)…';
    $('result-description').textContent = 'r = 8 silenciou — conferindo conjugação X^N ≡ 1 − X anti-Carmichael.';
    paintLabStageCards(stages, 2, 0);
    renderLabRadarSvg(result, { phase: 3, phasePct: p3, showStage4Ring: false });
  } else {
    const p4 = Math.min(1, (e - D1 - D2 - D3) / Math.max(0.1, D4));
    $('lab-progress-label').textContent = `Camada 4/4 · Certificação final (${Math.round(p4 * 100)}%)…`;
    $('verdict').textContent = 'Certificando na Camada 4…';
    $('result-description').textContent = 'Órbitas r = 8 e R_D silenciaram — concluindo a validação.';
    paintLabStageCards(stages, 3, p4 * 100);
    renderLabRadarSvg(result, { phase: 4, phasePct: p4, showStage4Ring: true });
  }
}

function showResult(result) {
  const stages = buildLabStages(result);
  renderNChip($('map-n'), 'N = ', result.n);
  const cellButtons = createCellButtons(result.map);
  const res = { result, stages, cellButtons };
  lastLabResult = res;

  const shouldAnimate = $('lab-animate-toggle').checked && activeTab === 'primality' && (result.elapsed ?? 0) < 1200;
  if (!shouldAnimate) {
    finalizePrimality(res);
  } else {
    $('result-panel').dataset.state = 'running';
    renderNChip($('result-n'), 'N = ', result.n);
    $('duration').textContent = `Cálculo real: ${duration(result.elapsed)} · replay didático`;
    $('result-method').textContent = methodLabel(result);
    evidence();
    $('lab-skip-anim').hidden = false;
    $('lab-progress-wrap').hidden = false;
    $('lab-progress-bar').style.width = '0%';
    $('lab-progress-pct').textContent = '0%';
    $('map-summary').textContent = 'Iniciando varredura animada das células…';
    labReplay = { res, elapsed: 0, lastIdx: -1, cellsDone: false };
  }
}

function saveAndPresentPrimality(result) {
  showResult(result);
  const earlier = history.findIndex(h => h.n === result.n && h.method === result.method);
  if (earlier >= 0) history.splice(earlier, 1);
  history.unshift(result);
  history.splice(5);
  showHistory();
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
      ['n', formatShort(result.n)], ['status', statusText[result.status]], ['meta', methodLabel(result) + ' · ' + duration(result.elapsed)],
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
  if (activeJob) abortActive();
  else {
    labReplay = null;
    hideCertExportBar();
  }
  clearError();
  hideCertExportBar();
  syncPresets(n);
  const method = methodSelect.value;
  const id = ++nextRunId;
  activeJob = { id, kind: 'primality', n, method, started: performance.now() };
  panel('running', n, 'Iniciando o cálculo local…');
  evidence();
  $('duration').textContent = '…';
  $('result-method').textContent = methods[method];
  $('lab-progress-wrap').hidden = true;
  $('lab-skip-anim').hidden = true;
  runButton(true);
  clock = setInterval(() => {
    if (activeJob?.kind === 'primality') $('duration').textContent = duration(performance.now() - activeJob.started);
  }, 400);
  try {
    if (method === 'aprcl' || method === 'ecpp' || method === 'phi-opt' || method === 'special') {
      ensureSharedWasmModule().then(() => {
        if (!activeJob || activeJob.id !== id) return;
        const task = method === 'aprcl' ? 'wasm_aprcl_plan' : method === 'ecpp' ? 'wasm_ecpp_preflight' : 'wasm_prove';
        postWasmTask(ensureWorker(), { id, task, n, method });
      }).catch(() => {
        if (activeJob?.id === id) stopActive('error', 'Falha ao carregar o módulo WebAssembly.', true);
      });
    } else if (['ciclotomico', 'reciprocos', 'aks', 'sinais'].includes(method)) {
      ensureWorker().postMessage({ id, task: 'poly_prepare', n, method });
    } else {
      ensureWorker().postMessage({ id, task: 'primality', n, method });
    }
  } catch {
    stopActive('error', 'O navegador não conseguiu iniciar o cálculo local.', true);
  }
}

form.addEventListener('submit', event => {
  event.preventDefault();
  if (activeJob?.kind === 'primality') stopActive('cancelled', 'Você cancelou o cálculo antes do veredito.', true);
  else startPrimality();
});
input.addEventListener('input', () => {
  applyPlainIntegerMask(input);
  clearError();
  try { syncPresets(parseInteger(input.value)); } catch { syncPresets(null); }
  updateExprPreview();
  updateHint();
});
input.addEventListener('paste', () => {
  queueMicrotask(() => {
    const raw = input.value.trim();
    if (!isPlainIntegerInput(raw)) return;
    const digits = raw.replace(/[^\d]/g, '');
    if (digits.length < 25) return;
    try {
      const n = parseMathExpr(raw);
      const compact = detectCompactPowerForm(n);
      if (compact) {
        input.value = compact;
        clearError();
        syncPresets(n.toString());
        updateExprPreview();
        updateHint();
      }
    } catch {}
  });
});
methodSelect.addEventListener('change', updateHint);
$('lab-skip-anim').addEventListener('click', () => { if (lastLabResult) finalizePrimality(lastLabResult); });
$('lab-animate-toggle').addEventListener('change', e => { if (!e.target.checked && lastLabResult && labReplay) finalizePrimality(lastLabResult); });
$('switch-fast').addEventListener('click', () => {
  if (activeJob?.kind !== 'primality') return;
  input.value = formatN(activeJob.n);
  methodSelect.value = 'rapido';
  updateExprPreview();
  updateHint();
  startPrimality();
});
presetButtons.forEach(button => button.addEventListener('click', () => {
  const ex = button.dataset.example;
  input.value = /[+*×^()]/.test(ex) ? ex : formatN(ex);
  if (button.dataset.method) methodSelect.value = button.dataset.method;
  updateExprPreview();
  updateHint();
  startPrimality();
}));
$('clear-history').addEventListener('click', () => { history.length = 0; showHistory(); });

/* ==================== AUDITOR INDEPENDENTE DE CERTIFICADOS JSON (WASM) ==================== */
let certWorkers = [];
let certRunId = 0;
let certClock = null;
let certStarted = 0;
let certState = null;

function destroyCertWorkers() {
  for (const w of certWorkers) {
    try { w.terminate(); } catch {}
  }
  certWorkers = [];
}

function finishCertAuditError(msg) {
  clearInterval(certClock);
  certClock = null;
  certState = null;
  destroyCertWorkers();
  $('cert-verify-btn').disabled = false;
  $('cert-status-note').textContent = '';
  const box = $('cert-verify-box');
  box.hidden = false;
  box.classList.remove('is-valid');
  box.classList.add('is-invalid');
  $('cert-verify-verdict').textContent = '✕ ERRO (Auditoria interrompida)';
  $('cert-verify-time').textContent = `Auditoria Wasm: ${duration(performance.now() - certStarted)}`;
  $('cert-verify-msg').textContent = msg || 'Falha durante a auditoria do certificado em Rust WebAssembly.';
}

function finishCertAuditSuccess(verification, elapsed, workersCount = 1) {
  clearInterval(certClock);
  certClock = null;
  certState = null;
  $('cert-verify-btn').disabled = false;
  $('cert-status-note').textContent = '';
  const box = $('cert-verify-box');
  box.hidden = false;
  box.classList.toggle('is-valid', Boolean(verification.valid));
  box.classList.toggle('is-invalid', !verification.valid);
  $('cert-verify-verdict').textContent = verification.valid ? '✓ VÁLIDO (Prova aceita)' : '✕ INVÁLIDO (Prova rejeitada)';
  const label = workersCount > 1 ? `Auditoria Wasm (${workersCount} núcleos)` : 'Auditoria Wasm';
  $('cert-verify-time').textContent = `${label}: ${duration(elapsed)}`;
  $('cert-verify-msg').textContent = verification.message;
  renderEcppChain($('cert-json-input').value);
}

function handleCertWorkerMessage(worker, { data }) {
  if (!certWorkers.includes(worker) || data.id !== certRunId || !certState) return;
  if (data.type === 'error') {
    finishCertAuditError(data.details);
    return;
  }
  if (data.type === 'cert_verified') {
    finishCertAuditSuccess(data.verification, performance.now() - certStarted, 1);
    return;
  }
  if (data.type === 'cert_step5_chunk_verified') {
    const v = data.verification;
    if (!v.valid) {
      const workersCount = certState.workers;
      destroyCertWorkers();
      finishCertAuditSuccess(v, performance.now() - certStarted, workersCount);
      return;
    }
    certState.remaining--;
    if (certState.remaining <= 0) {
      const workersCount = certState.workers;
      const msg = (certState.checksTotal > 0 && certState.bits > 0)
        ? `Certificado APR-CL VÁLIDO: N (${certState.bits} bits), t=${certState.t}, e(t)=${certState.eBits} bits, ${certState.checksTotal} somas + Passo 5 auditados em ${workersCount} núcleos.`
        : (certState.baseMessage || `Certificado APR-CL VÁLIDO: ${certState.checked} somas + Passo 5 auditados em ${workersCount} núcleos.`);
      finishCertAuditSuccess({ valid: true, message: msg }, performance.now() - certStarted, workersCount);
    }
    return;
  }
  if (data.type === 'cert_chunk_verified') {
    const v = data.verification;
    if (!v.valid) {
      const workersCount = certState.workers;
      destroyCertWorkers();
      finishCertAuditSuccess(v, performance.now() - certStarted, workersCount);
      return;
    }
    certState.checked += v.checked ?? 0;
    if (certState.kind === 'aprcl') {
      certState.checksTotal = v.checks_total ?? certState.checksTotal;
      certState.bits = v.bits ?? certState.bits;
      certState.t = v.t ?? certState.t;
      certState.eBits = v.e_bits ?? certState.eBits;
      if (v.message && data.workerIndex === 0) certState.baseMessage = v.message;
      certState.remaining--;
      if (certState.remaining <= 0) {
        const workersCount = certState.workers;
        const msg = (certState.checksTotal > 0 && certState.bits > 0)
          ? `Certificado APR-CL VÁLIDO: N (${certState.bits} bits), t=${certState.t}, e(t)=${certState.eBits} bits, ${certState.checksTotal} somas de Jacobi auditadas em ${workersCount} núcleos.`
          : (certState.baseMessage || `Certificado APR-CL VÁLIDO: ${certState.checked} somas auditadas em ${workersCount} núcleos.`);
        finishCertAuditSuccess({ valid: true, message: msg }, performance.now() - certStarted, workersCount);
      }
      return;
    }
    certState.stepsTotal = v.steps_total ?? certState.stepsTotal;
    certState.bits = v.bits ?? certState.bits;
    certState.baseBits = v.base_bits ?? certState.baseBits;
    if (v.message && data.workerIndex === 0) certState.baseMessage = v.message;
    certState.remaining--;
    if (certState.remaining <= 0) {
      const workersCount = certState.workers;
      const msg = (certState.stepsTotal > 0 && certState.bits > 0)
        ? `Certificado ECPP VÁLIDO: ${certState.stepsTotal} passos (${certState.bits} bits → base APR-CL ${certState.baseBits} bits) auditados em ${workersCount} núcleos.`
        : (certState.baseMessage || `Certificado ECPP VÁLIDO: ${certState.checked} passos auditados em ${workersCount} núcleos.`);
      finishCertAuditSuccess({ valid: true, message: msg }, performance.now() - certStarted, workersCount);
    }
  }
}

function ensureCertWorkers(count = 1) {
  while (certWorkers.length < count) {
    const worker = new Worker(new URL('./worker.mjs?v=26', import.meta.url), { type: 'module' });
    worker.addEventListener('message', event => handleCertWorkerMessage(worker, event));
    const onFail = () => {
      if (!certWorkers.includes(worker)) return;
      if (certState && certState.id === certRunId) {
        finishCertAuditError('O Worker do Auditor foi interrompido pelo navegador.');
      } else {
        destroyCertWorkers();
      }
    };
    worker.addEventListener('error', onFail);
    worker.addEventListener('messageerror', onFail);
    certWorkers.push(worker);
  }
  return certWorkers;
}

function renderEcppChain(rawJson) {
  const wrap = $('cert-ecpp-chain');
  const container = $('cert-ecpp-chain-pills');
  container.replaceChildren();
  try {
    const obj = JSON.parse(rawJson);
    if (obj.method !== 'ecpp' || !Array.isArray(obj.steps)) {
      wrap.hidden = true;
      return;
    }
    wrap.hidden = false;
    const maxShown = 18;
    const steps = obj.steps;
    const appendPill = (text, isBase = false) => {
      const span = document.createElement('span');
      span.className = isBase ? 'ecpp-pill is-base' : 'ecpp-pill';
      span.textContent = text;
      container.append(span);
    };
    const show = steps.length <= maxShown ? steps : [...steps.slice(0, 10), null, ...steps.slice(-6)];
    for (const st of show) {
      if (st === null) {
        appendPill(`… +${steps.length - 16} curvas …`);
        continue;
      }
      const bits = BigInt(st.n).toString(2).length;
      appendPill(`${bits}b (D=${st.d})`);
    }
    if (obj.base_prime) {
      const bBits = BigInt(obj.base_prime).toString(2).length;
      appendPill(`Base ${bBits}b · APR-CL`, true);
    }
  } catch {
    wrap.hidden = true;
  }
}

function runCertAudit(rawJson = null) {
  const json = (rawJson ?? $('cert-json-input').value).trim();
  if (!json) {
    $('cert-status-note').textContent = 'Cole ou selecione um certificado JSON primeiro.';
    return;
  }
  if (certState) {
    destroyCertWorkers();
  }
  const id = ++certRunId;
  certStarted = performance.now();
  $('cert-verify-btn').disabled = true;
  clearInterval(certClock);

  let parsed = null;
  try { parsed = JSON.parse(json); } catch {}
  const isParallelEcpp = parsed && parsed.method === 'ecpp' && Array.isArray(parsed.steps) && parsed.steps.length >= 6;
  const isParallelAprcl = parsed && parsed.method === 'aprcl' && Array.isArray(parsed.checks) && parsed.checks.length >= 16;

  if (isParallelEcpp || isParallelAprcl) {
    const isAprcl = Boolean(isParallelAprcl);
    const hasParallelStep5 = isAprcl && Number(parsed.t) > 100_000;
    const totalItems = isAprcl ? parsed.checks.length : parsed.steps.length;
    const workers = Math.max(1, Math.min(navigator.hardwareConcurrency || 4, 8, totalItems));
    const itemLabel = isAprcl ? 'somas' : 'passos';
    certState = {
      id,
      kind: isAprcl ? 'aprcl' : 'ecpp',
      workers,
      remaining: hasParallelStep5 ? workers * 2 : workers,
      checked: 0,
      stepsTotal: isAprcl ? 0 : totalItems,
      checksTotal: isAprcl ? totalItems : 0,
      bits: 0,
      baseBits: 0,
      t: 0,
      eBits: 0,
      baseMessage: '',
    };
    $('cert-status-note').textContent = hasParallelStep5
      ? `Auditando ${totalItems} ${itemLabel} + Passo 5 em ${workers} núcleos Wasm…`
      : `Auditando ${totalItems} ${itemLabel} em ${workers} núcleos Wasm…`;
    certClock = setInterval(() => {
      if (certState?.id === id) {
        $('cert-status-note').textContent = hasParallelStep5
          ? `Auditando (${workers} núcleos · Jacobi + Passo 5)… ${duration(performance.now() - certStarted)}`
          : `Auditando (${workers} núcleos)… ${duration(performance.now() - certStarted)}`;
      }
    }, 150);
    ensureSharedWasmModule().then(() => {
      if (certRunId !== id || !certState) return;
      const pool = ensureCertWorkers(workers);
      const base = Math.floor(totalItems / workers);
      const rem = totalItems % workers;
      let cursor = 0;
      for (let w = 0; w < workers; w++) {
        // Give worker 0 a smaller slice because it also runs the base/step5 check
        const size = base + (w >= workers - rem ? 1 : 0);
        const startIdx = cursor;
        const endIdx = cursor + size;
        cursor = endIdx;
        if (isAprcl) {
          if (hasParallelStep5) {
            postWasmTask(pool[w], {
              id,
              task: 'wasm_verify_aprcl_chunk_ex',
              workerIndex: w,
              json,
              startIdx,
              endIdx,
              checkMeta: w === 0 ? 1 : 0,
              runStep5: 0,
            });
          } else {
            postWasmTask(pool[w], {
              id,
              task: 'wasm_verify_aprcl_chunk',
              workerIndex: w,
              json,
              startIdx,
              endIdx,
              checkMetaAndStep5: w === 0 ? 1 : 0,
            });
          }
        } else {
          postWasmTask(pool[w], {
            id,
            task: 'wasm_verify_ecpp_chunk',
            workerIndex: w,
            json,
            startIdx,
            endIdx,
            checkMetaAndBase: w === 0 ? 1 : 0,
          });
        }
      }
      if (hasParallelStep5) {
        const totalI = Number(parsed.t) - 1;
        const sBase = Math.floor(totalI / workers);
        const sRem = totalI % workers;
        let sCur = 1;
        for (let w = 0; w < workers; w++) {
          const sSize = sBase + (w < sRem ? 1 : 0);
          const startI = sCur;
          const endI = sCur + sSize;
          sCur = endI;
          postWasmTask(pool[w], {
            id,
            task: 'wasm_verify_aprcl_step5_chunk',
            workerIndex: w,
            json,
            startI,
            endI,
          });
        }
      }
    }).catch(() => {
      if (certRunId === id) finishCertAuditError('Falha ao carregar o módulo WebAssembly do Auditor.');
    });
    return;
  }

  certState = { id, kind: 'single', workers: 1, remaining: 1 };
  $('cert-status-note').textContent = 'Auditando em Rust Wasm…';
  certClock = setInterval(() => {
    if (certState?.id === id) {
      $('cert-status-note').textContent = `Auditando… ${duration(performance.now() - certStarted)}`;
    }
  }, 150);
  ensureSharedWasmModule().then(() => {
    if (certRunId !== id || !certState) return;
    postWasmTask(ensureCertWorkers(1)[0], { id, task: 'wasm_verify', json });
  }).catch(() => {
    if (certRunId === id) finishCertAuditError('Falha ao carregar o módulo WebAssembly do Auditor.');
  });
}

let presetReqId = 0;
let presetAbort = null;

async function loadCertPreset(url, btn = null) {
  const reqId = ++presetReqId;
  if (presetAbort) {
    try { presetAbort.abort(); } catch {}
  }
  presetAbort = new AbortController();
  document.querySelectorAll('[data-cert-url]').forEach(el => el.classList.toggle('is-active', el === btn));
  $('cert-status-note').textContent = 'Carregando certificado…';
  try {
    const res = await fetch(url, { signal: presetAbort.signal });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const text = await res.text();
    if (reqId !== presetReqId) return;
    $('cert-json-input').value = text;
    runCertAudit(text);
  } catch (err) {
    if (err?.name === 'AbortError' || reqId !== presetReqId) return;
    $('cert-status-note').textContent = `Falha ao carregar: ${err.message}`;
  }
}

const MAX_CERT_BYTES = 20 * 1024 * 1024;
document.querySelectorAll('[data-cert-url]').forEach(btn => {
  btn.addEventListener('click', () => loadCertPreset(btn.dataset.certUrl, btn));
});
$('cert-file-input')?.addEventListener('change', async e => {
  const file = e.target.files?.[0];
  if (!file) return;
  if (file.size > MAX_CERT_BYTES) {
    $('cert-status-note').textContent = `Arquivo muito grande (${(file.size / (1024 * 1024)).toFixed(1)} MB). Limite: 20 MB.`;
    e.target.value = '';
    return;
  }
  const text = await file.text();
  $('cert-json-input').value = text;
  document.querySelectorAll('[data-cert-url]').forEach(el => el.classList.remove('is-active'));
  runCertAudit(text);
  e.target.value = '';
});
$('cert-verify-btn')?.addEventListener('click', () => runCertAudit());
$('cert-tamper-btn')?.addEventListener('click', () => {
  const cur = $('cert-json-input').value;
  if (!cur.trim()) {
    $('cert-status-note').textContent = 'Carregue um certificado antes de adulterar.';
    return;
  }
  const flip = (_, k, d0, rest) => `"${k}": "${d0 === '9' ? '8' : Number(d0) + 1}${rest}"`;
  let tampered = cur.replace(/"(px)": "(\d)(\d*)"/, flip);
  if (tampered === cur) tampered = cur.replace(/"root_h": (\d)(\d*)/, (_, d0, rest) => `"root_h": ${d0 === '9' ? '8' : Number(d0) + 1}${rest}`);
  if (tampered === cur) tampered = cur.replace(/"order_t": (\d)(\d*)/, (_, d0, rest) => `"order_t": ${d0 === '9' ? '8' : Number(d0) + 1}${rest}`);
  if (tampered === cur) tampered = cur.replace(/"ell": (\d)(\d*)/, (_, d0, rest) => `"ell": ${d0 === '9' ? '8' : Number(d0) + 1}${rest}`);
  if (tampered === cur) tampered = cur.replace(/"lucas_p": (\d)(\d*)/, (_, d0, rest) => `"lucas_p": ${d0 === '9' ? '8' : Number(d0) + 1}${rest}`);
  if (tampered === cur) tampered = cur.replace(/"witness_a": (\d)(\d*)/, (_, d0, rest) => `"witness_a": ${d0 === '9' ? '8' : Number(d0) + 1}${rest}`);
  if (tampered === cur) tampered = cur.replace(/"n": "(\d)(\d+)"/, (_, d0, rest) => `"n": "${d0 === '9' ? '8' : Number(d0) + 1}${rest}"`);
  $('cert-json-input').value = tampered;
  runCertAudit(tampered);
});
$('cert-clear-btn')?.addEventListener('click', () => {
  certRunId++;
  clearInterval(certClock);
  certClock = null;
  certState = null;
  destroyCertWorkers();
  $('cert-verify-btn').disabled = false;
  $('cert-json-input').value = '';
  $('cert-verify-box').hidden = true;
  $('cert-ecpp-chain').hidden = true;
  $('cert-status-note').textContent = '';
  document.querySelectorAll('[data-cert-url]').forEach(el => el.classList.remove('is-active'));
});
$('cert-audit-now')?.addEventListener('click', () => {
  const json = $('cert-export-bar').dataset.certJson;
  if (!json) return;
  $('cert-json-input').value = json;
  document.querySelectorAll('[data-cert-url]').forEach(el => el.classList.remove('is-active'));
  $('cert-auditor').scrollIntoView({ behavior: 'smooth', block: 'start' });
  runCertAudit(json);
});
$('cert-download')?.addEventListener('click', () => {
  const json = $('cert-export-bar').dataset.certJson;
  if (!json) return;
  const blob = new Blob([json], { type: 'application/json' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = $('cert-export-bar').dataset.certName || 'certificado_automato.json';
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1500);
});
$('cert-copy')?.addEventListener('click', async () => {
  const json = $('cert-export-bar').dataset.certJson;
  if (!json) return;
  try {
    await navigator.clipboard.writeText(json);
    $('cert-copy').textContent = 'Copiado!';
    setTimeout(() => { $('cert-copy').textContent = 'Copiar JSON'; }, 1400);
  } catch {
    $('cert-copy').textContent = 'Falha ao copiar';
  }
});

/* ==================== ABA 3: RSA & SHOR (3 CENÁRIOS + WEBGPU) ==================== */
const SCENARIOS = {
  qft: {
    desc: 'Chaves pequenas (<b>N ≤ 1.023</b>) onde o navegador simula as amplitudes complexas exatas da <b>Transformada Quântica de Fourier (QFT)</b> — além do caso <b>1.022.117</b> em BSGS/Órbita.',
    honesty: '<strong>Transparência científica:</strong> até N ≤ 1.023 a QFT é simulada em amplitudes exatas neste navegador. Acima disso, o motor alterna para BSGS, Órbitas R_D ou SIQS.',
    presets: [
      { label: '15 (3×5)', p: '3', q: '5' },
      { label: '35 (5×7)', p: '5', q: '7' },
      { label: '143 (11×13)', p: '11', q: '13' },
      { label: '221 (13×17)', p: '13', q: '17' },
      { label: '1.022.117 (20b)', p: '1009', q: '1013' },
      { label: '↻ Sortear QFT', tier: 'quantum' },
    ],
  },
  orbit: {
    desc: 'Chaves de <b>256, 512, 1.024 e até 2.048 bits</b> geradas com <b>p + 1 suave</b>. A Escada de Órbitas R_D (<b>Williams p+1 em Web Workers paralelos</b>) quebra todas elas em milissegundos!',
    honesty: '<strong>Aviso didático essencial:</strong> a quebra de 1.024 e 2.048 bits em milissegundos explora uma <em>fraqueza estrutural de geração de primos</em> (p + 1 suave). Chaves RSA reais aleatórias não caem nesse atalho.',
    presets: [
      { label: 'Órbita 256b', tier: 'weak_pp1_256' },
      { label: 'Órbita 512b', tier: 'weak_pp1_512' },
      { label: 'Órbita 1024b', tier: 'weak_pp1_1024' },
      { label: 'Órbita 2048b', tier: 'weak_pp1_2048' },
      { label: '↻ Sortear Órbita 1024b', tier: 'weak_pp1_1024', isRand: true },
    ],
  },
  strong: {
    desc: 'Semiprimos <b>aleatórios fortes</b> equilibrados (sem fraqueza em p ± 1). Chaves de <b>64 a 212 bits</b> são fatoradas ao vivo no navegador pelo <b>SIQS Híbrido (WebGPU + Wasm SIMD)</b>; <b>256–1.024 bits</b> mostram a taxa real de pol./s e a barreira subexponencial.',
    honesty: '<strong>Transparência científica:</strong> nenhuma órbita curta quebra RSA aleatório forte de 512–1.024 bits em milissegundos (o recorde acadêmico geral é 829 bits com milhares de anos-CPU em cluster). Aqui o crivo inicia de verdade e pode ser cancelado a qualquer momento.',
    presets: [
      { label: '64b (Chunks)', tier: '64' },
      { label: '128b (SIQS)', tier: '128' },
      { label: '160b (SIQS)', tier: '160' },
      { label: '212b (SIQS)', tier: '212' },
      { label: '240b (SIQS)', tier: '240' },
      { label: '255b (CUDA 4,0s)', p: '181419717190531077830790449160098895241', q: '182243408582437247025450542797288288189' },
      { label: '512b (fronteira)', tier: '512' },
      { label: '1024b (fronteira)', tier: '1024' },
      { label: '↻ Sortear forte 1024b', tier: '1024', isRand: true },
    ],
  },
};

function renderFlowBar(stageDone) {
  const nodes = [
    { k: '1. Primos (p, q)', s: 'Validados' },
    { k: '2. Chave Pública', s: currentRsa ? `${currentRsa.bits} bits` : '—' },
    { k: '3. Blocos + Salt', s: currentRsa ? (currentRsa.mode === 'packed' ? `${currentRsa.cipherBlocks.length} bl. + ${currentRsa.saltBytes}B` : 'Didático') : '—' },
    { k: '4. Motor de Ataque', s: stageDone >= 4 ? 'Concluído' : 'Aguardando' },
    { k: '5. Chave d & Msg', s: stageDone >= 5 ? 'Destrancada!' : 'Trancada' },
  ];
  $('shor-flow-bar').innerHTML = nodes.map((nd, idx) =>
    `<div class="flow-node ${idx < stageDone ? 'is-done' : ''}"><strong>${nd.k}</strong><span>${nd.s}</span></div>`
  ).join('');
  const badge = $('shor-flow-badge');
  badge.textContent = stageDone >= 5 ? 'Cadeado quebrado!' : 'Cadeado trancado';
  badge.style.color = stageDone >= 5 ? 'var(--ok)' : 'var(--lime)';
  badge.style.background = stageDone >= 5 ? 'rgba(134,227,145,.15)' : 'rgba(194,247,128,.14)';
}

function setScenario(name, loadIdx = 0) {
  activeScenario = name;
  const sc = SCENARIOS[name];
  $('scenario-desc').innerHTML = sc.desc;
  $('shor-honesty-note').innerHTML = sc.honesty;
  document.querySelectorAll('.scen-tab').forEach(btn => {
    const isActive = btn.dataset.scenario === name;
    btn.classList.toggle('is-active', isActive);
    btn.setAttribute('aria-selected', String(isActive));
  });
  const wrap = $('scenario-presets');
  wrap.replaceChildren();
  sc.presets.forEach((pr, idx) => {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'preset-pill' + (pr.isRand || pr.label.startsWith('↻') ? ' is-rand' : '');
    btn.textContent = pr.label;
    const applyPreset = () => {
      wrap.querySelectorAll('.preset-pill').forEach(b => b.classList.remove('is-active'));
      btn.classList.add('is-active');
      if (pr.p && pr.q) {
        $('rsa-p').value = formatN(pr.p);
        $('rsa-q').value = formatN(pr.q);
        refreshRsaLock(true);
      } else {
        const orig = btn.textContent;
        btn.textContent = 'Gerando…';
        btn.disabled = true;
        setTimeout(() => {
          try {
            const pair = generateRsaPair(pr.tier);
            $('rsa-p').value = formatN(pair.p);
            $('rsa-q').value = formatN(pair.q);
            refreshRsaLock(true);
          } finally {
            btn.textContent = orig;
            btn.disabled = false;
          }
        }, 16);
      }
    };
    btn.addEventListener('click', applyPreset);
    if (idx === loadIdx) {
      btn.classList.add('is-active');
      if (pr.p && pr.q) {
        $('rsa-p').value = formatN(pr.p);
        $('rsa-q').value = formatN(pr.q);
        refreshRsaLock(true);
      } else {
        const pair = generateRsaPair(pr.tier);
        $('rsa-p').value = formatN(pair.p);
        $('rsa-q').value = formatN(pair.q);
        refreshRsaLock(true);
      }
    }
    wrap.append(btn);
  });
}

function updateShorHint() {
  const mode = $('shor-mode').value;
  $('shor-hint').textContent = mode === 'quantico'
    ? 'Simula o vetor de estado completo da QFT (disponível até N = 1.023).'
    : mode === 'emulador'
      ? 'Usa tabela Baby-Step Giant-Step em memória até 40 bits.'
      : mode === 'chunks'
        ? 'Processa blocos sequenciais com memória constante O(1) até ~72 bits.'
        : mode === 'orbita'
          ? 'Escada R_D + Williams p+1 e Pollard p−1 em paralelo: quebra 256–2.048 bits p±1 suaves em milissegundos.'
          : mode === 'mpqs'
            ? 'Crivo SIQS Híbrido: GPU WebGPU (WGSL compute shader) + CPU Web Workers Wasm SIMD.'
            : 'Roteamento automático: QFT (≤ 10b), BSGS (≤ 34b), Chunks (≤ 72b), Órbitas R_D (até 2.048b suaves) e SIQS Híbrido (WebGPU + Wasm SIMD).';
}

function renderSecretState() {
  if (!currentRsa) return;
  const out = $('rsa-private-out');
  if (secretVisible) {
    out.textContent = `p = ${formatShort(currentRsa.p)} · q = ${formatShort(currentRsa.q)} · d = ${formatShort(currentRsa.d)}`;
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
  shorPanel('outside', n, 'Cadeado fechado', 'Pacote cifrado pronto. Clique em “Quebrar com Shor” para iniciar o ataque.', 'lock');
  $('shor-duration').textContent = '—';
  $('shor-factors').hidden = true;
  $('shor-unlocked').hidden = true;
  $('shor-method-out').textContent = 'Aguardando ataque';
  $('shor-vis-tag').textContent = `N = ${formatShort(n)}`;
  $('shor-vis-summary').textContent = 'O gráfico será preenchido ao iniciar o ataque.';
  $('shor-vis-info').textContent = 'Segredo protegido até o início do ataque.';
  $('shor-steps').replaceChildren();
  renderFlowBar(3);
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
    $('rsa-public-out').textContent = `N = ${formatShort(key.n)} (${key.bits} bits · ${key.n.length} díg.) · e = ${formatN(key.e)}`;
    const preview = enc.cipherBlocks.slice(0, 6).map(formatShort).join(', ');
    $('rsa-cipher-out').textContent = enc.cipherBlocks.length > 0 ? `[${preview}${enc.cipherBlocks.length > 6 ? ', …' : ''}]` : '—';
    $('rsa-cipher-meta').textContent = enc.mode === 'packed'
      ? `${enc.cipherBlocks.length} bl. · até ${enc.blockBytes}B + salt ${enc.saltBytes}B`
      : `${enc.cipherBlocks.length} bl. · didático (1B/bloco)`;
    $('rsa-pack-anatomy').innerHTML = enc.mode === 'packed'
      ? `<span class="pk-hdr">0x01</span><span class="pk-salt">salt ${enc.saltBytes}B aleatório</span><span class="pk-body">UTF-8 (${new TextEncoder().encode(msg).length}B)</span>`
      : `<span class="pk-warn">1 byte/bloco (N pequeno · sem salt)</span>`;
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
  $('shor-result-n').textContent = `N = ${formatShort(n)} (${BigInt(n).toString(2).length} bits)`;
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

  const padX = Math.round(14 * dpr), padTop = Math.round(14 * dpr), padBottom = Math.round(18 * dpr);
  const plotW = canvas.width - 2 * padX, plotH = canvas.height - padTop - padBottom;
  ctx.fillStyle = 'rgba(160, 174, 162, 0.22)';
  ctx.fillRect(padX, padTop + plotH, plotW, Math.max(1, Math.round(dpr)));
  if (!visual || !visual.bars?.length) return;

  const bars = visual.bars, count = bars.length, stepX = plotW / count;
  const barW = Math.max(Math.round(1.5 * dpr), Math.floor(stepX * 0.72));
  if (visual.kind === 'qft') {
    const maxP = Math.max(...bars.map(b => b.prob), 1e-9);
    for (let i = 0; i < count; i++) {
      const ratio = bars[i].prob / maxP;
      const h = Math.max(bars[i].prob > maxP * 0.01 ? Math.round(2 * dpr) : 0, Math.round(ratio * plotH));
      ctx.fillStyle = i === visual.measuredBin ? '#eec18b' : ratio > 0.35 ? '#c2f780' : '#567539';
      ctx.fillRect(Math.round(padX + i * stepX), padTop + plotH - h, barW, h);
    }
  } else {
    for (let i = 0; i < count; i++) {
      const h = Math.max(Math.round(2 * dpr), Math.round(bars[i].ratio * plotH));
      ctx.fillStyle = i === visual.halfIdx ? '#eec18b' : '#7ba449';
      ctx.fillRect(Math.round(padX + i * stepX), padTop + plotH - h, barW, h);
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
    $('shor-factors').textContent = `p = ${formatShort(result.factors[0])}\nq = ${formatShort(result.factors[1])}`;
    $('shor-factors').hidden = false;
    const modeName = result.reason === 'mdc_sorte'
      ? `Triagem Shor · MDC de sorte (a = ${formatShort(result.a)})`
      : result.modeUsed === 'quantico'
        ? `QFT Quântica · ${result.qubits ?? '?'} qubits`
      : result.modeUsed === 'orbita_automato'
        ? `${result.orbitMeta?.label ?? 'Órbita R_D'} (${result.coresUsed > 1 ? result.coresUsed + ' núcleos' : '1 núcleo'})`
        : result.modeUsed === 'mpqs'
          ? `SIQS (${result.coresUsed > 1 ? result.coresUsed + ' núcleos' : '1 núcleo'}) · ${formatN(result.polys)} pol.`
          : result.modeUsed === 'chunks'
            ? `Zero-Memória · ${formatN(result.chunks)} bl.`
            : result.modeUsed === 'emulador'
              ? 'Emulador de período (BSGS)'
              : 'Triagem clássica de Shor';
    $('shor-method-out').textContent = modeName;

    if (result.rsaRecovery?.isRsaSemiprime && result.rsaRecovery.validExponent) {
      $('shor-recovered-d').textContent = `d recuperado = ${formatShort(result.rsaRecovery.recoveredD)}`;
      $('shor-recovered-msg').textContent = result.rsaRecovery.decrypted?.ok
        ? `Mensagem revelada: “${result.rsaRecovery.decrypted.text}”`
        : 'Chave privada reconstruída com sucesso.';
      $('shor-unlocked').hidden = false;
    }
    renderFlowBar(5);

    if (result.visual?.kind === 'qft') {
      $('shor-vis-tag').textContent = `Q = ${formatN(result.visual.Q)} · r = ${formatN(result.visual.period)}`;
      $('shor-vis-summary').textContent = `Distribuição de probabilidade após a QFT (${result.visual.qubits} qubits).`;
      $('shor-vis-info').textContent = `Estado medido y = ${formatN(result.visual.measuredY)} · base a = ${formatN(result.a)}`;
      drawShorVisual(result.visual);
    } else if (result.visual?.kind === 'orbit_strike') {
      $('shor-vis-tag').textContent = result.orbitMeta?.hitPrime ? `Primo suave ${formatN(result.orbitMeta.hitPrime)}` : 'Órbita R_D';
      $('shor-vis-summary').textContent = 'Varredura nas órbitas quadráticas (r = 8 × R_D · Williams p+1 / Pollard p−1).';
      $('shor-vis-info').textContent = `${result.orbitMeta?.label ?? 'Órbita R_D'} capturou o divisor!`;
      drawShorVisual(result.visual);
    } else if (result.visual?.kind === 'mpqs') {
      $('shor-vis-tag').textContent = `${formatN(result.visual.relations)} relações`;
      $('shor-vis-summary').textContent = 'Acúmulo de congruências suaves no pool compartilhado do SIQS.';
      $('shor-vis-info').textContent = `${formatN(result.visual.polys)} polinômios · ${result.coresUsed ?? 1} núcleo(s).`;
      drawShorVisual(result.visual);
    } else if (result.visual?.kind === 'chunks') {
      $('shor-vis-tag').textContent = `${formatN(result.visual.totalSteps)} passos · 0 KB`;
      $('shor-vis-summary').textContent = 'Caminhada modular em memória constante O(1).';
      $('shor-vis-info').textContent = `Colisão no passo ${formatN(result.visual.totalSteps)}.`;
      drawShorVisual(result.visual);
    } else if (result.visual?.kind === 'cycle') {
      $('shor-vis-tag').textContent = `r = ${formatN(result.visual.period)}`;
      $('shor-vis-summary').textContent = `Ciclo modular de aˣ mod N ao longo do período r = ${formatN(result.visual.period)}.`;
      $('shor-vis-info').textContent = `a^(r/2) mod N = ${formatN(result.visual.halfResidue)}.`;
      drawShorVisual(result.visual);
    } else {
      $('shor-vis-tag').textContent = 'Clássico';
      $('shor-vis-summary').textContent = 'Fatorado na triagem clássica de Shor.';
      $('shor-vis-info').textContent = 'Sem necessidade de QFT.';
      drawShorVisual(null);
    }
  } else if (result.status === 'not_vulnerable') {
    shorPanel('outside', result.n, 'Chave forte nas órbitas', result.details, 'lock');
    $('shor-method-out').textContent = 'Órbita R_D · Williams p+1 & Pollard p−1';
    $('shor-vis-tag').textContent = 'Resistente p±1';
    $('shor-vis-summary').textContent = 'Fatores de p ± 1 acima do limite B₂ testado.';
    $('shor-vis-info').textContent = 'Use "Automático" ou "SIQS Híbrido" para iniciar o crivo.';
    renderFlowBar(4);
    drawShorVisual(null);
  } else if (result.status === 'prime') {
    shorPanel('prime_input', result.n, 'Entrada já é prima', result.details, 'prime');
    $('shor-method-out').textContent = 'Triagem clássica (Autômato Primo)';
    $('shor-vis-tag').textContent = 'Indivisível';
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

function startWebGpuPump(job, ctx) {
  if (!$('shor-webgpu').checked || !gpuInfo.supported) return;
  try {
    const driver = createWebGpuSiqsDriver(gpuInfo, ctx, 999);
    job.gpuDriver = driver;
    job.gpuActive = true;
    const pump = async () => {
      while (activeJob && activeJob.id === job.id && !job.solving && job.gpuDriver === driver) {
        try {
          const batch = await driver.nextBatch();
          if (!activeJob || activeJob.id !== job.id || job.solving || job.gpuDriver !== driver) break;
          if (batch.polys > 0) {
            handleSiqsBatch(job, 'gpu', batch.polys, batch.fulls, batch.partials, batch.partials2);
          }
        } catch {
          job.gpuActive = false;
          destroyGpuDriver(job);
          break;
        }
      }
    };
    pump();
  } catch {
    job.gpuActive = false;
  }
}

function launchParallelSiqs(job) {
  const nBig = BigInt(job.n);
  const ctx = initSiqsContext(nBig);
  if (ctx.earlyFactor) {
    const shorResult = formatSiqsShorResult(job.n, {
      factor: ctx.earlyFactor, polys: 1, relations: 1, partials: 0,
      fbSize: ctx.fbSize, kMult: ctx.kMult, sieveKB: 0, historyBars: [],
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
  job.cpuPolys = 0;
  job.gpuPolys = 0;
  job.gpuActive = false;
  shorPanel('running', job.n, 'Atacando…', `Iniciando SIQS em ${job.cores} núcleos CPU${$('shor-webgpu').checked && gpuInfo.supported ? ' + GPU WebGPU' : ''}…`, 'clock');
  $('shor-progress-wrap').hidden = false;
  $('shor-progress-label').textContent = 'Alocando base de fatores…';
  $('shor-progress-pct').textContent = '0%';
  $('shor-progress-bar').style.width = '1%';

  try {
    const pool = ensureWorkerPool(job.cores);
    for (let w = 0; w < job.cores; w++) {
      pool[w].postMessage({ id: job.id, task: 'siqs_sieve', n: job.n, workerIndex: w });
    }
    startWebGpuPump(job, ctx);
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
      { kind: 'williams_seed', seed: 23 },
      { kind: 'williams_seed', seed: 29 },
    ];
    const usedWorkers = Math.min(cores, orbitSpecs.length);
    activeJob = {
      id, kind: 'shor', n, mode, cores, parallel: true,
      orbit: { workers: usedWorkers, remaining: orbitSpecs.length },
      rsa: rsaPayload, solving: false, lastUiUpdate: 0, started: performance.now(),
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
  }, 250);
  try {
    ensureWorker().postMessage({ id, task: 'shor', n, mode, rsa: rsaPayload });
  } catch {
    stopActive('error', 'Não foi possível iniciar o Web Worker para o ataque de Shor.', true);
  }
}

document.querySelectorAll('.scen-tab').forEach(btn => btn.addEventListener('click', () => setScenario(btn.dataset.scenario, 0)));
$('rsa-form').addEventListener('submit', event => { event.preventDefault(); refreshRsaLock(true); });
$('rsa-msg').addEventListener('input', () => refreshRsaLock(true));
$('toggle-secret').addEventListener('click', () => { secretVisible = !secretVisible; renderSecretState(); });
$('inspect-n').addEventListener('click', () => {
  if (!currentRsa) return;
  input.value = formatN(currentRsa.n);
  labFirstVisit = false;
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

/* ==================== MÍDIA, BOAS-VINDAS & MANUSCRITO CIENTÍFICO ==================== */
function fmtMediaTime(sec) {
  if (!Number.isFinite(sec) || sec < 0) return '00:00';
  const s = Math.floor(sec);
  const mm = Math.floor(s / 60);
  const ss = s % 60;
  return `${String(mm).padStart(2, '0')}:${String(ss).padStart(2, '0')}`;
}

function initMediaSuite() {
  const audio = $('site-audio');
  const video = $('site-video');
  const miniBar = $('audio-mini-bar');
  const topAudioBtn = $('top-audio-btn');
  const topAudioIcon = $('top-audio-icon');
  const topAudioLabel = $('top-audio-label');
  const miniToggle = $('mini-audio-toggle');
  const miniIcon = $('mini-audio-icon');
  const miniTime = $('mini-audio-time');
  const miniSeek = $('mini-audio-seek');
  const miniMute = $('mini-audio-mute');
  const miniVolIcon = $('mini-audio-vol-icon');
  const miniClose = $('mini-audio-close');
  const welcomeBanner = $('welcome-audio-banner');

  const WELCOME_KEY = 'ap_welcome_dismissed';
  const dismissWelcome = () => {
    if (welcomeBanner) welcomeBanner.hidden = true;
    try { sessionStorage.setItem(WELCOME_KEY, '1'); } catch {}
  };
  try {
    if (sessionStorage.getItem(WELCOME_KEY) === '1' && welcomeBanner) {
      welcomeBanner.hidden = true;
    }
  } catch {}

  const syncAudioUi = () => {
    if (!audio) return;
    const playing = !audio.paused && !audio.ended;
    topAudioBtn?.classList.toggle('is-playing', playing);
    topAudioIcon?.setAttribute('href', playing ? '#i-pause' : '#i-headphones');
    miniIcon?.setAttribute('href', playing ? '#i-pause' : '#i-play');
    miniVolIcon?.setAttribute('href', audio.muted ? '#i-volume-mute' : '#i-volume');
    const cur = audio.currentTime || 0;
    const dur = Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : 1151;
    if (topAudioLabel) {
      topAudioLabel.textContent = playing ? fmtMediaTime(cur) : 'Áudio';
    }
    if (miniTime) {
      miniTime.textContent = `${fmtMediaTime(cur)} / ${fmtMediaTime(dur)}`;
    }
    if (miniSeek && !miniSeek.dataset.dragging) {
      miniSeek.value = String(Math.round((cur / dur) * 1000));
    }
  };

  const playAudio = () => {
    if (!audio) return;
    if (video && !video.paused) video.pause();
    if (miniBar) miniBar.hidden = false;
    const p = audio.play();
    if (p && typeof p.catch === 'function') {
      p.catch(() => {
        if (miniBar) miniBar.hidden = false;
        syncAudioUi();
      });
    }
    syncAudioUi();
  };

  const toggleAudio = () => {
    if (!audio) return;
    if (audio.paused || audio.ended) playAudio();
    else { audio.pause(); syncAudioUi(); }
  };

  topAudioBtn?.addEventListener('click', toggleAudio);
  miniToggle?.addEventListener('click', toggleAudio);
  miniMute?.addEventListener('click', () => {
    if (!audio) return;
    audio.muted = !audio.muted;
    syncAudioUi();
  });
  miniClose?.addEventListener('click', () => {
    if (audio) audio.pause();
    if (miniBar) miniBar.hidden = true;
    syncAudioUi();
  });
  miniSeek?.addEventListener('pointerdown', () => { miniSeek.dataset.dragging = '1'; });
  miniSeek?.addEventListener('pointerup', () => { delete miniSeek.dataset.dragging; });
  miniSeek?.addEventListener('input', () => {
    if (!audio) return;
    const dur = Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : 1151;
    audio.currentTime = (Number(miniSeek.value) / 1000) * dur;
    syncAudioUi();
  });
  audio?.addEventListener('play', syncAudioUi);
  audio?.addEventListener('pause', syncAudioUi);
  audio?.addEventListener('timeupdate', syncAudioUi);
  audio?.addEventListener('loadedmetadata', syncAudioUi);
  audio?.addEventListener('ended', syncAudioUi);

  video?.addEventListener('play', () => {
    if (audio && !audio.paused) audio.pause();
  });

  // Generic close/backdrop handling for media dialogs
  const bindDialogBackdrop = (dlg) => {
    if (!dlg) return;
    dlg.addEventListener('click', event => {
      if (event.target !== dlg) return;
      const b = dlg.getBoundingClientRect();
      if (event.clientX < b.left || event.clientX > b.right || event.clientY < b.top || event.clientY > b.bottom) {
        dlg.close();
      }
    });
  };
  document.querySelectorAll('[data-close-dialog]').forEach(btn => {
    btn.addEventListener('click', () => {
      const dlg = $(btn.dataset.closeDialog);
      if (dlg?.open) dlg.close();
    });
  });

  const videoDlg = $('media-video-dialog');
  const pdfDlg = $('media-pdf-dialog');
  const imgDlg = $('media-img-dialog');
  const msDlg = $('media-manuscript-dialog');
  [videoDlg, pdfDlg, imgDlg, msDlg].forEach(bindDialogBackdrop);

  const openVideoDialog = (autoplay = false) => {
    if (audio && !audio.paused) audio.pause();
    if (videoDlg && !videoDlg.open) videoDlg.showModal();
    if (autoplay && video) {
      const p = video.play();
      if (p && typeof p.catch === 'function') p.catch(() => {});
    }
  };
  videoDlg?.addEventListener('close', () => {
    if (video && !video.paused) video.pause();
  });
  $('open-video')?.addEventListener('click', () => openVideoDialog(false));

  const pdfFrame = $('site-pdf-frame');
  pdfDlg?.addEventListener('close', () => {
    pdfFrame?.removeAttribute('src');
  });
  $('open-pdf')?.addEventListener('click', () => {
    if (pdfFrame && !pdfFrame.getAttribute('src')) {
      pdfFrame.setAttribute('src', pdfFrame.dataset.src);
    }
    if (pdfDlg && !pdfDlg.open) pdfDlg.showModal();
  });

  const infoImg = $('site-infographic-img');
  const zoomBtn = $('img-zoom-toggle');
  const toggleZoom = () => {
    if (!infoImg) return;
    const zoomed = infoImg.classList.toggle('is-zoomed');
    if (zoomBtn) zoomBtn.textContent = zoomed ? 'Ajustar' : 'Zoom 100%';
  };
  zoomBtn?.addEventListener('click', toggleZoom);
  infoImg?.addEventListener('click', toggleZoom);
  $('open-infographic')?.addEventListener('click', () => {
    if (imgDlg && !imgDlg.open) imgDlg.showModal();
  });

  const msFrame = $('site-manuscript-frame');
  const msPtBtn = $('ms-lang-pt');
  const msEnBtn = $('ms-lang-en');
  const msOpenTab = $('ms-open-tab');
  const msDownload = $('ms-download');
  let msLang = 'pt';
  const setMsLang = (lang, loadFrame = true) => {
    msLang = lang === 'en' ? 'en' : 'pt';
    const url = msLang === 'en' ? msFrame?.dataset.srcEn : msFrame?.dataset.srcPt;
    const file = msLang === 'en' ? 'Automato_Primo_EN.pdf' : 'Automato_Primo_PT.pdf';
    msPtBtn?.classList.toggle('is-active', msLang === 'pt');
    msEnBtn?.classList.toggle('is-active', msLang === 'en');
    if (msOpenTab && url) msOpenTab.setAttribute('href', url);
    if (msDownload && url) {
      msDownload.setAttribute('href', url);
      msDownload.setAttribute('download', file);
    }
    if (loadFrame && msFrame && url && msFrame.getAttribute('src') !== url) {
      msFrame.setAttribute('src', url);
    }
  };
  msPtBtn?.addEventListener('click', () => setMsLang('pt', true));
  msEnBtn?.addEventListener('click', () => setMsLang('en', true));
  msDlg?.addEventListener('close', () => {
    msFrame?.removeAttribute('src');
  });
  const openManuscript = () => {
    setMsLang(msLang, true);
    if (msDlg && !msDlg.open) msDlg.showModal();
  };
  $('open-manuscript')?.addEventListener('click', openManuscript);

  $('welcome-play-audio')?.addEventListener('click', () => {
    dismissWelcome();
    playAudio();
  });
  $('welcome-open-video')?.addEventListener('click', () => {
    dismissWelcome();
    openVideoDialog(true);
  });
  $('welcome-open-manuscript')?.addEventListener('click', openManuscript);
  $('welcome-dismiss')?.addEventListener('click', dismissWelcome);
}

initMediaSuite();

/* ==================== MODAL DE AJUDA & LOOP PRINCIPAL ==================== */
const help = $('help');
$('open-help')?.addEventListener('click', () => { if (!help.open) help.showModal(); });
$('close-help').addEventListener('click', () => help.close());
help.addEventListener('click', event => {
  if (event.target !== help) return;
  const bounds = help.getBoundingClientRect();
  if (event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top || event.clientY > bounds.bottom) help.close();
});

function mainLoop(now) {
  const dt = Math.min(0.05, (now - lastFrameMs) / 1000);
  lastFrameMs = now;
  animClock += dt;
  tourController.tick(dt, activeTab === 'tour');
  if (activeTab === 'primality' && labReplay) tickLabReplay(dt);
  requestAnimationFrame(mainLoop);
}

methodSelect.value = 'rapido';
updateHint();
updateShorHint();
showHistory();
setScenario('orbit', 2); // Abre no preset Órbita 1024b (pronto para quebrar em ms)
if (location.hash === '#laboratorio') {
  switchTab('primality');
} else if (location.hash === '#rsa-shor') {
  switchTab('shor');
} else {
  switchTab('tour');
}
requestAnimationFrame(mainLoop);
