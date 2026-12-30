# Autômato Primo

[![Demo Online](https://img.shields.io/badge/Demo_Online-GitHub_Pages-84cc16?style=for-the-badge)](https://dougpomp.github.io/automato-primo/)
[![Web UI v9.0](https://img.shields.io/badge/Web_UI-v9.0_Rust_Wasm_%2B_WebGPU-10b981?style=for-the-badge)](https://dougpomp.github.io/automato-primo/)
[![Slides Foco Autômato Primo](https://img.shields.io/badge/Slides_Aut%C3%B4mato_Primo-15_P%C3%A1ginas_PDF-22c55e?style=for-the-badge)](Apresentacao_Foco_Automato_Primo.pdf)
[![Apresentação Geral](https://img.shields.io/badge/Slides_Gerais-14_P%C3%A1ginas_PDF-0ea5e9?style=for-the-badge)](Apresentacao_Automato_Primo.pdf)
[![Certificador Ciclotômico](https://img.shields.io/badge/ECPP_2048b_%2B_APR--CL_8192b_%2B_M44497-Rust_Zero--Crate-06b6d4?style=for-the-badge)](#2-certificador-determinístico-ciclotômico--ecpp-em-rust-puro-rust-cyclotomic--v90)
[![Motor Nativo](https://img.shields.io/badge/SIQS_v6_%2B_--automato-Rust_%2B_CUDA_PTX-f59e0b?style=for-the-badge)](#3-motor-nativo-rust--cuda-ptx-rust-siqs--siqs-v6)
[![Release v9.0.1](https://img.shields.io/badge/Release_Bin%C3%A1rio-v9.0.1-3b82f6?style=for-the-badge)](https://github.com/DougPomp/automato-primo/releases/tag/v9.0.1)
[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.25724652.svg)](https://doi.org/10.5281/zenodo.25724652)
[![ORCID](https://img.shields.io/badge/ORCID-0009--0005--0398--3895-A6CE39?style=for-the-badge&logo=orcid&logoColor=white)](https://orcid.org/0009-0005-0398-3895)
[![Licença](https://img.shields.io/badge/Licen%C3%A7a-N%C3%A3o--Comercial_%7C_Patentes_Reservadas-ef4444?style=for-the-badge)](#licen%C3%A7a-e-prote%C3%A7%C3%A3o-de-patente)

<p align="center">
  <img src="artefatos/automato_primo_capa.png" alt="Autômato Primo — Triângulo fractal de Pascal/Sierpiński, mandala ciclotômica ζ₄₈, curvas elípticas CM, anel octogonal r = 8, órbitas ortogonais R_D e defeito de fase âmbar" width="100%" />
</p>

**Dinâmica de Anéis e Órbitas de Frobenius (Escada Ortogonal `r=8 × R_D`, MDC no Defeito, Anel Ciclotômico `Φᵣ(X)` paralelo em Web Workers + CUDA PTX), certificador determinístico incondicional em Rust puro [`rust-cyclotomic/`](rust-cyclotomic/) (**ECPP até 2.048 bits com 1.638 discriminantes Hilbert+Weber**, **APR-CL com `T_TABLE` até 8.278 bits**, **Toom-3 + Goldilocks NTT** e **Formas Especiais até `M₄₄₄₉₇` / `13.395` dígitos**, compilado em **`dist/cyclotomic.wasm` de `796,7 KB` / `18` exports sem `SharedArrayBuffer`**), interface Web `v9.0` com **parser seguro de expressões**, **Auditor Independente paralelo nos 4 schemas (`ecpp`, `aprcl`, `phi-opt`, `special`)**, **`8` certificados bundled**, Tour animado em 4 etapas e SIQS híbrido (`WebGPU WGSL + WebAssembly SIMD`), além do motor nativo GPU CUDA PTX + CPU AVX2 (`SIQS v6`).**

> ### 🌐 [Abrir Demonstração Funcional Online (GitHub Pages)](https://dougpomp.github.io/automato-primo/)
> Explore o **Tour Interativo (`Como Funciona`)**, digite expressões matemáticas seguras (ex.: `2^19937-1`, `2^2048-1557`, sem `eval`), certifique primos de **31 até 44.497 bits** via **APR-CL / ECPP multi-worker / `phi-opt` / Formas Especiais em Rust WebAssembly** direto no navegador (zero servidor!), audite os **8 certificados JSON** (`ECPP 2.048b`, `APR-CL 2.048b`, `M₁₉₉₃₇`…) com **detecção de adulteração nos 4 schemas**, gere chaves RSA com **Salt 4B** e ataque chaves públicas de **15 até 2.048 bits (`p+1` suave)** com **WebGPU + Web Workers Wasm SIMD** — sem instalar nada.

### 📸 Galeria da Interface Web `v9.0`

| Laboratório `v9.0` · APR-CL Paralelo, ECPP `1.638` Disc. & Auditor | Tour Interativo · `Como Funciona` (Etapa 3) |
| :---: | :---: |
| ![Laboratório v9.0 — APR-CL paralelo, ECPP multi-worker e Auditor Independente de Certificados JSON](artefatos/capturas_interface/automato_v8_wasm_auditor.png) | ![Tour Interativo v9.0 — Dupla Órbita r=8 × R_D e Extrator MDC](artefatos/capturas_interface/automato_tour_v7.png) |

| Laboratório · Fator Oculto via MDC (`1.022.117`) | Laboratório · Primo `M₃₁` em `Φ₈₉` (16 núcleos) |
| :---: | :---: |
| ![Laboratório v9.0 — 48 células zeradas e extração MDC = 1.013](artefatos/capturas_interface/automato_lab_mdc.png) | ![Laboratório v9.0 — M31 certificado em Ciclotômico Φ_89 com 16 Web Workers](artefatos/capturas_interface/automato_orbitas_primo.png) |

| RSA & Shor · `Órbita 1024b` (`53 ms`) + WebGPU |
| :---: |
| ![RSA & Shor v9.0 — Órbita 1024b quebrada em 53 ms com Salt 4B e controle WebGPU](artefatos/capturas_interface/automato_rsa1024_orbita.png) |

### 📑 Apresentações Científicas & Teoria Formal (`16:9` PDF & Web)
- **Apresentação Foco Exclusivo no Autômato Primo (Anéis & Órbitas · `15` Slides):**
  - PDF widescreen: [`Apresentacao_Foco_Automato_Primo.pdf`](Apresentacao_Foco_Automato_Primo.pdf) · [Abrir direto no GitHub Pages](https://dougpomp.github.io/automato-primo/Apresentacao_Foco_Automato_Primo.pdf)
  - Slides HTML/SVG interativos: [Abrir no navegador (`apresentacao-automato.html`)](https://dougpomp.github.io/automato-primo/apresentacao-automato.html) · Código editável em [`artefatos/apresentacao_foco_automato_primo.html`](artefatos/apresentacao_foco_automato_primo.html)
  - Documento matemático formal: [`artefatos/teoria_aneis_orbitas_automato_primo.md`](artefatos/teoria_aneis_orbitas_automato_primo.md)
  - Relatório do motor determinístico `rust-cyclotomic` (`v9.0`): [`artefatos/relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md) · **15 certificados JSON** em [`rust-cyclotomic/certs/`](rust-cyclotomic/certs/) e **8 certificados bundled** em [`dist/certs/`](dist/certs/)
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

## Scientific Documentation & Publications

Todos os documentos abaixo estão classificados com rigor segundo seu estágio real de publicação (**nenhum** item desta lista é apresentado como *Peer-reviewed Article*).

| Documento | Caminho | Status | Descrição |
| :--- | :--- | :--- | :--- |
| **Autômato Primo `v9.0.1`** | [Zenodo `10.5281/zenodo.25724652`](https://doi.org/10.5281/zenodo.25724652) | **Software Release** | Depósito persistente da versão `v9.0.1` (Concept DOI `10.5281/zenodo.25724651`). **Nota:** DOI identifica arquivamento, **não** revisão por pares. |
| **Manuscrito Modular (EN)** | [`paper/en/Automato_Primo_EN.pdf`](paper/en/Automato_Primo_EN.pdf) · [`paper/en/Automato_Primo_EN.tex`](paper/en/Automato_Primo_EN.tex) · [`paper/main.tex`](paper/main.tex) | **Scientific Manuscript / Preprint** | Versão em inglês (`amsart` + `amsplain`, MSC 2020, 9 seções, TikZ em escala de cinza, **25 refs**: 23 Crossref + 1 Zenodo + 1 Proth 1878). |
| **Manuscrito Modular (PT-BR)** | [`paper/pt-BR/Automato_Primo_PT.pdf`](paper/pt-BR/Automato_Primo_PT.pdf) · [`paper/pt-BR/Automato_Primo_PT.tex`](paper/pt-BR/Automato_Primo_PT.tex) | **Scientific Manuscript / Preprint** | Versão equivalente 1:1 em português (`amsart` + `amsplain`, mesmas seções, tabelas, figuras e ressalvas). |
| **Build Unificado (`main.tex`)** | [`paper/build/Automato_Primo_Manuscrito.pdf`](paper/build/Automato_Primo_Manuscrito.pdf) | **Preprint** | Saída de compilação de `paper/main.tex` (Tectonic 0.17.0). |
| **Pacote Acadêmico (Overleaf)** | [`Automato_Primo_Academic_Package.zip`](Automato_Primo_Academic_Package.zip) | **Scientific Manuscript** | Pacote autocontido (fontes LaTeX, figuras, tabelas, PDFs, suplementares e `CHECKLIST_SUBMISSAO.md`). |
| **Adequação Editorial BSPM** | [`submission/BSPM/`](submission/BSPM/) · [`12_Submission_Checklist.md`](submission/BSPM/12_Submission_Checklist.md) · [`14_BSPM_Guidelines.md`](submission/BSPM/14_BSPM_Guidelines.md) | **Editorial Adaptation (Author Review — Not Submitted)** | Pacote duplo-cego (`amsart` + `amsplain`, abstract 132 palavras), folha de rosto, cartas (não assinadas), log de IA (Gemini + ChatGPT), análises internas e ZIPs *clean-room* (não submetido). |
| **Instruções de Compilação** | [`paper/README.md`](paper/README.md) · [`paper/Makefile`](paper/Makefile) | **Technical Report** | Como compilar localmente via `tectonic`, `latexmk`, `pdflatex+bibtex` ou importar no Overleaf. |
| **Revisão Acadêmica & Pendências** | [`REVISAO_ACADEMICA.md`](REVISAO_ACADEMICA.md) · [`paper/supplementary/`](paper/supplementary/) | **Technical Report** | Auditoria do repo, pendências matemáticas, verificação BibTeX (`25` entradas), requisitos AMS MCOM (`AMS_MCOM_REQUIREMENTS.md`), comparação de 8 revistas e checklist de submissão. |
| **Teoria Formal de Anéis & Órbitas** | [`artefatos/teoria_aneis_orbitas_automato_primo.md`](artefatos/teoria_aneis_orbitas_automato_primo.md) | **Technical Report** | Notas matemáticas consolidadas do sistema (`r = 8`, `R_D`, `Φᵣ`, `v9.0`). |
| **Relatório Ciclotômico & ECPP** | [`artefatos/relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md) | **Technical Report** | Engenharia e benchmarks de `rust-cyclotomic/` (`v3` → `v9.0`). |
| **Relatório SIQS `v1`→`v6`** | [`artefatos/relatorio_evolucao_siqs_v1_a_v6.md`](artefatos/relatorio_evolucao_siqs_v1_a_v6.md) | **Technical Report** | Histórico de fatoração `SIQS v6` e validação `RSA-100` (fora do escopo do manuscrito de primalidade). |
| **Análise Histórica `v2`** | [`artefatos/analise_automato_primo_v2.md`](artefatos/analise_automato_primo_v2.md) | **Technical Report** | Auditoria matemática original da versão `v2` (referência histórica). |
| **Apresentações `16:9` (PDF)** | [`Apresentacao_Foco_Automato_Primo.pdf`](Apresentacao_Foco_Automato_Primo.pdf) · [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) | **Technical Report** | Slides de divulgação (`15` e `14` págs; versões originais preservadas). |
| **Mídia Didática Web** | [`dist/media/`](dist/media/) (`deep-dive-automato-primo.m4a`, `video-automato-primo.mp4`, `infografico-wasm.webp`, `Triagem_Algebrica_Automato_Primo.pdf`) | **Educational Media (Non-Peer-Reviewed)** | Vídeo explicativo do Autômato Primo (`11m31s`, `720p`) + áudio *Deep Dive* (`19m11s`), infográfico Wasm (`v9.0.1`) e slides PDF revisados (NotebookLM; Slides 6 e 11 alinhados à Proposição 5.4 de `paper/`). **Separado do manuscrito formal.** |
| **Histórico & Citação** | [`CHANGELOG.md`](CHANGELOG.md) · [`CITATION.cff`](CITATION.cff) · [`.zenodo.json`](.zenodo.json) | **Software Release** | Linha do tempo real de versões e metadados de citação CFF 1.2.0 / Zenodo. |

- **Autor:** Douglas Pompermayer (*Pesquisador Independente*) · **ORCID:** [`0009-0005-0398-3895`](https://orcid.org/0009-0005-0398-3895)
- **Compilação rápida do manuscrito:** consulte [`paper/README.md`](paper/README.md) (`tectonic`, `latexmk` ou importação direta de [`Automato_Primo_Academic_Package.zip`](Automato_Primo_Academic_Package.zip) no Overleaf).

---

## Licença e Proteção de Patente (Aviso Importante)

Este repositório é **público (*source-available*) exclusivamente para uso pessoal, educacional, acadêmico, pesquisa sem fins lucrativos e demonstração técnica**.

- **Uso Não-Comercial Permitido:** você pode visualizar, baixar, compilar, executar, auditar e testar o software para fins não-comerciais, mantendo intactos os avisos de autoria e cópias de [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md) e [`NOTICE`](NOTICE).
- **Uso Comercial Proibido sem Contrato:** qualquer exploração comercial, SaaS/API, consultoria paga ou incorporação em produto/serviço comercial exige licença escrita prévia do titular.
- **NENHUMA LICENÇA DE PATENTE CONCEDIDA (*NO PATENT LICENSE GRANTED*):** a disponibilização pública do código-fonte e da demonstração online **não concede** licença expressa nem implícita sobre patentes, pedidos de patente ou direitos de propriedade industrial (presentes ou futuros, perante o INPI ou jurisdições estrangeiras) de titularidade de **Douglas Pompermayer**.

Leia os termos completos em [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md) e [`NOTICE`](NOTICE).

---

## Arquitetura em Três Frentes

### 1. Aplicação Web Interativa `v9.0` (`dist/` + `checks/`)
- **Topo único & Tour Interativo (`dist/tour.mjs`)**:
  - Navegação em cápsula flutuante (`Como Funciona` · `Laboratório` · `RSA & Shor`) + badge ao vivo de GPU (`WebGPU` lazy-init / `Execução local`);
  - 4 animações contínuas lentas com auto-play (`9 s`/etapa), controle manual de dobramento (`0% → 100%`) e navegação focada em `Etapa anterior` / `Próxima etapa`.
- **Certificação Determinística Rust WebAssembly Multi-Worker (`dist/cyclotomic.wasm` · `796,7 KiB` / `815.845 B` raw | `445,3 KiB` gzip-9 local · `18` exports)**:
  - O mesmo núcleo *zero-crate* de `rust-cyclotomic/` compilado para **`wasm32-unknown-unknown`** (sem `wasm-bindgen`, sem `SharedArrayBuffer`, zero servidor) com **`WebAssembly.Module` compilado 1 única vez** e compartilhado entre todos os Workers via `postMessage` (**`1` fetch**): **APR-CL** (com **Passo 5 paralelo fatiado** em `wasm_aprcl_step5_chunk`), **ECPP multi-Worker** (`wasm_ecpp_preflight` → `search_chunk` → `build_step` → `finalize` sobre **`1.638` discriminantes Hilbert+Weber** + ECM Estágio 1), **`phi-opt`** e **Formas Especiais (`Mersenne`, `Proth`, `Pépin`, `LLR`)** — certificando **`M₁₉₉₃₇` (`6.002` dígitos)** em **`2,27 s`** direto no navegador!
  - **Parser seguro de expressões (`parseMathExpr`, zero `eval`/`Function`, teto `131.072b`)**, prévia dinâmica `#expr-preview` e tooltips `.num-tip` em `#result-n`/`#map-n`/`#orbit-summary`;
  - **Auditor Independente de Certificados JSON (`8` certs em `dist/certs/`, paralelo em `ECPP` e `APR-CL` incluindo Passo 5)**: valida `prime_2048b_ecpp.json` (`141,0 KB`, 71 passos, `5,88 s` 1t Wasm), `prime_2048b_aprcl.json` (`40,4 KB`, 399 somas + Passo 5 paralelo), `prime_19937b_mersenne.json` (`6,1 KB`, `2,55 s` Wasm), e **Simular Adulteração (1 dígito)** rejeitado nos **4/4 schemas** (`ecpp`, `aprcl`, `phi-opt`, `special`).
- **Laboratório em Cascata de 4 Camadas (`dist/engine.mjs`, `dist/fast.mjs`, `dist/mapa.mjs`)**:
  - Replay didático sincronizado (`Janela de Pascal 1..48` → `r = 8` → `R_D` → `MR64 / GRH / APR-CL / ECPP / Φᵣ`), toggle **Animação didática** e botão **Pular animação**;
  - 6 cartões de exemplo guiados por fenômeno (`35`, `1.022.117`, `162.401`, `M₃₁` `phi-opt`, `2²⁵⁶ − 189` `ECPP`, `2¹⁰²⁴ − 105` `APR-CL`) + prova polinomial JS **Ciclotômico $\Phi_r$ + Recíprocos (Lenstra)** distribuída em até 16 *Web Workers*.
- **Laboratório RSA & Algoritmo de Shor (`dist/shor.mjs`, `dist/webgpu_sieve.mjs`, `dist/wasm_sieve.mjs`)**:
  - **Barra de fluxo em 5 nós** + **3 cenários organizados**: *A · Quântico Didático (QFT ≤ 10b)*, *B · Órbita `p+1` (256–2.048b)* e *C · Chave Forte (64–1.024b)* com sorteio ao vivo;
  - **Aceleração Híbrida WebGPU (WGSL Compute Shader) + Web Workers Wasm SIMD** na peneira SIQS, com detecção automática de GPU, fallback silencioso para CPU, telemetria em tempo real (`GPU + CPU pol./s`) e guarda segura para módulos acima de `700` bits;
  - **Empacotamento RSA multi-byte com *salt* aleatório 4B** (`[0x01 | salt | UTF-8]`) eliminando vazamento 1:1 ECB e transparência epistêmica separando fraquezas `p±1` suaves de semiprimos fortes aleatórios;
  - Suíte matemática automatizada com **28.371 asserções JS + suíte Wasm completa** (`checks/math.mjs`: `25.815`, `checks/fast.mjs`: `2.521`, `checks/shor.mjs`: `35`, `checks/cyclotomic.mjs`: roundtrips `31b–1.024b`, auditoria e rejeição de adulteração).

### 2. Certificador Determinístico Ciclotômico & ECPP em Rust Puro (`rust-cyclotomic/` · `v9.0`)
Implementação *zero-crate* (`100% std`, sem dependências externas) dedicada exclusivamente à **prova determinística incondicional de primalidade** (sem dependência da Hipótese de Riemann Generalizada — GRH) e à geração de certificados auditáveis:
- **BigInt (`src/bigint.rs`):** stack fast-path `MontCtx` até `k ≤ 128` (**`8.192b`**), `BarrettCtx` até `k ≤ 96` (`e_odd` até `6.144b`), **Toom-Cook 3-way** (`TOOM3_THRESHOLD = 48`) e **Goldilocks NTT exato** de 1 primo (`P = 2^64 - 2^32 + 1`, `g = 7`, `NTT_THRESHOLD = 384`, `2,3×` mais rápido em `k = 512`);
- **Camada 0 (`src/orbits.rs`):** escada ortogonal `r = 8` (base `2 + √2` em $\mathbb{Z}_N[\sqrt{2}]$) + $R_D$ (Selfridge) + extração MDC no defeito (silenciosa em primos reais até **`4.096 bits`**; `433 ms` em `2^4096-2549`);
- **Pilar A (`src/aks_cyclotomic.rs`):** `aks`, `phi-lenstra` e `phi-opt` com primo irrestrito $r \le 4.099$, pares recíprocos e **cota combinatória assimétrica** explorando $p < \sqrt{N}$ ($2^{31}-1$ em **`510,2 ms`**, **17,2×** mais rápido que AKS clássico `8,80 s`; $2^{64}-59$ incondicional em **`55,37 s`**);
- **Pilar B (`src/aprcl.rs`):** **APR-CL** por Somas de Jacobi com **`T_TABLE` expandida até `t = 245.044.800`** (`e(t) = 4.139b`, **`e(t)² = 8.278 bits > 8.192b`**, `max_deg = 32`), arena `CycScratch` *zero-alloc*, Karatsuba em dois níveis, *Lazy Montgomery*, janela deslizante 5-bit e **Passo 5 fatiável/paralelo** (`wasm_aprcl_step5_chunk` / `wasm_verify_aprcl_step5_chunk`);
- **Pilar C (`src/ecpp.rs` + `src/hilbert_table.rs` + `src/weber_table.rs` + `src/cert.rs`):** **ECPP** com **`1.638` discriminantes verificados** (`420` Hilbert binários `59,4 KB` + **`1.218` Weber** em ZigZag+LEB128 **`212,5 KB`**, `1.067 F` + `151 F3`, `1.449/1.449` validados por curva elíptica real), `EcScratch` zero-alloc, aritmética polinomial em `MontCtx`, **ECM Estágio 1** (Montgomery XZ-only, Suyama), `max_depth = 512` e **parser JSON estrito**; certifica **`2²⁰⁴⁸ − 1557` em `197,8 s` (`141,0 KB` JSON, `--verify` em `223,6 ms` nativo)**;
- **Pilar D (`src/special.rs`):** **Formas Especiais** — **Mersenne (Lucas–Lehmer)**, **Proth**, **Pépin (Fermat)** e **Rödseth LLR** com certificados JSON `method: "special"` auditáveis (**`M₁₉₉₃₇` em `1,25 s` nativo / `2,27 s` Wasm** e **`M₄₄₄₉₇` (`13.395` dígitos) em `36,56 s` nativo**);
- **Validação:** **`23/23` testes lib + `27/27` testes bin Rust aprovados** (`0` warnings em `rust-cyclotomic` e `rust-siqs`), **15 certificados JSON** em [`rust-cyclotomic/certs/`](rust-cyclotomic/certs/) e **8 certificados bundled** em [`dist/certs/`](dist/certs/). Veja [`rust-cyclotomic/README.md`](rust-cyclotomic/README.md) e [`artefatos/relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md).

### 3. Motor Nativo Rust + CUDA PTX (`rust-siqs/` · `SIQS v6`)
Implementação *zero-crate* (`100% std` do Rust, carregando `nvcuda.dll` dinamicamente sem precisar instalar o CUDA Toolkit):
- **Pool Persistente em L2 (80 CTAs · 2 CTAs/SM nos `100 KB` de SRAM Ampere)** com *work-stealing* atômico;
- **Crivo Cooperativo em *Warp* (`WARP_SMALL_LOOP`)**: todas as 32 *lanes* dividem cada primo pequeno (`p < 4.096`), reduzindo em 32× o gargalo serial em barreira;
- ***Bucket Sieving* em L2/SRAM (`BKT_SCATTER` + `BKT_DRAIN`)**: espalhamento e drenagem coalescida em até 16 baldes de `32 KB` para `p ≥ 8.192`;
- **`|g(x)|` exato em 256 bits (`DIV_OUT_256`) + Fermat-128 Montgomery até 95 bits**, elevando o teto do motor para **365+ bits (porte `RSA-110` / 110 dígitos)**;
- **Aritmética `Mont64`/`Mont128` sem `__udivti3` + *Micro-ECM* Projetivo de Suyama** (`xDBL`/`xADD`, $B_1 \in \{360, 1100\}$, 2º estágio profundo `deep_2lp`) + poda *2-core* + fusão *Clique* `2/3-way` + ***Block Lanczos* de 64 bits sobre $\mathbb{F}_2$**.

---

## Certificação Determinística Incondicional (`rust-cyclotomic/` · `v9.0` · 12 Threads)

| Primo | APR-CL Prova | APR-CL Verify | **ECPP Prova** | ECPP Cert | **ECPP Verify** | Notas |
| :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| $2^{31}-1$ (31b) | **`1,13 ms`** | `14,62 ms` | — | — | — | `phi-opt`: `510,2 ms` |
| $2^{128}-159$ (128b) | `3,52 ms` | `7,34 ms` | `22,59 ms` | **`0,61 KB`** | **`2,79 ms`** | `2` etapas (`v3`) |
| $2^{256}-189$ (256b) | `8,34 ms` | `10,89 ms` | **`270,3 ms`** | **`2,64 KB`** | **`4,79 ms`** | `6` etapas, base `44b` |
| $2^{512}-569$ (512b) | `44,02 ms` | `62,61 ms` | **`548,6 ms`** | **`9,29 KB`** | **`9,72 ms`** | `9` etapas, base `61b` |
| $2^{1024}-105$ (1.024b) | **`632,2 ms`** | `871,84 ms` | **`5,1 s`** | **`39,61 KB`** | **`44,27 ms`** | **`4,4×`** vs `v8.1` (`22,4 s`), `28` etapas |
| $2^{2048}-1557$ (2.048b) | **`8,54 s`** | **`7,57 s`** | **`197,8 s` (`3m18s`)** | **`141,0 KB`** | **`223,6 ms`** | `71` etapas (`5,88 s` 1t Wasm!) |
| $2^{4096}-2549$ (4.096b · 1.234 díg.) | `~3–4 min`* | — | — | — | — | `t=24.504.480`, `730` somas, Cam. 0 `433 ms` |
| **$M_{19937}$ (`19.937b` · `6.002` díg.)** | — | — | — | **`6,1 KB`** | **`1,15 s`** | Lucas–Lehmer: **`1,25 s` nativo / `2,27 s` Wasm** |
| **$M_{44497}$ (`44.497b` · `13.395` díg.)** | — | — | — | — | — | Lucas–Lehmer: **`36,56 s` nativo** |

*(\*Estimativa para `2⁴⁰⁹⁶−2549` em `12` threads na `v9.0` a partir de `2.048b`; `T_TABLE` expandida até **`t = 245.044.800` / `e(t)² = 8.278 bits`**. Detalhes completos e microbenchmarks em [`artefatos/relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md) e [`rust-cyclotomic/README.md`](rust-cyclotomic/README.md).)*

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

### Opção 1 — Binários Prontinhos, Apresentações & Checksums (Release `v9.0.0`)
- **Release `v9.0.1`** contém correções web e arte ([`releases/tag/v9.0.1`](https://github.com/DougPomp/automato-primo/releases/tag/v9.0.1)); os **binários pré-compilados `.exe`, PDFs e `SHA256SUMS.txt`** estão anexados à [**Release `v9.0.0`**](https://github.com/DougPomp/automato-primo/releases/tag/v9.0.0): `automato-primo-cyclotomic.exe` (Windows x64 *zero-crate*, `1.313.559 B`), `automato-primo-siqs.exe` (Windows x64 + CUDA via `nvcuda.dll` + AVX2 com checagem CPUID em runtime, `874.949 B`), `Apresentacao_Foco_Automato_Primo.pdf`, `Apresentacao_Automato_Primo.pdf` e `SHA256SUMS.txt`.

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

### Opção 2 — Compilar o Motor Rust e Rodar a Demo Web `v9.0` Localmente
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

# Compilar e testar o certificador determinístico ciclotômico & ECPP (23 lib + 27 bin, zero crates):
cd ..\rust-cyclotomic
cargo test --release
cargo build --release
.\target\release\automato-primo-cyclotomic.exe --verify certs\prime_1024b_ecpp.json
```

---

## Estrutura do Repositório

- [`Apresentacao_Foco_Automato_Primo.pdf`](Apresentacao_Foco_Automato_Primo.pdf) — Apresentação científica focada no **Autômato Primo: Anéis & Órbitas** (`15` páginas `16:9`, GPU/Workers e `rust-cyclotomic` **`v9.0`**: ECPP `2.048b`, APR-CL `8.278b`, `M₄₄₄₉₇`).
- [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) — Apresentação científica geral do ecossistema (`14` páginas `16:9`, Pascal + Kronecker + SIQS `v6` + RSA-100 + WebGPU + `rust-cyclotomic` Wasm `v9.0`).
- [`dist/`](dist/) — Aplicação Web estática `v9.0` servida no GitHub Pages:
  - `index.html`, `style.css`, `app.mjs`, `worker.mjs` — interface em 3 abas, parser seguro de expressões (`parseMathExpr`), Auditor paralelo nos 4 schemas (`ecpp`, `aprcl`, `phi-opt`, `special`) e pool reutilizável com `WebAssembly.Module` compartilhado;
  - `cyclotomic.wasm` (`796,7 KiB` / `815.845 B` raw | `445,3 KiB` gzip-9 local) + `cyclotomic_wasm.mjs` + `certs/` — motor determinístico `rust-cyclotomic` em WebAssembly multi-worker sem `SharedArrayBuffer` (`18` exports) e **8 certificados** de demonstração;
  - `tour.mjs` — Tour Interativo (`Como Funciona`) com 4 animações contínuas lentas;
  - `webgpu_sieve.mjs` — *compute shader* WGSL para peneira SIQS híbrida na GPU;
  - `wasm_sieve.mjs`, `shor.mjs`, `engine.mjs`, `fast.mjs`, `mapa.mjs` — núcleos exatos em `BigInt` e WebAssembly SIMD.
- [`checks/`](checks/) — Suíte automatizada de verificação matemática (`cyclotomic.mjs`, `math.mjs`, `fast.mjs`, `shor.mjs` — `28.371` asserções JS + testes Wasm **`31b–19.937b`** cobrindo 8 certs, `special`, `PoC4–PoC8` e 4/4 tamper).
- [`paper/`](paper/) — Manuscrito científico modular bilíngue (`main.tex`, `en/`, `pt-BR/`, `sections/`, `figures/`, `tables/`, `references.bib`, `supplementary/`, `Makefile`, `README.md`, PDFs compilados via Tectonic 0.17.0).
- [`Automato_Primo_Academic_Package.zip`](Automato_Primo_Academic_Package.zip) · [`REVISAO_ACADEMICA.md`](REVISAO_ACADEMICA.md) · [`CHANGELOG.md`](CHANGELOG.md) — Pacote acadêmico autocontido (importável no Overleaf), relatório final de prontidão acadêmica e histórico de versões.
- [`rust-cyclotomic/`](rust-cyclotomic/) — Certificador determinístico *zero-crate* em Rust puro (`ECPP` **`2.048b`** com **`1.638`** discriminantes Hilbert+Weber, `APR-CL` `T_TABLE` até **`8.278b`**, `Toom-3` + `Goldilocks NTT`, **Formas Especiais `M₄₄₄₉₇`**, `23/23` testes lib + `27/27` bin e **15 certificados JSON** em [`rust-cyclotomic/certs/`](rust-cyclotomic/certs/)).
- [`rust-siqs/`](rust-siqs/) — Motor nativo *zero-crate* com módulo `--automato` (`automato_cyclotomic_u64` PTX) + SIQS `v6` em Rust + PTX (`src/main.rs`, `src/cuda_sieve.rs`).
- [`artefatos/`](artefatos/) — Arte generativa ([`automato_primo_capa.png`](artefatos/automato_primo_capa.png)), teoria formal ([`teoria_aneis_orbitas_automato_primo.md`](artefatos/teoria_aneis_orbitas_automato_primo.md)), relatório ciclotômico ([`relatorio_certificacao_ciclotomica_rust.md`](artefatos/relatorio_certificacao_ciclotomica_rust.md)), slides editáveis ([`apresentacao_foco_automato_primo.html`](artefatos/apresentacao_foco_automato_primo.html) e [`apresentacao_automato_primo.html`](artefatos/apresentacao_automato_primo.html)), relatórios técnicos, capturas (`v7.0`/`v8.0` em [`artefatos/capturas_interface/`](artefatos/capturas_interface/)) e scripts históricos de benchmark.
- [`.github/workflows/`](.github/workflows/) — CI automático (`ci.yml`: Rust `cargo test --release` + `wasm32` + `rust-siqs` + Node 24 `checks/*.mjs`) e deploy endurecido no GitHub Pages (`pages.yml`, actions pinadas por SHA).
- [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md), [`NOTICE`](NOTICE) — Termos de licenciamento não-comercial e reserva integral de patentes.
