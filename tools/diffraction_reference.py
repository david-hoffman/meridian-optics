"""W06. Ideal clear-disk diffraction in the paraxial image plane.

A monochromatic pupil with zero residual phase. The radial Airy reference
is deliberately limited to the center and first bright ring, r/s <= 2.
All physical inputs and the JSON output use SI units.
"""
import json
from math import acos, factorial, fsum, isfinite, pi, sin, sqrt
from sys import float_info


def airy(q):
    """Signed, peak-relative field and unit-total encircled energy at r/s."""
    if isinstance(q, bool) or not 0 <= q <= 2:
        raise ValueError('expected a normalized image radius from 0 to 2')
    if q == 0:
        return 1.0, 0.0
    # J0 and 2 J1/u with u = pi*q. Sum the J0 correction separately so
    # that tiny disks retain their energy even when J0 rounds to one.
    t = (pi*q/2)**2
    if t < float_info.min:
        raise ArithmeticError('unresolved encircled energy near zero')
    terms = []
    term = 1
    for k in range(1, 25):
        term *= -t/(k*k)
        terms.append(term)
    correction = fsum(terms)
    amplitude = 1 + fsum(term/(k+1) for k, term in enumerate(terms, 1))
    energy = -correction*(2+correction) - t*amplitude**2
    return amplitude, energy


def mtf(nu):
    """Incoherent contrast at a radial frequency divided by cutoff."""
    if isinstance(nu, bool) or not isfinite(nu) or nu < 0:
        raise ValueError('expected a finite nonnegative radial frequency')
    if nu >= 1:
        return 0.0
    angle = 2*acos(nu)
    if angle < 0.25:
        # Near tangency, avoid subtracting two nearly equal numbers.
        return fsum((-1)**(k+1)*angle**(2*k+1)/factorial(2*k+1)
                    for k in range(1, 6))/pi
    return (angle - sin(angle))/pi


def _central_radius(level):
    # The real field decreases from the central peak through the first zero.
    lo, hi = 0.0, 1.5
    for _ in range(54):
        mid = (lo + hi)/2
        if airy(mid)[0] > level:
            lo = mid
        else:
            hi = mid
    return (lo + hi)/2


def reference(*, diameter_m=0.010, distance_m=0.050, vacuum_m=500e-9, index=1.25):
    """Analytic point spread and contrast in physical image coordinates."""
    if any(isinstance(x, bool) or not isfinite(x) or x <= 0
           for x in (diameter_m, distance_m, vacuum_m, index)):
        raise ValueError('expected positive finite diameter, distance, wavelength and index')
    wavelength = vacuum_m/index
    ratio = distance_m/diameter_m
    scale = wavelength*ratio
    if not all(isfinite(x) and x >= float_info.min for x in (wavelength, ratio, scale)):
        raise ArithmeticError('unrepresentable diffraction scale')
    cutoff = 1/scale
    peak = (pi/4)*cutoff*cutoff
    if not (isfinite(peak) and peak >= float_info.min):
        raise ArithmeticError('unrepresentable point spread')
    radial = []
    for q in (0, 0.25, 0.5, 1, 1.5, 2):
        amplitude, energy = airy(q)
        density = peak*amplitude**2
        if density < float_info.min:
            raise ArithmeticError('unrepresentable point spread sample')
        radial.append(dict(radius_m=q*scale, amplitude_ratio=amplitude,
                           psf_per_m2=density, encircled_energy=energy))
    contrast = [dict(cycles_per_m=nu*cutoff, contrast=mtf(nu))
                for nu in (0, 0.25, 0.5, 0.75, 1, 1.25)]
    dark = _central_radius(0)
    return dict(format='meridian-circular-diffraction-1', diameter_m=diameter_m,
                image_distance_m=distance_m, vacuum_wavelength_m=vacuum_m, index=index,
                scale_m=scale, fwhm_diameter_m=2*scale*_central_radius(sqrt(0.5)),
                first_dark_radius_m=scale*dark, first_dark_encircled_energy=airy(dark)[1],
                incoherent_cutoff_cycles_per_m=cutoff, nyquist_pitch_m=scale/2,
                radial=radial, mtf=contrast)


if __name__ == '__main__':
    print(json.dumps(reference(), indent=2, allow_nan=False))
