# Makefile for Automato Primo modular LaTeX manuscripts (EN & PT-BR)
# Supports Tectonic (preferred) or pdflatex + bibtex.

BUILD_DIR ?= build
TECTONIC  ?= $(shell command -v tectonic 2>/dev/null)
PDFLATEX  ?= pdflatex
BIBTEX    ?= bibtex

.PHONY: all main en pt clean

all: main en pt

main: $(BUILD_DIR)
ifneq ($(TECTONIC),)
	$(TECTONIC) -X compile main.tex --outdir $(BUILD_DIR)
	cp $(BUILD_DIR)/main.pdf $(BUILD_DIR)/Automato_Primo_Manuscrito.pdf
else
	$(PDFLATEX) -output-directory=$(BUILD_DIR) -interaction=nonstopmode main.tex
	BIBINPUTS=.: $(BIBTEX) $(BUILD_DIR)/main
	$(PDFLATEX) -output-directory=$(BUILD_DIR) -interaction=nonstopmode main.tex
	$(PDFLATEX) -output-directory=$(BUILD_DIR) -interaction=nonstopmode main.tex
	cp $(BUILD_DIR)/main.pdf $(BUILD_DIR)/Automato_Primo_Manuscrito.pdf
endif

en: $(BUILD_DIR)
ifneq ($(TECTONIC),)
	cd en && $(TECTONIC) -X compile Automato_Primo_EN.tex --outdir ../$(BUILD_DIR)
else
	cd en && $(PDFLATEX) -output-directory=../$(BUILD_DIR) -interaction=nonstopmode Automato_Primo_EN.tex
	cd en && BIBINPUTS=..: $(BIBTEX) ../$(BUILD_DIR)/Automato_Primo_EN
	cd en && $(PDFLATEX) -output-directory=../$(BUILD_DIR) -interaction=nonstopmode Automato_Primo_EN.tex
	cd en && $(PDFLATEX) -output-directory=../$(BUILD_DIR) -interaction=nonstopmode Automato_Primo_EN.tex
endif

pt: $(BUILD_DIR)
ifneq ($(TECTONIC),)
	cd pt-BR && $(TECTONIC) -X compile Automato_Primo_PT.tex --outdir ../$(BUILD_DIR)
else
	cd pt-BR && $(PDFLATEX) -output-directory=../$(BUILD_DIR) -interaction=nonstopmode Automato_Primo_PT.tex
	cd pt-BR && BIBINPUTS=..: $(BIBTEX) ../$(BUILD_DIR)/Automato_Primo_PT
	cd pt-BR && $(PDFLATEX) -output-directory=../$(BUILD_DIR) -interaction=nonstopmode Automato_Primo_PT.tex
	cd pt-BR && $(PDFLATEX) -output-directory=../$(BUILD_DIR) -interaction=nonstopmode Automato_Primo_PT.tex
endif

$(BUILD_DIR):
	mkdir -p $(BUILD_DIR)

clean:
	rm -rf $(BUILD_DIR)
