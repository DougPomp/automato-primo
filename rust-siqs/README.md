# Autômato Primo · Motor Nativo em Rust (`rust-siqs` · SIQS v6 Bucket-SRAM GPU + Warp-Coop + Micro-ECM Suyama + 3LP + Clique/Block Lanczos)

Implementação nativa *zero-crate* (100% `std` do Rust, sem dependências externas e sem exigir instalação do CUDA Toolkit) do **Crivo Quadrático Auto-Inicializável (SIQS v6)** combinando **GPU NVIDIA via `nvcuda.dll` + Kernels PTX `7.0` (`sm_70`)**, **CPU x86_64 AVX2**, **Variação de Três Primos Grandes (`3LP`)**, **Micro-ECM Projetivo de Montgomery (curvas de Suyama)**, **Fusão Gaussiana Esparsa `2-way / 3-way`** e **Álgebra Linear Esparsa *Block Lanczos* de 64 bits sobre $\mathbb{F}_2$**:

- **Pipeline PTX `7.0` `v6` — Pool Persistente em L2 + *Bucket Sieving* + *Warp-Cooperative* (`src/cuda_sieve.rs`)**:
  1. `siqs_init_families`: calcula reduções até 470+ bits, inversos modulares, `soln1`, `soln2` e `Bainv` 100% dentro da VRAM em *double-buffering* assíncrono com a CPU;
  2. `siqs_sieve_gray_extract` (**Pool Persistente de 80 CTAs a 2 CTAs/SM em 100 KB de SRAM Ampere**):
     - Mantém `d_work_s1`, `d_work_s2` e os baldes ativos quentes dentro dos **4 MB de cache L2** da RTX 3070 via escalonamento atômico *work-stealing* (`d_next_fam`);
     - **Crivo Cooperativo em *Warp* (`WARP_SMALL_LOOP`)**: todas as 32 *lanes* dividem cooperativamente cada primo pequeno ($p < 4.096$, passo `32 · p`), eliminando em `32×` o gargalo serial na barreira `bar.sync`;
     - ***Bucket Sieving* em L2/SRAM (`BKT_SCATTER_LOOP` + `BKT_DRAIN_LOOP`)**: primos médios e grandes ($p \ge 8.192$, ~95% da Base de Fatores) são espalhados uma única vez por polinômio em até **16 baldes de 32 KB** (`s_len` até `524.288`) e drenados de forma 100% coalescida na SRAM sem nenhuma divisão de Barrett por bloco;
     - Caminhada em **código de Gray de 16 polinômios** + extração fundida de divisores direto na SRAM;
  3. `siqs_cofactor_filter` (**256 bits exatos em $|g(x)|$ + Fermat-128 até 95 bits**): avalia $|g(x)|$ exato em **256 bits** via inverso 2-ádico $a^{-1} \bmod 2^{256}$ (`DIV_OUT_256`, suportando chaves até **370+ bits / RSA-110+**), divide os primos da base e filtra cofatores compostos via **teste de Fermat base 2 em Montgomery de 64 bits e Montgomery *Word-by-Word* (`REDC`) de 128 bits até 95 bits**.
- **Aritmética `Mont64`/`Mont128` Sem Divisão + *Micro-ECM* de Suyama + *Clique/Block Lanczos* (`src/main.rs`)**:
  - Eliminação total de divisões de software de 128 bits (`__udivti3`) via aritmética de Montgomery exata em 64 e 128 bits (`mont128_step`) para Miller–Rabin determinístico e fatoração de cofatores;
  - **Método de Curvas Elípticas *Micro-ECM* de Montgomery** com parametrização $\sigma$ de Suyama (`xDBL` + `xADD` projetivo sobre $\text{lcm}(1..B_1)$ pré-computado, $B_1 \in \{360, 1100\}$, inversão de Arajs $O(1)$ e 2º estágio profundo de 8 curvas `deep_2lp`) + crivo CPU bloqueado em fatias de `32 KB` no cache L1d;
  - Poda iterativa *2-core* + **Fusão Gaussiana Esparsa `2-way / 3-way` (*Clique Merge*)** + ***Block Lanczos* de 64 bits sobre $\mathbb{F}_2$ (Peter Montgomery, EUROCRYPT '95)**.

## Desempenho Empírico Medido (Core i7-11800H 16T + GeForce RTX 3070 Laptop 40 SMs)

| Tamanho da Chave | Dígitos | Versão / Modo | Tempo Total | Taxa Média / Pico | Pós-Clique (*Block Lanczos* 64-bit) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **RSA-212 bits** (`k = 13`) | 64 | `v6 · 1LP` | **0,550 s** | ~172.002 pol./s (pico **212.716**) | `2.692 × 2.460` em **0,039 s** |
| **RSA-256 bits** (`33062547...`) | 77 | `v6 · 2LP` | **4,717 s** | **~399.400 pol./s (pico 440.145)** | `6.617 × 6.414` em **0,307 s** |
| **RSA-300 bits** (`16609268...`) | 91 | `v6 · 3LP` | **160,137 s** (`2m 40s`) | **~137.066 pol./s (pico 139.077)** | `19.577 × 19.476` em **2,092 s** |
| **RSA-100 (`330` bits · Desafio 1991)** | **100** | `v5 · 3LP` *(medido)* | **3.491,07 s** (`58m 11s`)* | ~59.917 pol./s (`209,17M` pols.) | `41.399 × 41.310` em **9,654 s** |
| **RSA-110 / `365` bits** *(suporte 256b $|g(x)|$)* | **110** | `v6 · 3LP` *(8 baldes)* | *Verificado ao vivo* | **~93.256 pol./s** (`FB = 31.000`) | Suporte completo 256-bit `DIV_OUT_256` |

*\*Nota: O RSA-100 foi quebrado de ponta a ponta na `v5` em `58m 11s`; com o salto de throughput do motor `v6` (~2× mais rápido no regime `3LP`), a expectativa em nova execução no `v6` cai para a faixa de ~25–30 min.*

> **Fatores históricos do RSA-100 recuperados (`k = 1`, `217.461` brutas $\rightarrow$ `90.520` *2-core* $\rightarrow$ `41.399 × 41.310`):**
> - $p = 37975227936943673922808872755445627854565536638199$
> - $q = 40094690950920881030683735292761468389214899724061$

## Como executar no PowerShell (Windows)

```powershell
# 1. Quebrar o desafio exato de 256 bits abaixo de 5 segundos (~4,7 s a ~440.000 pol./s!):
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" 33062547644864169590385224505125030289665104742973447792110351610646928608549

# 2. Quebrar chaves sorteadas de 256, 300, 330 ou até 365 bits (porte RSA-110 = 110 dígitos!):
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --bits 256
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --bits 300
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --bits 330
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --bits 365

# 3. Fatorar os desafios históricos RSA-100 (100 dígitos) ou RSA-110 (110 dígitos / 364 bits):
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" 1522605027922533360535618378132637429718068114961380688657908494580122963258952897654000350692006139
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" 35794234179725868774991807832568455403003778024228226193532908190484670252364677411513516111204504060317568667
# 4. Modo Autômato Primo determinístico / Escada Ortogonal / Anel Ciclotômico Φᵣ(X) na GPU CUDA PTX & CPU 16T:
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --automato 162401
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --automato 1022117
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --automato 2305843009213693951
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --automato --cpu 2147483647
# 5. Pré-golpe cego via Órbita Quadrática R_D (Williams p+1 Estágio 1+2 até 2048 bits · ~6–53 ms!):
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --weak-bits 256
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --weak-bits 512
& "C:\Users\Doug\Documents\Automato-Primo\rust-siqs\target\release\automato-primo-siqs.exe" --weak-bits 1024
```

## Módulo `--automato` & Pré-Golpe de Órbita `R_D` para RSA (até 2048+ bits)

Além do motor `SIQS v6`, o mesmo binário implementa as evoluções de **Anéis e Órbitas do Autômato Primo**:
- **Escada Ortogonal `r = 8 × R_D` + MDC no Defeito**: captura instantaneamente pseudoprimos de Carmichael (ex.: `162.401`) e extrai fatores diretamente do resíduo (ex.: `1.022.117 = 1.013 × 1.009` em `0,03 ms` na entrada de fatoração).
- **Pré-Golpe Paralelo `MontWide` (2304 bits na stack) — Órbita Quadrática $R_D$ (Williams $p+1$) + Pollard $p-1$ (`Estágio 1+2` com roda $D=210$):** antes de acionar o `SIQS v6`, 7 threads atacam em paralelo com sementes $P \in \{5,7,11,13,17,19\}$ e base $2$:
  - **`--weak-bits 256`** ($p+1$ suave até `4.000`): **`6,32 ms`** (`P = 11`);
  - **`--weak-bits 512`** ($p+1$ suave até `8.000`): **`15,33 ms`** (`P = 13`);
  - **`--weak-bits 1024`** (`309` dígitos, $p+1$ suave até `16.000`): **`53,14 ms`** (`P = 13`).
  - Chaves RSA fortes aleatórias passam pelo pré-golpe em **`~20 ms`** (256b) e seguem direto ao `SIQS v6` (`4,002 s` a `460.796 pol./s` em `33062547...`).
- **Kernel CUDA PTX `automato_cyclotomic_u64` (`Mont64`)**: distribui todas as bases recíprocas de $\Phi_r(X)$ com cota exata de Lenstra pelos SMs da GPU. Em **$M_{61} = 2.305.843.009.213.693.951$ (61 bits · 19 dígitos)** no anel $\Phi_{167}$ (`14.488` bases), a RTX 3070 certifica em **`1,54–1,99 s`** polimoniais vs **`9,9813 s`** em 16 threads CPU (**`5,03×`+ mais rápido**).

---

> **Documentação, Releases & Certificador Determinístico:** Baixe o binário pré-compilado (`automato-primo-siqs.exe`) junto ao certificador determinístico [`../rust-cyclotomic/`](../rust-cyclotomic/README.md) (`automato-primo-cyclotomic.exe`, APR-CL 4.096b + ECPP 1.024b) na página de [Releases do GitHub](https://github.com/DougPomp/automato-primo/releases). Veja também a [apresentação focada em Anéis & Órbitas (`../Apresentacao_Foco_Automato_Primo.pdf`)](../Apresentacao_Foco_Automato_Primo.pdf), a [teoria formal (`../artefatos/teoria_aneis_orbitas_automato_primo.md`)](../artefatos/teoria_aneis_orbitas_automato_primo.md), a [apresentação geral (`../Apresentacao_Automato_Primo.pdf`)](../Apresentacao_Automato_Primo.pdf), o [guia geral (`../README.md`)](../README.md) e a [demonstração online](https://dougpomp.github.io/automato-primo/).
>
> **Licença e Proteção de Patente:** Distribuído sob a [Licença Não-Comercial com Reserva Explícita de Patente (`../LICENSE`)](../LICENSE). Nenhuma licença de patente é concedida — veja [`../PATENTS.md`](../PATENTS.md).
