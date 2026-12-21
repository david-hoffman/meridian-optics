# Design references and experiments

These are upstream sources for decisions and future checks. No third-party
catalog, prescription or code is included by reference. The links track live
documentation. Pin the release or commit when turning a source into a fixture.

## How an optical designer works

- [OpticStudio capabilities](https://www.ansys.com/products/optics/ansys-zemax-opticstudio)
  connect sequential imaging, merit functions, tolerance sensitivity, physical
  optics and non-sequential tracing. Follow one imaging design from its nominal
  prescription through optimization and manufacturing variation. Model stray
  light separately, since a ray can encounter a surface zero or many times.
- [RayOptics triplet notebook](https://ray-optics.readthedocs.io/en/latest/examples/SasianTriplet/SasianTriplet.html)
  shows a practical sequence from aperture, field and gaps through first-order
  results, layout, ray fans and wavefronts. Use it to test whether the same edit
  updates all views and whether a saved project can reproduce the analysis.
- [RayOptics tracing layers](https://ray-optics.readthedocs.io/en/latest/optical/index.html)
  distinguish a raw ray path from field and pupil setup. Expose a diagnostic
  trace with surface positions and indices so a designer can locate the first
  discrepancy without having to interpret an aggregate spot diagram.

## What to compare

- Pharr, Jakob and Humphreys, *Physically Based Rendering*, fourth
  edition, [§4.1 Radiometry](https://www.pbr-book.org/4ed/Radiometry,_Spectra,_and_Color/Radiometry)
  and [§4.2.3 Integrals over Area](https://www.pbr-book.org/4ed/Radiometry,_Spectra,_and_Color/Working_with_Radiometric_Integrals),
  give the intensity and area-to-solid-angle conventions. The
  [finite point example](point-source.md) integrates the illuminated
  cap and checks power independently through its rim.

- [Optiland validation](https://optiland.readthedocs.io/en/latest/validation.html)
  reports comparisons with OpticStudio and CODE V, including open discrepancies.
  For a Meridian cross-check, start with our own constant-index singlet in an
  independent tracer. Match stop, launch coordinates, index convention, units
  and image plane. Compare surface intercepts before spot radii. Record tool
  versions, precision, sampling, residuals and unresolved differences. Another
  project's results cannot establish Meridian's accuracy.
- [POPPY's sign tests](https://poppy-optics.readthedocs.io/en/latest/sign_conventions_for_coordinates_and_phase.html)
  motivate the [W07 tilted pupil](tilt-reference.md). The test uses Meridian's
  own physical axes and Fourier signs and checks displacement and complex
  transfer against independent integrals. No external solver was run for
  this test. A centered, rotationally symmetric spot can hide a reversed axis.

## Material provenance and a test case

- [OpticalGlass](https://opticalglass.readthedocs.io/en/latest/README.html)
  provides a shared query interface for manufacturer spreadsheets, AGF and
  refractiveindex.info. Keep local catalog import separate from redistribution.
  Check manufacturer terms before shipping any catalog or embedding its data
  in an exported project.
- [Refractiveindex.info database](https://raw.githubusercontent.com/polyanskiy/refractiveindex.info-database/main/README.md)
  declares CC0 1.0 for the database. Preserve the original citation, source
  revision, formula ID, temperature, wavelength range and content hash for
  every imported record. Reject extrapolation by default.
- Compare the [fused silica record](https://raw.githubusercontent.com/polyanskiy/refractiveindex.info-database/main/database/data/main/SiO2/nk/Malitson.yml)
  with [SCHOTT N-BK7](https://raw.githubusercontent.com/polyanskiy/refractiveindex.info-database/main/database/data/specs/schott/optical/N-BK7.yml).
  Both use Sellmeier forms. Formula 1 squares the resonance parameter in the
  denominator, while formula 2 takes the squared value as given. For N-BK7,
  evaluate at F, d and C wavelengths of 0.4861327, 0.5875618 and 0.6562725 µm.
  Check that the index at d rounds to 1.51680 and the Abbe number
  `(n_d − 1) / (n_F − n_C)` rounds to 64.17, consistent with the record.

## Python without duplicating the solver

[PyO3](https://pyo3.rs/) exposes Rust as a Python extension.
[Maturin's distribution guide](https://www.maturin.rs/distribution.html)
explains wheel portability, including Linux compatibility tags. Prototype a
single batch call over an immutable prescription. In clean Linux and macOS
Python environments, install a wheel, run the CLI's fixture and compare ray
statuses, order, units and results. Keep Python optional for desktop users.
