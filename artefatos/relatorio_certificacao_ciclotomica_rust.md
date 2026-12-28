# Certificação Determinística de Primalidade em Anéis Ciclotômicos & ECPP (Rust Puro)

**Projeto:** Autômato Primo · Motor `automato-primo-cyclotomic` **v3 + ECPP** (zero dependências externas)  
**Autor:** Douglas Pompermayer  
**Ambiente de medição:** Windows · `rustc 1.100.1` (`--release`, `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`) · 16 threads  
**Diretório-fonte:** [`rust-cyclotomic/`](../rust-cyclotomic/README.md) (laboratório web `dist/` mantido intacto) · **Teoria formal:** [`teoria_aneis_orbitas_automato_primo.md`](teoria_aneis_orbitas_automato_primo.md)

---

## 1. Resumo Executivo

Este relatório documenta a implementação do zero, a análise empírica de gargalos e a prova prática de um **certificador determinístico incondicional de primalidade** (sem dependência da Hipótese de Riemann Generalizada — GRH) em Rust puro sem crates externas, integrando quatro camadas complementares:

- **Camada 0 (Órbitas Algébricas do Autômato Primo — `src/orbits.rs`):** descarta compostos e pseudoprimos de Carmichael (ex.: `561`, `162.401`, `172.947.529`) em **0,018–0,058 ms**, e foi validada como silenciosa em todos os primos reais de `31` até **`2.048 bits`** (após corrigir a base da órbita $r=8$ para `2 + √2`, idêntica a `dist/engine.mjs`).
- **Pilar A ($\Phi_r(X)$ + Cota Assimétrica + Pares Recíprocos — `src/aks_cyclotomic.rs`):** certifica $2^{31}-1$ em **510,2 ms** (**17,2×** mais rápido que AKS clássico) e **64 bits incondicional** ($2^{64}-59$) em **55,4 s**.
- **Pilar B (APR-CL v3 por Somas de Jacobi em $\mathbb{Z}_N[\zeta_{p^k}]$ — `src/aprcl.rs`):** certifica incondicionalmente até **4.096 bits (1.234 dígitos decimais)** com `CycScratch` zero-alloc, Karatsuba em dois níveis, Lazy Montgomery, Barrett no Passo 5 e telemetria por fase (`setup`, `jacobi`, `lp_extra`, `step5`).
- **Pilar C (ECPP Compacto por Curvas Elípticas CM — `src/ecpp.rs` + `src/hilbert_table.rs`):** usa **420 polinômios de classe de Hilbert verificados** ($h(D) \in \{1..8\}$, erro máximo $8,98 \times 10^{-215}$), triagem em lote `u64` expandida até **`250.000`** (na `v8.0`), pré-filtro Pollard `p-1` (`B1 = 1.500`), Pollard rho adaptativo (`12.000` iterações para `bits ≥ 768`) e backtracking, gerando certificados $O(\log N)$ auditáveis em **milissegundos** — **19,7× mais rápido** para auditar em `1.024 bits` (`44,27 ms` vs. `871,84 ms` no APR-CL).

---

## 2. Os 4 Gargalos do Motor v2 e Como Foram Resolvidos

| Gargalo | Diagnóstico | Solução Implementada | Resultado Medido |
|---|---|---|---|
| **1. Alocações no heap em `poly_mul_wide` / `poly_sqr_wide`** | Recursão de Karatsuba criava `vec![0u64; ...]` a cada chamada | Arena bump reutilizável `CycScratch` + buffer duplo `res_a`/`res_b` em `pow_big` | Zero alocações no heap dentro do loop de exponenciação |
| **2. REDC escolar $O(k^2)$ em 3.072–4.096b** | `redc_wide` escolar sem alternativa subquadrática | Implementados `mul_low_limbs`, levantamento de Newton–Hensel (`n_inv_full = -N^{-1} mod 2^{64k}`) e `redc_wide_karatsuba` | Microbenchmark empírico mostrou `schoolbook` mais rápido para `k <= 64` (26–36% em `k=32/64`); crossover fixado em `k >= 80` (>5.120b) |
| **3. Telemetria de fase & Passo 5 (`t = 24,5M`)** | Faltava medir `jacobi` vs `step5`, e `from_mont_into` era chamado em todo passo | Adicionado `AprclTimings` + `BarrettCtx` (forma normal, comparação $O(1)$ com $\sqrt{N}$) | `BarrettCtx` venceu `MontCtx+from` em **1,72×–3,79×**; em 4.096b, `jacobi = 113,55 s` (86%) e `step5 = 18,55 s` (14%) |
| **4. Auditoria lenta em 1.024–4.096b** | No APR-CL, `--verify` reexecuta as somas de Jacobi (~mesmo tempo da prova) | Implementado **ECPP** (Atkin–Morain / Goldwasser–Kilian) com 420 polinômios de Hilbert verificados | `prime_1024b_ecpp.json` (`39,61 KB`) auditado em **`44,27 ms`** (**19,7×** mais rápido que APR-CL) |

---

## 3. Microbenchmarks Empíricos (`rustc 1.100.1`, `--release`, x86_64)

### 3.1 `redc_wide`: Schoolbook vs. Karatsuba (Hensel)
| Limbs (`k`) | Bits | `schoolbook` | `karatsuba` | Mais rápido |
|---:|---:|---:|---:|---|
| 32 | 2.048 | **`2,35 µs`** | `3,85 µs` | `schoolbook` (1,64×) |
| 48 | 3.072 | **`6,07 µs`** | `6,93 µs` | `schoolbook` (1,14×) |
| 64 | 4.096 | **`16,12 µs`** | `40,28 µs` | `schoolbook` (2,50×) |

### 3.2 Passo 5 (`r_i = N^i mod e_odd`): `BarrettCtx` vs. `MontCtx + from_mont_into`
| Limbs (`k`) | `BarrettCtx` (forma normal) | `MontCtx + from_mont_into` | Speedup |
|---:|---:|---:|---:|
| 19 | **`0,74 µs`** | `1,54 µs` | **2,08×** |
| 27 | **`2,65 µs`** | `4,55 µs` | **1,72×** |
| 35 | **`2,97 µs`** | `11,26 µs` | **3,79×** |

---

## 4. Comparativo Direto: APR-CL v3 vs. ECPP (16 threads)

| Primo | APR-CL Prova | APR-CL Cert | APR-CL Verify | **ECPP Prova** | ECPP Passos | ECPP Cert | **ECPP Verify** | Ganho Verify |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| $2^{128}-159$ (128b) | `3,52 ms` | `3,20 KB` | `7,34 ms` | `22,59 ms` | 2 | **`0,61 KB`** | **`2,79 ms`** | **2,63×** |
| $2^{256}-189$ (256b) | `8,34 ms` | `5,80 KB` | `10,89 ms` | `91,10 ms` | 7 | **`2,64 KB`** | **`4,79 ms`** | **2,27×** |
| $2^{512}-569$ (512b) | `46,74 ms` | `10,90 KB` | `62,61 ms` | `559,34 ms` | 15 | **`9,29 KB`** | **`9,72 ms`** | **6,44×** |
| $2^{1024}-105$ (1.024b) | `624,48 ms` | `18,84 KB` | `871,84 ms` | `11.486,16 ms` | 34 | **`39,61 KB`** | **`44,27 ms`** | **19,7×** |

*(Em `2.048 bits`, uma tentativa avulsa de ECPP ultrapassou 120 s no downrun com `h <= 8` — o método ideal nessa faixa hoje no motor é o `APR-CL`, que prova `2.048b` em `9,22 s` e `4.096b` em `132,3 s`.)*

---

## 5. Resultados Completos da Prova Prática (`--bench` v3, 16 threads)

### 5.1 Controles Compostos e Pseudoprimos de Carmichael (Camada 0)

| Alvo | Tempo | Camada | Evidência / Fator |
|---|---:|---|---|
| `35` (composto pequeno) | `0,078 ms` | `orbita_r8` | Fator `7` via resíduo `(7, 28)` |
| `561` (Carmichael #1) | `0,018 ms` | `orbita_r8` | Fator `3` via resíduo `(15, 153)` |
| `162401` (Carmichael) | `0,058 ms` | `orbita_rd` | Defeito `(5282, 98586)` em `D=-11, Q=3` |
| `1022117` (`1009 × 1013`) | `0,025 ms` | `orbita_r8` | Resíduo `(2, 3)` em $\mathbb{Z}_N[\sqrt{2}]$ |
| `172947529` (Carmichael forte) | `0,028 ms` | `orbita_r8` | Fator `919` via resíduo `(126379044, 169374457)` |

### 5.2 Evolução APR-CL (v0 → v1 → v2 → v3) + Telemetria de Fase

| Primo | v0 | v1 | v2 | v3 (total) | `jacobi_ms` | `step5_ms` | v3 Verify |
|---|---:|---:|---:|---:|---:|---:|---:|
| $2^{31}-1$ (31b) | `0,75 ms` | `1,22 ms` | `11,57 ms` | **`1,13 ms`** | `0,4 ms` | `0,6 ms` | `14,62 ms` |
| $2^{64}-59$ (64b) | `1,21 ms` | `2,04 ms` | `2,41 ms` | **`2,44 ms`** | `1,0 ms` | `1,0 ms` | — |
| $2^{128}-159$ (128b) | `5,32 ms` | `2,49 ms` | `3,54 ms` | **`3,52 ms`** | `1,7 ms` | `0,8 ms` | `7,34 ms` |
| $2^{256}-189$ (256b) | `15,56 ms` | `6,03 ms` | `8,83 ms` | **`8,34 ms`** | `6,0 ms` | `1,3 ms` | `10,89 ms` |
| $2^{512}-569$ (512b) | `188,98 ms` | `64,79 ms` | `43,28 ms` | **`46,74 ms`** | `42,5 ms` | `1,4 ms` | `62,61 ms` |
| $2^{1024}-105$ (1.024b) | — | `674,49 ms` | `566,75 ms` | **`624,48 ms`** | `606,3 ms` | `11,6 ms` | `871,84 ms` |
| $2^{2048}-1557$ (2.048b) | — | `13.677,94 ms` | `7.937,14 ms` | **`9.217,46 ms`** | `8.692,2 ms` | `501,5 ms` | `10.931,86 ms` |
| $2^{3072}-47$ (3.072b) | — | — | `31.555,64 ms` | **`38.824,06 ms`** | `32.663,6 ms` | `6.089,6 ms` | `42.799,49 ms` |
| $2^{4096}-2549$ (4.096b) | — | — | `104.152,44 ms` | **`132.293,67 ms`** | `113.549,9 ms` | `18.548,9 ms` | `126.952,28 ms` |

*(Nota: na execução v3 completa, mesmo `aks` intocado variou de `7,3 s` para `8,8 s` por throttling térmico/carga do notebook; os ganhos estruturais de `CycScratch` e `BarrettCtx` foram confirmados diretamente nos microbenchmarks isolados.)*

### 5.3 Certificados JSON Exportados e Validados (`rust-cyclotomic/certs/` — 15 arquivos)

| Arquivo | Tamanho | Auditoria (`--verify`) |
|---|---:|---|
| `prime_128b_ecpp.json` | **`0,61 KB`** | `VALIDO [ECPP]` · `2,79 ms` (2 passos) |
| `prime_31b_aprcl.json` | `0,91 KB` | `VALIDO [APR-CL]` · `14,62 ms` |
| `prime_61b_aprcl.json` | `2,20 KB` | `VALIDO [APR-CL]` · `15,70 ms` |
| `prime_256b_ecpp.json` | **`2,64 KB`** | `VALIDO [ECPP]` · `4,79 ms` (7 passos) |
| `prime_128b_aprcl.json` | `3,20 KB` | `VALIDO [APR-CL]` · `7,34 ms` |
| `prime_256b_aprcl.json` | `5,80 KB` | `VALIDO [APR-CL]` · `10,89 ms` |
| `prime_31b_phi_opt.json` | `8,61 KB` | `VALIDO [phi-opt]` · `172,33 ms` |
| `prime_512b_ecpp.json` | **`9,29 KB`** | `VALIDO [ECPP]` · `9,72 ms` (15 passos) |
| `prime_512b_aprcl.json` | `10,90 KB` | `VALIDO [APR-CL]` · `62,61 ms` |
| `prime_1024b_aprcl.json` | `18,84 KB` | `VALIDO [APR-CL]` · `871,84 ms` |
| `prime_1024b_ecpp.json` | **`39,61 KB`** | `VALIDO [ECPP]` · **`44,27 ms`** (34 passos) |
| `prime_2048b_aprcl.json` | `40,43 KB` | `VALIDO [APR-CL]` · `10.931,86 ms` |
| `prime_61b_phi_opt.json` | `48,02 KB` | `VALIDO [phi-opt]` · `14.397,69 ms` |
| `prime_3072b_aprcl.json` | `60,87 KB` | `VALIDO [APR-CL]` · `42.799,49 ms` |
| `prime_4096b_aprcl.json` | `74,08 KB` | `VALIDO [APR-CL]` · `126.952,28 ms` |

---

## 6. Validação e Integridade (`cargo test --release`)

**`6/6` testes lib + `16/16` testes bin aprovados** (zero avisos de compilação):
- `test_orbits_silent_on_real_primes`: Camada 0 (`r=8` com base `2+√2` + `R_D`) confirmada silenciosa em primos reais de `31b` até `1.024b` (e também verificada em `2.048b` via CLI).
- `test_mul_low_redc_karatsuba_and_barrett`: levantamento de Hensel (`(-N^{-1})·N ≡ -1 mod 2^{64k}`), `redc_wide_karatsuba` vs `schoolbook` em `k = 24, 32, 48, 64` e `BarrettCtx` em `k = 19, 27, 35`.
- `test_karatsuba_raw_limbs`, `test_wide_arithmetic_edge_4096b`, `test_scratch_karatsuba_all_ring_families`, `test_parallel_step5_detects_factor`, `test_bench_redc_and_barrett_thresholds`.
- `test_ecpp_cert_roundtrip_and_tamper` (128b, 256b, 512b + rejeição de adulteração em `px`) e `test_ecpp_1024b_cert_roundtrip`.
- `test_bigint_arithmetic_and_div`, `test_all_methods_agree_2_to_1500`, `test_carmichael_and_composites`, `test_aprcl_all_mod8_classes_and_k_ge_3`, `test_aprcl_all_four_mod8_at_128_and_256_bits`, `test_aprcl_1024b_cert_roundtrip`, `test_phi_opt_cert_roundtrip_and_tamper`.

---

## 7. Evolução `v8.0` — WebAssembly Multi-Worker Sem `SharedArrayBuffer`

Na `v8.0`, o mesmo núcleo `rust-cyclotomic` foi exposto via ABI WebAssembly minimalista (`src/lib.rs` + `src/platform.rs`) com `env.now_ms()` real, `env.on_progress(done, total)` e 4 novos exports particionados (`wasm_aprcl_plan`, `wasm_aprcl_jacobi_chunk`, `wasm_aprcl_finalize`, `wasm_verify_ecpp_chunk`), permitindo paralelismo LPT entre Web Workers sem exigir `COOP`/`COEP` nem `SharedArrayBuffer`.

### 7.1 Comparativo `[profile.wasm-release]`: `opt-level = 3` vs `opt-level = "s"` (Node v24)

| Perfil | Tamanho `.wasm` | APR-CL `256b` | APR-CL `1.024b` (pipeline) | ECPP `1.024b` verify (4 fatias) |
|---|---:|---:|---:|---:|
| `opt-level = 3` | `693.586 B` | `66,62 ms` | `12.450,62 ms` | `668,36 ms` |
| **`opt-level = "s"` (adotado)** | **`542.914 B` (`530,2 KB`)** | **`61,26 ms`** | **`11.079,31 ms`** | **`506,61 ms`** |

*(Economia de **`-97.766 B`** frente ao `.wasm` anterior de `640.680 B` e **`-21,7%`** frente a `opt-level = 3`, sendo simultaneamente mais rápido em `10–24%` no motor V8.)*

### 7.2 Medições Reais E2E no Navegador (`Chromium`, 16 núcleos lógicos)

- **`APR-CL` `2¹⁰²⁴ − 105` (12 Web Workers Wasm):** **`2,3 s`** (`setup=1.20ms jacobi=1945.6ms lp=0.000ms step5=245.7ms`) — **~5,7×** mais rápido que os `13,2 s` single-thread anteriores, com progresso ao vivo (`0/185 → 180/185 → 99%`). *(Nota: `lp=0.000ms` reflete clamping de timer `<10 µs` do Chromium; em Node mede `0.002 ms`.)*
- **`ECPP` `2²⁵⁶ − 189` (triagem `250.000`):** **`1,1 s`** (`1.062,00 ms`, 6 etapas, base 47b APR-CL); auditoria local em **`89 ms` (6 Workers)**.
- **Auditor Independente `prime_1024b_ecpp.json` (`39,6 KB`, 34 passos):** **`198 ms` em 8 Web Workers** (`1024 bits → base APR-CL 48 bits`); adulteração de 1 dígito rejeitada em **`17 ms`** (`FALHA no passo ECPP 0`).
- **Suíte Node (`checks/cyclotomic.mjs`, exit 0):** `-7 → outside`, `APR-CL 1.024b` particionado 4 fatias (`12.162,5 ms` / 185 ticks), `256b` (`49,7 ms` / 55 ticks), `ECPP 128b` (`45,2 ms`), `ECPP 256b` (`1.055,4 ms`), `phi-opt 31b` (`967,4 ms`), `ECPP 1.024b verify` 4 fatias (`610,7 ms`).
- **Captura da interface:** [`capturas_interface/automato_v8_wasm_auditor.png`](capturas_interface/automato_v8_wasm_auditor.png).

---

## 8. Reprodução dos Resultados

```powershell
# Todos os 16 testes + microbenchmarks REDC e Barrett
cargo test --release --manifest-path "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\Cargo.toml" -- --nocapture

# Benchmark completo (APR-CL 31b-4.096b + ECPP 128b-1.024b)
& "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\target\release\automato-primo-cyclotomic.exe" --bench --cert-dir "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\certs"

# Certificar e auditar 1.024 bits via ECPP (~44 ms para auditar!)
& "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\target\release\automato-primo-cyclotomic.exe" --verify "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\certs\prime_1024b_ecpp.json"
```

---

> **Links relacionados:** [`../rust-cyclotomic/README.md`](../rust-cyclotomic/README.md) · [`teoria_aneis_orbitas_automato_primo.md`](teoria_aneis_orbitas_automato_primo.md) · [`../README.md`](../README.md)
