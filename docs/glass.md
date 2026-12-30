# Glass selection and dispersion

The offline catalog contains **101 SCHOTT N-series glasses**, covering
every `N-*.yml` entry in the pinned optical glass directory. The two
original records stay first. The remaining 99 follow in name order.
[Compare their valid wavelengths, d-line indices and dispersion](../data/glass/schott.csv)
before choosing a glass. Identical real-index fits for variants such as
N-BK7 and N-BK7HT give identical modeled rays. The catalog contains
no guarantee of current availability or transmission.

A geometric trace can use **N-BK7** for a crown element and **N-F2** for a more dispersive flint. At the same curvature N-F2 bends blue light farther from the red ray. A designer can balance that extra dispersion with an element of opposite power.

Select an exact name with `meridian_core::glass::lookup`. For a saved material, retain both `name` and `source_sha256` and call `resolve` before use. An unavailable record or digest mismatch is an error. Evaluate `glass.index(wavelength_m)` once per material and spectral line to fill the corresponding system's `n_after` values. The data are compiled into the library for offline use.

## Physical conventions

All records specify 293 K. We use the real catalog index relative to air, with ambient air defined as exactly 1 at every wavelength. Use the catalog wavelength directly, in metres at the API boundary. Do not divide it by the glass index. The model applies no air dispersion, pressure or humidity adjustment, thermal correction, absorption, melt variation or coating loss.

Each [original](../data/glass/records.csv) and [additional record](../data/glass/schott.csv) contains the three pairs of Sellmeier coefficients for refractiveindex.info **formula 2**, with zero constant offset. For wavelength λ converted to micrometres the positive real index is

```text
n = sqrt(1 + Σᵢ Bᵢ λ² / (λ² − Cᵢ))
Vd = (nd − 1) / (nF − nC)
```

The B terms are dimensionless. The C terms are already squared resonance wavelengths in µm². Formula 1 stores unsquared resonance wavelengths and would require a separate conversion. The evaluator accepts both endpoints of the stated validity interval. It rejects extrapolation, nonfinite or nonpositive wavelengths, poles and nonpositive or nonfinite index squares.

## Source and rights

M. N. Polyanskiy, [Refractiveindex.info database of optical constants](https://doi.org/10.1038/s41597-023-02898-2), *Scientific Data* **11**, 94 (2024). The [database dedication](https://github.com/polyanskiy/refractiveindex.info-database/blob/e6d15e364f70de1cad8a96a20f75689f2fba8b21/LICENSE) and all 101 individual files identify **CC0 1.0**. Each record cites the SCHOTT Zemax catalog 2017-01-20b. Meridian redistributes the selected numeric data from the CC0 database. The dedication grants no trademark rights. The distribution omits the manufacturer’s catalog files and data sheets.

[N-series sources](https://github.com/polyanskiy/refractiveindex.info-database/tree/e6d15e364f70de1cad8a96a20f75689f2fba8b21/database/data/specs/schott/optical)
use the CSV name plus `.yml`. Each row preserves the upstream coefficients
and complete file hash. The original `records.csv` stays byte-for-byte
unchanged so the independent M3 archives still verify.

Pinned database revision `e6d15e364f70de1cad8a96a20f75689f2fba8b21`. Hashes cover every byte of each upstream YAML file, including data omitted from the extract.

| Source | Interval in nm | SHA-256 |
| --- | --- | --- |
| [N-BK7](https://github.com/polyanskiy/refractiveindex.info-database/blob/e6d15e364f70de1cad8a96a20f75689f2fba8b21/database/data/specs/schott/optical/N-BK7.yml) | 300–2500 | `87da400af68251beaeb605a85fb949483fa082c609a5b1d78b4823cb9f4f65b8` |
| [N-F2](https://github.com/polyanskiy/refractiveindex.info-database/blob/e6d15e364f70de1cad8a96a20f75689f2fba8b21/database/data/specs/schott/optical/N-F2.yml) | 365–2500 | `85c50ba2f37383a07a3e7dd85cea8c25ef9c7e090500e73ac8398315fe6ddd0a` |

## Independent calculation

The [Python reference](../data/glass/reference.py) starts from the source decimals and evaluates Bᵢ / (1 − Cᵢ / λ²) at 80-digit precision. It also checks that the d-line index and Abbe number round to the source values (five decimal places for nd, six for N-ZK7A, and two for Vd). Run these checks from the repository root.

```sh
python3 data/glass/reference.py
cargo test --locked -p meridian-core glass
```

For a provenance audit, supply `--upstream PATH` to the Python command, where PATH is a local checkout of the pinned database. The script verifies the original license and YAML hashes, CC0 statements, formula, coefficients, temperature, bounds and published d-line values. The ordinary offline check also compares the generated [Rust table](../crates/meridian-core/src/glass/schott.rs) with both local CSVs. The Rust tests compare all 101 glasses with independently evaluated F/d/C indices, Vd and both interval endpoints. They reject the immediately adjacent out-of-range floating-point values. Regenerate the table after reviewing source changes with `python3 data/glass/reference.py --upstream PATH --write`. Cargo uses the committed table directly, without Python or network access.

| Glass | F at 486.1327 nm | d at 587.5618 nm | C at 656.2725 nm | Vd |
| --- | ---: | ---: | ---: | ---: |
| N-BK7 | 1.522376289731229 | 1.516800034500588 | 1.514322347261375 | 64.167336237499 |
| N-F2 | 1.632077863634896 | 1.620053137303155 | 1.615057901310349 | 36.430934774098 |

Absolute tolerances against the unrounded reference are 2 × 10⁻¹⁵ per index and 10⁻¹¹ for Vd. Subtracting similar indices amplifies rounding in the Abbe number. The integration example checks plane refraction at 30° to 10⁻¹² in reduced direction sine. These limits test numerical evaluation of the tabulated model. Actual glass requires melt and environmental data for that use case.

## I17 · Try a different glass at one surface

A trial changes the medium **after** one named interface. Keep the
original detector, pupil, field weights, stop and lens geometry fixed.
The surface ID is exact and case sensitive. In the [crown
singlet](../examples/crown.json) the glass starts at `front` (S2).
In the [achromat](../examples/achromat.json) the second glass starts at
`cement` (S3). Replacing the latter with N-BK7 leaves glass on both
sides with the same index. The interface then has zero power at
each wavelength, though its aperture still applies.

Use a compiled version 1.1 imaging design and the record's exact
source digest. The caller supplies the revision of the copy.

```rust
let glass = &meridian_core::glass::N_F2;
let trial = crown.trial_glass("front", glass.name, glass.source_sha256, 2)?;
```

The original stays available for comparison. The title and source
identify the starting design. Inspect the embedded glass records to
tell the roles apart. The trial recompiles all wavelengths, including
the nonreference lines. For example, a 350 nm line is valid for
N-BK7 and prevents a switch to N-F2. A constant index, an unchanged
glass, a mismatched source or a missing interface also fails.

### Fixed detector check

| Change | Original weighted RMS (µm) | Trial weighted RMS (µm) | Trial BFL F − C (mm) | Trial best gap at 0° (mm) | Trial best gap at +6° (mm) |
| --- | ---: | ---: | ---: | ---: | ---: |
| S2 N-BK7 → N-F2 in the singlet | 35.102553 | 731.698683 | −2.241088 | 81.659470 | 80.555823 |
| S3 N-F2 → N-BK7 in the doublet | 27.672308 | 801.952481 | −1.243708 | 77.344379 | 76.194234 |

The first two columns use the [field-weighted RMS](achromat.md)
at the original sensor. The last two give separate polychromatic
minima measured from the rear vertex toward +z. The large increase
at the fixed sensor includes defocus. Neither example has been
reoptimized. F − C is the signed difference of paraxial back focal
lengths. It is negative when the F line focuses nearer the lens.

Reproduce the checks from the repository root.

```sh
cargo test --offline --locked -p meridian-project glass_trial
python3 -m unittest discover -s tools -p test_achromat.py -v
```

The Rust tests check the named substitution, including the pair
saved in a study and read back. The [independent
calculation](../tools/test_achromat.py) constructs both trial
prescriptions directly from the two pinned example records. It
checks the CLI exports against a separate [ray
trace](../tools/achromat_reference.py) with a 10⁻¹² m absolute
tolerance for matched distances. Use the unrounded calculation for
this test. Each trial transmits 6,144 area samples, 12 chiefs and
252 fan samples. Only the area samples contribute to RMS.
