# I02 · Fields, pupils and stop aiming

A chief ray goes through the center of the specified aperture stop. A marginal ray reaches the edge of that stop. Other surfaces may obstruct either ray. The solver distinguishes a solved launch that clips from a target it could not solve.

## Try a field

Run `cargo test --locked -p meridian-core field::` and `cargo test --locked -p meridian-core --doc`. The [public API example](../crates/meridian-core/src/field.rs) uses the reference singlet. The [independent reference](field-validation.md) works through a powered front, an internal stop and a powered rear surface.

1. Compile the [CPU system](batch.md) for the desired wavelength. Coordinates are absolute x, y, z in metres. Incident air has index 1. A stop is a zero-based surface index. At a refracting stop, the target is the actual surface hit before refraction.
2. Select `Field::Infinite` with projected angles `[αx, αy]` in radians and launch z. Each angle is strictly between −π/2 and π/2. Incident slopes are `[tan αx, tan αy]`, positive toward +x and +y. For `Field::Finite`, supply the object point `[x, y, z]`. Launch z must precede every clear cap. To predict the [paraxial image](first-order.md#i39--where-does-a-finite-object-form-an-image), supply the positive distance from the object plane to the first vertex.
3. Call `Aimer::new` once per field and system. Use `aim_batch` with pairs of sample ID and transverse coordinates `[x, y]` on the stop. To trace just the chief ray, use `aim([0.0, 0.0], id)`. The stop radius is its clear semi-diameter. Keep input coordinates within that radius, including after rounding.
4. Results keep their input slots. For each success, `ray` is the launch and `outcome` is the full masked [CPU trace](batch.md). Reuse that launch with `Paths::All` to inspect the physical path. The mathematical `stop_hit_m` extends through preceding apertures even if the physical ray clips. Base flux and vignetting on the physical outcome. Preserve aiming errors separately because they give no physical transmission estimate.

The solver uses one local branch. It does not search for multiple solutions near caustics. It neither selects the limiting stop automatically nor assigns statistical weights. Equal-area weights on the stop sample uniform area in its **transverse projection**. They do not in general represent uniform incident power in the entrance pupil of a powered train.

## Paraxial pupils

Use the [reduced-angle convention](first-order.md), with height and reduced angle `nθ`. Let the first row of the transfer from the first vertex to the stop be `[A, B]`, and the second column of the transfer from stop to final vertex be `[G, D]ᵀ`. Multiplying by the stop's own refraction leaves both of those pairs unchanged. For stop radius `r`, incident index 1 and final index `n'`, the results of `pupils` are

```text
entrance z = z_first + B/A       entrance radius = r/|A|
exit z     = z_last − n' G/D    exit radius     = r/|D|
```

The incident ray extended to the entrance pupil has height `y_stop/A`. Extending the final ray by `−n' G/D` cancels dependence on initial angle at the stop, giving image height `y_stop/D` by the unit determinant. Both z values are absolute and may locate virtual images. A denominator within 32 machine epsilons of zero returns `None` for that pupil, interpreted as infinity at this resolution. These are first-order pupil locations and sizes. The exact rays below include finite-aperture aberrations.

## Exact aiming

Use a two-component unknown `u`, the incident line extrapolated to the first vertex plane. Let `T` be the target's transverse coordinates and `Q` its 3D point on the sag. In each transverse coordinate, initialize with

```text
Infinite field, fixed slope t        u = (T − B t) / A
Finite point O, L = z_first − O_z    u = (T + B O_xy/L) / (A + B/L)
```

These come from `T ≈ A u + B t`, with `t = (u − O_xy)/L` for a finite point. If the stop is the first surface, intersect the incident line through Q directly with the first vertex plane. A seed denominator whose absolute value is at most `32 ε max(1, |A|)` reports a singular map. Here `ε = 2⁻⁵²`.

For each trial, trace through all preceding interfaces with the [same spherical intersections and vector Snell law](batch.md). Extend clear apertures to the available mathematical caps so that clipped rays can have a well-defined intended target. A missing cap or total internal reflection before the stop can still prevent aiming. Let `H(u)` be the actual intersection with the stop and `J` the 2×2 Jacobian of its x,y coordinates.

- Estimate column i by centered differences with step `ε^(1/3) max(r, |u_i|)`. This balances truncation of order step squared and roundoff of order ε divided by step. Use the available one-sided difference if one displaced ray fails. A determinant of magnitude at most `32 ε max(|J_ij|)²` indicates an unresolved inverse.
- Solve `J Δu = T − H_xy`. Try `u + Δu`, then halve the step up to 11 times. Accept a step only if the 3D distance to the current goal decreases. Stop after 20 accepted updates or a stalled search, returning an error with iteration count and original residual.
- Require `|H − Q| ≤ min(2 × 10⁻¹² r, 10⁻¹³ m)` and an actual stop hit inside the clear aperture. When a hit within tolerance overshoots the rim, shift the iteration goal inward by one quarter tolerance times the axial normal magnitude. Keep both original acceptance tests. A hit already inside retains its solution. This preserves exact edge contacts and avoids expanding the physical aperture.
- Retrace the accepted launch with the original clear apertures on every surface. Retain the first failure including any clipping or loss after the stop. At aperture separations comparable to the residual or binary64 rounding, classification can depend on the particular representable launch.

## Verification

The [stationary-path fixtures](field-validation.md) compare lengths to 1e−12 m and unit direction components to 1e−12, with exact clipping surfaces. Rotate the two fields into x and y and verify each chief and marginal ray again. Intersect pairs of real incident and outgoing lines, halving both angle slope and stop height. The maximum pupil discrepancy must decrease by a factor in 0.23–0.27 per halving and fall below 1e−9 m after four halvings.

The vignetting test illuminates two 1 mm radius apertures separated by 10 mm with parallel rays of slope 0.1. Of the projected stop area, `2/3 − √3/(2π)` is visible through the front aperture. With 64 equal-area annuli and 256 azimuths, the absolute fraction error must stay within `1/(6 × 64) + 1/256` by the [disk overlap bound](field-validation.md#geometric-vignetting-check). Other checks cover curved stops, a pupil at infinity, a failed trial versus geometric clipping, edge roundoff, singular fields, invalid inputs, iteration limits and preserving neighboring results in a mixed batch.
