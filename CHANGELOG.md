# Changelog — Autômato Primo

Registro histórico baseado nas tags e GitHub Releases reais de [`DougPomp/automato-primo`](https://github.com/DougPomp/automato-primo/releases).

## [v9.0.2] — 2026-12-29
- **Escopo (documentação acadêmica e licença):** consolidação editorial e bibliográfica sem alteração no código-fonte do motor (`rust-cyclotomic/`, `rust-siqs/`, `dist/`, `serve.mjs`), que permanece idêntico à `v9.0.1`. O DOI de versão existente no Zenodo (`10.5281/zenodo.25724652`) permanece vinculado ao depósito da **`v9.0.1`** (`CITATION.cff` e `.zenodo.json` preservados intactos).
- **Manuscritos e bibliografia (`paper/` e `submission/BSPM/`):** padronização em `amsart` + `amsplain` + `\subjclass[2020]`, verificação primária de **Proth (1878)** (**25 referências verificadas**; apenas **Pépin 1877** pendente), recompilação dos 9 PDFs e dos 3 pacotes ZIP (`Automato_Primo_Academic_Package.zip`, `11_LaTeX_Source.zip`, `Automato_Primo_BSPM_Review_Package.zip`), mantendo as 7 lacunas formais e pendências de reprodutibilidade explicitamente documentadas.
- **Licença (`LICENSE`, inglês e português):** Seção 2 esclarecida em ambos os idiomas para reforçar que usos não comerciais são permitidos, uso comercial exige acordo escrito prévio e **citação/atribuição obrigatória a Douglas Pompermayer (*Autômato Primo*) sempre que terceiros utilizarem sua criação**; demais cláusulas (incluindo Seções 1 e 4–7) e `PATENTS.md` preservados sem alteração.
- **Declarações editoriais consolidadas:** **Google Gemini** (incluindo **Gemini Neon**) e **OpenAI ChatGPT** (relatado e soletrado pelo autor como **`GPT Astra 6.3`**), sem outras ferramentas de IA, incluindo auxílio na redação, documentação, código e pesquisa/testes; pesquisa independente sem financiamento externo; sem conflitos externos nem agradecimentos externos; desejo futuro de patente (sem pedido depositado nem patente concedida; registros/hashes no GitHub não são patente); **AMS descartada** (histórico `261228-Pompemayer` → `261228-Pompermayer` → `Withdrawn` preservado); **nenhuma revista escolhida**, editor e seção indefinidos, titularidade do artigo mantida pelo autor (sem cessão presumida). Leitura integral do manuscrito atualizado e aprovação da declaração de autoria permanecem pendentes.

## [v9.0.1] — 2026-12-28
- **Commit / tag:** `58604632d6e81039046b1f65dd00e2ca5aafa53f` (release sem binários anexados; binários `.exe` permanecem na `v9.0.0`).
- **Correções web:** restaurado o handler `aprcl_finalized` em `dist/app.mjs` (`09022ed`) para evitar travamento da execução APR-CL em `99%`.
- **Arte:** adicionada ilustração generativa matemática (`artefatos/automato_primo_capa.png`) ao `README.md` e plano de fundo do site (`5860463`).
- **Arquivamento Zenodo:** depósito manual da versão `v9.0.1` em DOI `10.5281/zenodo.25724652` (Concept DOI `10.5281/zenodo.25724651`).

## [v9.0.0] — 2026-12-28
- **Commit / tag:** `da6ea56b8cba55576f89008e6b6a54a705078561` (seguido por bump de cache-bust `?v=25` em `c075db9`).
- **BigInt (`rust-cyclotomic/src/bigint.rs`):** `MontCtx` em pilha até `k ≤ 128` (`8.192b`), `BarrettCtx` até `k ≤ 96` (`6.144b`), **Toom-Cook 3-way** (`TOOM3_THRESHOLD = 48`) e **Goldilocks NTT exato** de 1 primo (`P = 2^64 - 2^32 + 1`, `g = 7`, `NTT_THRESHOLD = 384`).
- **APR-CL (`aprcl.rs`):** `T_TABLE` expandida até `t = 245.044.800` (`e(t)^2 = 8.278b > 8.192b`, `max_deg = 32`) e Passo 5 fatiável/paralelo em WebAssembly (`wasm_aprcl_step5_chunk`, `wasm_verify_aprcl_step5_chunk`, `wasm_verify_aprcl_chunk_ex`).
- **ECPP (`ecpp.rs` + `weber_table.rs`):** `1.218` polinômios de classe de Weber em ZigZag+LEB128 (`217.628 B` / `212,5 KB`, `1.067 F` + `151 F3`) somados aos `420` de Hilbert (`1.638` discriminantes verificados), `EcScratch` zero-alloc, **ECM Estágio 1** (Montgomery XZ-only, Suyama), `max_depth = 512` e execução multi-Worker no navegador (`4` exports Wasm). `2^1024 - 105` em `5,1 s` (`12t`) e `2^2048 - 1557` em `197,8 s` (`141,0 KB` JSON, `--verify` `223,6 ms` nativo).
- **Formas Especiais (`special.rs`):** Mersenne (Lucas–Lehmer), Proth, Pépin (Fermat) e Rödseth LLR com certificados JSON `method: "special"` (`M_19937` em `1,25 s` nativo / `2,27 s` Wasm; `M_44497` em `36,56 s` nativo).
- **Web & Wasm:** `dist/cyclotomic.wasm` (`815.845 B` / `796,7 KiB` raw, `18` exports, `1` único fetch compartilhado), parser seguro de expressões (`parseMathExpr`, zero `eval`), `8` certificados bundled em `dist/certs/`, adulteração rejeitada nos `4/4` schemas.
- **Assets:** `automato-primo-cyclotomic.exe` (`1.313.559 B`), `automato-primo-siqs.exe` (`874.949 B`), 2 PDFs `16:9` e `SHA256SUMS.txt`.

## [v8.1.0] — 2026-12-28
- **Commit / tag:** `c68f0ff68ffb1dfb27109c85ade953486365af82`.
- **Hardening Rust/Wasm/SIQS/Web:** parser JSON estrito (`PoC4–PoC8`, rejeição de chaves e bases duplicadas), validação completa em `wasm_aprcl_finalize`, novo export `wasm_verify_aprcl_chunk`, `hilbert_table.rs` em formato binário compacto (`59.376 B`), `cyclotomic.wasm` reduzido para `463.949 B` (`453,1 KiB`), `WebAssembly.Module` compartilhado (`1` fetch), `formatN` `O(L)`, correção `QFT 15`, hardening `serve.mjs` e `rust-siqs` (CPUID AVX2, `CUresult`, `cuModuleUnload`/`FreeLibrary`).
- **CI/CD:** adicionado `.github/workflows/ci.yml` (`cargo test --release` + `wasm32` + `rust-siqs` + Node 24 `checks/*.mjs`) e actions pinadas por SHA em `pages.yml`.
- **Assets:** 2 binários `.exe`, 2 PDFs `16:9` e `SHA256SUMS.txt`.

## [v8.0.0] — 2026-12-28
- **Commit / tag:** `0290183b15b6260061d9c35e4ec846390864e7c3`.
- **Integração WebAssembly multi-worker sem `SharedArrayBuffer`:** `APR-CL` paralelo LPT (`2^1024 - 105` em `~2,3 s` / 12 Workers), `ECPP --verify` paralelo (`1.024b` em `198 ms` / 8 Workers), triagem ECPP expandida para `250.000` + pré-filtro Pollard `p-1` e timers reais (`env.now_ms`, `env.on_progress`).
- **CI Node 24:** workflow `pages.yml` atualizado para Node 24 + captura `automato_v8_wasm_auditor.png`.
- **Assets:** `automato-primo-cyclotomic.exe`, `automato-primo-siqs.exe` e 2 PDFs `16:9`.

## [v6.2.0] — 2026-12-16
- **Frentes integradas:** pré-golpe em Órbita $R_D$ (Williams `p+1` até `1.024b` em `6–53 ms` no motor Rust `MontWide`), `SIQS v6` (Bucket-SRAM, Warp-Coop, Micro-ECM Suyama, 3LP, Clique/Block Lanczos), kernel CUDA PTX `--automato` (`M_61` em `Φ_167`) e interface web em 3 abas.
