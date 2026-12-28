# Autômato Primo · Certificador Determinístico Ciclotômico, ECPP & Formas Especiais em Rust Puro (`rust-cyclotomic` · `v9.0.0`)

Implementação nativa ***zero-crate*** (`100% std` do Rust, `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, sem dependências externas) do motor de **certificação determinística incondicional de primalidade** (sem dependência da Hipótese de Riemann Generalizada — GRH), com exportação e auditoria independente de certificados JSON.

---

## Arquitetura em 4 Camadas / Pilares

| Módulo | Responsabilidade |
| :--- | :--- |
| [`src/bigint.rs`](src/bigint.rs) | Aritmética multiprecisão `BigUint` (`MontCtx` em pilha até `k ≤ 128` / **`8.192b`**, `BarrettCtx` até `k ≤ 96` / `6.144b`), **Toom-Cook 3-way** (`TOOM3_THRESHOLD = 48`) e **Goldilocks NTT exato** de 1 primo (`P = 2^64 - 2^32 + 1`, `g = 7`, `NTT_THRESHOLD = 384`, `2,3×` em `k = 512`). |
| [`src/orbits.rs`](src/orbits.rs) | **Camada 0 (Autômato Primo):** escada ortogonal `r = 8` (base `2 + √2` em $\mathbb{Z}_N[\sqrt{2}]$) + anel ortogonal $R_D$ (Selfridge) + extração direta de fator via MDC no defeito (silenciosa até `4.096b`; `433 ms` em `2^4096-2549`). |
| [`src/aks_cyclotomic.rs`](src/aks_cyclotomic.rs) | **Pilar A (Provas Polinomiais):** `aks`, `phi-lenstra` e `phi-opt` (primo irrestrito $r \le 4.099$, cota combinatória assimétrica explorando $p < \sqrt{N}$: $\binom{t_1 + c_{\text{units}} - 1}{t_1 - 1}^2 > N^{2a+b}$, pares recíprocos $\tau: X \mapsto X^{-1}$). |
| [`src/aprcl.rs`](src/aprcl.rs) | **Pilar B (APR-CL):** Somas de Jacobi em $\mathbb{Z}_N[\zeta_{p^k}]$ com **`T_TABLE` expandida até `t = 245.044.800`** (`e(t) = 4.139b`, **`e(t)² = 8.278 bits > 8.192b`**, `max_deg = 32`), `CycScratch` *zero-alloc*, Karatsuba em dois níveis, *Lazy Montgomery*, janela deslizante 5-bit e **Passo 5 fatiável/paralelo** (`verify_trial_powers_range`). |
| [`src/hilbert_table.rs`](src/hilbert_table.rs) | **420 polinômios de classe de Hilbert** em blob binário compacto (`59.376 B`, $h(D) \in \{1..8\}$). |
| [`src/weber_table.rs`](src/weber_table.rs) | **`1.218` polinômios de classe de Weber** em **ZigZag+LEB128** (`217.628 B` / `212,5 KB`, **`1.067 F` + `151 F3`**, `1.048` fundamentais + `170` ordens ímpares, **`1.449/1.449` validados por curva elíptica real**). |
| [`src/ecpp.rs`](src/ecpp.rs) | **Pilar C (ECPP `2.048b`):** **`1.638` discriminantes** (`420` Hilbert + `1.218` Weber), `EcScratch` zero-alloc, aritmética polinomial em `MontCtx`, **ECM Estágio 1** (Montgomery XZ-only, Suyama), `max_depth = 512` e suporte multi-Worker fatiado. |
| [`src/special.rs`](src/special.rs) | **Pilar D (Formas Especiais):** **Mersenne (Lucas–Lehmer)**, **Proth**, **Pépin (Fermat)** e **Rödseth LLR**, redução Mersenne por shift+fold e certificados JSON `method: "special"` auditáveis. |
| [`src/platform.rs`](src/platform.rs) | Camada de plataforma (`Timer` real via `env.now_ms()` em `wasm32`, `report_progress(done, total)` via `env.on_progress` e `fmt_ms` adaptativo). |
| [`src/lib.rs`](src/lib.rs) | ABI WebAssembly *zero-bindgen* com **`18` exports** (`wasm_alloc`, `wasm_dealloc`, `wasm_result_ptr`, `wasm_result_len`, `wasm_prove`, `wasm_verify`, `wasm_aprcl_{plan,jacobi_chunk,step5_chunk,finalize}`, `wasm_verify_aprcl_{chunk,chunk_ex,step5_chunk}`, `wasm_verify_ecpp_chunk`, `wasm_ecpp_{preflight,search_chunk,build_step,finalize}`). |
| [`src/cert.rs`](src/cert.rs) | Gravador e verificador paralelo independente de certificados JSON com scanner estrito consciente de profundidade (4 schemas: `ecpp`, `aprcl`, `phi-opt`, `special`). |
| [`src/main.rs`](src/main.rs) | Interface CLI (`<N>`, `--method`, `--threads`, `--cert`, `--verify`, `--bench`, `--max-bits`, `--cert-dir`) e suíte de **`23` testes lib + `27` testes bin** (`0` warnings). |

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

### Compilação WebAssembly Multi-Worker (`v9.0.0` · `dist/cyclotomic.wasm`)
- **Artefato final (`18` exports, `1.638` discriminantes Hilbert+Weber, Toom-3, Goldilocks NTT, ECM Estágio 1, `special.rs`):** **`815.845 B` (`796,7 KB` raw | `445,5 KB` gzip-9 | `400,6 KB` brotli-11)**.
- **Binário nativo (`automato-primo-cyclotomic.exe`):** **`1.313.559 B`**.
- **Desempenho real medido (`v9.0.0`, `12` threads nativo / Wasm):**
  - **ECPP `256b`:** `270,3 ms` nativo (`6` etapas, base `44b`); **`512b`:** `548,6 ms` (`9` etapas, base `61b`); **`1.024b`:** **`5,1 s`** (`28` etapas, **`4,4×`** vs `22,4 s` na `v8.1.0`); **`2.048b` (`2²⁰⁴⁸ − 1557`):** **`197,8 s` (`3m18s`)** (`71` etapas, base `43b`, **`141,0 KB` JSON**, `--verify` **`223,6 ms`** nativo / **`5,88 s`** 1t Wasm!).
  - **APR-CL `1.024b`:** **`632,2 ms`** nativo (`t=166.320`, `185` somas); **`2.048b`:** **`8,54 s`** nativo (`t=2.162.160`, `e=1.161b`, `399` somas, `40,4 KB` JSON, `--verify` **`7,57 s`** nativo).
  - **Formas Especiais (`special.rs`):** **`M₁₉₉₃₇` (`6.002` dígitos):** **`1,25 s`** nativo / **`2,27 s`** Wasm (`6,1 KB` JSON, `--verify` **`1,15 s`** nativo / **`2,55 s`** Wasm); **`M₄₄₄₉₇` (`13.395` dígitos):** **`36,56 s`** nativo!
  - **8 certificados em `dist/certs/`** (`128b/256b/512b/1.024b/2.048b ECPP`, `256b/2.048b APR-CL`, `19.937b Mersenne`), todos `VALIDO` e com rejeição de adulteração nos **4/4 schemas** (`ecpp`, `aprcl`, `phi-opt`, `special`).

---

## Como Compilar, Testar e Executar (PowerShell)

```powershell
# Compilar em modo release (zero crates externas)
cargo build --release --manifest-path "C:\Users\Doug\Documents\Automato-Primo\rust-cyclotomic\Cargo.toml"

# Executar todos os testes (23 lib + 27 bin) + microbenchmarks (zero warnings)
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
