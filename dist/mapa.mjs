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
