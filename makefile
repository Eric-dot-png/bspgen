OPT ?= -O1
DEBUG_FLAGS ?= -d
CARGO_FLAGS ?=

all: nrf54lm20a_app rp2350 rt1064

nrf54lm20a_app:
	cargo run -- svds/nrf54lm20a_app.svd -e h -t cpp -n naming_configs/nrf54lm20a.yaml $(DEBUG_FLAGS) -o outputs/nrf54 $(OPT)
	clang++ -std=c++23 -Wall -Wextra -Wpedantic -fsyntax-only -x c++-header outputs/nrf54/peripherals.h

rp2350:
	cargo run -- svds/rp2350.svd -e h -t cpp $(DEBUG_FLAGS) -o outputs/rp2350 $(OPT)
	clang++ -std=c++23 -Wall -Wextra -Wpedantic -fsyntax-only -x c++-header outputs/rp2350/peripherals.h

rt1064:
	cargo run -- svds/rt1064.svd -e h -t cpp $(DEBUG_FLAGS) -o outputs/rt1064 $(OPT)
	clang++ -std=c++23 -Wall -Wextra -Wpedantic -fsyntax-only -x c++-header outputs/rt1064/peripherals.h

docs: nrf54_docs rp2350_docs rt1064_docs

nrf54_docs:
	cargo run -- svds/nrf54lm20a_application.svd -e md -t markdown -n naming_configs/nrf54lm20a.yaml $(DEBUG_FLAGS) -o outputs/nrf54_md -O0

rp2350_docs:
	cargo run -- svds/rp2350.svd -e md -t markdown $(DEBUG_FLAGS) -o outputs/rp2350_md -O0

rt1064_docs:
	cargo run -- svds/rt1064.svd -e md -t markdown $(DEBUG_FLAGS) -o outputs/rt1064_md -O0

clean:
	rm -r outputs/nrf54/*
	rm -r outputs/rp2350/*
	rm -r outputs/rt1064/*
	rm -r outputs/nrf54_md/*
	rm -r outputs/rp2350_md/*
	rm -r outputs/rt1064_md/*
