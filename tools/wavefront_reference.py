"""W05. Analytic phase fixtures on a planar exit pupil, independent of Meridian.

Coordinates in the plane z = 0 use metres. Fields passed to project() receive
normalized x, y and return signed waves. The actual spherical wave stays fixed
when the center of the reference sphere moves along +z.
"""
from functools import partial
import json
from math import fsum, hypot, isfinite, sqrt, tau


RADIUS_M = 0.005
FOCUS_M = 0.050
INDEX = 1.25
VACUUM_M = 500e-9
SHIFT_M = 0.0001
MODES = ('piston', 'tilt_x', 'tilt_y', 'defocus')


def spherical(r_m, shift_m, *, chief_waves=0.0, focus_m=FOCUS_M,
              index=INDEX, vacuum_m=VACUUM_M):
    """Actual minus reference phase path in waves at a physical pupil radius."""
    b = focus_m + shift_m
    if not all(isfinite(v) and v > 0 for v in (focus_m, b, index, vacuum_m)):
        raise ValueError('expected forward finite foci, positive index and vacuum wavelength')
    if not 0 <= r_m <= RADIUS_M or not isfinite(chief_waves):
        raise ValueError('expected a pupil radius in the disk and a finite chief phase')
    # Rationalize both excess distances and their difference to retain weak defocus.
    lf, lb = hypot(focus_m, r_m), hypot(b, r_m)
    factor = (r_m / (lf + focus_m)) * (r_m / (lb + b))
    correction = 1 + (focus_m + b) / (lf + lb)
    waves = chief_waves - (index * shift_m / vacuum_m) * factor * correction
    if not isfinite(waves):
        raise ArithmeticError('unrepresentable phase')
    return waves


def imposed(x, y):
    """A piston, signed tilt and centered quadratic on the normalized disk."""
    tilt_m = INDEX * RADIUS_M * (2e-5*x - 1e-5*y)
    return 0.25 + tilt_m / VACUUM_M + sqrt(3) * (x*x + y*y - 0.5) / 16


def _samples(panels):
    # Two equal-weight Gauss points per panel in squared normalized radius.
    # Eight equally spaced azimuths integrate the required disk harmonics.
    h = sqrt(0.5)
    circle = ((1, 0), (h, h), (0, 1), (-h, h), (-1, 0), (-h, -h), (0, -1), (h, -h))
    offset = 0.5 / sqrt(3)
    for j in range(panels):
        for delta in (-offset, offset):
            r = sqrt((j + 0.5 + delta) / panels)
            for x, y in circle:
                yield r*x, r*y


def project(field, panels):
    """Area projections and direct RMS for these low angular orders only."""
    if type(panels) is not int or panels < 1:
        raise ValueError('expected a positive integer panel count')
    samples = []
    for x, y in _samples(panels):
        waves = field(x, y)
        if not isfinite(waves):
            raise ArithmeticError('non-finite pupil sample')
        modes = (1, 2*x, 2*y, sqrt(3)*(2*(x*x + y*y) - 1))
        samples.append((waves, modes))
    n = len(samples)
    coefficients = [fsum(w*b[i] for w, b in samples)/n for i in range(4)]

    def rms(removed):
        return hypot(*(w - fsum(coefficients[i]*b[i] for i in range(removed))
                       for w, b in samples)) / sqrt(n)

    return dict(coefficients_waves=dict(zip(MODES, coefficients)),
                rms_waves=rms(0), rms_without_piston_waves=rms(1),
                rms_without_piston_tilts_waves=rms(3))


def _radial(x, y, shift_m):
    return spherical(RADIUS_M*hypot(x, y), shift_m)


def reference(panels=64):
    """Return signed samples and area summaries. Phases are unwrapped."""
    cases = {}
    for label, shift in [('ideal', 0.0), ('downstream', SHIFT_M),
                         ('upstream', -SHIFT_M), ('imposed', None)]:
        field = imposed if shift is None else partial(_radial, shift_m=shift)
        samples = {}
        for name, x, y in [('center', 0, 0), ('+x', 1, 0), ('-x', -1, 0),
                           ('+y', 0, 1), ('-y', 0, -1)]:
            w = field(x, y)
            samples[name] = dict(opd_m=w*VACUUM_M, waves=w, phase_rad=tau*w)
        cases[label] = dict(reference_shift_m=shift, samples=samples, **project(field, panels))
    return dict(format='meridian-planar-phase-1', radius_m=RADIUS_M, focus_m=FOCUS_M,
                vacuum_wavelength_m=VACUUM_M, index=INDEX, pupil_z_m=0,
                phase='exp(i*phase_rad - i*omega*t)', panels=panels,
                samples_per_case=16*panels, cases=cases)


if __name__ == '__main__':
    print(json.dumps(reference(), indent=2, allow_nan=False))
