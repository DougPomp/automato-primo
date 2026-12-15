const fmt = new Intl.NumberFormat('pt-BR');
const big = (1n << 4096n) - 1n;
console.log('Formatted 4096-bit length:', fmt.format(big).length);

const r = 311, n = 65537n;
const coef = Array.from({ length: r }, (_, i) => BigInt((i * 12345) % 65537));
const width = (BigInt(r) * (n - 1n) ** 2n).toString(16).length;

function squareHex(coef, n, width) {
  const r = coef.length;
  const digits = new Array(r);
  for (let j = 0; j < r; j++) digits[r - j - 1] = coef[j].toString(16).padStart(width, '0');
  const packed = BigInt('0x' + digits.join(''));
  const span = r * width;
  const product = (packed * packed).toString(16).padStart(2 * span, '0');
  const result = new Array(r);
  for (let j = 0, end = 2 * span; j < r; j++, end -= width) {
    const low = BigInt('0x' + product.slice(end - width, end));
    const high = BigInt('0x' + product.slice(end - span - width, end - span));
    result[j] = (low + high) % n;
  }
  return result;
}

function squareNaive(coef, n) {
  const r = coef.length;
  const out = new Array(r).fill(0n);
  for (let i = 0; i < r; i++) {
    const ci = coef[i];
    for (let j = 0; j < r; j++) {
      out[(i + j) % r] += ci * coef[j];
    }
  }
  for (let i = 0; i < r; i++) out[i] %= n;
  return out;
}

// Also test symmetric naive squaring + Float64/Int when r*(n-1)^2 < 2^53!
function squareNumberWhenSafe(coef, n) {
  const r = coef.length;
  const nn = Number(n);
  const c = coef.map(Number);
  const out = new Float64Array(r);
  for (let i = 0; i < r; i++) {
    const ci = c[i];
    if (ci === 0) continue;
    out[(2 * i) % r] += ci * ci;
    const twoCi = 2 * ci;
    for (let j = i + 1; j < r; j++) {
      out[(i + j) % r] += twoCi * c[j];
    }
  }
  const res = new Array(r);
  for (let i = 0; i < r; i++) res[i] = BigInt(out[i] % nn);
  return res;
}

let t0 = performance.now();
let a1;
for (let k = 0; k < 500; k++) a1 = squareHex(coef, n, width);
console.log('squareHex 500x (r=311, 17-bit N):', (performance.now() - t0).toFixed(1), 'ms');

t0 = performance.now();
let a2;
for (let k = 0; k < 500; k++) a2 = squareNaive(coef, n);
console.log('squareNaive 500x (r=311, 17-bit N):', (performance.now() - t0).toFixed(1), 'ms');

t0 = performance.now();
let a3;
for (let k = 0; k < 500; k++) a3 = squareNumberWhenSafe(coef, n);
console.log('squareNumberWhenSafe 500x (r=311, 17-bit N):', (performance.now() - t0).toFixed(1), 'ms');

console.log('Results identical:', JSON.stringify(a1.map(String)) === JSON.stringify(a2.map(String)) && JSON.stringify(a1.map(String)) === JSON.stringify(a3.map(String)));

// Now test larger r=1609, 40-bit N (663805468801n)
const rBig = 1609, nBig = 663805468801n;
const coefBig = Array.from({ length: rBig }, (_, i) => (BigInt(i) * 98765432101n) % nBig);
const wBig = (BigInt(rBig) * (nBig - 1n) ** 2n).toString(16).length;

t0 = performance.now();
for (let k = 0; k < 20; k++) squareHex(coefBig, nBig, wBig);
console.log('squareHex 20x (r=1609, 40-bit N):', (performance.now() - t0).toFixed(1), 'ms');

t0 = performance.now();
for (let k = 0; k < 20; k++) squareNaive(coefBig, nBig);
console.log('squareNaive 20x (r=1609, 40-bit N):', (performance.now() - t0).toFixed(1), 'ms');
