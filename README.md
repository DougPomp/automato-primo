# Autômato Primo

[![Demo Online](https://img.shields.io/badge/Demo_Online-GitHub_Pages-84cc16?style=for-the-badge)](https://dougpomp.github.io/automato-primo/)
[![Web UI v8.1](https://img.shields.io/badge/Web_UI-v8.1_Rust_Wasm_%2B_WebGPU-10b981?style=for-the-badge)](https://dougpomp.github.io/automato-primo/)
[![Slides Foco Autômato Primo](https://img.shields.io/badge/Slides_Aut%C3%B4mato_Primo-15_P%C3%A1ginas_PDF-22c55e?style=for-the-badge)](Apresentacao_Foco_Automato_Primo.pdf)
[![Apresentação Geral](https://img.shields.io/badge/Slides_Gerais-14_P%C3%A1ginas_PDF-0ea5e9?style=for-the-badge)](Apresentacao_Automato_Primo.pdf)
[![Certificador Ciclotômico](https://img.shields.io/badge/APR--CL_4096b_%2B_ECPP_1024b-Rust_Zero--Crate-06b6d4?style=for-the-badge)](#2-certificador-determinístico-ciclotômico--ecpp-em-rust-puro-rust-cyclotomic--v3--ecpp)
[![Motor Nativo](https://img.shields.io/badge/SIQS_v6_%2B_--automato-Rust_%2B_CUDA_PTX-f59e0b?style=for-the-badge)](#3-motor-nativo-rust--cuda-ptx-rust-siqs--siqs-v6)
[![Release v8.1.0](https://img.shields.io/badge/Release_Bin%C3%A1rio-v8.1.0-3b82f6?style=for-the-badge)](https://github.com/DougPomp/automato-primo/releases/tag/v8.1.0)
[![Licença](https://img.shields.io/badge/Licen%C3%A7a-N%C3%A3o--Comercial_%7C_Patentes_Reservadas-ef4444?style=for-the-badge)](#licen%C3%A7a-e-prote%C3%A7%C3%A3o-de-patente)

**Dinâmica de Anéis e Órbitas de Frobenius (Escada Ortogonal `r=8 × R_D`, MDC no Defeito, Anel Ciclotômico `Φᵣ(X)` paralelo em Web Workers + CUDA PTX), certificador determinístico incondicional em Rust puro [`rust-cyclotomic/`](rust-cyclotomic/) (**APR-CL até 4.096 bits + ECPP até 1.024 bits** nativo e **`dist/cyclotomic.wasm` de `453,1 KB` direto no navegador em múltiplos Web Workers sem `SharedArrayBuffer`**, compilado uma única vez e compartilhado via `postMessage`), interface Web `v8.1` com **Auditor Independente paralelo de Certificados JSON (`ECPP` e `APR-CL`)**, Tour animado em 4 etapas, Laboratório em cascata e SIQS híbrido (`WebGPU WGSL + WebAssembly SIMD`), além do motor nativo GPU CUDA PTX + CPU AVX2 (`SIQS v6`).**

> ### 🌐 [Abrir Demonstração Funcional Online (GitHub Pages)](https://dougpomp.github.io/automato-primo/)
> Explore o **Tour Interativo (`Como Funciona`)**, certifique primos de **31 até 1.024+ bits** via **APR-CL / ECPP / `phi-opt` em Rust WebAssembly** direto no navegador (zero servidor!), audite certificados JSON com **detecção de adulteração de 1 dígito**, gere chaves RSA com **Salt 4B** e ataque chaves públicas de **15 até 2.048 bits (`p+1` suave)** com **WebGPU + Web Workers Wasm SIMD** — sem instalar nada.

### 📸 Galeria da Interface Web `v8.1`

| Laboratório `v8.1` · APR-CL Paralelo, ECPP `331 ms` & Auditor `1.024b` | Tour Interativo · `Como Funciona` (Etapa 3) |
| :---: | :---: |
| ![Laboratório v8.1 — APR-CL paralelo em 12 workers, ECPP 256b em 331 ms e Auditor Independente ECPP 1.024b em 8 workers](artefatos/capturas_interface/automato_v8_wasm_auditor.png) | ![Tour Interativo v8.1 — Dupla Órbita r=8 × R_D e Extrator MDC](artefatos/capturas_interface/automato_tour_v7.png) |

| Laboratório · Fator Oculto via MDC (`1.022.117`) | Laboratório · Primo `M₃₁` em `Φ₈₉` (16 núcleos) |
| :---: | :---: |
| ![Laboratório v8.1 — 48 células zeradas e extração MDC = 1.013](artefatos/capturas_interface/automato_lab_mdc.png) | ![Laboratório v8.1 — M31 certificado em Ciclotômico Φ_89 com 16 Web Workers](artefatos/capturas_interface/automato_orbitas_primo.png) |

| RSA & Shor · `Órbita 1024b` (`53 ms`) + WebGPU |
| :---: |
| ![RSA & Shor v8.1 — Órbita 1024b quebrada em 53 ms com Salt 4B e controle WebGPU](artefatos/capturas_interface/automato_rsa1024_orbita.png) |

### 📑 Apresentações Científicas & Teoria Formal (`16:9` PDF & Web)
- **Apresentação Foco Exclusivo no Autômato Primo (Anéis & Órbitas · `15` Slides):**
  - PDF widescreen: [`Apresentacao_Foco_Automato_Primo.pdf`](Apresentacao_Foco_Automato_Primo.pdf) · [Abrir direto no GitHub Pages](https://dougpomp.github.io/automato-primo/Apresentacao_Foco_Automato_Primo.pdf)
  - Slides HTML/SVG interativos: [Abrir no navegador (`apresentacao-automato.html`)](https://dougpomp.github.io/automato-primo/apresentacao-automato.html) · Código editável em [`artefatos/apresentacao_foco_automato_primo.html`](artefatos/apresentacao_foco_automato_primo.html)
  - Documento matemático formal: [`artefatos/teoria_aneis_orbitas_automato_primo.md`](artefatos/teoria_aneis_orbitas_automato_primo.md)
  - Relatório do motor determinístico `rust-cyclotomic` (`v3 + ECPP`): [`artefatos/relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md) · **15 certificados JSON auditados** em [`rust-cyclotomic/certs/`](rust-cyclotomic/certs/)
- **Apresentação Geral do Ecossistema (`SIQS v6` + `RSA-100` · `14` Slides):**
  - PDF widescreen: [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) · [Abrir direto no GitHub Pages](https://dougpomp.github.io/automato-primo/Apresentacao_Automato_Primo.pdf)
  - Slides HTML/SVG interativos: [Abrir no navegador (`apresentacao.html`)](https://dougpomp.github.io/automato-primo/apresentacao.html) · Código editável em [`artefatos/apresentacao_automato_primo.html`](artefatos/apresentacao_automato_primo.html)
- **O que a arquitetura entrega no núcleo do Autômato Primo:**
  1. **Escada Ortogonal (`r = 8 × R_D`)**: elimina **100%** dos pseudoprimos de Carmichael abaixo de `200.000` (`0 / 82.016` compostos sobreviventes);
  2. **Fatoração pelo Defeito da Órbita (`MDC`)**: extrai fator próprio direto sem divisão extra em **70,0%** (`57.419 / 82.016`) dos compostos ímpares (ex.: `1.022.117 = 1.013 × 1.009` em `0,037 ms`, `663.805.468.801 = 138.264.001 × 4.801` em `0,261 ms`);
  3. **Anel Ciclotômico `Φᵣ(X)` + Cota Combinatória Exata de Lenstra + Pares Recíprocos**: encolhe `r` em até **24×** mantendo a redução de `2×` nas bases (`65.537: 311 → 23`; `M₃₁: 971 → 47`; `M₆₁: 3.733 → 167`);
  4. **Paralelismo Multi-Núcleo + GPU CUDA PTX (`--automato`)**: `M₃₁` provado em 16 *Web Workers* no navegador e **`M₆₁` (61 bits / 19 dígitos)** certificado incondicionalmente em **`1,9853 s`** polimoniais (`2,8704 s` totais) na RTX 3070 (`5,03×` sobre 16T CPU);
  5. **Tour Interativo & Visualizador Geométrico Ao Vivo (`dist/tour.mjs` + `dist/app.mjs`)**: animações contínuas em 4 etapas (`Fita de Pascal → Dobramento r=8 → Dupla Órbita R_D + MDC → Ciclotômico Φᵣ`) e replay sincronizado no Laboratório;
  6. **Pré-Golpe em Órbitas $R_D$ para RSA (Williams $p+1$ + Pollard $p-1$ + MDC no Defeito até 2.048 bits)**: quebra cegamente chaves RSA de **256, 512, 1.024 e 2.048 bits** com fator $p \pm 1$ suave em **milissegundos** — **`6,32 ms` (256b)**, **`15,33 ms` (512b)** e **`53,14 ms` (1024b)** no motor Rust (`MontWide`), e **`5,3 ms` (256b)**, **`41–53 ms` (1024b)** e **`84–205 ms` (2048b)** no navegador (`7` *Web Workers* / Node) — encaminhando chaves fortes aleatórias diretamente ao **SIQS híbrido (`WebGPU + Wasm SIMD`)**.

---

## Licença e Proteção de Patente (Aviso Importante)

Este repositório é **público (*source-available*) exclusivamente para uso pessoal, educacional, acadêmico, pesquisa sem fins lucrativos e demonstração técnica**.

- **Uso Não-Comercial Permitido:** você pode visualizar, baixar, compilar, executar, auditar e testar o software para fins não-comerciais, mantendo intactos os avisos de autoria e cópias de [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md) e [`NOTICE`](NOTICE).
- **Uso Comercial Proibido sem Contrato:** qualquer exploração comercial, SaaS/API, consultoria paga ou incorporação em produto/serviço comercial exige licença escrita prévia do titular.
- **NENHUMA LICENÇA DE PATENTE CONCEDIDA (*NO PATENT LICENSE GRANTED*):** a disponibilização pública do código-fonte e da demonstração online **não concede** licença expressa nem implícita sobre patentes, pedidos de patente ou direitos de propriedade industrial (presentes ou futuros, perante o INPI ou jurisdições estrangeiras) de titularidade de **Douglas Pompermayer**.

Leia os termos completos em [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md) e [`NOTICE`](NOTICE).

---

## Arquitetura em Três Frentes

### 1. Aplicação Web Interativa `v8.1` (`dist/` + `checks/`)
- **Topo único & Tour Interativo (`dist/tour.mjs`)**:
  - Navegação em cápsula flutuante (`Como Funciona` · `Laboratório` · `RSA & Shor`) + badge ao vivo de GPU (`WebGPU` lazy-init / `Execução local`);
  - 4 animações contínuas lentas com auto-play (`9 s`/etapa), controle manual de dobramento (`0% → 100%`) e navegação focada em `Etapa anterior` / `Próxima etapa`.
- **Certificação Determinística Rust WebAssembly Multi-Worker (`dist/cyclotomic.wasm` · `453,1 KB` / `463.949 B` + `dist/cyclotomic_wasm.mjs`)**:
  - O mesmo núcleo *zero-crate* de `rust-cyclotomic/` compilado para **`wasm32-unknown-unknown`** (`opt-level = "s"`, tabela de Hilbert **binária** de `59,4 KB`, sem `wasm-bindgen`, sem `SharedArrayBuffer`, zero servidor) com **`WebAssembly.Module` compilado 1 única vez** e compartilhado entre todos os Workers via `postMessage` (**`1` fetch** vs `22` na `v8.0.0`): **`APR-CL v3`** (certifica `2¹⁰²⁴ − 105` em **`2,6 s` em 12 Web Workers** com barra de progresso ao vivo e `env.now_ms()` real), **`ECPP`** com 420 polinômios de Hilbert, triagem `250.000` em cache `OnceLock` e sem `ec_mul` duplicado (`2²⁵⁶ − 189` em **`331 ms`**, **~3,3×** mais rápido que `1,1 s` da `v8.0.0`) e **`phi-opt`** (`M₃₁` em **`~1,17 s` Node / `1,5 s` browser**);
  - **Auditor Independente de Certificados JSON (`--verify` local paralelo em `ECPP` e `APR-CL`)**: parser JSON estrito (rejeita chaves duplicadas, `PoC4–PoC8` e bases duplicadas em `phi-opt`); valida `prime_1024b_ecpp.json` (`39,6 KB`, 34 passos) em **`258 ms` (8 Web Workers)**, `prime_256b_aprcl.json` (`55` somas) em **`75 ms` (8 Web Workers)** e `M₃₁ phi-opt` em **`138 ms`**; **Simular Adulteração (1 dígito)** rejeitado nos **3 formatos** (`13–18 ms`).
- **Laboratório em Cascata de 4 Camadas (`dist/engine.mjs`, `dist/fast.mjs`, `dist/mapa.mjs`)**:
  - Replay didático sincronizado (`Janela de Pascal 1..48` → `r = 8` → `R_D` → `MR64 / GRH / APR-CL / ECPP / Φᵣ`), toggle **Animação didática** e botão **Pular animação**;
  - 6 cartões de exemplo guiados por fenômeno (`35`, `1.022.117`, `162.401`, `M₃₁` `phi-opt`, `2²⁵⁶ − 189` `ECPP`, `2¹⁰²⁴ − 105` `APR-CL`) + prova polinomial JS **Ciclotômico $\Phi_r$ + Recíprocos (Lenstra)** distribuída em até 16 *Web Workers*.
- **Laboratório RSA & Algoritmo de Shor (`dist/shor.mjs`, `dist/webgpu_sieve.mjs`, `dist/wasm_sieve.mjs`)**:
  - **Barra de fluxo em 5 nós** + **3 cenários organizados**: *A · Quântico Didático (QFT ≤ 10b)*, *B · Órbita `p+1` (256–2.048b)* e *C · Chave Forte (64–1.024b)* com sorteio ao vivo;
  - **Aceleração Híbrida WebGPU (WGSL Compute Shader) + Web Workers Wasm SIMD** na peneira SIQS, com detecção automática de GPU, fallback silencioso para CPU, telemetria em tempo real (`GPU + CPU pol./s`) e guarda segura para módulos acima de `700` bits;
  - **Empacotamento RSA multi-byte com *salt* aleatório 4B** (`[0x01 | salt | UTF-8]`) eliminando vazamento 1:1 ECB e transparência epistêmica separando fraquezas `p±1` suaves de semiprimos fortes aleatórios;
  - Suíte matemática automatizada com **28.371 asserções JS + suíte Wasm completa** (`checks/math.mjs`: `25.815`, `checks/fast.mjs`: `2.521`, `checks/shor.mjs`: `35`, `checks/cyclotomic.mjs`: roundtrips `31b–1.024b`, auditoria e rejeição de adulteração).

### 2. Certificador Determinístico Ciclotômico & ECPP em Rust Puro (`rust-cyclotomic/` · `v3 + ECPP`)
Implementação *zero-crate* (`100% std`, sem dependências externas) dedicada exclusivamente à **prova determinística incondicional de primalidade** (sem dependência da Hipótese de Riemann Generalizada — GRH) e à geração de certificados auditáveis:
- **Camada 0 (`src/orbits.rs`):** escada ortogonal `r = 8` (base `2 + √2` em $\mathbb{Z}_N[\sqrt{2}]$) + $R_D$ (Selfridge) + extração MDC no defeito (`0,018–0,058 ms` em compostos e Carmichael `561`, `162.401`, `172.947.529`; silenciosa em primos reais de `31` até `2.048` bits);
- **Pilar A (`src/aks_cyclotomic.rs`):** `aks`, `phi-lenstra` e `phi-opt` com primo irrestrito $r \le 4.099$, pares recíprocos e **cota combinatória assimétrica** explorando $p < \sqrt{N}$ ($2^{31}-1$ em **`510,2 ms`**, **17,2×** mais rápido que AKS clássico `8,80 s`; $2^{64}-59$ incondicional em **`55,37 s`**);
- **Pilar B (`src/aprcl.rs`):** **APR-CL v3** por Somas de Jacobi em $\mathbb{Z}_N[\zeta_{p^k}]$ até **4.096 bits (1.234 dígitos decimais)** com arena `CycScratch` *zero-alloc*, Karatsuba em dois níveis, *Lazy Montgomery*, janela deslizante 5-bit, escalonamento LPT, Passo 5 paralelo com `BarrettCtx` (**1,72×–3,79×** mais rápido que `MontCtx + from_mont_into`) + CRT e telemetria por fase;
- **Pilar C (`src/ecpp.rs` + `src/hilbert_table.rs` + `src/cert.rs`):** **ECPP** (Atkin–Morain / Goldwasser–Kilian) com **420 polinômios de classe de Hilbert em tabela binária compacta** (`59.376 B`, $h(D) \in \{1..8\}$, erro máximo $8,98 \times 10^{-215}$), triagem `u64` até **`250.000`** com cache `OnceLock`, pré-filtro Pollard `p-1` (`B1 = 1.500`), Pollard rho adaptativo (`12.000` iterações para `bits ≥ 768`), twists ampliados e parser JSON estrito sem ambiguidade de profundidade;
- **Validação:** **`13/13` testes lib + `17/17` testes bin Rust aprovados** (zero warnings, incluindo `PoC4–PoC8` e bases duplicadas em `phi-opt`) e **15 certificados JSON** auditados em [`rust-cyclotomic/certs/`](rust-cyclotomic/certs/). Veja [`rust-cyclotomic/README.md`](rust-cyclotomic/README.md) e [`artefatos/relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md).

### 3. Motor Nativo Rust + CUDA PTX (`rust-siqs/` · `SIQS v6`)
Implementação *zero-crate* (`100% std` do Rust, carregando `nvcuda.dll` dinamicamente sem precisar instalar o CUDA Toolkit):
- **Pool Persistente em L2 (80 CTAs · 2 CTAs/SM nos `100 KB` de SRAM Ampere)** com *work-stealing* atômico;
- **Crivo Cooperativo em *Warp* (`WARP_SMALL_LOOP`)**: todas as 32 *lanes* dividem cada primo pequeno (`p < 4.096`), reduzindo em 32× o gargalo serial em barreira;
- ***Bucket Sieving* em L2/SRAM (`BKT_SCATTER` + `BKT_DRAIN`)**: espalhamento e drenagem coalescida em até 16 baldes de `32 KB` para `p ≥ 8.192`;
- **`|g(x)|` exato em 256 bits (`DIV_OUT_256`) + Fermat-128 Montgomery até 95 bits**, elevando o teto do motor para **365+ bits (porte `RSA-110` / 110 dígitos)**;
- **Aritmética `Mont64`/`Mont128` sem `__udivti3` + *Micro-ECM* Projetivo de Suyama** (`xDBL`/`xADD`, $B_1 \in \{360, 1100\}$, 2º estágio profundo `deep_2lp`) + poda *2-core* + fusão *Clique* `2/3-way` + ***Block Lanczos* de 64 bits sobre $\mathbb{F}_2$**.

---

## Certificação Determinística Incondicional (`rust-cyclotomic/` · 16 Threads)

| Primo | APR-CL v3 Prova | APR-CL Verify | **ECPP Prova** | ECPP Cert | **ECPP Verify** | Ganho Verify |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| $2^{31}-1$ (31b) | **`1,13 ms`** | `14,62 ms` | — | — | — | — |
| $2^{64}-59$ (64b) | **`2,44 ms`** | — | — | — | — | — |
| $2^{128}-159$ (128b) | `3,52 ms` | `7,34 ms` | `22,59 ms` | **`0,61 KB`** | **`2,79 ms`** | **2,63×** |
| $2^{256}-189$ (256b) | `8,34 ms` | `10,89 ms` | `91,10 ms` | **`2,64 KB`** | **`4,79 ms`** | **2,27×** |
| $2^{512}-569$ (512b) | `46,74 ms` | `62,61 ms` | `559,34 ms` | **`9,29 KB`** | **`9,72 ms`** | **6,44×** |
| $2^{1024}-105$ (1.024b) | `624,48 ms` | `871,84 ms` | `11,49 s` | **`39,61 KB`** | **`44,27 ms`** | **19,7×** |
| $2^{2048}-1557$ (2.048b) | **`9,22 s`** | `10,93 s` | *(>120 s c/ h ≤ 8)* | — | — | — |
| $2^{3072}-47$ (3.072b) | **`38,82 s`** | `42,80 s` | — | — | — | — |
| $2^{4096}-2549$ (4.096b · 1.234 díg.) | **`132,29 s`** | `126,95 s` | — | — | — | — |

*(Telemetria APR-CL v3 em `4.096 bits`: `jacobi = 113,55 s` [86%] e `step5 = 18,55 s` [14%]. Detalhes completos e microbenchmarks em [`artefatos/relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md) e [`rust-cyclotomic/README.md`](rust-cyclotomic/README.md).)*

---

## Evolução Empírica Medida (Core i7-11800H 16T + RTX 3070 Laptop GPU)

| Chave / Desafio | `v1` (Rust CPU) | `v3` (GPU Triplo) | `v5` (Gray 16× + Clique) | **`v6` (Bucket-SRAM + Micro-ECM)** | Ganho Total |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **RSA-212 bits** *(64 dígitos)* | — | — | `1,070 s` (`143k pol./s`) | **`0,550 s`** (`212.716 pol./s` pico) | **1,95× vs `v5`** |
| **RSA-256** (`33062547...`) | `44,469 s` | `17,292 s` | `8,126 s` (`230.880 pol./s`) | **`4,717 s`** (**`440.145 pol./s`** pico · Lanczos `0,307 s`) | **9,43× mais rápido** |
| **RSA-300 / 91d** (`16609268...`) | — | `513,698 s` (`8m 33s`) | `259,356 s` (`4m 19s`) | **`160,137 s` (`2m 40s`)** (**`139.077 pol./s`**) | **3,21× vs `v3`** |
| **RSA-100 (`330` bits · 1991)** | — | — | **`3.491,07 s` (`58m 11s`)** | *(suportado; estimado ~25–30 min na `v6`)* | **100 dígitos quebrados** |
| **RSA-110 / `365` bits** *(110 dígitos)* | *(overflow 192b)* | *(overflow 192b)* | *(overflow 192b)* | **Ativo em 256b (`~93.256 pol./s`, 8 baldes)** | **Novo teto `370+` bits** |

> **Fatores históricos do RSA-100 recuperados na validação local (`v5`, `k = 1`, `41.399 × 41.310` pós-Clique, Block Lanczos em `9,654 s`):**
> - `p = 37975227936943673922808872755445627854565536638199`
> - `q = 40094690950920881030683735292761468389214899724061`

Detalhes técnicos completos em [`artefatos/relatorio_evolucao_siqs_v1_a_v6.md`](artefatos/relatorio_evolucao_siqs_v1_a_v6.md) e [`rust-siqs/README.md`](rust-siqs/README.md).

---

## Como Baixar e Executar Localmente

### Opção 1 — Binários Prontinhos, Apresentações & Checksums (Release `v8.1.0`)
Baixe `automato-primo-cyclotomic.exe` (Windows x64 *zero-crate*, `972.919 B` — `APR-CL v3` até 4.096b, `ECPP` com 420 polinômios de Hilbert binários até 1.024b e auditoria `--verify`), `automato-primo-siqs.exe` (Windows x64 + CUDA via `nvcuda.dll` + AVX2 com checagem CPUID em runtime, `874.949 B`), `Apresentacao_Foco_Automato_Primo.pdf`, `Apresentacao_Automato_Primo.pdf` e `SHA256SUMS.txt` na página de [**Releases (`v8.1.0`)**](https://github.com/DougPomp/automato-primo/releases/tag/v8.1.0).

```powershell
# Certificar primalidade determinística ou extrair fator em anéis (--automato) em GPU/CPU:
.\automato-primo-siqs.exe --automato 1022117
.\automato-primo-siqs.exe --automato 2305843009213693951   # M61 em Φ_167 (1,54–1,99s polinomial na RTX 3070!)

# Quebrar chaves RSA 256 / 512 / 1024 bits com p+1 suave via Órbita R_D (6–53 ms!):
.\automato-primo-siqs.exe --weak-bits 256
.\automato-primo-siqs.exe --weak-bits 512
.\automato-primo-siqs.exe --weak-bits 1024

# Quebrar chave forte de 256 bits via SIQS v6 em ~4,0–4,7 s (com GPU NVIDIA + AVX2):
.\automato-primo-siqs.exe 33062547644864169590385224505125030289665104742973447792110351610646928608549

# Sortear e quebrar uma chave RSA de 256 ou 300 bits (use --cpu se não tiver GPU NVIDIA):
.\automato-primo-siqs.exe --bits 256
.\automato-primo-siqs.exe --bits 300
```

### Opção 2 — Compilar o Motor Rust e Rodar a Demo Web `v8.1` Localmente
```powershell
git clone https://github.com/DougPomp/automato-primo.git
cd automato-primo

# Rodar todas as suítes matemáticas + verificação Rust Wasm (requer Node.js):
node checks/cyclotomic.mjs
node checks/math.mjs
node checks/fast.mjs
node checks/shor.mjs

# Iniciar servidor HTTP local em http://localhost:4173 (necessário para WebGPU e Web Workers):
node serve.mjs

# Compilar o motor nativo SIQS v6 (requer Rust toolchain; zero crates externas):
cd rust-siqs
cargo build --release

# Compilar e testar o certificador determinístico ciclotômico & ECPP (13 lib + 17 bin, zero crates):
cd ..\rust-cyclotomic
cargo test --release
cargo build --release
.\target\release\automato-primo-cyclotomic.exe --verify certs\prime_1024b_ecpp.json
```

---

## Estrutura do Repositório

- [`Apresentacao_Foco_Automato_Primo.pdf`](Apresentacao_Foco_Automato_Primo.pdf) — Apresentação científica focada no **Autômato Primo: Anéis & Órbitas** (`15` páginas `16:9` com capturas `v7.0`/`v8.1`, GPU/Workers e `rust-cyclotomic` APR-CL 4.096b + ECPP 1.024b em Wasm multi-worker).
- [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) — Apresentação científica geral do ecossistema (`14` páginas `16:9`, Pascal + Kronecker + SIQS `v6` + RSA-100 + WebGPU + `rust-cyclotomic` Wasm `v8.1`).
- [`dist/`](dist/) — Aplicação Web estática `v8.1` servida no GitHub Pages:
  - `index.html`, `style.css`, `app.mjs`, `worker.mjs` — interface em 3 abas, cascata animada em 4 camadas, Auditor de Certificados JSON (`ECPP` + `APR-CL` paralelos) e pool reutilizável com `WebAssembly.Module` compartilhado;
  - `cyclotomic.wasm` (`453,1 KB` / `463.949 B`, `opt-level = "s"` + `hilbert_table` binária) + `cyclotomic_wasm.mjs` + `certs/` — motor determinístico `rust-cyclotomic` em WebAssembly multi-worker sem `SharedArrayBuffer` (`11` exports: `APR-CL`, `ECPP`, `phi-opt`, `--verify` paralelo) e 5 certificados de demonstração;
  - `tour.mjs` — Tour Interativo (`Como Funciona`) com 4 animações contínuas lentas;
  - `webgpu_sieve.mjs` — *compute shader* WGSL para peneira SIQS híbrida na GPU;
  - `wasm_sieve.mjs`, `shor.mjs`, `engine.mjs`, `fast.mjs`, `mapa.mjs` — núcleos exatos em `BigInt` e WebAssembly SIMD.
- [`checks/`](checks/) — Suíte automatizada de verificação matemática (`cyclotomic.mjs`, `math.mjs`, `fast.mjs`, `shor.mjs` — `28.371` asserções JS + testes Wasm `31b–1.024b`).
- [`rust-cyclotomic/`](rust-cyclotomic/) — Certificador determinístico *zero-crate* em Rust puro (`APR-CL v3` até **4.096 bits** + `ECPP` com 420 polinômios de Hilbert binários até **1.024 bits**, `13/13` testes lib + `17/17` bin e **15 certificados JSON** em [`rust-cyclotomic/certs/`](rust-cyclotomic/certs/)).
- [`rust-siqs/`](rust-siqs/) — Motor nativo *zero-crate* com módulo `--automato` (`automato_cyclotomic_u64` PTX) + SIQS `v6` em Rust + PTX (`src/main.rs`, `src/cuda_sieve.rs`).
- [`artefatos/`](artefatos/) — Teoria formal ([`teoria_aneis_orbitas_automato_primo.md`](artefatos/teoria_aneis_orbitas_automato_primo.md)), relatório ciclotômico ([`relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md)), slides editáveis ([`apresentacao_foco_automato_primo.html`](artefatos/apresentacao_foco_automato_primo.html) e [`apresentacao_automato_primo.html`](artefatos/apresentacao_automato_primo.html)), relatórios técnicos, capturas `v7.0`/`v8.0` ([`artefatos/capturas_interface/`](artefatos/capturas_interface/)) e scripts comparativos de benchmark.
- [`.github/workflows/`](.github/workflows/) — CI automático (`ci.yml`: Rust `cargo test --release` + `wasm32` + `rust-siqs` + Node 24 `checks/*.mjs`) e deploy endurecido no GitHub Pages (`pages.yml`, actions pinadas por SHA).
- [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md), [`NOTICE`](NOTICE) — Termos de licenciamento não-comercial e reserva integral de patentes.
