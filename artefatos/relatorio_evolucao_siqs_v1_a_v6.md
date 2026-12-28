# Relatório Técnico Consolidado · Evolução do Motor SIQS (`v1` a `v6`) e Quebra do RSA-100

## 1. Visão Geral do Projeto

O **Autômato Primo** combina três frentes complementares para testes de primalidade, análise estrutural modular e fatoração algébrica de chaves RSA:

1. **Aplicação Web Interativa `v9.0` (`dist/` + `checks/`)**:
   - Novo topo único, **Tour Interativo (`dist/tour.mjs`)** com 4 animações contínuas lentas e **Laboratório em cascata de 4 camadas** (escada ortogonal `r = 8 × R_D`, fatoração por defeito via MDC, anel ciclotômico `Φᵣ(X)` com cota de Lenstra em 16 *Web Workers*, além do motor **`rust-cyclotomic` em WebAssembly multi-worker sem `SharedArrayBuffer`** — **`796,7 KB`**, `18` exports, `1` único fetch — executando **APR-CL**, **ECPP multi-Worker (`1.638` disc.)**, **Formas Especiais (`M₁₉₉₃₇` em `2,27 s`)** e **Auditor Independente nos 4 schemas**);
   - Laboratório RSA em 3 cenários com **empacotamento multi-byte aleatorizado por *salt*** + pré-golpe em Órbita $R_D$ (`Williams p+1` **256–2.048b em ms**) e crivo **SIQS Híbrido WebGPU (`dist/webgpu_sieve.mjs`, WGSL) + WebAssembly SIMD (`wasm_sieve.mjs` + `shor.mjs`)** em múltiplos *Web Workers*, validado por **28.371 asserções JS + suíte Wasm completa** (`checks/math.mjs`: `25.815`, `checks/fast.mjs`: `2.521`, `checks/shor.mjs`: `35`, `checks/cyclotomic.mjs`).
2. **Motor Nativo Híbrido GPU CUDA PTX + CPU AVX2 em Rust Puro (`rust-siqs/`)**:
   - Implementação *zero-crate* (`100% std`, sem dependências externas e sem exigir CUDA Toolkit instalado — carrega `nvcuda.dll` dinamicamente e compila *inline PTX `7.0`*);
   - Unifica no mesmo binário o módulo **`--automato`** (**`automato_cyclotomic_u64` Mont64** certificando $M_{61}$ em `1,54–1,99 s` polimoniais na RTX 3070), pré-golpe paralelo **`MontWide`** (`2.304` bits na stack, quebrando RSA 256/512/1024b $p+1$ suave em **`6,32 / 15,33 / 53,14 ms`**) e o crivo **`SIQS v6`** até **370+ bits (escala `RSA-110` / 110 dígitos decimais)**.
3. **Certificador Determinístico Ciclotômico, ECPP & Formas Especiais em Rust Puro (`rust-cyclotomic/` · `v9.0`)**:
   - Implementação *zero-crate* com `Toom-3` + `Goldilocks NTT`, **APR-CL** (`T_TABLE` até **`8.278b`**, `2.048b` em `8,54 s`), **ECPP `2.048b`** (**`1.638` discriminantes** Hilbert+Weber, `223,6 ms` verify nativo) e **Formas Especiais** (`M₁₉₉₃₇` `1,25 s`, **`M₄₄₄₉₇` `36,56 s`**).
   - Validado por **`23/23` testes lib + `27/27` testes bin Rust** (`0` warnings), **15 certificados JSON** em [`rust-cyclotomic/certs/`](../rust-cyclotomic/certs/) e **8 certificados** em [`dist/certs/`](../dist/certs/); relatório completo em [`relatorio_certificacao_ciclotomica_rust.md`](relatorio_certificacao_ciclotomica_rust.md).

---

## 2. Linha do Tempo de Otimização (`v1` → `v6`)

Hardware de referência dos testes empíricos: **Intel Core i7-11800H (8C/16T, AVX2) + NVIDIA GeForce RTX 3070 Laptop GPU (40 SMs · Compute 8.6 · 4 MB L2 · 100 KB SRAM/SM)**.

| Versão | Arquitetura Principal | RSA-256 (`33062547...`) | Taxa 256b | RSA-300 (90–91 díg.) | Marco Alcançado |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **`v1`** | Rust nativo multi-thread escalar (16 threads CPU) | `44,469 s` | ~17.880 pol./s | — | Base nativa em Rust puro |
| **`v2`** | Crivo vetorial **CPU AVX2** + *Zero-Branch Bands* | `28,676 s` | `40.981 pol./s` | — | **1,55×** sobre `v1` |
| **`v3`** | **Híbrido GPU CUDA (`nvcuda.dll`, 3 Kernels PTX)** + CPU AVX2 | `17,292 s` | `79.078 pol./s` | `513,698 s` (`8m 33s`) | Primeira aceleração via PTX |
| **`v4`** | **4 Kernels PTX + Variação `3LP` + *Block Lanczos* 64-bit** | `8,683 s` | `179.357 pol./s` | `279,887 s` (`4m 39s`) | Abaixo de `10 s` em 256b |
| **`v5`** | **Gray-Code 16× em SRAM + Fermat-128 + Fusão *Clique* `2/3-way`** | `8,126 s` | `230.880 pol./s` | `259,356 s` (`4m 19s`) | **Quebrou o desafio histórico RSA-100 (`58m 11s`)!** |
| **`v6`** | **Pool L2 Persistente (80 CTAs) + *Bucket Sieving* + *Warp-Coop* + *Micro-ECM* Suyama + 256-bit `\|g(x)\|`** | **`4,717 s`** | **`440.145 pol./s`** *(pico)* | **`160,137 s` (`2m 40s`)** | **9,43× vs `v1` · Suporte `365+` bits (`RSA-110`) a `~93k pol./s`!** |

---

## 3. Quebra Histórica do Desafio RSA-100 (330 bits · 100 dígitos decimais)

Executado integralmente de ponta a ponta neste computador:

- **Alvo `RSA-100` (RSA Laboratories, 1991)**:
  `1522605027922533360535618378132637429718068114961380688657908494580122963258952897654000350692006139`
- **Estatísticas da execução (`v5`, `k = 1`)**:
  - Polinômios avaliados: `209.174.464` (`~59.917 pol./s`)
  - Relações coletadas: `217.461` brutas → `90.520` após poda *2-core* → matriz esparsa **`41.399 × 41.310`** após fusão *Clique* `2/3-way`
  - Tempo de álgebra linear (*Block Lanczos* 64-bit sobre $\mathbb{F}_2$): **`9,654 s`**
  - Tempo total (`v5`): **`3.491,066 s` (`58m 11s`)** *(estimativa no motor `v6`: ~25–30 min)*
- **Fatores primos recuperados**:
  - `p = 37975227936943673922808872755445627854565536638199`
  - `q = 40094690950920881030683735292761468389214899724061`

---

## 4. Pilares Técnicos do Motor `SIQS v6`

1. **Pool Persistente de 80 CTAs em L2 (`2 CTAs/SM` nos `100 KB` de SRAM Ampere)**:
   - Configura `CU_FUNC_ATTRIBUTE_PREFERRED_SHARED_MEMORY_CARVEOUT = 100`, permitindo 2 blocos simultâneos de `32 KB` de SRAM por SM e mantendo os vetores de trabalho e baldes ativos quentes nos `4 MB` de cache L2.
2. **Crivo Cooperativo em *Warp* (`WARP_SMALL_LOOP`)**:
   - Todas as 32 *lanes* do *warp* atacam cooperativamente cada primo pequeno (`p < 4.096`, passo `32 · p`), eliminando o gargalo serial na barreira `bar.sync 0`.
3. ***Bucket Sieving* em L2/SRAM (`BKT_SCATTER` + `BKT_DRAIN`)**:
   - Primos `p ≥ 8.192` (~95% da Base de Fatores) são espalhados uma única vez por polinômio em até 16 baldes de `32 KB` e drenados em *lockstep* coalescido, eliminando divisões de Barrett repetidas por fatia.
4. **Avaliação Exata de `|g(x)|` em 256 bits (`DIV_OUT_256`) + Fermat-128 Montgomery até 95 bits**:
   - Usa inverso 2-ádico $a^{-1} \bmod 2^{256}$ direto em PTX para eliminar divisões multiprecisão e filtrar cofatores compostos na GPU até chaves de ~470 bits.
5. **Aritmética `Mont64`/`Mont128` Sem Divisão + *Micro-ECM* Projetivo de Suyama**:
   - Elimina `100%` das chamadas de software `__udivti3` na CPU e fatora cofatores `3LP` via escada projetiva de Montgomery (`xDBL` + `xADD`) parametrizada por curvas $\sigma$ de Suyama (`B1 = 360, 1100`, 2º estágio profundo `deep_2lp` com 8 curvas).

---

## 5. Apresentações Científicas, Evoluções do Autômato Primo & Publicação

- **Slides Foco Autômato Primo — Anéis & Órbitas (`15` páginas `16:9`):** [`Apresentacao_Foco_Automato_Primo.pdf`](../Apresentacao_Foco_Automato_Primo.pdf) ([PDF online](https://dougpomp.github.io/automato-primo/Apresentacao_Foco_Automato_Primo.pdf) · [slides Web](https://dougpomp.github.io/automato-primo/apresentacao-automato.html) · [documento teórico](teoria_aneis_orbitas_automato_primo.md))
- **Slides Gerais do Ecossistema (`14` páginas `16:9`):** [`Apresentacao_Automato_Primo.pdf`](../Apresentacao_Automato_Primo.pdf) ([PDF online no GitHub Pages](https://dougpomp.github.io/automato-primo/Apresentacao_Automato_Primo.pdf)) · [`apresentacao_automato_primo.html`](apresentacao_automato_primo.html) ([slides online](https://dougpomp.github.io/automato-primo/apresentacao.html))
- **Evolução `--automato` no mesmo binário `rust-siqs`:** Escada ortogonal `r = 8 × R_D`, fatoração por MDC no defeito (`70,0%` dos compostos `< 200.000`), anel ciclotômico `Φᵣ(X)` com cota combinatória exata de Lenstra e kernel CUDA PTX `automato_cyclotomic_u64` (`M₆₁` em `1,9853 s` polinomial na RTX 3070 vs `9,9813 s` em 16T CPU).
- **Repositório Oficial:** https://github.com/DougPomp/automato-primo · **Demo Web:** https://dougpomp.github.io/automato-primo/
