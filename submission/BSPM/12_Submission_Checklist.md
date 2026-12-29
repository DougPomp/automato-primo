# Checklist de Submissão ao BSPM (`submission/BSPM/`)

**Categoria pretendida:** *Research Articles*  
**Última atualização:** 28 de dezembro de 2026  
**Situação global:** **NÃO SUBMETER AINDA** — existem pendências críticas em `13_Editorial_Pending_Items.md` (submissão prévia na AMS, validação humana/especializada e confirmações finais do autor).

---

## 1. Separação dos Arquivos do Pacote

### A. Arquivos destinados ao OJS / Editor (quando os bloqueios forem resolvidos)
| Arquivo | Finalidade | Enviar no início? |
| :--- | :--- | :---: |
| `01_Manuscript_Anonymous_EN.pdf` | Manuscrito principal anonimizado (duplo-cego, `amsart` + `amsplain`) | **SIM** |
| `04_Title_Page.pdf` | Folha de rosto separada (identificação, ORCID, editor sugerido, declarações) | **SIM** |
| `05_Cover_Letter_EN.pdf` | Carta de apresentação (remover aviso de minuta e assinar antes do envio!) | **SIM** |
| `07_Comments_To_Editor_EN.txt` | Texto para colar no campo *Comments for the Editor* do OJS | **SIM** (colar) |
| `11_LaTeX_Source.zip` | Fontes LaTeX autocontidos (compatível com Overleaf) | Após aceitação (ou se solicitado) |

### B. Arquivos internos de revisão do autor (NÃO enviar como arquivo cego ao revisor)
| Arquivo | Finalidade |
| :--- | :--- |
| `02_Manuscript_Identified_EN.pdf` | Versão identificada em inglês para conferência do autor |
| `03_Manuscript_Review_PT.pdf` | Versão 1:1 em português para revisão de Douglas |
| `06_Cover_Letter_PT.pdf` | Tradução da carta de apresentação para revisão |
| `08_Comments_To_Editor_PT.txt` | Tradução dos comentários ao editor |
| `09_AI_Disclosure.txt` | Minuta da declaração de IA (COPE) para validação final |
| `10_References.bib` | Bibliografia verificada (24 entradas: 23 Crossref + 1 Zenodo) |
| `12_Submission_Checklist.md` | Este checklist |
| `13_Editorial_Pending_Items.md` | Pendências científicas, editoriais e bloqueios críticos |
| `14_BSPM_Guidelines.md` | Registro oficial das normas consultadas (28/12/2026) |
| `internal/AI_USAGE_LOG.md` | Registro interno detalhado de uso de IA |
| `internal/COPYRIGHT_AND_LICENSE_ANALYSIS.md` | Análise CC BY 4.0 / SPM vs. licença não-comercial / patentes + guia Zenodo |
| `internal/PRIOR_PUBLICATION_OVERLAP_AND_INQUIRY.md` | Inventário de sobreposição + rascunho de consulta prévia (não enviado) |
| `Automato_Primo_BSPM_Review_Package.zip` | Pacote completo offline reunindo todos os arquivos acima |

---

## 2. Verificação dos Requisitos Oficiais do BSPM

- [x] Categoria regular *Research Articles* identificada e justificada em `07_Comments_To_Editor_EN.txt`.
- [x] Máximo de **30 páginas** (`01_Manuscript_Anonymous_EN.pdf`: **15 págs**, `02_Manuscript_Identified_EN.pdf`: **15 págs**, `03_Manuscript_Review_PT.pdf`: **16 págs**).
- [x] **Abstract em inglês ≤ 150 palavras** (`132` palavras por espaço em branco; `<= 150` mesmo separando hífens/dígitos).
- [x] Introdução acessível a leitores não especialistas.
- [x] Palavras-chave e **MSC AMS 2000** (`Primary 11Y11, 11-04; Secondary 11Y16, 68W30`).
- [x] Estilo AMS (`amsart`) e referências AMS (`amsplain`); legendas acima das tabelas e abaixo das figuras (`24` entradas em `10_References.bib`: `23` Crossref + `1` Zenodo; versão anônima cita `23` primárias).
- [x] Versão principal anonimizada (`01_Manuscript_Anonymous_EN.pdf`): **`0` vazamentos** na auditoria profunda (texto, `/URI`: `0`, `/Author=None`, sem XMP, streams descomprimidos, `0` `??`).
- [x] Folha de rosto separada (`04_Title_Page.pdf`, 2 págs) com ORCID URI completo (`https://orcid.org/0009-0005-0398-3895`).
- [x] Editor sugerido confirmado no corpo editorial oficial (**Daniel Marinho Pellegrino**, UFPB — Number Theory and Discrete Mathematics).
- [x] Nenhum dado residencial privado versionado no GitHub público.
- [x] `LICENSE` e `PATENTS.md` preservados intocados (conforme Seção 14 da missão BSPM).
- [x] `11_LaTeX_Source.zip` compilado em ambiente limpo (*clean-room*): **6/6 PASS** (`EXIT=0`) e compatível com Overleaf.
- [x] **CONCLUÍDO (29/12/2026):** Sobrenome corrigido no Zenodo (`10.5281/zenodo.25724652` → `"Pompermayer, Douglas"`, mantendo DOI e `v9.0.1`) e protegido automaticamente no CI pelo workflow `Publication metadata` (`checks/publication_metadata.py`, commit `49f45355` da `main`).
- [ ] **PENDENTE:** Encerramento/retirada formal da submissão ativa na *Mathematics of Computation* (AMS) — ID oficial **`261228-Pompemayer`** (*preservado verbatim*; e-mail enviado em 29/12/2026 solicitando correção para `Pompermayer` e substituição de 2p → 15p; resposta pendente).
- [ ] **PENDENTE:** Revisão humana integral pelo autor e revisão matemática especializada das 7 lacunas em `paper/supplementary/PENDENCIAS_MATEMATICAS.md`.
- [ ] **PENDENTE:** Remoção dos marcadores `[DRAFT]` e assinatura final da carta de apresentação pelo autor.
