# D12 · Which side of a pupil rim contains the ray?

Meridian uses the binary64 value nearest to √(x² + y²), with ties
rounded to even. The CPU [sampler](spot.md#reproducible-radius-calculation),
clear-aperture test and axial sphere intersection use the same
function. Compare with the stored radius in metres. A plane passes a
ray exactly on the rim. An axial ray at the radius of a spherical
cap is grazing. A larger radius misses the cap.

### A trace that used to pass

Set x to 0.01875 m and y to 0.025000000000000005 m. Take the binary64
values produced by these literals. Put the clear aperture at
0.03125 m. The exact height is just above the midpoint between the
rim and the next larger representable height. Before D12 the last
rounding step could put this ray on the rim.

| Surface at z = 0 | Earlier CPU result | D12 result |
| --- | --- | --- |
| Plane with this aperture | Transmitted | Clipped |
| Sphere of this radius | Grazing | Miss |
| Sphere one step larger, aperture also enlarged | Transmitted | Grazing |

Use a forward axial ray from z = −1 mm and a refractive index of 1 on
each side. To check the signs without taking a square root, use
N = 2⁵³ + 1 and express both coordinates in units of 2⁻⁵⁸ m.

```text
u = (3N − 4)/5        v = (4N + 3)/5
u² + v² = N² + 1
```

The neighboring heights are N−1 and N+1 in those units. For a case
on the lower side, use u = 2²⁷ + 2 and v = u²/2. Then u² + v² is
exactly one less than (v+1)². Both test rays are rotated through
four quadrants. The tests also rescale their radii by exact powers
of two.

## When the corrected square root suffices

For finite nonzero coordinates let a ≥ b be the two magnitudes.
If b/a < 2⁻²⁷ then H−a = b²/(H+a) < 2⁻⁵⁵ a, where H is the exact
radius. This cannot move a by half a floating-point step. Use the
[compensated square root](spot.md#reproducible-radius-calculation)
for the remaining ordinary inputs with 10⁻¹²⁰ ≤ a ≤ 10¹²⁰.

Let u = 2⁻⁵³ denote unit roundoff and Q = a² + b². The range bounds
keep nonzero product residuals normal. With nearest rounding, the
rounded sum S differs from Q by less than 3uQ and its rounded square
root h differs from H by less than 3uH. The two square residuals and
the FastTwoSum addition residual are exact. Adding them incurs less
than 5u²Q error. A fused subtraction of h² from S and the subsequent
addition cost less than another 12u²Q. Dividing by 2h and allowing
for the remaining Newton error (h−H)²/(2h) gives a conservative
bound of 32u²H for the unrounded corrected estimate.

FastTwoSum recovers the final addition remainder exactly. Let D be
the distance from the rounded estimate r to the previous float.
At a power of two this is the smaller adjacent spacing. Accept r if
the absolute remainder is below (½ − 4096ε)D, with ε = 2u. Since
D ≥ ur, this leaves ample room for the bound above. Nearer a
midpoint or outside the ordinary scale range, compare exact squares.
This guard controls arithmetic only. It adds no physical tolerance
to the aperture.

## Exact comparison

Write a = Mₐ U, b = Mᵦ U 2⁻ᵏ. Here U is the binary64 spacing at a,
Mₐ and Mᵦ are integer significands, and k is the gap between the
two effective exponents. Subnormals share their spacing with the
smallest normals. If k ≥ 28 the smaller component cannot move a.
Otherwise express H² in units of (U/2)².

```text
T = (2Mₐ)² + floor((2Mᵦ)² / 2^(2k))
L = (2Mᵦ)² mod 2^(2k)
J = floor(√T)
```

T needs at most 109 bits. The discarded fraction is less than one
and cannot change J because every integer square is an integer.
H ≤ √2 a, so the output spacing stays at U or doubles to 2U.
It doubles when J reaches 2⁵⁴. In either case the next midpoint
above the lower candidate is an integer in these half-step units.
Compare T with its square. On equality, L > 0 puts the exact radius
above the midpoint. With L = 0, choose the even significand. A carry
can produce a normal from a subnormal or infinity from the largest
finite binade.

These rules apply to the supplied Cartesian coordinates. Errors in
a previous intersection, material model or aiming calculation can
still affect which side of a physical stop the ray reaches. The
[oblique discriminant guard](batch.md) and GPU deferrals are separate.

## Repeat the checks

Run from the repository root with Rust 1.90 and Python 3.11 or newer.

```sh
cargo test --locked -p meridian-core midpoint
cargo run --release --locked -p meridian-core --example benchmark -- --check --threads 4
```

The [independent Python checker](../tools/check_radius.py) runs in
`make check`. It compiles a private copy of the core with a small
adapter. Every finite binary64 number is an integer multiple of
2⁻¹⁰⁷⁴. Express the input magnitudes and the returned radius in these
units. Compare four times the squared norm against the squared sums
of the returned value and its immediate neighbors. An odd significand
loses both ties. The upper neighbor of the largest finite value is
the virtual endpoint 2¹⁰²⁴.

```sh
python3 -B tools/check_radius.py
```

The 251,745 cases cover signs, scales, both sides of midpoints, exact
ties, powers of two, subnormals, overflow and non-finite inputs. Angles
and square roots seed some inputs and may differ by platform. The
interval check uses integer arithmetic throughout. On Debian 13
x86-64 the previous function missed 18,742 of these deliberately
difficult cases. The corrected one passed all of them with Python
3.12 and 3.13. This sample does not estimate the frequency of a
wrong decision in a design.

The release benchmark checked four scalar and packet variants for the
singlet and the three-doublet train at four sizes through 1,048,576
rays. They agreed exactly in all eight workloads. The software Vulkan
probe matched every launch status with 12 CPU retries. See the
[GPU criteria](compute.md) for the separate hardware requirements.
