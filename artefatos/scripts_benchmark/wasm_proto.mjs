/**
 * Gerador zero-dependência em tempo de execução do kernel WebAssembly + SIMD (v128) para o SIQS.
 * Executa em código de máquina nativo (JIT AVX2/NEON):
 *   1. Atualização das raízes modulares via código de Gray (sem divisões)
 *   2. Limpeza memory.fill + peneira desenrolada 4x em cache L1/L2
 *   3. Varredura SIMD de 16 células por instrução (v128.load + i8x16.bitmask + i32.ctz)
 *   4. Filtragem exata idx % P[i] das raízes que dividem g(x), devolvendo apenas os índices primos exatos!
 */

function uleb(val) {
  const out = [];
  let v = val >>> 0;
  do {
    let b = v & 0x7f;
    v >>>= 7;
    if (v !== 0) b |= 0x80;
    out.push(b);
  } while (v !== 0);
  return out;
}

function sleb(val) {
  const out = [];
  let v = val | 0;
  let more = true;
  while (more) {
    let b = v & 0x7f;
    v >>= 7;
    if ((v === 0 && (b & 0x40) === 0) || (v === -1 && (b & 0x40) !== 0)) {
      more = false;
    } else {
      b |= 0x80;
    }
    out.push(b);
  }
  return out;
}

function section(id, bytes) {
  return [id, ...uleb(bytes.length), ...bytes];
}

function strBytes(s) {
  const b = [...new TextEncoder().encode(s)];
  return [...uleb(b.length), ...b];
}

const I32 = 0x7f;
const V128 = 0x7b;

/**
 * Memory layout (bytes), configurable via pointers passed to `stepPoly`:
 *   sievePtr   : Uint8Array[len]          (16-byte aligned!)
 *   P_Ptr      : Int32Array[sieveEnd]
 *   LOG_Ptr    : Uint8Array[sieveEnd]
 *   inA_Ptr    : Uint8Array[sieveEnd]
 *   soln1_Ptr  : Int32Array[sieveEnd]
 *   soln2_Ptr  : Int32Array[sieveEnd]
 *   bainvRowPtr: Int32Array[sieveEnd]     (pointer to row (ell+1)*sieveEnd, or 0 when nu == 0)
 *   outPtr     : Int32Array[maxOutWords]  -> stream of [idx, divCount, primeIdx_0, ..., primeIdx_{k-1}]
 *
 * Signature of exported function `stepPoly`:
 *   (len, sieveEnd, biasByte, modeGray, sievePtr, pPtr, logPtr, inAPtr, s1Ptr, s2Ptr, bainvRowPtr, outPtr, maxOutWords) -> outWordsUsed (i32)
 *   where modeGray: 0 = no gray update (nu == 0), 1 = neg (+d mod p), 2 = pos (-d mod p)
 */
function buildSiqsWasmBytes() {
  // Type 0: (13 x i32) -> (1 x i32)
  const params13 = new Array(13).fill(I32);
  const typeSec = section(1, [
    1, // 1 func type
    0x60, ...uleb(params13.length), ...params13, 1, I32,
  ]);

  // Import section: import memory ("env", "mem") min 16 pages (1 MB)
  const importSec = section(2, [
    1,
    ...strBytes('env'),
    ...strBytes('mem'),
    0x02, 0x00, ...uleb(16),
  ]);

  const funcSec = section(3, [1, 0]);

  const exportSec = section(7, [
    1,
    ...strBytes('stepPoly'),
    0x00, 0x00,
  ]);

  // Locals inside stepPoly:
  // Params 0..12:
  //  0: len, 1: sieveEnd, 2: biasByte, 3: modeGray,
  //  4: sievePtr, 5: pPtr, 6: logPtr, 7: inAPtr,
  //  8: s1Ptr, 9: s2Ptr, 10: bainvRowPtr, 11: outPtr, 12: maxOutWords
  // Extra locals (13..28, all i32):
  //  13: i
  //  14: p
  //  15: d
  //  16: s1
  //  17: s2
  //  18: logp
  //  19: p4
  //  20: stop
  //  21: off4
  //  22: mask
  //  23: idx
  //  24: outPos (in words)
  //  25: countSlot (word index in outPtr)
  //  26: divCount
  //  27: rem
  //  28: ptrTmp

  const L = {
    len: 0, sieveEnd: 1, biasByte: 2, modeGray: 3,
    sievePtr: 4, pPtr: 5, logPtr: 6, inAPtr: 7,
    s1Ptr: 8, s2Ptr: 9, bainvRowPtr: 10, outPtr: 11, maxOutWords: 12,
    i: 13, p: 14, d: 15, s1: 16, s2: 17, logp: 18, p4: 19, stop: 20,
    off4: 21, mask: 22, idx: 23, outPos: 24, countSlot: 25, divCount: 26, rem: 27, ptrTmp: 28,
  };

  const get = id => [0x20, ...uleb(id)];
  const set = id => [0x21, ...uleb(id)];
  const tee = id => [0x22, ...uleb(id)];
  const c32 = n => [0x41, ...sleb(n)];
  const i32Load = (align = 2, offset = 0) => [0x28, align, ...uleb(offset)];
  const i32Load8u = (offset = 0) => [0x2d, 0, ...uleb(offset)];
  const i32Store = (align = 2, offset = 0) => [0x36, align, ...uleb(offset)];
  const i32Store8 = (offset = 0) => [0x3a, 0, ...uleb(offset)];
  const ADD = 0x6a, SUB = 0x6b, MUL = 0x6c, REMU = 0x70, AND = 0x71, SHL = 0x74, SHRU = 0x76;
  const EQZ = 0x45, EQ = 0x46, NE = 0x47, LTS = 0x48, LTU = 0x49, GES = 0x4e, GEU = 0x4f;
  const CTZ = 0x68;

  // Helper: sieve[sievePtr + addrLocal] += logp
  const bumpSieve = (addrExpr) => [
    ...get(L.sievePtr), ...addrExpr, ADD, ...tee(L.ptrTmp),
    ...get(L.ptrTmp), ...i32Load8u(0), ...get(L.logp), ADD, ...i32Store8(0),
  ];

  const body = [
    // 1. Gray-code root update when modeGray != 0
    ...get(L.modeGray),
    0x04, 0x40, // if (modeGray != 0)
      ...c32(2), ...set(L.i),
      0x02, 0x40, // block $breakGray
        0x03, 0x40, // loop $loopGray
          ...get(L.i), ...get(L.sieveEnd), GEU, 0x0d, 1, // br_if $breakGray
          // if (!inA[i])
          ...get(L.inAPtr), ...get(L.i), ADD, ...i32Load8u(0), EQZ,
          0x04, 0x40,
            ...get(L.i), ...c32(2), SHL, ...set(L.off4),
            ...get(L.pPtr), ...get(L.off4), ADD, ...i32Load(), ...set(L.p),
            ...get(L.bainvRowPtr), ...get(L.off4), ADD, ...i32Load(), ...set(L.d),
            ...get(L.s1Ptr), ...get(L.off4), ADD, ...i32Load(), ...set(L.s1),
            ...get(L.s2Ptr), ...get(L.off4), ADD, ...i32Load(), ...set(L.s2),
            ...get(L.modeGray), ...c32(1), EQ,
            0x04, 0x40, // modeGray == 1 (neg: +d mod p)
              ...get(L.s1), ...get(L.d), ADD, ...tee(L.s1), ...get(L.p), GES,
              0x04, 0x40, ...get(L.s1), ...get(L.p), SUB, ...set(L.s1), 0x0b,
              ...get(L.s2), ...get(L.d), ADD, ...tee(L.s2), ...get(L.p), GES,
              0x04, 0x40, ...get(L.s2), ...get(L.p), SUB, ...set(L.s2), 0x0b,
            0x05, // else (pos: -d mod p)
              ...get(L.s1), ...get(L.d), SUB, ...tee(L.s1), ...c32(0), LTS,
              0x04, 0x40, ...get(L.s1), ...get(L.p), ADD, ...set(L.s1), 0x0b,
              ...get(L.s2), ...get(L.d), SUB, ...tee(L.s2), ...c32(0), LTS,
              0x04, 0x40, ...get(L.s2), ...get(L.p), ADD, ...set(L.s2), 0x0b,
            0x0b,
            ...get(L.s1Ptr), ...get(L.off4), ADD, ...get(L.s1), ...i32Store(),
            ...get(L.s2Ptr), ...get(L.off4), ADD, ...get(L.s2), ...i32Store(),
          0x0b,
          ...get(L.i), ...c32(1), ADD, ...set(L.i),
          0x0c, 0, // br $loopGray
        0x0b,
      0x0b,
    0x0b,

    // 2. memory.fill(sievePtr, biasByte, len)
    ...get(L.sievePtr), ...get(L.biasByte), ...get(L.len), 0xfc, ...uleb(11), 0x00,

    // 3. Sieve loop: for (i = 9; i < sieveEnd; i++)
    ...c32(9), ...set(L.i),
    0x02, 0x40, // block $breakSieve
      0x03, 0x40, // loop $loopSieve
        ...get(L.i), ...get(L.sieveEnd), GEU, 0x0d, 1,
        ...get(L.inAPtr), ...get(L.i), ADD, ...i32Load8u(0), EQZ,
        0x04, 0x40,
          ...get(L.i), ...c32(2), SHL, ...set(L.off4),
          ...get(L.pPtr), ...get(L.off4), ADD, ...i32Load(), ...tee(L.p),
          ...c32(2), SHL, ...tee(L.p4),
          ...get(L.len), ...get(L.p4), SUB, ...set(L.stop), // wait: stack had p4 from tee! Let's drop or not tee:
        0x0b,
        0x0b,
      0x0b,
  ];
  return body;
}
