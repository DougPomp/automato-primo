const CELL_LIMIT = 48;
let factorial = 1n;
for (let k = 2n; k <= BigInt(CELL_LIMIT); k++) factorial *= k;
const PERIOD = factorial;

/** First 48 interior binomial coefficients, with indices starting at 1. */
export function mapCells(n) {
  if (typeof n !== 'bigint') throw new TypeError('N deve ser um BigInt.');
  if (n < 2n) return { cells: [], total: '0', first: null, truncated: false };

  const total = n - 1n;
  const count = Number(total < BigInt(CELL_LIMIT) ? total : BigInt(CELL_LIMIT));
  const cells = [];
  let first = null;

  // For k <= 48 the falling factorial of n-1 may be evaluated modulo 48!.
  // After division by (k-1)!, this preserves C(n-1,k-1) modulo k.
  // Hence C(n,k) mod n is n * (C(n-1,k-1) mod k) / k, an exact integer.
  const reduced = total % PERIOD;
  let previous = 1n;
  for (let index = 1; index <= count; index++) {
    const k = BigInt(index);
    const residue = (n * (previous % k)) / k;
    const cell = { index, value: residue.toString() };
    cells.push(cell);
    if (first === null && residue !== 0n) first = cell;
    previous = (previous * (reduced - k + 1n)) / k;
  }
  return { cells, total: total.toString(), first, truncated: total > BigInt(count) };
}

const drawings = new WeakMap();

/** Draw seed + 31 Pascal evolutions. Return a cleanup function for responsive redraws. */
export function drawPascal(canvas) {
  if (drawings.has(canvas)) return drawings.get(canvas);
  const ctx = canvas?.getContext?.('2d');
  if (!ctx) return () => {};

  const host = canvas.ownerDocument.defaultView;
  let lastWidth = 0, lastHeight = 0;
  function paint() {
    const bounds = canvas.getBoundingClientRect();
    const dpr = host?.devicePixelRatio || 1;
    const width = Math.round(bounds.width * dpr);
    const height = Math.round(bounds.height * dpr);
    if (!width || !height || (width === lastWidth && height === lastHeight)) return;
    lastWidth = width;
    lastHeight = height;
    canvas.width = width;
    canvas.height = height;
    ctx.imageSmoothingEnabled = false;

    const scale = Math.min(width / 400, height / 140);
    const xOrigin = (width - 400 * scale) / 2;
    const yOrigin = (height - 140 * scale) / 2;
    const px = x => Math.round(xOrigin + x * scale);
    const py = y => Math.round(yOrigin + y * scale);

    ctx.clearRect(0, 0, width, height);
    const halo = ctx.createRadialGradient(px(206), py(92), 0, px(206), py(92), 168 * scale);
    halo.addColorStop(0, 'rgba(137, 179, 65, 0.075)');
    halo.addColorStop(1, 'rgba(137, 179, 65, 0)');
    ctx.fillStyle = halo;
    ctx.fillRect(0, 0, width, height);

    // The sparse grid sits behind the data; rows and columns below are exact.
    ctx.fillStyle = 'rgba(159, 178, 150, 0.23)';
    const gridDot = Math.max(1, Math.round(0.9 * scale));
    for (let y = 8; y <= 136; y += 16) {
      for (let x = 8; x <= 392; x += 16) ctx.fillRect(px(x), py(y), gridDot, gridDot);
    }

    const colors = ['#a2ce57', '#b4df68', '#c5ef76', '#d1fa86'];
    const side = Math.max(1, Math.round(3.15 * scale));
    for (let row = 0; row <= 31; row++) {
      for (let col = 0; col <= row; col++) {
        // Lucas in base two: exactly the odd binomial coefficients.
        if ((col & row) !== col) continue;
        const x = 171 - 4.5 * row + 10.9 * col;
        const y = 7 + 4 * row;
        const tint = (row * 11 + col * 7 + (col >>> 1)) % colors.length;
        ctx.fillStyle = colors[tint];
        ctx.fillRect(px(x), py(y), side, side);
      }
    }
  }

  const observer = host?.ResizeObserver ? new host.ResizeObserver(paint) : null;
  observer?.observe(canvas);
  host?.addEventListener('resize', paint);
  const stop = () => {
    if (drawings.get(canvas) !== stop) return;
    observer?.disconnect();
    host?.removeEventListener('resize', paint);
    drawings.delete(canvas);
  };
  drawings.set(canvas, stop);
  paint();
  return stop;
}

function shortNumStr(val, max = 10) {
  const s = String(val ?? '0');
  return s.length <= max ? s : s.slice(0, max - 3) + '…';
}

/**
 * Renderiza o visualizador geométrico da Escada de Anéis e Órbitas
 * (Anel r=8 em Z_N[√2], Anel Ortogonal R_D com (D/N)=-1 e Anel Polinomial Φ_r/X^r-1).
 */
export function renderOrbitGeometry(svg, nStr, result) {
  if (!svg) return;
  const ns = 'http://www.w3.org/2000/svg';
  while (svg.firstChild) svg.removeChild(svg.firstChild);

  const el = (tag, attrs = {}, text = null) => {
    const node = document.createElementNS(ns, tag);
    for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
    if (text !== null) node.textContent = text;
    return node;
  };

  const orbits = result?.orbits;
  const r8 = orbits?.r8 || (result?.r === 8 && result?.orbit ? result : null);
  const rd = orbits?.rd || (result?.reason?.includes('orbita') ? result : null);

  if (!orbits && !r8 && (!result || result.status === 'outside' || result.reason === 'par' || result.reason === 'dois')) {
    svg.appendChild(el('rect', { x: 12, y: 14, width: 896, height: 192, rx: 10, fill: '#121516', stroke: '#293031' }));
    svg.appendChild(el('text', { x: 460, y: 104, 'text-anchor': 'middle', fill: '#a9b3ac', 'font-size': 14 },
      result?.reason === 'dois'
        ? 'N = 2 é o único primo par — anéis de ordem ímpar operam para inteiros ímpares ≥ 3.'
        : result?.reason === 'par'
          ? `N = ${shortNumStr(nStr, 18)} é par — eliminado na triagem antes do dobramento em anéis.`
          : 'Informe um inteiro ímpar ≥ 3 para observar a trajetória nos anéis modulares.'
    ));
    return;
  }

  // ---- PAINEL ESQUERDO: ANEL r = 8 (Z_N[√2]) ----
  const r8Fail = r8?.status === 'composite';
  const r8Color = r8Fail ? '#f5b963' : '#b8f26a';
  const r8Bg = r8Fail ? '#241e14' : '#182117';
  const r8Stroke = r8Fail ? '#6e5225' : '#40572c';

  svg.appendChild(el('rect', { x: 10, y: 10, width: 438, height: 200, rx: 10, fill: '#111516', stroke: '#2c3334' }));
  svg.appendChild(el('text', { x: 26, y: 32, fill: '#e5ece6', 'font-size': 13, 'font-weight': 700 }, 'Anel 1 · Observador r = 8 em ℤ_N[√2]'));
  svg.appendChild(el('rect', { x: 320, y: 17, width: 114, height: 22, rx: 6, fill: r8Bg, stroke: r8Stroke }));
  svg.appendChild(el('text', { x: 377, y: 32, 'text-anchor': 'middle', fill: r8Color, 'font-size': 11, 'font-weight': 700, 'font-family': 'monospace' },
    r8Fail ? 'DEFEITO (u, v)' : 'SILÊNCIO (0, 0)'
  ));

  const cx1 = 112, cy1 = 122, rad1 = 62;
  svg.appendChild(el('circle', { cx: cx1, cy: cy1, r: rad1, fill: 'none', stroke: '#2d3536', 'stroke-width': 2 }));
  const kMod8 = r8?.orbit?.kMod8 ?? 0;
  for (let i = 0; i < 8; i++) {
    const ang = -Math.PI / 2 + (i * 2 * Math.PI) / 8;
    const nx = cx1 + rad1 * Math.cos(ang);
    const ny = cy1 + rad1 * Math.sin(ang);
    const isActive = i === kMod8;
    if (isActive) {
      svg.appendChild(el('line', {
        x1: cx1, y1: cy1, x2: nx.toFixed(1), y2: ny.toFixed(1),
        stroke: r8Color, 'stroke-width': 2.5, 'stroke-dasharray': r8Fail ? '4 3' : 'none',
      }));
    }
    svg.appendChild(el('circle', {
      cx: nx.toFixed(1), cy: ny.toFixed(1), r: isActive ? 13 : 10,
      fill: isActive ? r8Color : '#1c2223', stroke: isActive ? r8Color : '#3a4344', 'stroke-width': 1.5,
    }));
    svg.appendChild(el('text', {
      x: nx.toFixed(1), y: (ny + 4).toFixed(1), 'text-anchor': 'middle',
      fill: isActive ? '#131a10' : '#9aa49d', 'font-size': 10.5, 'font-weight': 700, 'font-family': 'monospace',
    }, String(i)));
  }
  svg.appendChild(el('circle', { cx: cx1, cy: cy1, r: 16, fill: '#171c1d', stroke: r8Color, 'stroke-width': 1.4 }));
  svg.appendChild(el('text', { x: cx1, y: cy1 + 4, 'text-anchor': 'middle', fill: r8Color, 'font-size': 9.5, 'font-weight': 700, 'font-family': 'monospace' }, 'r=8'));

  const res1 = r8?.residual ?? ['0', '0'];
  const actual1 = r8?.orbit?.actual ?? ['—', '—'];
  const target1 = r8?.orbit?.target ?? ['—', '—'];
  svg.appendChild(el('text', { x: 196, y: 68, fill: '#aeb8b1', 'font-size': 11.5 }, `Órbita k mod 8 = ${kMod8} · (2 + √2)^k mod N`));
  svg.appendChild(el('rect', { x: 196, y: 80, width: 236, height: 112, rx: 8, fill: '#0c0f10', stroke: '#252b2c' }));
  svg.appendChild(el('text', { x: 208, y: 102, fill: '#94a3b8', 'font-size': 11, 'font-family': 'monospace' },
    `Medido: (${shortNumStr(actual1[0])}, ${shortNumStr(actual1[1])})`));
  svg.appendChild(el('text', { x: 208, y: 122, fill: '#94a3b8', 'font-size': 11, 'font-family': 'monospace' },
    `Alvo:   (${shortNumStr(target1[0])}, ${shortNumStr(target1[1])})`));
  svg.appendChild(el('text', { x: 208, y: 146, fill: r8Color, 'font-size': 12, 'font-weight': 700, 'font-family': 'monospace' },
    `Resíduo: (${shortNumStr(res1[0])}, ${shortNumStr(res1[1])})`));
  svg.appendChild(el('text', { x: 208, y: 174, fill: r8Fail && r8?.factor ? '#b8f26a' : '#cbd5e1', 'font-size': 11 },
    r8Fail
      ? (r8?.factor ? `MDC extraiu fator: ${shortNumStr(r8.factor, 18)}` : 'Composto comprovado na 1ª camada')
      : 'Ressonância perfeita → segue p/ camada 2'));

  // ---- PAINEL DIREITO: ANEL ORTOGONAL R_D OU ANEL POLINOMIAL Φ_r ----
  svg.appendChild(el('rect', { x: 464, y: 10, width: 446, height: 200, rx: 10, fill: '#111516', stroke: '#2c3334' }));

  const hasPolyRing = result?.r && result.r !== 8 && ['congruencias_ciclotomicas', 'congruencias_reciprocas', 'congruencias_aks', 'congruencias_aks_simetricas', 'defeito_polinomial'].includes(result.reason);
  const rdFail = rd?.status === 'composite';
  const panel2Title = hasPolyRing
    ? `Anel 2 · ${result.reason === 'congruencias_ciclotomicas' ? `Ciclotômico Φ_${result.r}` : `Anel r = ${result.r}`}`
    : (rd?.d ? `Anel 2 · Órbita Ortogonal R_D (D = ${rd.d})` : 'Anel 2 · Órbita Ortogonal R_D');

  const p2Color = (rdFail || result?.status === 'composite') ? '#f5b963' : '#7dd3fc';
  const p2Badge = r8Fail
    ? 'DISPENSADO'
    : (rdFail ? 'CARMICHAEL CAPTURADO' : (hasPolyRing ? `${result.bases} BASES` : 'RESSONÂNCIA'));
  const p2BadgeBg = r8Fail ? '#1c2021' : (rdFail ? '#241e14' : '#12222c');
  const p2BadgeStroke = r8Fail ? '#323839' : (rdFail ? '#6e5225' : '#2b5876');

  svg.appendChild(el('text', { x: 480, y: 32, fill: '#e5ece6', 'font-size': 13, 'font-weight': 700 }, panel2Title));
  svg.appendChild(el('rect', { x: 744, y: 17, width: 154, height: 22, rx: 6, fill: p2BadgeBg, stroke: p2BadgeStroke }));
  svg.appendChild(el('text', { x: 821, y: 32, 'text-anchor': 'middle', fill: r8Fail ? '#8e9892' : p2Color, 'font-size': 10.5, 'font-weight': 700, 'font-family': 'monospace' }, p2Badge));

  const cx2 = 562, cy2 = 122, rad2 = 62;
  const ringOrderDraw = hasPolyRing ? Math.min(result.r, 16) : 12;
  svg.appendChild(el('circle', { cx: cx2, cy: cy2, r: rad2, fill: 'none', stroke: r8Fail ? '#24292a' : '#2d3b42', 'stroke-width': 2 }));
  for (let i = 0; i < ringOrderDraw; i++) {
    const ang = -Math.PI / 2 + (i * 2 * Math.PI) / ringOrderDraw;
    const nx = cx2 + rad2 * Math.cos(ang);
    const ny = cy2 + rad2 * Math.sin(ang);
    const hit = !r8Fail && (i === 0 || (hasPolyRing && result?.cell === i) || (!hasPolyRing && i === Math.floor(ringOrderDraw / 2)));
    svg.appendChild(el('circle', {
      cx: nx.toFixed(1), cy: ny.toFixed(1), r: hit ? 8 : 5,
      fill: r8Fail ? '#252a2b' : (hit ? p2Color : '#1b262c'),
      stroke: r8Fail ? '#343b3c' : p2Color, 'stroke-width': hit ? 1.5 : 0.8,
    }));
  }
  svg.appendChild(el('circle', { cx: cx2, cy: cy2, r: 22, fill: '#171c1d', stroke: r8Fail ? '#303637' : p2Color, 'stroke-width': 1.4 }));
  svg.appendChild(el('text', { x: cx2, y: cy2 + 4, 'text-anchor': 'middle', fill: r8Fail ? '#7b847e' : p2Color, 'font-size': 10, 'font-weight': 700, 'font-family': 'monospace' },
    hasPolyRing ? `Φ(${result.r})` : (rd?.d ? `D=${rd.d}` : 'R_D')));

  svg.appendChild(el('rect', { x: 642, y: 80, width: 256, height: 112, rx: 8, fill: '#0c0f10', stroke: '#252b2c' }));
  if (r8Fail) {
    svg.appendChild(el('text', { x: 642, y: 68, fill: '#8f9993', 'font-size': 11.5 }, 'Decisão encerrada ainda no anel r = 8'));
    svg.appendChild(el('text', { x: 654, y: 118, fill: '#94a3b8', 'font-size': 11.5 }, 'O primeiro anel já provou a'));
    svg.appendChild(el('text', { x: 654, y: 138, fill: '#94a3b8', 'font-size': 11.5 }, 'composição sem precisar abrir R_D.'));
  } else if (hasPolyRing) {
    svg.appendChild(el('text', { x: 642, y: 68, fill: '#aeb8b1', 'font-size': 11.5 },
      `Grau ${result.ringDegree ?? result.r} · ${result.workers > 1 ? `${result.workers} Workers` : 'Anel Mínimo'}`));
    svg.appendChild(el('text', { x: 654, y: 104, fill: '#7dd3fc', 'font-size': 11.5, 'font-family': 'monospace' },
      `Módulo: r=${result.r}${result.order ? ` · ord=${result.order}` : ''}`));
    svg.appendChild(el('text', { x: 654, y: 126, fill: '#cbd5e1', 'font-size': 11.5, 'font-family': 'monospace' },
      `Bases: ${result.bases}${result.covered ? ` (cobriu ${result.covered})` : ''}`));
    svg.appendChild(el('text', { x: 654, y: 152, fill: result.status === 'prime' ? '#b8f26a' : '#f5b963', 'font-size': 11.5, 'font-weight': 700 },
      result.status === 'prime'
        ? 'Prova determinística incondicional!'
        : `Defeito na célula ${result.cell ?? 0}`));
    if (result.factor) {
      svg.appendChild(el('text', { x: 654, y: 174, fill: '#b8f26a', 'font-size': 11, 'font-family': 'monospace' },
        `Fator extraído: ${shortNumStr(result.factor, 18)}`));
    }
  } else if (rd) {
    const resD = rd.residual ?? ['0', '0'];
    const kindNote = rd.kind === 'square'
      ? `Quadrado perfeito √N = ${shortNumStr(rd.factor, 14)}`
      : (rd.d ? `X² − X + ${rd.q} · Jacobi (D/N) = −1` : 'Anel ortogonal verificado');
    svg.appendChild(el('text', { x: 642, y: 68, fill: '#aeb8b1', 'font-size': 11.5 }, kindNote));
    svg.appendChild(el('text', { x: 654, y: 104, fill: '#94a3b8', 'font-size': 11, 'font-family': 'monospace' },
      `Frobenius: X^N ≡ 1 − X (mod N)`));
    svg.appendChild(el('text', { x: 654, y: 128, fill: rdFail ? '#f5b963' : '#b8f26a', 'font-size': 12, 'font-weight': 700, 'font-family': 'monospace' },
      `Resíduo R_D: (${shortNumStr(resD[0])}, ${shortNumStr(resD[1])})`));
    svg.appendChild(el('text', { x: 654, y: 154, fill: rdFail ? (rd.factor ? '#b8f26a' : '#f5b963') : '#cbd5e1', 'font-size': 11 },
      rdFail
        ? (rd.factor ? `MDC revelou fator: ${shortNumStr(rd.factor, 16)}` : 'Pegou caso que enganou r = 8!')
        : 'Dupla ressonância → validado na prova'));
    if (result?.status === 'prime' && result?.reason === 'mr64') {
      svg.appendChild(el('text', { x: 654, y: 175, fill: '#84cc16', 'font-size': 10.5 }, 'Confirmado 100% (12 bases < 2⁶⁴)'));
    }
  }
}
