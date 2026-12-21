"""W29. Closed-form angular derivatives, in mm. No ray tracer or differencing."""

from decimal import Decimal as D, localcontext


def point(r):
    a = (100 - r * r).sqrt()
    c = (100 - D("2.25") * r * r).sqrt()
    b = D(50) / 3 - a
    t = r * (D("1.5") * a - c) / (a * c + D("1.5") * r * r)
    # alpha = asin(1.5r/10) - asin(r/10), t = tan(alpha)
    first = D("1.5") / c - 1 / a
    second = r * (D("3.375") / c**3 - 1 / a**3)
    dt = (1 + t * t) * first
    ddt = (1 + t * t) * (2 * t * first**2 + second)
    x = r - b * t
    dx = 1 - r * t / a - b * dt
    ddx = -100 * t / a**3 - 2 * r * dt / a - b * ddt
    return x, dx, ddx, x * dx / r if r else dx**2


def solve(a, b, f):
    lo, hi = f(a), f(b)
    if lo * hi >= 0:
        raise ValueError("Expected opposite signs around the simple root")
    for _ in range(220):
        mid = (a + b) / 2
        if f(mid) * lo > 0:
            a = mid
        else:
            b = mid
    return (a + b) / 2


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        fold = solve(D(0), D(6), lambda r: point(r)[1])
        inner = solve(D(0), fold, lambda r: point(r)[0] - 2)
        outer = solve(fold, D(6), lambda r: point(r)[0] - 2)
        for r in [D(0), inner, D(4), fold, outer, D(6)]:
            x, dx, ddx, j = point(r)
            print(f"r={r:.25f} x={x:.25f} dx={dx:.25f} ddx={ddx:.25f} J={j:.25f}")
        print(f"regular gain={1 / point(inner)[3]:.25f}")
