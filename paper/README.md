# Academic Manuscript — *Autômato Primo* (`v9.0.1`)

Modular, bilingual (1:1 EN ↔ PT-BR) LaTeX manuscript for:
- **EN:** *Autômato Primo: An Interactive Computational Environment for Visualization and Reproducible Primality Certification in Web Browsers*
- **PT-BR:** *Autômato Primo: um ambiente computacional interativo para visualização e certificação reproduzível de primalidade em navegadores web*

**Author:** Douglas Pompermayer (Independent Researcher, `contatoinfomega@gmail.com`) · **ORCID:** [`0009-0005-0398-3895`](https://orcid.org/0009-0005-0398-3895)  
**Document class & bibliography style:** `amsart` + `amsplain` (`\subjclass[2020]{Primary 11Y11, 11-04; Secondary 11Y16, 68W30}`)  
**Archived Software DOI (Zenodo):** [`10.5281/zenodo.25724652`](https://doi.org/10.5281/zenodo.25724652) · Concept DOI: [`10.5281/zenodo.25724651`](https://doi.org/10.5281/zenodo.25724651) *(Note: a Zenodo DOI provides archival persistence, not peer review or scientific endorsement.)*

---

## Directory Layout

| Path | Description |
| :--- | :--- |
| `main.tex` | Master English manuscript (Overleaf-ready root file; compiles cleanly from `paper/`) |
| `en/Automato_Primo_EN.tex` | Standalone English wrapper using shared `../sections/`, `../figures/`, `../tables/`, and `../references.bib` |
| `pt-BR/Automato_Primo_PT.tex` | Standalone Brazilian Portuguese wrapper (1:1 mirror of EN) |
| `sections/01-introduction.tex` .. `09-conclusion.tex` | Modular English sections |
| `pt-BR/sections/01-introduction.tex` .. `09-conclusion.tex` | Modular PT-BR sections (1:1 equivalence with EN) |
| `figures/` | `automato_primo_capa.png` (local copy for self-contained Overleaf builds) + grayscale-compatible vector TikZ diagrams (`fig_architecture_{en,pt}.tex`, `fig_rings_{en,pt}.tex`) |
| `tables/` | Modular `booktabs` tables (`tab_symbols`, `tab_epistemic`, `tab_microbench`, `tab_benchmarks`, `tab_certs_schema`, `tab_certs_bundled`, `tab_related` — EN & PT-BR) |
| `references.bib` | Normalized bibliography (**25 verified entries**: 23 Crossref + 1 Zenodo + 1 primary source Proth 1878; only Pépin 1877 remains pending primary facsimile) |
| `supplementary/` | Audit logs (`AUDITORIA_REPOSITORIO.md`), formal-proof gaps & out-of-scope items (`PENDENCIAS_MATEMATICAS.md`), bibliography audit (`BIBLIOGRAFIA_VERIFICACAO.md`), AMS *Math. Comp.* requirements (`AMS_MCOM_REQUIREMENTS.md`), journal comparison (`REVISTAS_E_SUBMISSAO.md`), and submission checklist (`CHECKLIST_SUBMISSAO.md`) |
| `Makefile` | Build automation for `tectonic` or `pdflatex` + `bibtex` |

---

## Compiling Locally

### Option 1 — Tectonic (Recommended; XeTeX engine, automatic package fetching)

From `paper/`:
```powershell
tectonic main.tex --outdir build
tectonic en/Automato_Primo_EN.tex --outdir build
tectonic pt-BR/Automato_Primo_PT.tex --outdir build
```

### Option 2 — `latexmk` / `pdflatex` + `bibtex`

From `paper/`:
```bash
pdflatex -output-directory=build main.tex
bibtex build/main
pdflatex -output-directory=build main.tex
pdflatex -output-directory=build main.tex
```

For `en/` and `pt-BR/`, run inside the respective folder (or via `make all` using `paper/Makefile`).

### Option 3 — Overleaf

1. Zip the contents of `paper/` (or import from GitHub).
2. Set the compiler to **pdfLaTeX** (or **XeLaTeX** — both work via `iftex`).
3. Set the main document to:
   - `main.tex` (English), **or**
   - `pt-BR/Automato_Primo_PT.tex` (Brazilian Portuguese).

---

## Editorial Notes & Licensing

- **Old monolithic drafts removed:** `automato_primo_paper.tex`, `automato_primo_paper.html`, `Automato_Primo_Preprint_v9.pdf`, and `outline_executivo.md` were superseded by this modular structure and the documents in `supplementary/`.
- **Pending author confirmation:** Funding, Conflicts of Interest (including whether to disclose commercial-license/patent ownership), Acknowledgments, Author Contributions (CRediT), and Use of AI Tools (**Google Gemini** via Antigravity + **OpenAI ChatGPT**, with exact ChatGPT version/role to be confirmed by the author). *(Corresponding author e-mail `contatoinfomega@gmail.com` is already filled.)*
- **Prior AMS status & venue selection:** The earlier 2-page Portuguese submission to *Mathematics of Computation* (AMS) — originally `261228-Pompemayer`, corrected by AMS to **`261228-Pompermayer`** — is **`Withdrawn`** (2026-12-29) because AMS accepts articles only in English or French; there is **no active simultaneous submission**. See `supplementary/AMS_MCOM_REQUIREMENTS.md` and `supplementary/REVISTAS_E_SUBMISSAO.md`.
- **License:** Distributed alongside the repository's non-commercial source-available license with explicit patent reservation (`../LICENSE`, `../PATENTS.md`, `../NOTICE`).
