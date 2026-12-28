/**
 * Kernel WebAssembly 64-bit + SIMD 128-bit + Peneira em Bandas Zero-Branch com Guard Zone.
 * Acelera todo o núcleo quente do SIQS dentro de memória linear contígua:
 *   1. initPoly: redução modular de 384 bits em i64 + inverso modular + sentinela de Guard Zone para inA
 *   2. stepPoly: atualização de raízes via código de Gray + memory.fill +
 *      6 Bandas Zero-Branch (~91% dos primos sem loops nem saltos condicionais!) +
 *      varredura SIMD de 16 células por instrução (v128.load + i8x16.bitmask + i32.ctz) + filtro sem IDIV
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
const I64 = 0x7e;
export const LIMBS_PER_NUM = 12; // 384 bits unsigned (cobre N até ~800 bits)
export const WASM_SIEVE_START_IDX = 9;

function buildSiqsWasmBinary() {
  const paramsInit = new Array(10).fill(I32);
  const paramsStep = new Array(14).fill(I32);

  const typeSec = section(1, [
    2,
    0x60, ...uleb(paramsInit.length), ...paramsInit, 0,
    0x60, ...uleb(paramsStep.length), ...paramsStep, 1, I32,
  ]);

  const importSec = section(2, [
    1,
    ...strBytes('env'),
    ...strBytes('mem'),
    0x02, 0x00, ...uleb(16),
  ]);

  const funcSec = section(3, [2, 0, 1]);

  const exportSec = section(7, [
    2,
    ...strBytes('initPoly'), 0x00, 0x00,
    ...strBytes('stepPoly'), 0x00, 0x01,
  ]);

  const get = id => [0x20, ...uleb(id)];
  const set = id => [0x21, ...uleb(id)];
  const tee = id => [0x22, ...uleb(id)];
  const c32 = n => [0x41, ...sleb(n)];
  const c64 = n => [0x42, ...sleb(n)];
  const i32Load = (off = 0) => [0x28, 2, ...uleb(off)];
  const i32Load8u = () => [0x2d, 0, 0];
  const i64Load32u = () => [0x35, 2, 0];
  const i32Store = () => [0x36, 2, 0];
  const i32Store8 = () => [0x3a, 0, 0];
  const v128Load = () => [0xfd, ...uleb(0), 4, 0];
  const i8x16Bitmask = () => [0xfd, ...uleb(100)];

  const ADD = 0x6a, SUB = 0x6b, MUL = 0x6c, DIVS = 0x6d, REMU = 0x70, AND = 0x71, SHL = 0x74, SHRU = 0x76;
  const EQZ = 0x45, EQ = 0x46, LTS = 0x48, LTU = 0x49, GES = 0x4e, GEU = 0x4f;
  const CTZ = 0x68;

  const I64_EQZ = 0x50, I64_ADD = 0x7c, I64_SUB = 0x7d, I64_MUL = 0x7e, I64_REMU = 0x82, I64_OR = 0x84, I64_SHL = 0x86;
  const I32_WRAP_I64 = 0xa7, I64_EXT_U = 0xad;

  // ==================== Function 0: initPoly ====================
  const L0 = {
    sieveEnd: 0, s: 1, M: 2, limbsPtr: 3, pPtr: 4,
    rPtr: 5, inAPtr: 6, s1Ptr: 7, s2Ptr: 8, bainvBasePtr: 9,
    i: 10, p: 11, off4: 12, u: 13, v: 14, x: 15, y: 16, q: 17, tmp: 18, j: 19, k: 20,
    p64: 21, rem64: 22, inv64: 23, m64: 24, r64: 25,
  };

  const remLimbs384 = addrExpr => [
    ...addrExpr, ...set(L0.tmp),
    ...c64(0), ...set(L0.rem64),
    ...c32(LIMBS_PER_NUM - 1), ...set(L0.k),
    0x02, 0x40,
      0x03, 0x40,
        ...get(L0.k), ...c32(0), LTS, 0x0d, 1,
        ...get(L0.rem64), ...c64(32), I64_SHL,
        ...get(L0.tmp), ...get(L0.k), ...c32(2), SHL, ADD, ...i64Load32u(),
        I64_OR, ...tee(L0.rem64),
        I64_EQZ, EQZ,
        0x04, 0x40,
          ...get(L0.rem64), ...get(L0.p64), I64_REMU, ...set(L0.rem64),
        0x0b,
        ...get(L0.k), ...c32(1), SUB, ...set(L0.k),
        0x0c, 0,
      0x0b,
    0x0b,
  ];

  const initInstructions = [
    ...get(L0.M), I64_EXT_U, ...set(L0.m64),
    ...c32(2), ...set(L0.i),
    0x02, 0x40,
      0x03, 0x40,
        ...get(L0.i), ...get(L0.sieveEnd), GEU, 0x0d, 1,
        ...get(L0.i), ...c32(2), SHL, ...set(L0.off4),
        ...get(L0.inAPtr), ...get(L0.i), ADD, ...i32Load8u(), EQZ,
        0x04, 0x40,
          ...get(L0.pPtr), ...get(L0.off4), ADD, ...i32Load(), ...tee(L0.p), I64_EXT_U, ...set(L0.p64),

          ...remLimbs384(get(L0.limbsPtr)),
          ...get(L0.p), ...set(L0.u),
          ...get(L0.rem64), I32_WRAP_I64, ...set(L0.v),
          ...c32(0), ...set(L0.x),
          ...c32(1), ...set(L0.y),
          0x02, 0x40,
            0x03, 0x40,
              ...get(L0.v), EQZ, 0x0d, 1,
              ...get(L0.u), ...get(L0.v), DIVS, ...set(L0.q),
              ...get(L0.u), ...get(L0.q), ...get(L0.v), MUL, SUB, ...set(L0.tmp),
              ...get(L0.v), ...set(L0.u),
              ...get(L0.tmp), ...set(L0.v),
              ...get(L0.x), ...get(L0.q), ...get(L0.y), MUL, SUB, ...set(L0.tmp),
              ...get(L0.y), ...set(L0.x),
              ...get(L0.tmp), ...set(L0.y),
              0x0c, 0,
            0x0b,
          0x0b,
          ...get(L0.x), ...c32(0), LTS,
          0x04, 0x40,
            ...get(L0.x), ...get(L0.p), ADD, ...set(L0.x),
          0x0b,
          ...get(L0.x), I64_EXT_U, ...set(L0.inv64),

          ...remLimbs384([...get(L0.limbsPtr), ...c32(LIMBS_PER_NUM * 4), ADD]),
          ...get(L0.rPtr), ...get(L0.off4), ADD, ...i32Load(), I64_EXT_U, ...set(L0.r64),

          ...get(L0.s1Ptr), ...get(L0.off4), ADD,
          ...get(L0.p64), ...get(L0.r64), I64_ADD, ...get(L0.rem64), I64_SUB, ...get(L0.p64), I64_REMU,
          ...get(L0.inv64), I64_MUL, ...get(L0.m64), I64_ADD, ...get(L0.p64), I64_REMU, I32_WRAP_I64,
          ...i32Store(),

          ...get(L0.s2Ptr), ...get(L0.off4), ADD,
          ...get(L0.p64), ...get(L0.p64), I64_ADD, ...get(L0.r64), I64_SUB, ...get(L0.rem64), I64_SUB, ...get(L0.p64), I64_REMU,
          ...get(L0.inv64), I64_MUL, ...get(L0.m64), I64_ADD, ...get(L0.p64), I64_REMU, I32_WRAP_I64,
          ...i32Store(),

          ...c32(1), ...set(L0.j),
          0x02, 0x40,
            0x03, 0x40,
              ...get(L0.j), ...get(L0.s), GEU, 0x0d, 1,
              ...remLimbs384([...get(L0.limbsPtr), ...get(L0.j), ...c32(1), ADD, ...c32(LIMBS_PER_NUM * 4), MUL, ADD]),
              ...get(L0.bainvBasePtr),
              ...get(L0.j), ...get(L0.sieveEnd), MUL, ...get(L0.i), ADD, ...c32(2), SHL, ADD,
              ...get(L0.rem64), ...get(L0.inv64), I64_MUL, ...get(L0.p64), I64_REMU, I32_WRAP_I64,
              ...i32Store(),
              ...get(L0.j), ...c32(1), ADD, ...set(L0.j),
              0x0c, 0,
            0x0b,
          0x0b,
        0x05,
          // inA[i] != 0 -> sentinela = len (cai direto na Guard Zone!)
          ...get(L0.s1Ptr), ...get(L0.off4), ADD, ...get(L0.M), ...c32(1), SHL, ...i32Store(),
          ...get(L0.s2Ptr), ...get(L0.off4), ADD, ...get(L0.M), ...c32(1), SHL, ...i32Store(),
        0x0b,
        ...get(L0.i), ...c32(1), ADD, ...set(L0.i),
        0x0c, 0,
      0x0b,
    0x0b,
    0x0b,
  ];

  const func0Body = [
    2,
    ...uleb(11), I32,
    ...uleb(5), I64,
    ...initInstructions,
  ];

  // ==================== Function 1: stepPoly ====================
  const L = {
    len: 0, sieveEnd: 1, biasByte: 2, modeGray: 3,
    sievePtr: 4, pPtr: 5, logPtr: 6, inAPtr: 7,
    s1Ptr: 8, s2Ptr: 9, bainvRowPtr: 10, outPtr: 11, maxOutWords: 12, bandsPtr: 13,
    i: 14, p: 15, d: 16, s1: 17, s2: 18, logp: 19, p8: 20, stop: 21,
    off4: 22, mask: 23, idx: 24, outPos: 25, outEndByte: 26,
    countPtr: 27, divCount: 28, rem: 29, ptrTmp: 30, pOff: 31, endIdx: 32, p2: 33, p4: 34,
  };

  const bumpAt = addrExpr => [
    ...get(L.sievePtr), ...addrExpr, ADD, ...tee(L.ptrTmp),
    ...get(L.ptrTmp), ...i32Load8u(), ...get(L.logp), ADD, ...i32Store8(),
  ];

  const sieveChain8 = sLocal => [
    0x02, 0x40,
      0x03, 0x40,
        ...get(sLocal), ...get(L.stop), GES, 0x0d, 1,
        ...bumpAt(get(sLocal)),
        ...bumpAt([...get(sLocal), ...get(L.p), ADD]),
        ...bumpAt([...get(sLocal), ...get(L.p2), ADD]),
        ...bumpAt([...get(sLocal), ...get(L.p2), ...get(L.p), ADD, ADD]),
        ...bumpAt([...get(sLocal), ...get(L.p4), ADD]),
        ...bumpAt([...get(sLocal), ...get(L.p4), ...get(L.p), ADD, ADD]),
        ...bumpAt([...get(sLocal), ...get(L.p4), ...get(L.p2), ADD, ADD]),
        ...bumpAt([...get(sLocal), ...get(L.p8), ...get(L.p), SUB, ADD]),
        ...get(sLocal), ...get(L.p8), ADD, ...set(sLocal),
        0x0c, 0,
      0x0b,
    0x0b,
    0x02, 0x40,
      0x03, 0x40,
        ...get(sLocal), ...get(L.len), GES, 0x0d, 1,
        ...bumpAt(get(sLocal)),
        ...get(sLocal), ...get(L.p), ADD, ...set(sLocal),
        0x0c, 0,
      0x0b,
    0x0b,
  ];

  const bandUnrolled = (startLoadOff, endLoadExpr, hits) => {
    const bumps = [];
    for (const sLoc of [L.s1, L.s2]) {
      bumps.push(...bumpAt(get(sLoc)));
      if (hits >= 2) bumps.push(...bumpAt([...get(sLoc), ...get(L.p), ADD]));
      if (hits >= 3) bumps.push(...bumpAt([...get(sLoc), ...get(L.p2), ADD]));
      if (hits >= 4) bumps.push(...bumpAt([...get(sLoc), ...get(L.p2), ...get(L.p), ADD, ADD]));
      if (hits >= 8) {
        bumps.push(...bumpAt([...get(sLoc), ...get(L.p4), ADD]));
        bumps.push(...bumpAt([...get(sLoc), ...get(L.p4), ...get(L.p), ADD, ADD]));
        bumps.push(...bumpAt([...get(sLoc), ...get(L.p4), ...get(L.p2), ADD, ADD]));
        bumps.push(...bumpAt([...get(sLoc), ...get(L.p4), ...get(L.p2), ADD, ...get(L.p), ADD, ADD]));
      }
    }
    return [
      ...get(L.bandsPtr), ...i32Load(startLoadOff), ...set(L.i),
      ...endLoadExpr, ...set(L.endIdx),
      0x02, 0x40,
        0x03, 0x40,
          ...get(L.i), ...get(L.endIdx), GEU, 0x0d, 1,
          ...get(L.i), ...c32(2), SHL, ...set(L.off4),
          ...(hits >= 2 ? [...get(L.pPtr), ...get(L.off4), ADD, ...i32Load(), ...set(L.p)] : []),
          ...(hits >= 3 ? [...get(L.p), ...c32(1), SHL, ...set(L.p2)] : []),
          ...(hits >= 8 ? [...get(L.p), ...c32(2), SHL, ...set(L.p4)] : []),
          ...get(L.logPtr), ...get(L.i), ADD, ...i32Load8u(), ...set(L.logp),
          ...get(L.s1Ptr), ...get(L.off4), ADD, ...i32Load(), ...set(L.s1),
          ...get(L.s2Ptr), ...get(L.off4), ADD, ...i32Load(), ...set(L.s2),
          ...bumps,
          ...get(L.i), ...c32(1), ADD, ...set(L.i),
          0x0c, 0,
        0x0b,
      0x0b,
    ];
  };

  const stepInstructions = [
    // 1. Gray-code root update
    ...get(L.modeGray),
    0x04, 0x40,
      ...c32(2), ...set(L.i),
      0x02, 0x40,
        0x03, 0x40,
          ...get(L.i), ...get(L.sieveEnd), GEU, 0x0d, 1,
          ...get(L.inAPtr), ...get(L.i), ADD, ...i32Load8u(), EQZ,
          0x04, 0x40,
            ...get(L.i), ...c32(2), SHL, ...set(L.off4),
            ...get(L.pPtr), ...get(L.off4), ADD, ...i32Load(), ...set(L.p),
            ...get(L.bainvRowPtr), ...get(L.off4), ADD, ...i32Load(), ...set(L.d),
            ...get(L.s1Ptr), ...get(L.off4), ADD, ...i32Load(), ...set(L.s1),
            ...get(L.s2Ptr), ...get(L.off4), ADD, ...i32Load(), ...set(L.s2),
            ...get(L.modeGray), ...c32(1), EQ,
            0x04, 0x40,
              ...get(L.s1), ...get(L.d), ADD, ...tee(L.s1), ...get(L.p), GES,
              0x04, 0x40, ...get(L.s1), ...get(L.p), SUB, ...set(L.s1), 0x0b,
              ...get(L.s2), ...get(L.d), ADD, ...tee(L.s2), ...get(L.p), GES,
              0x04, 0x40, ...get(L.s2), ...get(L.p), SUB, ...set(L.s2), 0x0b,
            0x05,
              ...get(L.s1), ...get(L.d), SUB, ...tee(L.s1), ...c32(0), LTS,
              0x04, 0x40, ...get(L.s1), ...get(L.p), ADD, ...set(L.s1), 0x0b,
              ...get(L.s2), ...get(L.d), SUB, ...tee(L.s2), ...c32(0), LTS,
              0x04, 0x40, ...get(L.s2), ...get(L.p), ADD, ...set(L.s2), 0x0b,
            0x0b,
            ...get(L.s1Ptr), ...get(L.off4), ADD, ...get(L.s1), ...i32Store(),
            ...get(L.s2Ptr), ...get(L.off4), ADD, ...get(L.s2), ...i32Store(),
          0x0b,
          ...get(L.i), ...c32(1), ADD, ...set(L.i),
          0x0c, 0,
        0x0b,
      0x0b,
    0x0b,

    // 2. Fill active sieve buffer [0..len) with biasByte
    ...get(L.sievePtr), ...get(L.biasByte), ...get(L.len), 0xfc, ...uleb(11), 0x00,

    // 3A. Banda 0: pequenos primos (startIdx .. b8), desenrolado 8x sem checagem de inA nem s2!=s1!
    ...get(L.bandsPtr), ...i32Load(20), ...set(L.i),
    ...get(L.bandsPtr), ...i32Load(0), ...set(L.endIdx),
    0x02, 0x40,
      0x03, 0x40,
        ...get(L.i), ...get(L.endIdx), GEU, 0x0d, 1,
        ...get(L.i), ...c32(2), SHL, ...set(L.off4),
        ...get(L.pPtr), ...get(L.off4), ADD, ...i32Load(), ...set(L.p),
        ...get(L.p), ...c32(1), SHL, ...set(L.p2),
        ...get(L.p), ...c32(2), SHL, ...set(L.p4),
        ...get(L.p), ...c32(3), SHL, ...set(L.p8),
        ...get(L.len), ...get(L.p8), SUB, ...set(L.stop),
        ...get(L.logPtr), ...get(L.i), ADD, ...i32Load8u(), ...set(L.logp),
        ...get(L.s1Ptr), ...get(L.off4), ADD, ...i32Load(), ...set(L.s1),
        ...get(L.s2Ptr), ...get(L.off4), ADD, ...i32Load(), ...set(L.s2),
        ...sieveChain8(L.s1),
        ...sieveChain8(L.s2),
        ...get(L.i), ...c32(1), ADD, ...set(L.i),
        0x0c, 0,
      0x0b,
    0x0b,

    // 3B..3F. 5 Bandas Zero-Branch (8, 4, 3, 2, 1 hits diretos com Guard Zone!)
    ...bandUnrolled(0,  [...get(L.bandsPtr), ...i32Load(4)], 8),
    ...bandUnrolled(4,  [...get(L.bandsPtr), ...i32Load(8)], 4),
    ...bandUnrolled(8,  [...get(L.bandsPtr), ...i32Load(12)], 3),
    ...bandUnrolled(12, [...get(L.bandsPtr), ...i32Load(16)], 2),
    ...bandUnrolled(16, get(L.sieveEnd), 1),

    // 4. 128-bit SIMD scan (16 bytes/op) + exact dividing-prime extraction
    ...get(L.outPtr), ...set(L.outPos),
    ...get(L.outPtr), ...get(L.maxOutWords), ...c32(2), SHL, ADD, ...c32(512), SUB, ...set(L.outEndByte),
    ...c32(0), ...set(L.off4),
    0x02, 0x40,
      0x03, 0x40,
        ...get(L.off4), ...get(L.len), GEU, 0x0d, 1,
        ...get(L.sievePtr), ...get(L.off4), ADD, ...v128Load(), ...i8x16Bitmask(), ...tee(L.mask),
        0x04, 0x40,
          0x02, 0x40,
            0x03, 0x40,
              ...get(L.mask), EQZ, 0x0d, 1,
              ...get(L.outPos), ...get(L.outEndByte), GEU, 0x0d, 4,
              ...get(L.off4), ...get(L.mask), CTZ, ADD, ...set(L.idx),
              ...get(L.mask), ...get(L.mask), ...c32(1), SUB, AND, ...set(L.mask),
              ...get(L.outPos), ...get(L.idx), ...i32Store(),
              ...get(L.outPos), ...c32(4), ADD, ...set(L.countPtr),
              ...get(L.outPos), ...c32(8), ADD, ...set(L.outPos),
              ...c32(0), ...set(L.divCount),

              ...c32(2), ...set(L.i),
              0x02, 0x40,
                0x03, 0x40,
                  ...get(L.i), ...get(L.sieveEnd), GEU, 0x0d, 1,
                  ...get(L.inAPtr), ...get(L.i), ADD, ...i32Load8u(), EQZ,
                  0x04, 0x40,
                    ...get(L.i), ...c32(2), SHL, ...set(L.pOff),
                    ...get(L.pPtr), ...get(L.pOff), ADD, ...i32Load(), ...set(L.p),
                    ...get(L.idx), ...get(L.p), LTU,
                    0x04, I32,
                      ...get(L.idx),
                    0x05,
                      ...get(L.idx), ...get(L.p), ...c32(1), SHL, LTU,
                      0x04, I32,
                        ...get(L.idx), ...get(L.p), SUB,
                      0x05,
                        ...get(L.idx), ...get(L.p), REMU,
                      0x0b,
                    0x0b,
                    ...set(L.rem),
                    ...get(L.rem), ...get(L.s1Ptr), ...get(L.pOff), ADD, ...i32Load(), EQ,
                    ...get(L.rem), ...get(L.s2Ptr), ...get(L.pOff), ADD, ...i32Load(), EQ,
                    0x72,
                    0x04, 0x40,
                      ...get(L.outPos), ...get(L.outEndByte), ...c32(508), ADD, LTU,
                      0x04, 0x40,
                        ...get(L.outPos), ...get(L.i), ...i32Store(),
                        ...get(L.outPos), ...c32(4), ADD, ...set(L.outPos),
                        ...get(L.divCount), ...c32(1), ADD, ...set(L.divCount),
                      0x0b,
                    0x0b,
                  0x0b,
                  ...get(L.i), ...c32(1), ADD, ...set(L.i),
                  0x0c, 0,
                0x0b,
              0x0b,

              ...get(L.countPtr), ...get(L.divCount), ...i32Store(),
              0x0c, 0,
            0x0b,
          0x0b,
        0x0b,
        ...get(L.off4), ...c32(16), ADD, ...set(L.off4),
        0x0c, 0,
      0x0b,
    0x0b,

    ...get(L.outPos), ...get(L.outPtr), SUB, ...c32(2), SHRU,
    0x0b,
  ];

  // 21 local variables (indices 14..34) of type i32
  const func1Body = [
    1, ...uleb(21), I32,
    ...stepInstructions,
  ];

  const codeSec = section(10, [
    2,
    ...uleb(func0Body.length), ...func0Body,
    ...uleb(func1Body.length), ...func1Body,
  ]);

  return new Uint8Array([
    0x00, 0x61, 0x73, 0x6d,
    0x01, 0x00, 0x00, 0x00,
    ...typeSec,
    ...importSec,
    ...funcSec,
    ...exportSec,
    ...codeSec,
  ]);
}

let compiledModule = undefined;

function getSiqsWasmModule() {
  if (typeof WebAssembly === 'undefined') return null;
  if (compiledModule !== undefined) return compiledModule;
  try {
    const bytes = buildSiqsWasmBinary();
    if (!WebAssembly.validate(bytes)) {
      compiledModule = null;
      return null;
    }
    compiledModule = new WebAssembly.Module(bytes);
    return compiledModule;
  } catch {
    compiledModule = null;
    return null;
  }
}

function align16(offset) {
  return (offset + 15) & ~15;
}

function writeLimbs384(view, slot, val) {
  let x = val;
  const base = slot * LIMBS_PER_NUM;
  for (let k = 0; k < LIMBS_PER_NUM; k++) {
    view[base + k] = Number(x & 0xffffffffn) >>> 0;
    x >>= 32n;
  }
}

export function createWasmSieveKernel(ctx) {
  if (ctx.bits > 700) return null;
  const mod = getSiqsWasmModule();
  if (!mod) return null;

  const { len, M, s, sieveEnd, P, R, LOG } = ctx;
  const maxPrime = P[sieveEnd - 1] || 65536;
  const sieveAlloc = align16(3 * len + maxPrime + 128);
  const maxOutWords = 32768;
  const limbsWords = (s + 2) * LIMBS_PER_NUM;

  const sievePtr = 0;
  const bandsPtr = align16(sievePtr + sieveAlloc);
  const pPtr = align16(bandsPtr + 32);
  const rPtr = align16(pPtr + sieveEnd * 4);
  const s1Ptr = align16(rPtr + sieveEnd * 4);
  const s2Ptr = align16(s1Ptr + sieveEnd * 4);
  const bainvBasePtr = align16(s2Ptr + sieveEnd * 4);
  const limbsPtr = align16(bainvBasePtr + s * sieveEnd * 4);
  const outPtr = align16(limbsPtr + limbsWords * 4);
  const logPtr = align16(outPtr + maxOutWords * 4);
  const inAPtr = align16(logPtr + sieveEnd);
  const totalBytes = align16(inAPtr + sieveEnd + 64);

  const pages = Math.max(16, Math.ceil(totalBytes / 65536));
  const memory = new WebAssembly.Memory({ initial: pages });
  const instance = new WebAssembly.Instance(mod, { env: { mem: memory } });
  const initPolyRaw = instance.exports.initPoly;
  const stepPolyRaw = instance.exports.stepPoly;

  const buf = memory.buffer;
  const bandsView = new Int32Array(buf, bandsPtr, 6);
  const pView = new Int32Array(buf, pPtr, sieveEnd);
  const rView = new Int32Array(buf, rPtr, sieveEnd);
  const logView = new Uint8Array(buf, logPtr, sieveEnd);
  const inAView = new Uint8Array(buf, inAPtr, sieveEnd);
  const soln1View = new Int32Array(buf, s1Ptr, sieveEnd);
  const soln2View = new Int32Array(buf, s2Ptr, sieveEnd);
  const bainvView = new Int32Array(buf, bainvBasePtr, s * sieveEnd);
  const limbsView = new Uint32Array(buf, limbsPtr, limbsWords);
  const outView = new Int32Array(buf, outPtr, maxOutWords);

  pView.set(P.subarray(0, sieveEnd));
  rView.set(R.subarray(0, sieveEnd));
  logView.set(LOG.subarray(0, sieveEnd));

  // Precompute zero-branch band boundaries [b8, b4, b3, b2, b1, startIdx]
  const startIdx = Math.min(WASM_SIEVE_START_IDX, sieveEnd);
  const lim8 = Math.ceil(len / 8);
  const lim4 = Math.ceil(len / 4);
  const lim3 = Math.ceil(len / 3);
  const lim2 = Math.ceil(len / 2);
  const lim1 = len;
  let b8 = sieveEnd, b4 = sieveEnd, b3 = sieveEnd, b2 = sieveEnd, b1 = sieveEnd;
  for (let i = startIdx; i < sieveEnd; i++) {
    const p = P[i];
    if (b8 === sieveEnd && p >= lim8) b8 = i;
    if (b4 === sieveEnd && p >= lim4) b4 = i;
    if (b3 === sieveEnd && p >= lim3) b3 = i;
    if (b2 === sieveEnd && p >= lim2) b2 = i;
    if (b1 === sieveEnd && p >= lim1) b1 = i;
  }
  b8 = Math.min(b8, b4);
  b4 = Math.min(b4, b3);
  b3 = Math.min(b3, b2);
  b2 = Math.min(b2, b1);
  bandsView[0] = b8;
  bandsView[1] = b4;
  bandsView[2] = b3;
  bandsView[3] = b2;
  bandsView[4] = b1;
  bandsView[5] = startIdx;

  return {
    inA: inAView,
    soln1: soln1View,
    soln2: soln2View,
    Bainv: bainvView,
    out: outView,
    initPoly(a, b, B) {
      writeLimbs384(limbsView, 0, a);
      writeLimbs384(limbsView, 1, b);
      for (let j = 1; j < s; j++) {
        writeLimbs384(limbsView, 1 + j, B[j] << 1n);
      }
      initPolyRaw(sieveEnd, s, M, limbsPtr, pPtr, rPtr, inAPtr, s1Ptr, s2Ptr, bainvBasePtr);
    },
    stepPoly(biasByte, modeGray, ellPlus1) {
      const rowPtr = bainvBasePtr + ellPlus1 * sieveEnd * 4;
      return stepPolyRaw(
        len,
        sieveEnd,
        biasByte,
        modeGray,
        sievePtr,
        pPtr,
        logPtr,
        inAPtr,
        s1Ptr,
        s2Ptr,
        rowPtr,
        outPtr,
        maxOutWords,
        bandsPtr,
      );
    },
  };
}
