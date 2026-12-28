# Fundamentação Matemática do Autômato Primo · Sistema de Anéis e Órbitas Modulares

**Autor & Titular:** Douglas Pompermayer · **Projeto:** Autômato Primo (`engine.mjs`, `mapa.mjs`, `rust-siqs/`, `rust-cyclotomic/`)

---

## 1. Formulação como Autômato Celular Aditivo e Teorema de Frobenius

Considere o autômato celular unidimensional aditivo sobre o estado $c^{(t)} \in \mathbb{Z}_N^{\mathbb{Z}}$ com regra de transição local linear módulo $N \ge 2$:

$$c_k^{(t+1)} \equiv c_k^{(t)} + c_{k-1}^{(t)} \pmod{N}, \qquad c_k^{(0)} = \delta_{k,0}.$$

Identificando cada estado ao polinômio gerador $P_t(X) = \sum_k c_k^{(t)} X^k \in \mathbb{Z}_N[X]$, a evolução em $N$ passos equivale exatamente a $(1 + X)^N \bmod N$. Pelo Pequeno Teorema de Fermat e pelo Critério Binomial de Frobenius:

> **Teorema 1 (Assinatura de Silêncio e Primeira Célula Ativa).**  
> Um inteiro $N \ge 2$ é primo se e somente se $c_k^{(N)} \equiv 0 \pmod N$ para todo índice interno $1 \le k \le N - 1$. Ademais, se $N$ é composto com menor fator primo $p$, então $c_k^{(N)} = 0$ para todo $1 \le k < p$ e a **primeira célula ativa** ocorre exatamente em $k = p$ com valor $\binom{N}{p} \bmod N = N / p$.

---

## 2. Microscópio em $O(1)$ pelo Período Fatorial $48!$ ([`mapa.mjs`](../dist/mapa.mjs))

Para inspecionar as primeiras $K = 48$ células internas de qualquer inteiro $N$ sem construir a linha completa:
Como $k! \mid 48!$ para todo $1 \le k \le 48$, basta reduzir $r = (N - 1) \bmod 48!$. O produto decrescente preserva $\binom{N-1}{k-1} \equiv \binom{r}{k-1} \pmod k$, resultando em fórmula fechada inteira exata:

$$\binom{N}{k} \bmod N = \frac{N \cdot \left(\binom{r}{k-1} \bmod k\right)}{k}.$$

No motor nativo Rust (`pascal_map_48`), a recorrência usa inteiros de precisão arbitrária (`BigDyn`) para suportar integrais de até ~9.700 bits com tempo medido de `< 0,09 ms` até 61 bits.

---

## 3. Dobramento Cíclico e Compressão Sem Perdas $r = 8 \cong \mathbb{Z}_N[\sqrt{2}]$ ([`observeR8`](../dist/engine.mjs))

Ao dobrar a fita do autômato em um anel cíclico de 8 células $\mathbb{Z}_N[X]/(X^8 - 1)$, avalia-se em $O(\log N)$ passos:

$$(1 + X)^N \equiv 1 + X^{N \bmod 8} \pmod{X^8 - 1, N}.$$

> **Teorema 2 (Isomorfismo $8 \to 2$ em $\mathbb{Z}_N[\sqrt{2}]$).**  
> Para todo $N = 2k + 1 \ge 3$, $2$ é invertível módulo $N$ e vale a decomposição CRT $\mathbb{Z}_N[X]/(X^8 - 1) \cong (X-1) \times (X+1) \times (X^2+1) \times (X^4+1)$. Tomando $s = X - X^3$ ($s^2 = 2$) no fator $\mathbb{Z}_N[X]/(X^4+1)$, a identidade completa de 8 coordenadas equivale **sem perda de sensibilidade** à congruência de 2 coordenadas:
> $$(2 + \sqrt{2})^k \equiv h_0 + h_1 \sqrt{2} \pmod N \qquad \text{(`TARGET8[k mod 8]`).}$$
> Pela norma algébrica $N(a + b\sqrt{2}) = a^2 - 2b^2$, qualquer silêncio `(0, 0)` implica automaticamente $2^{(N-1)/2} \equiv \left(\frac{2}{N}\right) \pmod N$ e $2^{N-1} \equiv 1 \pmod N$.

Entre todos os ~82.016 compostos ímpares abaixo de `200.000`, apenas **2** permanecem silenciosos em $r = 8$ (`15.841` e `162.401`, seletividade de **99,9976%**).

---

## 4. Evolução 1 · Escada de Órbitas Ortogonais Anti-Carmichael (`observeOrbits`)

Quando o anel $r = 8$ entra em ressonância `(0, 0)`, o sistema verifica se $N$ é quadrado perfeito e escolhe na sequência alternada de Selfridge ($D = (-1)^{(m-1)/2} m$ com $m \ge 5$ não quadrado) o primeiro discriminante com símbolo de Jacobi $\left(\frac{D}{N}\right) = -1$ e $Q = (1 - D)/4$, avaliando no anel ortogonal $R_D = \mathbb{Z}_N[X]/(X^2 - X + Q)$ a ação do automorfismo de Frobenius:

$$X^N \equiv 1 - X \pmod{X^2 - X + Q, N}.$$

**Verificação exaustiva empírica:**
- De `3` até `200.000` (`82.016` compostos ímpares): **`0` falsos negativos em primos e `0` compostos sobreviventes (`100%` de detecção!)** — incluindo a captura imediata dos números de Carmichael `15.841`, `162.401` e `663.805.468.801`.

---

## 5. Evolução 2 · Extração Direta de Fatores pelo Defeito da Órbita (`extractDefectFactor`)

Sempre que um composto $N = p \cdot q$ preserva a simetria do anel módulo $p$ mas falha módulo $q$, os resíduos de defeito $(u, v)$ em $r = 8$, $(u_D, v_D)$ em $R_D$ ou as células não nulas em $\Phi_r(X)$ carregam $p$ como divisor próprio. O cálculo imediato de $\operatorname{mdc}(\text{defeito}, N)$ extrai fatores não triviais sem nenhum laço adicional:
- Em varredura até `200.000`, **70,0% (`57.419 / 82.016`)** dos compostos tiveram fator extraído diretamente no defeito da órbita;
- Caso emblemático: **`N = 1.022.117 = 1.009 × 1.013`** exibe todas as 48 células de Pascal em zero, mas a órbita $r = 8$ extrai o fator **`1.013`** via MDC em **`0,037 ms`**; **`N = 663.805.468.801`** tem fator **`138.264.001`** extraído na órbita $R_D$ ($D = -7$) em **`0,261 ms`**.

---

## 6. Evolução 3 · Anel Ciclotômico Irredutível $\Phi_r(X)$, Cota Exata de Lenstra & Pares Recíprocos

Para provas determinísticas incondicionais sem dependência de GRH, o método `'ciclotomico'` substitui $X^r - 1$ pelo polinômio ciclotômico irredutível $\Phi_r(X) = 1 + X + \dots + X^{r-1}$ ($r$ primo):

1. **Cota Combinatória de Lenstra–Bernstein (exata em `BigInt` / `BigDyn`):**  
   Dado $t = \operatorname{ord}_r(N)$, para todo divisor múltiplo $t_1 \mid (r - 1)$ com $t \mid t_1$, define-se $a_{\text{box}} = \lfloor \sqrt{t_1} \rfloor$ e $b_{\text{box}} = \lfloor t_1 / (a_{\text{box}} + 1) \rfloor$, buscando o menor $c$ tal que:
   $$\binom{t_1 + c - 1}{t_1 - 1} > N^{a_{\text{box}} + b_{\text{box}}}.$$
   Isso elimina a exigência rígida $\operatorname{ord}_r(N) > (\log_2 N)^2$, reduzindo o tamanho do anel $r$ em até **20×–50×** (ex.: em $M_{61}$, $r$ cai de **`3.733`** para **`167`**).
2. **Simetria de Pares Recíprocos ($\tau: X \mapsto X^{-1}$):**  
   Preserva a invariância de $\Phi_r(X)$ pois $\Phi_r(X^{-1}) = X^{-(r-1)}\Phi_r(X)$ para $r$ primo ímpar, certificando gratuitamente $(X + a^{-1})^N \equiv X^N + a^{-1} \pmod{\Phi_r(X), N}$ quando $a^{N-1} \equiv 1 \pmod N$, cortando o número de bases à metade sem dobrar $r$.

---

## 7. Evolução 4 e 5 · Paralelismo Heterogêneo & Resultados Medidos

- **Navegador (16 Web Workers):** `preparePolynomialJob` + `runPolynomialShard` certificam $M_{31} = 2.147.483.647$ em **`758 ms`** (vs `2.978 ms` em 1 núcleo) no anel $\Phi_{89}$.
- **Motor Nativo Rust + GPU CUDA PTX (`--automato`):** o kernel `automato_cyclotomic_u64` executa a exponenciação cíclica com aritmética de Montgomery 64-bit e redução simétrica em shared memory na RTX 3070:

| Alvo Primo | Bits | Anel AKS Clássico | Anel Ciclotômico $\Phi_r$ | Verificação Polinomial (GPU PTX) | Verificação Polinomial (CPU 16T) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`65.537`** | 17 | $r = 311$ | $r = 23$ (`291` bases) | `0,2691 s` | **`0,0025 s`** |
| **`2.147.483.647` ($M_{31}$)** | 31 | $r = 971$ | $r = 47$ (`2.703` bases) | `0,2128 s` | **`0,1058 s`** |
| **`1.099.511.627.791`** | 41 | $r = 1.697$ | $r = 71$ (`5.482` bases) | **`0,2756 s`** | `0,5311 s` |
| **`2.305.843.009.213.693.951` ($M_{61}$)** | **61** | $r = 3.733$ | **$r = 167$ (`14.488` bases)** | **`1,9853 s`** (`2,870 s` total) | `9,9813 s` (`5,03×` mais lento) |

---

## 8. Ponte para Criptoanálise RSA · Órbita Quadrática $R_D$ e Método $p + 1$ de Williams (`v6.2.0`)

A mesma estrutura de extensão quadrática $R_D = \mathbb{Z}_N[X]/(X^2 - P X + 1)$ (discriminante $\Delta = P^2 - 4$) generaliza a órbita para o **Estágio 1 + Estágio 2 (roda $D = 210$) de Williams ($p + 1$)** e é executada em paralelo antes do crivo `SIQS` no motor nativo (`MontWide` até 2048 bits) e no laboratório web multi-*worker*:

- **Cadeia de Lucas sem divisão (`V_k(P, 1)`):** para todo fator primo $p \mid N$ com $\left(\frac{P^2 - 4}{p}\right) = -1$ e $p + 1$ suave até $B_1$ (ou com um último primo em $(B_1, B_2]$), tem-se $V_E(P, 1) \equiv 2 \pmod p$, revelando $\operatorname{mdc}(V_E - 2, N) = p$ em fração de segundo.
- **Escopo algébrico honesto:** em chaves RSA fortes geradas com primos aleatórios de $p \pm 1$ não-suaves, o pré-golpe verifica $P \in \{5, 7, 11, 13, 17, 19\}$ e Pollard $p - 1$ em poucos milissegundos (`~20 ms` em 256 bits) e transfere o restante ao `SIQS v6`; em chaves estruturadas ou fracas com $p + 1$ suave, a própria órbita $R_D$ fatora em milissegundos:

| Alvo RSA ($p+1$ suave, teste cego sobre $N$) | Rust `MontWide` (16T Paralelo) | Navegador / Node (`shor.mjs`) |
| :--- | :---: | :---: |
| **RSA 256 bits** (`77` dígitos) | **`6,32 ms`** (`P = 11`) | **`7,2 ms`** (`P = 5`) |
| **RSA 512 bits** (`154` dígitos) | **`15,33 ms`** (`P = 13`) | **`67,7 ms`** (`P = 7`) |
| **RSA 1024 bits** (`308–309` dígitos) | **`53,14 ms`** (`P = 13`) | **`127 ms`** (`7` Workers UI) / `265,9 ms` (`1T` Node) |

---

## 9. Extensão Determinística Incondicional em Grande Escala (`rust-cyclotomic/` · `v3 + ECPP`)

Para levar a certificação incondicional (sem GRH) além da faixa polinomial de `64 bits` com auditoria independente e *zero crates* externas, o módulo dedicado [`../rust-cyclotomic/`](../rust-cyclotomic/README.md) estende a mesma filosofia em camadas:

### 9.1. Cota Combinatória Assimétrica em $\Phi_r(X)$ (`phi-opt`)
No Pilar A (`src/aks_cyclotomic.rs`), o primo ciclotômico $r \le 4.099$ deixa de sofrer tetos artificiais e explora o fato de que todo composto $N$ possui um divisor primo $p < \sqrt{N}$. Combinando pares recíprocos ($\tau: X \mapsto X^{-1}$) com a cota assimétrica:

$$\binom{t_1 + c_{\text{units}} - 1}{t_1 - 1}^2 > N^{2a + b}$$

o custo cai drasticamente: $2^{31}-1$ é certificado em **`510,2 ms`** (**17,2×** mais rápido que `aks` clássico em `8,80 s`), e o primo de 64 bits $2^{64}-59$ recebe prova incondicional em **`55,37 s`**.

### 9.2. APR-CL por Somas de Jacobi em $\mathbb{Z}_N[\zeta_{p^k}]$
O Pilar B (`src/aprcl.rs`) implementa o teste determinístico de Adleman–Pomerance–Rumely e Cohen–Lenstra em anéis ciclotômicos $\mathbb{Z}_N[\zeta_{p^k}]$ sobre `T_TABLE` (> `4.362 bits`). Com arena bump `CycScratch` *zero-alloc*, Karatsuba em dois níveis, *Lazy Montgomery* (*single-REDC*), janela deslizante 5-bit e Passo 5 paralelo via `BarrettCtx` (**1,72×–3,79×** sobre `MontCtx + from_mont_into`) + CRT, o motor certifica incondicionalmente até **`2^4096 - 2549` (1.234 dígitos decimais)** em **`132,29 s`** (`jacobi = 113,55 s` [86%], `step5 = 18,55 s` [14%]).

### 9.3. Certificação Compacta ECPP (Atkin–Morain / Goldwasser–Kilian)
O Pilar C (`src/ecpp.rs` + `src/hilbert_table.rs`) utiliza **420 polinômios de classe de Hilbert verificados** ($h(D) \in \{1..8\}$, construídos via Dedekind–Weber a 360 dígitos com erro máximo $8,976 \times 10^{-215}$), resolvendo a decomposição de Cornacchia $4N = u^2 + |D|v^2$ para encontrar curvas elípticas com multiplicação complexa de ordem $m = k \cdot q$ e $q > (N^{1/4} + 1)^2$. Na `v8.0.0`, a triagem em lote foi expandida de `100.000` para **`250.000`** (em runtime, zero bytes extras no `.wasm`), com Fase 2 equipada com pré-filtro **Pollard $p-1$ ($B_1 = 1.500$)** e **Pollard rho adaptativo** (`12.000` iterações para `bits >= 768`). O resultado é uma cadeia recursiva $O(\log N)$ cuja base $< 2^{64}$ é fechada via APR-CL, gerando certificados JSON compactos auditáveis em milissegundos — em **`1.024 bits`**, `prime_1024b_ecpp.json` (`39,61 KB`) é verificado em **`44,27 ms`** (**19,7× mais rápido** que o `--verify` do APR-CL em `871,84 ms`).

### 9.4. Compilação WebAssembly Multi-Worker (`dist/cyclotomic.wasm` · `453,1 KB`)
Na interface Web **`v8.1.0`**, o mesmo núcleo *zero-crate* é compilado para `wasm32-unknown-unknown` com `opt-level = "s"` e tabela de Hilbert **binária** (**`463.949 B` / `453,1 KB`**, `-14,5%` vs `v8.0.0` e `-27,6%` vs o build inicial) e executado diretamente no navegador **sem `SharedArrayBuffer`, sem COOP/COEP e sem servidor**, com **`WebAssembly.Module` compilado 1 única vez** e compartilhado via `postMessage`:

- **Particionamento LPT de APR-CL no navegador (`wasm_aprcl_plan` → `wasm_aprcl_jacobi_chunk` → `wasm_aprcl_finalize`):** distribui as somas de Jacobi em *round-robin* entre até 12 *Web Workers*, reduzindo **`2¹⁰²⁴ − 105`** de `13,2 s` (1 thread) para **`2,3–2,6 s`** (**`~5×+`** de ganho real), com barra de progresso ao vivo via `env.on_progress`, telemetria real via `env.now_ms` e validação completa de invariantes na finalização.
- **ECPP acelerado & Auditoria paralela (`wasm_verify_ecpp_chunk` + `wasm_verify_aprcl_chunk`):** `2²⁵⁶ − 189` provado em **`331 ms`** no navegador (**~3,3×** mais rápido que `1,1 s` da `v8.0.0`); `1.024b ECPP` (`39,6 KB`, 34 curvas CM) verificado em **`258 ms`** (8 *Web Workers*, tamper **`18 ms`**, `FALHA no passo ECPP 0`), `256b APR-CL` em **`75 ms`** (8 *Web Workers*, tamper **`13 ms`**) e `M₃₁ phi-opt` em **`138 ms`** (tamper **`13 ms`**).

> **Resultados completos, microbenchmarks e tabela de certificados:** consulte [`relatorio_certificacao_ciclotomica_rust.md`](relatorio_certificacao_ciclotomica_rust.md) e [`../rust-cyclotomic/README.md`](../rust-cyclotomic/README.md).

### 9.5. Salto `v9.0.0`: `1.638` Discriminantes (Hilbert + Weber), `Toom-3`/`Goldilocks NTT`, `T_TABLE` `8.278b` e Formas Especiais
Na **`v9.0.0`**, o motor `rust-cyclotomic` (`dist/cyclotomic.wasm`: **`796,7 KB`** raw / `445,5 KB` gzip-9 / `400,6 KB` brotli-11, **`18` exports**) estendeu todas as frentes:
- **Aritmética (`bigint.rs`):** `MontCtx` em pilha até `8.192b` (`k ≤ 128`), `BarrettCtx` até `6.144b` (`k ≤ 96`), **Toom-Cook 3-way** (`TOOM3_THRESHOLD = 48`) e **Goldilocks NTT exato** (`P = 2^64 - 2^32 + 1`, `g = 7`, `NTT_THRESHOLD = 384`, `2,3×` em `k = 512`).
- **APR-CL (`aprcl.rs`):** `T_TABLE` até **`t = 245.044.800`** (`e(t) = 4.139b`, **`e(t)² = 8.278 bits > 8.192b`**) e Passo 5 paralelo fatiado em Wasm (`1.024b` em **`632,2 ms`** `12t`; `2.048b` em **`8,54 s`** `12t` / `--verify` **`7,57 s`**).
- **ECPP (`ecpp.rs` + `weber_table.rs`):** **`1.638` discriminantes** (`420` Hilbert + **`1.218` Weber** em ZigZag+LEB128 **`212,5 KB`**, `1.449/1.449` aprovados por curva real), `EcScratch` zero-alloc e **ECM Estágio 1** (Montgomery XZ-only, Suyama) — **`1.024b` em `5,1 s`** (**`4,4×`** vs `v8.1.0`) e **`2.048b` (`2²⁰⁴⁸ − 1557`) em `197,8 s`** (`141,0 KB` JSON, **`223,6 ms`** verify nativo / **`5,88 s`** 1t Wasm).
- **Formas Especiais (`special.rs`):** **Mersenne (Lucas–Lehmer)**, **Proth**, **Pépin (Fermat)** e **Rödseth LLR** com certificados `method: "special"` — **`M₁₉₉₃₇` (`6.002` dígitos) em `1,25 s` nativo / `2,27 s` Wasm** (`6,1 KB` JSON) e **`M₄₄₄₉₇` (`13.395` dígitos) em `36,56 s` nativo**.
