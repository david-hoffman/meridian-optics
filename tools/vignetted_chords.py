"""Integrate the crown singlet's rear-aperture chord cut. Lengths are mm."""

from functools import lru_cache
from math import cos, fsum, hypot, isfinite, pi, radians, sin, sqrt

from achromat_reference import indices

R, B, M = 102.674019, 5.0, 4.925
Z = 5 - M * M / (R + sqrt(R * R - M * M))
G = 98.39
LINES = ("F", "d", "C")
LINE_WEIGHTS = (1, 2, 1)
FIELD_WEIGHTS = {-3: 1, 0: 2, 3: 1, 6: 1}
GLASS = indices()
BK7 = tuple(GLASS[line][0] for line in LINES)


@lru_cache(None)
def rule(n):
    """Gauss-Legendre nodes on [0, 1], with weights summing to one."""
    out = []
    for i in range(1, n + 1):
        x = cos(pi * (i - 0.25) / (n + 0.5))
        for _ in range(9):
            p, q = 1.0, x
            for j in range(2, n + 1):
                p, q = q, ((2 * j - 1) * x * q - (j - 1) * p) / j
            deriv = n * (p - x * q) / (1 - x * x)
            x -= q / deriv
        out.append(((1 + x) / 2, 1 / ((1 - x * x) * deriv * deriv)))
    return out


def root(f, lo, hi):
    """Bisect a bracketed scalar root without changing the reference rule."""
    a, b = f(lo), f(hi)
    if not a * b < 0:
        raise ArithmeticError(
            f"Expected opposite edge signs, got {a:.17g}, {b:.17g} "
            f"at {lo:.17g}, {hi:.17g}"
        )
    for _ in range(54):
        mid = (lo + hi) / 2
        value = f(mid)
        if not isfinite(value):
            raise ArithmeticError(f"Nonfinite chord residual at {mid:.17g}")
        if (value > 0) == (a > 0):
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


def spectral(angle, n, order, check_boundary=False):
    """Trace one wavelength and field. Weights are launch-plane area in mm²."""
    s, c = sin(radians(angle)), cos(radians(angle))

    def front(u, y):
        # u=x². First intersection from z=0 and momentum in the glass.
        d = (R + 1) * c - y * s
        C = u + y * y + 2 * R + 1
        v = sqrt(d * d - C)
        t = C / (d + v)
        z1 = t * c
        y1 = y + t * s
        k = (sqrt(n * n - 1 + (v / R) ** 2) - v / R) / R
        return y1, z1, k, s - k * y1, c + k * (R + 1 - z1)

    def aperture(u, y):
        # Rear-rim-plane height squared minus the physical radius squared.
        y1, z1, k, py, pz = front(u, y)
        w = (Z - z1) / pz
        return u * (1 - w * k) ** 2 + (y1 + w * py) ** 2 - M * M

    def exit_ray(x, y, probe=False):
        """Use signed vector Snell and the physical rear-sphere intersection."""
        y1, z1, k, py, pz = front(x * x, y)
        radius = hypot(x, y1)
        if not radius < 8:
            raise ArithmeticError(
                f"Front-cap hit outside its clear aperture: x={x:.17g}, "
                f"y={y:.17g}, radius={radius:.17g} mm"
            )
        px = -x * k
        zc = z1 - 5 + R
        b = x * px + y1 * py + zc * pz
        C = x * x + y1 * y1 + (z1 - 5) * (zc + R)
        v = sqrt(b * b - C * n * n)
        t = -C / (b + v)
        x2, y2, z2 = x + t * px, y1 + t * py, z1 + t * pz
        rear_radius = hypot(x2, y2)
        if probe:
            return rear_radius - M
        if not (t > 0 and rear_radius <= M + 1e-13):
            raise ArithmeticError(
                f"Rear-cap intersection failed. t={t:.17g}, "
                f"radius={rear_radius:.17g} mm, limit={M:.17g} mm"
            )
        h = (sqrt(1 - n * n + (v / R) ** 2) - v / R) / R
        qz = pz + h * (z2 - 5 + R)
        if not qz > 0:
            raise ArithmeticError(f"Rear refraction failed. qz={qz:.17g}")
        a, b = (px + h * x2) / qz, (py + h * y2) / qz
        return x2 + (5 + G - z2) * a, y2 + (5 + G - z2) * b, a, b

    # The boundaries meet at one chord. For an off-axis field the opposite
    # disk portion stays untouched. Clipped sectors are integrated to the cut.
    if not angle:
        lim = root(lambda y: aperture(0.0, y), 0.0, B)
        spans = [(-lim, 0.0, True), (lim, 0.0, True)]
    else:
        seam = root(lambda y: aperture(B * B - y * y, y), -B, B)
        tip = (
            root(lambda y: aperture(0.0, y), 0.0, B)
            if angle > 0
            else root(lambda y: aperture(0.0, y), -B, 0.0)
        )
        spans = [(-B if angle > 0 else B, seam, False), (tip, seam, True)]

    if check_boundary:
        # Unweighted probes check the cut against the true rear-cap edge.
        for tip, mid, clipped in spans:
            if not clipped:
                continue
            for k in range(1, 100):
                y = tip + (mid - tip) * k / 100
                u = root(lambda u: aperture(u, y), 0.0, B * B - y * y)
                x = sqrt(u)
                edge_error = exit_ray(x, y, True)
                if not abs(edge_error) < 1e-12:
                    raise ArithmeticError(
                        f"Rear cut misses the physical edge by {edge_error:.3g} mm "
                        f"at field {angle}°, wavelength index {n:.17g}, y={y:.17g} mm"
                    )
                for step in (-1e-7, 1e-7):
                    side = step * exit_ray(x + step, y, True)
                    if not side > 0:
                        raise ArithmeticError(
                            f"Rear cut does not change side at field {angle}°, "
                            f"wavelength index {n:.17g}, y={y:.17g} mm, "
                            f"x-step={step:.1g} mm"
                        )

    nodes = []
    for tip, mid, clipped in spans:
        for t, wt in rule(order):
            # Endpoint substitution y=tip + (mid-tip)t² resolves the chord tip.
            y = tip + (mid - tip) * t * t
            umax = B * B - y * y
            if clipped:
                umax = root(lambda u: aperture(u, y), 0.0, umax)
            elif not aperture(umax, y) < 0:
                raise ArithmeticError(
                    f"Unclipped launch rim violates rear aperture at field "
                    f"{angle}°, wavelength index {n:.17g}, y={y:.17g} mm"
                )
            width = sqrt(umax)
            for h, wh in rule(order):
                # Mirror about x=0; odd x and slope-x moments cancel.
                nodes.append(
                    (4 * abs(mid - tip) * t * wt * width * wh, *exit_ray(width * h, y))
                )
    return nodes, spans


def check_cuts(angle, n):
    """Run rear-aperture edge checks and return the two meridional spans."""
    return spectral(angle, n, 4, check_boundary=True)[1]


def field(angle, order):
    """Combine F/d/C rays with 1:2:1 line weights. Lengths are in mm."""
    rays = []
    flux = []
    for n, line_weight in zip(BK7, LINE_WEIGHTS):
        nodes, _ = spectral(angle, n, order)
        flux.append(fsum(row[0] for row in nodes) / (pi * B * B))
        rays.extend((line_weight * weight, x, y, a, b) for weight, x, y, a, b in nodes)
    total = fsum(row[0] for row in rays)
    ym = fsum(weight * y for weight, x, y, a, b in rays) / total
    bm = fsum(weight * b for weight, x, y, a, b in rays) / total
    pq = fsum(weight * (x * a + (y - ym) * (b - bm)) for weight, x, y, a, b in rays)
    qq = fsum(weight * (a * a + (b - bm) ** 2) for weight, x, y, a, b in rays)
    return dict(
        flux=total / (4 * pi * B * B),
        lines=flux,
        y=ym,
        b=bm,
        pq=pq,
        qq=qq,
        best=G - pq / qq,
        score=lambda g: fsum(
            weight * ((x + a * (g - G)) ** 2 + (y - ym + (b - bm) * (g - G)) ** 2)
            for weight, x, y, a, b in rays
        )
        / total,
    )


def case(order):
    """Return fields and (flux, common gap, RMS, axial RMS, saved RMS pair)."""
    fields = {angle: field(angle, order) for angle in (-3, 0, 3, 6, -6)}
    for angle in (3, 6):
        for key in ("y", "b", "flux", "pq", "qq"):
            sign = -1 if key in ("y", "b") else 1
            error = abs(fields[angle][key] - sign * fields[-angle][key])
            if not error < 5e-14:
                raise ArithmeticError(
                    f"Mirrored fields disagree for {key}: {angle}° error {error:.3g}"
                )
        for line, (positive, negative) in enumerate(
            zip(fields[angle]["lines"], fields[-angle]["lines"])
        ):
            if abs(positive - negative) >= 1e-14:
                raise ArithmeticError(
                    f"Mirrored field flux differs at {angle}°, line {line}: "
                    f"{positive:.17g} vs {negative:.17g}"
                )

    def avg(fn):
        return fsum(
            weight * fn(fields[angle]) for angle, weight in FIELD_WEIGHTS.items()
        ) / sum(FIELD_WEIGHTS.values())

    gap = G - avg(lambda result: result["pq"]) / avg(lambda result: result["qq"])
    flux = avg(lambda result: result["flux"])

    def rms(g):
        return 1000 * sqrt(
            avg(lambda result: result["flux"] * result["score"](g)) / flux
        )

    return fields, (
        flux,
        gap,
        rms(gap),
        1000 * sqrt(fields[0]["score"](gap)),
        rms(G),
        1000 * sqrt(fields[0]["score"](G)),
    )


if __name__ == "__main__":
    for order in (4, 6, 8, 12, 16, 24, 32, 48):
        _, result = case(order)
        print(
            f"order={order:>2} flux={result[0]:.12f} gap={result[1]:.9f} mm "
            f"weighted={result[2]:.6f} µm axial={result[3]:.6f} µm "
            f"saved={result[4]:.6f} µm / {result[5]:.6f} µm"
        )
    glass_indices = indices()
    for angle in (0, 3, 6, -6):
        for line in LINES:
            spans = check_cuts(angle, glass_indices[line][0])
            print(
                f"cut {angle:>3}° {line}: "
                + ", ".join(f"{a:.6f}..{b:.6f} mm" for a, b, _ in spans)
            )
