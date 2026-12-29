# Compiling the BSPM LaTeX Package

This folder is self-contained and compatible with **Overleaf** (XeLaTeX or pdfLaTeX) and local **Tectonic 0.17.0+** / TeX Live.

## Entrypoints

| File | Output PDF | Purpose |
| :--- | :--- | :--- |
| `bspm_anonymous_en.tex` | `01_Manuscript_Anonymous_EN.pdf` | Double-blind peer review manuscript (EN, `amsart` + `amsplain`, metadata stripped) |
| `bspm_identified_en.tex` | `02_Manuscript_Identified_EN.pdf` | Identified manuscript (EN, Douglas Pompermayer, ORCID, e-mail) |
| `bspm_review_pt.tex` | `03_Manuscript_Review_PT.pdf` | Portuguese 1:1 review copy (includes English abstract $\le 150$ words) |
| `bspm_title_page.tex` | `04_Title_Page.pdf` | Separate Title Page for double-blind OJS upload |
| `bspm_cover_letter_en.tex` | `05_Cover_Letter_EN.pdf` | Cover letter draft (EN; unsigned) |
| `bspm_cover_letter_pt.tex` | `06_Cover_Letter_PT.pdf` | Cover letter draft (PT; unsigned) |

## Local Compilation (Tectonic)

```powershell
mkdir out
tectonic --outdir out bspm_anonymous_en.tex
tectonic --outdir out bspm_identified_en.tex
tectonic --outdir out bspm_review_pt.tex
tectonic --outdir out bspm_title_page.tex
tectonic --outdir out bspm_cover_letter_en.tex
tectonic --outdir out bspm_cover_letter_pt.tex
```

## Official Template Note

The folder `official_bspm_sample_reference/` preserves the unmodified official files downloaded from `http://www.spm.uem.br/bspm/arquivos/sample.zip` (`BSPMsample.sty` 2004, `sample-BSPM.tex`, `cat.eps`) strictly for reference.
Because `BSPMsample.sty` prohibits modification, hard-codes Volume 22 (2004) headers/footers, redefines `\enddocument`, and defines `\2010mathclass` while the current BSPM web guidelines cite **AMS 2000**, the submission PDFs use standard `amsart` + `amsplain` + `\subjclass[2000]{Primary 11Y11, 11-04; Secondary 11Y16, 68W30}`.
