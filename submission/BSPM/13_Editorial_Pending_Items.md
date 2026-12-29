# Pendências Editoriais, Científicas e Decisões do Autor (`BSPM`)

**Data:** 29 de dezembro de 2026  
**Classificação atual do pacote:** **B e C** — *Pendente de revisão científica especializada* e *Pendente de decisões/confirmações finais do autor* (**não** pronto para submissão automática). *(Nota: o bloqueio de submissão simultânea na AMS foi **removido** em 29/12/2026 após status `Withdrawn`.)*

---

## 1. Pendências Imediatas do Autor (Antes de Enviar)

1. **Histórico AMS encerrado (sem bloqueio de submissão simultânea ativa):**
   - A submissão anterior de 2 páginas em português à *Mathematics of Computation* (AMS) foi originalmente atribuída como `261228-Pompemayer`, corrigida pela AMS para **`261228-Pompermayer`**, e agora aparece como **`Withdrawn`** (29/12/2026) porque a AMS publica artigos **apenas em inglês ou francês**.
   - **Ação restante:** escolher o periódico-alvo definitivo (**AMS MCOM em inglês** — ver `paper/supplementary/AMS_MCOM_REQUIREMENTS.md` — vs. **BSPM**).
2. **Revisão humana integral e aprovação pelo autor:**
   - Os manuscritos, cartas e declarações de IA preparados nesta etapa precisam ser lidos linha a linha e validados por **Douglas Pompermayer** antes de remover os marcadores `[DRAFT / FOR FINAL AUTHOR VALIDATION]`.
3. **Declarações editoriais — confirmadas pelo autor em 29/12/2026 vs. ainda pendentes:**
   - **Financiamento (confirmado):** pesquisa independente, **sem nenhum financiamento externo**; o autor custeou pessoalmente computador, ferramentas de IA e energia elétrica.
   - **Conflitos de Interesse e Titularidade (confirmados):** **nenhum interesse financeiro externo nem relação pessoal relevante**. O autor criou o software e sua licença no GitHub (`LICENSE`, preservada sem alteração) e deseja manter sua titularidade (*"eu que fiz"*).
   - **Situação de Patentes (confirmada):** o autor **não fez nenhum pedido formal de patente e não possui patente concedida**; apenas registrou o projeto no GitHub com assinaturas e hashes criptográficos (explicitamente **não** tratados como patente, sem inferência de efeito jurídico). `LICENSE` e `PATENTS.md` não foram alterados.
   - **Agradecimentos (confirmados):** **nenhum** a pessoas ou instituições externas (*"fiz tudo sozinho"*; declaração de uso de IA mantida separada).
   - **Uso de IA (parcialmente confirmado):** **OpenAI ChatGPT** (*versão exata não confirmada*; o autor relatou `"GPT 6.3"` e mencionou um nome adicional que soou aproximadamente como `"Astra"`, com grafia não compreendida com segurança e **deliberadamente omitido dos manuscritos** até esclarecimento por escrito) e **Google Gemini** (incluindo o orquestrador **Gemini Neon**, no Google Antigravity) para documentação, criação de código e auxílio na pesquisa (compreensão, criação e testes iterativos ao longo de meses). Permanecem pendentes a confirmação escrita da versão exata do ChatGPT/GPT, a grafia exata do nome adicional e eventuais papéis adicionais.
   - **Ainda pendentes do autor:** confirmação final da redação de **autoria integral** (conciliando *"eu que fiz"* / *"fiz tudo sozinho"* com o uso iterativo de IA divulgado), decisão sobre **transferência de copyright do texto do artigo** (BSPM/SPM CC BY 4.0 ou AMS) vs. desejo de manter titularidade, leitura humana integral linha a linha e assinatura pessoal da carta de apresentação.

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
3. **Atualização futura de `LICENSE` e `PATENTS.md`:** ambos foram **preservados intocados** nesta etapa (conforme Seção 14 da missão BSPM) e ainda citam `420` polinômios de Hilbert em vez de `1.638` Hilbert+Weber da `v9.0.1`. Se desejar atualizá-los, faça isso em um PR/commit jurídico separado.
4. **Apresentações originais (`Apresentacao_*.pdf`):** ainda não contêm ORCID, DOI Zenodo nem links `/URI` clicáveis; Slide 12 do PDF de foco mistura cabeçalho `v3 (16t)` com números `v9.0 (12t)`.
