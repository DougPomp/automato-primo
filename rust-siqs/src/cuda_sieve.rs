// Acelerador GPU CUDA Driver API (nvcuda.dll) + Pipeline Turbo PTX 7.0 v6:
//   Kernel 0 (siqs_init_families): calcula reducoes de 384 bits, inversos modulares, soln1, soln2 e Bainv 100% na VRAM.
//   Kernel 1 (siqs_sieve_gray_extract): Pool Persistente de CTAs (Work-Stealing em L2) + Gray-Code 16x +
//            Warp-Cooperative Small-Prime Sieve (32 lanes por primo pequeno, zero gargalo serial em bar.sync!) +
//            Bucket Sieving em L2/SRAM para primos grandes (zero divisoes de Barrett entre blocos!) +
//            Extracao Fundida Multi-Hit direto nos 32 KB de Shared Memory!
//   Kernel 2 (siqs_cofactor_filter): avalia |g(x)| exato em 256 bits via inverso 2-adico a^-1 mod 2^256 (suporta chaves
//            ate ~470 bits / RSA-140!), divide os primos da FB e rejeita cofatores primos via Fermat Montgomery de
//            64 bits e 128 bits Word-by-Word REDC (ate 95 bits, zero loop interno!) nos 5.120 nucleos CUDA da RTX 3070!

use std::ffi::c_void;
use std::ptr;

type CUresult = i32;
type CUdevice = i32;
type CUcontext = usize;
type CUmodule = usize;
type CUfunction = usize;
type CUdeviceptr = u64;

const CUDA_SUCCESS: CUresult = 0;
const CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT: i32 = 16;
const CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR: i32 = 75;
const CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MINOR: i32 = 76;
const CU_JIT_ERROR_LOG_BUFFER: i32 = 5;
const CU_JIT_ERROR_LOG_BUFFER_SIZE_BYTES: i32 = 6;
const CU_FUNC_ATTRIBUTE_PREFERRED_SHARED_MEMORY_CARVEOUT: i32 = 9;

pub const DIV_STRIDE: usize = 56;
pub const LIMBS_U32: usize = 12; // 384 bits por slot
pub const SLOTS_PER_FAM: usize = 15; // slot 0=a, slot 1=b0, slots 2..13=2*B_j (ate s=13), slot 14=a_inv256 (256 bits)
pub const CHOSEN_STRIDE: usize = 14;
pub const REL_OUT_STRIDE: usize = 64; // [bid, idx, g_neg, c0_lo, c0_hi, c1_lo, c1_hi, exp_cnt, exp_0..exp_55]
pub const BKT_CAP: usize = 40_960;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn FreeLibrary(module: *mut c_void) -> i32;
}

struct LibGuard(*mut c_void);

impl LibGuard {
    fn as_ptr(&self) -> *mut c_void {
        self.0
    }

    fn into_raw(self) -> *mut c_void {
        let ptr = self.0;
        std::mem::forget(self);
        ptr
    }
}

impl Drop for LibGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                FreeLibrary(self.0);
            }
        }
    }
}

struct CudaDriver {
    cu_module_unload: unsafe extern "C" fn(CUmodule) -> CUresult,
    cu_ctx_destroy: unsafe extern "C" fn(CUcontext) -> CUresult,
    cu_mem_free: unsafe extern "C" fn(CUdeviceptr) -> CUresult,
    cu_memcpy_htod: unsafe extern "C" fn(CUdeviceptr, *const c_void, usize) -> CUresult,
    cu_memcpy_dtoh: unsafe extern "C" fn(*mut c_void, CUdeviceptr, usize) -> CUresult,
    cu_memset_d32: unsafe extern "C" fn(CUdeviceptr, u32, usize) -> CUresult,
    cu_launch_kernel: unsafe extern "C" fn(
        CUfunction,
        u32, u32, u32,
        u32, u32, u32,
        u32,
        usize,
        *mut *mut c_void,
        *mut *mut c_void,
    ) -> CUresult,
    cu_ctx_synchronize: unsafe extern "C" fn() -> CUresult,
}

pub struct CudaSiqsEngine {
    drv: CudaDriver,
    lib: *mut c_void,
    module: CUmodule,
    ctx: CUcontext,
    fn_init: CUfunction,
    fn_sieve_extract: CUfunction,
    fn_cofactor: CUfunction,
    d_primes: CUdeviceptr,
    d_fastmod: CUdeviceptr,
    d_roots: CUdeviceptr,
    d_logs: CUdeviceptr,
    d_limbs: CUdeviceptr,
    d_chosen: CUdeviceptr,
    d_soln1: CUdeviceptr,
    d_soln2: CUdeviceptr,
    d_bainv: CUdeviceptr,
    d_work_s1: CUdeviceptr,
    d_work_s2: CUdeviceptr,
    d_buckets: CUdeviceptr,
    d_grp_cnt: CUdeviceptr,
    d_hits: CUdeviceptr,
    d_hit_cnt: CUdeviceptr,
    d_divs_out: CUdeviceptr,
    d_rel_out: CUdeviceptr,
    d_rel_cnt: CUdeviceptr,
    pub max_hits: usize,
    pub max_rels: usize,
    worker_ctas: u32,
    cta_bkt_elems: u32,
    b_small: u32,
    b_bucket: u32,
    stride: usize,
    s_cnt: usize,
    f_total: usize,
    sieve_end: usize,
    kn_low: [u64; 4],
    sqrt_kn: [u64; 4],
    lp_bound: u64,
    max_cof_lo: u64,
    max_cof_hi: u64,
}

unsafe fn load_sym<T>(lib: *mut c_void, primary: &[u8], fallback: &[u8]) -> Option<T> {
    let mut p = GetProcAddress(lib, primary.as_ptr());
    if p.is_null() && !fallback.is_empty() {
        p = GetProcAddress(lib, fallback.as_ptr());
    }
    if p.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy(&p))
    }
}

const SIQS_PTX_MODULE: &str = concat!(r#"
.version 7.0
.target sm_70
.address_size 64

// Kernel 0: Initialize num_families polynomial families directly in VRAM
.visible .entry siqs_init_families(
    .param .u64 param_primes,
    .param .u64 param_roots,
    .param .u64 param_limbs,
    .param .u64 param_chosen,
    .param .u64 param_soln1,
    .param .u64 param_soln2,
    .param .u64 param_bainv,
    .param .u32 param_slen,
    .param .u32 param_mhalf,
    .param .u32 param_sieve_end,
    .param .u32 param_stride,
    .param .u32 param_s_cnt
)
.reqntid 256, 1, 1
{
    .reg .pred %p<8>;
    .reg .u32 %r<24>;
    .reg .s32 %rs<10>;
    .reg .u64 %rd<24>;

    ld.param.u64 %rd1, [param_primes];
    ld.param.u64 %rd2, [param_roots];
    ld.param.u64 %rd3, [param_limbs];
    ld.param.u64 %rd4, [param_chosen];
    ld.param.u64 %rd5, [param_soln1];
    ld.param.u64 %rd6, [param_soln2];
    ld.param.u64 %rd7, [param_bainv];

    ld.param.u32 %r1, [param_slen];
    ld.param.u32 %r2, [param_mhalf];
    ld.param.u32 %r3, [param_sieve_end];
    ld.param.u32 %r4, [param_stride];
    ld.param.u32 %r5, [param_s_cnt];

    mov.u32 %r6, %ctaid.x;
    mov.u32 %r7, %tid.x;

    mul.wide.u32 %rd8, %r6, 720;
    add.u64 %rd3, %rd3, %rd8;
    mul.wide.u32 %rd8, %r6, 56;
    add.u64 %rd4, %rd4, %rd8;
    mul.lo.u32 %r8, %r6, %r4;
    mul.wide.u32 %rd8, %r8, 4;
    add.u64 %rd5, %rd5, %rd8;
    add.u64 %rd6, %rd6, %rd8;
    mul.lo.u32 %r9, %r8, %r5;
    mul.wide.u32 %rd8, %r9, 4;
    add.u64 %rd7, %rd7, %rd8;

    cvt.u64.u32 %rd18, %r2;

    add.u32 %r10, %r7, 2;
INIT_PRIME_LOOP:
    setp.ge.u32 %p1, %r10, %r3;
    @%p1 bra INIT_DONE;

    mov.u32 %r11, 0;
CHK_CHOSEN:
    setp.ge.u32 %p2, %r11, %r5;
    @%p2 bra NOT_CHOSEN;
    mul.wide.u32 %rd9, %r11, 4;
    add.u64 %rd9, %rd4, %rd9;
    ld.global.nc.u32 %r12, [%rd9];
    setp.eq.u32 %p3, %r12, %r10;
    @%p3 bra IS_CHOSEN;
    add.u32 %r11, %r11, 1;
    bra CHK_CHOSEN;

IS_CHOSEN:
    mul.wide.u32 %rd10, %r10, 4;
    add.u64 %rd11, %rd5, %rd10;
    st.global.u32 [%rd11], %r1;
    add.u64 %rd12, %rd6, %rd10;
    st.global.u32 [%rd12], %r1;
    bra INIT_NEXT;

NOT_CHOSEN:
    mul.wide.u32 %rd10, %r10, 4;
    add.u64 %rd11, %rd1, %rd10;
    ld.global.nc.u32 %r13, [%rd11];
    cvt.u64.u32 %rd12, %r13;

    mov.u64 %rd13, 0;
    mov.s32 %rs1, 11;
REM_A_LOOP:
    setp.lt.s32 %p4, %rs1, 0;
    @%p4 bra REM_A_DONE;
    cvt.u32.s32 %r14, %rs1;
    mul.wide.u32 %rd14, %r14, 4;
    add.u64 %rd14, %rd3, %rd14;
    ld.global.nc.u32 %r15, [%rd14];
    cvt.u64.u32 %rd15, %r15;
    shl.b64 %rd13, %rd13, 32;
    or.b64 %rd13, %rd13, %rd15;
    setp.eq.u64 %p5, %rd13, 0;
    @%p5 bra REM_A_SKIP;
    rem.u64 %rd13, %rd13, %rd12;
REM_A_SKIP:
    sub.s32 %rs1, %rs1, 1;
    bra REM_A_LOOP;
REM_A_DONE:

    cvt.s32.u32 %rs2, %r13;
    cvt.u32.u64 %r14, %rd13;
    cvt.s32.u32 %rs3, %r14;
    mov.s32 %rs4, 0;
    mov.s32 %rs5, 1;
GCD_LOOP:
    setp.eq.s32 %p4, %rs3, 0;
    @%p4 bra GCD_DONE;
    div.s32 %rs6, %rs2, %rs3;
    mul.lo.s32 %rs7, %rs6, %rs3;
    sub.s32 %rs7, %rs2, %rs7;
    mov.s32 %rs2, %rs3;
    mov.s32 %rs3, %rs7;
    mul.lo.s32 %rs7, %rs6, %rs5;
    sub.s32 %rs7, %rs4, %rs7;
    mov.s32 %rs4, %rs5;
    mov.s32 %rs5, %rs7;
    bra GCD_LOOP;
GCD_DONE:
    setp.ge.s32 %p4, %rs4, 0;
    @%p4 bra INV_POS;
    cvt.s32.u32 %rs8, %r13;
    add.s32 %rs4, %rs4, %rs8;
INV_POS:
    cvt.u32.s32 %r16, %rs4;
    cvt.u64.u32 %rd16, %r16;

    mov.u64 %rd13, 0;
    mov.s32 %rs1, 11;
REM_B_LOOP:
    setp.lt.s32 %p4, %rs1, 0;
    @%p4 bra REM_B_DONE;
    cvt.u32.s32 %r14, %rs1;
    mul.wide.u32 %rd14, %r14, 4;
    add.u64 %rd14, %rd3, %rd14;
    ld.global.nc.u32 %r15, [%rd14 + 48];
    cvt.u64.u32 %rd15, %r15;
    shl.b64 %rd13, %rd13, 32;
    or.b64 %rd13, %rd13, %rd15;
    setp.eq.u64 %p5, %rd13, 0;
    @%p5 bra REM_B_SKIP;
    rem.u64 %rd13, %rd13, %rd12;
REM_B_SKIP:
    sub.s32 %rs1, %rs1, 1;
    bra REM_B_LOOP;
REM_B_DONE:

    add.u64 %rd11, %rd2, %rd10;
    ld.global.nc.u32 %r17, [%rd11];
    cvt.u64.u32 %rd17, %r17;

    add.u64 %rd19, %rd12, %rd17;
    sub.u64 %rd19, %rd19, %rd13;
    rem.u64 %rd19, %rd19, %rd12;
    mul.lo.u64 %rd19, %rd19, %rd16;
    add.u64 %rd19, %rd19, %rd18;
    rem.u64 %rd19, %rd19, %rd12;
    cvt.u32.u64 %r18, %rd19;
    add.u64 %rd11, %rd5, %rd10;
    st.global.u32 [%rd11], %r18;

    add.u64 %rd19, %rd12, %rd12;
    sub.u64 %rd19, %rd19, %rd17;
    sub.u64 %rd19, %rd19, %rd13;
    rem.u64 %rd19, %rd19, %rd12;
    mul.lo.u64 %rd19, %rd19, %rd16;
    add.u64 %rd19, %rd19, %rd18;
    rem.u64 %rd19, %rd19, %rd12;
    cvt.u32.u64 %r18, %rd19;
    add.u64 %rd11, %rd6, %rd10;
    st.global.u32 [%rd11], %r18;

    mov.u32 %r19, 1;
BA_J_LOOP:
    setp.ge.u32 %p4, %r19, %r5;
    @%p4 bra INIT_NEXT;
    add.u32 %r20, %r19, 1;
    mul.wide.u32 %rd20, %r20, 48;
    add.u64 %rd20, %rd3, %rd20;

    mov.u64 %rd13, 0;
    mov.s32 %rs1, 11;
REM_2B_LOOP:
    setp.lt.s32 %p5, %rs1, 0;
    @%p5 bra REM_2B_DONE;
    cvt.u32.s32 %r14, %rs1;
    mul.wide.u32 %rd14, %r14, 4;
    add.u64 %rd14, %rd20, %rd14;
    ld.global.nc.u32 %r15, [%rd14];
    cvt.u64.u32 %rd15, %r15;
    shl.b64 %rd13, %rd13, 32;
    or.b64 %rd13, %rd13, %rd15;
    setp.eq.u64 %p6, %rd13, 0;
    @%p6 bra REM_2B_SKIP;
    rem.u64 %rd13, %rd13, %rd12;
REM_2B_SKIP:
    sub.s32 %rs1, %rs1, 1;
    bra REM_2B_LOOP;
REM_2B_DONE:

    mul.lo.u64 %rd13, %rd13, %rd16;
    rem.u64 %rd13, %rd13, %rd12;
    cvt.u32.u64 %r21, %rd13;

    mul.lo.u32 %r22, %r19, %r4;
    add.u32 %r22, %r22, %r10;
    mul.wide.u32 %rd21, %r22, 4;
    add.u64 %rd21, %rd7, %rd21;
    st.global.u32 [%rd21], %r21;

    add.u32 %r19, %r19, 1;
    bra BA_J_LOOP;

INIT_NEXT:
    add.u32 %r10, %r10, 256;
    bra INIT_PRIME_LOOP;

INIT_DONE:
    ret;
}

// Kernel 1: Persistent-CTA 16-Poly Gray-Code + Warp-Cooperative Small Primes + L2 Bucket Sieve + Fused SRAM Divisor Extract!
.visible .entry siqs_sieve_gray_extract(
    .param .u64 param_primes,
    .param .u64 param_fastmod,
    .param .u64 param_logs,
    .param .u64 param_soln1,
    .param .u64 param_soln2,
    .param .u64 param_bainv,
    .param .u64 param_work_s1,
    .param .u64 param_work_s2,
    .param .u64 param_buckets,
    .param .u64 param_grp_cnt,
    .param .u64 param_hits,
    .param .u64 param_hit_cnt,
    .param .u64 param_divs_out,
    .param .u32 param_slen,
    .param .u32 param_sieve_start,
    .param .u32 param_b_small,
    .param .u32 param_b_bucket,
    .param .u32 param_sieve_end,
    .param .u32 param_stride,
    .param .u32 param_s_cnt,
    .param .u32 param_poly_shift,
    .param .u32 param_total_groups,
    .param .u32 param_cta_bkt_elems,
    .param .u32 param_bias4,
    .param .u32 param_max_hits
)
.reqntid 256, 1, 1
{
    .shared .align 16 .b8 s_sieve[32768];
    .shared .align 4 .u32 s_poly_hits[128];
    .shared .align 4 .u32 s_bkt_cnt[16];
    .shared .align 4 .u32 s_poly_cnt;
    .shared .align 4 .u32 s_gbase;
    .shared .align 4 .u32 s_grp_id;

    .reg .pred %p<16>;
    .reg .u32 %r<68>;
    .reg .u64 %rd<40>;

    ld.param.u64 %rd1,  [param_primes];
    ld.param.u64 %rd24, [param_fastmod];
    ld.param.u64 %rd2,  [param_logs];
    ld.param.u64 %rd33, [param_soln1];
    ld.param.u64 %rd34, [param_soln2];
    ld.param.u64 %rd35, [param_bainv];
    ld.param.u64 %rd26, [param_work_s1];
    ld.param.u64 %rd27, [param_work_s2];
    ld.param.u64 %rd36, [param_buckets];
    ld.param.u64 %rd37, [param_grp_cnt];
    ld.param.u64 %rd6,  [param_hits];
    ld.param.u64 %rd7,  [param_hit_cnt];
    ld.param.u64 %rd28, [param_divs_out];

    ld.param.u32 %r1,  [param_slen];
    ld.param.u32 %r2,  [param_sieve_start];
    ld.param.u32 %r56, [param_b_small];
    ld.param.u32 %r57, [param_b_bucket];
    ld.param.u32 %r3,  [param_sieve_end];
    ld.param.u32 %r4,  [param_stride];
    ld.param.u32 %r5,  [param_s_cnt];
    ld.param.u32 %r6,  [param_poly_shift];
    ld.param.u32 %r58, [param_total_groups];
    ld.param.u32 %r59, [param_cta_bkt_elems];
    ld.param.u32 %r7,  [param_bias4];
    ld.param.u32 %r8,  [param_max_hits];

    mov.u32 %r60, %ctaid.x;             // physical persistent CTA slot (0..worker_ctas-1)
    mov.u32 %r10, %tid.x;               // tid (0..255)
    shr.u32 %r61, %r10, 5;              // warp_id (0..7)
    and.b32 %r62, %r10, 31;             // lane_id (0..31)

    // Bind per-CTA L2-resident cur_s1 (%rd26), cur_s2 (%rd27), and cta_buckets (%rd36) ONCE!
    mul.lo.u32 %r35, %r60, %r4;
    mul.wide.u32 %rd8, %r35, 4;
    add.u64 %rd26, %rd26, %rd8;
    add.u64 %rd27, %rd27, %rd8;

    mul.wide.u32 %rd8, %r60, %r59;
    shl.b64 %rd8, %rd8, 2;
    add.u64 %rd36, %rd36, %rd8;

    mov.u64 %rd20, s_sieve;
    mov.u64 %rd29, s_poly_hits;
    mov.u64 %rd30, s_poly_cnt;
    mov.u64 %rd31, s_gbase;
    mov.u64 %rd38, s_bkt_cnt;
    mov.u64 %rd39, s_grp_id;

    sub.u32 %r33, %r6, 4;               // groups_per_fam_shift = poly_shift - 4

    // ==================== PERSISTENT WORK-STEALING GROUP LOOP ====================
PERSIST_GRP_LOOP:
    setp.ne.u32 %p1, %r10, 0;
    @%p1 bra WAIT_STEAL_GRP;
    atom.global.add.u32 %r9, [%rd37], 1;
    st.shared.u32 [%rd39], %r9;
WAIT_STEAL_GRP:
    bar.sync 0;
    ld.shared.u32 %r9, [%rd39];         // %r9 = stolen group_id
    setp.ge.u32 %p1, %r9, %r58;
    @%p1 bra DONE_ALL_POLYS;

    shr.u32 %r11, %r9, %r33;            // fam
    mov.u32 %r12, 1;
    shl.b32 %r12, %r12, %r33;
    sub.u32 %r12, %r12, 1;
    and.b32 %r12, %r9, %r12;            // group_in_fam
    shl.b32 %r34, %r12, 4;              // nu_base (bottom 4 bits == 0!)

    // Compute family pointers %rd3 (soln1), %rd4 (soln2), %rd5 (bainv) from immutable bases:
    mul.lo.u32 %r13, %r11, %r4;
    mul.wide.u32 %rd8, %r13, 4;
    add.u64 %rd3, %rd33, %rd8;
    add.u64 %rd4, %rd34, %rd8;
    mul.lo.u32 %r14, %r13, %r5;
    mul.wide.u32 %rd9, %r14, 4;
    add.u64 %rd5, %rd35, %rd9;

    // ==================== STEP 0: Initialize cur_s1, cur_s2 for nu_base ONCE ====================
    add.u32 %r18, %r10, 2;
INIT_GRP_LOOP:
    setp.ge.u32 %p1, %r18, %r3;
    @%p1 bra INIT_GRP_DONE;

    mul.wide.u32 %rd10, %r18, 4;
    add.u64 %rd11, %rd3, %rd10;
    ld.global.nc.u32 %r20, [%rd11];
    setp.ge.u32 %p2, %r20, %r1;
    @%p2 bra INIT_GRP_STORE_SENTINEL;

    add.u64 %rd12, %rd4, %rd10;
    ld.global.nc.u32 %r21, [%rd12];

    setp.eq.u32 %p3, %r12, 0;
    @%p3 bra INIT_GRP_STORE;

    add.u64 %rd13, %rd1, %rd10;
    ld.global.nc.u32 %r19, [%rd13];
    mul.wide.u32 %rd25, %r18, 8;
    add.u64 %rd25, %rd24, %rd25;
    ld.global.nc.v2.u32 {%r40, %r41}, [%rd25];

    mov.u32 %r23, 5;
    mov.u32 %r24, %r12;
GRP_BA_LOOP:
    setp.eq.u32 %p4, %r24, 0;
    @%p4 bra GRP_BA_MOD;
    and.b32 %r25, %r24, 1;
    setp.eq.u32 %p5, %r25, 0;
    @%p5 bra GRP_BA_SKIP;
    mul.lo.u32 %r26, %r23, %r4;
    add.u32 %r26, %r26, %r18;
    mul.wide.u32 %rd15, %r26, 4;
    add.u64 %rd15, %rd5, %rd15;
    ld.global.nc.u32 %r27, [%rd15];
    add.u32 %r20, %r20, %r27;
    add.u32 %r21, %r21, %r27;
GRP_BA_SKIP:
    shr.u32 %r24, %r24, 1;
    add.u32 %r23, %r23, 1;
    bra GRP_BA_LOOP;

GRP_BA_MOD:
    mul.hi.u32 %r42, %r20, %r40;
    shr.u32    %r42, %r42, %r41;
    mul.lo.u32 %r43, %r42, %r19;
    sub.u32    %r20, %r20, %r43;

    mul.hi.u32 %r42, %r21, %r40;
    shr.u32    %r42, %r42, %r41;
    mul.lo.u32 %r43, %r42, %r19;
    sub.u32    %r21, %r21, %r43;
    bra INIT_GRP_STORE;

INIT_GRP_STORE_SENTINEL:
    mov.u32 %r20, %r1;
    mov.u32 %r21, %r1;

INIT_GRP_STORE:
    add.u64 %rd11, %rd26, %rd10;
    st.global.u32 [%rd11], %r20;
    add.u64 %rd12, %rd27, %rd10;
    st.global.u32 [%rd12], %r21;

    add.u32 %r18, %r18, 256;
    bra INIT_GRP_LOOP;

INIT_GRP_DONE:
    bar.sync 0;

    // ==================== LOOP OVER 16 POLYNOMIALS IN 4-BIT GRAY CODE ====================
    mov.u32 %r36, 0;
GRAY_POLY_LOOP:
    setp.ge.u32 %p1, %r36, 16;
    @%p1 bra PERSIST_GRP_LOOP;

    shr.u32 %r37, %r36, 1;
    xor.b32 %r37, %r36, %r37;           // gray = g_step ^ (g_step >> 1)

    setp.eq.u32 %p2, %r36, 0;
    @%p2 bra ROOTS_UPDATED_FOR_STEP;

    brev.b32 %r38, %r36;
    clz.b32  %r38, %r38;                // ell in 0..3
    add.u32  %r39, %r38, 1;             // j_row in 1..4
    shr.u32  %r44, %r37, %r38;
    and.b32  %r44, %r44, 1;
    setp.ne.u32 %p3, %r44, 0;

    mul.lo.u32 %r45, %r39, %r4;
    add.u32 %r18, %r10, 2;
GRAY_STEP_PRIMES:
    setp.ge.u32 %p4, %r18, %r3;
    @%p4 bra GRAY_STEP_DONE;

    mul.wide.u32 %rd10, %r18, 4;
    add.u64 %rd11, %rd26, %rd10;
    ld.global.u32 %r20, [%rd11];
    setp.ge.u32 %p5, %r20, %r1;
    @%p5 bra GRAY_STEP_NEXT;

    add.u64 %rd12, %rd27, %rd10;
    ld.global.u32 %r21, [%rd12];
    add.u64 %rd13, %rd1, %rd10;
    ld.global.nc.u32 %r19, [%rd13];

    add.u32 %r26, %r45, %r18;
    mul.wide.u32 %rd15, %r26, 4;
    add.u64 %rd15, %rd5, %rd15;
    ld.global.nc.u32 %r27, [%rd15];

    @!%p3 bra GRAY_SUB_D;
    add.u32 %r20, %r20, %r27;
    setp.ge.u32 %p6, %r20, %r19;
    @%p6 sub.u32 %r20, %r20, %r19;
    add.u32 %r21, %r21, %r27;
    setp.ge.u32 %p6, %r21, %r19;
    @%p6 sub.u32 %r21, %r21, %r19;
    bra GRAY_STORE_S;

GRAY_SUB_D:
    setp.lt.u32 %p6, %r20, %r27;
    @%p6 add.u32 %r20, %r20, %r19;
    sub.u32 %r20, %r20, %r27;
    setp.lt.u32 %p6, %r21, %r27;
    @%p6 add.u32 %r21, %r21, %r19;
    sub.u32 %r21, %r21, %r27;

GRAY_STORE_S:
    st.global.u32 [%rd11], %r20;
    st.global.u32 [%rd12], %r21;

GRAY_STEP_NEXT:
    add.u32 %r18, %r18, 256;
    bra GRAY_STEP_PRIMES;

GRAY_STEP_DONE:
    bar.sync 0;

ROOTS_UPDATED_FOR_STEP:
    // bid = (fam << poly_shift) | nu_base | gray
    shl.b32 %r46, %r11, %r6;
    or.b32  %r46, %r46, %r34;
    or.b32  %r46, %r46, %r37;

    // Zero s_bkt_cnt[0..15] and s_poly_cnt
    setp.ge.u32 %p2, %r10, 16;
    @%p2 bra SKIP_ZERO_BKTS;
    mul.wide.u32 %rd10, %r10, 4;
    add.u64 %rd10, %rd38, %rd10;
    st.shared.u32 [%rd10], 0;
    setp.ne.u32 %p3, %r10, 0;
    @%p3 bra SKIP_ZERO_BKTS;
    st.shared.u32 [%rd30], 0;
SKIP_ZERO_BKTS:
    bar.sync 0;

    // ==================== BUCKET SCATTER PASS (p >= 8192, ZERO Barrett divisions!) ====================
    add.u32 %r18, %r57, %r10;
BKT_SCATTER_LOOP:
    setp.ge.u32 %p3, %r18, %r3;
    @%p3 bra BKT_SCATTER_DONE;

    mul.wide.u32 %rd10, %r18, 4;
    add.u64 %rd11, %rd26, %rd10;
    ld.global.u32 %r20, [%rd11];
    setp.ge.u32 %p4, %r20, %r1;
    @%p4 bra BKT_SCATTER_NEXT;

    add.u64 %rd12, %rd27, %rd10;
    ld.global.u32 %r21, [%rd12];
    add.u64 %rd13, %rd1, %rd10;
    ld.global.nc.u32 %r19, [%rd13];     // p
    add.u64 %rd14, %rd2, %rd10;
    ld.global.nc.u32 %r22, [%rd14];     // lp
    shl.b32 %r63, %r22, 16;             // lp << 16

SCAT_S1:
    setp.ge.u32 %p8, %r20, %r1;
    @%p8 bra SCAT_S2;
    shr.u32 %r64, %r20, 15;             // bkt = x1 >> 15
    and.b32 %r65, %r20, 0x7fff;         // off = x1 & 0x7fff
    or.b32  %r65, %r65, %r63;           // packed = (lp << 16) | off
    mul.wide.u32 %rd15, %r64, 4;
    add.u64 %rd15, %rd38, %rd15;
    atom.shared.add.u32 %r66, [%rd15], 1;
    setp.ge.u32 %p9, %r66, 40960;
    @%p9 bra SCAT_S1_ADV;
    mad.lo.u32 %r67, %r64, 40960, %r66;
    mul.wide.u32 %rd16, %r67, 4;
    add.u64 %rd16, %rd36, %rd16;
    st.global.u32 [%rd16], %r65;
SCAT_S1_ADV:
    add.u32 %r20, %r20, %r19;
    bra SCAT_S1;

SCAT_S2:
    setp.ge.u32 %p8, %r21, %r1;
    @%p8 bra BKT_SCATTER_NEXT;
    shr.u32 %r64, %r21, 15;
    and.b32 %r65, %r21, 0x7fff;
    or.b32  %r65, %r65, %r63;
    mul.wide.u32 %rd15, %r64, 4;
    add.u64 %rd15, %rd38, %rd15;
    atom.shared.add.u32 %r66, [%rd15], 1;
    setp.ge.u32 %p9, %r66, 40960;
    @%p9 bra SCAT_S2_ADV;
    mad.lo.u32 %r67, %r64, 40960, %r66;
    mul.wide.u32 %rd16, %r67, 4;
    add.u64 %rd16, %rd36, %rd16;
    st.global.u32 [%rd16], %r65;
SCAT_S2_ADV:
    add.u32 %r21, %r21, %r19;
    bra SCAT_S2;

BKT_SCATTER_NEXT:
    add.u32 %r18, %r18, 256;
    bra BKT_SCATTER_LOOP;

BKT_SCATTER_DONE:
    bar.sync 0;

    // ==================== SIEVE 32 KB CHUNKS IN SRAM ====================
    mov.u32 %r15, 0;
CHUNK_LOOP:
    setp.ge.u32 %p1, %r15, %r1;
    @%p1 bra CHUNKS_FINISHED;

    mov.u32 %r16, %r10;
ZERO_LOOP:
    setp.ge.u32 %p2, %r16, 8192;
    @%p2 bra ZERO_DONE;
    shl.b32 %r17, %r16, 2;
    cvt.u64.u32 %rd21, %r17;
    add.u64 %rd21, %rd20, %rd21;
    st.shared.u32 [%rd21], 0;
    add.u32 %r16, %r16, 256;
    bra ZERO_LOOP;
ZERO_DONE:
    bar.sync 0;

    // --- Tier 1: Warp-Cooperative Small Primes (32 lanes per prime, p < 4096, zero bar.sync tail stall!) ---
    add.u32 %r18, %r2, %r61;            // i = sieve_start + warp_id
WARP_SMALL_LOOP:
    setp.ge.u32 %p3, %r18, %r56;
    @%p3 bra WARP_SMALL_DONE;

    mul.wide.u32 %rd10, %r18, 4;
    add.u64 %rd11, %rd26, %rd10;
    ld.global.u32 %r20, [%rd11];
    setp.ge.u32 %p4, %r20, %r1;
    @%p4 bra WARP_SMALL_NEXT;

    add.u64 %rd12, %rd27, %rd10;
    ld.global.u32 %r21, [%rd12];
    add.u64 %rd13, %rd1, %rd10;
    ld.global.nc.u32 %r19, [%rd13];     // p
    add.u64 %rd14, %rd2, %rd10;
    ld.global.nc.u32 %r22, [%rd14];     // lp

    setp.eq.u32 %p8, %r15, 0;
    @%p8 bra WS_READY;

    mul.wide.u32 %rd25, %r18, 8;
    add.u64 %rd25, %rd24, %rd25;
    ld.global.nc.v2.u32 {%r40, %r41}, [%rd25];

    setp.ge.u32 %p8, %r20, %r15;
    @%p8 bra WS1_SUB;
    sub.u32 %r26, %r15, 1;
    sub.u32 %r26, %r26, %r20;
    mul.hi.u32 %r42, %r26, %r40;
    shr.u32    %r42, %r42, %r41;
    mul.lo.u32 %r43, %r42, %r19;
    sub.u32    %r26, %r26, %r43;
    sub.u32 %r27, %r19, 1;
    sub.u32 %r20, %r27, %r26;
    bra WS2_ADJ;
WS1_SUB:
    sub.u32 %r20, %r20, %r15;

WS2_ADJ:
    setp.ge.u32 %p8, %r21, %r15;
    @%p8 bra WS2_SUB;
    sub.u32 %r26, %r15, 1;
    sub.u32 %r26, %r26, %r21;
    mul.hi.u32 %r42, %r26, %r40;
    shr.u32    %r42, %r42, %r41;
    mul.lo.u32 %r43, %r42, %r19;
    sub.u32    %r26, %r26, %r43;
    sub.u32 %r27, %r19, 1;
    sub.u32 %r21, %r27, %r26;
    bra WS_READY;
WS2_SUB:
    sub.u32 %r21, %r21, %r15;

WS_READY:
    shl.b32 %r63, %r19, 5;              // step32 = 32 * p
    mad.lo.u32 %r20, %r62, %r19, %r20;  // x1 = s1_c + lane * p
    mad.lo.u32 %r21, %r62, %r19, %r21;  // x2 = s2_c + lane * p

WS1_WALK:
    setp.ge.u32 %p9, %r20, 32768;
    @%p9 bra WS2_WALK;
    and.b32 %r26, %r20, 0x7ffc;
    cvt.u64.u32 %rd21, %r26;
    add.u64 %rd21, %rd20, %rd21;
    and.b32 %r27, %r20, 3;
    shl.b32 %r27, %r27, 3;
    shl.b32 %r28, %r22, %r27;
    atom.shared.add.u32 %r29, [%rd21], %r28;
    add.u32 %r20, %r20, %r63;
    bra WS1_WALK;

WS2_WALK:
    setp.ge.u32 %p9, %r21, 32768;
    @%p9 bra WARP_SMALL_NEXT;
    and.b32 %r26, %r21, 0x7ffc;
    cvt.u64.u32 %rd21, %r26;
    add.u64 %rd21, %rd20, %rd21;
    and.b32 %r27, %r21, 3;
    shl.b32 %r27, %r27, 3;
    shl.b32 %r28, %r22, %r27;
    atom.shared.add.u32 %r29, [%rd21], %r28;
    add.u32 %r21, %r21, %r63;
    bra WS2_WALK;

WARP_SMALL_NEXT:
    add.u32 %r18, %r18, 8;
    bra WARP_SMALL_LOOP;
WARP_SMALL_DONE:

    // --- Tier 2: Medium Primes (4096 <= p < 8192, <= 8 hits per chunk, 1 iteration!) ---
    add.u32 %r18, %r56, %r10;
MED_PRIME_LOOP:
    setp.ge.u32 %p3, %r18, %r57;
    @%p3 bra MED_PRIME_DONE;

    mul.wide.u32 %rd10, %r18, 4;
    add.u64 %rd11, %rd26, %rd10;
    ld.global.u32 %r20, [%rd11];
    setp.ge.u32 %p4, %r20, %r1;
    @%p4 bra MED_NEXT_PRIME;

    add.u64 %rd12, %rd27, %rd10;
    ld.global.u32 %r21, [%rd12];
    add.u64 %rd13, %rd1, %rd10;
    ld.global.nc.u32 %r19, [%rd13];
    add.u64 %rd14, %rd2, %rd10;
    ld.global.nc.u32 %r22, [%rd14];

    setp.eq.u32 %p8, %r15, 0;
    @%p8 bra S1_WALK;

    mul.wide.u32 %rd25, %r18, 8;
    add.u64 %rd25, %rd24, %rd25;
    ld.global.nc.v2.u32 {%r40, %r41}, [%rd25];

    setp.ge.u32 %p8, %r20, %r15;
    @%p8 bra S1_SUB_BASE;
    sub.u32 %r26, %r15, 1;
    sub.u32 %r26, %r26, %r20;
    mul.hi.u32 %r42, %r26, %r40;
    shr.u32    %r42, %r42, %r41;
    mul.lo.u32 %r43, %r42, %r19;
    sub.u32    %r26, %r26, %r43;
    sub.u32 %r27, %r19, 1;
    sub.u32 %r20, %r27, %r26;
    bra S1_WALK;
S1_SUB_BASE:
    sub.u32 %r20, %r20, %r15;

S1_WALK:
    setp.ge.u32 %p9, %r20, 32768;
    @%p9 bra S1_DONE;
    and.b32 %r26, %r20, 0x7ffc;
    cvt.u64.u32 %rd21, %r26;
    add.u64 %rd21, %rd20, %rd21;
    and.b32 %r27, %r20, 3;
    shl.b32 %r27, %r27, 3;
    shl.b32 %r28, %r22, %r27;
    atom.shared.add.u32 %r29, [%rd21], %r28;
    add.u32 %r20, %r20, %r19;
    bra S1_WALK;
S1_DONE:

    setp.eq.u32 %p8, %r15, 0;
    @%p8 bra S2_WALK;
    setp.ge.u32 %p8, %r21, %r15;
    @%p8 bra S2_SUB_BASE;
    sub.u32 %r26, %r15, 1;
    sub.u32 %r26, %r26, %r21;
    mul.hi.u32 %r42, %r26, %r40;
    shr.u32    %r42, %r42, %r41;
    mul.lo.u32 %r43, %r42, %r19;
    sub.u32    %r26, %r26, %r43;
    sub.u32 %r27, %r19, 1;
    sub.u32 %r21, %r27, %r26;
    bra S2_WALK;
S2_SUB_BASE:
    sub.u32 %r21, %r21, %r15;

S2_WALK:
    setp.ge.u32 %p9, %r21, 32768;
    @%p9 bra MED_NEXT_PRIME;
    and.b32 %r26, %r21, 0x7ffc;
    cvt.u64.u32 %rd21, %r26;
    add.u64 %rd21, %rd20, %rd21;
    and.b32 %r27, %r21, 3;
    shl.b32 %r27, %r27, 3;
    shl.b32 %r28, %r22, %r27;
    atom.shared.add.u32 %r29, [%rd21], %r28;
    add.u32 %r21, %r21, %r19;
    bra S2_WALK;

MED_NEXT_PRIME:
    add.u32 %r18, %r18, 256;
    bra MED_PRIME_LOOP;
MED_PRIME_DONE:

    // --- Tier 3: Coalesced Lockstep Bucket Drain (100% coalesced L2 reads, zero loops/divisions!) ---
    shr.u32 %r64, %r15, 15;             // chunk_idx
    mul.wide.u32 %rd15, %r64, 4;
    add.u64 %rd15, %rd38, %rd15;
    ld.shared.u32 %r65, [%rd15];
    min.u32 %r65, %r65, 40960;          // cnt

    mul.lo.u32 %r66, %r64, 40960;
    mul.wide.u32 %rd16, %r66, 4;
    add.u64 %rd16, %rd36, %rd16;        // bkt_ptr

    mov.u32 %r16, %r10;
BKT_DRAIN_LOOP:
    setp.ge.u32 %p9, %r16, %r65;
    @%p9 bra BKT_DRAIN_DONE;
    mul.wide.u32 %rd17, %r16, 4;
    add.u64 %rd17, %rd16, %rd17;
    ld.global.u32 %r67, [%rd17];        // packed = (lp << 16) | off
    and.b32 %r20, %r67, 0x7fff;         // off
    shr.u32 %r22, %r67, 16;             // lp

    and.b32 %r26, %r20, 0x7ffc;
    cvt.u64.u32 %rd21, %r26;
    add.u64 %rd21, %rd20, %rd21;
    and.b32 %r27, %r20, 3;
    shl.b32 %r27, %r27, 3;
    shl.b32 %r28, %r22, %r27;
    atom.shared.add.u32 %r29, [%rd21], %r28;

    add.u32 %r16, %r16, 256;
    bra BKT_DRAIN_LOOP;
BKT_DRAIN_DONE:
    bar.sync 0;

    mov.u32 %r16, %r10;
SCAN_LOOP:
    setp.ge.u32 %p10, %r16, 8192;
    @%p10 bra SCAN_DONE;
    shl.b32 %r17, %r16, 2;
    cvt.u64.u32 %rd21, %r17;
    add.u64 %rd21, %rd20, %rd21;
    ld.shared.u32 %r27, [%rd21];
    add.u32 %r27, %r27, %r7;
    and.b32 %r27, %r27, 0x80808080;
    setp.eq.u32 %p11, %r27, 0;
    @%p11 bra SCAN_NEXT;

    and.b32 %r28, %r27, 0x00000080;
    setp.eq.u32 %p11, %r28, 0;
    @%p11 bra CHK_B1;
    atom.shared.add.u32 %r31, [%rd30], 1;
    setp.ge.u32 %p11, %r31, 128;
    @%p11 bra CHK_B1;
    add.u32 %r32, %r15, %r17;
    mul.wide.u32 %rd16, %r31, 4;
    add.u64 %rd16, %rd29, %rd16;
    st.shared.u32 [%rd16], %r32;

CHK_B1:
    and.b32 %r28, %r27, 0x00008000;
    setp.eq.u32 %p11, %r28, 0;
    @%p11 bra CHK_B2;
    atom.shared.add.u32 %r31, [%rd30], 1;
    setp.ge.u32 %p11, %r31, 128;
    @%p11 bra CHK_B2;
    add.u32 %r32, %r15, %r17;
    add.u32 %r32, %r32, 1;
    mul.wide.u32 %rd16, %r31, 4;
    add.u64 %rd16, %rd29, %rd16;
    st.shared.u32 [%rd16], %r32;

CHK_B2:
    and.b32 %r28, %r27, 0x00800000;
    setp.eq.u32 %p11, %r28, 0;
    @%p11 bra CHK_B3;
    atom.shared.add.u32 %r31, [%rd30], 1;
    setp.ge.u32 %p11, %r31, 128;
    @%p11 bra CHK_B3;
    add.u32 %r32, %r15, %r17;
    add.u32 %r32, %r32, 2;
    mul.wide.u32 %rd16, %r31, 4;
    add.u64 %rd16, %rd29, %rd16;
    st.shared.u32 [%rd16], %r32;

CHK_B3:
    and.b32 %r28, %r27, 0x80000000;
    setp.eq.u32 %p11, %r28, 0;
    @%p11 bra SCAN_NEXT;
    atom.shared.add.u32 %r31, [%rd30], 1;
    setp.ge.u32 %p11, %r31, 128;
    @%p11 bra SCAN_NEXT;
    add.u32 %r32, %r15, %r17;
    add.u32 %r32, %r32, 3;
    mul.wide.u32 %rd16, %r31, 4;
    add.u64 %rd16, %rd29, %rd16;
    st.shared.u32 [%rd16], %r32;

SCAN_NEXT:
    add.u32 %r16, %r16, 256;
    bra SCAN_LOOP;
SCAN_DONE:
    bar.sync 0;

    add.u32 %r15, %r15, 32768;
    bra CHUNK_LOOP;

CHUNKS_FINISHED:
    // ==================== FUSED IN-SRAM MULTI-HIT DIVISOR EXTRACTION ====================
    ld.shared.u32 %r47, [%rd30];
    min.u32 %r47, %r47, 128;
    setp.eq.u32 %p1, %r47, 0;
    @%p1 bra NEXT_GRAY_POLY;

    // Each hit uses 56 * 4 = 224 bytes in s_sieve (128 * 224 = 28672 <= 32768!)
    setp.ge.u32 %p2, %r10, %r47;
    @%p2 bra SKIP_HDR_ZERO;
    mul.lo.u32 %r48, %r10, 224;
    cvt.u64.u32 %rd21, %r48;
    add.u64 %rd21, %rd20, %rd21;
    st.shared.u32 [%rd21], 0;
SKIP_HDR_ZERO:
    setp.ne.u32 %p3, %r10, 0;
    @%p3 bra WAIT_HDR_ZERO;
    atom.global.add.u32 %r49, [%rd7], %r47;
    st.shared.u32 [%rd31], %r49;
WAIT_HDR_ZERO:
    bar.sync 0;

    ld.shared.u32 %r49, [%rd31];
    setp.ge.u32 %p1, %r49, %r8;
    @%p1 bra NEXT_GRAY_POLY;

    sub.u32 %r50, %r8, %r49;
    min.u32 %r47, %r47, %r50;

    add.u32 %r18, %r10, 2;
FUSED_DIV_PRIME_LOOP:
    setp.ge.u32 %p2, %r18, %r3;
    @%p2 bra FUSED_DIV_PRIME_DONE;

    mul.wide.u32 %rd10, %r18, 4;
    add.u64 %rd11, %rd26, %rd10;
    ld.global.u32 %r20, [%rd11];
    setp.ge.u32 %p3, %r20, %r1;
    @%p3 bra FUSED_DIV_NEXT_PRIME;

    add.u64 %rd12, %rd27, %rd10;
    ld.global.u32 %r21, [%rd12];
    add.u64 %rd13, %rd1, %rd10;
    ld.global.nc.u32 %r19, [%rd13];
    mul.wide.u32 %rd25, %r18, 8;
    add.u64 %rd25, %rd24, %rd25;
    ld.global.nc.v2.u32 {%r40, %r41}, [%rd25];

    mov.u32 %r51, 0;
FUSED_HIT_INNER:
    setp.ge.u32 %p4, %r51, %r47;
    @%p4 bra FUSED_DIV_NEXT_PRIME;

    mul.wide.u32 %rd16, %r51, 4;
    add.u64 %rd16, %rd29, %rd16;
    ld.shared.u32 %r32, [%rd16];

    mul.hi.u32 %r42, %r32, %r40;
    shr.u32    %r42, %r42, %r41;
    mul.lo.u32 %r43, %r42, %r19;
    sub.u32    %r28, %r32, %r43;

    setp.eq.u32 %p5, %r28, %r20;
    setp.eq.u32 %p6, %r28, %r21;
    or.pred %p5, %p5, %p6;
    @!%p5 bra FUSED_HIT_STEP;

    mul.lo.u32 %r52, %r51, 224;
    cvt.u64.u32 %rd21, %r52;
    add.u64 %rd21, %rd20, %rd21;
    atom.shared.add.u32 %r53, [%rd21], 1;
    setp.ge.u32 %p7, %r53, 55;
    @%p7 bra FUSED_HIT_STEP;
    mul.wide.u32 %rd22, %r53, 4;
    add.u64 %rd22, %rd21, %rd22;
    st.shared.u32 [%rd22 + 4], %r18;

FUSED_HIT_STEP:
    add.u32 %r51, %r51, 1;
    bra FUSED_HIT_INNER;

FUSED_DIV_NEXT_PRIME:
    add.u32 %r18, %r18, 256;
    bra FUSED_DIV_PRIME_LOOP;

FUSED_DIV_PRIME_DONE:
    bar.sync 0;

    setp.ge.u32 %p2, %r10, %r47;
    @%p2 bra WAIT_FLUSH_HITS;

    add.u32 %r50, %r49, %r10;
    mul.wide.u32 %rd16, %r10, 4;
    add.u64 %rd16, %rd29, %rd16;
    ld.shared.u32 %r32, [%rd16];

    mul.wide.u32 %rd17, %r50, 8;
    add.u64 %rd17, %rd6, %rd17;
    st.global.v2.u32 [%rd17], {%r46, %r32};

    mul.lo.u32 %r52, %r10, 224;
    cvt.u64.u32 %rd21, %r52;
    add.u64 %rd21, %rd20, %rd21;
    ld.shared.u32 %r53, [%rd21];
    min.u32 %r53, %r53, 55;

    mul.lo.u32 %r54, %r50, 56;
    mul.wide.u32 %rd22, %r54, 4;
    add.u64 %rd22, %rd28, %rd22;
    st.global.u32 [%rd22], %r53;

    mov.u32 %r51, 0;
FLUSH_DIV_ELEMS:
    setp.ge.u32 %p3, %r51, %r53;
    @%p3 bra WAIT_FLUSH_HITS;
    mul.wide.u32 %rd23, %r51, 4;
    add.u64 %rd14, %rd21, %rd23;
    ld.shared.u32 %r55, [%rd14 + 4];
    add.u64 %rd15, %rd22, %rd23;
    st.global.u32 [%rd15 + 4], %r55;
    add.u32 %r51, %r51, 1;
    bra FLUSH_DIV_ELEMS;

WAIT_FLUSH_HITS:
    bar.sync 0;

NEXT_GRAY_POLY:
    add.u32 %r36, %r36, 1;
    bra GRAY_POLY_LOOP;

DONE_ALL_POLYS:
    ret;
}

// Kernel 2: Exact 256-bit |g(x)| evaluation via 2-adic inverse a^-1 mod 2^256 + trial division +
// 64-bit Montgomery Fermat AND 128-bit Word-by-Word Montgomery Fermat (up to 95 bits!) + compaction
.visible .entry siqs_cofactor_filter(
    .param .u64 param_primes,
    .param .u64 param_limbs,
    .param .u64 param_chosen,
    .param .u64 param_hits,
    .param .u64 param_divs,
    .param .u64 param_rel_out,
    .param .u64 param_rel_cnt,
    .param .u64 param_kn0,
    .param .u64 param_kn1,
    .param .u64 param_kn2,
    .param .u64 param_kn3,
    .param .u64 param_sq0,
    .param .u64 param_sq1,
    .param .u64 param_sq2,
    .param .u64 param_sq3,
    .param .u64 param_lp_bound,
    .param .u64 param_max_cof_lo,
    .param .u64 param_max_cof_hi,
    .param .u32 param_valid_hits,
    .param .u32 param_mhalf,
    .param .u32 param_s_cnt,
    .param .u32 param_sieve_end,
    .param .u32 param_f_total,
    .param .u32 param_poly_shift,
    .param .u32 param_max_rels
)
.reqntid 128, 1, 1
{
    .local .align 4 .u32 l_exp[56];
    .reg .pred %p<16>;
    .reg .u32 %r<48>;
    .reg .s32 %rs<6>;
    .reg .u64 %rd<72>;

    mov.u32 %r1, %ctaid.x;
    mov.u32 %r2, %tid.x;
    mad.lo.u32 %r0, %r1, 128, %r2;
    ld.param.u32 %r3, [param_valid_hits];
    setp.ge.u32 %p1, %r0, %r3;
    @%p1 bra COF_RET;

    ld.param.u64 %rd1, [param_primes];
    ld.param.u64 %rd2, [param_limbs];
    ld.param.u64 %rd3, [param_chosen];
    ld.param.u64 %rd4, [param_hits];
    ld.param.u64 %rd5, [param_divs];
    ld.param.u64 %rd6, [param_rel_out];
    ld.param.u64 %rd7, [param_rel_cnt];

    ld.param.u32 %r4, [param_mhalf];
    ld.param.u32 %r5, [param_s_cnt];
    ld.param.u32 %r6, [param_sieve_end];
    ld.param.u32 %r7, [param_f_total];
    ld.param.u32 %r8, [param_poly_shift];
    ld.param.u32 %r9, [param_max_rels];

    mul.wide.u32 %rd8, %r0, 8;
    add.u64 %rd8, %rd4, %rd8;
    ld.global.nc.v2.u32 {%r10, %r11}, [%rd8];

    shr.u32 %r12, %r10, %r8;
    mov.u32 %r13, 1;
    shl.b32 %r13, %r13, %r8;
    sub.u32 %r13, %r13, 1;
    and.b32 %r13, %r10, %r13;

    mul.wide.u32 %rd9, %r12, 720;
    add.u64 %rd9, %rd2, %rd9;

    // Load 256-bit a = (%rd64, %rd12, %rd11, %rd10)
    ld.global.nc.u64 %rd10, [%rd9];
    ld.global.nc.u64 %rd11, [%rd9 + 8];
    ld.global.nc.u64 %rd12, [%rd9 + 16];
    ld.global.nc.u64 %rd64, [%rd9 + 24];

    // Load 256-bit b = (%rd65, %rd15, %rd14, %rd13), sign %p2 = false
    ld.global.nc.u64 %rd13, [%rd9 + 48];
    ld.global.nc.u64 %rd14, [%rd9 + 56];
    ld.global.nc.u64 %rd15, [%rd9 + 64];
    ld.global.nc.u64 %rd65, [%rd9 + 72];
    setp.eq.u32 %p2, 1, 0;

    mov.u32 %r14, %r13;
    mov.u32 %r15, 1;
NU_B_LOOP:
    setp.eq.u32 %p3, %r14, 0;
    @%p3 bra NU_B_DONE;
    and.b32 %r16, %r14, 1;
    setp.eq.u32 %p3, %r16, 0;
    @%p3 bra NU_B_SKIP;

    add.u32 %r17, %r15, 1;
    mul.wide.u32 %rd19, %r17, 48;
    add.u64 %rd19, %rd9, %rd19;
    ld.global.nc.u64 %rd16, [%rd19];
    ld.global.nc.u64 %rd17, [%rd19 + 8];
    ld.global.nc.u64 %rd18, [%rd19 + 16];
    ld.global.nc.u64 %rd66, [%rd19 + 24];

    @%p2 bra B_ADD_MAG;
    // Compare (b3,b2,b1,b0) >= (jb3,jb2,jb1,jb0) via borrow test!
    sub.cc.u64  %rd24, %rd13, %rd16;
    subc.cc.u64 %rd25, %rd14, %rd17;
    subc.cc.u64 %rd26, %rd15, %rd18;
    subc.cc.u64 %rd27, %rd65, %rd66;
    subc.u64    %rd28, 0, 0;            // 0 if b >= jb, -1 if borrow!
    setp.ne.u64 %p4, %rd28, 0;
    @%p4 bra B_FLIP_SIGN;

    mov.u64 %rd13, %rd24;
    mov.u64 %rd14, %rd25;
    mov.u64 %rd15, %rd26;
    mov.u64 %rd65, %rd27;
    bra NU_B_SKIP;

B_FLIP_SIGN:
    sub.cc.u64  %rd13, %rd16, %rd13;
    subc.cc.u64 %rd14, %rd17, %rd14;
    subc.cc.u64 %rd15, %rd18, %rd15;
    subc.u64    %rd65, %rd66, %rd65;
    setp.eq.u32 %p2, 1, 1;
    bra NU_B_SKIP;

B_ADD_MAG:
    add.cc.u64  %rd13, %rd13, %rd16;
    addc.cc.u64 %rd14, %rd14, %rd17;
    addc.cc.u64 %rd15, %rd15, %rd18;
    addc.u64    %rd65, %rd65, %rd66;

NU_B_SKIP:
    shr.u32 %r14, %r14, 1;
    add.u32 %r15, %r15, 1;
    bra NU_B_LOOP;
NU_B_DONE:

    // |x| in %rd20, x_neg in %p3
    setp.lt.u32 %p3, %r11, %r4;
    sub.u32 %r18, %r4, %r11;
    sub.u32 %r19, %r11, %r4;
    selp.u32 %r20, %r18, %r19, %p3;
    cvt.u64.u32 %rd20, %r20;

    // 256-bit a * |x| -> (%rd67, %rd23, %rd22, %rd21)
    mul.lo.u64  %rd21, %rd10, %rd20;
    mul.hi.u64  %rd24, %rd10, %rd20;
    mul.lo.u64  %rd25, %rd11, %rd20;
    mul.hi.u64  %rd26, %rd11, %rd20;
    mul.lo.u64  %rd27, %rd12, %rd20;
    mul.hi.u64  %rd28, %rd12, %rd20;
    mul.lo.u64  %rd29, %rd64, %rd20;
    add.cc.u64  %rd22, %rd24, %rd25;
    addc.cc.u64 %rd23, %rd26, %rd27;
    addc.u64    %rd67, %rd28, %rd29;

    // U = |a * x + b| in (%rd67, %rd23, %rd22, %rd21)
    xor.pred %p4, %p3, %p2;
    @%p4 bra U_DIFF_SIGN;
    add.cc.u64  %rd21, %rd21, %rd13;
    addc.cc.u64 %rd22, %rd22, %rd14;
    addc.cc.u64 %rd23, %rd23, %rd15;
    addc.u64    %rd67, %rd67, %rd65;
    bra U_READY;

U_DIFF_SIGN:
    sub.cc.u64  %rd24, %rd21, %rd13;
    subc.cc.u64 %rd25, %rd22, %rd14;
    subc.cc.u64 %rd26, %rd23, %rd15;
    subc.cc.u64 %rd27, %rd67, %rd65;
    subc.u64    %rd28, 0, 0;
    setp.ne.u64 %p5, %rd28, 0;
    @%p5 bra U_SUB_REV;
    mov.u64 %rd21, %rd24;
    mov.u64 %rd22, %rd25;
    mov.u64 %rd23, %rd26;
    mov.u64 %rd67, %rd27;
    bra U_READY;
U_SUB_REV:
    sub.cc.u64  %rd21, %rd13, %rd21;
    subc.cc.u64 %rd22, %rd14, %rd22;
    subc.cc.u64 %rd23, %rd15, %rd23;
    subc.u64    %rd67, %rd65, %rd67;
U_READY:

    // Sign of g(x): g(x) >= 0 iff U > isqrt(kN) <=> isqrt(kN) - U borrows!
    ld.param.u64 %rd28, [param_sq0];
    ld.param.u64 %rd29, [param_sq1];
    ld.param.u64 %rd30, [param_sq2];
    ld.param.u64 %rd68, [param_sq3];

    sub.cc.u64  %rd24, %rd28, %rd21;
    subc.cc.u64 %rd25, %rd29, %rd22;
    subc.cc.u64 %rd26, %rd30, %rd23;
    subc.cc.u64 %rd27, %rd68, %rd67;
    subc.u64    %rd24, 0, 0;            // -1 iff U > isqrt(kN) => g >= 0
    setp.ne.u64 %p10, %rd24, 0;
    selp.u32 %r21, 0, 1, %p10;          // r21 = g_neg (0 if U > sq, 1 if U <= sq)

    // Schoolbook U^2 mod 2^256 -> (%rd69, %rd33, %rd32, %rd31) where U = (%rd67, %rd23, %rd22, %rd21)
    mul.lo.u64  %rd31, %rd21, %rd21;
    mul.hi.u64  %rd24, %rd21, %rd21;
    mul.lo.u64  %rd25, %rd21, %rd22;
    mul.hi.u64  %rd26, %rd21, %rd22;
    add.cc.u64  %rd32, %rd24, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mul.lo.u64  %rd25, %rd21, %rd23;
    mul.hi.u64  %rd26, %rd21, %rd23;
    add.cc.u64  %rd33, %rd24, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mad.lo.u64  %rd69, %rd21, %rd67, %rd24;

    mul.lo.u64  %rd25, %rd22, %rd21;
    mul.hi.u64  %rd26, %rd22, %rd21;
    add.cc.u64  %rd32, %rd32, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mul.lo.u64  %rd25, %rd22, %rd22;
    mul.hi.u64  %rd26, %rd22, %rd22;
    add.cc.u64  %rd25, %rd25, %rd24;
    addc.u64    %rd26, %rd26, 0;
    add.cc.u64  %rd33, %rd33, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mad.lo.u64  %rd69, %rd22, %rd23, %rd69;
    add.u64     %rd69, %rd69, %rd24;

    mul.lo.u64  %rd25, %rd23, %rd21;
    mul.hi.u64  %rd26, %rd23, %rd21;
    add.cc.u64  %rd33, %rd33, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mad.lo.u64  %rd69, %rd23, %rd22, %rd69;
    add.u64     %rd69, %rd69, %rd24;

    mad.lo.u64  %rd69, %rd67, %rd21, %rd69;

    // diff = |U^2 - kN| mod 2^256 in (%rd70, %rd36, %rd35, %rd34)
    ld.param.u64 %rd28, [param_kn0];
    ld.param.u64 %rd29, [param_kn1];
    ld.param.u64 %rd30, [param_kn2];
    ld.param.u64 %rd68, [param_kn3];

    @!%p10 bra DIFF_KN_MINUS_U2;
    sub.cc.u64  %rd34, %rd31, %rd28;
    subc.cc.u64 %rd35, %rd32, %rd29;
    subc.cc.u64 %rd36, %rd33, %rd30;
    subc.u64    %rd70, %rd69, %rd68;
    bra DIFF_READY;
DIFF_KN_MINUS_U2:
    sub.cc.u64  %rd34, %rd28, %rd31;
    subc.cc.u64 %rd35, %rd29, %rd32;
    subc.cc.u64 %rd36, %rd30, %rd33;
    subc.u64    %rd70, %rd68, %rd69;
DIFF_READY:

    // Load a_inv256 from slot 14 (offset 672..696)
    ld.global.nc.u64 %rd37, [%rd9 + 672];
    ld.global.nc.u64 %rd38, [%rd9 + 680];
    ld.global.nc.u64 %rd39, [%rd9 + 688];
    ld.global.nc.u64 %rd71, [%rd9 + 696];

    // Exact |g(x)| = (diff * a_inv256) mod 2^256 in (%rd64, %rd42, %rd41, %rd40)
    mul.lo.u64  %rd40, %rd34, %rd37;
    mul.hi.u64  %rd24, %rd34, %rd37;
    mul.lo.u64  %rd25, %rd34, %rd38;
    mul.hi.u64  %rd26, %rd34, %rd38;
    add.cc.u64  %rd41, %rd24, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mul.lo.u64  %rd25, %rd34, %rd39;
    mul.hi.u64  %rd26, %rd34, %rd39;
    add.cc.u64  %rd42, %rd24, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mad.lo.u64  %rd64, %rd34, %rd71, %rd24;

    mul.lo.u64  %rd25, %rd35, %rd37;
    mul.hi.u64  %rd26, %rd35, %rd37;
    add.cc.u64  %rd41, %rd41, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mul.lo.u64  %rd25, %rd35, %rd38;
    mul.hi.u64  %rd26, %rd35, %rd38;
    add.cc.u64  %rd25, %rd25, %rd24;
    addc.u64    %rd26, %rd26, 0;
    add.cc.u64  %rd42, %rd42, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mad.lo.u64  %rd64, %rd35, %rd39, %rd64;
    add.u64     %rd64, %rd64, %rd24;

    mul.lo.u64  %rd25, %rd36, %rd37;
    mul.hi.u64  %rd26, %rd36, %rd37;
    add.cc.u64  %rd42, %rd42, %rd25;
    addc.u64    %rd24, %rd26, 0;
    mad.lo.u64  %rd64, %rd36, %rd38, %rd64;
    add.u64     %rd64, %rd64, %rd24;

    mad.lo.u64  %rd64, %rd70, %rd37, %rd64;

    or.b64 %rd43, %rd40, %rd41;
    or.b64 %rd43, %rd43, %rd42;
    or.b64 %rd43, %rd43, %rd64;
    setp.eq.u64 %p11, %rd43, 0;
    @%p11 bra COF_RET;

    mov.u64 %rd50, l_exp;
    mov.u32 %r22, 0;

    setp.eq.u32 %p11, %r21, 0;
    @%p11 bra SKIP_SIGN_EXP;
    st.local.u32 [%rd50], 1;
    mov.u32 %r22, 1;
SKIP_SIGN_EXP:

    mov.u32 %r23, 0;
STRIP2_WORD_LOOP:
    setp.ne.u64 %p11, %rd40, 0;
    @%p11 bra STRIP2_BITS;
    mov.u64 %rd40, %rd41;
    mov.u64 %rd41, %rd42;
    mov.u64 %rd42, %rd64;
    mov.u64 %rd64, 0;
    add.u32 %r23, %r23, 64;
    bra STRIP2_WORD_LOOP;
STRIP2_BITS:
    brev.b64 %rd43, %rd40;
    clz.b64  %r24, %rd43;
    setp.eq.u32 %p11, %r24, 0;
    @%p11 bra STRIP2_DONE;
    add.u32 %r23, %r23, %r24;
    sub.u32 %r25, 64, %r24;
    shr.b64 %rd40, %rd40, %r24;
    shl.b64 %rd44, %rd41, %r25;
    or.b64  %rd40, %rd40, %rd44;
    shr.b64 %rd41, %rd41, %r24;
    shl.b64 %rd44, %rd42, %r25;
    or.b64  %rd41, %rd41, %rd44;
    shr.b64 %rd42, %rd42, %r24;
    shl.b64 %rd44, %rd64, %r25;
    or.b64  %rd42, %rd42, %rd44;
    shr.b64 %rd64, %rd64, %r24;
STRIP2_DONE:
    setp.eq.u32 %p11, %r23, 0;
    @%p11 bra AFTER_POW2;
    or.b32 %r26, %r23, 1024;
    mul.wide.u32 %rd51, %r22, 4;
    add.u64 %rd51, %rd50, %rd51;
    st.local.u32 [%rd51], %r26;
    add.u32 %r22, %r22, 1;
AFTER_POW2:

    mul.wide.u32 %rd52, %r12, 56;
    add.u64 %rd52, %rd3, %rd52;

    mul.lo.u32 %r27, %r0, 56;
    mul.wide.u32 %rd53, %r27, 4;
    add.u64 %rd53, %rd5, %rd53;
    ld.global.nc.u32 %r28, [%rd53];

    mov.u32 %r29, 0;
    mov.u32 %r30, 0;

PHASE_DISPATCH:
    setp.eq.u32 %p11, %r29, 0;
    @%p11 bra PH0_LOAD;
    setp.eq.u32 %p11, %r29, 1;
    @%p11 bra PH1_LOAD;
    bra PH2_LOAD;

PH0_LOAD:
    setp.ge.u32 %p11, %r30, %r5;
    @%p11 bra NEXT_PHASE;
    mul.wide.u32 %rd51, %r30, 4;
    add.u64 %rd51, %rd52, %rd51;
    ld.global.nc.u32 %r31, [%rd51];
    mov.u32 %r32, 1;
    bra DO_DIV_PRIME;

PH1_LOAD:
    setp.ge.u32 %p11, %r30, %r28;
    @%p11 bra NEXT_PHASE;
    or.b64 %rd43, %rd41, %rd42;
    or.b64 %rd43, %rd43, %rd64;
    setp.eq.u64 %p11, %rd43, 0;
    setp.eq.u64 %p12, %rd40, 1;
    and.pred %p11, %p11, %p12;
    @%p11 bra ALL_DIVS_DONE;
    mul.wide.u32 %rd51, %r30, 4;
    add.u64 %rd51, %rd53, %rd51;
    ld.global.nc.u32 %r31, [%rd51 + 4];
    mov.u32 %r32, 0;
    bra DO_DIV_PRIME;

PH2_LOAD:
    add.u32 %r31, %r6, %r30;
    setp.ge.u32 %p11, %r31, %r7;
    @%p11 bra ALL_DIVS_DONE;
    or.b64 %rd43, %rd41, %rd42;
    or.b64 %rd43, %rd43, %rd64;
    setp.eq.u64 %p11, %rd43, 0;
    setp.eq.u64 %p12, %rd40, 1;
    and.pred %p11, %p11, %p12;
    @%p11 bra ALL_DIVS_DONE;
    mov.u32 %r32, 0;

DO_DIV_PRIME:
    mul.wide.u32 %rd51, %r31, 4;
    add.u64 %rd51, %rd1, %rd51;
    ld.global.nc.u32 %r33, [%rd51];
    cvt.u64.u32 %rd44, %r33;

DIV_OUT_REPEAT:
    setp.ne.u64 %p11, %rd64, 0;
    @%p11 bra DIV_OUT_256;
    or.b64 %rd43, %rd41, %rd42;
    setp.ne.u64 %p11, %rd43, 0;
    @%p11 bra DIV_OUT_192;
    setp.lt.u64 %p11, %rd40, %rd44;
    @%p11 bra DIV_PRIME_FINISH;
    rem.u64 %rd45, %rd40, %rd44;
    setp.ne.u64 %p11, %rd45, 0;
    @%p11 bra DIV_PRIME_FINISH;
    div.u64 %rd40, %rd40, %rd44;
    add.u32 %r32, %r32, 1;
    bra DIV_OUT_REPEAT;

DIV_OUT_256:
    shr.b64 %rd45, %rd64, 32;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    shl.b64 %rd65, %rd46, 32;

    and.b64 %rd48, %rd64, 0xffffffff;
    shl.b64 %rd45, %rd45, 32;
    or.b64  %rd45, %rd45, %rd48;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    or.b64  %rd65, %rd65, %rd46;

    shr.b64 %rd48, %rd42, 32;
    shl.b64 %rd45, %rd45, 32;
    or.b64  %rd45, %rd45, %rd48;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    shl.b64 %rd47, %rd46, 32;
    bra DIV_OUT_LOW5;

DIV_OUT_192:
    mov.u64 %rd65, 0;
    shr.b64 %rd45, %rd42, 32;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    shl.b64 %rd47, %rd46, 32;

DIV_OUT_LOW5:
    and.b64 %rd48, %rd42, 0xffffffff;
    shl.b64 %rd45, %rd45, 32;
    or.b64  %rd45, %rd45, %rd48;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    or.b64  %rd47, %rd47, %rd46;

    shr.b64 %rd48, %rd41, 32;
    shl.b64 %rd45, %rd45, 32;
    or.b64  %rd45, %rd45, %rd48;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    shl.b64 %rd49, %rd46, 32;

    and.b64 %rd48, %rd41, 0xffffffff;
    shl.b64 %rd45, %rd45, 32;
    or.b64  %rd45, %rd45, %rd48;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    or.b64  %rd49, %rd49, %rd46;

    shr.b64 %rd48, %rd40, 32;
    shl.b64 %rd45, %rd45, 32;
    or.b64  %rd45, %rd45, %rd48;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    shl.b64 %rd54, %rd46, 32;

    and.b64 %rd48, %rd40, 0xffffffff;
    shl.b64 %rd45, %rd45, 32;
    or.b64  %rd45, %rd45, %rd48;
    div.u64 %rd46, %rd45, %rd44;
    rem.u64 %rd45, %rd45, %rd44;
    or.b64  %rd54, %rd54, %rd46;

    setp.ne.u64 %p11, %rd45, 0;
    @%p11 bra DIV_PRIME_FINISH;
    mov.u64 %rd64, %rd65;
    mov.u64 %rd42, %rd47;
    mov.u64 %rd41, %rd49;
    mov.u64 %rd40, %rd54;
    add.u32 %r32, %r32, 1;
    bra DIV_OUT_REPEAT;

DIV_PRIME_FINISH:
    setp.eq.u32 %p11, %r32, 0;
    @%p11 bra STEP_IDX;
    setp.ge.u32 %p11, %r22, 55;
    @%p11 bra STEP_IDX;
    shl.b32 %r34, %r31, 10;
    or.b32  %r34, %r34, %r32;
    mul.wide.u32 %rd51, %r22, 4;
    add.u64 %rd51, %rd50, %rd51;
    st.local.u32 [%rd51], %r34;
    add.u32 %r22, %r22, 1;

STEP_IDX:
    add.u32 %r30, %r30, 1;
    bra PHASE_DISPATCH;

NEXT_PHASE:
    add.u32 %r29, %r29, 1;
    mov.u32 %r30, 0;
    setp.lt.u32 %p11, %r29, 3;
    @%p11 bra PHASE_DISPATCH;

ALL_DIVS_DONE:
    or.b64 %rd43, %rd42, %rd64;
    setp.ne.u64 %p11, %rd43, 0;
    @%p11 bra COF_RET;

    ld.param.u64 %rd44, [param_max_cof_lo];
    ld.param.u64 %rd45, [param_max_cof_hi];
    setp.gt.u64 %p11, %rd41, %rd45;
    @%p11 bra COF_RET;
    setp.eq.u64 %p11, %rd41, %rd45;
    setp.gt.u64 %p12, %rd40, %rd44;
    and.pred %p11, %p11, %p12;
    @%p11 bra COF_RET;

    setp.ne.u64 %p11, %rd41, 0;
    @%p11 bra FERMAT_128;
    ld.param.u64 %rd46, [param_lp_bound];
    setp.le.u64 %p11, %rd40, %rd46;
    @%p11 bra EMIT_REL;
    shr.b64 %rd47, %rd40, 63;
    setp.ne.u64 %p11, %rd47, 0;
    @%p11 bra FERMAT_128;

    // 64-bit Montgomery Fermat base-2 for odd %rd40 in (lp_bound, 2^63)
    mov.u64 %rd47, 1;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    sub.u64 %rd47, 0, %rd47;

    sub.u64 %rd48, 0, %rd40;
    rem.u64 %rd48, %rd48, %rd40;
    add.u64 %rd49, %rd48, %rd48;
    setp.ge.u64 %p11, %rd49, %rd40;
    @%p11 sub.u64 %rd49, %rd49, %rd40;

    mov.u64 %rd51, %rd48;
    sub.u64 %rd52, %rd40, 1;

MONT_EXP_LOOP:
    setp.eq.u64 %p11, %rd52, 0;
    @%p11 bra MONT_EXP_DONE;
    and.b64 %rd53, %rd52, 1;
    setp.eq.u64 %p12, %rd53, 0;
    @%p12 bra MONT_SQ;

    mul.lo.u64  %rd31, %rd51, %rd49;
    mul.hi.u64  %rd32, %rd51, %rd49;
    mul.lo.u64  %rd33, %rd31, %rd47;
    mul.hi.u64  %rd34, %rd33, %rd40;
    setp.ne.u64 %p13,  %rd31, 0;
    selp.u64    %rd35, 1, 0, %p13;
    add.u64     %rd51, %rd32, %rd34;
    add.u64     %rd51, %rd51, %rd35;
    setp.ge.u64 %p13,  %rd51, %rd40;
    @%p13 sub.u64 %rd51, %rd51, %rd40;

MONT_SQ:
    shr.b64 %rd52, %rd52, 1;
    setp.eq.u64 %p12, %rd52, 0;
    @%p12 bra MONT_EXP_DONE;

    mul.lo.u64  %rd31, %rd49, %rd49;
    mul.hi.u64  %rd32, %rd49, %rd49;
    mul.lo.u64  %rd33, %rd31, %rd47;
    mul.hi.u64  %rd34, %rd33, %rd40;
    setp.ne.u64 %p13,  %rd31, 0;
    selp.u64    %rd35, 1, 0, %p13;
    add.u64     %rd49, %rd32, %rd34;
    add.u64     %rd49, %rd49, %rd35;
    setp.ge.u64 %p13,  %rd49, %rd40;
    @%p13 sub.u64 %rd49, %rd49, %rd40;
    bra MONT_EXP_LOOP;

MONT_EXP_DONE:
    setp.eq.u64 %p11, %rd51, %rd48;
    @%p11 bra COF_RET;
    bra EMIT_REL;

FERMAT_128:
    // Exact 128-bit Word-by-Word Montgomery Fermat base-2 rejection for odd cof in [2^63, 2^95)!
    shr.b64 %rd47, %rd41, 31;
    setp.ne.u64 %p11, %rd47, 0;
    @%p11 bra EMIT_REL;

    mov.u64 %rd47, 1;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    mul.lo.u64 %rd48, %rd40, %rd47; sub.u64 %rd48, 2, %rd48; mul.lo.u64 %rd47, %rd47, %rd48;
    sub.u64 %rd47, 0, %rd47;

    mov.u64 %rd54, 0x4000000000000000;
    mov.u64 %rd55, 0;
    mov.s32 %rs2, 0;
F128_RN_LOOP:
    setp.ge.s32 %p12, %rs2, 66;
    @%p12 bra F128_RN_DONE;
    add.cc.u64 %rd54, %rd54, %rd54;
    addc.u64   %rd55, %rd55, %rd55;
    setp.gt.u64 %p13, %rd55, %rd41;
    setp.eq.u64 %p14, %rd55, %rd41;
    setp.ge.u64 %p15, %rd54, %rd40;
    and.pred %p14, %p14, %p15;
    or.pred  %p13, %p13, %p14;
    @!%p13 bra F128_RN_NEXT;
    sub.cc.u64 %rd54, %rd54, %rd40;
    subc.u64   %rd55, %rd55, %rd41;
F128_RN_NEXT:
    add.s32 %rs2, %rs2, 1;
    bra F128_RN_LOOP;
F128_RN_DONE:

    sub.cc.u64 %rd56, %rd40, 1;
    subc.u64   %rd57, %rd41, 0;

    setp.eq.u64 %p11, %rd57, 0;
    @%p11 bra EXP_MSB_LO;
    clz.b64 %r42, %rd57;
    sub.u32 %r42, 127, %r42;
    bra EXP_MSB_READY;
EXP_MSB_LO:
    mov.u32 %r42, 63;
EXP_MSB_READY:

    add.cc.u64 %rd58, %rd54, %rd54;
    addc.u64   %rd59, %rd55, %rd55;
    setp.gt.u64 %p13, %rd59, %rd41;
    setp.eq.u64 %p14, %rd59, %rd41;
    setp.ge.u64 %p15, %rd58, %rd40;
    and.pred %p14, %p14, %p15;
    or.pred  %p13, %p13, %p14;
    @!%p13 bra F128_INIT_OK;
    sub.cc.u64 %rd58, %rd58, %rd40;
    subc.u64   %rd59, %rd59, %rd41;
F128_INIT_OK:
    cvt.s32.u32 %rs1, %r42;
    sub.s32 %rs1, %rs1, 1;

F128_EXP_LOOP:
    setp.lt.s32 %p11, %rs1, 0;
    @%p11 bra F128_EXP_DONE;

    mul.lo.u64 %rd31, %rd58, %rd58;
    mul.hi.u64 %rd32, %rd58, %rd58;
    mul.lo.u64 %rd34, %rd58, %rd59;
    mul.hi.u64 %rd35, %rd58, %rd59;
    mul.lo.u64 %rd33, %rd59, %rd59;
    add.cc.u64 %rd32, %rd32, %rd34;
    addc.u64   %rd33, %rd33, %rd35;
    add.cc.u64 %rd32, %rd32, %rd34;
    addc.u64   %rd33, %rd33, %rd35;

    mul.lo.u64  %rd34, %rd31, %rd47;
    mul.hi.u64  %rd35, %rd34, %rd40;
    setp.ne.u64 %p12,  %rd31, 0;
    selp.u64    %rd36, 1, 0, %p12;
    mul.lo.u64  %rd37, %rd34, %rd41;
    mul.hi.u64  %rd38, %rd34, %rd41;
    add.cc.u64  %rd32, %rd32, %rd35;
    addc.u64    %rd33, %rd33, 0;
    add.cc.u64  %rd32, %rd32, %rd36;
    addc.u64    %rd33, %rd33, 0;
    add.cc.u64  %rd32, %rd32, %rd37;
    addc.u64    %rd33, %rd33, %rd38;

    mul.lo.u64  %rd34, %rd32, %rd47;
    mul.hi.u64  %rd35, %rd34, %rd40;
    setp.ne.u64 %p12,  %rd32, 0;
    selp.u64    %rd36, 1, 0, %p12;
    mul.lo.u64  %rd37, %rd34, %rd41;
    mul.hi.u64  %rd38, %rd34, %rd41;
    add.cc.u64  %rd58, %rd33, %rd35;
    addc.u64    %rd59, %rd38, 0;
    add.cc.u64  %rd58, %rd58, %rd36;
    addc.u64    %rd59, %rd59, 0;
    add.cc.u64  %rd58, %rd58, %rd37;
    addc.u64    %rd59, %rd59, 0;

    setp.gt.u64 %p13, %rd59, %rd41;
    setp.eq.u64 %p14, %rd59, %rd41;
    setp.ge.u64 %p15, %rd58, %rd40;
    and.pred %p14, %p14, %p15;
    or.pred  %p13, %p13, %p14;
    @!%p13 bra F128_REDC_OK;
    sub.cc.u64 %rd58, %rd58, %rd40;
    subc.u64   %rd59, %rd59, %rd41;
F128_REDC_OK:

    setp.ge.s32 %p13, %rs1, 64;
    @%p13 bra F128_EBIT_HI;
    cvt.u32.s32 %r43, %rs1;
    shr.b64 %rd62, %rd56, %r43;
    bra F128_EBIT_TEST;
F128_EBIT_HI:
    sub.s32 %rs3, %rs1, 64;
    cvt.u32.s32 %r43, %rs3;
    shr.b64 %rd62, %rd57, %r43;
F128_EBIT_TEST:
    and.b64 %rd62, %rd62, 1;
    setp.eq.u64 %p13, %rd62, 0;
    @%p13 bra F128_EXP_NEXT;

    add.cc.u64 %rd58, %rd58, %rd58;
    addc.u64   %rd59, %rd59, %rd59;
    setp.gt.u64 %p13, %rd59, %rd41;
    setp.eq.u64 %p14, %rd59, %rd41;
    setp.ge.u64 %p15, %rd58, %rd40;
    and.pred %p14, %p14, %p15;
    or.pred  %p13, %p13, %p14;
    @!%p13 bra F128_EXP_NEXT;
    sub.cc.u64 %rd58, %rd58, %rd40;
    subc.u64   %rd59, %rd59, %rd41;

F128_EXP_NEXT:
    sub.s32 %rs1, %rs1, 1;
    bra F128_EXP_LOOP;

F128_EXP_DONE:
    setp.eq.u64 %p11, %rd59, %rd55;
    setp.eq.u64 %p12, %rd58, %rd54;
    and.pred %p11, %p11, %p12;
    @%p11 bra COF_RET;

EMIT_REL:
    atom.global.add.u32 %r35, [%rd7], 1;
    setp.ge.u32 %p11, %r35, %r9;
    @%p11 bra COF_RET;

    mul.wide.u32 %rd54, %r35, 256;
    add.u64 %rd54, %rd6, %rd54;

    cvt.u32.u64 %r36, %rd40;
    shr.b64 %rd55, %rd40, 32;
    cvt.u32.u64 %r37, %rd55;
    cvt.u32.u64 %r38, %rd41;
    shr.b64 %rd55, %rd41, 32;
    cvt.u32.u64 %r39, %rd55;

    st.global.u32 [%rd54 + 0],  %r10;
    st.global.u32 [%rd54 + 4],  %r11;
    st.global.u32 [%rd54 + 8],  %r21;
    st.global.u32 [%rd54 + 12], %r36;
    st.global.u32 [%rd54 + 16], %r37;
    st.global.u32 [%rd54 + 20], %r38;
    st.global.u32 [%rd54 + 24], %r39;
    st.global.u32 [%rd54 + 28], %r22;

    mov.u32 %r40, 0;
COPY_EXP_LOOP:
    setp.ge.u32 %p11, %r40, %r22;
    @%p11 bra COF_RET;
    mul.wide.u32 %rd51, %r40, 4;
    add.u64 %rd52, %rd50, %rd51;
    ld.local.u32 %r41, [%rd52];
    add.u64 %rd53, %rd54, %rd51;
    st.global.u32 [%rd53 + 32], %r41;
    add.u32 %r40, %r40, 1;
    bra COPY_EXP_LOOP;

COF_RET:
    ret;
}
"#, "\0");

const _: () = assert!(SIQS_PTX_MODULE.is_ascii());

impl CudaSiqsEngine {
    pub fn try_init_info() -> Option<(String, i32, i32, i32)> {
        unsafe {
            let raw_lib = LoadLibraryA(c"nvcuda.dll".as_ptr() as *const u8);
            if raw_lib.is_null() { return None; }
            let lib = LibGuard(raw_lib);
            let cu_init: unsafe extern "C" fn(u32) -> CUresult = load_sym(lib.as_ptr(), c"cuInit".to_bytes_with_nul(), b"")?;
            let cu_device_get: unsafe extern "C" fn(*mut CUdevice, i32) -> CUresult = load_sym(lib.as_ptr(), c"cuDeviceGet".to_bytes_with_nul(), b"")?;
            let cu_device_get_name: unsafe extern "C" fn(*mut u8, i32, CUdevice) -> CUresult = load_sym(lib.as_ptr(), c"cuDeviceGetName".to_bytes_with_nul(), b"")?;
            let cu_device_get_attr: unsafe extern "C" fn(*mut i32, i32, CUdevice) -> CUresult = load_sym(lib.as_ptr(), c"cuDeviceGetAttribute".to_bytes_with_nul(), b"")?;
            if cu_init(0) != CUDA_SUCCESS { return None; }
            let mut dev = 0;
            if cu_device_get(&mut dev, 0) != CUDA_SUCCESS { return None; }
            let mut name_buf = [0u8; 128];
            let name = if cu_device_get_name(name_buf.as_mut_ptr(), 128, dev) == CUDA_SUCCESS {
                let name_len = name_buf.iter().position(|&b| b == 0).unwrap_or(128);
                String::from_utf8_lossy(&name_buf[..name_len]).to_string()
            } else {
                "NVIDIA CUDA GPU".to_string()
            };
            let (mut sms, mut maj, mut min) = (0, 0, 0);
            if cu_device_get_attr(&mut sms, CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT, dev) != CUDA_SUCCESS
                || cu_device_get_attr(&mut maj, CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR, dev) != CUDA_SUCCESS
                || cu_device_get_attr(&mut min, CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MINOR, dev) != CUDA_SUCCESS
            {
                return None;
            }
            if maj < 7 { return None; }
            Some((name, sms, maj, min))
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn try_init(
        primes_all: &[u32],
        sieve_start: usize,
        sieve_end: usize,
        s_len: usize,
        roots: &[u32],
        logs: &[u8],
        stride: usize,
        s_cnt: usize,
        max_families: usize,
        kn_low: [u64; 4],
        sqrt_kn: [u64; 4],
        lp_bound: u64,
        max_cof: u128,
    ) -> Result<Self, String> {
        unsafe {
            let raw_lib = LoadLibraryA(c"nvcuda.dll".as_ptr() as *const u8);
            if raw_lib.is_null() {
                return Err("nvcuda.dll não encontrada".to_string());
            }
            let lib = LibGuard(raw_lib);

            let cu_init: unsafe extern "C" fn(u32) -> CUresult =
                load_sym(lib.as_ptr(), b"cuInit\0", b"").ok_or("cuInit ausente")?;
            let cu_device_get: unsafe extern "C" fn(*mut CUdevice, i32) -> CUresult =
                load_sym(lib.as_ptr(), b"cuDeviceGet\0", b"").ok_or("cuDeviceGet ausente")?;
            let cu_device_get_attr: unsafe extern "C" fn(*mut i32, i32, CUdevice) -> CUresult =
                load_sym(lib.as_ptr(), b"cuDeviceGetAttribute\0", b"").ok_or("cuDeviceGetAttribute ausente")?;
            let cu_ctx_create: unsafe extern "C" fn(*mut CUcontext, u32, CUdevice) -> CUresult =
                load_sym(lib.as_ptr(), b"cuCtxCreate_v2\0", b"cuCtxCreate\0").ok_or("cuCtxCreate ausente")?;
            let cu_ctx_destroy: unsafe extern "C" fn(CUcontext) -> CUresult =
                load_sym(lib.as_ptr(), b"cuCtxDestroy_v2\0", b"cuCtxDestroy\0").ok_or("cuCtxDestroy ausente")?;
            let cu_module_load_data_ex: unsafe extern "C" fn(*mut CUmodule, *const u8, u32, *mut i32, *mut *mut c_void) -> CUresult =
                load_sym(lib.as_ptr(), b"cuModuleLoadDataEx\0", b"").ok_or("cuModuleLoadDataEx ausente")?;
            let cu_module_unload: unsafe extern "C" fn(CUmodule) -> CUresult =
                load_sym(lib.as_ptr(), b"cuModuleUnload\0", b"").ok_or("cuModuleUnload ausente")?;
            let cu_module_get_function: unsafe extern "C" fn(*mut CUfunction, CUmodule, *const u8) -> CUresult =
                load_sym(lib.as_ptr(), b"cuModuleGetFunction\0", b"").ok_or("cuModuleGetFunction ausente")?;
            let cu_func_set_attr: Option<unsafe extern "C" fn(CUfunction, i32, i32) -> CUresult> =
                load_sym(lib.as_ptr(), b"cuFuncSetAttribute\0", b"");
            let cu_mem_alloc: unsafe extern "C" fn(*mut CUdeviceptr, usize) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemAlloc_v2\0", b"cuMemAlloc\0").ok_or("cuMemAlloc ausente")?;
            let cu_mem_free: unsafe extern "C" fn(CUdeviceptr) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemFree_v2\0", b"cuMemFree\0").ok_or("cuMemFree ausente")?;
            let cu_memcpy_htod: unsafe extern "C" fn(CUdeviceptr, *const c_void, usize) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemcpyHtoD_v2\0", b"cuMemcpyHtoD\0").ok_or("cuMemcpyHtoD ausente")?;
            let cu_memcpy_dtoh: unsafe extern "C" fn(*mut c_void, CUdeviceptr, usize) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemcpyDtoH_v2\0", b"cuMemcpyDtoH\0").ok_or("cuMemcpyDtoH ausente")?;
            let cu_memset_d32: unsafe extern "C" fn(CUdeviceptr, u32, usize) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemsetD32_v2\0", b"cuMemsetD32\0").ok_or("cuMemsetD32 ausente")?;
            let cu_launch_kernel: unsafe extern "C" fn(
                CUfunction, u32, u32, u32, u32, u32, u32, u32, usize, *mut *mut c_void, *mut *mut c_void
            ) -> CUresult = load_sym(lib.as_ptr(), b"cuLaunchKernel\0", b"").ok_or("cuLaunchKernel ausente")?;
            let cu_ctx_synchronize: unsafe extern "C" fn() -> CUresult =
                load_sym(lib.as_ptr(), b"cuCtxSynchronize\0", b"").ok_or("cuCtxSynchronize ausente")?;

            let rc = cu_init(0);
            if rc != CUDA_SUCCESS {
                return Err(format!("cuInit falhou com código {rc}"));
            }
            let mut dev: CUdevice = 0;
            if cu_device_get(&mut dev, 0) != CUDA_SUCCESS {
                return Err("Nenhuma GPU CUDA encontrada".to_string());
            }
            let mut sms: i32 = 40;
            let mut sms_q: i32 = 0;
            if cu_device_get_attr(&mut sms_q, CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT, dev) == CUDA_SUCCESS && sms_q > 0 {
                sms = sms_q;
            }

            let mut ctx: CUcontext = 0;
            let rc_ctx = cu_ctx_create(&mut ctx, 0, dev);
            if rc_ctx != CUDA_SUCCESS {
                return Err(format!("cuCtxCreate falhou ({rc_ctx})"));
            }

            let mut err_log = vec![0u8; 8192];
            let mut opts = [CU_JIT_ERROR_LOG_BUFFER, CU_JIT_ERROR_LOG_BUFFER_SIZE_BYTES];
            let mut opt_vals: [*mut c_void; 2] = [
                err_log.as_mut_ptr() as *mut c_void,
                8192usize as *mut c_void,
            ];
            let mut module: CUmodule = 0;
            let rc_mod = cu_module_load_data_ex(
                &mut module,
                SIQS_PTX_MODULE.as_ptr(),
                2,
                opts.as_mut_ptr(),
                opt_vals.as_mut_ptr(),
            );
            if rc_mod != CUDA_SUCCESS {
                let end = err_log.iter().position(|&b| b == 0).unwrap_or(err_log.len());
                let msg = String::from_utf8_lossy(&err_log[..end]);
                let _ = cu_ctx_destroy(ctx);
                return Err(format!("PTX JIT erro ({rc_mod}): {msg}"));
            }

            let mut fn_init: CUfunction = 0;
            let mut fn_sieve_extract: CUfunction = 0;
            let mut fn_cofactor: CUfunction = 0;
            if cu_module_get_function(&mut fn_init, module, c"siqs_init_families".as_ptr() as *const u8) != CUDA_SUCCESS
                || cu_module_get_function(&mut fn_sieve_extract, module, c"siqs_sieve_gray_extract".as_ptr() as *const u8) != CUDA_SUCCESS
                || cu_module_get_function(&mut fn_cofactor, module, c"siqs_cofactor_filter".as_ptr() as *const u8) != CUDA_SUCCESS
            {
                let _ = cu_module_unload(module);
                let _ = cu_ctx_destroy(ctx);
                return Err("cuModuleGetFunction falhou".to_string());
            }

            // Maximize Shared Memory carveout (100 KB on Ampere SM 8.6 -> 2 concurrent 33.4 KB CTAs per SM!)
            if let Some(set_attr) = cu_func_set_attr {
                let _ = set_attr(fn_sieve_extract, CU_FUNC_ATTRIBUTE_PREFERRED_SHARED_MEMORY_CARVEOUT, 100);
            }

            let f_total = primes_all.len();
            let logs_u32: Vec<u32> = logs[..sieve_end].iter().map(|&x| x as u32).collect();
            let mut fastmod_host = vec![[1u32, 0u32]; sieve_end];
            let mut b_small = sieve_end;
            let mut b_bucket = sieve_end;
            for i in 2..sieve_end {
                let p = primes_all[i];
                let s_sh = 31 - p.leading_zeros();
                let m_bar = (((1u64 << (32 + s_sh)) / (p as u64)) + 1) as u32;
                fastmod_host[i] = [m_bar, s_sh];
                if i >= sieve_start {
                    if b_small == sieve_end && p >= 4096 {
                        b_small = i;
                    }
                    if b_bucket == sieve_end && p >= 8192 {
                        b_bucket = i;
                    }
                }
            }
            b_small = b_small.clamp(sieve_start, sieve_end);
            b_bucket = b_bucket.clamp(b_small, sieve_end);

            let worker_ctas = (sms.max(16) * 2).min(128) as usize;
            let num_chunks = s_len.div_ceil(32768).clamp(1, 16);
            let cta_bkt_elems = num_chunks * BKT_CAP;
            let max_hits = 786_432usize;
            let max_rels = 49_152usize;

            let (mut d_primes, mut d_fastmod, mut d_roots, mut d_logs, mut d_limbs, mut d_chosen) = (0, 0, 0, 0, 0, 0);
            let (mut d_soln1, mut d_soln2, mut d_bainv, mut d_work_s1, mut d_work_s2) = (0, 0, 0, 0, 0);
            let (mut d_buckets, mut d_grp_cnt) = (0, 0);
            let (mut d_hits, mut d_hit_cnt, mut d_divs_out, mut d_rel_out, mut d_rel_cnt) = (0, 0, 0, 0, 0);

            if cu_mem_alloc(&mut d_primes, f_total * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_fastmod, sieve_end * 8) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_roots, sieve_end * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_logs, sieve_end * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_limbs, max_families * SLOTS_PER_FAM * LIMBS_U32 * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_chosen, max_families * CHOSEN_STRIDE * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_soln1, max_families * stride * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_soln2, max_families * stride * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_bainv, max_families * s_cnt * stride * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_work_s1, worker_ctas * stride * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_work_s2, worker_ctas * stride * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_buckets, worker_ctas * cta_bkt_elems * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_grp_cnt, 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_hits, max_hits * 8) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_hit_cnt, 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_divs_out, max_hits * DIV_STRIDE * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_rel_out, max_rels * REL_OUT_STRIDE * 4) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_rel_cnt, 4) != CUDA_SUCCESS
            {
                for ptr in [
                    d_primes, d_fastmod, d_roots, d_logs, d_limbs, d_chosen,
                    d_soln1, d_soln2, d_bainv, d_work_s1, d_work_s2, d_buckets,
                    d_grp_cnt, d_hits, d_hit_cnt, d_divs_out, d_rel_out, d_rel_cnt,
                ] {
                    if ptr != 0 {
                        let _ = cu_mem_free(ptr);
                    }
                }
                let _ = cu_module_unload(module);
                let _ = cu_ctx_destroy(ctx);
                return Err("Falha ao alocar VRAM na GPU".to_string());
            }

            let rc_h1 = cu_memcpy_htod(d_primes, primes_all.as_ptr() as *const c_void, f_total * 4);
            let rc_h2 = cu_memcpy_htod(d_fastmod, fastmod_host.as_ptr() as *const c_void, sieve_end * 8);
            let rc_h3 = cu_memcpy_htod(d_roots, roots.as_ptr() as *const c_void, sieve_end * 4);
            let rc_h4 = cu_memcpy_htod(d_logs, logs_u32.as_ptr() as *const c_void, sieve_end * 4);
            if rc_h1 != CUDA_SUCCESS || rc_h2 != CUDA_SUCCESS || rc_h3 != CUDA_SUCCESS || rc_h4 != CUDA_SUCCESS {
                for ptr in [
                    d_primes, d_fastmod, d_roots, d_logs, d_limbs, d_chosen,
                    d_soln1, d_soln2, d_bainv, d_work_s1, d_work_s2, d_buckets,
                    d_grp_cnt, d_hits, d_hit_cnt, d_divs_out, d_rel_out, d_rel_cnt,
                ] {
                    let _ = cu_mem_free(ptr);
                }
                let _ = cu_module_unload(module);
                let _ = cu_ctx_destroy(ctx);
                return Err(format!("cuMemcpyHtoD inicial falhou ({rc_h1}, {rc_h2}, {rc_h3}, {rc_h4})"));
            }

            Ok(Self {
                drv: CudaDriver {
                    cu_module_unload,
                    cu_ctx_destroy,
                    cu_mem_free,
                    cu_memcpy_htod,
                    cu_memcpy_dtoh,
                    cu_memset_d32,
                    cu_launch_kernel,
                    cu_ctx_synchronize,
                },
                lib: lib.into_raw(),
                module,
                ctx,
                fn_init,
                fn_sieve_extract,
                fn_cofactor,
                d_primes,
                d_fastmod,
                d_roots,
                d_logs,
                d_limbs,
                d_chosen,
                d_soln1,
                d_soln2,
                d_bainv,
                d_work_s1,
                d_work_s2,
                d_buckets,
                d_grp_cnt,
                d_hits,
                d_hit_cnt,
                d_divs_out,
                d_rel_out,
                d_rel_cnt,
                max_hits,
                max_rels,
                worker_ctas: worker_ctas as u32,
                cta_bkt_elems: cta_bkt_elems as u32,
                b_small: b_small as u32,
                b_bucket: b_bucket as u32,
                stride,
                s_cnt,
                f_total,
                sieve_end,
                kn_low,
                sqrt_kn,
                lp_bound,
                max_cof_lo: max_cof as u64,
                max_cof_hi: (max_cof >> 64) as u64,
            })
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn launch_sieve_async(
        &self,
        num_families: usize,
        limbs_host: &[u32],
        chosen_host: &[u32],
        s_len: u32,
        m_half: u32,
        sieve_start: u32,
        poly_shift: u32,
        bias4: u32,
    ) -> Result<(), String> {
        unsafe {
            let limbs_bytes = num_families * SLOTS_PER_FAM * LIMBS_U32 * 4;
            let chosen_bytes = num_families * CHOSEN_STRIDE * 4;

            if (self.drv.cu_memcpy_htod)(self.d_limbs, limbs_host.as_ptr() as *const c_void, limbs_bytes) != CUDA_SUCCESS
                || (self.drv.cu_memcpy_htod)(self.d_chosen, chosen_host.as_ptr() as *const c_void, chosen_bytes) != CUDA_SUCCESS
                || (self.drv.cu_memset_d32)(self.d_grp_cnt, 0, 1) != CUDA_SUCCESS
                || (self.drv.cu_memset_d32)(self.d_hit_cnt, 0, 1) != CUDA_SUCCESS
                || (self.drv.cu_memset_d32)(self.d_rel_cnt, 0, 1) != CUDA_SUCCESS
            {
                return Err("Erro em HtoD CUDA".to_string());
            }

            let mut p_primes = self.d_primes;
            let mut p_fastmod = self.d_fastmod;
            let mut p_roots = self.d_roots;
            let mut p_logs = self.d_logs;
            let mut p_limbs = self.d_limbs;
            let mut p_chosen = self.d_chosen;
            let mut p_s1 = self.d_soln1;
            let mut p_s2 = self.d_soln2;
            let mut p_ba = self.d_bainv;
            let mut p_ws1 = self.d_work_s1;
            let mut p_ws2 = self.d_work_s2;
            let mut p_bkts = self.d_buckets;
            let mut p_grpcnt = self.d_grp_cnt;
            let mut p_hits = self.d_hits;
            let mut p_cnt = self.d_hit_cnt;
            let mut p_divs_out = self.d_divs_out;

            let mut a_slen = s_len;
            let mut a_mhalf = m_half;
            let mut a_start = sieve_start;
            let mut a_bsmall = self.b_small;
            let mut a_bbucket = self.b_bucket;
            let mut a_end = self.sieve_end as u32;
            let mut a_stride = self.stride as u32;
            let mut a_scnt = self.s_cnt as u32;
            let mut a_pshift = poly_shift;
            let mut a_totgrps = (num_families as u32) << (poly_shift - 4);
            let mut a_bktelem = self.cta_bkt_elems;
            let mut a_bias4 = bias4;
            let mut a_maxhits = self.max_hits as u32;

            let mut params0: [*mut c_void; 12] = [
                &mut p_primes as *mut _ as *mut c_void,
                &mut p_roots as *mut _ as *mut c_void,
                &mut p_limbs as *mut _ as *mut c_void,
                &mut p_chosen as *mut _ as *mut c_void,
                &mut p_s1 as *mut _ as *mut c_void,
                &mut p_s2 as *mut _ as *mut c_void,
                &mut p_ba as *mut _ as *mut c_void,
                &mut a_slen as *mut _ as *mut c_void,
                &mut a_mhalf as *mut _ as *mut c_void,
                &mut a_end as *mut _ as *mut c_void,
                &mut a_stride as *mut _ as *mut c_void,
                &mut a_scnt as *mut _ as *mut c_void,
            ];
            let rc0 = (self.drv.cu_launch_kernel)(
                self.fn_init,
                num_families as u32, 1, 1,
                256, 1, 1,
                0, 0,
                params0.as_mut_ptr(),
                ptr::null_mut(),
            );
            if rc0 != CUDA_SUCCESS {
                return Err(format!("cuLaunchKernel(init) falhou ({rc0})"));
            }

            let grid_ctas = self.worker_ctas.min(a_totgrps.max(1));
            let mut params1: [*mut c_void; 25] = [
                &mut p_primes as *mut _ as *mut c_void,
                &mut p_fastmod as *mut _ as *mut c_void,
                &mut p_logs as *mut _ as *mut c_void,
                &mut p_s1 as *mut _ as *mut c_void,
                &mut p_s2 as *mut _ as *mut c_void,
                &mut p_ba as *mut _ as *mut c_void,
                &mut p_ws1 as *mut _ as *mut c_void,
                &mut p_ws2 as *mut _ as *mut c_void,
                &mut p_bkts as *mut _ as *mut c_void,
                &mut p_grpcnt as *mut _ as *mut c_void,
                &mut p_hits as *mut _ as *mut c_void,
                &mut p_cnt as *mut _ as *mut c_void,
                &mut p_divs_out as *mut _ as *mut c_void,
                &mut a_slen as *mut _ as *mut c_void,
                &mut a_start as *mut _ as *mut c_void,
                &mut a_bsmall as *mut _ as *mut c_void,
                &mut a_bbucket as *mut _ as *mut c_void,
                &mut a_end as *mut _ as *mut c_void,
                &mut a_stride as *mut _ as *mut c_void,
                &mut a_scnt as *mut _ as *mut c_void,
                &mut a_pshift as *mut _ as *mut c_void,
                &mut a_totgrps as *mut _ as *mut c_void,
                &mut a_bktelem as *mut _ as *mut c_void,
                &mut a_bias4 as *mut _ as *mut c_void,
                &mut a_maxhits as *mut _ as *mut c_void,
            ];
            let rc1 = (self.drv.cu_launch_kernel)(
                self.fn_sieve_extract,
                grid_ctas, 1, 1,
                256, 1, 1,
                0, 0,
                params1.as_mut_ptr(),
                ptr::null_mut(),
            );
            if rc1 != CUDA_SUCCESS {
                return Err(format!("cuLaunchKernel(sieve_gray_extract) falhou ({rc1})"));
            }
            Ok(())
        }
    }

    pub fn finish_batch(
        &self,
        num_families: usize,
        m_half: u32,
        poly_shift: u32,
        out_rels: &mut Vec<u32>,
    ) -> Result<(usize, usize), String> {
        unsafe {
            let total_polys = (num_families as u32) << poly_shift;
            if (self.drv.cu_ctx_synchronize)() != CUDA_SUCCESS {
                return Err("cuCtxSynchronize(sieve_gray_extract) falhou".to_string());
            }

            let mut cnt: u32 = 0;
            let rc_cnt = (self.drv.cu_memcpy_dtoh)(&mut cnt as *mut u32 as *mut c_void, self.d_hit_cnt, 4);
            if rc_cnt != CUDA_SUCCESS {
                return Err(format!("cuMemcpyDtoH(hit_cnt) falhou ({rc_cnt})"));
            }
            let valid = (cnt as usize).min(self.max_hits);
            if valid == 0 {
                out_rels.clear();
                return Ok((total_polys as usize, 0));
            }

            let mut p_primes = self.d_primes;
            let mut p_limbs = self.d_limbs;
            let mut p_chosen = self.d_chosen;
            let mut p_hits = self.d_hits;
            let mut p_divs_out = self.d_divs_out;
            let mut p_rel_out = self.d_rel_out;
            let mut p_rel_cnt = self.d_rel_cnt;
            let mut a_kn0 = self.kn_low[0];
            let mut a_kn1 = self.kn_low[1];
            let mut a_kn2 = self.kn_low[2];
            let mut a_kn3 = self.kn_low[3];
            let mut a_sq0 = self.sqrt_kn[0];
            let mut a_sq1 = self.sqrt_kn[1];
            let mut a_sq2 = self.sqrt_kn[2];
            let mut a_sq3 = self.sqrt_kn[3];
            let mut a_lpb = self.lp_bound;
            let mut a_mclo = self.max_cof_lo;
            let mut a_mchi = self.max_cof_hi;
            let mut a_valid = valid as u32;
            let mut a_mhalf = m_half;
            let mut a_scnt = self.s_cnt as u32;
            let mut a_end = self.sieve_end as u32;
            let mut a_ftotal = self.f_total as u32;
            let mut a_pshift = poly_shift;
            let mut a_maxrels = self.max_rels as u32;

            let grid3 = valid.div_ceil(128) as u32;
            let mut params3: [*mut c_void; 25] = [
                &mut p_primes as *mut _ as *mut c_void,
                &mut p_limbs as *mut _ as *mut c_void,
                &mut p_chosen as *mut _ as *mut c_void,
                &mut p_hits as *mut _ as *mut c_void,
                &mut p_divs_out as *mut _ as *mut c_void,
                &mut p_rel_out as *mut _ as *mut c_void,
                &mut p_rel_cnt as *mut _ as *mut c_void,
                &mut a_kn0 as *mut _ as *mut c_void,
                &mut a_kn1 as *mut _ as *mut c_void,
                &mut a_kn2 as *mut _ as *mut c_void,
                &mut a_kn3 as *mut _ as *mut c_void,
                &mut a_sq0 as *mut _ as *mut c_void,
                &mut a_sq1 as *mut _ as *mut c_void,
                &mut a_sq2 as *mut _ as *mut c_void,
                &mut a_sq3 as *mut _ as *mut c_void,
                &mut a_lpb as *mut _ as *mut c_void,
                &mut a_mclo as *mut _ as *mut c_void,
                &mut a_mchi as *mut _ as *mut c_void,
                &mut a_valid as *mut _ as *mut c_void,
                &mut a_mhalf as *mut _ as *mut c_void,
                &mut a_scnt as *mut _ as *mut c_void,
                &mut a_end as *mut _ as *mut c_void,
                &mut a_ftotal as *mut _ as *mut c_void,
                &mut a_pshift as *mut _ as *mut c_void,
                &mut a_maxrels as *mut _ as *mut c_void,
            ];
            let rc3 = (self.drv.cu_launch_kernel)(
                self.fn_cofactor,
                grid3, 1, 1,
                128, 1, 1,
                0, 0,
                params3.as_mut_ptr(),
                ptr::null_mut(),
            );
            if rc3 != CUDA_SUCCESS {
                return Err(format!("cuLaunchKernel(cofactor) falhou ({rc3})"));
            }
            if (self.drv.cu_ctx_synchronize)() != CUDA_SUCCESS {
                return Err("cuCtxSynchronize(cofactor) falhou".to_string());
            }

            let mut rel_cnt: u32 = 0;
            let rc_rcnt = (self.drv.cu_memcpy_dtoh)(&mut rel_cnt as *mut u32 as *mut c_void, self.d_rel_cnt, 4);
            if rc_rcnt != CUDA_SUCCESS {
                return Err(format!("cuMemcpyDtoH(rel_cnt) falhou ({rc_rcnt})"));
            }
            let valid_rels = (rel_cnt as usize).min(self.max_rels);
            out_rels.resize(valid_rels * REL_OUT_STRIDE, 0);
            if valid_rels > 0 {
                let rc_rout = (self.drv.cu_memcpy_dtoh)(
                    out_rels.as_mut_ptr() as *mut c_void,
                    self.d_rel_out,
                    valid_rels * REL_OUT_STRIDE * 4,
                );
                if rc_rout != CUDA_SUCCESS {
                    return Err(format!("cuMemcpyDtoH(rel_out) falhou ({rc_rout})"));
                }
            }
            Ok((total_polys as usize, valid_rels))
        }
    }
}

impl Drop for CudaSiqsEngine {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.drv.cu_mem_free)(self.d_primes);
            let _ = (self.drv.cu_mem_free)(self.d_fastmod);
            let _ = (self.drv.cu_mem_free)(self.d_roots);
            let _ = (self.drv.cu_mem_free)(self.d_logs);
            let _ = (self.drv.cu_mem_free)(self.d_limbs);
            let _ = (self.drv.cu_mem_free)(self.d_chosen);
            let _ = (self.drv.cu_mem_free)(self.d_soln1);
            let _ = (self.drv.cu_mem_free)(self.d_soln2);
            let _ = (self.drv.cu_mem_free)(self.d_bainv);
            let _ = (self.drv.cu_mem_free)(self.d_work_s1);
            let _ = (self.drv.cu_mem_free)(self.d_work_s2);
            let _ = (self.drv.cu_mem_free)(self.d_buckets);
            let _ = (self.drv.cu_mem_free)(self.d_grp_cnt);
            let _ = (self.drv.cu_mem_free)(self.d_hits);
            let _ = (self.drv.cu_mem_free)(self.d_hit_cnt);
            let _ = (self.drv.cu_mem_free)(self.d_divs_out);
            let _ = (self.drv.cu_mem_free)(self.d_rel_out);
            let _ = (self.drv.cu_mem_free)(self.d_rel_cnt);
            if self.module != 0 {
                let _ = (self.drv.cu_module_unload)(self.module);
            }
            if self.ctx != 0 {
                let _ = (self.drv.cu_ctx_destroy)(self.ctx);
            }
            if !self.lib.is_null() {
                FreeLibrary(self.lib);
            }
        }
    }
}

const AUTOMATO_PTX_MODULE: &str = concat!(r#"
.version 7.0
.target sm_70
.address_size 64

.visible .entry automato_cyclotomic_u64(
    .param .u64 param_n,
    .param .u64 param_ninv,
    .param .u64 param_one,
    .param .u64 param_bases,
    .param .u64 param_defect,
    .param .u32 param_r,
    .param .u32 param_nbits,
    .param .u32 param_nmodr,
    .param .u32 param_nbases
)
{
    .reg .pred %p<12>;
    .reg .u32 %r<24>;
    .reg .u64 %rd<32>;
    .shared .align 8 .b8 s_auto[32768];

    ld.param.u64 %rd1, [param_n];       // N (< 2^63)
    ld.param.u64 %rd2, [param_ninv];    // -N^-1 mod 2^64
    ld.param.u64 %rd3, [param_one];     // 2^64 mod N
    ld.param.u64 %rd4, [param_bases];   // *bases_mont
    ld.param.u64 %rd5, [param_defect];  // *defect (u64 min sentinel)
    ld.param.u32 %r1,  [param_r];       // prime r (3..256)
    ld.param.u32 %r2,  [param_nbits];   // bit_len(N)
    ld.param.u32 %r3,  [param_nmodr];   // N % r
    ld.param.u32 %r4,  [param_nbases];  // total bases

    mov.u32 %r5, %ctaid.x;
    mov.u32 %r6, %ntid.x;
    mov.u32 %r7, %tid.x;
    mad.lo.u32 %r8, %r5, %r6, %r7;      // %r8 = gid
    setp.ge.u32 %p0, %r8, %r4;
    @%p0 bra AUTO_EXIT;

    // %rd6 = a_mont = bases[gid]
    mul.wide.u32 %rd10, %r8, 8;
    add.u64 %rd10, %rd4, %rd10;
    ld.global.u64 %rd6, [%rd10];

    // Shared offsets for this thread: 4096 bytes = coef (2048B) + tmp (2048B)
    mul.wide.u32 %rd11, %r7, 4096;
    mov.u64 %rd12, s_auto;
    add.u64 %rd7, %rd12, %rd11;         // %rd7 = &coef[0]
    add.u64 %rd8, %rd7, 2048;           // %rd8 = &tmp[0]

    // Initialize coef[0..r-1] = 0; coef[0] = a_mont; coef[1] = one_mont
    mov.u64 %rd0, 0;
    mov.u32 %r9, 0;
AUTO_INIT_LOOP:
    mul.wide.u32 %rd13, %r9, 8;
    add.u64 %rd13, %rd7, %rd13;
    st.shared.u64 [%rd13], %rd0;
    add.u32 %r9, %r9, 1;
    setp.lt.u32 %p1, %r9, %r1;
    @%p1 bra AUTO_INIT_LOOP;

    st.shared.u64 [%rd7], %rd6;
    add.u64 %rd13, %rd7, 8;
    st.shared.u64 [%rd13], %rd3;

    // Bit loop b_idx = 1 .. n_bits - 1
    mov.u32 %r9, 1;
    setp.ge.u32 %p1, %r9, %r2;
    @%p1 bra AUTO_PROJ;

AUTO_BIT_LOOP:
    // Cooperative early exit check if defect already found by another CTA/thread
    ld.global.u64 %rd14, [%rd5];
    shr.b64 %rd14, %rd14, 32;
    cvt.u64.u32 %rd15, %r4;
    setp.lt.u64 %p2, %rd14, %rd15;
    @%p2 bra AUTO_EXIT;

    // Zero tmp[0..r-1]
    mov.u32 %r10, 0;
AUTO_ZTMP_LOOP:
    mul.wide.u32 %rd13, %r10, 8;
    add.u64 %rd13, %rd8, %rd13;
    st.shared.u64 [%rd13], %rd0;
    add.u32 %r10, %r10, 1;
    setp.lt.u32 %p2, %r10, %r1;
    @%p2 bra AUTO_ZTMP_LOOP;

    // Symmetric squaring: i = 0 .. r-1
    mov.u32 %r10, 0;
AUTO_SQ_I:
    mul.wide.u32 %rd13, %r10, 8;
    add.u64 %rd13, %rd7, %rd13;
    ld.shared.u64 %rd16, [%rd13];       // %rd16 = ci
    setp.eq.u64 %p2, %rd16, 0;
    @%p2 bra AUTO_SQ_NEXT_I;

    // tmp[(2*i) % r] += ci * ci
    mul.lo.u64 %rd17, %rd16, %rd16;
    mul.hi.u64 %rd18, %rd16, %rd16;
    mul.lo.u64 %rd19, %rd17, %rd2;
    mul.hi.u64 %rd20, %rd19, %rd1;
    setp.ne.u64 %p3, %rd17, 0;
    selp.u64 %rd21, 1, 0, %p3;
    add.u64 %rd22, %rd18, %rd20;
    add.u64 %rd22, %rd22, %rd21;
    setp.ge.u64 %p3, %rd22, %rd1;
    sub.u64 %rd23, %rd22, %rd1;
    selp.u64 %rd22, %rd23, %rd22, %p3;  // %rd22 = ci^2 mod N

    add.u32 %r11, %r10, %r10;
    setp.ge.u32 %p3, %r11, %r1;
    sub.u32 %r12, %r11, %r1;
    selp.u32 %r11, %r12, %r11, %p3;     // %r11 = (2*i) % r
    mul.wide.u32 %rd14, %r11, 8;
    add.u64 %rd14, %rd8, %rd14;
    ld.shared.u64 %rd24, [%rd14];
    add.u64 %rd24, %rd24, %rd22;
    setp.ge.u64 %p3, %rd24, %rd1;
    sub.u64 %rd25, %rd24, %rd1;
    selp.u64 %rd24, %rd25, %rd24, %p3;
    st.shared.u64 [%rd14], %rd24;

    // %rd26 = two_ci = (ci + ci) mod N
    add.u64 %rd26, %rd16, %rd16;
    setp.ge.u64 %p3, %rd26, %rd1;
    sub.u64 %rd27, %rd26, %rd1;
    selp.u64 %rd26, %rd27, %rd26, %p3;

    // j = i + 1 .. r-1
    add.u32 %r13, %r10, 1;
    setp.ge.u32 %p3, %r13, %r1;
    @%p3 bra AUTO_SQ_NEXT_I;

AUTO_SQ_J:
    mul.wide.u32 %rd14, %r13, 8;
    add.u64 %rd14, %rd7, %rd14;
    ld.shared.u64 %rd28, [%rd14];       // %rd28 = cj
    setp.eq.u64 %p4, %rd28, 0;
    @%p4 bra AUTO_SQ_NEXT_J;

    // prod = mont_mul(two_ci, cj)
    mul.lo.u64 %rd17, %rd26, %rd28;
    mul.hi.u64 %rd18, %rd26, %rd28;
    mul.lo.u64 %rd19, %rd17, %rd2;
    mul.hi.u64 %rd20, %rd19, %rd1;
    setp.ne.u64 %p4, %rd17, 0;
    selp.u64 %rd21, 1, 0, %p4;
    add.u64 %rd22, %rd18, %rd20;
    add.u64 %rd22, %rd22, %rd21;
    setp.ge.u64 %p4, %rd22, %rd1;
    sub.u64 %rd23, %rd22, %rd1;
    selp.u64 %rd22, %rd23, %rd22, %p4;

    add.u32 %r14, %r10, %r13;
    setp.ge.u32 %p4, %r14, %r1;
    sub.u32 %r15, %r14, %r1;
    selp.u32 %r14, %r15, %r14, %p4;
    mul.wide.u32 %rd15, %r14, 8;
    add.u64 %rd15, %rd8, %rd15;
    ld.shared.u64 %rd24, [%rd15];
    add.u64 %rd24, %rd24, %rd22;
    setp.ge.u64 %p4, %rd24, %rd1;
    sub.u64 %rd25, %rd24, %rd1;
    selp.u64 %rd24, %rd25, %rd24, %p4;
    st.shared.u64 [%rd15], %rd24;

AUTO_SQ_NEXT_J:
    add.u32 %r13, %r13, 1;
    setp.lt.u32 %p4, %r13, %r1;
    @%p4 bra AUTO_SQ_J;

AUTO_SQ_NEXT_I:
    add.u32 %r10, %r10, 1;
    setp.lt.u32 %p2, %r10, %r1;
    @%p2 bra AUTO_SQ_I;

    // Copy tmp[0..r-1] -> coef[0..r-1]
    mov.u32 %r10, 0;
AUTO_CP_LOOP:
    mul.wide.u32 %rd13, %r10, 8;
    add.u64 %rd14, %rd8, %rd13;
    ld.shared.u64 %rd16, [%rd14];
    add.u64 %rd15, %rd7, %rd13;
    st.shared.u64 [%rd15], %rd16;
    add.u32 %r10, %r10, 1;
    setp.lt.u32 %p2, %r10, %r1;
    @%p2 bra AUTO_CP_LOOP;

    // Check bit (n_bits - 1 - b_idx) of N
    sub.u32 %r16, %r2, 1;
    sub.u32 %r16, %r16, %r9;
    shr.b64 %rd14, %rd1, %r16;
    and.b64 %rd14, %rd14, 1;
    setp.eq.u64 %p2, %rd14, 0;
    @%p2 bra AUTO_BIT_NEXT;

    // Multiply coef by (X + a): prev = coef[r - 1]
    sub.u32 %r17, %r1, 1;
    mul.wide.u32 %rd13, %r17, 8;
    add.u64 %rd13, %rd7, %rd13;
    ld.shared.u64 %rd29, [%rd13];       // %rd29 = prev

    mov.u32 %r10, 0;
AUTO_MUL_XA:
    mul.wide.u32 %rd13, %r10, 8;
    add.u64 %rd13, %rd7, %rd13;
    ld.shared.u64 %rd16, [%rd13];       // %rd16 = val

    // prod = mont_mul(val, a_mont)
    mul.lo.u64 %rd17, %rd16, %rd6;
    mul.hi.u64 %rd18, %rd16, %rd6;
    mul.lo.u64 %rd19, %rd17, %rd2;
    mul.hi.u64 %rd20, %rd19, %rd1;
    setp.ne.u64 %p3, %rd17, 0;
    selp.u64 %rd21, 1, 0, %p3;
    add.u64 %rd22, %rd18, %rd20;
    add.u64 %rd22, %rd22, %rd21;
    setp.ge.u64 %p3, %rd22, %rd1;
    sub.u64 %rd23, %rd22, %rd1;
    selp.u64 %rd22, %rd23, %rd22, %p3;

    // nv = (prod + prev) mod N
    add.u64 %rd24, %rd22, %rd29;
    setp.ge.u64 %p3, %rd24, %rd1;
    sub.u64 %rd25, %rd24, %rd1;
    selp.u64 %rd24, %rd25, %rd24, %p3;
    st.shared.u64 [%rd13], %rd24;
    mov.u64 %rd29, %rd16;               // prev = val

    add.u32 %r10, %r10, 1;
    setp.lt.u32 %p3, %r10, %r1;
    @%p3 bra AUTO_MUL_XA;

AUTO_BIT_NEXT:
    add.u32 %r9, %r9, 1;
    setp.lt.u32 %p1, %r9, %r2;
    @%p1 bra AUTO_BIT_LOOP;

AUTO_PROJ:
    // coef[0] = (coef[0] - a_mont) mod N
    ld.shared.u64 %rd16, [%rd7];
    setp.ge.u64 %p3, %rd16, %rd6;
    sub.u64 %rd17, %rd16, %rd6;
    add.u64 %rd18, %rd16, %rd1;
    sub.u64 %rd19, %rd18, %rd6;
    selp.u64 %rd16, %rd17, %rd19, %p3;
    st.shared.u64 [%rd7], %rd16;

    // coef[n_mod_r] = (coef[n_mod_r] - one_mont) mod N
    mul.wide.u32 %rd13, %r3, 8;
    add.u64 %rd13, %rd7, %rd13;
    ld.shared.u64 %rd16, [%rd13];
    setp.ge.u64 %p3, %rd16, %rd3;
    sub.u64 %rd17, %rd16, %rd3;
    add.u64 %rd18, %rd16, %rd1;
    sub.u64 %rd19, %rd18, %rd3;
    selp.u64 %rd16, %rd17, %rd19, %p3;
    st.shared.u64 [%rd13], %rd16;

    // Project mod Phi_r(X): top = coef[r - 1]; check all coef[j] == top for j = 0 .. r - 2
    sub.u32 %r17, %r1, 1;
    mul.wide.u32 %rd13, %r17, 8;
    add.u64 %rd13, %rd7, %rd13;
    ld.shared.u64 %rd30, [%rd13];       // %rd30 = top

    mov.u32 %r10, 0;
AUTO_CHK_PHI:
    mul.wide.u32 %rd13, %r10, 8;
    add.u64 %rd13, %rd7, %rd13;
    ld.shared.u64 %rd16, [%rd13];
    setp.ne.u64 %p4, %rd16, %rd30;
    @%p4 bra AUTO_FOUND_DEFECT;
    add.u32 %r10, %r10, 1;
    setp.lt.u32 %p5, %r10, %r17;
    @%p5 bra AUTO_CHK_PHI;
    bra AUTO_EXIT;

AUTO_FOUND_DEFECT:
    cvt.u64.u32 %rd20, %r8;
    shl.b64 %rd20, %rd20, 32;
    cvt.u64.u32 %rd21, %r10;
    or.b64 %rd20, %rd20, %rd21;
    atom.global.min.u64 %rd22, [%rd5], %rd20;

AUTO_EXIT:
    ret;
}
"#, "\0");

pub struct CudaAutomatoEngine {
    drv: CudaDriver,
    lib: *mut c_void,
    module: CUmodule,
    ctx: CUcontext,
    fn_cyclo: CUfunction,
    d_bases: CUdeviceptr,
    d_defect: CUdeviceptr,
    pub device_name: String,
    pub sm_count: i32,
}

impl CudaAutomatoEngine {
    pub fn try_new(num_bases: usize) -> Result<Self, String> {
        unsafe {
            let raw_lib = LoadLibraryA(c"nvcuda.dll".as_ptr() as *const u8);
            if raw_lib.is_null() {
                return Err("nvcuda.dll não encontrada".to_string());
            }
            let lib = LibGuard(raw_lib);
            let cu_init: unsafe extern "C" fn(u32) -> CUresult =
                load_sym(lib.as_ptr(), b"cuInit\0", b"").ok_or("cuInit ausente")?;
            let cu_device_get: unsafe extern "C" fn(*mut CUdevice, i32) -> CUresult =
                load_sym(lib.as_ptr(), b"cuDeviceGet\0", b"").ok_or("cuDeviceGet ausente")?;
            let cu_device_get_name: Option<unsafe extern "C" fn(*mut u8, i32, CUdevice) -> CUresult> =
                load_sym(lib.as_ptr(), b"cuDeviceGetName\0", b"");
            let cu_device_get_attr: unsafe extern "C" fn(*mut i32, i32, CUdevice) -> CUresult =
                load_sym(lib.as_ptr(), b"cuDeviceGetAttribute\0", b"").ok_or("cuDeviceGetAttribute ausente")?;
            let cu_ctx_create: unsafe extern "C" fn(*mut CUcontext, u32, CUdevice) -> CUresult =
                load_sym(lib.as_ptr(), b"cuCtxCreate_v2\0", b"cuCtxCreate\0").ok_or("cuCtxCreate ausente")?;
            let cu_ctx_destroy: unsafe extern "C" fn(CUcontext) -> CUresult =
                load_sym(lib.as_ptr(), b"cuCtxDestroy_v2\0", b"cuCtxDestroy\0").ok_or("cuCtxDestroy ausente")?;
            let cu_module_load_data_ex: unsafe extern "C" fn(*mut CUmodule, *const u8, u32, *mut i32, *mut *mut c_void) -> CUresult =
                load_sym(lib.as_ptr(), b"cuModuleLoadDataEx\0", b"").ok_or("cuModuleLoadDataEx ausente")?;
            let cu_module_unload: unsafe extern "C" fn(CUmodule) -> CUresult =
                load_sym(lib.as_ptr(), b"cuModuleUnload\0", b"").ok_or("cuModuleUnload ausente")?;
            let cu_module_get_function: unsafe extern "C" fn(*mut CUfunction, CUmodule, *const u8) -> CUresult =
                load_sym(lib.as_ptr(), b"cuModuleGetFunction\0", b"").ok_or("cuModuleGetFunction ausente")?;
            let cu_mem_alloc: unsafe extern "C" fn(*mut CUdeviceptr, usize) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemAlloc_v2\0", b"cuMemAlloc\0").ok_or("cuMemAlloc ausente")?;
            let cu_mem_free: unsafe extern "C" fn(CUdeviceptr) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemFree_v2\0", b"cuMemFree\0").ok_or("cuMemFree ausente")?;
            let cu_memcpy_htod: unsafe extern "C" fn(CUdeviceptr, *const c_void, usize) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemcpyHtoD_v2\0", b"cuMemcpyHtoD\0").ok_or("cuMemcpyHtoD ausente")?;
            let cu_memcpy_dtoh: unsafe extern "C" fn(*mut c_void, CUdeviceptr, usize) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemcpyDtoH_v2\0", b"cuMemcpyDtoH\0").ok_or("cuMemcpyDtoH ausente")?;
            let cu_memset_d32: unsafe extern "C" fn(CUdeviceptr, u32, usize) -> CUresult =
                load_sym(lib.as_ptr(), b"cuMemsetD32_v2\0", b"cuMemsetD32\0").ok_or("cuMemsetD32 ausente")?;
            let cu_launch_kernel: unsafe extern "C" fn(
                CUfunction, u32, u32, u32, u32, u32, u32, u32, usize, *mut *mut c_void, *mut *mut c_void
            ) -> CUresult = load_sym(lib.as_ptr(), b"cuLaunchKernel\0", b"").ok_or("cuLaunchKernel ausente")?;
            let cu_ctx_synchronize: unsafe extern "C" fn() -> CUresult =
                load_sym(lib.as_ptr(), b"cuCtxSynchronize\0", b"").ok_or("cuCtxSynchronize ausente")?;

            if cu_init(0) != CUDA_SUCCESS {
                return Err("cuInit falhou".to_string());
            }
            let mut dev: CUdevice = 0;
            if cu_device_get(&mut dev, 0) != CUDA_SUCCESS {
                return Err("Nenhuma GPU CUDA encontrada".to_string());
            }
            let mut sm_count: i32 = 40;
            let mut sms_q: i32 = 0;
            if cu_device_get_attr(&mut sms_q, CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT, dev) == CUDA_SUCCESS && sms_q > 0 {
                sm_count = sms_q;
            }
            let mut name_buf = [0u8; 128];
            let device_name = if let Some(get_name) = cu_device_get_name {
                if get_name(name_buf.as_mut_ptr(), 128, dev) == CUDA_SUCCESS {
                    let end = name_buf.iter().position(|&b| b == 0).unwrap_or(name_buf.len());
                    String::from_utf8_lossy(&name_buf[..end]).to_string()
                } else {
                    "NVIDIA CUDA GPU".to_string()
                }
            } else {
                "NVIDIA CUDA GPU".to_string()
            };

            let mut ctx: CUcontext = 0;
            if cu_ctx_create(&mut ctx, 0, dev) != CUDA_SUCCESS {
                return Err("cuCtxCreate falhou".to_string());
            }

            let mut err_log = vec![0u8; 8192];
            let mut opts = [CU_JIT_ERROR_LOG_BUFFER, CU_JIT_ERROR_LOG_BUFFER_SIZE_BYTES];
            let mut opt_vals: [*mut c_void; 2] = [err_log.as_mut_ptr() as *mut c_void, 8192usize as *mut c_void];
            let mut module: CUmodule = 0;
            let rc_mod = cu_module_load_data_ex(&mut module, AUTOMATO_PTX_MODULE.as_ptr(), 2, opts.as_mut_ptr(), opt_vals.as_mut_ptr());
            if rc_mod != CUDA_SUCCESS {
                let end = err_log.iter().position(|&b| b == 0).unwrap_or(err_log.len());
                let msg = String::from_utf8_lossy(&err_log[..end]);
                let _ = cu_ctx_destroy(ctx);
                return Err(format!("PTX JIT erro automato ({rc_mod}): {msg}"));
            }

            let mut fn_cyclo: CUfunction = 0;
            if cu_module_get_function(&mut fn_cyclo, module, c"automato_cyclotomic_u64".as_ptr() as *const u8) != CUDA_SUCCESS {
                let _ = cu_module_unload(module);
                let _ = cu_ctx_destroy(ctx);
                return Err("cuModuleGetFunction(automato_cyclotomic_u64) falhou".to_string());
            }

            let mut d_bases: CUdeviceptr = 0;
            let mut d_defect: CUdeviceptr = 0;
            if cu_mem_alloc(&mut d_bases, num_bases.max(1) * 8) != CUDA_SUCCESS
                || cu_mem_alloc(&mut d_defect, 8) != CUDA_SUCCESS
            {
                if d_bases != 0 {
                    let _ = cu_mem_free(d_bases);
                }
                if d_defect != 0 {
                    let _ = cu_mem_free(d_defect);
                }
                let _ = cu_module_unload(module);
                let _ = cu_ctx_destroy(ctx);
                return Err("Falha ao alocar VRAM para CudaAutomatoEngine".to_string());
            }

            Ok(Self {
                drv: CudaDriver {
                    cu_module_unload,
                    cu_ctx_destroy,
                    cu_mem_free,
                    cu_memcpy_htod,
                    cu_memcpy_dtoh,
                    cu_memset_d32,
                    cu_launch_kernel,
                    cu_ctx_synchronize,
                },
                lib: lib.into_raw(),
                module,
                ctx,
                fn_cyclo,
                d_bases,
                d_defect,
                device_name,
                sm_count,
            })
        }
    }

    pub fn verify_cyclotomic_u64(
        &self,
        n: u64,
        n_inv: u64,
        one_mont: u64,
        r_prime: u32,
        bases_mont: &[u64],
    ) -> Result<Option<(usize, u32)>, String> {
        unsafe {
            let num_bases = bases_mont.len() as u32;
            if num_bases == 0 {
                return Ok(None);
            }
            if (self.drv.cu_memcpy_htod)(self.d_bases, bases_mont.as_ptr() as *const c_void, bases_mont.len() * 8) != CUDA_SUCCESS {
                return Err("cuMemcpyHtoD(bases) falhou".to_string());
            }
            let sentinel = u64::MAX;
            if (self.drv.cu_memcpy_htod)(self.d_defect, &sentinel as *const u64 as *const c_void, 8) != CUDA_SUCCESS {
                return Err("cuMemcpyHtoD(defect) falhou".to_string());
            }

            let mut p_n = n;
            let mut p_ninv = n_inv;
            let mut p_one = one_mont;
            let mut p_bases = self.d_bases;
            let mut p_defect = self.d_defect;
            let mut p_r = r_prime;
            let mut p_nbits = 64 - n.leading_zeros();
            let mut p_nmodr = (n % (r_prime as u64)) as u32;
            let mut p_nbases = num_bases;

            let mut params: [*mut c_void; 9] = [
                &mut p_n as *mut _ as *mut c_void,
                &mut p_ninv as *mut _ as *mut c_void,
                &mut p_one as *mut _ as *mut c_void,
                &mut p_bases as *mut _ as *mut c_void,
                &mut p_defect as *mut _ as *mut c_void,
                &mut p_r as *mut _ as *mut c_void,
                &mut p_nbits as *mut _ as *mut c_void,
                &mut p_nmodr as *mut _ as *mut c_void,
                &mut p_nbases as *mut _ as *mut c_void,
            ];

            let grid = num_bases.div_ceil(8);
            let rc = (self.drv.cu_launch_kernel)(
                self.fn_cyclo,
                grid, 1, 1,
                8, 1, 1,
                0, 0,
                params.as_mut_ptr(),
                ptr::null_mut(),
            );
            if rc != CUDA_SUCCESS {
                return Err(format!("cuLaunchKernel(automato_cyclotomic_u64) falhou ({rc})"));
            }
            if (self.drv.cu_ctx_synchronize)() != CUDA_SUCCESS {
                return Err("cuCtxSynchronize(automato) falhou".to_string());
            }

            let mut out: u64 = u64::MAX;
            let rc_out = (self.drv.cu_memcpy_dtoh)(&mut out as *mut u64 as *mut c_void, self.d_defect, 8);
            if rc_out != CUDA_SUCCESS {
                return Err(format!("cuMemcpyDtoH(defect) falhou ({rc_out})"));
            }
            if out == u64::MAX {
                Ok(None)
            } else {
                Ok(Some(((out >> 32) as usize, (out & 0xffff_ffff) as u32)))
            }
        }
    }
}

impl Drop for CudaAutomatoEngine {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.drv.cu_mem_free)(self.d_bases);
            let _ = (self.drv.cu_mem_free)(self.d_defect);
            if self.module != 0 {
                let _ = (self.drv.cu_module_unload)(self.module);
            }
            if self.ctx != 0 {
                let _ = (self.drv.cu_ctx_destroy)(self.ctx);
            }
            if !self.lib.is_null() {
                FreeLibrary(self.lib);
            }
        }
    }
}
