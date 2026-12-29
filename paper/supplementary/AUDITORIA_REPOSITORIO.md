# Auditoria Integral do Repositório e Registros Científicos (`docs/scientific-manuscript`)

**Data da auditoria:** 28 de dezembro de 2026  
**Branch de trabalho:** `docs/scientific-manuscript`  
**Commit base (`main`):** `8d89da2dd2fba22019c7ef35373db6402820a077` (`8d89da2`)  
**Versão declarada do software:** `v9.0.1` (tag `v9.0.1` apontando para `58604632d6e81039046b1f65dd00e2ca5aafa53f`)  
**Escopo:** Auditoria documental, bibliográfica, terminológica e de metadados científicos (sem alteração de código-fonte, binários ou apresentações originais).

---

## 1. Inventário de Arquivos Acadêmicos, Legais e de Divulgação

| Categoria | Arquivo | Tamanho | Observações de Auditoria |
| :--- | :--- | ---: | :--- |
| **Raiz / Metadados** | `README.md` | `23.590 B` | Atualizado até `v9.0`, com badge `v9.0.1` apontando para `releases/tag/v9.0.0` (descompasso). |
| **Raiz / Metadados** | `CITATION.cff` | `~1,9 KB` | CFF 1.2.0; `version: 9.0.1`, DOI `10.5281/zenodo.25724652`, ORCID `0009-0005-0398-3895`, nome correto (`Pompermayer`). Cita `447.3 KB gzip`. |
| **Raiz / Metadados** | `.zenodo.json` | `~1,8 KB` | *(Registro histórico de 28/12/2026: continha typo `"Pompemayer, Douglas"`, sem `keywords`/`description`.)* **Resolvido em 29/12/2026:** corrigido para `"Pompermayer, Douglas"` (na `main`, commit `49f45355`, e mesclado nesta branch com `description`, `keywords`, `related_identifiers` e validação automática `checks/publication_metadata.py`). |
| **Raiz / Legal** | `LICENSE` | `10.191 B` | Licença *source-available* não-comercial v1.0 com reserva explícita de patentes. Desatualizada quanto aos módulos da `v9.0` (`weber_table.rs`, `special.rs`, `Toom-3`/`Goldilocks NTT`). |
| **Raiz / Legal** | `PATENTS.md` | `4.910 B` | PT/EN; **ainda cita `420` polinômios de Hilbert** sem mencionar os `1.218` polinômios de classe de Weber (`1.638` total), `Toom-3`/`Goldilocks NTT` ou `special.rs`. |
| **Raiz / Legal** | `NOTICE` | `609 B` | Alinhado com `LICENSE` e `PATENTS.md`; sem ORCID/DOI (opcional). |
| **Raiz / Config** | `.gitignore` | `219 B` | Ignora `target/`, `artefatos/*.zip`, `*.exe`, `*.pdb`, `*.dll`, logs e `node_modules/`. Não ignora saídas auxiliares de LaTeX (`*.aux`, `*.bbl`, `*.blg`, `*.log`, `*.out`, `*.fls`, `*.fdb_latexmk`, `*.synctex.gz`). |
| **Apresentação** | `Apresentacao_Automato_Primo.pdf` | `2.078.502 B` | `14` páginas `16:9` (preservado intacto). |
| **Apresentação** | `Apresentacao_Foco_Automato_Primo.pdf` | `1.798.145 B` | `15` páginas `16:9` (preservado intacto). |
| **Slides HTML** | `artefatos/apresentacao_automato_primo.html` | `109.725 B` | Fonte editável do PDF geral (`14` `<section>`). |
| **Slides HTML** | `artefatos/apresentacao_foco_automato_primo.html` | `109.100 B` | Fonte editável do PDF de foco (`15` `<section>`). |
| **Arte** | `artefatos/automato_primo_capa.png` | `2.343.839 B` | Arte generativa usada no `README.md` e no preprint; deverá ser copiada para `paper/figures/` para autocontenção no Overleaf/Tectonic. |
| **Documentação Técnica** | `artefatos/teoria_aneis_orbitas_automato_primo.md` | `14.773 B` | Seções 1–9.5; mistura linguagem de "teorema" com evidências empíricas (`< 200.000`) e inclui Seção 8 (Williams $p+1$ / RSA, fora do escopo do manuscrito de primalidade). |
| **Documentação Técnica** | `artefatos/relatorio_certificacao_ciclotomica_rust.md` | `16.684 B` | Mistura medições históricas `v3` (`16 threads`, `420` Hilbert, `APR-CL 4.096b = 132,29 s`, `ECPP 1.024b = 11,49 s`), `v8.0`/`v8.1` (`453,1 KB`, `258 ms`, `331 ms`) e `v9.0` (`12 threads`, `1.638` disc., `ECPP 1.024b = 5,1 s`, `2.048b = 197,8 s`, `4.096b ≈ 3–4 min` est.). |
| **Documentação Técnica** | `artefatos/relatorio_evolucao_siqs_v1_a_v6.md` | `7.998 B` | Histórico SIQS `v1`→`v6` e RSA-100; fora do escopo central do manuscrito de certificação determinística de primalidade. |
| **Documentação Técnica** | `artefatos/analise_automato_primo_v2.md` | `17.835 B` | Referência histórica `v2` (auditoria matemática original de `observeR8`, `aks`/`sinais`/`reciprocos`, `squareCyclic`, `mapCells`). |
| **Subprojeto** | `rust-cyclotomic/README.md` | `~9 KB` | Atualizado até `v9.0.0`, porém mantém tabela comparativa antiga `v3` (`16t`) logo acima da seção `v9.0.0` (`12t`). |
| **Subprojeto** | `rust-siqs/README.md` | `~8 KB` | Focado em `SIQS v6` / `v6.2.0` / `--automato`; sem menção a `v9.0.1`, Zenodo DOI ou ORCID. |
| **Manuscrito atual** | `paper/automato_primo_paper.tex` | `27.154 B` | Monolítico, apenas em inglês, sem versão PT-BR 1:1, sem diagramas TikZ, usa `\includegraphics{../artefatos/automato_primo_capa.png}` (não autocontido), sem declarações formais de Financiamento/COI/IA/CRediT, sem ambientes `theorem`/`proposition`/`definition` com `\cref`. |
| **Manuscrito atual** | `paper/automato_primo_paper.html` | `34.259 B` | Versão HTML legada do rascunho monolítico. |
| **Manuscrito atual** | `paper/Automato_Primo_Preprint_v9.pdf` | `2.549.594 B` | `7` páginas A4 (gerado antes da reestruturação modular; `URIs = 0`, links não clicáveis). |
| **Manuscrito atual** | `paper/outline_executivo.md` | `11.411 B` | Outline bilíngue, estratégia editorial e checklist; contém `447,3 KB gzip` (divergente de `445,3 KiB` / `445,5 KB`). |
| **Bibliografia** | `paper/references.bib` | `5.699 B` | `17` entradas (`lenstrapomerance2019` presente mas não citada no `.tex` monolítico); verificação completa via Crossref/DBLP/Zenodo delegada ao Commit 2 (`BIBLIOGRAFIA_VERIFICACAO.md`). |
| **Benchmark Scripts** | `artefatos/scripts_benchmark/` | `16` scripts + `README.md` | Protótipos históricos; `audit.mjs` e `test_mpqs.mjs` têm imports mortos documentados no README local. |
| **Ausentes** | `CHANGELOG.md`, `bench_repro.{ps1,sh}` | — | Não existem no repositório. Histórico de versões está disperso em commits, tags, Releases e relatórios. |

---

## 2. Inconsistências, Dados Desatualizados e Duplicidades Encontrados

### 2.1 Metadados, Releases e Versionamento
1. **Badge de Release inconsistente em `README.md:9`:** exibe `Release v9.0.1`, mas o link aponta para `https://github.com/DougPomp/automato-primo/releases/tag/v9.0.0`.
2. **Release `v9.0.1` sem binários:** `gh release view v9.0.1` retorna `assets: []` (tag em `58604632d6e81039046b1f65dd00e2ca5aafa53f`), enquanto os binários `.exe`, PDFs e `SHA256SUMS.txt` estão anexados apenas à Release `v9.0.0`.
3. **Referências em `README.md` desatualizadas:**
   - Linha `200`: menciona `testes Wasm 31b–1.024b` em `checks/` (hoje cobre até `19.937b` e `2.048b ECPP`/`APR-CL`).
   - Linha `203`: menciona `capturas v7.0/v8.0` em `artefatos/` (sem mencionar `automato_primo_capa.png`).
   - Linha `40`: ainda cita `relatório do motor determinístico rust-cyclotomic (v3 + ECPP)` em vez de `v9.0`.
4. **Licenças e avisos de patente desatualizados frente à `v9.0`:**
   - `PATENTS.md:13,22`: lista `420` polinômios de Hilbert, omitindo `1.218` Weber (`1.638` total), `Toom-3`/`Goldilocks NTT` e `special.rs`.
   - `LICENSE:34`: mesma omissão na Seção 4 (EN).
5. **Tamanho gzip de `dist/cyclotomic.wasm` inconsistente entre documentos:**
   - Valor bruto verificado no disco: **`815.845 B` (`796,7 KiB`)**.
   - `gzip` nível 9 medido via Python `zlib`/`gzip`: **`455.943 B` (`445,3 KiB`)**.
   - `README.md` e `rust-cyclotomic/README.md` / `apresentacao_foco_automato_primo.html`: citam **`445,5 KB`** (`456.226 B`, medição prévia de `gzip-9`).
   - `CITATION.cff`, `paper/outline_executivo.md` e `paper/automato_primo_paper.tex`: citam **`447,3 KB`** (possível medição de transferência/header ou ferramenta diferente).

### 2.2 Duplicidade e Divergência de Certificados JSON
- **`rust-cyclotomic/certs/`** contém `15` arquivos JSON (`phi-opt` `31b`/`61b`, `APR-CL` `31b–4.096b`, `ECPP` `128b–1.024b`).
- **`dist/certs/`** contém `8` arquivos JSON (`ECPP` `128b–2.048b`, `APR-CL` `256b` e `2.048b`, `M_19937` `special`).
- **Sobreposição (`6` arquivos):** `prime_128b_ecpp`, `prime_256b_ecpp`, `prime_512b_ecpp`, `prime_1024b_ecpp` e `prime_256b_aprcl` são **byte-a-byte idênticos**; **`prime_2048b_aprcl.json`** tem o mesmo tamanho (`41.404 B`) em ambas as pastas, mas **difere em `"timings_ms"`** (`9.217,425 ms` `v3` em `rust-cyclotomic/certs/` vs. `8.517,153 ms` `v9.0` em `dist/certs/`).
- **Exclusivos de `dist/certs/`:** `prime_2048b_ecpp.json` (`144.334 B`) e `prime_19937b_mersenne.json` (`6.217 B`) não estão copiados em `rust-cyclotomic/certs/`.

### 2.3 Mistura de Gerações em Relatórios Técnicos
- `artefatos/relatorio_certificacao_ciclotomica_rust.md` e `rust-cyclotomic/README.md` apresentam lado a lado:
  - Benchmarks **`v3` (`16 threads`)**: `APR-CL 4.096b = 132,29 s`, `ECPP 1.024b = 11,49 s`, `ECPP 2.048b > 120 s`.
  - Benchmarks **`v8.0`/`v8.1`**: `cyclotomic.wasm` de `530,2 KB` → `453,1 KB`, `ECPP 256b = 331 ms`, `Auditor 1.024b = 258 ms`.
  - Benchmarks **`v9.0` (`12 threads`)**: `cyclotomic.wasm` de `796,7 KB` (`18` exports), `ECPP 1.024b = 5,1 s`, `ECPP 2.048b = 197,8 s`, `APR-CL 4.096b ≈ 3–4 min` (estimativa).
- **Recomendação:** no manuscrito científico, utilizar exclusivamente os dados reproduzíveis de **`v9.0.0`/`v9.0.1`**, marcando claramente o que foi medido vs. o que é estimativa (`APR-CL 4.096b`).

---

## 3. Revisão Detalhada das Apresentações Originais (Preservadas Intactas)

> Conforme diretriz da consolidação acadêmica, `Apresentacao_Automato_Primo.pdf` e `Apresentacao_Foco_Automato_Primo.pdf` **não foram modificados** nesta branch.

| Critério | `Apresentacao_Automato_Primo.pdf` (`14` págs) | `Apresentacao_Foco_Automato_Primo.pdf` (`15` págs) |
| :--- | :--- | :--- |
| **Autor** | `Douglas Pompermayer` (presente) | `Douglas Pompermayer` (presente) |
| **ORCID (`0009-0005-0398-3895`)** | **Ausente** (`0` ocorrências no HTML/PDF) | **Ausente** (`0` ocorrências no HTML/PDF) |
| **DOI Zenodo (`10.5281/zenodo.25724652`)** | **Ausente** (`0` ocorrências no HTML/PDF) | **Ausente** (`0` ocorrências no HTML/PDF) |
| **Versão exibida** | `v9.0` / `v9.0.0` (sem menção a `v9.0.1`) | `v9.0` / `v9.0.0` (sem menção a `v9.0.1`) |
| **QR Codes** | Não possui (`qr` no HTML ocorre apenas em `sqrt`) | Não possui (`qr` no HTML ocorre apenas em `sqrt`) |
| **Links clicáveis no PDF (`/URI`)** | **`0` links clicáveis** (exportação headless de impressão) | **`0` links clicáveis** (exportação headless de impressão) |
| **Paginação & alinhamento** | `14` `<section>` = `14` págs `16:9`; sem cortes/sobreposição | `15` `<section>` = `15` págs `16:9`; sem cortes/sobreposição |
| **Consistência de conteúdo** | Mistura `v6.2`/`v7.0` (capturas legadas) com resumo `v9.0` | **Slide 12:** subtítulo diz `APR-CL até 4.096 Bits` e cabeçalho da tabela diz `APR-CL v3 vs. ECPP (16 threads)` enquanto linhas `1.024b`/`2.048b` refletem `12t` `v9.0`. **Slide 14:** item 4 cita `M₃₁ em 758 ms` (medição antiga JS `16W`) junto ao resumo `v9.0`. |

*(Ações futuras recomendadas pelo autor, fora desta branch: incluir ORCID e DOI Zenodo nas apresentações, exportar PDF com anotações `/URI` clicáveis e atualizar o cabeçalho do Slide 12 no PDF de foco.)*

---

## 4. Status dos Registros Científicos Externos e Divergências

| Registro | Identificador / URL | Status Verificado | Divergências / Pendências |
| :--- | :--- | :--- | :--- |
| **GitHub Releases** | `DougPomp/automato-primo/releases` | `5` releases (`v6.2.0`, `v8.0.0`, `v8.1.0`, `v9.0.0`, `v9.0.1`) | `v9.0.1` (`Latest`, tag em `5860463`) não possui binários anexados (`assets: []`); `README.md:9` mostra `v9.0.1` mas linka para `v9.0.0`. |
| **Zenodo (Version DOI)** | `10.5281/zenodo.25724652` | Depósito manual ativo (`version: v9.0.1`, `date: 2026-12-28`) | *(Histórico 28/12/2026: exibiu `"Pompemayer, Douglas"`.)* **Correção concluída em 29/12/2026:** confirmado ao vivo na API Zenodo como `"Pompermayer, Douglas"`, mantendo DOI e `v9.0.1`. Campos opcionais `license`/`keywords` seguem vazios. **Nota:** DOI ≠ revisão por pares ou endosso científico. |
| **Zenodo (Concept DOI)** | `10.5281/zenodo.25724651` | Conceito persistente agrupando versões | Mesmo lembrete: corrigir manualmente no painel do Zenodo fora desta branch. |
| **ORCID** | `0009-0005-0398-3895` | Perfil público `Douglas Pompermayer` | Nome correto (`Pompermayer`), divergindo do typo no depósito Zenodo. |
| **Submissão prévia** | *Mathematics of Computation* (AMS) | **`Withdrawn`** (29/12/2026) — histórico `261228-Pompemayer` → **`261228-Pompermayer`** | Retirada porque a AMS publica artigos **apenas em inglês ou francês** (o depósito inicial de 2 páginas estava em português). **Sem bloqueio de submissão simultânea ativa.** Ver `paper/supplementary/AMS_MCOM_REQUIREMENTS.md`. |

---

## 5. Recomendações de Governança (Commits Futuros nesta Branch)

1. *(Concluído em 29/12/2026)* Typo corrigido para `"Pompermayer, Douglas"` em `.zenodo.json` (commit `49f45355` na `main` + workflow `Publication metadata` / `checks/publication_metadata.py`) e diretamente no registro público do Zenodo (`10.5281/zenodo.25724652`, mantendo DOI e `v9.0.1`).
2. Atualizar `CITATION.cff` para apontar tamanho gzip verificado (`455.943 B` / `445,3 KiB`) e notas claras de licença/DOI (**Commit 6**).
3. Alinhar `README.md` (badge `v9.0.1`, link de release, `paper/main.tex` / `paper/en/` / `paper/pt-BR/`, faixa `checks/` `31b–19.937b`) e `PATENTS.md` / `LICENSE` se desejado pelo autor (**Commit 7**).
4. Adicionar padrões LaTeX temporários (`*.aux`, `*.bbl`, `*.blg`, `*.out`, `*.fls`, `*.fdb_latexmk`, `*.synctex.gz`) ao `.gitignore` caso necessário.

---

## 6. Adendo Pós-Auditoria (28/12/2026 — Adequação Editorial BSPM)

- E-mail autorizado do autor correspondente (`contatoinfomega@gmail.com`) inserido em `paper/main.tex`, `paper/en/Automato_Primo_EN.tex`, `paper/pt-BR/Automato_Primo_PT.tex`, `09-conclusion.tex` (EN/PT-BR) e `CITATION.cff`.
- **`LICENSE` e `PATENTS.md` preservados intocados** (idênticos a `main`), em cumprimento estrito à diretriz da Seção 14 da adequação editorial ao BSPM (*"Não alterar LICENSE ou PATENTS.md"*). A atualização descritiva da menção antiga a `420` polinômios de Hilbert fica registrada como pendência documental para decisão separada do autor em `submission/BSPM/13_Editorial_Pending_Items.md`.
- `.zenodo.json` complementado com `description` compatível com `CITATION.cff`, preservando `"Pompermayer, Douglas"`, `v9.0.1`, `keywords` e `related_identifiers`.

## 7. Adendo de Resolução (29/12/2026 — Zenodo, CI e Status AMS)

- **Sobrenome corrigido no Zenodo e na `main` (CONCLUÍDO em 29/12/2026):** o registro público `10.5281/zenodo.25724652` foi atualizado diretamente pelo autor para `"Pompermayer, Douglas"` (mantendo DOI e `v9.0.1`, confirmado via API Zenodo em 29/12/2026). A `main` (commit `49f45355c6ae0b34fe573aa032b0c3f7f283af81`) adicionou o workflow `.github/workflows/publication-metadata.yml` e o validador `checks/publication_metadata.py`, ambos mesclados e preservados nesta branch.
- **Observações obsoletas removidas** de todos os documentos destinados à publicação (`references.bib`, `10_References.bib`, `08-limitations.tex`, `09-conclusion.tex`, cartas e comentários ao editor).
- **Histórico AMS encerrado (`Withdrawn` em 29/12/2026):** a submissão anterior em português foi originalmente atribuída como `261228-Pompemayer`, corrigida pela AMS para **`261228-Pompermayer`**, e encerrada como **`Withdrawn`** porque a AMS publica artigos **apenas em inglês ou francês**. **Não há bloqueio de submissão simultânea ativa.**
- **Bibliografia e padrão LaTeX (29/12/2026):** `25` entradas verificadas (`23` Crossref + `1` Zenodo + `1` fonte primária **Proth 1878** verificada na p. 926 do Tome 87 via Wikisource; apenas **Pépin 1877** segue pendente); `paper/` migrado para `amsart` + `amsplain` + `\subjclass[2020]{Primary 11Y11, 11-04; Secondary 11Y16, 68W30}`; novo guia `paper/supplementary/AMS_MCOM_REQUIREMENTS.md`.
