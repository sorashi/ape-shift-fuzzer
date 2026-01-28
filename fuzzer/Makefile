build: $(wildcard ./src/**/*.rs)
	cargo b -r
test: $(wildcard ./src/**/*.rs)
	cargo llvm-cov nextest --lcov --output-path coverage.lcov
	lcov --summary coverage.lcov
	lcov --summary coverage.lcov | sed -E -n 's/.*lines\.*: ([0-9.]+)%.*/\1/p' > coverage.txt
	# exit code is 2 when some mutants are missed, ignore it
	cargo mutants -j4 --test-tool=nextest || true
	./mutation-score.sh
run:
ifndef FUZZED_PROG
	$(error FUZZED_PROG is not set)
endif
ifndef RESULT_FUZZ
	$(error RESULT_FUZZ is not set)
endif
	$(eval MINIMIZE ?= 1)
	$(eval INPUT ?= stdin)
	$(eval POWER_SCHEDULE ?= simple)
	$(eval FUZZER ?= best)
	$(eval ARGS := $(FUZZED_PROG) -o $(RESULT_FUZZ) -m $(MINIMIZE) -w $(INPUT) -f $(FUZZER) -p $(POWER_SCHEDULE))
ifeq ($(strip $(TIMEOUT)),)
else
	$(eval ARGS := $(ARGS) -t $(TIMEOUT))
endif
ifeq ($(strip $(INPUT_SEEDS)),)
else
	$(eval ARGS := $(ARGS) -s $(INPUT_SEEDS))
endif
ifeq ($(strip $(FUZZ_GRAMMAR)),)
else
	$(eval ARGS := $(ARGS) -g $(FUZZ_GRAMMAR))
endif
	@echo "Args: $(ARGS)"
	./target/release/fuzzer $(ARGS)
clean:
	cargo clean
	rm -rf ./coverage.lcov ./coverage.txt

.PHONY: build test run