# Registro Interno de Uso de Ferramentas de Inteligência Artificial (`AI_USAGE_LOG.md`)

**Projeto:** Autômato Primo (`v9.0.1`)  
**Autor humano responsável:** Douglas Pompermayer (ORCID: `0009-0005-0398-3895`)  
**Finalidade deste arquivo:** Registro interno transparente para conformidade com as diretrizes **COPE** adotadas pelo *Boletim da Sociedade Paranaense de Matemática* (BSPM). **Nenhuma ferramenta de IA é listada como autora ou coautora.**  
**Última atualização:** 28 de dezembro de 2026  

---

## 1. Ferramentas e Modelos Utilizados

| Ferramenta / Ambiente | Modelo / Família (quando conhecido) | Período / Contexto | Natureza do Uso |
| :--- | :--- | :--- | :--- |
| **Google Antigravity** (assistente agêntico de desenvolvimento e edição) | Modelos LLM da família Google Gemini (incluindo subagentes especializados em pesquisa, revisão documental, LaTeX e verificação automatizada) | Desenvolvimento do repositório (`v1`–`v9.0.1`), consolidação acadêmica (`docs/scientific-manuscript`) e adequação editorial BSPM (2026) | Uso substantivo assistido (detalhado na Seção 2 abaixo) |

*(Se outras ferramentas de IA — como ChatGPT, Codex, Copilot ou revisores gramaticais automáticos — foram utilizadas diretamente por Douglas em etapas anteriores fora desta sessão, o autor deve adicioná-las explicitamente nesta tabela antes da submissão.)*

---

## 2. Atividades Efetivamente Executadas com Apoio de IA

| Categoria | Descrição Fiel do Uso | Envolvimento Técnico / Editorial |
| :--- | :--- | :--- |
| **Organização documental e auditoria** | Leitura integral do repositório, identificação de inconsistências de versão (`v3`/`v8.1`/`v9.0`), divergências de metadados (`.zenodo.json`, `CITATION.cff`, `README.md`) e separação de escopo editorial. | Substantivo |
| **Redação e reorganização estrutural** | Reorganização do material técnico existente (`artefatos/*.md`, `README.md`, apresentações) em estrutura de artigo acadêmico compatível com AMS/BSPM (`amsart`), criação de minutas de folha de rosto, cartas de apresentação e comentários ao editor. | Substantivo (não se restringe à revisão gramatical) |
| **Tradução e revisão linguística** | Tradução técnica e revisão de terminologia matemática entre português brasileiro (`PT-BR`) e inglês acadêmico (`EN`), buscando equivalência 1:1 de conteúdo, ressalvas e limitações. | Substantivo |
| **Formatação LaTeX e compilação** | Criação e manutenção de arquivos `.tex` modulares (`amsart`, `amsmath`, `amsthm`, `booktabs`, `hyperref`, `cleveref`), adaptação de legendas (tabelas acima, figuras abaixo), compilação via Tectonic 0.17.0 e auditoria de metadados PDF. | Substantivo |
| **Produção de figuras** | Elaboração de diagramas vetoriais TikZ em escala de cinza (`fig_architecture_{en,pt}.tex`, `fig_rings_{en,pt}.tex`). *(A arte generativa `automato_primo_capa.png`, usada apenas no `README.md` e no preprint anterior, foi gerada por modelo de geração de imagens; **não** está incluída nos PDFs destinados ao BSPM.)* | Substantivo |
| **Apoio bibliográfico** | Consultas automatizadas às APIs oficiais do Crossref, Zenodo e ORCID para conferência de metadados (`23` referências Crossref + `1` Zenodo), criação de `references.bib` em estilo `amsplain` e registro de fontes pendentes (`Pépin 1877`, `Proth 1878`). | Apoio técnico (conferência humana em fonte primária recomendada) |
| **Engenharia de software prévia** | Apoio na implementação, refatoração, testes e documentação do motor Rust/WebAssembly (`rust-cyclotomic/`), interface web (`dist/`) e scripts de verificação (`checks/`), conforme histórico do projeto nesta conversa. | Substantivo (fora da criação de novos algoritmos nesta etapa editorial) |

---

## 3. O Que a IA **NÃO** Deve Declarar ou Assumir

- A IA **não** é autora nem coautora do manuscrito (não possui personalidade jurídica, não pode assumir responsabilidade pública nem assinar transferência de copyright).
- A IA **não** executou revisão matemática independente equivalente a parecer de especialista humano em teoria dos números.
- **Estado real da revisão humana nesta data (28/12/2026):** os manuscritos BSPM, traduções, cartas e declarações gerados nesta etapa **ainda aguardam leitura integral, validação matemática e aprovação final pelo autor Douglas Pompermayer**. Por isso, a declaração em `09_AI_Disclosure.txt` **não** afirma falsamente que essa revisão humana já foi concluída — ela está marcada explicitamente para confirmação final do autor antes do envio.

---

## 4. Checklist de Validação Humana Obrigatória Antes da Submissão

- [ ] Ler integralmente `01_Manuscript_Anonymous_EN.pdf` / `02_Manuscript_Identified_EN.pdf` e `03_Manuscript_Review_PT.pdf`.
- [ ] Verificar cada equação, prova (`thm:frobenius-binomial`, `prop:pascal-48-period`, `prop:r8-isomorphism`) e limitação declarada.
- [ ] Conferir se todas as ferramentas de IA usadas ao longo de toda a pesquisa (inclusive fora desta sessão) estão listadas acima.
- [ ] Conferir pessoalmente os metadados das referências bibliográficas citadas e dos benchmarks experimentais.
- [ ] Remover os colchetes `[FOR FINAL AUTHOR VALIDATION...]` de `09_AI_Disclosure.txt` e do manuscrito **somente após** concluir a revisão humana e assumir integralmente a responsabilidade pelo texto.
