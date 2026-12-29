# Análise de Direitos Autorais, CC BY 4.0, Licença de Software e Patentes

**Data:** 29 de dezembro de 2026  
**Escopo:** Avaliação informativo-documental (não substitui parecer jurídico especializado).  
**Regra cumprida:** `PATENTS.md` **não foi alterado**. O arquivo `LICENSE` foi **atualizado em inglês e português** a pedido expresso do autor (29/12/2026) exclusivamente na Seção 2 (atribuição/citação obrigatória sempre que terceiros utilizarem a criação, uso não comercial permitido e acordo escrito prévio para uso comercial), preservando integralmente as demais cláusulas (Seções 1 e 4–7).

---

## 1. Declarações Fatuais Confirmadas pelo Autor (29/12/2026)

- **Titularidade do código e do artigo:** Douglas Pompermayer confirmou ter criado o software e a licença no GitHub (`LICENSE`: *Autômato Primo Non-Commercial Source-Available License v1.0*, `Copyright (c) 2026 Douglas Pompermayer. All Rights Reserved.`) e deseja **manter a titularidade tanto do código quanto do artigo** (**nenhuma cessão de direitos autorais é presumida ou aceita**).
- **Regras da licença do código (atualizadas em EN e PT-BR):** usos não comerciais permitidos; acordo escrito prévio obrigatório para qualquer uso comercial; e **citação/atribuição obrigatória de Douglas Pompermayer (*Autômato Primo*) sempre que terceiros utilizarem sua criação**. Demais condições preservadas.
- **Revista-alvo:** **não há revista escolhida no momento**; a **AMS (*Mathematics of Computation*) foi descartada** (histórico `Withdrawn` preservado). Editor e seção permanecem indefinidos.
- **Situação real de patentes:** o autor **deseja obter patente no futuro**, porém **não depositou nenhum pedido formal nem obteve patente**. Explicou que apenas registrou o projeto no GitHub, assinou e gerou hash criptográfico para proteger o conteúdo.
- **Diretriz estrita de interpretação:** registro no GitHub, assinaturas digitais e hashes criptográficos **NÃO são uma patente** e **nenhum efeito jurídico é inferido deles** neste documento ou nos manuscritos. (`PATENTS.md` e a Seção 4 de `LICENSE` foram preservados sem alteração.)

---

## 2. Confronto entre os Termos do BSPM e o Repositório Atual

| Camada | Termo Atual | Observação / Possível Atrito |
| :--- | :--- | :--- |
| **Artigo científico no BSPM** *(referência de contingência — **NÃO selecionado**)* | `about/submissions`: *"When the manuscript is accepted for publication, the authors agree automatically to transfer the copyright to the publisher (SPM)."* + licença de acesso aberto **Creative Commons Attribution (CC BY 4.0)**. | **Incompatibilidade direta com a decisão atual do autor:** o autor deseja **manter a titularidade do artigo** (**nenhuma cessão presumida**). A transferência automática de copyright à SPM torna o BSPM inadequado salvo exceção formal aceita por escrito; o mesmo cuidado vale para a AMS (**descartada**) e demais periódicos com cessão obrigatória. |
| **Código-fonte (`LICENSE`)** | *Autômato Primo Non-Commercial Source-Available License v1.0* (criada pelo autor no GitHub): permite uso pessoal, educacional, acadêmico e de demonstração; **proíbe uso comercial sem contrato escrito**. | **Não é uma licença aprovada pela OSI** (Open Source Initiative). O BSPM não exige explicitamente licença OSI para software complementar, mas alguns periódicos de software (ex.: *SoftwareX*) exigem. |
| **Patentes (`PATENTS.md` vs. fato confirmado)** | **Fato confirmado pelo autor (29/12/2026):** **nenhum pedido formal depositado e nenhuma patente concedida** (apenas GitHub + assinatura + hash — **não** constitui patente, sem efeito jurídico inferido). Já `PATENTS.md` e `LICENSE` §4 (mantidos intocados) ainda usam linguagem de reserva de patentes. | A licença CC BY 4.0 exclui direitos de patente (Seção 2(b)(2)). Porém, **divulgação pública** (GitHub, Zenodo em `28/12/2026` e eventual artigo) é relevante como *prior art* caso o autor um dia considere depositar algum pedido futuro. Se desejar alinhar a redação de `LICENSE`/`PATENTS.md` à realidade fática, faça isso em revisão própria com orientação jurídica. |
| **Versão descritiva de `LICENSE` e `PATENTS.md`** | Ambos ainda mencionam `420` polinômios de classe de Hilbert (antes da `v9.0.0`/`v9.0.1` com `1.638` discriminantes Hilbert+Weber, Toom-3/NTT e `special.rs`). | Registrado como pendência documental para decisão futura do autor fora desta etapa (não modificado aqui). |

---

## 3. Pontos de Atenção para Decisão de Douglas Pompermayer

1. **Titularidade do texto do artigo vs. código-fonte:**
   - Em geral, transferir o copyright do **texto do artigo** à SPM (ou AMS) não transfere automaticamente a titularidade do **código-fonte do software**, **desde que** o artigo identifique claramente que o código permanece regido por `LICENSE` no GitHub.
   - **Porém**, como o autor manifestou o desejo de manter sua titularidade (*"eu que fiz"*), deve **decidir explicitamente antes de submeter** se aceita os termos de transferência de copyright / CC BY 4.0 aplicáveis ao **texto do artigo** no periódico escolhido, ou se prefere confirmar por escrito com o Editor-in-Chief ou buscar outro modelo editorial.
2. **Alinhamento futuro opcional de `LICENSE` e `PATENTS.md` (não alterados aqui):**
   - Os arquivos existentes no repositório não foram modificados. Caso o autor queira esclarecer neles que não há pedido depositado nem patente concedida (apenas registros GitHub/assinaturas/hashes) e atualizar `420` → `1.638` Hilbert+Weber, isso deve ser feito em commit/PR jurídico separado — idealmente após orientação de advogado/agente de propriedade industrial, sem inferir proteção patentária de hashes/assinaturas.
3. **Uso futuro de periódicos que exijam licença OSI:**
   - Caso futuramente decida submeter um artigo de software a periódicos como *SoftwareX*, *JOSS* ou *ACM TOMS* (quando aplicável), será necessário avaliar se você deseja manter a licença não-comercial (impedindo submissão em *JOSS*/*SoftwareX*) ou adotar licença dupla / OSI (ex.: MIT/Apache-2.0/GPL) apenas para um módulo específico.
4. **Não aceitação automática:**
   - Nenhum termo de transferência de copyright ou licença foi aceito em nome do autor.

---

## 4. Status e Campos Opcionais do Depósito no Zenodo (`10.5281/zenodo.25724652`)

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
