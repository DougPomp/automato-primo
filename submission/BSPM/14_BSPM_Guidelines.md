# Diretrizes Oficiais do BSPM — Registro de Verificação Editorial

**Periódico alvo:** *Boletim da Sociedade Paranaense de Matemática* (BSPM)  
**Instituições mantenedoras:** Sociedade Paranaense de Matemática (SPM) / Departamento de Matemática da Universidade Estadual de Maringá (UEM), Maringá, Paraná, Brasil  
**Categoria pretendida:** *Research Articles* (seção regular)  
**Data da consulta oficial:** 28 de dezembro de 2026  

---

## 1. URLs Oficiais Consultadas (Exclusivamente UEM / SPM)

| Página / Recurso | URL Oficial | Status da Consulta |
| :--- | :--- | :--- |
| Página inicial / volume corrente | https://periodicos.uem.br/ojs/index.php/BSocParanMat | HTTP 200 (28/12/2026) |
| Sobre o periódico (*Focus and Scope*, *Peer Review*, *Frequency*) | https://periodicos.uem.br/ojs/index.php/BSocParanMat/about | HTTP 200 (28/12/2026) |
| Normas para autores e checklist (*Submissions*) | https://periodicos.uem.br/ojs/index.php/BSocParanMat/about/submissions | HTTP 200 (28/12/2026) |
| Corpo editorial (*Editorial Team*) | https://periodicos.uem.br/ojs/index.php/BSocParanMat/about/editorialTeam | HTTP 200 (28/12/2026) |
| Declaração de privacidade | https://periodicos.uem.br/ojs/index.php/BSocParanMat/about/privacy | HTTP 200 (28/12/2026) |
| Modelo LaTeX oficial linkado nas normas (`sample.zip`) | http://www.spm.uem.br/bspm/arquivos/sample.zip | Baixado (13.369 B; 28/12/2026) |

*(Fontes de apoio referenciadas diretamente pelas normas oficiais do BSPM: [AMS Style Guide](http://www.ams.org/publications/authors/AMS-StyleGuide-print.pdf), [COPE Guidelines](http://publicationethics.org/resources/guidelines), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).)*

---

## 2. Exigências Editoriais Verificadas

| Requisito | Exigência Oficial do BSPM (`about/submissions`) | Status no Pacote Preparado |
| :--- | :--- | :--- |
| **Escopo e tipos de artigo** | Matemática pura e aplicada em todas as áreas; aceita *expository papers*, *research articles*, *notes* e *essay reviews*. Seção regular no OJS: **Research Articles** (outras: *Monographs* / *Special Issues*). | Enquadrado como *Research Articles* (recomenda-se confirmar com o editor se *expository papers* / nota computacional seria mais adequado). |
| **Limite de páginas** | **Máximo de 30 páginas** (trabalhos excepcionalmente mais longos podem ser considerados). | Atendido (manuscritos EN/PT entre 16–20 págs; conferir contagem exata no `12_Submission_Checklist.md`). |
| **Idiomas aceitos** | Inglês, Português, Espanhol ou Francês. | Versão principal em **inglês acadêmico** + versão equivalente em **português** para revisão do autor. |
| **Abstract** | Obrigatoriamente em **inglês**, com **no máximo 150 palavras**. | Atendido (`<= 150` palavras exatas, verificadas programaticamente). |
| **Introdução** | Deve transmitir mesmo ao leitor não especialista os principais temas discutidos. | Parágrafo introdutório revisado com contextualização intuitiva (testes probabilísticos vs. certificados verificáveis). |
| **Palavras-chave** | Lista obrigatória de palavras-chave (*keywords*). | Incluídas em todas as versões e na folha de rosto. |
| **Classificação MSC** | A página `about/submissions` menciona **Mathematics Subject Classification AMS 2000**. | Usado `\subjclass[2000]{Primary 11Y11, 11-04; Secondary 11Y16, 68W30}` — códigos verificados como idênticos em MSC 2000, 2010 e 2020. Ver Seção 3 abaixo sobre discrepância com `sample.zip`. |
| **Estilo editorial e referências** | **AMS Style Guide** e **American Mathematical Society Citation Style** (etiquetas numéricas, abreviações *Mathematical Reviews*). | Classe oficial **`amsart`** + estilo BibTeX **`amsplain`**. |
| **Legendas de tabelas e figuras** | Conforme `sample-BSPM.tex` §3: legendas **acima** das tabelas e **abaixo** das figuras. | Padronizado nos manuscritos BSPM. |
| **Envio inicial** | Preferencialmente PDF via sistema OJS (*Initial Manuscript Submission form*). Após aceitação, será solicitada a versão LaTeX. | PDFs prontos + pacote fonte `11_LaTeX_Source.zip` (compatível com Overleaf). |
| **Avaliação por pares** | **Duplo-cega (*double-blind peer review*)** após triagem preliminar pelos editores-chefe, assistentes e conselho editorial. | Preparada versão anonimizada (`01_Manuscript_Anonymous_EN.pdf`) + folha de rosto separada (`04_Title_Page.pdf`). |
| **Taxas / APC** | **Gratuito para submeter e publicar** (sem APC). Doação voluntária sugerida após aceitação para cobrir DOI/Crossref. | Sem custos obrigatórios. |
| **Acesso aberto** | Open Access imediato sob **Creative Commons Attribution (CC BY 4.0)**. | Analisado em `internal/COPYRIGHT_AND_LICENSE_ANALYSIS.md`. |
| **Transferência de direitos autorais** | Mediante aceitação, os autores **concordam automaticamente em transferir o copyright à SPM** (com publicação sob CC BY 4.0). | Analisado em `internal/COPYRIGHT_AND_LICENSE_ANALYSIS.md`; **não aceito em nome do autor**. |
| **Ética de publicação e similaridade** | Segue diretrizes **COPE** (*Committee on Publication Ethics*) e utiliza **Crossref Similarity Check** (detecção de plágio) e **Crossmark** (correções/retratações). | Ver Seções 4 e 5 abaixo. |
| **ORCID** | Obrigatório para todos os autores no formato URI completo (ex.: `https://orcid.org/0009-0005-0398-3895`). | Incluído nas versões identificadas, folha de rosto e cartas (removido da versão duplo-cega). |
| **Financiamento** | Se houver fomento, informar financiador e número do processo nos dados de fomento e agradecimentos. | Marcado como pesquisa independente sem fomento declarado (pendente de confirmação do autor). |
| **Checklist OJS obrigatório** | (1) Não publicado previamente nem em avaliação em outro periódico (ou explicar em *Comments to the Editor*); (2) aderência estilística/bibliográfica; (3) indicação de Editor; (4) ORCID completo; (5) justificativa da seção *Research Articles* em *Comments for the Editor*. | Atendido em `07_Comments_To_Editor_EN.txt` e `12_Submission_Checklist.md`, com **bloqueio explícito** sobre a submissão prévia na AMS. |
| **Frequência e indexação** | Bimestral; indexado em *Zentralblatt*, *MathSciNet (AMS)*, *DOAJ*, *SCOPUS*, *Latindex*, *Base Bielefeld*, *ESCI (Web of Science)*, *CISTI*. | Confirmado em `about`. |

---

## 3. Inspeção do Modelo Oficial `sample.zip` e Discrepância MSC / LaTeX

O arquivo `http://www.spm.uem.br/bspm/arquivos/sample.zip` (13.369 B) contém três arquivos:
1. `BSPMsample.sty` (16.660 B — macro datada de **Volume 22-2, 2004**, por Doherty Andrade);
2. `sample-BSPM.tex` (9.234 B);
3. `cat.eps` (16.042 B — imagem de exemplo em EPS).

**Achados técnicos objetivos ao testar `sample-BSPM.tex`:**
- O cabeçalho de `BSPMsample.sty` estabelece: *"You are free to distribute this file without any modification."*
- O estilo fixa cabeçalho/rodapé de **Vol. 22 (2004)** com `© SPM --ISNN-00378712` (inclusive com erro de digitação `ISNN` no arquivo original).
- O estilo redefine `\enddocument`, o que conflita com pacotes modernos como `hyperref`/remoção limpa de metadados PDF para revisão duplo-cega, e o `sample-BSPM.tex` usa figura `.eps` (incompatível nativamente com compilação direta Tectonic/XeTeX sem conversão).
- **Discrepância de versão da MSC:** a página web oficial `about/submissions` exige **AMS 2000**; já `BSPMsample.sty` define `\mathclass` (rótulo *1991 Mathematics Subject Classification*) e `\2010mathclass` (rótulo *2010 Mathematics Subject Classification*). Nenhuma das páginas oficiais atualizadas menciona MSC 2020.

**Decisão editorial adotada (transparente e conservadora):**
- **Não** modificamos `BSPMsample.sty` e **não** inventamos um modelo oficial do BSPM.
- Utilizamos provisoriamente a classe oficial da AMS **`amsart`** + estilo bibliográfico **`amsplain`** + **`\subjclass[2000]{Primary 11Y11, 11-04; Secondary 11Y16, 68W30}`** (todos os quatro códigos possuem exatamente a mesma descrição oficial em MSC 2000, MSC 2010 e MSC 2020: `11Y11` *Primality*, `11-04` *Explicit machine computation and programs*, `11Y16` *Algorithms; complexity*, `68W30` *Symbolic computation and algebraic computation*).
- O arquivo `BSPMsample.sty` original e intocado acompanha `11_LaTeX_Source.zip` em `official_bspm_sample_reference/` apenas para consulta. Recomenda-se confirmar com o editor (no rascunho de consulta prévia ou após aceitação) se preferem conversão para o layout final da revista.

---

## 4. Política de Publicação Anterior e Política de IA (COPE)

- **Publicação anterior / submissão simultânea:** o BSPM exige que o manuscrito *não tenha sido publicado antes* e *não esteja em consideração em outro periódico* (salvo explicação em *Comments to the Editor*). **Histórico AMS atualizado (29/12/2026):** a submissão anterior à *Mathematics of Computation* (AMS) foi originalmente atribuída como **`261228-Pompemayer`**, posteriormente corrigida pela revista para **`261228-Pompermayer`**, e agora consta como **`Withdrawn`** porque a AMS informou que publica artigos **apenas em inglês ou francês** (o depósito inicial estava em português). Portanto, **não há mais bloqueio de submissão simultânea ativa** — preserve sempre esse histórico completo em eventual comunicação transparente com o editor. Além disso, a existência de depósito de software no Zenodo (`v9.0.1`, `10.5281/zenodo.25724652`, sobrenome corrigido para `"Pompermayer, Douglas"` em 29/12/2026), relatórios técnicos e repositório público no GitHub deve ser declarada de forma transparente (ver `internal/PRIOR_PUBLICATION_OVERLAP_AND_INQUIRY.md`).
- **Política COPE sobre ferramentas de IA:** o BSPM declara adotar as diretrizes do COPE. De acordo com o *COPE Position Statement on Authorship and AI tools*:
  1. Ferramentas de IA **não podem** ser listadas como autoras ou coautoras;
  2. Os autores humanos assumem **responsabilidade integral** pelo conteúdo, veracidade, referências e integridade ética do manuscrito;
  3. Qualquer uso substantivo de IA na redação, tradução, organização, geração de figuras ou código deve ser **divulgado de forma transparente**.
  - Registrado integralmente em `internal/AI_USAGE_LOG.md` e `09_AI_Disclosure.txt`.

---

## 5. Verificação do Corpo Editorial (28/12/2026)

Na página oficial `about/editorialTeam` consultada em 28/12/2026:

### Editor Sugerido Confirmado
- **Daniel Marinho Pellegrino** — Universidade Federal da Paraíba, João Pessoa, Brazil.
- **Áreas declaradas na página oficial:** *Functional Analysis, Banach Space Theory and Multilinear Algebra, Number Theory, Discrete Mathematics*.
- **Situação:** **CONFIRMADO** como membro ativo do *Editorial Board* com aderência direta a *Number Theory* e *Discrete Mathematics*.

### Alternativas Compatíveis no Mesmo Corpo Editorial
| Nome | Papel | Instituição | Áreas declaradas (oficial) |
| :--- | :--- | :--- | :--- |
| **Eduardo N. Marcos** | Editor-in-Chief | Universidade de São Paulo (USP), Brasil | *Algebra, Representation Theory* |
| **Jorge Morales** | Editorial Board | Louisiana State University, EUA | *Quadratic Forms* |
| **Vilmos Komornik** | Editorial Board | Université de Strasbourg, França | *Partial Differential Equations and Control Theory, number theory* |
| **Hari Mohan Srivastava** | Editorial Board | University of Victoria, Canadá | *... Analytic Number Theory ...* (entre outras) |
| **Jim Haglund** | Editorial Board | University of Pennsylvania, EUA | *Combinatorics* |

*(Nota: nenhum e-mail ou contato foi enviado a qualquer membro do corpo editorial.)*
