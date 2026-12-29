# Checklist Prático de Pré-Submissão — *Autômato Primo*

Este checklist destina-se ao **autor (Douglas Pompermayer)** antes de qualquer submissão futura a periódico ou conferência. Nenhum item abaixo deve ser assumido como concluído sem verificação manual direta.

---

## 1. Ética Editorial e Submissão Única (Bloqueante)
- [ ] Confirmar o status formal da submissão ativa em *Mathematics of Computation* (AMS) — identificador oficial **`261228-Pompemayer`** (*preservado verbatim*). Em **29/12/2026** foi enviado e-mail à AMS solicitando correção para `Pompermayer` e autorização para substituir o documento de 2 páginas pelo manuscrito completo de 15 páginas (resposta pendente).
- [ ] Garantir que **não** existe submissão simultânea nem sobreposição substancial com outro manuscrito em avaliação.
- [ ] Caso opte por outro veículo após eventual decisão final/retirada formal, preparar carta de apresentação (*cover letter*) transparente descrevendo o histórico de preprints/software público.
- [ ] Verificar a aderência do texto final ao escopo do veículo escolhido (consultar [`REVISTAS_E_SUBMISSAO.md`](REVISTAS_E_SUBMISSAO.md)).

## 2. Propriedade Industrial, Licença e Dados Externos
- [ ] **Avaliar estratégia de patentes antes de nova divulgação pública:** consultar profissional de propriedade industrial (Lei nº 9.279/1996, Art. 12 / prazos de graça e *prior art* internacional), lembrando que repositório, PDFs e Zenodo já são públicos.
- [ ] Conferir compatibilidade da licença *Autômato Primo Non-Commercial Source-Available License v1.0* com a política de software do veículo (observar que *SoftwareX* exige licença OSI e *ACM TOMS/CALGO* exige confirmação prévia).
- [x] Sobrenome corrigido diretamente no registro do Zenodo (`10.5281/zenodo.25724652`, `"Pompermayer, Douglas"`, mantendo DOI e `v9.0.1`) e protegido no CI via `checks/publication_metadata.py` (**concluído em 29/12/2026**).
- [ ] *(Opcional)* Preencher campos extras vazios no painel do Zenodo (`license`, `keywords`, `related_identifiers`).
- [ ] Confirmar que os registros do ORCID (`0009-0005-0398-3895`) estão atualizados e consistentes com a autoria do manuscrito.
- [ ] Verificar e corrigir divergências de documentação interna listadas em `AUDITORIA_REPOSITORIO.md` (ex.: menção antiga a `420` polinômios de Hilbert em `LICENSE`/`PATENTS.md`, se aplicável).

## 3. Autoria, Declarações e Transparência
- [x] E-mail autorizado do autor correspondente preenchido (`contatoinfomega@gmail.com`) em `CITATION.cff` e nos manuscritos.
- [ ] Confirmar afiliação honesta (`Pesquisador Independente` / `Independent Researcher`) e ORCID `0009-0005-0398-3895`.
- [ ] Redigir e aprovar pessoalmente todas as declarações atualmente marcadas como `[Pendente de confirmação final do autor]`:
  - [ ] Financiamento (*Funding*);
  - [ ] Conflitos de interesse (*Competing Interests*);
  - [ ] Agradecimentos (*Acknowledgments*);
  - [ ] Contribuições de autoria (*Author Contributions*);
  - [ ] **Uso de ferramentas de IA generativa** (nome, versão, finalidade e escopo — obrigatório na maioria das editoras, incluindo Taylor & Francis, Elsevier e ACM quando afeta pesquisa/código).
- [ ] Assegurar explicitamente que nenhuma ferramenta de IA consta como coautora.
- [ ] Manter a nota clara de que o DOI do Zenodo identifica arquivamento persistente de software, **não** revisão por pares.

## 4. Rigor Matemático e Escopo Técnico
- [ ] Resolver ou recortar formalmente todos os itens listados em `PENDENCIAS_MATEMATICAS.md` (provas formais faltantes e temas fora do escopo como fatoração/Williams $p+1$/SIQS/RSA).
- [ ] Submeter demonstrações, enunciados e classificações epistêmicas (Definição / Resultado Clássico / Proposição / Observação / Evidência Experimental / Resultado Computacional) a revisão matemática especializada independente, se possível.
- [ ] Confirmar que **todas** as alegações de desempenho, complexidade e novidade são neutras, reproduzíveis e não exageradas.
- [ ] Separar claramente **tempos medidos** de **estimativas** (ex.: `APR-CL 4.096 bits`) e indicar exatamente hardware, SO, compilador (`rustc`), Node e commit/versão utilizados.
- [ ] Validar os certificados JSON mencionados no texto com o verificador independente local descrito no repositório.

## 5. Bibliografia e Citações
- [ ] Conferir manualmente no fac-símile primário da BnF/Gallica as referências históricas pendentes em [`BIBLIOGRAFIA_VERIFICACAO.md`](BIBLIOGRAFIA_VERIFICACAO.md) (**Pépin, 1877** e **Proth, 1878**) **antes** de incluí-las em `references.bib`.
- [ ] Conferir que **100%** das chaves `\cite{...}` resolvem em `paper/references.bib` sem erros nem `[?]`.
- [ ] Confirmar que todas as entradas citadas têm DOI/URL funcionais e metadados consistentes com a revista-alvo.
- [ ] Se a revista adotar revisão *double-anonymized* (ex.: *Cryptologia*, *PRIMUS* ou outra que exija), **remover** nomes, ORCID, links do GitHub/Zenodo identificáveis e autocitações diretas da cópia de avaliação.

## 6. Formatação, Compilação e Qualidade Visual
- [ ] Confirmar diretamente na página oficial do veículo escolhido: template LaTeX exigido (`amsart`, `elsarticle`, `acmart`, `llncs`, T&F), limite de páginas, política de preprints, política de IA e valor atual de APC.
- [ ] Recompilar o manuscrito no template oficial (Overleaf, TeX Live ou Tectonic) e verificar **zero erros**, **zero referências indefinidas** (`\ref`/`\cref`) e **zero citações indefinidas** (`\cite`).
- [ ] Revisar o PDF gerado página a página: quebras de página, tabelas `booktabs`, margens, equações sem *overfull hbox* severo e metadados PDF.
- [ ] Verificar legibilidade de todas as figuras TikZ e rasterizadas **em escala de cinza** (impressão monocromática).
- [ ] Conferir consistência dos códigos **MSC 2020** (`11Y11, 11Y16, 11-04, 68W30`) e palavras-chave.

## 7. Pacote de Reprodutibilidade e Submissão
- [ ] Congelar a tag/commit do repositório que corresponde exatamente aos resultados reportados no artigo.
- [ ] Testar instruções de compilação e reprodução dos benchmarks a partir do repositório limpo.
- [ ] Preparar *cover letter*, destaques (*highlights*, se exigidos), tabela de metadados de software (se aplicável) e lista de possíveis revisores (se solicitada pelo portal).
- [ ] Conferir taxas aplicáveis (submissão, APC opcional, inscrição em conferência caso ICMS) **diretamente** no site oficial antes de clicar em submeter.
- [ ] Fazer revisão final ortográfica e terminológica em todo o texto (equivalência PT-BR ↔ EN, caso mantenha versão bilíngue arquivada).
