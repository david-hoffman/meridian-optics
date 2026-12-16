.PHONY: check preview

check:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
	python3 tools/notices.py --check
	python3 -m unittest discover -s tools
	python3 tools/board.py --check

preview:
	python3 tools/board.py
