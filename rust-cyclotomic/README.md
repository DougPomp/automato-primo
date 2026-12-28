# Autômato Primo · Certificador Determinístico Ciclotômico & ECPP em Rust Puro (`rust-cyclotomic` · `v3 + ECPP`)

Implementação nativa ***zero-crate*** (`100% std` do Rust, `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, sem dependências externas) do motor de **certificação determinística incondicional de primalidade** (sem dependência da Hipótese de Riemann Generalizada — GRH), com exportação e auditoria independente de certificados JSON.

---

## Arquitetura em 4 Camadas / Pilares

| Módulo | Responsabilidade |
| :--- | :--- |
| [`src/bigint.rs`](src/bigint.rs) | Aritmética multiprecisão `BigUint` (Knuth Alg. D, `mod_inv` euclidiano estendido, `is_perfect_power`, `jacobi_symbol`), `MontCtx` CIOS (buffers de pilha até 4.096 bits, `redc_wide_schoolbook` / `redc_wide_karatsuba` com levantamento de Hensel para `k >= 80`), `mul_raw_limbs` / `sqr_raw_limbs` (Karatsuba + quadrado simétrico), `BarrettCtx` (forma normal) e `MontU64`. |
| [`src/orbits.rs`](src/orbits.rs) | **Camada 0 (Autômato Primo):** escada ortogonal `r = 8` (base `2 + √2` em $\mathbb{Z}_N[\sqrt{2}]$) + anel ortogonal $R_D$ (sequência de Selfridge com $(D/N) = -1$) + extração direta de fator via MDC no defeito da órbita. |
| [`src/aks_cyclotomic.rs`](src/aks_cyclotomic.rs) | **Pilar A (Provas Polinomiais):** `aks`, `phi-lenstra` e `phi-opt` (primo irrestrito $r \le 4.099$, cota combinatória assimétrica explorando $p < \sqrt{N}$: $\binom{t_1 + c_{\text{units}} - 1}{t_1 - 1}^2 > N^{2a+b}$, pares recíprocos $\tau: X \mapsto X^{-1}$ e execução multi-thread). |
| [`src/aprcl.rs`](src/aprcl.rs) | **Pilar B (APR-CL v3):** Somas de Jacobi em $\mathbb{Z}_N[\zeta_{p^k}]$ (`T_TABLE` cobrindo >4.362 bits), `CycElem` plano, arena bump `CycScratch` *zero-alloc*, Karatsuba em dois níveis + *Lazy Montgomery* (*single-REDC*), janela deslizante de 5 bits em `pow_big`, escalonamento dinâmico LPT, Passo 5 paralelo com `BarrettCtx` + CRT e telemetria por fase (`AprclTimings`). |
| [`src/hilbert_table.rs`](src/hilbert_table.rs) | **420 polinômios de classe de Hilbert verificados** ($h(D) \in \{1..8\}$, `165,4 KB`, gerados via fórmula exata de Dedekind–Weber com 360 dígitos de precisão e erro máximo $8,976 \times 10^{-215}$). |
| [`src/ecpp.rs`](src/ecpp.rs) | **Pilar C (ECPP Compacto):** Atkin–Morain / Goldwasser–Kilian com triagem em lote `u64` até **`250.000`**, pré-filtro Pollard `p-1` (`B1 = 1.500`), *fallback* Pollard rho adaptativo (`12.000` iterações para `bits ≥ 768`, `8.000` abaixo), retry/backtracking exaustivo, aritmética jacobiana em curvas elípticas, verificação afim exata e base `< 2^64` provada via APR-CL. |
| [`src/platform.rs`](src/platform.rs) | Camada de plataforma (`Timer` real via `env.now_ms()` em `wasm32`, `report_progress(done, total)` via `env.on_progress` e `fmt_ms` adaptativo). |
| [`src/lib.rs`](src/lib.rs) | ABI WebAssembly *zero-bindgen* com exports `wasm_prove`, `wasm_verify`, `wasm_aprcl_plan`, `wasm_aprcl_jacobi_chunk`, `wasm_aprcl_finalize` e `wasm_verify_ecpp_chunk`. |
| [`src/cert.rs`](src/cert.rs) | Gravador e verificador paralelo independente de certificados JSON auditáveis (`aprcl`, `ecpp`, `phi-opt`, `phi-lenstra`, `aks`). |
| [`src/main.rs`](src/main.rs) | Interface CLI (`<N>`, `--method`, `--threads`, `--cert`, `--verify`, `--bench`, `--max-bits`, `--cert-dir`) e suíte de `6` testes lib + `16` testes bin. |

---

## Desempenho Empírico Medido (`rustc 1.100.1`, `--release`, 16 threads)

### Camada 0 (Órbitas Algébricas) & Pilar A (`phi-opt` vs `phi-lenstra` vs `aks`)
- **Controles compostos e pseudoprimos de Carmichael (Camada 0):** descartados em **`0,018–0,058 ms`** (incluindo `561`, `162.401`, `1.022.117` e `172.947.529`). Silenciosa em todos os primos reais testados de `31` até **`2.048` bits**.
- **$2^{31} - 1$ (31 bits):** `aks` `8,80 s` → `phi-lenstra` `1,25 s` → **`phi-opt` `510,2 ms`** (**17,2×** mais rápido).
- **$2^{64} - 59$ (64 bits):** **`phi-opt` `55,37 s`** vs. **`aprcl` `2,44 ms`**.

### Comparativo Direto: APR-CL v3 vs. ECPP (Provas Incondicionais & Auditoria)

| Primo | APR-CL Prova | APR-CL Cert | APR-CL Verify | **ECPP Prova** | ECPP Cert | **ECPP Verify** | Ganho Verify |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| $2^{31} - 1$ (31b) | **`1,13 ms`** | `0,91 KB` | `14,62 ms` | — | — | — | — |
| $2^{64} - 59$ (64b) | **`2,44 ms`** | — | — | — | — | — | — |
| $2^{128} - 159$ (128b) | `3,52 ms` | `3,20 KB` | `7,34 ms` | `22,59 ms` | **`0,61 KB`** | **`2,79 ms`** | **2,63×** |
| $2^{256} - 189$ (256b) | `8,34 ms` | `5,80 KB` | `10,89 ms` | `91,10 ms` | **`2,64 KB`** | **`4,79 ms`** | **2,27×** |
| $2^{512} - 569$ (512b) | `46,74 ms` | `10,90 KB` | `62,61 ms` | `559,34 ms` | **`9,29 KB`** | **`9,72 ms`** | **6,44×** |
| $2^{1024} - 105$ (1.024b) | `624,48 ms` | `18,84 KB` | `871,84 ms` | `11.486,16 ms` | **`39,61 KB`** | **`44,27 ms`** | **19,7×** |
| $2^{2048} - 1557$ (2.048b) | **`9,22 s`** | `40,43 KB` | `10,93 s` | *(>120 s c/ h ≤ 8)* | — | — | — |
| $2^{3072} - 47$ (3.072b) | **`38,82 s`** | `60,87 KB` | `42,80 s` | — | — | — | — |
| $2^{4096} - 2549$ (4.096b · 1.234 díg.) | **`132,29 s`** | `74,08 KB` | `126,95 s` | — | — | — | — |

- **Telemetria de fase em 4.096 bits (`APR-CL v3`):** `jacobi = 113,55 s` (`86%`) e `step5 = 18,55 s` (`14%`).
- **Microbenchmarks de núcleo (`x86_64`):**
  - `BarrettCtx` (forma normal) venceu `MontCtx + from_mont_into` no Passo 5 por **1,72×–3,79×** (`k=19`: `0,74 vs 1,54 µs`; `k=27`: `2,65 vs 4,55 µs`; `k=35`: `2,97 vs 11,26 µs`).
  - `redc_wide_schoolbook` venceu `redc_wide_karatsuba` em `k=32` (`2,35 vs 3,85 µs`), `k=48` (`6,07 vs 6,93 µs`) e `k=64` (`16,12 vs 40,28 µs`); *crossover* calibrado em `k >= 80` (>5.120 bits).
- **Nota honesta sobre ECPP em 2.048 bits:** uma tentativa avulsa excedeu 120 s no *downrun* com o conjunto atual de polinômios $h(D) \le 8$; nessa faixa o método recomendado hoje no motor é o `APR-CL` (`9,22 s` em `2.048b`, `38,82 s` em `3.072b` e `132,29 s` em `4.096b`).
- **Certificados verificados em [`certs/`](certs/):** 15 arquivos JSON cobrindo `phi-opt` (`31b`, `61b`), `APR-CL` (`31b`–`4.096b`) e `ECPP` (`128b`–`1.024b`).

### Compilação WebAssembly Multi-Worker (`v8.0` · `dist/cyclotomic.wasm`)
- **Artefato final (`[profile.wasm-release]`, `opt-level = "s"`):** **`542.914 B` (`530,2 KB`)** — `21,7%` menor e `10–24%` mais rápido em Wasm do que `opt-level = 3` (`693.586 B`), e **`-97.766 B`** menor que o build anterior (`640.680 B`).
- **Sem `SharedArrayBuffer` nem `wasm-bindgen`:** coordenação LPT multi-worker via `wasm_aprcl_plan` → `wasm_aprcl_jacobi_chunk` → `wasm_aprcl_finalize` e auditoria fatiada via `wasm_verify_ecpp_chunk`.
- **Desempenho real no navegador (Chromium 16 núcleos lógicos, `v8.0`):**
  - **`APR-CL` `2¹⁰²⁴ − 105` (12 Web Workers):** **`2,3 s`** (`setup=1.20ms jacobi=1945.6ms lp=0.000ms step5=245.7ms`) — **~5,7×** mais rápido que os `13,2 s` single-thread anteriores, com progresso ao vivo (`0/185 → 180/185 → 99%`).
  - **`ECPP` `2²⁵⁶ − 189`:** **`1,1 s`** (`1.062,00 ms`, 6 etapas, base 47b APR-CL); auditoria local em **`89 ms` (6 Workers)**.
  - **Auditor Independente `prime_1024b_ecpp.json` (`39,6 KB`, 34 passos):** **`198 ms` em 8 Web Workers** (`1024b → base APR-CL 48b`); adulteração de 1 dígito rejeitada em **`17 ms`**.
  - **Validação em Node v24 (`checks/cyclotomic.mjs`):** `APR-CL 1.024b` particionado em 4 fatias (`12.162,5 ms` / 185 ticks), `256b` (`49,7 ms` / 55 ticks), `ECPP 128b` (`45,2 ms`), `ECPP 256b` (`1.055,4 ms`), `phi-opt 31b` (`967,4 ms`), `ECPP 1.024b verify` 4 fatias (`610,7 ms`).

---

## Como Compilar, Testar e Executar (PowerShell)

```powershell
# Compilar em modo release (zero crates externas)
cargo build --release --manifest-path "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\Cargo.toml"

# Executar todos os testes (6 lib + 16 bin) + microbenchmarks (zero warnings)
cargo test --release --manifest-path "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\Cargo.toml" -- --nocapture

# Compilar o módulo WebAssembly multi-worker
cargo build --lib --target wasm32-unknown-unknown --profile wasm-release --manifest-path "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\Cargo.toml"

# Certificar um número N e salvar certificado JSON
& "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\target\release\automato-primo-cyclotomic.exe" <N> --method aprcl --threads 16 --cert cert.json
& "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\target\release\automato-primo-cyclotomic.exe" <N> --method ecpp --threads 16 --cert cert_ecpp.json
# Métodos aceitos em --method: aprcl | ecpp | phi-opt | phi-lenstra | aks | all

# Auditar um certificado ECPP de 1.024 bits (~44,27 ms!)
& "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\target\release\automato-primo-cyclotomic.exe" --verify "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\certs\prime_1024b_ecpp.json"

# Reproduzir a bateria completa de benchmarks (APR-CL 31b–4.096b + ECPP 128b–1.024b)
& "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\target\release\automato-primo-cyclotomic.exe" --bench --cert-dir "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\certs"
```

---

> **Documentação relacionada:** veja o [relatório completo de engenharia e benchmarks (`../artefatos/relatorio_certificacao_ciclotomica_rust.md`)](../artefatos/relatorio_certificacao_ciclotomica_rust.md), a [teoria formal de anéis e órbitas (`../artefatos/teoria_aneis_orbitas_automato_primo.md`)](../artefatos/teoria_aneis_orbitas_automato_primo.md) e o [README principal (`../README.md`)](../README.md).
>
> **Licença e Proteção de Patente:** distribuído sob a [Licença Não-Comercial com Reserva Explícita de Patente (`../LICENSE`)](../LICENSE). Nenhuma licença de patente é concedida — veja [`../PATENTS.md`](../PATENTS.md).
