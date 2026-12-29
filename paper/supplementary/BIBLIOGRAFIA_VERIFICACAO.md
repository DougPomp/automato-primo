# Verificação Bibliográfica — *Autômato Primo*

**Data da verificação:** 2026-12-28 (atualizado em **2026-12-29** com fonte primária de Proth 1878 e correção do sobrenome no Zenodo)  
**Fontes oficiais consultadas:** Crossref REST API (`https://api.crossref.org/works/<DOI>`), Zenodo REST API (`https://zenodo.org/api/records/25724652` e `25724651`), transcrição de fac-símile primário na Wikisource francesa (*Comptes rendus*, Tome 87, 1878, p. 926), além de conferência complementar de volumes-mãe da Springer LNCS e paginação histórica.  
**Arquivo auditado:** [`paper/references.bib`](../references.bib)

---

## Resumo da Auditoria

| Categoria | Quantidade |
| :--- | :---: |
| Entradas em `paper/references.bib` (e cópias BSPM) | **25** |
| Status `VERIFICADO CROSSREF` | **23** |
| Status `VERIFICADO ZENODO` | **1** |
| Status `VERIFICADO FONTE PRIMÁRIA` | **1** |
| Status `PENDENTE` (registradas apenas abaixo, **fora** dos `.bib`) | **1** |
| Duplicatas encontradas / removidas | **0** |
| Referências fictícias ou com metadados presumidos | **0** |
| Entradas pré-existentes auditadas (16 Crossref + 1 Zenodo) | **17** |
| Novas entradas clássicas verificadas e incorporadas (7 Crossref + 1 fonte primária) | **8** |

### Convenções e Normalizações Aplicadas em `paper/references.bib`

1. **Ordenação cronológica** (`1878` → `2026`) para facilitar auditoria visual.
2. **Padronização de chaves BibTeX:** mantidas todas as 17 chaves originais (evitando quebra de `\cite{...}` em textos existentes), adotando o mesmo padrão para as 8 novas entradas (`psw1980`, `bailliewagstaff1980`, `cohen1993`, `crandallpomerance2005`, `lucas1878a`, `lucas1878b`, `lucas1878c`, `proth1878`).
3. **Campo `url` explícito:** adicionado `url = {https://doi.org/...}` em todas as entradas com DOI e a URL do fac-símile primário transcrito em `proth1878`.
4. **Tipo de entrada para software:** `pompermayer2026zenodo` foi normalizado de `@software` para `@misc` (mantendo compatibilidade universal com estilos BibTeX clássicos como `plain`, `amsplain`, `amsalpha` e `acmart`, sem alertas de tipo desconhecido).
5. **Acentuação LaTeX:** caracteres diacríticos normalizados com comandos LaTeX (`{\'e}`, `{\"o}`, `{\O}`, `{\c{c}}`, `{\^o}`) para compatibilidade tanto com pdfLaTeX quanto com XeLaTeX/Tectonic.
6. **Inclusão de fonte primária e omissão de pendente:** `Proth (1878)` foi verificado diretamente em 29/12/2026 na transcrição do fac-símile do *Tome 87* (p. 926) e adicionado aos 3 arquivos `.bib` (mantidos byte-a-byte idênticos: `paper/references.bib`, `submission/BSPM/10_References.bib` e `submission/BSPM/latex/references.bib`). **`Pépin (1877)`** permanece **fora** dos `.bib` por ausência de confirmação primária direta (listado na seção dedicada ao final).

---

## Tabela Completa de Verificação (`paper/references.bib`)

| # | Chave BibTeX | Tipo | Autores (normalizado) | Ano | Publicação (Vol./Núm./Págs.) | DOI | URL Oficial Conferida | Status | Notas de Auditoria |
| :-: | :--- | :--- | :--- | :-: | :--- | :--- | :--- | :--- | :--- |
| 1 | `lucas1878a` | `article` | Lucas, Édouard | 1878 | *Amer. J. Math.*, 1(2), 184–196 | `10.2307/2369308` | https://doi.org/10.2307/2369308 | `VERIFICADO CROSSREF` | Nova entrada. Crossref/JSTOR registra apenas página inicial `184`; faixa final `184--196` conferida em fontes secundárias de indexação do Vol. 1. |
| 2 | `lucas1878b` | `article` | Lucas, Édouard | 1878 | *Amer. J. Math.*, 1(3), 197–240 | `10.2307/2369311` | https://doi.org/10.2307/2369311 | `VERIFICADO CROSSREF` | Nova entrada. Crossref/JSTOR registra apenas página inicial `197` e sufixo `[Continued]`; faixa `197--240` conferida. |
| 3 | `lucas1878c` | `article` | Lucas, Édouard | 1878 | *Amer. J. Math.*, 1(4), 289–321 | `10.2307/2369373` | https://doi.org/10.2307/2369373 | `VERIFICADO CROSSREF` | Nova entrada. Crossref/JSTOR registra apenas página inicial `289`; faixa `289--321` conferida. |
| 4 | `proth1878` | `article` | Proth, François | 1878 | *C. R. Acad. Sci. Paris*, 87, 926 | — | https://fr.wikisource.org/wiki/Page:Comptes_rendus_hebdomadaires_des_s%C3%A9ances_de_l%E2%80%99Acad%C3%A9mie_des_sciences,_tome_087,_1878.djvu/932 | `VERIFICADO FONTE PRIMÁRIA` | Nova entrada (verificada em 29/12/2026). Página única `926` (o artigo seguinte, *Chimie minérale*, começa na própria p. 926); impresso como *"Note de M. E. Proth"*, título exato *"Théorèmes sur les nombres premiers"*. |
| 5 | `lehmer1930` | `article` | Lehmer, Derrick H. | 1930 | *Annals of Mathematics*, 31(3), 419–448 | `10.2307/1968235` | https://doi.org/10.2307/1968235 | `VERIFICADO CROSSREF` | Crossref registra `Lehmer, D. H.`, `The Annals of Mathematics` e apenas página inicial `419`; faixa completa `419--448` confirmada. |
| 6 | `miller1976` | `article` | Miller, Gary L. | 1976 | *J. Comput. System Sci.*, 13(3), 300–317 | `10.1016/S0022-0000(76)80043-8` | https://doi.org/10.1016/S0022-0000(76)80043-8 | `VERIFICADO CROSSREF` | Correspondência exata com JSON Crossref (Elsevier BV). |
| 7 | `bailliewagstaff1980` | `article` | Baillie, Robert; Wagstaff, Samuel S., Jr. | 1980 | *Math. Comp.*, 35(152), 1391–1417 | `10.1090/S0025-5718-1980-0583518-6` | https://doi.org/10.1090/S0025-5718-1980-0583518-6 | `VERIFICADO CROSSREF` | Nova entrada. Crossref omite sufixo `Jr.` em `Wagstaff, Samuel S.`; incluído conforme publicação original da AMS. |
| 8 | `psw1980` | `article` | Pomerance, Carl; Selfridge, J. L.; Wagstaff, Samuel S., Jr. | 1980 | *Math. Comp.*, 35(151), 1003–1026 | `10.1090/S0025-5718-1980-0572872-7` | https://doi.org/10.1090/S0025-5718-1980-0572872-7 | `VERIFICADO CROSSREF` | Nova entrada. Crossref omite sufixo `Jr.` em `Wagstaff, Samuel S.`; título exato confirmado (`25⋅10⁹`). |
| 9 | `apr1983` | `article` | Adleman, Leonard M.; Pomerance, Carl; Rumely, Robert S. | 1983 | *Annals of Mathematics*, 117(1), 173–206 | `10.2307/2006975` | https://doi.org/10.2307/2006975 | `VERIFICADO CROSSREF` | Crossref/JSTOR registra `The Annals of Mathematics` e apenas página inicial `173`; faixa `173--206` confirmada. |
| 10 | `cohenlenstra1984` | `article` | Cohen, Henri; Lenstra, Hendrik W., Jr. | 1984 | *Math. Comp.*, 42(165), 297–330 | `10.1090/S0025-5718-1984-0726006-X` | https://doi.org/10.1090/S0025-5718-1984-0726006-X | `VERIFICADO CROSSREF` | Crossref registra iniciais (`Cohen, H.` e `Lenstra, H. W.`); nomes completos e `Jr.` mantidos em conformidade com a edição AMS. |
| 11 | `montgomery1985` | `article` | Montgomery, Peter L. | 1985 | *Math. Comp.*, 44(170), 519–521 | `10.1090/S0025-5718-1985-0777282-X` | https://doi.org/10.1090/S0025-5718-1985-0777282-X | `VERIFICADO CROSSREF` | Correspondência exata com JSON Crossref (AMS). |
| 12 | `barrett1987` | `inproceedings` | Barrett, Paul | 1987 | *CRYPTO '86*, LNCS 263, 311–323 | `10.1007/3-540-47721-7_24` | https://doi.org/10.1007/3-540-47721-7_24 | `VERIFICADO CROSSREF` | Crossref do capítulo omite `year`/`volume`; `year=1987` e editor `Odlyzko, Andrew M.` confirmados via DOI do volume-mãe (`10.1007/3-540-47721-7`); `volume=263` confirmado via SpringerLink. |
| 13 | `bach1990` | `article` | Bach, Eric | 1990 | *Math. Comp.*, 55(191), 355–380 | `10.1090/S0025-5718-1990-1023756-8` | https://doi.org/10.1090/S0025-5718-1990-1023756-8 | `VERIFICADO CROSSREF` | Correspondência exata com JSON Crossref (AMS). |
| 14 | `atkinmorain1993` | `article` | Atkin, A. O. L.; Morain, François | 1993 | *Math. Comp.*, 61(203), 29–68 | `10.1090/S0025-5718-1993-1199989-X` | https://doi.org/10.1090/S0025-5718-1993-1199989-X | `VERIFICADO CROSSREF` | Crossref registra `Morain, F.`; prenome `François` mantido conforme padrão bibliográfico. |
| 15 | `cohen1993` | `book` | Cohen, Henri | 1993 | *GTM* 138, Springer Berlin Heidelberg | `10.1007/978-3-662-02945-9` | https://doi.org/10.1007/978-3-662-02945-9 | `VERIFICADO CROSSREF` | Nova entrada. Crossref confirma título, série GTM, ano `1993`, eBook ISBN `9783662029459` e softcover `9783642081422`; volume `138` omitido no JSON Crossref, confirmado via registros bibliográficos Springer. |
| 16 | `rodseth1994` | `article` | Rödseth, Øystein J. | 1994 | *BIT Numerical Mathematics*, 34(3), 451–454 | `10.1007/BF01935653` | https://doi.org/10.1007/BF01935653 | `VERIFICADO CROSSREF` | Crossref registra `BIT` e `Rödseth, Ö. J.`; nome completo `Øystein J.` e subtítulo atual da revista preservados. |
| 17 | `yuizagier1997` | `article` | Yui, Noriko; Zagier, Don | 1997 | *Math. Comp.*, 66(220), 1645–1662 | `10.1090/S0025-5718-97-00854-5` | https://doi.org/10.1090/S0025-5718-97-00854-5 | `VERIFICADO CROSSREF` | Correspondência exata com JSON Crossref (AMS). |
| 18 | `goldwasserkilian1999` | `article` | Goldwasser, Shafi; Kilian, Joe | 1999 | *Journal of the ACM*, 46(4), 450–472 | `10.1145/320211.320213` | https://doi.org/10.1145/320211.320213 | `VERIFICADO CROSSREF` | Correspondência exata com JSON Crossref (ACM). |
| 19 | `aks2004` | `article` | Agrawal, Manindra; Kayal, Neeraj; Saxena, Nitin | 2004 | *Annals of Mathematics*, 160(2), 781–793 | `10.4007/annals.2004.160.781` | https://doi.org/10.4007/annals.2004.160.781 | `VERIFICADO CROSSREF` | Correspondência exata com JSON Crossref. |
| 20 | `crandallpomerance2005` | `book` | Crandall, Richard; Pomerance, Carl | 2005 | 2nd ed., Springer New York | `10.1007/0-387-28979-8` | https://doi.org/10.1007/0-387-28979-8 | `VERIFICADO CROSSREF` | Nova entrada. Crossref confirma título `Prime Numbers`, subtítulo `A Computational Perspective`, ano `2005`, ISBN `9780387252827` (impresso) e `9780387289793` (eBook). Campo `edition` ausente no JSON Crossref; 2ª ed. confirmada no catálogo Springer do ISBN `0-387-25282-7`. |
| 21 | `bodrato2007` | `inproceedings` | Bodrato, Marco | 2007 | *WAIFI 2007*, LNCS 4547, 116–133 | `10.1007/978-3-540-73074-3_10` | https://doi.org/10.1007/978-3-540-73074-3_10 | `VERIFICADO CROSSREF` | Crossref do capítulo omite `year`/`volume`; `year=2007` e editores `Carlet, Claude; Sunar, Berk` confirmados via DOI do volume-mãe (`10.1007/978-3-540-73074-3`); `volume=4547` confirmado via SpringerLink. |
| 22 | `enge2009` | `article` | Enge, Andreas | 2009 | *Math. Comp.*, 78(267), 1809–1824 | `10.1090/S0025-5718-09-02199-1` | https://doi.org/10.1090/S0025-5718-09-02199-1 | `VERIFICADO CROSSREF` | Correspondência exata com JSON Crossref (AMS). |
| 23 | `haas2017` | `inproceedings` | Haas, Andreas et al. (9 autores) | 2017 | *PLDI 2017*, ACM, 185–200 | `10.1145/3062341.3062363` | https://doi.org/10.1145/3062341.3062363 | `VERIFICADO CROSSREF` | Crossref registra `Bastien, JF`; mantida pontuação `J. F.` para consistência tipográfica. |
| 24 | `lenstrapomerance2019` | `article` | Lenstra, Hendrik W., Jr.; Pomerance, Carl B. | 2019 | *J. Eur. Math. Soc.*, 21(4), 1229–1269 | `10.4171/JEMS/861` | https://doi.org/10.4171/JEMS/861 | `VERIFICADO CROSSREF` | Inicial do meio `B.` adicionada em `Pomerance, Carl B.` conforme registro exato da Crossref/EMS. |
| 25 | `pompermayer2026zenodo` | `misc` | Pompermayer, Douglas | 2026 | Zenodo (`v9.0.1`, `2026-12-28`) | `10.5281/zenodo.25724652` | https://doi.org/10.5281/zenodo.25724652 | `VERIFICADO ZENODO` | Confirmado na API Zenodo (`/api/records/25724652` e `25724651`). Ver observações críticas abaixo. |

---

## Notas Específicas sobre o Registro Zenodo (`pompermayer2026zenodo`)

Metadados retornados diretamente pela API oficial do Zenodo em `2026-12-28`:
- **Version DOI:** `10.5281/zenodo.25724652` (`https://doi.org/10.5281/zenodo.25724652`)
- **Concept DOI:** `10.5281/zenodo.25724651` (`https://doi.org/10.5281/zenodo.25724651`)
- **HTML URL:** `https://zenodo.org/records/25724652`
- **Título:** `Autômato Primo`
- **Versão:** `v9.0.1`
- **Data de publicação:** `2026-12-28` (`created: 2026-12-28T17:37:27.118195+00:00`)
- **Tipo de recurso:** `software`
- **Acesso:** `open`
- **Licença nos metadados da API:** *vazia (`null`)* — recomenda-se que o autor verifique e preencha no próximo depósito/edição de metadados (fora do escopo desta auditoria alterar registros externos).
- **ORCID registrado:** `0009-0005-0398-3895`
- **Registro histórico (28/12/2026) — RESOLVIDO em 29/12/2026:** na verificação inicial de 28/12/2026, o campo `creators[0].name` no Zenodo constava erroneamente como `"Pompemayer, Douglas"` (sem o primeiro `r`). Em **29/12/2026**, o autor corrigiu diretamente o registro público no Zenodo (mantendo DOI `10.5281/zenodo.25724652` e `v9.0.1`), e nova consulta ao vivo à API confirmou `creators[0].name = "Pompermayer, Douglas"`. A observação obsoleta foi removida do campo `note` de `pompermayer2026zenodo` nos arquivos `.bib`.
- **Natureza do DOI:** um DOI do Zenodo identifica de forma persistente e citável um arquivamento de software/dados, **não constituindo revisão por pares nem chancela editorial**.

---

## Referência Pendente de Confirmação Primária

A obra histórica abaixo **não foi inserida nos arquivos `.bib`** porque não retornou registro verificável na API Crossref nem foi possível validar diretamente o fac-símile digital primário (em 29/12/2026, Gallica retornou HTTP `403` e a p. 329 do *Tome 85* não constava transcrita na Wikisource). Antes de citá-la formalmente em versão de submissão, o autor deve confirmar título exato, volume, fascículo e páginas diretamente no fac-símile primário da BnF/Gallica:

| Referência histórica | Status | Indicação secundária encontrada (NÃO confirmada em fonte primária) | Ação requerida |
| :--- | :--- | :--- | :--- |
| **Pépin, Théophile (1877)** | `PENDENTE` | *Sur la formule $2^{2^n} + 1$*, *Comptes rendus hebdomadaires des séances de l'Académie des sciences*, vol. 85, 1877, pp. 329–333. | Consultar diretamente o volume 85 (jul.–dez. 1877) em [Gallica (BnF)](https://gallica.bnf.fr) e confirmar ortografia exata do título e paginação final. |

*(Nota de atualização em 29/12/2026: **Proth, François (1878)** foi verificado diretamente na transcrição do fac-símile do *Tome 87*, p. 926, na Wikisource francesa e promovido à entrada #4 da tabela principal acima.)*

---

## Observações sobre Consultas com Rate Limit Temporário

Na primeira execução em lote contra a API pública da Crossref, 4 requisições (`lenstrapomerance2019`, `montgomery1985`, `rodseth1994`, `haas2017`) e a busca inicial de novas entradas retornaram `HTTP 429 Too Many Requests`. Todas foram reconsultadas sequencialmente com espaçamento de `1,2–1,5 s` e retornaram `HTTP 200 OK` com JSON completo. Nenhuma entrada permaneceu com erro de consulta Crossref.
