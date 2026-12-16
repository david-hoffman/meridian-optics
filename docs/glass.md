# Glass selection and dispersion

A geometric trace can use **N-BK7** for a crown element and **N-F2** for a more dispersive flint. At the same curvature N-F2 bends blue light farther from the red ray. A designer can balance that extra dispersion with an element of opposite power.

Select an exact name with `meridian_core::glass::lookup`. For a saved material, retain both `name` and `source_sha256` and call `resolve` before use. An unavailable record or digest mismatch is an error. Evaluate `glass.index(wavelength_m)` once per material and spectral line to fill the corresponding system's `n_after` values. The data are compiled into the library for offline use.

## Physical conventions

Both records specify 293 K. We use the real catalog index relative to air, with ambient air defined as exactly 1 at every wavelength. Use the catalog wavelength directly, in metres at the API boundary. Do not divide it by the glass index. The model applies no air dispersion, pressure or humidity adjustment, thermal correction, absorption, melt variation or coating loss.

The [numeric extract](../data/glass/records.csv) contains the three pairs of Sellmeier coefficients for refractiveindex.info **formula 2**, with zero constant offset. For wavelength λ converted to micrometres the positive real index is

```text
n = sqrt(1 + Σᵢ Bᵢ λ² / (λ² − Cᵢ))
Vd = (nd − 1) / (nF − nC)
```

The B terms are dimensionless. The C terms are already squared resonance wavelengths in µm². Formula 1 stores unsquared resonance wavelengths and would require a separate conversion. The evaluator accepts both endpoints of the stated validity interval. It rejects extrapolation, nonfinite or nonpositive wavelengths, poles and nonpositive or nonfinite index squares.

## Source and rights

M. N. Polyanskiy, [Refractiveindex.info database of optical constants](https://doi.org/10.1038/s41597-023-02898-2), *Scientific Data* **11**, 94 (2024). The [database dedication](https://github.com/polyanskiy/refractiveindex.info-database/blob/e6d15e364f70de1cad8a96a20f75689f2fba8b21/LICENSE) and both individual files identify **CC0 1.0**. Each record cites the SCHOTT Zemax catalog 2017-01-20b. Meridian redistributes the selected numeric data from the CC0 database. The dedication grants no trademark rights. The distribution omits the manufacturer’s catalog files and data sheets.

Pinned database revision `e6d15e364f70de1cad8a96a20f75689f2fba8b21`. Hashes cover every byte of each upstream YAML file, including data omitted from the extract.

| Source | Interval in nm | SHA-256 |
| --- | --- | --- |
| [N-BK7](https://github.com/polyanskiy/refractiveindex.info-database/blob/e6d15e364f70de1cad8a96a20f75689f2fba8b21/database/data/specs/schott/optical/N-BK7.yml) | 300–2500 | `87da400af68251beaeb605a85fb949483fa082c609a5b1d78b4823cb9f4f65b8` |
| [N-F2](https://github.com/polyanskiy/refractiveindex.info-database/blob/e6d15e364f70de1cad8a96a20f75689f2fba8b21/database/data/specs/schott/optical/N-F2.yml) | 365–2500 | `85c50ba2f37383a07a3e7dd85cea8c25ef9c7e090500e73ac8398315fe6ddd0a` |

## Independent calculation

The [Python reference](../data/glass/reference.py) starts from the source decimals and evaluates Bᵢ / (1 − Cᵢ / λ²) at 80-digit precision. It also checks that the d-line index and Abbe number round to each source's published five and two decimal places. Run these checks from the repository root.

```sh
python3 data/glass/reference.py
cargo test --locked -p meridian-core glass
```

For a provenance audit, supply `--upstream PATH` to the Python command, where PATH is a local checkout of the pinned database. The script verifies the original license and YAML hashes, CC0 statements, formula, coefficients, temperature, bounds and published d-line values. The Rust tests compare the embedded data to the extract, check the two interval endpoints and reject the immediately adjacent out-of-range floating-point values.

| Glass | F at 486.1327 nm | d at 587.5618 nm | C at 656.2725 nm | Vd |
| --- | ---: | ---: | ---: | ---: |
| N-BK7 | 1.522376289731229 | 1.516800034500588 | 1.514322347261375 | 64.167336237499 |
| N-F2 | 1.632077863634896 | 1.620053137303155 | 1.615057901310349 | 36.430934774098 |

Absolute tolerances against the unrounded reference are 2 × 10⁻¹⁵ per index and 10⁻¹¹ for Vd. Subtracting similar indices amplifies rounding in the Abbe number. The integration example checks plane refraction at 30° to 10⁻¹² in reduced direction sine. These limits test numerical evaluation of the tabulated model. Actual glass requires melt and environmental data for that use case.
