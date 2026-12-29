.PHONY: check preview precommit lint-python check-browser

check:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
	cargo test --release --locked -p meridian-core --example benchmark --example spectral_diffraction --example singlet_contrast --example clipped_pupil
	cargo test --release --locked -p meridian-project --example dispersive_pupil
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
	python3 -B tools/progress.py --check
	python3 tools/comparison.py --check
	python3 -B tools/quality_report.py --check
	python3 -B tools/design_report.py --check
	python3 -B tools/desktop_check.py --check

preview:
	python3 tools/board.py
	python3 -B tools/progress.py
	python3 tools/comparison.py
	python3 -B tools/quality_report.py
	python3 -B tools/design_report.py
	python3 -B tools/desktop_check.py

check-browser:
	python3 -B tools/check_browser.py

precommit:
	python3 -B tools/check_staged.py

lint-python:
	ruff check --no-cache .
	ruff format --no-cache --check tools/check_staged.py tools/test_staged.py tools/progress.py tools/test_progress.py tools/test_exit_pupil.py tools/test_clipped_pupil.py tools/pupil_fold_reference.py tools/test_dispersive_pupil.py tools/test_dispersive_contrast.py tools/dispersive_contrast_reference.py tools/test_common_focus.py tools/common_focus_reference.py tools/focus_pair.py tools/test_focus_pair.py tools/test_vignetted_focus.py tools/vignetted_chords.py tools/vignetted_focus.py tools/test_finite_source.py tools/test_conjugate.py tools/test_point_source.py tools/test_singlet_contrast.py tools/check_browser.py tools/test_image_quality.py tools/quality_report.py tools/design_report.py tools/test_design_tools.py tools/test_python_wheel.py python/meridian_build.py python/meridian_optics.py tools/test_comparison_planes.py prototypes/workbench/macos/readback.py
