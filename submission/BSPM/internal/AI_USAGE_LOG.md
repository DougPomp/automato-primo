# Registro Interno de Uso de Ferramentas de Inteligência Artificial (`AI_USAGE_LOG.md`)

**Projeto:** Autômato Primo (`v9.0.1`)  
**Autor humano responsável:** Douglas Pompermayer (ORCID: `0009-0005-0398-3895`)  
**Finalidade deste arquivo:** Registro interno transparente para conformidade com as diretrizes **COPE** (adotadas pelo *Boletim da Sociedade Paranaense de Matemática* — BSPM) e a política oficial de IA da **AMS** (*Mathematics of Computation*). **Nenhuma ferramenta de IA é listada como autora ou coautora.**  
**Última atualização:** 29 de dezembro de 2026  

---

## 1. Ferramentas e Modelos Utilizados

| Ferramenta / Ambiente | Modelo / Família | Período / Contexto | Natureza do Uso |
| :--- | :--- | :--- | :--- |
| **Google Antigravity** (assistente agêntico de desenvolvimento e edição) | **Google Gemini** (incluindo o orquestrador **Gemini Neon** e subagentes especializados) | Ao longo de meses no desenvolvimento do repositório (`v1`–`v9.0.1`), consolidação acadêmica (`docs/scientific-manuscript`) e adequação editorial BSPM/AMS (2026) | **Confirmado pelo autor:** documentação, criação de código e auxílio na pesquisa (compreensão de ideias e testes iterativos ao longo de meses). Tarefas editoriais adicionais documentadas nesta sessão na Seção 2 abaixo. |
| **OpenAI ChatGPT** | **`[versão exata não confirmada — autor relatou "GPT 6.3" e mencionou nome adicional que soou como "Astra", com grafia não confirmada; não incluído nos manuscritos]`** | Ao longo de meses durante o projeto/preparação | **Confirmado pelo autor:** documentação, criação de código e auxílio na pesquisa (apresentou ideias à ferramenta para ajudar a entendê-las, criá-las e testá-las ao longo de meses). **`[Eventuais papéis adicionais não confirmados permanecem pendentes]`** |

*(Se outras ferramentas de IA — como Codex, Copilot ou revisores gramaticais automáticos — foram utilizadas diretamente por Douglas em etapas anteriores fora desta sessão, o autor deve adicioná-las explicitamente nesta tabela antes da submissão.)*

---

## 2. Atividades Efetivamente Executadas com Apoio do Google Gemini (Antigravity)

| Categoria | Descrição Fiel do Uso | Envolvimento Técnico / Editorial |
| :--- | :--- | :--- |
| **Organização documental e auditoria** | Leitura integral do repositório, identificação de inconsistências de versão (`v3`/`v8.1`/`v9.0`), divergências de metadados (`.zenodo.json`, `CITATION.cff`, `README.md`) e separação de escopo editorial. | Substantivo |
| **Redação e reorganização estrutural** | Reorganização do material técnico existente (`artefatos/*.md`, `README.md`, apresentações) em estrutura de artigo acadêmico compatível com AMS/BSPM (`amsart` + `amsplain` + MSC 2020), criação de minutas de folha de rosto, cartas de apresentação e comentários ao editor. | Substantivo (não se restringe à revisão gramatical) |
| **Tradução e revisão linguística** | Tradução técnica e revisão de terminologia matemática entre português brasileiro (`PT-BR`) e inglês acadêmico (`EN`), buscando equivalência 1:1 de conteúdo, ressalvas e limitações. | Substantivo |
| **Formatação LaTeX e compilação** | Criação e manutenção de arquivos `.tex` modulares (`amsart`, `amsmath`, `amsthm`, `booktabs`, `hyperref`, `cleveref`), adaptação de legendas (tabelas acima, figuras abaixo), compilação via Tectonic 0.17.0 e auditoria de metadados PDF. | Substantivo |
| **Produção de figuras** | Elaboração de diagramas vetoriais TikZ em escala de cinza (`fig_architecture_{en,pt}.tex`, `fig_rings_{en,pt}.tex`). *(A arte generativa `automato_primo_capa.png`, usada apenas no `README.md` e no preprint anterior, foi gerada por modelo de geração de imagens; **não** está incluída nos PDFs destinados ao BSPM.)* | Substantivo |
| **Apoio bibliográfico** | Consultas automatizadas às APIs oficiais do Crossref, Zenodo, ORCID e transcrições Wikisource para conferência de metadados (`25` entradas verificadas: `23` Crossref + `1` Zenodo + `1` fonte primária **Proth 1878**), criação de `references.bib` em estilo `amsplain` e registro da única fonte pendente (**Pépin 1877**). | Apoio técnico (conferência humana em fonte primária recomendada) |
| **Engenharia de software prévia** | Apoio na implementação, refatoração, testes e documentação do motor Rust/WebAssembly (`rust-cyclotomic/`), interface web (`dist/`) e scripts de verificação (`checks/`), conforme histórico do projeto nesta conversa. | Substantivo (fora da criação de novos algoritmos nesta etapa editorial) |

---

## 3. O Que a IA **NÃO** Deve Declarar ou Assumir

- A IA **não** é autora nem coautora do manuscrito (não possui personalidade jurídica, não pode assumir responsabilidade pública nem assinar transferência de copyright).
- A IA **não** executou revisão matemática independente equivalente a parecer de especialista humano em teoria dos números.
- **Estado real da revisão humana nesta data (29/12/2026):** o autor confirmou: (a) uso de **OpenAI ChatGPT** (*versão exata não confirmada*) e **Google Gemini** (incluindo o orquestrador **Gemini Neon**) para documentação, criação de código e auxílio na pesquisa (compreensão, criação e testes iterativos ao longo de meses); (b) **Financiamento:** pesquisa independente, sem nenhum financiamento externo (custeou pessoalmente computador, IA e energia elétrica); (c) **Conflitos de Interesse:** nenhum interesse financeiro externo nem relação pessoal relevante, tendo criado a licença no GitHub e desejando manter sua titularidade; (d) **Patentes:** nenhum pedido formal depositado e nenhuma patente concedida (apenas registro no GitHub com assinaturas e hashes criptográficos — não tratados como patente, sem inferência de efeito jurídico); e (e) **Agradecimentos:** nenhum a pessoas ou instituições externas (*"fiz tudo sozinho"*). Permanecem **pendentes**: confirmação escrita da designação exata da versão do ChatGPT/GPT (o autor relatou `"GPT 6.3"` e citou um nome adicional que soou aproximadamente como `"Astra"`, cuja grafia não foi compreendida com segurança e **foi deliberadamente omitida dos manuscritos** até esclarecimento por escrito), eventuais papéis adicionais de IA, confirmação final da redação de **autoria integral** (considerando a assistência iterativa de IA) e leitura/validação humana integral linha a linha. Por isso, a declaração em `09_AI_Disclosure.txt` **não** afirma falsamente que essa revisão humana já foi concluída.

---

## 4. Checklist de Validação Humana Obrigatória Antes da Submissão

- [ ] Esclarecer por escrito (1) a designação exata do modelo **OpenAI ChatGPT/GPT** exibida na interface (o autor relatou `"GPT 6.3"` — mantendo `"versão exata não confirmada"` até confirmação exata), (2) a grafia correta do nome adicional que soou como `"Astra"` (*não* incluído nos manuscritos até confirmação) e (3) se houve algum papel adicional além de documentação, criação de código e auxílio na pesquisa/testes iterativos já confirmados.
- [ ] Ler integralmente os manuscritos finais em inglês e português.
- [ ] Verificar cada equação, prova (`thm:frobenius-binomial`, `prop:pascal-48-period`, `prop:r8-isomorphism`) e limitação declarada.
- [ ] Conferir se todas as ferramentas de IA usadas ao longo de toda a pesquisa (inclusive fora desta sessão) estão listadas acima.
- [ ] Conferir pessoalmente os metadados das `25` referências bibliográficas citadas e dos benchmarks experimentais.
- [ ] Remover os colchetes `[DRAFT / FOR FINAL AUTHOR VALIDATION...]` de `09_AI_Disclosure.txt` e do manuscrito **somente após** concluir a revisão humana e assumir integralmente a responsabilidade pelo texto.
