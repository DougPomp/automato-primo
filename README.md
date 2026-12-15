# Autômato Primo

[![Demo Online](https://img.shields.io/badge/Demo_Online-GitHub_Pages-84cc16?style=for-the-badge)](https://dougpomp.github.io/automato-primo/)
[![Apresentação Científica](https://img.shields.io/badge/Slides_Cient%C3%ADficos-14_P%C3%A1ginas_PDF-0ea5e9?style=for-the-badge)](Apresentacao_Automato_Primo.pdf)
[![Motor Nativo](https://img.shields.io/badge/SIQS_v6-Rust_%2B_CUDA_PTX_%2B_AVX2-f59e0b?style=for-the-badge)](#motor-nativo-rust--cuda-ptx-siqs-v6)
[![Release v6.0.0](https://img.shields.io/badge/Release-v6.0.0-3b82f6?style=for-the-badge)](https://github.com/DougPomp/automato-primo/releases/tag/v6.0.0)
[![Licença](https://img.shields.io/badge/Licen%C3%A7a-N%C3%A3o--Comercial_%7C_Patentes_Reservadas-ef4444?style=for-the-badge)](#licen%C3%A7a-e-prote%C3%A7%C3%A3o-de-patente)

**Teste determinístico de primalidade, laboratório interativo de RSA / Algoritmo de Shor em WebAssembly SIMD e motor nativo híbrido GPU CUDA PTX + CPU AVX2 (`SIQS v6`).**

> ### 🌐 [Abrir Demonstração Funcional Online (GitHub Pages)](https://dougpomp.github.io/automato-primo/)
> Execute testes de primalidade, visualize o mapa modular de células de Pascal, gere chaves RSA e ataque chaves públicas direto no navegador via **WebAssembly SIMD multi-worker** — sem instalar nada.

### 📑 Apresentação Científica (14 Slides · PDF & Web)
- **Slides em PDF (widescreen `16:9`):** [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) · [Abrir direto no GitHub Pages](https://dougpomp.github.io/automato-primo/Apresentacao_Automato_Primo.pdf)
- **Slides Interativos em HTML/SVG:** [Abrir no navegador (`apresentacao.html`)](https://dougpomp.github.io/automato-primo/apresentacao.html) · Código editável em [`artefatos/apresentacao_automato_primo.html`](artefatos/apresentacao_automato_primo.html)
- **Conteúdo:** fundamentação didática da Linha de Pascal e redução periódica $48!$, compressão da sonda $r = 8$ em $\mathbb{Z}_N[\sqrt{2}]$, Pares Recíprocos vs. AKS/Sinais e Kronecker ($60{,}3\times$), WebAssembly SIMD no navegador, arquitetura híbrida **SIQS `v6`** (*Bucket-SRAM*, *Warp-Coop*, *Micro-ECM* de Suyama e *Block Lanczos* 64-bit), quebra do **RSA-100** e fronteira **RSA-110**.

![Autômato Primo — Laboratório Web](artefatos/capturas_interface/final_step_118.png)

---

## Licença e Proteção de Patente (Aviso Importante)

Este repositório é **público (*source-available*) exclusivamente para uso pessoal, educacional, acadêmico, pesquisa sem fins lucrativos e demonstração técnica**.

- **Uso Não-Comercial Permitido:** você pode visualizar, baixar, compilar, executar, auditar e testar o software para fins não-comerciais, mantendo intactos os avisos de autoria e cópias de [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md) e [`NOTICE`](NOTICE).
- **Uso Comercial Proibido sem Contrato:** qualquer exploração comercial, SaaS/API, consultoria paga ou incorporação em produto/serviço comercial exige licença escrita prévia do titular.
- **NENHUMA LICENÇA DE PATENTE CONCEDIDA (*NO PATENT LICENSE GRANTED*):** a disponibilização pública do código-fonte e da demonstração online **não concede** licença expressa nem implícita sobre patentes, pedidos de patente ou direitos de propriedade industrial (presentes ou futuros, perante o INPI ou jurisdições estrangeiras) de titularidade de **Douglas Pompermayer**.

Leia os termos completos em [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md) e [`NOTICE`](NOTICE).

---

## Arquitetura em Duas Frentes

### 1. Aplicação Web Interativa (`dist/` + `checks/`)
- **Testes de primalidade**:
  - Sonda modular de 8 posições (`r = 8`) e **Mapa de Células** da linha de Pascal módulo `N`;
  - Teste rápido determinístico em 64 bits + **Miller–Bach · GRH (2026)** + provas polinomiais **AKS** (pares recíprocos, AKS clássico e sinais opostos).
- **Laboratório RSA & Algoritmo de Shor (`#rsa-shor`)**:
  - Geração de cadeado RSA e cifra de mensagem + visualização de QFT quântica (entradas pequenas) e crivo **SIQS em WebAssembly SIMD (`dist/wasm_sieve.mjs`)** paralelizado em múltiplos *Web Workers*;
  - Suíte matemática automatizada com **3.118 asserções verificadas** (`checks/math.mjs`, `checks/fast.mjs`, `checks/shor.mjs`).

### 2. Motor Nativo Rust + CUDA PTX (`rust-siqs/` · `SIQS v6`)
Implementação *zero-crate* (`100% std` do Rust, carregando `nvcuda.dll` dinamicamente sem precisar instalar o CUDA Toolkit):
- **Pool Persistente em L2 (80 CTAs · 2 CTAs/SM nos `100 KB` de SRAM Ampere)** com *work-stealing* atômico;
- **Crivo Cooperativo em *Warp* (`WARP_SMALL_LOOP`)**: todas as 32 *lanes* dividem cada primo pequeno (`p < 4.096`), reduzindo em 32× o gargalo serial em barreira;
- ***Bucket Sieving* em L2/SRAM (`BKT_SCATTER` + `BKT_DRAIN`)**: espalhamento e drenagem coalescida em até 16 baldes de `32 KB` para `p ≥ 8.192`;
- **`|g(x)|` exato em 256 bits (`DIV_OUT_256`) + Fermat-128 Montgomery até 95 bits**, elevando o teto do motor para **365+ bits (porte `RSA-110` / 110 dígitos)**;
- **Aritmética `Mont64`/`Mont128` sem `__udivti3` + *Micro-ECM* Projetivo de Suyama** (`xDBL`/`xADD`, $B_1 \in \{360, 1100\}$, 2º estágio profundo `deep_2lp`) + poda *2-core* + fusão *Clique* `2/3-way` + ***Block Lanczos* de 64 bits sobre $\mathbb{F}_2$**.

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

### Opção 1 — Binário Prontinho & Apresentação (Release `v6.0.0`)
Baixe `automato-primo-siqs.exe` (Windows x64 + CUDA via `nvcuda.dll` + AVX2), o pacote fonte `Automato_Primo_Teste_de_Primalidade_v3.zip` e a apresentação [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) na página de [**Releases (`v6.0.0`)**](https://github.com/DougPomp/automato-primo/releases/tag/v6.0.0).

```powershell
# Quebrar chave de 256 bits em ~4,7 segundos (com GPU NVIDIA + AVX2):
.\automato-primo-siqs.exe 33062547644864169590385224505125030289665104742973447792110351610646928608549

# Sortear e quebrar uma chave RSA de 256 ou 300 bits (use --cpu se não tiver GPU NVIDIA):
.\automato-primo-siqs.exe --bits 256
.\automato-primo-siqs.exe --bits 300
```

### Opção 2 — Compilar o Motor Rust e Rodar a Demo Web Localmente
```powershell
git clone https://github.com/DougPomp/automato-primo.git
cd automato-primo

# Rodar a suíte de 3.118 asserções matemáticas (requer Node.js):
node checks/math.mjs
node checks/fast.mjs
node checks/shor.mjs

# Iniciar servidor HTTP local em http://localhost:4173:
node serve.mjs

# Compilar o motor nativo SIQS v6 (requer Rust toolchain; zero crates externas):
cd rust-siqs
cargo build --release
```

---

## Estrutura do Repositório

- [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) — Apresentação científica em formato de slides (`14` páginas `16:9` com gráficos vetoriais e capturas reais).
- [`dist/`](dist/) — Aplicação Web estática servida no GitHub Pages (HTML/CSS/ES Modules + WebAssembly SIMD).
- [`checks/`](checks/) — Suíte automatizada de verificação matemática (`math.mjs`, `fast.mjs`, `shor.mjs`).
- [`rust-siqs/`](rust-siqs/) — Motor nativo *zero-crate* SIQS `v6` em Rust + PTX (`src/main.rs`, `src/cuda_sieve.rs`).
- [`artefatos/`](artefatos/) — Slides editáveis ([`apresentacao_automato_primo.html`](artefatos/apresentacao_automato_primo.html)), relatórios técnicos, análise da arquitetura web, capturas de tela e scripts comparativos de benchmark.
- [`.github/workflows/pages.yml`](.github/workflows/pages.yml) — Pipeline automático de publicação da demo web e dos slides no GitHub Pages.
- [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md), [`NOTICE`](NOTICE) — Termos de licenciamento não-comercial e reserva integral de patentes.
