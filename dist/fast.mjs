const BASES_64 = [2n, 3n, 5n, 7n, 11n, 13n, 17n, 19n, 23n, 29n, 31n, 37n];
const LIMIT_64 = 1n << 64n;
const RANDOM_ROUNDS = 32;
const MERSENNE_LIMIT = 1n << 4096n;

// Uniform over [2, n-2]. Mask surplus bits then reject the incomplete interval.
function randomBase(n, bitCount) {
  const bytes = new Uint8Array(Math.ceil(bitCount / 8));
  const topMask = 255 >>> (bytes.length * 8 - bitCount);
  while (true) {
    for (let offset = 0; offset < bytes.length; offset += 65536) {
      crypto.getRandomValues(bytes.subarray(offset, offset + 65536));
    }
    bytes[0] &= topMask;
    const hex = Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('');
    const candidate = BigInt('0x' + hex) + 2n;
    if (candidate <= n - 2n) return candidate;
  }
}

function passesRound(n, base, oddBits, twos, onBit) {
  let value = 1n;
  for (let i = 0; i < oddBits.length; i++) {
    value = value * value % n;
    if (oddBits[i] === '1') value = value * base % n;
    if ((i & 63) === 63) onBit(i + 1);
  }
  if (value === 1n || value === n - 1n) return true;
  for (let i = 1; i < twos; i++) {
    value = value * value % n;
    if (value === n - 1n) return true;
    if (value === 1n) return false;
    if ((i & 63) === 63) onBit(oddBits.length + i);
  }
  return false;
}

// The shortcut is bounded only to keep the default fast for very large inputs.
function lucasLehmer(n, progress) {
  const p = n.toString(2).length;
  for (let k = 2; k * k <= p; k++) {
    if (p % k === 0) {
      const factor = String((1n << BigInt(k)) - 1n);
      return { status: 'composite', reason: 'lucas_lehmer', bases: 0, factor,
        details: `O expoente ${p} é divisível por ${k}, então 2^${k} − 1 divide N.` };
    }
  }
  let value = 4n;
  const total = p - 2;
  for (let i = 0; i < total; i++) {
    if ((i & 15) === 0) progress({ stage: 'Lucas–Lehmer · iterações concluídas', done: i, total });
    value = (value * value - 2n) % n;
  }
  const prime = value === 0n;
  return { status: prime ? 'prime' : 'composite', reason: 'lucas_lehmer', bases: 0,
    details: `N = 2^${p} − 1. O resíduo final de Lucas–Lehmer é ${prime ? 'zero e prova a primalidade' : 'diferente de zero e prova que N é composto'}.` };
}

function coerceInteger(n) {
  if (typeof n === 'bigint') return n;
  if (typeof n === 'number' && Number.isSafeInteger(n)) return BigInt(n);
  if (typeof n === 'string' && /^[+-]?\d+$/.test(n.trim())) return BigInt(n.trim());
  throw new TypeError('Informe N como BigInt, inteiro seguro ou string decimal inteira.');
}

export function fastDecide(nInput, progress = () => {}) {
  const n = coerceInteger(nInput);
  if (n < 2n) return { status: 'outside', reason: 'menor_que_dois', bases: 0,
    details: 'A primalidade está definida para inteiros a partir de 2.' };
  for (const p of BASES_64) {
    if (n === p) return { status: 'prime', reason: 'fast_small', bases: 0,
      details: `${p} pertence à lista dos primeiros primos.` };
    if (n % p === 0n) return { status: 'composite', reason: 'fast_small', bases: 0, factor: String(p),
      details: `O número é divisível por ${p}.` };
  }
  const exact = n < LIMIT_64;
  if (!exact && (n & (n + 1n)) === 0n) {
    if (n < MERSENNE_LIMIT) return lucasLehmer(n, progress);
    const p = n.toString(2).length;
    return {
      status: 'outside',
      reason: 'use_special_wasm',
      bases: 0,
      details: `Mersenne N = 2^${p} − 1 (${p.toLocaleString('pt-BR')} bits) acima do limite JS de Lucas–Lehmer (4.096 bits). Selecione o método "Formas Especiais (Rust Wasm)" para certificar deterministicamente em alta velocidade.`,
    };
  }

  // n-1 = 2^twos * odd. Keep odd's bits for use in every modular power.
  const bits = (n - 1n).toString(2);
  const oddBits = bits.slice(0, bits.lastIndexOf('1') + 1);
  const twos = bits.length - oddBits.length;
  const rounds = exact ? BASES_64.length : RANDOM_ROUNDS;
  const reason = exact ? 'mr64' : 'mr32';
  const stage = 'Miller–Rabin · bases concluídas';
  for (let i = 0; i < rounds; i++) {
    progress({ stage, done: i, total: rounds });
    const base = exact ? BASES_64[i] : randomBase(n, bits.length);
    const showBits = done => {
      if (bits.length >= 1024) progress({
        stage: `Miller–Rabin · base ${i + 1} de ${rounds} · etapas concluídas`,
        done, total: bits.length - 1,
      });
    };
    if (!passesRound(n, base, oddBits, twos, showBits)) {
      return { status: 'composite', reason, bases: i + 1,
        details: `A base da rodada ${i + 1} de Miller–Rabin demonstrou que N é composto.` };
    }
  }
  // Sorenson & Webster, Math. Comp. 86 (2017), DOI: 10.1090/mcom/3134.
  if (exact) return { status: 'prime', reason, bases: rounds,
    details: 'N passou nas 12 bases de Miller–Rabin. Para N menor que 2⁶⁴, o resultado é exato.' };
  return { status: 'probable', reason, bases: rounds,
    details: 'N passou em 32 rodadas independentes de Miller–Rabin. Para um composto fixo, a chance de passar em todas é no máximo 2⁻⁶⁴. A primalidade segue sem prova.' };
}

function sievePrimesUpTo(limit) {
  if (limit < 2) return [];
  const comp = new Uint8Array(limit + 1);
  const primes = [2];
  for (let i = 3; i <= limit; i += 2) {
    if (!comp[i]) {
      primes.push(i);
      if (i * i <= limit) {
        for (let j = i * i; j <= limit; j += 2 * i) comp[j] = 1;
      }
    }
  }
  return primes;
}

/**
 * Prova determinística polinomial de Miller–Bach sob a Hipótese de Riemann Generalizada (GRH).
 * Pelo teorema de Miller (1976) e limite explícito de Bach (1990), sob GRH para funções L de
 * Dirichlet, o menor testemunho forte fora do subgrupo de Monier–Rabin é primo e <= 2(ln N)².
 */
export function grhDecide(nInput, progress = () => {}) {
  const n = coerceInteger(nInput);
  if (n < 2n) return { status: 'outside', reason: 'menor_que_dois', bases: 0,
    details: 'A primalidade está definida para inteiros a partir de 2.' };
  for (const p of BASES_64) {
    if (n === p) return { status: 'prime', reason: 'fast_small', bases: 0,
      details: `${p} pertence à lista dos primeiros primos.` };
    if (n % p === 0n) return { status: 'composite', reason: 'fast_small', bases: 0, factor: String(p),
      details: `O número é divisível por ${p}.` };
  }
  if (n < LIMIT_64) return fastDecide(n, progress);
  if ((n & (n + 1n)) === 0n) {
    if (n < MERSENNE_LIMIT) return lucasLehmer(n, progress);
    const p = n.toString(2).length;
    return {
      status: 'outside',
      reason: 'use_special_wasm',
      bases: 0,
      details: `Mersenne N = 2^${p} − 1 (${p.toLocaleString('pt-BR')} bits) acima do limite JS de Lucas–Lehmer (4.096 bits). Selecione o método "Formas Especiais (Rust Wasm)" para certificar deterministicamente em alta velocidade.`,
    };
  }

  const bits = n.toString(2).length;
  const lnUpper = bits * Math.LN2;
  const bound = Math.ceil(2 * lnUpper * lnUpper);
  const primes = sievePrimesUpTo(bound);

  const nm1Bits = (n - 1n).toString(2);
  const oddBits = nm1Bits.slice(0, nm1Bits.lastIndexOf('1') + 1);
  const twos = nm1Bits.length - oddBits.length;
  const total = primes.length;

  for (let i = 0; i < total; i++) {
    const p = BigInt(primes[i]);
    if (p >= n - 1n) break;
    if ((i & 31) === 0) {
      progress({ stage: 'Miller–Bach (GRH) · bases primas verificadas', done: i, total });
    }
    const d = (n % p === 0n) ? p : 1n;
    if (d > 1n && d < n) {
      return { status: 'composite', reason: 'grh_divisor', bases: i + 1, factor: String(p),
        details: `O primo ${p} ≤ 2(ln N)² divide N exatamente.` };
    }
    if (!passesRound(n, p, oddBits, twos, () => {})) {
      return { status: 'composite', reason: 'grh_witness', bases: i + 1,
        details: `A base prima ${p} ≤ 2(ln N)² provou deterministicamente que N é composto.` };
    }
  }
  return {
    status: 'prime',
    reason: 'miller_bach_grh',
    bases: total,
    bound,
    details: `Primo certificado em tempo polinomial (Miller–Bach sob GRH): passou em todas as ${total} bases primas até 2(ln N)² ≤ ${bound.toLocaleString('pt-BR')}, sem sorteio aleatório.`,
  };
}
