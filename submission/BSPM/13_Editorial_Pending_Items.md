# Pendências Editoriais, Científicas e Decisões do Autor (`BSPM`)

**Data:** 29 de dezembro de 2026  
**Classificação atual do pacote:** **B e C** — *Pendente de revisão científica especializada* e *Pendente de decisões/confirmações finais do autor* (**não** pronto para submissão automática). *(Nota: o bloqueio de submissão simultânea na AMS foi **removido** em 29/12/2026 após status `Withdrawn`.)*

---

## 1. Pendências Imediatas do Autor (Antes de Enviar)

1. **Revista-alvo, editor, seção e AMS:**
   - **Nenhuma revista escolhida no momento**; **editor sugerido e seção permanecem indefinidos** até escolha futura.
   - A *Mathematics of Computation* (AMS) foi **descartada** como periódico-alvo (histórico preservado: `261228-Pompemayer` → `261228-Pompermayer` → **`Withdrawn`** em 29/12/2026, porque a AMS publica apenas em inglês ou francês; **sem submissão simultânea ativa**).
   - **Titularidade do artigo:** o autor deseja **manter a titularidade/copyright do artigo** (**nenhuma cessão presumida**). Atenção: a transferência automática de copyright do BSPM à SPM conflita com essa exigência.
2. **Leitura humana integral e aprovação da autoria (NÃO concluídas):**
   - O autor **ainda não leu o manuscrito atualizado**. A leitura completa linha a linha, a **aprovação da declaração de autoria** e a assinatura de eventual carta permanecem **pendentes**.
3. **Declarações editoriais — confirmadas pelo autor em 29/12/2026 vs. pendentes:**
   - **Financiamento (confirmado):** pesquisa independente, **sem nenhum financiamento externo**; o autor custeou pessoalmente computador, ferramentas de IA e energia elétrica.
   - **Conflitos de Interesse e Licença do Código (confirmados):** **nenhum interesse financeiro externo nem relação pessoal relevante**. `LICENSE` foi **atualizada em português e inglês** (preservando demais condições) para explicitar: usos não comerciais permitidos, acordo escrito prévio para uso comercial e **citação obrigatória de Douglas Pompermayer (*Autômato Primo*) sempre que terceiros utilizarem sua criação**.
   - **Situação de Patentes (confirmada):** o autor **deseja patente no futuro, mas não depositou nenhum pedido formal nem obteve patente**; apenas registrou o projeto no GitHub com assinaturas e hashes criptográficos (explicitamente **não** tratados como patente, sem inferência de efeito jurídico). `PATENTS.md` não foi alterado.
   - **Agradecimentos (confirmados):** **nenhum** a pessoas ou instituições externas (*"fiz tudo sozinho"*; divulgação de IA separada).
   - **Uso de IA (confirmado quanto às ferramentas e funções):** **nenhuma outra IA** além de **OpenAI ChatGPT** (*relatado e soletrado como **`"GPT Astra 6.3"`***) e **Google Gemini** (incluindo **Gemini Neon**), ambas usadas também com **auxílio na redação**, além de documentação, criação de código e pesquisa/testes iterativos ao longo de meses.
   - **Ainda pendentes:** leitura do manuscrito atualizado pelo autor, aprovação da **declaração de autoria**, escolha futura de revista compatível com manter a titularidade do artigo, editor e seção.

---

## 2. Pendências Científicas (Revisão Matemática Especializada)

Conforme detalhado em [`paper/supplementary/PENDENCIAS_MATEMATICAS.md`](../../paper/supplementary/PENDENCIAS_MATEMATICAS.md):

1. Escada ortogonal `r = 8 × R_D`: sem prova de ausência de pseudoprimos conjuntos para $N > 200.000$ (relatada estritamente como evidência experimental em $[3, 200.000]$).
2. Cota combinatória assimétrica e não-colisão de pares recíprocos em `phi-opt`: falta demonstração lema a lema autocontida.
3. NTT de Goldilocks de 1 primo: falta prova explícita da margem máxima sem *overflow* módulo $2^{64} - 2^{32} + 1$.
4. `T_TABLE` de `aprcl.rs` até $t = 245.044.800$: falta prova formal de todos os casos de borda ($p=2, k \ge 3$) e invariância do particionamento CRT em paralelo.
5. `1.218` polinômios de classe de Weber: falta conferência cruzada independente dos coeficientes em $\mathbb{Z}[X]$ contra bases canônicas (ex.: PARI/GP / CM / Enge).
6. Heurísticas de busca em `ecpp.rs`: explicitar ausência de garantia de completude/terminação universal (distinta da correção determinística do verificador).
7. Gramática estrita de `cert.rs` (`automato-primo-cert-v1`): falta especificação formal e verificador independente fora de Rust (Python / PARI/GP).
8. **Fonte primária histórica pendente:** confirmar o fac-símile original de **Pépin (1877)** antes de adicioná-lo a `10_References.bib`. *(**Proth 1878** já foi verificado em 29/12/2026 na p. 926 do Tome 87 via Wikisource e incluído nos 3 arquivos `.bib` — **25 entradas verificadas**.)*
9. **Reprodutibilidade experimental:** completar `APR-CL 2^{4096}-2549` na `v9.0`, incluir certificado `M_{44497}` em `dist/certs/`, criar script único `bench_repro.{ps1,sh}` e replicar em Linux x86_64 / ARM64 (e idealmente comparar com `Primo`/`PARI/GP`/`FLINT`).

---

## 3. Pendências Editoriais e Jurídicas (BSPM)

1. **Transferência de copyright (SPM) + CC BY 4.0 vs. licença não-comercial e patentes:**
   - Ver `internal/COPYRIGHT_AND_LICENSE_ANALYSIS.md`. Confirmar com o editor que a licença CC BY 4.0 / transferência de copyright cobre **apenas o texto do artigo**, deixando `LICENSE` e `PATENTS.md` do software intactos. Avaliar com especialista em propriedade industrial o impacto de divulgação pública (*prior art* / período de graça de 12 meses no Brasil, Lei nº 9.279/1996, Art. 12).
2. **Template LaTeX e versão da MSC:**
   - Confirmar se o BSPM aceita o PDF inicial em `amsart` + `amsplain` + `\subjclass[2000]` (por causa das incompatibilidades de `BSPMsample.sty` 2004 e da divergência `AMS 2000` vs. `\2010mathclass`).
3. **Adequação da seção (*Research Articles* vs. *Expository Papers* / *Notes*):**
   - O rascunho de consulta prévia está pronto (não enviado) em `internal/PRIOR_PUBLICATION_OVERLAP_AND_INQUIRY.md`.
4. **Sobreposição no *Crossref Similarity Check*:**
   - A branch `docs/scientific-manuscript` (PR #1), o `README.md`, relatórios técnicos e slides públicos podem gerar alertas de similaridade. Declarar explicitamente ao editor (já incluído em `05_Cover_Letter_EN.pdf` e `07_Comments_To_Editor_EN.txt`).

---

## 4. Pendências de Metadados Externos e Repositório

1. **Zenodo (`10.5281/zenodo.25724652`):** **sobrenome corrigido e concluído em 29/12/2026** (`"Pompermayer, Douglas"`, confirmado na API pública mantendo DOI e `v9.0.1`; protegido no CI pelo workflow `Publication metadata` / `checks/publication_metadata.py`, commit `49f45355` da `main`). Restam apenas campos opcionais (`license`, `keywords`, `related_identifiers`) no painel do Zenodo (`internal/COPYRIGHT_AND_LICENSE_ANALYSIS.md` §3).
2. **Release `v9.0.1` no GitHub:** anexar binários/PDFs ou registrar claramente que os binários estão na `v9.0.0`.
3. **Alinhamento futuro opcional de `PATENTS.md` (e seção descritiva de `LICENSE`):** `LICENSE` foi atualizada apenas na Seção 2 (EN/PT-BR) para explicitar uso não comercial, acordo escrito prévio para uso comercial e citação obrigatória. `PATENTS.md` permaneceu **intocado** e, assim como o trecho técnico da Seção 4 de `LICENSE`, ainda cita `420` polinômios de Hilbert em vez de `1.638` Hilbert+Weber da `v9.0.1` — qualquer ajuste jurídico adicional fica para decisão futura separada do autor.
4. **Apresentações originais (`Apresentacao_*.pdf`):** ainda não contêm ORCID, DOI Zenodo nem links `/URI` clicáveis; Slide 12 do PDF de foco mistura cabeçalho `v3 (16t)` com números `v9.0 (12t)`.
