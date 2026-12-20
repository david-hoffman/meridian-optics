.PHONY: check preview

check:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
	cargo test --release --locked -p meridian-core --example benchmark
	python3 tools/notices.py --check
	python3 data/glass/reference.py
	python3 tools/field_reference.py > /dev/null
	python3 -m unittest discover -s tools
	python3 -B tools/check_radius.py
	python3 -B tools/check_profile.py
	python3 -B tools/check_clearance.py
	python3 -B tools/check_segment.py --stress
	python3 -B tools/check_asphere.py
	python3 -B tools/check_aperture.py
	python3 -B tools/check_asphere_aperture.py
	python3 -B tools/trace_evidence.py
	python3 tools/board.py --check
	python3 tools/comparison.py --check
	python3 -B tools/desktop_check.py --check

preview:
	python3 tools/board.py
	python3 tools/comparison.py
	python3 -B tools/desktop_check.py
