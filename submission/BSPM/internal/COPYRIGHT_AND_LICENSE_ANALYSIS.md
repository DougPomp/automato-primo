# Análise de Direitos Autorais, CC BY 4.0, Licença de Software e Patentes

**Data:** 28 de dezembro de 2026  
**Escopo:** Avaliação informativo-documental (não substitui parecer jurídico especializado).  
**Regra cumprida:** `LICENSE` e `PATENTS.md` **não foram alterados** nesta branch (`git diff main -- LICENSE PATENTS.md` vazio), respeitando estritamente a Seção 14 da atualização editorial BSPM.

---

## 1. Confronto entre os Termos do BSPM e o Repositório Atual

| Camada | Termo Atual | Observação / Possível Atrito |
| :--- | :--- | :--- |
| **Artigo científico no BSPM** | `about/submissions`: *"When the manuscript is accepted for publication, the authors agree automatically to transfer the copyright to the publisher (SPM)."* + licença de acesso aberto **Creative Commons Attribution (CC BY 4.0)**. | Transferência automática de **copyright do manuscrito aceito** à Sociedade Paranaense de Matemática (SPM), permitindo a qualquer pessoa copiar, redistribuir e adaptar o texto/figuras do artigo (inclusive comercialmente) com atribuição. |
| **Código-fonte (`LICENSE`)** | *Source-available* não-comercial v1.0: permite uso pessoal, educacional, acadêmico e de demonstração; **proíbe uso comercial sem contrato escrito**. | **Não é uma licença aprovada pela OSI** (Open Source Initiative). O BSPM não exige explicitamente licença OSI para software complementar, mas alguns periódicos de software (ex.: *SoftwareX*) exigem. |
| **Patentes (`PATENTS.md`)** | Reserva integral de patentes (INPI, Lei nº 9.279/1996, e exterior); **nenhuma licença de patente concedida**. | A licença CC BY 4.0 do artigo **exclui explicitamente direitos de patente** (Seção 2(b)(2) da CC BY 4.0: *"Patent and trademark rights are not licensed under this Public License"*). Porém, **publicar detalhes técnicos em um artigo público** gera divulgação (*prior art*) que pode afetar a novidade de pedidos de patente futuros fora do período de graça! |
| **Versão descritiva de `LICENSE` e `PATENTS.md`** | Ambos ainda mencionam `420` polinômios de classe de Hilbert (antes da `v9.0.0`/`v9.0.1` com `1.638` discriminantes Hilbert+Weber, Toom-3/NTT e `special.rs`). | Registrado como pendência documental para decisão futura do autor fora desta etapa (não modificado aqui conforme diretriz da Seção 14). |

---

## 2. Pontos de Atenção para Decisão de Douglas Pompermayer

1. **Separação jurídica entre texto do artigo e código-fonte:**
   - Em geral, transferir o copyright do **texto do artigo** à SPM não transfere automaticamente a titularidade do **código-fonte do software** nem das **patentes**, **desde que** o artigo identifique claramente que o código permanece regido por `LICENSE` / `PATENTS.md` (fora do escopo do CC BY 4.0 do artigo).
   - Recomenda-se confirmar por escrito com o Editor-in-Chief do BSPM, antes da aceitação final, que a transferência de copyright abrange exclusivamente o artigo e que o repositório vinculado permanece sob sua licença não-comercial própria.
2. **Impacto de publicação pública em direitos de patente (período de graça):**
   - A CC BY 4.0 não concede licença de patente, mas a **divulgação pública** (no GitHub, no Zenodo em `28/12/2026` e em eventual artigo publicado) conta para avaliação de novidade perante o INPI e escritórios estrangeiros (alguns países, como os do EPO, não oferecem período de graça amplo; no Brasil, o Art. 12 da Lei nº 9.279/1996 prevê período de graça de 12 meses para divulgação pelo próprio inventor). **Consulte um advogado/agente de propriedade industrial antes de publicar novos detalhes patenteáveis.**
3. **Uso futuro de periódicos que exijam licença OSI:**
   - Caso futuramente decida submeter um artigo de software a periódicos como *SoftwareX*, *JOSS* ou *ACM TOMS* (quando aplicável), será necessário avaliar se você deseja manter a licença não-comercial (impedindo submissão em *JOSS*/*SoftwareX*) ou adotar licença dupla / OSI (ex.: MIT/Apache-2.0/GPL) apenas para um módulo específico.
4. **Não aceitação automática:**
   - Nenhum termo de transferência de copyright ou licença foi aceito em nome do autor.

---

## 3. Status e Campos Opcionais do Depósito no Zenodo (`10.5281/zenodo.25724652`)

- **Sobrenome do autor — CONCLUÍDO em 29/12/2026:** corrigido diretamente no Zenodo para **`Pompermayer, Douglas`**, mantendo intactos o DOI `10.5281/zenodo.25724652` e a versão `v9.0.1` (confirmado via API pública em 29/12/2026). No GitHub, a `main` (commit `49f45355`) adicionou o validador automático `checks/publication_metadata.py` no workflow `Publication metadata`.
- **Campos opcionais restantes (caso deseje complementar sem alterar o DOI):**

1. Acesse [https://zenodo.org/records/25724652](https://zenodo.org/records/25724652) e faça login com a conta vinculada ao seu GitHub / ORCID.
2. Clique no botão **Edit** (editar metadados — **não** clique em *New version*, pois editar metadados mantém o mesmo DOI `10.5281/zenodo.25724652`).
3. Em **Creators**, confirme `Pompermayer, Douglas`, ORCID `0009-0005-0398-3895` e afiliação opcional `Independent Researcher` (`Louveira, São Paulo, Brazil`).
4. Em **License**, como o repositório usa licença própria não-comercial com reserva de patentes (e não MIT/Apache/CC), selecione *Other / Custom* ou descreva explicitamente *"Source-Available Non-Commercial License v1.0 (no patent license granted); see LICENSE and PATENTS.md in repository."* (não marque CC BY ou MIT para o software se quiser manter a restrição comercial!).
5. Em **Keywords**, adicione:
   `primality certification`, `APR-CL`, `ECPP`, `Weber class polynomials`, `cyclotomic rings`, `Lucas-Lehmer`, `WebAssembly`, `Rust`, `reproducible certificates`.
6. Em **Related identifiers**, adicione:
   - `https://github.com/DougPomp/automato-primo/tree/v9.0.1` (Relation: *Is identical to* ou *Is supplement to*, Resource type: *Software*).
7. Em **Description**, confira se o resumo reflete corretamente `v9.0.1` (e deixe claro que o depósito é de software, não artigo revisado por pares).
8. Clique em **Save** e depois em **Publish** (a edição de metadados atualiza o registro sem alterar o DOI nem criar nova versão).
