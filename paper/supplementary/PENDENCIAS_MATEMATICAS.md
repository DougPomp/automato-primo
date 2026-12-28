# Pendências Matemáticas e Itens Fora do Escopo Editorial

Este documento registra: (1) **tópicos presentes no repositório que foram explicitamente excluídos do escopo central** do manuscrito científico de visualização e certificação determinística de primalidade, e (2) **lacunas de demonstração formal ou validação independente** que exigem revisão matemática especializada antes de eventual submissão definitiva a periódico revisado por pares.

> **Regra editorial aplicada ao manuscrito (`paper/`):** nenhuma afirmação empírica, heurística, slide ou medição isolada deve ser promovida a teorema demonstrado. Cada item abaixo deve permanecer classificado apenas como contexto, observação empírica ou trabalho futuro.

---

## 1. Módulos e Alegações Fora do Escopo do Manuscrito de Primalidade

Os tópicos abaixo existem no repositório (`rust-siqs/`, `dist/shor.mjs`, `dist/webgpu_sieve.mjs`, `dist/wasm_sieve.mjs`, relatórios técnicos e apresentações), mas **não** são desenvolvidos, completados, validados ou aperfeiçoados no manuscrito acadêmico:

| Tópico / Módulo | Onde aparece no repo | Por que fica fora do escopo |
| :--- | :--- | :--- |
| **Extração de fatores por defeito via MDC** (`70,0%` em `< 200.000`) | `dist/engine.mjs`, `rust-cyclotomic/src/orbits.rs`, `teoria_aneis_orbitas_automato_primo.md` §5 | Tratado apenas como **observação empírica contextual** na Camada 3; não há teoria de probabilidade/análise assintótica formalizada para taxas gerais de fatoração. |
| **Pré-golpe Williams $p + 1$ e Pollard $p - 1$ (`MontWide`)** | `rust-siqs/src/main.rs`, `dist/shor.mjs`, `teoria_aneis_orbitas_automato_primo.md` §8 | Método de fatoração (suavidade de $p \pm 1$), distinto do problema de certificação determinística de primalidade. |
| **Crivo Quadrático Auto-Inicializável (`SIQS v6`, CUDA PTX, Bucket-SRAM, 3LP, Micro-ECM, Clique, Block Lanczos)** | `rust-siqs/`, `dist/webgpu_sieve.mjs`, `dist/wasm_sieve.mjs`, `relatorio_evolucao_siqs_v1_a_v6.md` | Engenharia de fatoração de inteiros (incluindo RSA-100), merecendo artigo independente caso o autor deseje publicá-la. |
| **Empacotamento RSA multi-byte com *salt* e simulação QFT (Shor)** | `dist/shor.mjs`, `dist/app.mjs` | Recurso pedagógico comparativo na aba `RSA & Shor`; apenas citado brevemente como contexto didático. |

---

## 2. Lacunas de Demonstração Formal (Revisão Matemática Especializada)

1. **Escada ortogonal `r = 8 × R_D` além de `200.000`:**
   - **Estado atual:** varredura exaustiva verificou `0 / 82.016` compostos ímpares sobreviventes abaixo de `200.000` (`dist/engine.mjs` / `checks/math.mjs`).
   - **Pendência:** não há prova de ausência de pseudoprimos conjuntos para $N > 200.000$, nem caracterização algébrica explícita da relação exata com testes combinados de Baillie–PSW (Baillie & Wagstaff, 1980; Pomerance, Selfridge & Wagstaff, 1980). No manuscrito, deve ser relatado estritamente como **evidência experimental em $[3, 200.000]$**.

2. **Cota combinatória assimétrica e não-colisão de pares recíprocos em `phi-opt`:**
   - **Estado atual:** implementada em `rust-cyclotomic/src/aks_cyclotomic.rs` com primo irrestrito $r \le 4.099$, explorando $p < \sqrt{N}$ via $\binom{t_1 + c_{\text{units}} - 1}{t_1 - 1}^2 > N^{2a+b}$ e automorfismo $\tau: X \mapsto X^{-1}$.
   - **Pendência:** redigir uma demonstração formal completa e autocontida (lema a lema) ligando a cota implementada aos teoremas de Lenstra–Bernstein / Agrawal–Kayal–Saxena, incluindo prova rigorosa de ausência de colisão de bases módulo qualquer divisor primo $p \mid N$ sem depender de premissas implícitas.

3. **Exactness e margem de erro da NTT de Goldilocks de 1 primo (`bigint.rs`):**
   - **Estado atual:** `P = 2^64 - 2^32 + 1`, raiz primitiva `g = 7`, dígitos de `16` bits, `NTT_THRESHOLD = 384`, comprimento máximo documentado $L \le 2^{20}$.
   - **Pendência:** formalizar a desigualdade exata de teto para cada produto intermediário (incluindo o caso de todos os dígitos iguais a `2^{16}-1` e o comprimento real $L$ atingido em `mul_raw_limbs`/`sqr_raw_limbs`), demonstrando ausência de *overflow* módulo $P$.

4. **Verificação formal da extensão de `T_TABLE` em `aprcl.rs` até `t = 245.044.800`:**
   - **Estado atual:** testes unitários validam $e(t)^2 = 8.278 > 8.192$ bits e `max_deg = 32`, e a verificação independente de Passo 5 suporta fatiamento (`step5_ranges`).
   - **Pendência:** documentar formalmente a prova de correção de todos os casos de borda da tabela `T_TABLE` (especialmente pares $(p, k, q)$ com $p = 2, k \ge 3$ e condição $s = v_2(e(t))$), bem como a invariância da decomposição CRT em paralelo.

5. **Validação algébrica independente dos `1.218` polinômios de classe de Weber (`weber_table.rs`):**
   - **Estado atual:** `1.449/1.449` candidatos passaram em teste empírico contra um primo CM real $p > 10^{12}$ ($4p = u^2 + |D|v^2$), fatoração completa em $h(D)$ raízes em $\mathbb{F}_p$, conversão $w \mapsto j$ e ordem da curva/twist $(p + 1 \pm u)P = \mathcal{O}$.
   - **Pendência:** embora a **correção** de qualquer certificado ECPP emitido seja garantida independentemente por `verify_ecpp_step`, falta comparação cruzada independente dos coeficientes inteiros em $\mathbb{Z}[X]$ contra bases canônicas publicadas (ex.: PARI/GP / CM / Enge) para atestar minimalidade/irredutibilidade sobre $\mathbb{Q}$ e completude exata de $h(D)$ em todos os `1.218` discriminantes.

6. **Completude/terminação das heurísticas de busca em `ecpp.rs`:**
   - **Estado atual:** `find_root_mod_p` (com `a in 1..128` e recursão em fatoração), twists fixos para $d \in \{-3, -4\}$ e `x_try in 1..128` foram validados até `2.048` bits (`prime_2048b_ecpp.json`, `71` etapas).
   - **Pendência:** explicitar que essas buscas são **heurísticas de geração** (sem garantia teórica de cobertura completa para todo primo ou grau até `72`), distinguindo-as rigorosamente da **correção determinística do verificador** (`verify_ecpp_cert`).

7. **Especificação formal do formato `automato-primo-cert-v1` e do parser JSON estrito (`cert.rs`):**
   - **Estado atual:** validado por bateria adversarial (`PoC4–PoC8`, bases duplicadas, chaves duplicadas, `step5_ranges`, cadeia quebrada, adulteração nos 4 schemas).
   - **Pendência:** formalizar a gramática exata aceita (escapes Unicode, inteiros máximos, profundidade máxima de aninhamento, ausência de *whitespace*/BOM inesperado) e compará-la a uma implementação de referência independente (ex.: Python/PARI/GP).

---

## 3. Pendências de Reprodutibilidade Experimental

1. **`APR-CL 2^{4096} - 2549` completo na `v9.0`:** a execução em `12` threads foi interrompida em `180 s` (estimativa `~3–4 min`); requer medição completa controlada (comparando com os `132,29 s` obtidos em `v3` com `16` threads, registrando throttling térmico/carga).
2. **Certificado `M_{44497}` (`special`):** tempo nativo medido (`36,56 s`), porém o certificado JSON correspondente ainda não foi incluído em `dist/certs/` nem verificado em `checks/cyclotomic.mjs`.
3. **Script único de reprodução (`bench_repro.{ps1,sh}`):** inexistente no repositório; recomendável para gerar JSON único de metadados de hardware, versões de compilador e tempos tabulados.
4. **Replicação multi-arquitetura e comparação *head-to-head*:** todas as medições foram feitas em um único notebook Windows (`i7-11800H`, `31,7 GB` RAM); faltam medições independentes em Linux x86\_64 / ARM64 e benchmarks padronizados frente a `Primo`, `PARI/GP` e `FLINT`.
