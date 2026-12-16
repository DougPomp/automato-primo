# Autômato Primo

[![Demo Online](https://img.shields.io/badge/Demo_Online-GitHub_Pages-84cc16?style=for-the-badge)](https://dougpomp.github.io/automato-primo/)
[![Slides Foco Autômato Primo](https://img.shields.io/badge/Slides_Aut%C3%B4mato_Primo-14_P%C3%A1ginas_PDF-22c55e?style=for-the-badge)](Apresentacao_Foco_Automato_Primo.pdf)
[![Apresentação Geral](https://img.shields.io/badge/Slides_Gerais-14_P%C3%A1ginas_PDF-0ea5e9?style=for-the-badge)](Apresentacao_Automato_Primo.pdf)
[![Motor Nativo](https://img.shields.io/badge/SIQS_v6_%2B_--automato-Rust_%2B_CUDA_PTX-f59e0b?style=for-the-badge)](#motor-nativo-rust--cuda-ptx-siqs-v6)
[![Release v6.2.0](https://img.shields.io/badge/Release-v6.2.0-3b82f6?style=for-the-badge)](https://github.com/DougPomp/automato-primo/releases/tag/v6.2.0)
[![Licença](https://img.shields.io/badge/Licen%C3%A7a-N%C3%A3o--Comercial_%7C_Patentes_Reservadas-ef4444?style=for-the-badge)](#licen%C3%A7a-e-prote%C3%A7%C3%A3o-de-patente)

**Dinâmica de Anéis e Órbitas de Frobenius (Escada Ortogonal `r=8 × R_D`, MDC no Defeito, Anel Ciclotômico `Φᵣ(X)` paralelo em Web Workers + CUDA PTX), laboratório interativo de RSA / Shor em WebAssembly SIMD e motor nativo híbrido GPU CUDA PTX + CPU AVX2 (`SIQS v6`).**

> ### 🌐 [Abrir Demonstração Funcional Online (GitHub Pages)](https://dougpomp.github.io/automato-primo/)
> Execute testes de primalidade com **Visualizador Geométrico de Anéis & Órbitas**, certifique primos em `Φᵣ(X)` multi-core, visualize o mapa modular de células de Pascal, gere chaves RSA e ataque chaves públicas direto no navegador via **WebAssembly SIMD multi-worker** — sem instalar nada.

### 📑 Apresentações Científicas & Teoria Formal (`16:9` PDF & Web)
- **Apresentação Foco Exclusivo no Autômato Primo (Anéis & Órbitas · `14` Slides):**
  - PDF widescreen: [`Apresentacao_Foco_Automato_Primo.pdf`](Apresentacao_Foco_Automato_Primo.pdf) · [Abrir direto no GitHub Pages](https://dougpomp.github.io/automato-primo/Apresentacao_Foco_Automato_Primo.pdf)
  - Slides HTML/SVG interativos: [Abrir no navegador (`apresentacao-automato.html`)](https://dougpomp.github.io/automato-primo/apresentacao-automato.html) · Código editável em [`artefatos/apresentacao_foco_automato_primo.html`](artefatos/apresentacao_foco_automato_primo.html)
  - Documento matemático formal: [`artefatos/teoria_aneis_orbitas_automato_primo.md`](artefatos/teoria_aneis_orbitas_automato_primo.md)
- **Apresentação Geral do Ecossistema (`SIQS v6` + `RSA-100` · `14` Slides):**
  - PDF widescreen: [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) · [Abrir direto no GitHub Pages](https://dougpomp.github.io/automato-primo/Apresentacao_Automato_Primo.pdf)
  - Slides HTML/SVG interativos: [Abrir no navegador (`apresentacao.html`)](https://dougpomp.github.io/automato-primo/apresentacao.html) · Código editável em [`artefatos/apresentacao_automato_primo.html`](artefatos/apresentacao_automato_primo.html)
- **O que a arquitetura entrega no núcleo do Autômato Primo:**
  1. **Escada Ortogonal (`r = 8 × R_D`)**: elimina **100%** dos pseudoprimos de Carmichael abaixo de `200.000` (`0 / 82.016` compostos sobreviventes);
  2. **Fatoração pelo Defeito da Órbita (`MDC`)**: extrai fator próprio direto sem divisão extra em **70,0%** (`57.419 / 82.016`) dos compostos ímpares (ex.: `1.022.117 = 1.013 × 1.009` em `0,037 ms`, `663.805.468.801 = 138.264.001 × 4.801` em `0,261 ms`);
  3. **Anel Ciclotômico `Φᵣ(X)` + Cota Combinatória Exata de Lenstra + Pares Recíprocos**: encolhe `r` em até **24×** mantendo a redução de `2×` nas bases (`65.537: 311 → 23`; `M₃₁: 971 → 47`; `M₆₁: 3.733 → 167`);
  4. **Paralelismo Multi-Núcleo + GPU CUDA PTX (`--automato`)**: `M₃₁` provado em **`758 ms`** no navegador (16 Web Workers) e **`M₆₁` (61 bits / 19 dígitos)** certificado incondicionalmente em **`1,9853 s`** polimoniais (`2,8704 s` totais) na RTX 3070 (`5,03×` sobre 16T CPU);
  5. **Visualizador Geométrico Ao Vivo (`mapa.mjs`)**: anéis concêntricos mostrando desvios e silêncios em `r = 8`, `R_D` e `Φᵣ(X)`;
  6. **Pré-Golpe em Órbitas $R_D$ para RSA (`v6.2.0` · Williams $p+1$ + Pollard $p-1$ + MDC no Defeito em até 2048 bits)**: quebra cegamente chaves RSA de **256, 512 e 1024 bits** com fator $p \pm 1$ suave ou ressonante em **milissegundos** — **`6,32 ms` (256b)**, **`15,33 ms` (512b)** e **`53,14 ms` (1024b)** no motor Rust multi-thread (`MontWide`), e **`7,2 ms` (255b)** / **`67,7 ms` (511b)** / **`127–265,9 ms` (1024b)** no navegador (`7` *Web Workers* / Node) — encaminhando chaves fortes aleatórias diretamente ao `SIQS v6`.

![Autômato Primo — Visualizador de Anéis & Órbitas](artefatos/capturas_interface/automato_orbitas_primo.png)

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
- **Testes de primalidade & Anéis de Frobenius**:
  - Escada ortogonal (`r = 8` em $\mathbb{Z}_N[\sqrt{2}]$ + `R_D` com Jacobi $(D/N)=-1$), **Fatoração pelo Defeito via MDC** e **Mapa de Células** + **Visualizador Geométrico de Anéis & Órbitas**;
  - Teste rápido determinístico em 64 bits + **Miller–Bach · GRH (2026)** + provas polinomiais determinísticas **Ciclotômico $\Phi_r$ + Recíprocos (Lenstra)** multi-worker em até 16 núcleos, pares recíprocos clássicos, AKS clássico e sinais opostos.
- **Laboratório RSA & Algoritmo de Shor (`#rsa-shor`)**:
  - Pré-golpe paralelo de **Órbitas $R_D$ (Williams $p+1$ Estágios `1+2` + Pollard $p-1$ + MDC no Defeito)** capaz de quebrar chaves **RSA 256 / 512 / 1024 bits** vulneráveis ($p \pm 1$ suave) e decifrar a mensagem em **milissegundos** direto no browser (`~127 ms` medido em 1024b com `7` Workers);
  - **Empacotamento RSA multi-byte com *salt* aleatório** (`≥ 17` bits) eliminando vazamento 1:1 ECB, **estimativa de custo ao vivo** nos métodos polinomiais e API unificada aceitando objeto `key` + `key.big` (`BigInt`);
  - Geração de cadeado RSA e cifra de mensagem + visualização de QFT quântica (entradas pequenas) e crivo **SIQS em WebAssembly SIMD (`dist/wasm_sieve.mjs`)** paralelizado em múltiplos *Web Workers* para chaves fortes;
  - Suíte matemática automatizada com **28.369 asserções verificadas** (`checks/math.mjs`: `25.815`, `checks/fast.mjs`: `2.521`, `checks/shor.mjs`: `33`).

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

### Opção 1 — Binário Prontinho & Apresentações (Release `v6.2.0`)
Baixe `automato-primo-siqs.exe` (Windows x64 + CUDA via `nvcuda.dll` + AVX2, unificando `--automato`, pré-golpe em Órbita $R_D$ até 2048 bits e `SIQS v6`), o pacote fonte `Automato_Primo_Teste_de_Primalidade_v3.zip` e as apresentações [`Apresentacao_Foco_Automato_Primo.pdf`](Apresentacao_Foco_Automato_Primo.pdf) / [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) na página de [**Releases (`v6.2.0`)**](https://github.com/DougPomp/automato-primo/releases/tag/v6.2.0).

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

### Opção 2 — Compilar o Motor Rust e Rodar a Demo Web Localmente
```powershell
git clone https://github.com/DougPomp/automato-primo.git
cd automato-primo

# Rodar a suíte de 28.369 asserções matemáticas (requer Node.js):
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

- [`Apresentacao_Foco_Automato_Primo.pdf`](Apresentacao_Foco_Automato_Primo.pdf) — Apresentação científica focada no **Autômato Primo: Anéis & Órbitas** (`14` páginas `16:9` com capturas reais e gráficos de GPU/Workers).
- [`Apresentacao_Automato_Primo.pdf`](Apresentacao_Automato_Primo.pdf) — Apresentação científica geral do ecossistema (`14` páginas `16:9`, Pascal + Kronecker + SIQS `v6` + RSA-100).
- [`dist/`](dist/) — Aplicação Web estática servida no GitHub Pages (HTML/CSS/ES Modules + WebAssembly SIMD + 16 Web Workers em `Φᵣ(X)`).
- [`checks/`](checks/) — Suíte automatizada de verificação matemática (`math.mjs`, `fast.mjs`, `shor.mjs` — `28.369` asserções).
- [`rust-siqs/`](rust-siqs/) — Motor nativo *zero-crate* com módulo `--automato` (`automato_cyclotomic_u64` PTX) + SIQS `v6` em Rust + PTX (`src/main.rs`, `src/cuda_sieve.rs`).
- [`artefatos/`](artefatos/) — Teoria formal ([`teoria_aneis_orbitas_automato_primo.md`](artefatos/teoria_aneis_orbitas_automato_primo.md)), slides editáveis ([`apresentacao_foco_automato_primo.html`](artefatos/apresentacao_foco_automato_primo.html) e [`apresentacao_automato_primo.html`](artefatos/apresentacao_automato_primo.html)), relatórios técnicos, capturas de tela e scripts comparativos de benchmark.
- [`.github/workflows/pages.yml`](.github/workflows/pages.yml) — Pipeline automático de publicação da demo web e dos slides no GitHub Pages.
- [`LICENSE`](LICENSE), [`PATENTS.md`](PATENTS.md), [`NOTICE`](NOTICE) — Termos de licenciamento não-comercial e reserva integral de patentes.
