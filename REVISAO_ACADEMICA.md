# Revisão Acadêmica e Prontidão Editorial (`docs/scientific-manuscript`)

**Projeto:** Autômato Primo (`v9.0.1`)  
**Autor:** Douglas Pompermayer (*Pesquisador Independente*, ORCID [`0009-0005-0398-3895`](https://orcid.org/0009-0005-0398-3895))  
**Data:** 29 de dezembro de 2026  
**Branch:** `docs/scientific-manuscript` (sem alteração de código-fonte, binários, `Apresentacao_*.pdf` ou registros externos)

> **Distinção fundamental:** este relatório separa rigorosamente **(A) prontidão editorial e reprodutibilidade do pacote LaTeX** de **(B) validação matemática independente e revisão por pares**. Um PDF compilado sem erros ou um DOI do Zenodo **não** equivalem a certificação de originalidade, revisão por pares ou aprovação científica.

---

## 1. Matriz de Classificação (16 Itens da Consolidação Acadêmica)

| # | Item | Status | Evidência / Observação |
| ---: | :--- | :--- | :--- |
| 1 | Auditoria integral do repositório e registros externos | **COMPLETO** | `paper/supplementary/AUDITORIA_REPOSITORIO.md` (Commit `54a899a`). |
| 2 | Separação de escopo editorial e pendências matemáticas | **COMPLETO** | `paper/supplementary/PENDENCIAS_MATEMATICAS.md` (MDC/Williams/SIQS/RSA/Shor explicitamente fora do manuscrito). |
| 3 | Normalização bibliográfica via Crossref/Zenodo/fonte primária | **COMPLETO** | **`25` entradas verificadas** (`23` Crossref + `1` Zenodo + `1` fonte primária **Proth 1878**, verificada em 29/12/2026 na p. 926 do Tome 87 via Wikisource) em `paper/references.bib` e `BIBLIOGRAFIA_VERIFICACAO.md`. **Apenas `Pépin 1877`** segue pendente de fac-símile primário. |
| 4 | Comparação de revistas, requisitos AMS MCOM e checklist | **COMPLETO** | `8` veículos × `12` critérios em `REVISTAS_E_SUBMISSAO.md`, `CHECKLIST_SUBMISSAO.md` e novo guia `paper/supplementary/AMS_MCOM_REQUIREMENTS.md` (29/12/2026). |
| 5 | Estrutura modular LaTeX (`main.tex`, `en/`, `pt-BR/`, `sections/`) | **COMPLETO** | `amsart` + `amsplain` + `\subjclass[2020]{Primary 11Y11, 11-04; Secondary 11Y16, 68W30}`; `9` seções EN + `9` PT-BR, `Makefile` (`--outdir`), `paper/README.md`. |
| 6 | Equivalência estrutural e científica 1:1 PT-BR ↔ EN | **COMPLETO** | Mesmas seções, `\label`/`\cref`, tabelas, figuras, citações (`25/25`, incluindo `\cite{proth1878}`) e ressalvas em ambos os idiomas. |
| 7 | Figuras vetoriais TikZ em escala de cinza + capa autocontida | **COMPLETO** | `fig_architecture_{en,pt}.tex`, `fig_rings_{en,pt}.tex` e `paper/figures/automato_primo_capa.png` (`e862873`). |
| 8 | Tabelas `booktabs` modulares e metadados experimentais | **COMPLETO** | `14` tabelas (`7` EN + `7` PT-BR); séries `v9.0 (12t)` e `v3 (16t)` separadas; `APR-CL 4.096b` marcado como estimativa. |
| 9 | Compilação real LaTeX (`Tectonic 0.17.0`) e QA visual | **COMPLETO** | PT-BR `18p` (`2.208.050 B`, max `Overfull 0.32pt`), EN `17p` (`2.203.109 B`), `main` `17p` (`2.203.109 B`), `0` erros, `0` `??`, `5` `/URI`, metadados PDF completos (`b32f202`). |
| 10 | Metadados locais (`.zenodo.json`, `CITATION.cff`, `CHANGELOG.md`, `.gitignore`; `LICENSE` esclarecida em EN/PT-BR; `PATENTS.md` preservado) | **COMPLETO** | Typo corrigido em `.zenodo.json`, e-mail `contatoinfomega@gmail.com` em `CITATION.cff`, `LICENSE` atualizada em EN e PT-BR (uso não comercial permitido, acordo escrito prévio para uso comercial e citação obrigatória sempre que terceiros usarem a criação, preservando demais cláusulas) e `PATENTS.md` mantido intocado. |
| 11 | Atualização do `README.md` (`Scientific Documentation & Publications`) | **COMPLETO** | Todos os itens rotulados como `Software Release`, `Technical Report`, `Scientific Manuscript` ou `Preprint` — zero uso de `Peer-reviewed Article` (Commit 7). |
| 12 | Pacote autocontido `Automato_Primo_Academic_Package.zip` | **COMPLETO** | Gerado na raiz, importável diretamente no Overleaf, sem `.aux`/`.log`/`.bbl`/`.blg`/`build/` (Commit 8). |
| 13 | Correção de registros **externos** (Zenodo `25724652` e `v9.0.1` assets) | **CONCLUÍDO (sobrenome)** / **OPCIONAL (assets e campos extras)** | **Concluído em 29/12/2026:** sobrenome corrigido no Zenodo (`10.5281/zenodo.25724652` → `"Pompermayer, Douglas"`, mantendo DOI e `v9.0.1`) e na `main` (commit `49f45355` + CI `Publication metadata` / `checks/publication_metadata.py`). Campos opcionais (`license`/`keywords` online) e assets da Release `v9.0.1` seguem como melhorias opcionais. |
| 14 | Atualização das apresentações `Apresentacao_*.pdf` (`14`/`15` págs) | **AUSENTE** *(preservadas)* | Preservadas intactas por diretriz. Falta incluir ORCID/DOI, links `/URI` clicáveis e alinhar o cabeçalho `v3 (16t)` no Slide 12 do PDF de foco. |
| 15 | E-mail de correspondência e declarações editoriais finais | **PARCIAL** *(respostas consolidadas aplicadas; leitura/autoria pendentes)* | **Confirmados:** e-mail `contatoinfomega@gmail.com`; **Financiamento** (independente, sem nenhum financiamento externo); **Conflitos** (nenhum externo; licença `LICENSE` atualizada em EN/PT-BR); **Patentes** (deseja patente no futuro, mas nenhum pedido depositado nem obtida — apenas GitHub/assinaturas/hashes, sem efeito jurídico inferido); **Agradecimentos** (nenhum externo); **IA** (**nenhuma outra IA** além de **ChatGPT** [`"GPT Astra 6.3"`] e **Google Gemini** [`Gemini Neon`], com **auxílio na redação**, documentação, código e pesquisa/testes). **Pendentes:** o autor **ainda não leu o manuscrito atualizado**, aprovação da **declaração de autoria**, escolha de revista compatível com manter a titularidade do artigo (**AMS descartada**; editor e seção indefinidos). |
| 16 | Validação matemática formal e replicação multi-arquitetura | **PENDENTE DE REVISÃO ESPECIALIZADA** | Ver Seção 2 abaixo (`7` lacunas formais + `4` de reprodutibilidade detalhadas em `paper/supplementary/PENDENCIAS_MATEMATICAS.md`). |

---

## 2. Itens Impeditivos para Submissão Definitiva Imediata

Antes de submeter o manuscrito como artigo definitivo a um periódico revisado por pares, o autor precisa resolver:

1. **Declarações editoriais, leitura e titularidade:** já **confirmados** em 29/12/2026: **Financiamento** (nenhum externo), **Conflitos de Interesse** (nenhum externo; `LICENSE` atualizada em EN/PT-BR com uso não comercial permitido, acordo escrito prévio para uso comercial e citação obrigatória sempre que terceiros usarem a criação), **Patentes** (deseja patente no futuro, mas nenhum pedido depositado nem obtida — apenas GitHub/assinaturas/hashes, **não** tratados como patente e sem efeito jurídico inferido), **Agradecimentos** (nenhum externo) e **IA** (**nenhuma outra IA** além de **OpenAI ChatGPT** [`"GPT Astra 6.3"`] + **Google Gemini** [`Gemini Neon`], com **auxílio na redação**, documentação, código e pesquisa/testes iterativos). **Permanecem pendentes:** o autor **ainda não leu o manuscrito atualizado**; **aprovação da declaração de autoria** e leitura integral linha a linha; e **escolha futura de revista** compatível com **manter a titularidade do artigo** (**nenhuma cessão presumida**).
2. **Revista-alvo, editor, seção e histórico AMS:** **nenhuma revista escolhida**; **editor e seção indefinidos**; **AMS (*Mathematics of Computation*) descartada** (histórico preservado: `261228-Pompemayer` → `261228-Pompermayer` → **`Withdrawn`** em 29/12/2026, pois a AMS publica apenas em inglês ou francês; sem submissão ativa simultânea).
3. **Metadados do depósito Zenodo (`10.5281/zenodo.25724652`):** **sobrenome corrigido e concluído em 29/12/2026** (`"Pompermayer, Douglas"`, confirmado na API pública mantendo o DOI e `v9.0.1`, protegido na `main` pelo workflow `Publication metadata` / `checks/publication_metadata.py`). Opcionalmente, preencher `license`/`keywords` diretamente no painel do Zenodo.
4. **Revisão matemática especializada das lacunas em `PENDENCIAS_MATEMATICAS.md`:**
   - Demonstração lema-a-lema da cota combinatória assimétrica e não-colisão de pares recíprocos em `phi-opt`;
   - Bound formal de ausência de overflow na NTT de Goldilocks de 1 primo (`L ≤ 2^20`);
   - Validação cruzada algébrica independente em $\mathbb{Z}[X]$ dos `1.218` polinômios de Weber (além do teste empírico `1.449/1.449` em primos CM reais);
   - Reexecução controlada de `APR-CL 2^4096 - 2549` na `v9.0` e inclusão do certificado `M_44497`;
   - Replicação em Linux/ARM64 e comparação padronizada frente a `Primo`, `PARI/GP` e `FLINT`.
5. **Confirmação de licença perante a revista alvo:** verificar compatibilidade da licença *source-available* não-comercial / reserva de patentes (ex.: *SoftwareX* exige licença aprovada pela OSI; *ACM TOMS*/*CALGO* requer verificação contratual).
6. **Fonte primária pendente:** confirmar o fac-símile primário de **Pépin (1877)** antes de adicioná-lo a `paper/references.bib`. (**Proth 1878** já foi verificado em 29/12/2026 na p. 926 do Tome 87 via Wikisource e incluído nos 3 arquivos `.bib`!)

---

## 3. Veredito de Prontidão

- **Prontidão editorial / estrutural (preprint interno e revisão por especialistas):** **ALTA** — manuscrito modular bilíngue 1:1 em padrão AMS (`amsart` + `amsplain` + MSC 2020), compilável de ponta a ponta (Tectonic e Overleaf), `25` referências verificadas (Crossref/Zenodo/fonte primária Proth 1878), diagramas em escala de cinza, zero alegações indevidas de revisão por pares.
- **Prontidão para submissão definitiva a periódico *peer-reviewed*:** **AGUARDANDO** os itens remanescentes da Seção 2 (declarações do autor/ChatGPT, escolha do veículo-alvo, revisão matemática das 7 lacunas e Pépin 1877). *(Bloqueio de submissão simultânea na AMS removido após `Withdrawn` em 29/12/2026.)*
