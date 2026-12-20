#!/usr/bin/env python3
"""Independent 70-digit pupil check for examples/singlet.json.

Run with Python 3. No project code or external packages are used. All lengths
are in millimetres until the final RMS conversion. This calculation assumes
the two specific equal and opposite radii, axial illumination and air on
both sides. It uses scalar angles in one meridian, represented by tangents.
"""

from decimal import Decimal, localcontext


RADIUS = Decimal(50)
THICKNESS = Decimal(5)
INDEX = Decimal("1.5")
GAP = Decimal("49.152542372881356")
BEAM_RADIUS = Decimal(5)
RINGS = 128
AZIMUTHS = 16


def sag(height):
    """Positive inward sag magnitude on either face."""
    return RADIUS - (RADIUS**2 - height**2).sqrt()


def glass_slope(front):
    # Front normal points at -asin(front/R) relative to the positive axis.
    # Snell adds asin(front/(R*n)). Subtract angles via their tangents.
    a = front / (RADIUS**2 - front**2).sqrt()
    b = front / ((RADIUS * INDEX)**2 - front**2).sqrt()
    return (b - a) / (1 + a * b)


def trace(sample, rear_stop):
    """Fix one hit radius, then solve for the other by scalar iteration."""
    front = rear = sample
    for _ in range(64):
        change = (THICKNESS - sag(front) - sag(rear)) * glass_slope(front)
        if abs(rear - front - change) < Decimal("1e-65"):
            break
        if rear_stop:
            front = rear - change
        else:
            rear = front + change
    else:
        raise ArithmeticError("Unresolved height on the singlet")

    # The rear normal now points at +asin(rear/R). Apply Snell to the
    # signed difference between the incident angle and the normal.
    u = glass_slope(front)
    w = rear / (RADIUS**2 - rear**2).sqrt()
    sine = INDEX * (u - w) / ((1 + u**2) * (1 + w**2)).sqrt()
    t = sine / (1 - sine**2).sqrt()
    outgoing_slope = (w + t) / (1 - w * t)
    detector = rear + (GAP + sag(rear)) * outgoing_slope
    return front, rear, detector


def reference(rear_stop, front_clear, rear_clear=10):
    # Midpoints in squared radius give equal projected areas. Symmetry
    # gives a zero centroid and 16 equal squared errors per passing ring.
    hits = []
    for k in range(RINGS):
        sample = BEAM_RADIUS * (Decimal(2 * k + 1) / (2 * RINGS)).sqrt()
        front, rear, detector = trace(sample, rear_stop)
        if abs(front) <= front_clear and abs(rear) <= rear_clear:
            hits.append(detector)
    count = len(hits) * AZIMUTHS
    rms = 1000 * (sum(hit**2 for hit in hits) / len(hits)).sqrt()
    return count, rms, front, rear


def check(label, rear_stop, front_clear, expected_rays, expected_rms, rear_clear=10):
    count, rms, front, rear = reference(rear_stop, front_clear, rear_clear)
    if count != expected_rays:
        raise ArithmeticError(f"{label} passed {count} rays, expected {expected_rays}")
    print(f"{label}  {count}/{RINGS * AZIMUTHS}  {rms:.12f} µm RMS")
    if f"{rms:.6f}" != expected_rms:
        raise ArithmeticError(f"{label} disagrees with {expected_rms} µm")
    if rear_stop:
        print(f"  Outermost sample at front {front:.9f} mm, rear {rear:.9f} mm")


def main():
    with localcontext() as ctx:
        ctx.prec = 70
        check("1.0 either stop or 1.1 front stop", False, 10, 2048, "39.262813")
        check("1.1 rear stop", True, 10, 2048, "43.172442")
        check("1.0 with 4 mm front aperture radius", False, 4, 1312, "19.967618")
        check("Study copy with 4 mm rear aperture radius", False, 10, 1392,
              "21.840892", rear_clear=4)
        # A 5 mm disk cannot fit a 4 mm stop. Version 1.1 rejects this
        # input before tracing. No RMS value is defined in that case.


if __name__ == "__main__":
    main()
