// Ponte WebAssembly pura (zero dependencias) para o certificador deterministico
// `rust-cyclotomic` (Camada 0 Orbitas + Phi_r/Lenstra + APR-CL v3 + ECPP + Auditor JSON).

let modulePromise = null;
let wasmPromise = null;
let sharedModule = null;
let progressHandler = null;
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8');

export function setWasmProgressHandler(fn) {
  progressHandler = typeof fn === 'function' ? fn : null;
}

export function setWasmModule(mod) {
  if (mod instanceof WebAssembly.Module && !sharedModule) {
    sharedModule = mod;
    modulePromise = Promise.resolve(mod);
  }
}

function buildImports() {
  return {
    env: {
      now_ms: () => (typeof performance !== 'undefined' && typeof performance.now === 'function' ? performance.now() : Date.now()),
      on_progress: (done, total) => {
        if (progressHandler) {
          try { progressHandler(done >>> 0, total >>> 0); } catch {}
        }
      },
    },
  };
}

export async function loadCyclotomicModule(bytesOverride = null) {
  if (bytesOverride instanceof WebAssembly.Module) {
    sharedModule = bytesOverride;
    modulePromise = Promise.resolve(bytesOverride);
    return bytesOverride;
  }
  if (sharedModule) return sharedModule;
  if (modulePromise) return modulePromise;
  modulePromise = (async () => {
    let bytes;
    if (bytesOverride) {
      bytes = bytesOverride instanceof Uint8Array ? bytesOverride : new Uint8Array(bytesOverride);
    } else {
      const url = new URL('./cyclotomic.wasm?v=25', import.meta.url);
      const res = await fetch(url);
      if (!res.ok) throw new Error(`Falha ao carregar cyclotomic.wasm (HTTP ${res.status}).`);
      bytes = new Uint8Array(await res.arrayBuffer());
    }
    const mod = await WebAssembly.compile(bytes);
    sharedModule = mod;
    return mod;
  })();
  try {
    return await modulePromise;
  } catch (err) {
    modulePromise = null;
    throw err;
  }
}

export async function loadCyclotomicWasm(bytesOverride = null) {
  if (wasmPromise) return wasmPromise;
  wasmPromise = (async () => {
    const mod = await loadCyclotomicModule(bytesOverride);
    const instance = await WebAssembly.instantiate(mod, buildImports());
    return instance.exports;
  })();
  try {
    return await wasmPromise;
  } catch (err) {
    wasmPromise = null;
    throw err;
  }
}

function writeUtf8(exports, str) {
  const bytes = encoder.encode(str);
  const len = Math.max(1, bytes.length);
  const ptr = exports.wasm_alloc(len);
  new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);
  return { ptr, len, byteLen: bytes.length };
}

function readResultJson(exports) {
  const ptr = exports.wasm_result_ptr();
  const len = exports.wasm_result_len();
  const view = new Uint8Array(exports.memory.buffer, ptr, len);
  const text = decoder.decode(view);
  return JSON.parse(text);
}

export async function proveCyclotomicWasm(nStr, method = 'aprcl') {
  const exports = await loadCyclotomicWasm();
  const nBuf = writeUtf8(exports, String(nStr));
  const mBuf = writeUtf8(exports, String(method));
  try {
    exports.wasm_prove(nBuf.ptr, nBuf.byteLen, mBuf.ptr, mBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(nBuf.ptr, nBuf.len);
    exports.wasm_dealloc(mBuf.ptr, mBuf.len);
  }
}

export async function verifyCertificateWasm(jsonStr) {
  const exports = await loadCyclotomicWasm();
  const jBuf = writeUtf8(exports, String(jsonStr));
  try {
    exports.wasm_verify(jBuf.ptr, jBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(jBuf.ptr, jBuf.len);
  }
}

export async function aprclPlanWasm(nStr) {
  const exports = await loadCyclotomicWasm();
  const nBuf = writeUtf8(exports, String(nStr));
  try {
    exports.wasm_aprcl_plan(nBuf.ptr, nBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(nBuf.ptr, nBuf.len);
  }
}

export async function aprclJacobiChunkWasm(req) {
  const exports = await loadCyclotomicWasm();
  const payload = typeof req === 'string' ? req : JSON.stringify(req);
  const rBuf = writeUtf8(exports, payload);
  try {
    exports.wasm_aprcl_jacobi_chunk(rBuf.ptr, rBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(rBuf.ptr, rBuf.len);
  }
}

export async function aprclFinalizeWasm(req) {
  const exports = await loadCyclotomicWasm();
  const payload = typeof req === 'string' ? req : JSON.stringify(req);
  const rBuf = writeUtf8(exports, payload);
  try {
    exports.wasm_aprcl_finalize(rBuf.ptr, rBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(rBuf.ptr, rBuf.len);
  }
}

export async function verifyEcppChunkWasm(jsonStr, startIdx, endIdx, checkMetaAndBase = false) {
  const exports = await loadCyclotomicWasm();
  const jBuf = writeUtf8(exports, String(jsonStr));
  try {
    exports.wasm_verify_ecpp_chunk(
      jBuf.ptr,
      jBuf.byteLen,
      startIdx >>> 0,
      endIdx >>> 0,
      checkMetaAndBase ? 1 : 0,
    );
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(jBuf.ptr, jBuf.len);
  }
}

export async function verifyAprclChunkWasm(jsonStr, startIdx, endIdx, checkMetaAndStep5 = false) {
  const exports = await loadCyclotomicWasm();
  const jBuf = writeUtf8(exports, String(jsonStr));
  try {
    exports.wasm_verify_aprcl_chunk(
      jBuf.ptr,
      jBuf.byteLen,
      startIdx >>> 0,
      endIdx >>> 0,
      checkMetaAndStep5 ? 1 : 0,
    );
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(jBuf.ptr, jBuf.len);
  }
}

export async function aprclStep5ChunkWasm(req) {
  const exports = await loadCyclotomicWasm();
  const payload = typeof req === 'string' ? req : JSON.stringify(req);
  const rBuf = writeUtf8(exports, payload);
  try {
    exports.wasm_aprcl_step5_chunk(rBuf.ptr, rBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(rBuf.ptr, rBuf.len);
  }
}

export async function verifyAprclStep5ChunkWasm(jsonStr, startI, endI) {
  const exports = await loadCyclotomicWasm();
  const jBuf = writeUtf8(exports, String(jsonStr));
  try {
    exports.wasm_verify_aprcl_step5_chunk(jBuf.ptr, jBuf.byteLen, startI >>> 0, endI >>> 0);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(jBuf.ptr, jBuf.len);
  }
}

export async function verifyAprclChunkExWasm(jsonStr, startIdx, endIdx, checkMeta = false, runStep5 = false) {
  const exports = await loadCyclotomicWasm();
  const jBuf = writeUtf8(exports, String(jsonStr));
  try {
    exports.wasm_verify_aprcl_chunk_ex(
      jBuf.ptr,
      jBuf.byteLen,
      startIdx >>> 0,
      endIdx >>> 0,
      checkMeta ? 1 : 0,
      runStep5 ? 1 : 0,
    );
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(jBuf.ptr, jBuf.len);
  }
}

export async function ecppPreflightWasm(nStr) {
  const exports = await loadCyclotomicWasm();
  const nBuf = writeUtf8(exports, String(nStr));
  try {
    exports.wasm_ecpp_preflight(nBuf.ptr, nBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(nBuf.ptr, nBuf.len);
  }
}

export async function ecppSearchChunkWasm(req) {
  const exports = await loadCyclotomicWasm();
  const payload = typeof req === 'string' ? req : JSON.stringify(req);
  const rBuf = writeUtf8(exports, payload);
  try {
    exports.wasm_ecpp_search_chunk(rBuf.ptr, rBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(rBuf.ptr, rBuf.len);
  }
}

export async function ecppBuildStepWasm(req) {
  const exports = await loadCyclotomicWasm();
  const payload = typeof req === 'string' ? req : JSON.stringify(req);
  const rBuf = writeUtf8(exports, payload);
  try {
    exports.wasm_ecpp_build_step(rBuf.ptr, rBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(rBuf.ptr, rBuf.len);
  }
}

export async function ecppFinalizeWasm(req) {
  const exports = await loadCyclotomicWasm();
  const payload = typeof req === 'string' ? req : JSON.stringify(req);
  const rBuf = writeUtf8(exports, payload);
  try {
    exports.wasm_ecpp_finalize(rBuf.ptr, rBuf.byteLen);
    return readResultJson(exports);
  } finally {
    exports.wasm_dealloc(rBuf.ptr, rBuf.len);
  }
}
