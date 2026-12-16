.PHONY: check preview

check:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
	python3 tools/notices.py --check
	python3 data/glass/reference.py
	python3 tools/field_reference.py > /dev/null
	python3 -m unittest discover -s tools
	python3 tools/board.py --check
	python3 tools/comparison.py --check

preview:
	python3 tools/board.py
	python3 tools/comparison.py
