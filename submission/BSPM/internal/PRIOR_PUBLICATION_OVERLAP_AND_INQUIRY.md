# Análise de Materiais Públicos Anteriores, Sobreposição e Rascunho de Consulta Prévia ao Editor

**Data:** 28 de dezembro de 2026  
**Finalidade:** Cumprir a política de transparência e *Crossref Similarity Check* do BSPM (Seção 8 da adequação editorial). **Nenhuma mensagem foi enviada ao editor.**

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
| **Submissão à *Mathematics of Computation* (AMS)** | ID oficial **`261228-Pompemayer`** (*preservado verbatim*) | **Submissão ativa a periódico revisado por pares** (e-mail enviado em 29/12/2026 pedindo correção para `Pompermayer` e substituição de 2p → 15p; resposta pendente) | Não publicado (**BLOQUEIO ÉTICO** abaixo) |

---

## 2. Alerta de Bloqueio Ético — Regra de Não-Dupla Submissão

As normas oficiais do BSPM estabelecem expressamente:

> *"The manuscript described has not been published before; The manuscript is not under consideration for publication elsewhere."*

Existe uma submissão ativa do *Autômato Primo* registrada na revista ***Mathematics of Computation*** (AMS) sob o identificador oficial **`261228-Pompemayer`** (**ATENÇÃO: não corrigir este identificador** — ele foi atribuído oficialmente pela revista e deve permanecer exatamente como recebido).

Em **29/12/2026**, foi enviado e-mail à AMS solicitando:
- a correção do sobrenome para **`Pompermayer`**; e
- autorização para substituir o documento inicial de 2 páginas pelo manuscrito completo de 15 páginas.

**A resposta editorial permanece pendente** (não declarar que a AMS já corrigiu o sobrenome). Por isso, **o presente manuscrito NÃO deve ser submetido ao BSPM enquanto a submissão na AMS não estiver formalmente encerrada** (por decisão editorial ou retirada por escrito solicitada pelo autor).

Submeter o mesmo artigo (ou versão substancialmente equivalente) a duas revistas simultaneamente configura infração às diretrizes éticas do COPE e das duas revistas.

---

## 3. Avaliação de Sobreposição Textual (*Crossref Similarity Check*)

O BSPM utiliza **Crossref Similarity Check**. Deve-se esperar sinalização automática de similaridade nos seguintes pontos legítimos (todos de autoria do próprio pesquisador, devidamente citáveis na versão identificada):
- **Nomenclaturas, tabelas de tempos e especificações técnicas** já publicadas em `README.md`, `rust-cyclotomic/README.md`, `artefatos/teoria_aneis_orbitas_automato_primo.md` e `artefatos/relatorio_certificacao_ciclotomica_rust.md`.
- **Enunciados elementares e provas** já esboçados nos relatórios técnicos do repositório (`\binom{N}{k}`, período $48!$, isomorfismo $\mathbb{Z}_N[\sqrt{2}]$).
- **Rascunhos da branch `docs/scientific-manuscript` (`paper/`):** caso o PR #1 ou a branch seja pública e indexada por buscadores/repositórios antes da submissão, pode gerar alta coincidência literal. Isso deve ser explicado com transparência em *Comments to the Editor* — **jamais** se deve adulterar o texto para "driblar" detectores de similaridade.

---

## 4. Rascunho de Consulta Prévia ao Editor (NÃO ENVIADO)

Use este rascunho **somente se desejar** consultar previamente o Editor-in-Chief ou o Prof. Daniel Marinho Pellegrino **antes** de efetuar qualquer submissão (e **após** esclarecer o status da submissão na AMS).

```text
Subject: Pre-submission inquiry — Mathematical software manuscript (Research Articles) — Autômato Primo

Dear Editors-in-Chief of the Boletim da Sociedade Paranaense de Matemática
(and Prof. Daniel Marinho Pellegrino, suggested Editorial Board member in Number Theory),

I am writing to make a brief pre-submission inquiry regarding a manuscript titled:
"Autômato Primo: An Interactive Computational Environment for Visualization and
Reproducible Primality Certification in Web Browsers" (18 pages approx., English).

The manuscript documents a zero-dependency Rust/WebAssembly environment combining
four-layer algebraic primality screening, unconditional deterministic provers
(phi-opt, APR-CL, Hilbert+Weber ECPP, and special-form tests), and independently
auditable JSON primality certificates, explicitly distinguishing established classical
theorems from implementation notes, bounded empirical evidence, and open formal gaps.

Before preparing a formal submission, I would appreciate clarification on four points:
1. Section suitability: Would this manuscript best fit "Research Articles", or would
   the Editorial Board recommend another section such as "Expository Papers" or "Notes"?
2. Prior public software & documentation: The software (v9.0.1) is archived on Zenodo
   (DOI: 10.5281/zenodo.25724652, Software type, not peer-reviewed) and hosted on GitHub
   with technical reports and slide decks. Is an original manuscript consolidating and
   documenting that software compatible with BSPM's prior-publication policy (with full
   disclosure for Crossref Similarity Check and double-blind anonymization)?
3. LaTeX template & MSC version: Your author guidelines mention MSC AMS 2000, while
   sample.zip contains a 2004 BSPMsample.sty defining \2010mathclass. Would preparing
   the initial double-blind PDF with standard amsart, amsplain references, and
   \subjclass[2000] be acceptable for review?
4. Copyright vs. software license: Under BSPM's CC BY 4.0 publication and copyright
   transfer upon acceptance, may the companion source code remain separately licensed
   under its existing source-available non-commercial license with patent reservation?

(Note: I will ensure that no simultaneous submission to any other peer-reviewed journal
is active before submitting formally to BSPM.)

Thank you very much for your time and guidance.

Sincerely,
Douglas Pompermayer
Independent Researcher — Louveira, São Paulo, Brazil
ORCID: https://orcid.org/0009-0005-0398-3895
E-mail: contatoinfomega@gmail.com
```
