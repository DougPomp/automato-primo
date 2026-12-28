/**
 * Motor WebGPU (WGSL Compute Shader) para aceleração híbrida da peneira SIQS no navegador.
 * Roda em paralelo com o pool de Web Workers (Wasm SIMD) e faz fallback silencioso para CPU
 * quando WebGPU não está disponível no navegador/dispositivo do visitante.
 */
import { createSiqsPolyBatcher, trialDivideSiqsHit } from './shor.mjs';

const TILE_SIZE = 2048;
const MAX_HITS = 16384;

const WGSL_SIEVE_SHADER = /* wgsl */ `
struct Params {
  len: u32,
  sieveEnd: u32,
  cut: u32,
  numTiles: u32,
  batchPolys: u32,
  maxHits: u32,
  _pad0: u32,
  _pad1: u32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> primes: array<u32>;
@group(0) @binding(2) var<storage, read> logs: array<u32>;
@group(0) @binding(3) var<storage, read> soln1: array<u32>;
@group(0) @binding(4) var<storage, read> soln2: array<u32>;
@group(0) @binding(5) var<storage, read> inA: array<u32>;
@group(0) @binding(6) var<storage, read_write> hitCount: atomic<u32>;
@group(0) @binding(7) var<storage, read_write> hits: array<u32>;

var<workgroup> tile: array<atomic<u32>, ${TILE_SIZE}>;

@compute @workgroup_size(256)
fn main(
  @builtin(workgroup_id) wg_id: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>,
) {
  let tileIdx = wg_id.x;
  let polyIdx = wg_id.y;
  if (tileIdx >= params.numTiles || polyIdx >= params.batchPolys) {
    return;
  }

  let tileStart = tileIdx * ${TILE_SIZE}u;
  let tileEnd = min(params.len, tileStart + ${TILE_SIZE}u);
  let tileLen = tileEnd - tileStart;

  var clearIdx = lid.x;
  loop {
    if (clearIdx >= ${TILE_SIZE}u) { break; }
    atomicStore(&tile[clearIdx], 0u);
    clearIdx = clearIdx + 256u;
  }
  workgroupBarrier();

  let polyOff = polyIdx * params.sieveEnd;
  var i = 9u + lid.x;
  loop {
    if (i >= params.sieveEnd) { break; }
    if (inA[polyOff + i] == 0u) {
      let p = primes[i];
      let logp = logs[i];
      let s1 = soln1[polyOff + i];
      let s2 = soln2[polyOff + i];

      var x1 = 0u;
      if (s1 >= tileStart) {
        x1 = s1 - tileStart;
      } else {
        let delta = tileStart - s1;
        let step = (delta + p - 1u) / p;
        x1 = s1 + step * p - tileStart;
      }
      loop {
        if (x1 >= tileLen) { break; }
        atomicAdd(&tile[x1], logp);
        x1 = x1 + p;
      }

      if (s2 != s1) {
        var x2 = 0u;
        if (s2 >= tileStart) {
          x2 = s2 - tileStart;
        } else {
          let delta = tileStart - s2;
          let step = (delta + p - 1u) / p;
          x2 = s2 + step * p - tileStart;
        }
        loop {
          if (x2 >= tileLen) { break; }
          atomicAdd(&tile[x2], logp);
          x2 = x2 + p;
        }
      }
    }
    i = i + 256u;
  }
  workgroupBarrier();

  var scan = lid.x;
  loop {
    if (scan >= tileLen) { break; }
    if (atomicLoad(&tile[scan]) >= params.cut) {
      let slot = atomicAdd(&hitCount, 1u);
      if (slot < params.maxHits) {
        hits[slot] = (polyIdx << 20u) | (tileStart + scan);
      }
    }
    scan = scan + 256u;
  }
}
`;

const pipelineCache = new WeakMap();

export async function detectWebGpu(onLost = null) {
  if (typeof navigator === 'undefined' || !('gpu' in navigator) || !navigator.gpu) {
    return { supported: false, name: null, device: null, reason: 'Navegador sem suporte a WebGPU.' };
  }
  try {
    const adapter = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' });
    if (!adapter) {
      return { supported: false, name: null, device: null, reason: 'Nenhum adaptador GPU WebGPU disponível.' };
    }
    const maxWgStorage = adapter.limits?.maxComputeWorkgroupStorageSize ?? 0;
    if (maxWgStorage < TILE_SIZE * 4) {
      return { supported: false, name: null, device: null, reason: 'Memória de workgroup GPU insuficiente (< 8 KB).' };
    }
    const device = await adapter.requestDevice();
    let info = adapter.info;
    if (!info && typeof adapter.requestAdapterInfo === 'function') {
      try { info = await adapter.requestAdapterInfo(); } catch {}
    }
    const name = info?.description || info?.device || info?.vendor || 'GPU WebGPU';
    const gpuInfo = { supported: true, name: String(name).trim() || 'GPU WebGPU', device, reason: null };
    if (device.lost && typeof device.lost.then === 'function') {
      device.lost.then(lostInfo => {
        if (gpuInfo.device === device) {
          gpuInfo.supported = false;
          gpuInfo.device = null;
          gpuInfo.reason = lostInfo?.message || 'Dispositivo WebGPU perdido.';
          pipelineCache.delete(device);
          if (typeof onLost === 'function') {
            try { onLost(lostInfo, gpuInfo); } catch {}
          }
        }
      });
    }
    return gpuInfo;
  } catch (err) {
    return { supported: false, name: null, device: null, reason: err?.message || 'Falha ao inicializar WebGPU.' };
  }
}

export function createWebGpuSiqsDriver(gpuInfo, ctx, workerIndex = 999) {
  if (!gpuInfo?.supported || !gpuInfo.device) {
    throw new Error('WebGPU não está disponível.');
  }
  const device = gpuInfo.device;
  const { len, sieveEnd, biasByte, P, LOG, s } = ctx;
  if (len > (1 << 20)) {
    throw new RangeError(`Comprimento da peneira (${len}) excede o empacotamento de 20 bits do shader WebGPU.`);
  }
  const cut = Math.max(1, 128 - (biasByte & 0xff));
  const numTiles = Math.ceil(len / TILE_SIZE);
  const batchPolys = Math.min(16, 1 << Math.min(4, Math.max(1, s - 1)));
  const flatLen = batchPolys * sieveEnd;

  const primesU32 = new Uint32Array(sieveEnd);
  const logsU32 = new Uint32Array(sieveEnd);
  for (let i = 0; i < sieveEnd; i++) {
    primesU32[i] = P[i] > 0 ? P[i] >>> 0 : 1;
    logsU32[i] = LOG[i] >>> 0;
  }

  let pipeline = pipelineCache.get(device);
  if (!pipeline) {
    const shaderModule = device.createShaderModule({ code: WGSL_SIEVE_SHADER });
    pipeline = device.createComputePipeline({
      layout: 'auto',
      compute: { module: shaderModule, entryPoint: 'main' },
    });
    pipelineCache.set(device, pipeline);
  }

  const paramsBuf = device.createBuffer({
    size: 32,
    usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
  });
  device.queue.writeBuffer(paramsBuf, 0, new Uint32Array([len, sieveEnd, cut, numTiles, batchPolys, MAX_HITS, 0, 0]));

  const primesBuf = device.createBuffer({
    size: Math.max(16, primesU32.byteLength),
    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
  });
  device.queue.writeBuffer(primesBuf, 0, primesU32);

  const logsBuf = device.createBuffer({
    size: Math.max(16, logsU32.byteLength),
    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
  });
  device.queue.writeBuffer(logsBuf, 0, logsU32);

  const soln1Buf = device.createBuffer({
    size: Math.max(16, flatLen * 4),
    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
  });
  const soln2Buf = device.createBuffer({
    size: Math.max(16, flatLen * 4),
    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
  });
  const inABuf = device.createBuffer({
    size: Math.max(16, flatLen * 4),
    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
  });
  const hitCountBuf = device.createBuffer({
    size: 4,
    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST | GPUBufferUsage.COPY_SRC,
  });
  const hitsBuf = device.createBuffer({
    size: MAX_HITS * 4,
    usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC,
  });
  const readCountBuf = device.createBuffer({
    size: 4,
    usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ,
  });
  const readHitsBuf = device.createBuffer({
    size: MAX_HITS * 4,
    usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ,
  });

  const bindGroup = device.createBindGroup({
    layout: pipeline.getBindGroupLayout(0),
    entries: [
      { binding: 0, resource: { buffer: paramsBuf } },
      { binding: 1, resource: { buffer: primesBuf } },
      { binding: 2, resource: { buffer: logsBuf } },
      { binding: 3, resource: { buffer: soln1Buf } },
      { binding: 4, resource: { buffer: soln2Buf } },
      { binding: 5, resource: { buffer: inABuf } },
      { binding: 6, resource: { buffer: hitCountBuf } },
      { binding: 7, resource: { buffer: hitsBuf } },
    ],
  });

  const nextPolyBatch = createSiqsPolyBatcher(ctx, workerIndex);
  const scratchExp = new Uint32Array(256);
  const zeroU32 = new Uint32Array([0]);
  let destroyed = false;
  let warnedOverflow = false;

  async function nextBatch() {
    if (destroyed) return { polys: 0, fulls: [], partials: [], partials2: [] };
    const { polysMeta, soln1Flat, soln2Flat, inAFlat } = nextPolyBatch(batchPolys);

    device.queue.writeBuffer(soln1Buf, 0, soln1Flat);
    device.queue.writeBuffer(soln2Buf, 0, soln2Flat);
    device.queue.writeBuffer(inABuf, 0, inAFlat);
    device.queue.writeBuffer(hitCountBuf, 0, zeroU32);

    const encoder = device.createCommandEncoder();
    const pass = encoder.beginComputePass();
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, bindGroup);
    pass.dispatchWorkgroups(numTiles, batchPolys, 1);
    pass.end();
    encoder.copyBufferToBuffer(hitCountBuf, 0, readCountBuf, 0, 4);
    encoder.copyBufferToBuffer(hitsBuf, 0, readHitsBuf, 0, MAX_HITS * 4);
    device.queue.submit([encoder.finish()]);

    await readCountBuf.mapAsync(GPUMapMode.READ);
    if (destroyed) {
      try { readCountBuf.unmap(); } catch {}
      return { polys: 0, fulls: [], partials: [], partials2: [] };
    }
    const rawCount = new Uint32Array(readCountBuf.getMappedRange())[0];
    readCountBuf.unmap();
    const hitOverflow = rawCount > MAX_HITS;
    if (hitOverflow && !warnedOverflow) {
      warnedOverflow = true;
      console.warn(`[WebGPU SIQS] Buffer MAX_HITS (${MAX_HITS}) excedido: ${rawCount} candidatos; excedentes descartados.`);
    }
    const count = Math.min(MAX_HITS, rawCount);

    const fulls = [];
    const partials = [];
    const partials2 = [];
    if (count > 0) {
      await readHitsBuf.mapAsync(GPUMapMode.READ);
      if (destroyed) {
        try { readHitsBuf.unmap(); } catch {}
        return { polys: 0, fulls: [], partials: [], partials2: [], hitOverflow: false };
      }
      const hitSlice = new Uint32Array(readHitsBuf.getMappedRange(0, count * 4)).slice();
      readHitsBuf.unmap();

      for (let h = 0; h < hitSlice.length; h++) {
        if (destroyed) break;
        const packed = hitSlice[h];
        const polyIdx = packed >>> 20;
        const idx = packed & 0xfffff;
        if (polyIdx >= polysMeta.length || idx >= len) continue;
        const res = trialDivideSiqsHit(ctx, polysMeta[polyIdx], idx, scratchExp);
        if (!res) continue;
        if (res.kind === 'full') fulls.push(res.data);
        else if (res.kind === 'partial') partials.push(res.data);
        else partials2.push(res.data);
      }
    }
    return { polys: batchPolys, fulls, partials, partials2, hitOverflow };
  }

  function destroy() {
    if (destroyed) return;
    destroyed = true;
    for (const buf of [paramsBuf, primesBuf, logsBuf, soln1Buf, soln2Buf, inABuf, hitCountBuf, hitsBuf, readCountBuf, readHitsBuf]) {
      try { buf.destroy(); } catch {}
    }
  }

  return { batchPolys, numTiles, nextBatch, destroy };
}
