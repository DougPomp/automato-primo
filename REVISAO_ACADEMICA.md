# Revisão Acadêmica e Prontidão Editorial (`docs/scientific-manuscript`)

**Projeto:** Autômato Primo (`v9.0.1`)  
**Autor:** Douglas Pompermayer (*Pesquisador Independente*, ORCID [`0009-0005-0398-3895`](https://orcid.org/0009-0005-0398-3895))  
**Data:** 28 de dezembro de 2026  
**Branch:** `docs/scientific-manuscript` (sem alteração de código-fonte, binários, `Apresentacao_*.pdf` ou registros externos)

> **Distinção fundamental:** este relatório separa rigorosamente **(A) prontidão editorial e reprodutibilidade do pacote LaTeX** de **(B) validação matemática independente e revisão por pares**. Um PDF compilado sem erros ou um DOI do Zenodo **não** equivalem a certificação de originalidade, revisão por pares ou aprovação científica.

---

## 1. Matriz de Classificação (16 Itens da Consolidação Acadêmica)

| # | Item | Status | Evidência / Observação |
| ---: | :--- | :--- | :--- |
| 1 | Auditoria integral do repositório e registros externos | **COMPLETO** | `paper/supplementary/AUDITORIA_REPOSITORIO.md` (Commit `54a899a`). |
| 2 | Separação de escopo editorial e pendências matemáticas | **COMPLETO** | `paper/supplementary/PENDENCIAS_MATEMATICAS.md` (MDC/Williams/SIQS/RSA/Shor explicitamente fora do manuscrito). |
| 3 | Normalização bibliográfica via Crossref/Zenodo | **COMPLETO** | `24` entradas verificadas (`23` Crossref + `1` Zenodo) em `paper/references.bib` e `BIBLIOGRAFIA_VERIFICACAO.md` (`908ae43`). `Pépin 1877` e `Proth 1878` registrados como pendentes de fonte primária (sem `\cite{}` inexistente). |
| 4 | Comparação de revistas e checklist de submissão | **COMPLETO** | `8` veículos × `12` critérios em `REVISTAS_E_SUBMISSAO.md` + `CHECKLIST_SUBMISSAO.md` (`908ae43`). |
| 5 | Estrutura modular LaTeX (`main.tex`, `en/`, `pt-BR/`, `sections/`) | **COMPLETO** | `9` seções EN + `9` PT-BR, `Makefile`, `paper/README.md`; 4 rascunhos monolíticos removidos (`9533347`). |
| 6 | Equivalência estrutural e científica 1:1 PT-BR ↔ EN | **COMPLETO** | Mesmas seções, `\label`/`\cref`, tabelas, figuras, citações (`24/24`) e ressalvas em ambos os idiomas. |
| 7 | Figuras vetoriais TikZ em escala de cinza + capa autocontida | **COMPLETO** | `fig_architecture_{en,pt}.tex`, `fig_rings_{en,pt}.tex` e `paper/figures/automato_primo_capa.png` (`e862873`). |
| 8 | Tabelas `booktabs` modulares e metadados experimentais | **COMPLETO** | `14` tabelas (`7` EN + `7` PT-BR); séries `v9.0 (12t)` e `v3 (16t)` separadas; `APR-CL 4.096b` marcado como estimativa. |
| 9 | Compilação real LaTeX (`Tectonic 0.17.0`) e QA visual | **COMPLETO** | PT-BR `18p` (`2.208.050 B`, max `Overfull 0.32pt`), EN `17p` (`2.203.109 B`), `main` `17p` (`2.203.109 B`), `0` erros, `0` `??`, `5` `/URI`, metadados PDF completos (`b32f202`). |
| 10 | Metadados locais (`.zenodo.json`, `CITATION.cff`, `CHANGELOG.md`, `.gitignore`; `PATENTS.md`/`LICENSE` preservados) | **COMPLETO** | Typo corrigido em `.zenodo.json` (+ `description`, `keywords`, `related_identifiers`), e-mail `contatoinfomega@gmail.com` e Concept/Version DOIs em `CITATION.cff`, `CHANGELOG.md` fiel às tags reais e temporários LaTeX ignorados. `LICENSE` e `PATENTS.md` foram mantidos intocados (idênticos a `main`) conforme diretriz da Seção 14 da adequação editorial ao BSPM. |
| 11 | Atualização do `README.md` (`Scientific Documentation & Publications`) | **COMPLETO** | Todos os itens rotulados como `Software Release`, `Technical Report`, `Scientific Manuscript` ou `Preprint` — zero uso de `Peer-reviewed Article` (Commit 7). |
| 12 | Pacote autocontido `Automato_Primo_Academic_Package.zip` | **COMPLETO** | Gerado na raiz, importável diretamente no Overleaf, sem `.aux`/`.log`/`.bbl`/`.blg`/`build/` (Commit 8). |
| 13 | Correção de registros **externos** (Zenodo `25724652` e `v9.0.1` assets) | **CONCLUÍDO (sobrenome)** / **OPCIONAL (assets e campos extras)** | **Concluído em 29/12/2026:** sobrenome corrigido no Zenodo (`10.5281/zenodo.25724652` → `"Pompermayer, Douglas"`, mantendo DOI e `v9.0.1`) e na `main` (commit `49f45355` + CI `Publication metadata` / `checks/publication_metadata.py`). Campos opcionais (`license`/`keywords` online) e assets da Release `v9.0.1` seguem como melhorias opcionais. |
| 14 | Atualização das apresentações `Apresentacao_*.pdf` (`14`/`15` págs) | **AUSENTE** *(preservadas)* | Preservadas intactas por diretriz. Falta incluir ORCID/DOI, links `/URI` clicáveis e alinhar o cabeçalho `v3 (16t)` no Slide 12 do PDF de foco. |
| 15 | E-mail de correspondência e declarações editoriais finais | **PARCIAL** *(e-mail **COMPLETO**)* | E-mail autorizado `contatoinfomega@gmail.com` inserido em `main.tex`, `en/Automato_Primo_EN.tex`, `pt-BR/Automato_Primo_PT.tex`, `09-conclusion.tex` (EN/PT-BR) e `CITATION.cff`. Financiamento, Conflitos de Interesse, Agradecimentos, Contribuições de Autoria (CRediT) e Uso de Ferramentas de IA permanecem pendentes de confirmação final do autor. |
| 16 | Validação matemática formal e replicação multi-arquitetura | **PENDENTE DE REVISÃO ESPECIALIZADA** | Ver Seção 2 abaixo (`7` lacunas formais + `4` de reprodutibilidade detalhadas em `paper/supplementary/PENDENCIAS_MATEMATICAS.md`). |

---

## 2. Itens Impeditivos para Submissão Definitiva Imediata

Antes de submeter o manuscrito como artigo definitivo a um periódico revisado por pares, o autor precisa resolver:

1. **Declarações editoriais obrigatórias:** confirmar o texto final de Financiamento, Conflitos de Interesse, Agradecimentos, CRediT e Política de Uso de IA (exigida por AMS, Elsevier, ACM e Taylor & Francis). *(E-mail de correspondência `contatoinfomega@gmail.com` já preenchido!)*
2. **Regra ética de não-dupla submissão (AMS ativa):** há uma submissão ativa em *Mathematics of Computation* (AMS) sob o identificador oficial **`261228-Pompemayer`** (*preservado exatamente como atribuído pela revista*). Em **29/12/2026** foi enviado e-mail à AMS solicitando a correção do sobrenome para `Pompermayer` e autorização para substituir o documento inicial de 2 páginas pelo manuscrito completo de 15 páginas; **a resposta permanece pendente**. **Não** submeter simultaneamente ao BSPM ou a outro periódico antes do encerramento formal na AMS.
3. **Metadados do depósito Zenodo (`10.5281/zenodo.25724652`):** **sobrenome corrigido e concluído em 29/12/2026** (`"Pompermayer, Douglas"`, confirmado na API pública mantendo o DOI e `v9.0.1`, protegido na `main` pelo workflow `Publication metadata` / `checks/publication_metadata.py`). Opcionalmente, preencher `license`/`keywords` diretamente no painel do Zenodo.
4. **Revisão matemática especializada das lacunas em `PENDENCIAS_MATEMATICAS.md`:**
   - Demonstração lema-a-lema da cota combinatória assimétrica e não-colisão de pares recíprocos em `phi-opt`;
   - Bound formal de ausência de overflow na NTT de Goldilocks de 1 primo (`L ≤ 2^20`);
   - Validação cruzada algébrica independente em $\mathbb{Z}[X]$ dos `1.218` polinômios de Weber (além do teste empírico `1.449/1.449` em primos CM reais);
   - Reexecução controlada de `APR-CL 2^4096 - 2549` na `v9.0` e inclusão do certificado `M_44497`;
   - Replicação em Linux/ARM64 e comparação padronizada frente a `Primo`, `PARI/GP` e `FLINT`.
5. **Confirmação de licença perante a revista alvo:** verificar compatibilidade da licença *source-available* não-comercial / reserva de patentes (ex.: *SoftwareX* exige licença aprovada pela OSI; *ACM TOMS*/*CALGO* requer verificação contratual).
6. **Fontes primárias pendentes:** confirmar metadados originais de **Pépin (1877)** e **Proth (1878)** antes de adicioná-los a `paper/references.bib`.

---

## 3. Veredito de Prontidão

- **Prontidão editorial / estrutural (preprint interno e revisão por especialistas):** **ALTA** — manuscrito modular bilíngue 1:1 compilável de ponta a ponta (Tectonic e Overleaf), bibliografia verificada via Crossref/Zenodo, diagramas em escala de cinza, zero alegações indevidas de revisão por pares.
- **Prontidão para submissão definitiva a periódico *peer-reviewed*:** **AGUARDANDO** os 6 itens bloqueantes da Seção 2.
