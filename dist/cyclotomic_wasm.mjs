// Ponte WebAssembly pura (zero dependencias) para o certificador deterministico
// `rust-cyclotomic` (Camada 0 Orbitas + Phi_r/Lenstra + APR-CL v3 + ECPP + Auditor JSON).

let wasmPromise = null;
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8');

export async function loadCyclotomicWasm(bytesOverride = null) {
  if (wasmPromise) return wasmPromise;
  wasmPromise = (async () => {
    let bytes;
    if (bytesOverride) {
      bytes = bytesOverride instanceof Uint8Array ? bytesOverride : new Uint8Array(bytesOverride);
    } else {
      const url = new URL('./cyclotomic.wasm?v=20', import.meta.url);
      const res = await fetch(url);
      if (!res.ok) throw new Error(`Falha ao carregar cyclotomic.wasm (HTTP ${res.status}).`);
      bytes = new Uint8Array(await res.arrayBuffer());
    }
    const { instance } = await WebAssembly.instantiate(bytes, {});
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
