OPT ?= -O1
DEBUG_FLAGS ?= -d
CARGO_FLAGS ?=

SVD_DIR := svds
NAMING_DIR := naming_configs

SVD_FILES := $(wildcard $(SVD_DIR)/*.svd)
TARGETS := $(basename $(notdir $(SVD_FILES)))
DOC_TARGETS := $(addsuffix _docs,$(TARGETS))

# Per-target naming config overrides for svds whose name differs from their config,
# e.g. nrf54lm20a_app_NAMING := $(NAMING_DIR)/nrf54lm20a.yaml
nrf54lm20a_app_NAMING := $(NAMING_DIR)/nrf54lm20a.yaml

# Use <svd name>.yaml from the naming config folder if present, unless overridden above
naming_for = $(or $($(1)_NAMING),$(wildcard $(NAMING_DIR)/$(1).yaml))
naming_arg = $(if $(call naming_for,$(1)),-n $(call naming_for,$(1)))

# Without a real sh on PATH (e.g. plain PowerShell) make falls back to cmd.exe,
# which has no `mkdir -p` or `rm -rf`. A found sh has a path in $(SHELL), "sh.exe" alone means not found.
ifeq ($(OS)$(findstring /,$(SHELL)),Windows_NT)
winpath = $(subst /,\,$(1))
mkdir_p = if not exist $(call winpath,$(1)) mkdir $(call winpath,$(1))
rm_rf = if exist $(call winpath,$(1)) rmdir /s /q $(call winpath,$(1))
else
mkdir_p = mkdir -p $(1)
rm_rf = rm -rf $(1)
endif

CLEAN_TARGETS := $(addprefix clean_,$(TARGETS))

.PHONY: all docs clean $(TARGETS) $(DOC_TARGETS) $(CLEAN_TARGETS)

all: $(TARGETS)

docs: $(DOC_TARGETS)

define SVD_RULES
$(1):
	$(call mkdir_p,outputs/$(1))
	cargo run -- $(SVD_DIR)/$(1).svd -e h -t cpp $(call naming_arg,$(1)) $$(DEBUG_FLAGS) -o outputs/$(1) $$(OPT)
	clang++ -std=c++23 -Wall -Wextra -Wpedantic -fsyntax-only -x c++-header outputs/$(1)/peripherals.h

$(1)_docs:
	$(call mkdir_p,outputs/$(1)_md)
	cargo run -- $(SVD_DIR)/$(1).svd -e md -t markdown $(call naming_arg,$(1)) $$(DEBUG_FLAGS) -o outputs/$(1)_md -O0

clean_$(1):
	$$(call rm_rf,outputs/$(1))
	$$(call rm_rf,outputs/$(1)_md)
endef

$(foreach t,$(TARGETS),$(eval $(call SVD_RULES,$(t))))

clean: $(CLEAN_TARGETS)
