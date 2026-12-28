/**
 * Tour Visual Interativo ("Como Funciona") do Autômato Primo.
 * 4 animações contínuas lentas sincronizadas com matemática real em BigInt (engine.mjs / mapa.mjs):
 *   1. Fita Infinita de Pascal (scanner binomial)
 *   2. Dobramento Físico em Anel (r = 8)
 *   3. Dupla Órbita Quadrática (r = 8 × R_D) + extrator MDC
 *   4. Prova Final Paralela no Anel Ciclotômico Irredutível Φᵣ(X)
 */
import { observeR8, observeOrbits } from './engine.mjs';
import { mapCells } from './mapa.mjs';

const fmtFull = x => String(x).replace(/\B(?=(\d{3})+(?!\d))/g, '.');

const TOUR_STEPS = [
  {
    badge: 'ETAPA 1 DE 4',
    title: 'A Fita Infinita de Pascal',
    vizTitle: 'Varredura Binomial na Fita de Pascal',
    vizSub: 'Scanner luminoso percorrendo os coeficientes internos de (1+X)ᴺ mod N.',
    body: 'Na linha N do Triângulo de Pascal, todo número primo zera 100% dos coeficientes internos mod N. Guardar todas as N − 1 células é impossível em chaves grandes — por isso precisamos dobrar essa fita.',
    math: '(1 + X)^N ≡ 1 + X^N (mod N)  ⟺  N é primo',
  },
  {
    badge: 'ETAPA 2 DE 4',
    title: 'O Dobramento em Anel (Xʳ ≡ 1)',
    vizTitle: 'Curvatura Física da Fita no Octógono r = 8',
    vizSub: 'Partículas orbitam continuamente somando ondas de posições k e k + 8.',
    body: 'Enrolando a fita em um cilindro de apenas r células, posições separadas por múltiplos de r colidem e somam suas ondas módulo N. Com um r pequeno, comprimimos exponencialmente a memória.',
    math: 'célula[k mod r] ← Σ C(N, j) mod N   para j ≡ k (mod r)',
  },
  {
    badge: 'ETAPA 3 DE 4',
    title: 'Dupla Órbita Quadrática & Extrator MDC',
    vizTitle: 'Dois Anéis Acoplados: r = 8 × R_D',
    vizSub: 'Se r = 8 detecta defeito, o duto MDC extrai o fator. Se r = 8 silencia, a ponte aciona R_D.',
    body: 'O Autômato gira em r = 8 (ℤ_N[√2]) e, se houver silêncio, transfere a verificação ao anel ortogonal R_D com Jacobi (D/N) = −1 (caçando Carmichael como 162.401). No defeito, MDC(resíduo, N) costuma revelar um fator na hora!',
    math: 'r=8: (1+√2)^((N−1)/2) ≡ alvo  ·  R_D: X^N ≡ 1 − X (mod X² − X + Q)',
  },
  {
    badge: 'ETAPA 4 DE 4',
    title: 'Prova Final Paralela em Φᵣ(X)',
    vizTitle: '6 Núcleos + Anel Ciclotômico Irredutível Φᵣ',
    vizSub: 'Pacotes paralelos sincronizados com arcos recíprocos a ↔ a⁻¹ preenchendo a cota de Lenstra.',
    body: 'Só chegam aqui os verdadeiros primos (ou casos raríssimos). O motor distribui as bases pelos núcleos do navegador (ou GPU CUDA) sobre o anel irredutível Φᵣ(X). No Laboratório, você também pode certificar incondicionalmente em Rust WebAssembly (APR-CL e ECPP) com certificados JSON auditáveis.',
    math: '(X + a)^N ≡ X^(N mod r) + a  (mod Φᵣ(X), N) · Cota de Lenstra',
  },
];

const AUTOPLAY_DURATION = 9.0;

export function initTourView() {
  const $ = id => document.getElementById(id);
  const svg = $('stage-svg');
  if (!svg) return { tick() {} };

  let tourN = 1022117n;
  let tourStep = 0;
  let foldT = 100;
  let foldAnimState = null;
  let autoPlayActive = false;
  let autoPlayElapsed = 0;
  let animClock = 0;

  // Cache exact BigInt results per selected case so requestAnimationFrame stays 60 fps
  const cache = new Map();
  function getCaseData(n) {
    const key = String(n);
    if (!cache.has(key)) {
      const cells = mapCells(n).cells;
      const r8 = observeR8(n);
      const orb = observeOrbits(n);
      cache.set(key, { cells, r8, orb });
    }
    return cache.get(key);
  }

  function tourCallout(n, step) {
    const { r8, orb } = getCaseData(n);
    if (n === 7n) {
      return [
        'Em N = 7 (primo), as 6 células internas (k=1..6) zeram completamente sob a varredura.',
        'Dobrada em r = 8, todas as ondas se cancelam: o anel fecha em silêncio absoluto.',
        'Ambos os anéis (r=8 e R_D) permanecem em simetria espelhada — nenhuma falha!',
        'Os 6 núcleos completam Φᵣ sem nenhum defeito e emitem o selo de primo.',
      ][step];
    }
    if (n === 35n) {
      return [
        'A onda encontra o defeito logo em k = 5 (valor 7), disparando anéis de alerta âmbar!',
        'Ao dobrar em r = 8, o choque de k = 5 e k = 7 soma energia visível nos vértices.',
        'Em r = 8 o desvio ativa o duto MDC(defeito, 35) e entrega 5 × 7 na hora.',
        'Compostos reais raramente chegam aqui — a camada 3 já encerrou o teste em microssegundos.',
      ][step];
    }
    if (n === 1022117n) {
      return [
        'As primeiras 48 células de Pascal são TODAS ZERO (fator escondido em k = 1.009)!',
        'Mesmo dobrada em r = 8 sobre a janela 0..15, a superfície parece calma…',
        `Na exponenciação rápida em r = 8 (ℤ_N[√2]), o defeito explode e o duto MDC extrai ${r8.factor ? fmtFull(r8.factor) : '1.013'} × 1.009!`,
        'A prova polinomial nem precisa rodar: o fator foi encontrado direto pela órbita.',
      ][step];
    }
    const dVal = orb.rd?.d ?? -11;
    return [
      'Em 162.401 (Carmichael), o menor fator é 17, mas ele engana testes de Fermat!',
      'Mesmo em r = 8 (ℤ_N[√2]), a órbita mostra falso silêncio (0, 0).',
      `A ponte central acorda o anel ortogonal R_D (D = ${dVal}, Jacobi −1) — as partículas colidem fora de fase e capturam o impostor!`,
      'Números de Carmichael não sobrevivem à escada ortogonal para chegar na prova Φᵣ.',
    ][step];
  }

  function renderTourText() {
    const s = TOUR_STEPS[tourStep];
    $('stage-viz-title').textContent = s.vizTitle;
    $('stage-viz-sub').textContent = s.vizSub;
    $('tour-detail-badge').textContent = s.badge;
    $('tour-detail-n').textContent = 'N = ' + fmtFull(tourN);
    $('tour-detail-title').textContent = s.title;
    $('tour-detail-body').textContent = s.body;
    $('tour-detail-math').textContent = s.math;
    $('tour-detail-callout').innerHTML = `<strong class="callout-strong">Caso N = ${fmtFull(tourN)}:</strong> ${tourCallout(tourN, tourStep)}`;
    $('tour-prev').disabled = tourStep === 0;
    $('tour-prev').classList.toggle('btn-disabled', tourStep === 0);
    $('tour-next-label').textContent = tourStep === 3 ? 'Recomeçar (Etapa 1)' : 'Próxima etapa';
    $('tour-next-icon').innerHTML = tourStep === 3
      ? '<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/>'
      : '<path d="m9 18 6-6-6-6"/>';
    $('tour-progress-label').textContent = `Progresso do guia · ${tourStep + 1} de 4`;

    document.querySelectorAll('.tour-dot').forEach(dot => {
      const idx = Number(dot.dataset.tourDot);
      dot.classList.toggle('is-active', idx === tourStep);
      dot.classList.toggle('is-past', idx < tourStep);
    });
    $('fold-controls').hidden = tourStep !== 1;
    $('animate-fold').hidden = tourStep !== 1;

    document.querySelectorAll('.tour-step-btn').forEach(btn => {
      const isActive = Number(btn.dataset.tourStep) === tourStep;
      btn.classList.toggle('is-active', isActive);
      btn.setAttribute('aria-selected', String(isActive));
    });
    document.querySelectorAll('[data-tour-n]').forEach(btn => {
      btn.classList.toggle('is-active', BigInt(btn.dataset.tourN) === tourN);
    });
  }

  function drawStage1(t) {
    const { cells } = getCaseData(tourN);
    const scanIdx = (t * 0.8) % 12.5;
    let out = '';

    for (let r = 0; r < 4; r++) {
      for (let c = 0; c <= r; c++) {
        const bx = 330 + (c - r / 2) * 32;
        const by = 34 + r * 20;
        const pulse = 0.45 + 0.55 * Math.max(0, Math.sin(t * 1.1 - r * 0.65 - c * 0.2));
        out += `<rect x="${bx - 11}" y="${by - 7}" width="22" height="14" rx="4" fill="#c2f780" opacity="${(0.18 + pulse * 0.48).toFixed(2)}" />`;
      }
    }
    out += '<text x="330" y="130" text-anchor="middle" font-size="12" fill="#9ea5a0">Linha N expandida sobre a fita modular (k = 1..12 → ∞)</text>';

    const startX = 48, cellW = 46, yTape = 176;
    const beamX = startX + Math.min(11.5, scanIdx) * cellW + 20;
    out += `<rect x="${beamX - 24}" y="${yTape - 30}" width="48" height="62" rx="10" fill="#c2f780" opacity="0.16" />`;

    for (let k = 1; k <= 12; k++) {
      const x = startX + (k - 1) * cellW;
      const cellVal = k < Number(tourN) ? (cells[k - 1]?.value ?? '0') : '0';
      const isActive = cellVal !== '0';
      const nearBeam = Math.abs(scanIdx + 1 - k) < 0.75;
      const fill = isActive ? '#eec18b' : '#141719';
      const stroke = isActive ? '#eec18b' : (nearBeam ? '#c2f780' : '#7ad686');
      const txtCol = isActive ? '#1b160e' : '#f0f1ee';
      if (isActive) {
        const wave = (t * 0.52 + k * 0.22) % 1;
        out += `<circle cx="${x + 20}" cy="${yTape}" r="${18 + wave * 20}" fill="none" stroke="#eec18b" stroke-width="2" opacity="${(1 - wave).toFixed(2)}" />`;
      }
      out += `<rect x="${x}" y="${yTape - 20}" width="40" height="40" rx="8" fill="${fill}" stroke="${stroke}" stroke-width="${nearBeam || isActive ? 2.5 : 1.5}" />`;
      out += `<text x="${x + 20}" y="${yTape + 4}" text-anchor="middle" font-size="12" font-weight="${isActive ? 700 : 500}" fill="${txtCol}">${isActive ? (cellVal.length > 3 ? '≠0' : cellVal) : '0'}</text>`;
      out += `<text x="${x + 20}" y="${yTape + 36}" text-anchor="middle" font-size="12" fill="#9ea5a0">${k}</text>`;
    }

    const arrowPulse = 0.45 + 0.55 * Math.sin(t * 1.6);
    out += `<line x1="604" y1="${yTape}" x2="636" y2="${yTape}" stroke="#c2f780" stroke-width="2.5" opacity="${arrowPulse.toFixed(2)}" />`;
    out += `<text x="646" y="${yTape + 4}" text-anchor="middle" font-size="16" font-weight="700" fill="#c2f780">∞</text>`;

    const bannerTxt = tourN === 1022117n
      ? 'Janela 1..48 toda zero → fator oculto em k = 1.009 (a fita aberta não alcança!)'
      : tourN === 162401n
        ? 'Carmichael 162.401: resíduo aparece em k = 17, mas engana Fermat!'
        : tourN === 35n
          ? 'Defeito imediato em k = 5 (= 7), k = 7 (= 5), k = 10 (= 14)!'
          : 'N = 7 é primo: 100% das células internas permanecem em silêncio (0).';
    const bannerCol = tourN === 7n ? '#86e391' : '#eec18b';
    out += '<rect x="44" y="238" width="572" height="36" rx="10" fill="#141719" stroke="#2b2f30" stroke-width="1" />';
    out += `<text x="330" y="261" text-anchor="middle" font-size="12" font-weight="600" fill="${bannerCol}">${bannerTxt}</text>`;
    return out;
  }

  function drawStage2(t) {
    const { cells } = getCaseData(tourN);
    const ease = foldT / 100;
    const e = ease < 0.5 ? 2 * ease * ease : 1 - Math.pow(-2 * ease + 2, 2) / 2;
    const cx = 330, cy = 152, R = 96;

    let out = `<circle cx="${cx}" cy="${cy}" r="${R}" fill="none" stroke="#2b2f30" stroke-width="2" stroke-dasharray="6 5" opacity="${(0.2 + e * 0.8).toFixed(2)}" />`;
    if (e > 0.35) {
      for (let p = 0; p < 3; p++) {
        const ang = t * 0.55 + p * (Math.PI * 2 / 3);
        const px = cx + Math.cos(ang) * R;
        const py = cy + Math.sin(ang) * R;
        out += `<circle cx="${px.toFixed(1)}" cy="${py.toFixed(1)}" r="5" fill="#c2f780" opacity="${(e * 0.9).toFixed(2)}" />`;
        out += `<circle cx="${px.toFixed(1)}" cy="${py.toFixed(1)}" r="11" fill="#c2f780" opacity="${(e * 0.2).toFixed(2)}" />`;
      }
    }

    const nodes = [];
    for (let k = 0; k < 16; k++) {
      const startX = 64 + (k % 8) * 76;
      const startY = k < 8 ? 90 : 210;
      const ang = (k % 8) * (Math.PI * 2 / 8) - Math.PI / 2;
      const ringOff = k >= 8 ? (1 - e) * 30 : 0;
      const rx = cx + Math.cos(ang) * (R + ringOff);
      const ry = cy + Math.sin(ang) * (R + ringOff);
      const x = startX + (rx - startX) * e;
      const y = startY + (ry - startY) * e;
      const cellVal = k === 0 ? '1' : (k < Number(tourN) ? (cells[k - 1]?.value ?? '0') : '0');
      const active = k > 0 && cellVal !== '0';
      nodes.push({ k, x, y, active, isEdge: k === 0, lbl: k === 0 ? '1' : (cellVal === '0' ? '0' : (cellVal.length > 3 ? '≠0' : cellVal)) });
    }

    for (let i = 0; i < 8; i++) {
      const a = nodes[i], b = nodes[i + 8];
      out += `<line x1="${a.x.toFixed(1)}" y1="${a.y.toFixed(1)}" x2="${b.x.toFixed(1)}" y2="${b.y.toFixed(1)}" stroke="#c2f780" stroke-width="1.5" stroke-dasharray="3 3" opacity="${(0.28 + (1 - e) * 0.4).toFixed(2)}" />`;
    }

    if (e > 0.45) {
      const op = Math.min(1, (e - 0.45) / 0.5).toFixed(2);
      const l1 = tourN === 1022117n ? 'Pascal: 0' : tourN === 162401n ? 'r=8 zera' : tourN === 7n ? 'Silêncio' : 'Defeito';
      const l2 = tourN === 1022117n ? 'r=8 pega!' : tourN === 162401n ? 'R_D pega!' : tourN === 7n ? '(0, 0)' : 'somado!';
      const col = tourN === 7n ? '#86e391' : '#eec18b';
      out += `<g opacity="${op}">
        <text x="${cx}" y="${cy - 8}" text-anchor="middle" font-size="13" font-weight="700" fill="${col}">${l1}</text>
        <text x="${cx}" y="${cy + 11}" text-anchor="middle" font-size="13" font-weight="700" fill="${col}">${l2}</text>
        <text x="${cx}" y="${cy + 31}" text-anchor="middle" font-size="12" fill="#9ea5a0">Anel r = 8</text>
      </g>`;
    }

    for (const nd of [...nodes.slice(8), ...nodes.slice(0, 8)]) {
      const pulse = nd.active ? 2 * Math.sin(t * 2.0 + nd.k) : 0;
      const fill = nd.isEdge ? '#1f2426' : nd.active ? '#eec18b' : '#141719';
      const stroke = nd.isEdge ? '#3b4143' : nd.active ? '#eec18b' : '#7ad686';
      const txtCol = nd.active ? '#1b160e' : '#f0f1ee';
      out += `<g transform="translate(${nd.x.toFixed(1)}, ${nd.y.toFixed(1)})">
        <circle r="${(nd.active ? 19 : 17) + pulse * 0.4}" fill="${fill}" stroke="${stroke}" stroke-width="${nd.active ? 2.5 : 1.75}" />
        <text y="4" text-anchor="middle" font-size="12" font-weight="${nd.active ? 700 : 500}" fill="${txtCol}">${nd.lbl}</text>
      </g>`;
    }
    out += `<text x="640" y="28" text-anchor="end" font-size="12" font-weight="600" fill="#9ea5a0">${foldT < 20 ? 'Fita aberta' : foldT > 85 ? 'Anel r = 8 fechado' : 'Dobrando ' + Math.round(foldT) + '%'}</text>`;
    return out;
  }

  function drawStage3(t) {
    const { r8, orb } = getCaseData(tourN);
    const r8Hit = r8.status === 'composite';
    const isCarm = tourN === 162401n;
    const dVal = orb.rd?.d ?? -11;

    const cx1 = 165, cy1 = 128, R = 72, cx2 = 495, cy2 = 128;
    let out = `<text x="${cx1}" y="28" text-anchor="middle" font-size="13" font-weight="600" fill="#f0f1ee">Anel r = 8 · ℤ_N[√2]</text>`;
    out += `<circle cx="${cx1}" cy="${cy1}" r="${R}" fill="none" stroke="#2b2f30" stroke-width="1.8" />`;
    for (let i = 0; i < 8; i++) {
      const a = i * (Math.PI * 2 / 8) - Math.PI / 2;
      out += `<circle cx="${(cx1 + Math.cos(a) * R).toFixed(1)}" cy="${(cy1 + Math.sin(a) * R).toFixed(1)}" r="4" fill="#141719" stroke="#363c3e" stroke-width="1.5" />`;
    }
    const ang1 = t * 0.65;
    const p1x = cx1 + Math.cos(ang1) * R, p1y = cy1 + Math.sin(ang1) * R;
    const col1 = r8Hit ? '#eec18b' : '#86e391';
    out += `<line x1="${cx1}" y1="${cy1}" x2="${p1x.toFixed(1)}" y2="${p1y.toFixed(1)}" stroke="${col1}" stroke-width="2" opacity="0.55" />`;
    out += `<circle cx="${p1x.toFixed(1)}" cy="${p1y.toFixed(1)}" r="6.5" fill="${col1}" />`;
    if (r8Hit) {
      const w = (t * 0.52) % 1;
      out += `<circle cx="${cx1}" cy="${cy1}" r="${12 + w * 48}" fill="none" stroke="#eec18b" stroke-width="2" opacity="${(1 - w).toFixed(2)}" />`;
    }
    out += `<text x="${cx1}" y="${cy1 + 4}" text-anchor="middle" font-size="12" font-weight="700" fill="${col1}">${r8Hit ? 'Defeito!' : 'Silêncio'}</text>`;

    const bridgeP = (t * 0.34) % 1;
    const bx = 248 + bridgeP * 164;
    out += `<line x1="248" y1="${cy1}" x2="412" y2="${cy1}" stroke="#2b2f30" stroke-width="2" stroke-dasharray="5 5" />`;
    if (!r8Hit) {
      out += `<circle cx="${bx.toFixed(1)}" cy="${cy1}" r="5.5" fill="#c2f780" />`;
      out += `<text x="330" y="${cy1 - 12}" text-anchor="middle" font-size="12" fill="#c2f780">Escalonando p/ R_D</text>`;
    } else {
      out += `<text x="330" y="${cy1 - 10}" text-anchor="middle" font-size="12" fill="#9ea5a0">Poupado</text>`;
    }

    out += `<text x="${cx2}" y="28" text-anchor="middle" font-size="13" font-weight="600" fill="#f0f1ee">Anel Ortogonal R_D</text>`;
    const rdCol = isCarm ? '#eec18b' : (!r8Hit ? '#86e391' : '#2b2f30');
    out += `<ellipse cx="${cx2}" cy="${cy2}" rx="${R}" ry="40" transform="rotate(-18 ${cx2} ${cy2})" fill="none" stroke="${rdCol}" stroke-width="2" opacity="0.8" />`;
    out += `<ellipse cx="${cx2}" cy="${cy2}" rx="40" ry="${R}" transform="rotate(-18 ${cx2} ${cy2})" fill="none" stroke="#2b2f30" stroke-width="1.3" opacity="0.65" />`;

    const angA = t * 0.56;
    const angB = isCarm ? -t * 0.42 + 1.3 : -t * 0.56;
    const pt = ang => {
      const lx = Math.cos(ang) * R, ly = Math.sin(ang) * 40;
      const c = Math.cos(-18 * Math.PI / 180), s = Math.sin(-18 * Math.PI / 180);
      return [cx2 + lx * c - ly * s, cy2 + lx * s + ly * c];
    };
    const [ax, ay] = pt(angA), [ex, ey] = pt(angB);
    out += `<circle cx="${ax.toFixed(1)}" cy="${ay.toFixed(1)}" r="6" fill="#c2f780" />`;
    out += `<circle cx="${ex.toFixed(1)}" cy="${ey.toFixed(1)}" r="6" fill="${isCarm ? '#eec18b' : '#86e391'}" />`;
    if (isCarm) {
      const w = (t * 0.58) % 1;
      out += `<circle cx="${cx2}" cy="${cy2}" r="${12 + w * 48}" fill="none" stroke="#eec18b" stroke-width="2.2" opacity="${(1 - w).toFixed(2)}" />`;
    }
    out += `<text x="${cx2}" y="${cy2 + 4}" text-anchor="middle" font-size="12" font-weight="700" fill="${isCarm ? '#eec18b' : '#9ea5a0'}">${isCarm ? `Pego! D=${dVal}` : (r8Hit ? 'Em espera' : 'Em fase')}</text>`;

    const mdcActive = r8Hit || isCarm;
    const mdcText = tourN === 1022117n
      ? 'Duto MDC(defeito, N) → Fator 1.013 × 1.009 extraído!'
      : tourN === 35n
        ? 'Duto MDC(defeito, N) → Fator 5 × 7 extraído!'
        : isCarm
          ? `Duto R_D (D = ${dVal}) → Falso silêncio quebrado: Carmichael capturado!`
          : 'Duto MDC silencioso (0, 0) → Segue para certificação Φᵣ';
    const mdcCol = mdcActive ? '#eec18b' : '#86e391';
    out += `<rect x="44" y="232" width="572" height="44" rx="12" fill="#141719" stroke="${mdcCol}" stroke-width="${mdcActive ? 2 : 1.2}" />`;
    if (mdcActive) {
      const pulseX = 58 + ((t * 68) % 544);
      out += `<circle cx="${pulseX.toFixed(1)}" cy="254" r="4" fill="${mdcCol}" opacity="0.65" />`;
    }
    out += `<text x="330" y="259" text-anchor="middle" font-size="12.5" font-weight="700" fill="${mdcCol}">${mdcText}</text>`;
    return out;
  }

  function drawStage4(t) {
    let out = '<text x="115" y="28" text-anchor="middle" font-size="13" font-weight="600" fill="#f0f1ee">6 Núcleos em Paralelo</text>';
    for (let i = 0; i < 6; i++) {
      const y = 62 + i * 34;
      out += `<rect x="34" y="${y - 11}" width="64" height="22" rx="6" fill="#141719" stroke="#2b2f30" stroke-width="1.2" />`;
      out += `<text x="66" y="${y + 4}" text-anchor="middle" font-size="12" fill="#9ea5a0">CPU ${i + 1}</text>`;
      out += `<line x1="98" y1="${y}" x2="352" y2="148" stroke="#2b2f30" stroke-width="1.4" opacity="0.8" />`;
      const p = (t * 0.28 + i * 0.16) % 1;
      const px = 98 + (352 - 98) * p;
      const py = y + (148 - y) * p;
      out += `<circle cx="${px.toFixed(1)}" cy="${py.toFixed(1)}" r="4.5" fill="#c2f780" opacity="${(1 - Math.abs(p - 0.5) * 0.35).toFixed(2)}" />`;
    }
    const cx = 445, cy = 148, R = 86;
    out += `<text x="${cx}" y="28" text-anchor="middle" font-size="13" font-weight="600" fill="#f0f1ee">Anel Ciclotômico Irredutível Φᵣ(X)</text>`;
    out += `<circle cx="${cx}" cy="${cy}" r="${R}" fill="none" stroke="#2b2f30" stroke-width="2" />`;
    out += `<circle cx="${cx}" cy="${cy}" r="${R - 20}" fill="none" stroke="#c2f780" stroke-width="1" stroke-dasharray="4 4" opacity="0.45" />`;
    const roots = 12, pts = [];
    for (let i = 0; i < roots; i++) {
      const ang = i * (Math.PI * 2 / roots) + t * 0.14;
      pts.push([cx + Math.cos(ang) * R, cy + Math.sin(ang) * R]);
    }
    for (let i = 0; i < 6; i++) {
      const a = pts[i], b = pts[roots - 1 - i];
      const glow = 0.28 + 0.55 * Math.max(0, Math.sin(t * 0.9 - i * 0.7));
      out += `<line x1="${a[0].toFixed(1)}" y1="${a[1].toFixed(1)}" x2="${b[0].toFixed(1)}" y2="${b[1].toFixed(1)}" stroke="#86e391" stroke-width="1.6" opacity="${glow.toFixed(2)}" />`;
    }
    for (let i = 0; i < roots; i++) {
      out += `<circle cx="${pts[i][0].toFixed(1)}" cy="${pts[i][1].toFixed(1)}" r="5" fill="#c2f780" />`;
    }
    const prog = (t * 0.09) % 1;
    const circum = 2 * Math.PI * 36;
    out += `<circle cx="${cx}" cy="${cy}" r="36" fill="#141719" stroke="#2b2f30" stroke-width="3.5" />`;
    out += `<circle cx="${cx}" cy="${cy}" r="36" fill="none" stroke="#86e391" stroke-width="3.5" stroke-dasharray="${(circum * prog).toFixed(1)} ${circum.toFixed(1)}" transform="rotate(-90 ${cx} ${cy})" />`;
    out += `<text x="${cx}" y="${cy - 2}" text-anchor="middle" font-size="12" font-weight="700" fill="#86e391">${Math.round(prog * 100)}%</text>`;
    out += `<text x="${cx}" y="${cy + 14}" text-anchor="middle" font-size="12" fill="#9ea5a0">Lenstra</text>`;
    out += `<text x="${cx}" y="268" text-anchor="middle" font-size="12" fill="#9ea5a0">Cada arco verde conecta um par recíproco (a ↔ a⁻¹) — dobrando a velocidade!</text>`;
    return out;
  }

  function startFoldTransition(to, duration = 2.8) {
    foldAnimState = { from: foldT, to, elapsed: 0, duration };
  }

  function setTourStep(idx) {
    tourStep = idx;
    if (idx === 1) { foldT = 0; startFoldTransition(100, 2.8); }
    renderTourText();
  }

  function stopAutoPlay() {
    autoPlayActive = false;
    autoPlayElapsed = 0;
    $('autoplay-svg').innerHTML = '<path d="m7 4 13 8-13 8z"/>';
    $('autoplay-label').textContent = 'Reproduzir Tour (1 → 4)';
    $('autoplay-progress-wrap').hidden = true;
    $('autoplay-progress-bar').style.width = '0%';
  }

  $('tour-autoplay')?.addEventListener('click', () => {
    if (autoPlayActive) { stopAutoPlay(); return; }
    autoPlayActive = true;
    autoPlayElapsed = 0;
    $('autoplay-svg').innerHTML = '<rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/>';
    $('autoplay-label').textContent = 'Pausar Tour';
    $('autoplay-progress-wrap').hidden = false;
    setTourStep((tourStep + 1) % 4);
  });
  $('fold-slider')?.addEventListener('input', e => {
    foldAnimState = null;
    foldT = Number(e.target.value);
    $('fold-pct').textContent = Math.round(foldT) + '%';
  });
  $('animate-fold')?.addEventListener('click', () => {
    startFoldTransition(foldT > 50 ? 0 : 100, 2.8);
  });
  document.querySelectorAll('[data-tour-n]').forEach(btn => {
    btn.addEventListener('click', () => { tourN = BigInt(btn.dataset.tourN); renderTourText(); });
  });
  document.querySelectorAll('.tour-step-btn').forEach(btn => {
    btn.addEventListener('click', () => { stopAutoPlay(); setTourStep(Number(btn.dataset.tourStep)); });
  });
  document.querySelectorAll('.tour-dot').forEach(dot => {
    dot.addEventListener('click', () => { stopAutoPlay(); setTourStep(Number(dot.dataset.tourDot)); });
  });
  $('tour-prev')?.addEventListener('click', () => { stopAutoPlay(); if (tourStep > 0) setTourStep(tourStep - 1); });
  $('tour-next')?.addEventListener('click', () => { stopAutoPlay(); setTourStep((tourStep + 1) % 4); });

  renderTourText();

  return {
    tick(dt, visible) {
      animClock += dt;
      if (foldAnimState) {
        foldAnimState.elapsed += dt;
        const p = Math.min(1, foldAnimState.elapsed / foldAnimState.duration);
        const eased = p < 0.5 ? 4 * p * p * p : 1 - Math.pow(-2 * p + 2, 3) / 2;
        foldT = foldAnimState.from + (foldAnimState.to - foldAnimState.from) * eased;
        $('fold-slider').value = String(Math.round(foldT));
        $('fold-pct').textContent = Math.round(foldT) + '%';
        if (p >= 1) foldAnimState = null;
      }
      if (autoPlayActive && visible) {
        autoPlayElapsed += dt;
        $('autoplay-progress-bar').style.width = Math.min(100, (autoPlayElapsed / AUTOPLAY_DURATION) * 100).toFixed(1) + '%';
        if (autoPlayElapsed >= AUTOPLAY_DURATION) {
          autoPlayElapsed = 0;
          setTourStep((tourStep + 1) % 4);
        }
      }
      if (visible) {
        svg.innerHTML = tourStep === 0 ? drawStage1(animClock)
          : tourStep === 1 ? drawStage2(animClock)
            : tourStep === 2 ? drawStage3(animClock)
              : drawStage4(animClock);
      }
    },
  };
}
