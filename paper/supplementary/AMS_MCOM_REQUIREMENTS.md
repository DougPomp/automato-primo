# Requisitos Oficiais — *Mathematics of Computation* (AMS)

**Data da auditoria:** 29 de dezembro de 2026  
**Periódico:** *Mathematics of Computation* (MCOM), American Mathematical Society (AMS)  
**Finalidade:** registro técnico objetivo dos requisitos de submissão e do histórico editorial do autor, sem envio de submissão ou e-mail externo.

---

## 1. Histórico Editorial do Autor na AMS (Preservado Integralmente)

| Etapa | Identificador / Status | Data | Detalhe |
| :--- | :--- | :--- | :--- |
| Depósito inicial | **`261228-Pompemayer`** | 28/12/2026 | Submissão inicial (em português), registrada com o erro tipográfico `Pompemayer` no sobrenome. |
| Correção cadastral pela revista | **`261228-Pompermayer`** | 29/12/2026 | A AMS corrigiu o identificador/sobrenome para `Pompermayer`. |
| Encerramento | **`Withdrawn`** | 29/12/2026 | A AMS informou que *Mathematics of Computation* publica artigos **apenas em inglês ou francês**; como o depósito inicial estava em português, a submissão consta como **`Withdrawn`**. |

> **Situação ética atual:** com o status **`Withdrawn`**, **não há mais bloqueio de submissão simultânea ativa** na AMS. O histórico `261228-Pompemayer` → `261228-Pompermayer` → **`Withdrawn`** deve ser preservado integralmente para transparência editorial.

---

## 2. Requisitos Verificados Diretamente no Portal de Submissão (HTTP 200)

**Fonte verificada diretamente em 29/12/2026:** `https://ams.msp.org/submit_new.php?j=mcom` (HTTP `200 OK`).

| Requisito | Regra Oficial Verificada |
| :--- | :--- |
| **Idiomas aceitos** | **Inglês ou francês apenas** (confirmado pela comunicação editorial da AMS sobre `261228-Pompermayer`). |
| **Formato do arquivo** | **PDF único e autocontido** contendo texto, gráficos e apêndices em um só arquivo (**não** enviar gráficos ou apêndices em arquivos separados). |
| **Limite de submissões** | Máximo de **3 submissões por autor em um período de 12 meses**. |
| **Publicação prévia e simultânea** | Proibição de publicação prévia e de submissão simultânea a outro periódico. |
| **Reenvio após rejeição** | Proibição de reenviar artigo rejeitado sem convite editorial expresso. |
| **Política oficial de IA da AMS** | Ferramentas de IA (incluindo ChatGPT e outros LLMs) **não** podem ser listadas como autoras. Qualquer uso de IA na preparação do manuscrito (redação, gráficos, coleta/análise de dados) **deve ser divulgado** na seção *Materials and Methods* ou equivalente, informando **nome da ferramenta e papel desempenhado**. Os autores humanos mantêm **responsabilidade integral** pelo conteúdo. Editores e revisores **não** enviam manuscritos a LLMs. |

---

## 3. Padrões AMS-LaTeX / MCOM (e Nota de Acesso Automatizado)

> **Nota de transparência:** nesta sessão de 29/12/2026, o domínio `ams.org` retornou **HTTP 403** à coleta automatizada. Os itens técnicos abaixo correspondem aos padrões estabelecidos do pacote oficial `amscls` / AMS-LaTeX e devem ser reconfirmados manualmente pelo autor no navegador em caso de futura submissão à MCOM.

| Aspecto | Padrão / Recomendação |
| :--- | :--- |
| **Classe LaTeX** | `mcom-l` (pacote CTAN `amscls` v2.20.6, baseada em `amsart`). Para preparação geral/preprint compatível, usa-se `amsart`. |
| **Estilo bibliográfico** | `amsplain` ou `amsalpha`. |
| **Classificação MSC 2020** | `\subjclass[2020]{Primary 11Y11, 11-04; Secondary 11Y16, 68W30}`. |
| **Resumo (*Abstract*)** | Autocontido, sem citações bibliográficas nem siglas indefinidas; extensão recomendada de **~150–250 palavras**. |
| **Modelo de revisão** | *Single-blind* (revisão simples-cega). |
| **Verificação manual recomendada** | Acessar no navegador `https://www.ams.org/publications/journals/journalsframework/mcom` para confirmar (1) valores/condições atuais de **APC / Open Access** e (2) o download do arquivo oficial **`mcom-l.cls`** caso decida preparar produção final para a revista. |

---

## 4. Referência Cruzada

- Comparativo geral entre 8 veículos: [`REVISTAS_E_SUBMISSAO.md`](REVISTAS_E_SUBMISSAO.md)
- Verificação das 25 entradas bibliográficas: [`BIBLIOGRAFIA_VERIFICACAO.md`](BIBLIOGRAFIA_VERIFICACAO.md)
- Checklist prático de pré-submissão: [`CHECKLIST_SUBMISSAO.md`](CHECKLIST_SUBMISSAO.md)
