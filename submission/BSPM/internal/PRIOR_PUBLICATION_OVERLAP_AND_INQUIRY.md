# Análise de Materiais Públicos Anteriores, Sobreposição e Rascunho de Consulta Prévia ao Editor

**Data:** 29 de dezembro de 2026  
**Status atual:** **nenhuma revista escolhida**; **AMS descartada** (`Withdrawn` preservado); **BSPM mantido apenas como referência de contingência** (transferência automática de copyright conflita com o desejo do autor de manter titularidade do artigo). Editor e seção permanecem **indefinidos**. **Nenhuma mensagem foi enviada a nenhum editor.**

---

## 1. Inventário e Distinção Clara dos Materiais Públicos Anteriores

| Material | Identificador / Local | Tipo Real | É artigo revisado por pares? |
| :--- | :--- | :--- | :--- |
| **Autômato Primo `v9.0.1`** | Zenodo DOI `10.5281/zenodo.25724652` (Concept `10.5281/zenodo.25724651`, 28/12/2026) | Depósito de **Software** | **NÃO** |
| **Repositório GitHub** | `https://github.com/DougPomp/automato-primo` | Código-fonte + documentação técnica | **NÃO** |
| **Aplicação Web** | `https://dougpomp.github.io/automato-primo/` | Demonstração interativa em navegador | **NÃO** |
| **Relatórios em `artefatos/*.md`** | `teoria_aneis_orbitas_automato_primo.md`, `relatorio_certificacao_ciclotomica_rust.md`, etc. | Relatórios técnicos públicos | **NÃO** |
| **Apresentações em slides** | `Apresentacao_Foco_Automato_Primo.pdf` (`15` págs), `Apresentacao_Automato_Primo.pdf` (`14` págs) | Material de divulgação técnica | **NÃO** |
| **Manuscrito preliminar em `paper/`** | Branch pública/PR #1 `docs/scientific-manuscript` (`Automato_Primo_EN.pdf`, `Automato_Primo_PT.pdf`) | Manuscrito científico / rascunho não publicado | **NÃO** |
| **Submissão à *Mathematics of Computation* (AMS)** | `261228-Pompemayer` → **`261228-Pompermayer`** | Submissão inicial de 2 páginas em português (**status: `Withdrawn`** em 29/12/2026 — AMS publica apenas em inglês ou francês) | **NÃO** (sem bloqueio ético ativo) |

---

## 2. Histórico AMS Encerrado (Sem Bloqueio de Submissão Simultânea Ativa)

As normas oficiais do BSPM (e da AMS/COPE) estabelecem expressamente:

> *"The manuscript described has not been published before; The manuscript is not under consideration for publication elsewhere."*

A submissão inicial de 2 páginas em português sobre o *Autômato Primo* à revista ***Mathematics of Computation*** (AMS) passou pelo seguinte histórico completo (preservado para transparência):
1. Registrada originalmente sob o identificador **`261228-Pompemayer`**.
2. Corrigida pela equipe editorial da AMS para **`261228-Pompermayer`**.
3. Encerrada com status **`Withdrawn`** (29/12/2026), pois a AMS informou que publica artigos **apenas em inglês ou francês**.

Portanto, **NÃO existe mais submissão ativa simultânea** em outro periódico revisado por pares. O bloqueio ético de dupla submissão foi removido; recomenda-se apenas manter menção transparente a esse histórico encerrado nos comentários ao editor ao realizar uma nova submissão (em **inglês** para a AMS MCOM, ou ao BSPM).

---

## 3. Avaliação de Sobreposição Textual (*Crossref Similarity Check*)

O BSPM utiliza **Crossref Similarity Check**. Deve-se esperar sinalização automática de similaridade nos seguintes pontos legítimos (todos de autoria do próprio pesquisador, devidamente citáveis na versão identificada):
- **Nomenclaturas, tabelas de tempos e especificações técnicas** já publicadas em `README.md`, `rust-cyclotomic/README.md`, `artefatos/teoria_aneis_orbitas_automato_primo.md` e `artefatos/relatorio_certificacao_ciclotomica_rust.md`.
- **Enunciados elementares e provas** já esboçados nos relatórios técnicos do repositório (`\binom{N}{k}`, período $48!$, isomorfismo $\mathbb{Z}_N[\sqrt{2}]$).
- **Rascunhos da branch `docs/scientific-manuscript` (`paper/`):** caso o PR #1 ou a branch seja pública e indexada por buscadores/repositórios antes da submissão, pode gerar alta coincidência literal. Isso deve ser explicado com transparência em *Comments to the Editor* — **jamais** se deve adulterar o texto para "driblar" detectores de similaridade.

---

## 4. Rascunho de Consulta Prévia ao Editor (NÃO ENVIADO)

Use este rascunho genérico **somente se desejar** consultar previamente os editores de um futuro periódico compatível (editor e seção indefinidos até escolha futura) **antes** de efetuar qualquer submissão.

```text
Subject: Pre-submission inquiry — Mathematical software manuscript ([Section undefined]) — Autômato Primo

Dear Editors ([Target journal and editor undefined until a compatible venue is chosen]),

I am writing to make a brief pre-submission inquiry regarding a manuscript titled:
"Autômato Primo: An Interactive Computational Environment for Visualization and
Reproducible Primality Certification in Web Browsers" (16 pages approx., English).

The manuscript documents a zero-dependency Rust/WebAssembly environment combining
four-layer algebraic primality screening, unconditional deterministic provers
(phi-opt, APR-CL, Hilbert+Weber ECPP, and special-form tests), and independently
auditable JSON primality certificates, explicitly distinguishing established classical
theorems from implementation notes, bounded empirical evidence, and open formal gaps.

Before considering any submission, I would appreciate clarification on four points:
1. Section suitability: Which section would best fit this manuscript?
2. Prior public software & documentation: The software (v9.0.1) is archived on Zenodo
   (DOI: 10.5281/zenodo.25724652, Software type, not peer-reviewed) and hosted on GitHub
   with technical reports and slide decks. Is a manuscript consolidating and documenting
   that software compatible with your prior-publication and similarity policies?
3. LaTeX template & MSC version: Is standard amsart with amsplain references and
   MSC 2020 acceptable for initial review?
4. Copyright & article ownership: The author wishes to RETAIN copyright/ownership of
   the article itself (no copyright transfer/assignment is assumed), while the companion
   source code remains under its source-available non-commercial license (non-commercial
   uses permitted, prior written agreement for commercial use, mandatory citation whenever
   third parties use the creation). Does your journal allow publication without
   transferring copyright of the article?

(Note: An earlier 2-page Portuguese manuscript submitted to Mathematics of Computation
(AMS) — initially 261228-Pompemayer, corrected by AMS to 261228-Pompermayer — is now
Withdrawn because AMS accepts only English or French. AMS has been discarded as a target
venue, and there is no active simultaneous submission to any other journal.)

Thank you very much for your time and guidance.

Sincerely,
Douglas Pompermayer
Independent Researcher — Louveira, São Paulo, Brazil
ORCID: https://orcid.org/0009-0005-0398-3895
E-mail: contatoinfomega@gmail.com
```
