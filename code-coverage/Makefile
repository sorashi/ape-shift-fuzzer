build: $(wildcard ./src/**/*.rs)
	cargo b -r
test: $(wildcard ./src/**/*.rs)
	cargo llvm-cov test --lcov --output-path coverage.lcov
	lcov --summary coverage.lcov
benchmark: build
	# requires hyperfine, jq, bc
	./benchmark.sh
run:
	./target/release/code-coverage ${TARGET_COV}
clean:
	cargo clean
	rm -rf ./coverage

.PHONY: build test benchmark run
