# P05 · Sequential ZMX exchange

In Design Studio choose **Cooke triplet**, then **Exchange → Export .zmx…**
and enter a new path ending in `.zmx`. Choose **Import by path…** to reopen.
Check the seven rows, three fields and three spectral lines in the working
copy. Use **Save as** for a Studio JSON with the glass record digests.
Keep the original file. ZMX exchange transfers an optical prescription.
Comments, unused slots, drawings, mechanical extents, reports, tolerancing
and linked files are outside the transfer. No external data files are read.

## Supported prescription

* Text with uppercase command keywords and decimal numbers, including
  scientific notation. Export is UTF-8. Opening a file also accepts
  BOM-marked UTF-16. Use ASCII names for legacy readers. Inputs have an
  8 MiB limit and an 8192-byte record limit.
* Require `MODE SEQ`, `UNIT MM`, positive entrance diameter `ENPD`, an
  infinite object on SURF 0, one to 64 centered transmitting surfaces and
  a flat, unobscured image. Number surfaces consecutively. Place `STOP`
  on SURF 1. It must be planar for off-axis fields so that the entrance
  plane coincides with the stop. Keep all physical gaps `DISZ` positive.
  The last physical gap ends at the detector.
* `FTYP 0 0 nf nw 0 0 0` declares 1–16 angular fields and 1–16 lines.
  YFLN is in degrees with positive angle toward +Y. XFLN and vignetting
  must be zero. FWGN gives relative field weights, default one.
  `WAVM i λ weight` uses micrometres. Studio uses nm. Slots and PWAV
  are one-based. Only the declared field and wavelength counts are active.
  Weights must be positive. PWAV restores the selected line and an optional
  `NOTE 0 Meridian Studio field i` restores the selected field. Without
  this note the initial field is axial if present, otherwise the first.
* `TYPE STANDARD` or `TYPE EVENASPH` with signed curvature CURV = 1/R in
  mm⁻¹ (zero for a plane), conic constant CONI and even coefficients
  PARM 2, 3, 4 multiplying r⁴, r⁶, r⁸ in mm. PARM 1 and 5–8 must be zero
  if supplied. See [surface conventions](studio-geometry.md).
* Use `CLAP 0 radius` or `FLAP 0 radius` in mm. At a glass boundary a
  user-fixed `DIAM radius 1` also defines the clear **semi**-diameter
  if no explicit circular aperture is present. Automatic DIAM values alone
  cannot establish a hard clip. Export writes both fixed DIAM and CLAP.
* An omitted GLAS indicates air. For glass use `GCAT SCHOTT` and a named
  GLAS in the [bundled catalog](glass.md). Exact names are matched without
  regard to ASCII case, then stored with the catalog spelling. Ancillary
  nd/Vd numbers do not override the catalog. Check catalog revision and
  spectral limits when moving a lens between programs.

Unknown commands, ignored surfaces, ray aiming, pickups, active solves,
model glass, coordinate breaks, coatings, mirrors, obscurations, finite
conjugates and multi-configuration designs are outside the supported subset.
Unsupported optics produce an error. Meridian validates and reads its own
export before publishing to a new file. The input file is never overwritten.

## Interoperability checks

The grammar was checked against Optiland 0.7.1's public
[reader](https://github.com/optiland/optiland/blob/v0.7.1/optiland/fileio/zemax/reader/parser.py),
[writer](https://github.com/optiland/optiland/blob/v0.7.1/optiland/fileio/zemax/writer/encoder.py)
and [glass resolution](https://github.com/optiland/optiland/blob/v0.7.1/docs/zemax_import.rst).
The checks cover this subset. No commercial reader was tested.

```sh
cargo test --release --locked -p meridian-project --lib studio::exchange
```

The [fixtures and tests](../crates/meridian-project/src/studio/exchange.rs)
include an independently written plano asphere, all catalog names, invalid
records, file protection and a Cooke triplet with surface 2 narrowed to
4.5 mm. Export and readback preserved 27 signed detector hits and nine
clipped outcomes including the surface of loss.

For an independent check on Linux, Optiland 0.7.1 loaded the actual Meridian
exports using `load_zemax_file`. Trace all field and wavelength combinations
with `trace_generic(0, angle/max_abs_angle, px, py, nm/1000)`. Use normalized
pupils (0, 0), (0.25, −0.63), (−0.55, 0.21) and (0, 0.96). Compare its final
x and y to `Train::trace` in mm, retaining signs.

| Meridian export | Rays | Maximum absolute coordinate difference |
| --- | ---: | ---: |
| Original Cooke triplet, 0°, 4°, 8° at F, d, C | 36 | 1.43 × 10⁻¹⁴ mm |
| SINGLET fixture, 0°, −4° at 550, 1040 nm | 16 | 1.01 × 10⁻¹⁰ mm |

The largest difference was on the centered pupil at −4°, 1040 nm.
Optiland gave y = −6.444274718695087 mm and Meridian −6.444274718595038 mm.
The 1 pm absolute coordinate tolerance allows for reciprocal conversion,
surface convergence and different arithmetic near zero. It is one millionth
of a micrometre. Three external reference samples are retained as Rust tests.
Both files rewritten by Optiland reopened in Meridian. That writer reset
weights to one and sorted the asphere's fields. Check selections and weights
after external edits. No external package is needed to build or run Meridian.
