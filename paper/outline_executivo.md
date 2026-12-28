# Outline Executivo — Artigo Científico do Autômato Primo

**Versão de referência do software:** `v9.0.1`  
**Autor:** Douglas Pompermayer (*Pesquisador Independente*)  
**ORCID:** [`0009-0005-0398-3895`](https://orcid.org/0009-0005-0398-3895)  
**Repositório:** [`github.com/DougPomp/automato-primo`](https://github.com/DougPomp/automato-primo)  
**Demonstração Online:** [`dougpomp.github.io/automato-primo`](https://dougpomp.github.io/automato-primo/)  
**DOI (Software — Zenodo):** [`10.5281/zenodo.25724652`](https://doi.org/10.5281/zenodo.25724652)  
**Data:** 28 de dezembro de 2026

> *Nota de transparência acadêmica:* O DOI do Zenodo identifica de forma persistente o depósito da versão `v9.0.1` do software; ele **não** constitui revisão por pares, certificação de originalidade ou endosso científico. O manuscrito descritivo encontra-se em avaliação editorial preliminar e ainda não foi publicado.

---

## Títulos Oficiais

- **Português:** *Autômato Primo: um ambiente computacional interativo para visualização e certificação reproduzível de primalidade em navegadores web*
- **English:** *Autômato Primo: An Interactive Computational Environment for Visualization and Reproducible Primality Certification in Web Browsers*

---

## Resumo (PT)

Apresentamos o **Autômato Primo**, um ambiente computacional interativo de código-fonte disponível voltado à visualização pedagógica e à certificação determinística e reproduzível de primalidade diretamente em navegadores web modernos, sem instalação ou servidor de retaguarda. O sistema organiza a análise de primalidade em uma cascata de quatro camadas com demarcação epistêmica explícita: (1) inspeção dos primeiros resíduos binomiais de Pascal $\binom{N}{k} \bmod N$; (2) dobramento no anel primário $r = 8$ ($\mathbb{Z}_N[\sqrt{2}]$); (3) anel quadrático ortogonal $R_D$ com símbolo de Jacobi $(D/N) = -1$ e extração imediata de fatores via $\gcd$ no defeito da órbita; e (4) certificação determinística incondicional. O núcleo matemático (`rust-cyclotomic`) foi escrito em Rust puro sem dependências externas e compilado para WebAssembly (`796,7 KB` bruto; `447,3 KB` gzip; `18` *exports*; sem `SharedArrayBuffer`). Ele integra aritmética própria de quatro níveis (*Schoolbook* → Karatsuba → Toom-Cook 3-way → NTT exato de Goldilocks módulo $2^{64}-2^{32}+1$), **APR-CL** com $e(t)^2 = 8.278$ bits, **ECPP** com `1.638` discriminantes verificados (`420` polinômios de Hilbert + `1.218` polinômios de classe de Weber compactados em ZigZag+LEB128 em `212,5 KB`) e ECM Estágio 1, provador ciclotômico otimizado (`phi-opt`), e certificadores determinísticos para formas especiais (**Lucas–Lehmer**, **Proth**, **Pépin** e **Rödseth LLR**). Todas as provas incondicionais produzem certificados JSON auditáveis no esquema `automato-primo-cert-v1`, revalidados localmente com proteção contra adulteração de 1 dígito nos 4 esquemas. Em experimentos reais (`v9.0.0`/`v9.0.1`), o navegador certifica `2¹⁰²⁴ − 105` em `2,4 s` e `2²⁰⁴⁸ − 1557` em `24,2 s` via APR-CL (12 Web Workers), `2⁵¹² − 569` em `2,9 s` via ECPP multi-worker, e `M₁₉₉₃₇` (`6.002` dígitos) em `2,4 s`, além de auditar o certificado ECPP de `2.048 bits` (`71` etapas, `141,0 KB`) em `5,3 s` (8 Web Workers) e `223,6 ms` no binário nativo.

## Abstract (EN)

We present **Autômato Primo**, an interactive, source-available computational environment for visual exploration and reproducible deterministic primality certification directly inside modern web browsers, requiring neither local installation nor server-side computation. The platform structures primality analysis as a four-layer cascade with explicit epistemic boundaries: (1) inspection of leading Pascal binomial residues $\binom{N}{k} \bmod N$; (2) folding onto the primary ring $r = 8$ ($\mathbb{Z}_N[\sqrt{2}]$); (3) an orthogonal quadratic ring $R_D$ with Jacobi symbol $(D/N) = -1$ and immediate factor extraction via greatest common divisor ($\gcd$) on orbit defects; and (4) unconditional deterministic certification. The core engine (`rust-cyclotomic`) is implemented in zero-dependency Rust and compiled to pure WebAssembly (`796.7 KB` raw; `447.3 KB` gzip; `18` exports; no `SharedArrayBuffer` / COOP–COEP headers required). It features a four-tier arbitrary-precision arithmetic stack (schoolbook → Karatsuba → Bodrato Toom-Cook 3-way → exact single-prime Goldilocks NTT modulo $2^{64}-2^{32}+1$), **APR-CL** with $e(t)^2 = 8{,}278$ bits, **ECPP** combining `1,638` verified discriminants (`420` Hilbert + `1,218` Weber class polynomials compressed with ZigZag+LEB128 in `212.5 KB`) with Stage-1 ECM, an asymmetric cyclotomic prover (`phi-opt`), and deterministic special-form provers (**Lucas–Lehmer**, **Proth**, **Pépin**, and **Rödseth LLR**). Every unconditional verdict emits a portable JSON certificate (`automato-primo-cert-v1`) verified independently client-side against single-digit tampering and malformed-JSON attacks across all four proof schemas. On real `v9.0.0`/`v9.0.1` benchmarks, the live browser certifies `2¹⁰²⁴ − 105` in `2.4 s` and `2²⁰⁴⁸ − 1557` in `24.2 s` via 12-worker APR-CL, `2⁵¹² − 569` in `2.9 s` via 12-worker ECPP, and `M₁₉₉₃₇` (`6,002` digits) in `2.4 s`, while auditing a 71-step `2,048`-bit ECPP certificate (`141.0 KB`) in `5.3 s` (8 workers) and `223.6 ms` natively.

---

## Estrutura do Manuscrito (8 Seções)

| Seção | Conteúdo & Evidência | Figuras / Tabelas |
| :--- | :--- | :--- |
| **1. Introduction** | Lacuna entre provadores CLI tradicionais e ferramentas web *zero-install*; foco em visualização, auditoria independente e honestidade epistêmica; 5 contribuições. | Fig. 1 (Arte conceitual matemática do Autômato Primo) |
| **2. Four-Layer Architecture & Epistemic Taxonomy** | Camadas Pascal → `r = 8` → `R_D` + MDC → certificação; `0 / 82.016` pseudoprimos de Carmichael sobreviventes (`< 200.000`); `70,0%` (`57.419/82.016`) fatorados via MDC no defeito. | Tabela 1 (Taxonomia epistêmica: Probabilístico vs. GRH vs. Incondicional) |
| **3. Zero-Dependency Rust Core & Multi-Worker Wasm** | Aritmética 4 níveis (`TOOM3_THRESHOLD = 48`, `NTT_THRESHOLD = 384`), stack `MontCtx` `k ≤ 128` e `BarrettCtx` `k ≤ 96`; `T_TABLE` até `t = 245.044.800` (`e(t)² = 8.278b`); `1.218` Weber validados em `1.449/1.449` curvas reais; `EcScratch` zero-alloc + ECM Estágio 1; `special.rs`; `1` único fetch `WebAssembly.Module` sem `SharedArrayBuffer`. | Tabela 2 (Crossovers empíricos Toom-3 vs. Goldilocks NTT e distribuição de `h(D)`) |
| **4. Reproducible Certificate Schema & Auditing** | Especificação de `automato-primo-cert-v1` (`ecpp`, `aprcl`, `phi-opt`, `special`), validação negativa `PoC4–PoC8`, cobertura contígua `step5_ranges`, validação de cadeia ECPP (`base ≤ 64b` APR-CL), parser `parseMathExpr` sem `eval` e contrato automático `25/25` Worker↔App. | Tabela 3 (Resumo dos 4 schemas JSON e invariantes de segurança) |
| **5. Interactive Visualization & Pedagogical Design** | Tour animado 4 etapas (`Como Funciona`), Radar Geométrico ao vivo, chips `.num-tip` para inteiros de 617–6.002+ dígitos, adulteração de 1 dígito em 1 clique e comparação didática RSA/Shor (`p+1` suave vs. semiprimos aleatórios). | — |
| **6. Empirical Evaluation & Reproducible Benchmarks** | Benchmarks reais nativo (`12t`, `rustc 1.100.1 --release`) vs. Wasm browser (`8–12` Workers); `4,4×` de speedup em `ECPP 1.024b` (`22,4 s → 5,1 s`); suíte CI (`23/23` lib + `27/27` bin, 8 certs, `checks/*.mjs`). | Tabela 4 (Tempos de prova & auditoria) · Tabela 5 (Tamanhos dos 8 certificados bundled) |
| **7. Related Work, Limitations & Epistemic Boundaries** | Comparação qualitativa honesta com **Primo**, **PARI/GP**, **FLINT**, **OpenPFGW** e ferramentas web educacionais; limites claros (não é recorde absoluto de 10.000+ dígitos; `APR-CL 4.096b` estimado em `~3–4 min` em `12t`). | Tabela 6 (Matriz comparativa de ecossistemas) |
| **8. Conclusion, Availability & Licensing** | Disponibilidade de código/artefatos, Zenodo DOI, ORCID, declaração clara de licença *source-available* não-comercial / reserva de patentes e distinção DOI ≠ revisão por pares. | — |

---

## Matriz de Veículos e Estratégia Editorial

> **⚠️ Regra Ética de Não-Dupla Submissão:** Como um manuscrito descritivo do Autômato Primo já foi submetido ao *Mathematics of Computation* (AMS) e encontra-se em checagem editorial preliminar, **não** submeta o mesmo manuscrito simultaneamente a outro periódico revisado por pares. Caso o *Mathematics of Computation* encerre a avaliação sem prosseguir (ex.: por escopo mais aplicado/software do que teoria pura), os alvos abaixo oferecem aderência excelente.

| Veículo | Foco | Compatível com licença não-comercial? | Observação |
| :--- | :--- | :--- | :--- |
| **Mathematics of Computation (AMS)** | Matemática computacional teórica e algorítmica | Sim (revisão editorial em curso) | Barra altíssima para novidades em *software*; ótimo feedback de escopo. |
| **arXiv (`cs.MS` / `math.NT`)** | Preprint aberto de *Mathematical Software* | **Sim** (arXiv permite declarar licença própria no repo) | Dá prioridade pública e citabilidade imediata (ver política de preprint do periódico alvo). |
| **ICMS** (*Int. Congress on Math. Software*) | Software matemático, reprodutibilidade e ferramentas | **Sim** | Excelente aderência ao recorte *Wasm + certificados auditáveis*. |
| **ISSAC** (*Software Presentation*) | Sistemas de álgebra computacional | **Sim** | Formato curto focado em demonstração e arquitetura. |
| **SoftwareX** (Elsevier) | Artigos de software científico reproduzível | Parcial (exige análise da cláusula comercial na aprovação) | Checar política exata de código-fonte antes de submeter. |
| **Cryptologia** / **PRIMUS** | Ensino e prática de criptografia / teoria dos números | **Sim** | Forte aderência à narrativa pedagógica das 4 camadas e honestidade epistêmica. |
| **SBSeg / CSBC** (Brasil) | Segurança e computação (trilha de ferramentas/demos) | **Sim** | Excelente vitrine nacional. |
| **JOSS** (*J. Open Source Software*) | Software open-source | **Não** (exige licença aprovada pela OSI, ex. MIT/Apache/BSD) | Incompatível com a licença atual *source-available* com reserva de patentes. |

---

## Checklist de Reprodutibilidade para Revisores

- [x] Tag versionada e imutável no GitHub (`v9.0.1`) e arquivamento persistente no Zenodo (`10.5281/zenodo.25724652`).
- [x] `CITATION.cff` padrão CFF 1.2.0 e `.zenodo.json` na raiz do repositório.
- [x] Zero dependências externas em `rust-cyclotomic/Cargo.toml` (`rustc 1.100.1`).
- [x] Testes automatizados em CI (`.github/workflows/ci.yml`): `cargo test --release`, `wasm32` check, `rust-siqs` check, `node --check` e 4 suítes `checks/*.mjs`.
- [x] 8 certificados JSON pré-gerados em `dist/certs/` e auditáveis tanto via CLI (`--verify`) quanto no navegador.
- [x] Contrato automático `25/25` entre mensagens emitidas por `worker.mjs` e ouvintes de `app.mjs`.
- [ ] Adicionar futuramente um script único `bench_repro.ps1` / `bench_repro.sh` que gere JSON de saída com CPU, `rustc --version`, `node --version` e tempos da Tabela 4 em uma única execução.
