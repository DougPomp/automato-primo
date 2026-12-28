# Scripts Históricos de Benchmark e Prototipagem (`artefatos/scripts_benchmark/`)

Estes scripts registram experimentos exploratórios e comparativos conduzidos durante a evolução de `dist/shor.mjs`, `dist/wasm_sieve.mjs` e das versões anteriores (`v2` → `v6`). **Eles não fazem parte da suíte de CI.**

Para a verificação automatizada oficial, execute sempre os scripts em [`../../checks/`](../../checks/):
- `node checks/cyclotomic.mjs`
- `node checks/math.mjs`
- `node checks/fast.mjs`
- `node checks/shor.mjs`

## Scripts Legados / Imports Quebrados

| Arquivo | Status | Motivo |
| :--- | :--- | :--- |
| `audit.mjs` | **Legado (não executa)** | Importa `./Automato_Primo_v2/dist/{engine,fast,mapa}.mjs` (diretório histórico inexistente neste repositório). |
| `test_mpqs.mjs` | **Legado (não executa)** | Importa `../scratch/Automato_Primo_v2/dist/engine.mjs` (diretório de rascunho inexistente neste repositório). |

Os demais `14` arquivos (`ab_wasm_vs_js.mjs`, `audit2.mjs`, `bench_*.mjs`, `compare_sieve_exact.mjs`, `sweep_256_slack.mjs`, `test_mpqs2.mjs`, `test_siqs_*.mjs`, `test_wasm_sieve.mjs`, `verify_initpoly_and_sweep.mjs`, `wasm_proto.mjs`) são benchmarks manuais independentes ou acoplados a protótipos antigos de `shor.mjs`/`wasm_sieve.mjs`.
