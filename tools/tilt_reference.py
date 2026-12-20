"""W07. Signed displacement of the W06 clear disk by the linear part of W05.

The pupil OPD is index * (slope_x*x + slope_y*y) in metres. Both image
formation and the intensity transform use a negative Fourier exponent.
The sample coordinates stay fixed when wavelength, index or slope changes.
"""
import json
from math import cos, fsum, hypot, sin, tau
from sys import float_info

from diffraction_reference import airy, mtf, reference as clear_disk


POINTS_M = ((0, 0), (1e-6, 0), (-1e-6, 0), (0, 0.5e-6), (0, -0.5e-6),
            (1e-6, -0.5e-6), (-1e-6, 0.5e-6))
FREQUENCIES_PER_M = ((0, 0), (250000, 0), (-250000, 0), (0, 250000), (0, -250000),
                     (150000, 200000), (-150000, -200000), (500000, 0), (600000, 0))


def _scalar(value):
    if type(value) not in (int, float) or not -float_info.max <= value <= float_info.max:
        raise ValueError('expected a finite real scalar')
    if value and abs(value) < float_info.min:
        raise ArithmeticError('subnormal input')
    return float(value)


def reference(*, vacuum_m=500e-9, index=1.25, slope_x=2e-5, slope_y=-1e-5):
    """Fixed image samples in metres and complex incoherent OTF in cycles/m."""
    vacuum_m, index, slope_x, slope_y = map(_scalar, (vacuum_m, index, slope_x, slope_y))
    disk = clear_disk(vacuum_m=vacuum_m, index=index)
    distance = disk['image_distance_m']
    scale = disk['scale_m']
    cutoff = disk['incoherent_cutoff_cycles_per_m']
    peak = disk['radial'][0]['psf_per_m2']
    dx, dy = distance*slope_x, distance*slope_y
    if (slope_x and abs(dx) < float_info.min) or (slope_y and abs(dy) < float_info.min):
        raise ArithmeticError('unresolved displacement')

    psf = []
    for x, y in POINTS_M:
        radius = hypot(x-dx, y-dy)
        q = radius/scale
        if radius and q == 0:
            raise ArithmeticError('unresolved normalized radius')
        amplitude, _ = airy(q)
        density = peak*amplitude**2
        if amplitude and density < float_info.min:
            raise ArithmeticError('unresolved point spread sample')
        psf.append(dict(x_m=x, y_m=y, amplitude_ratio=amplitude, psf_per_m2=density))

    otf = []
    for fx, fy in FREQUENCIES_PER_M:
        contrast = mtf(hypot(fx, fy)/cutoff)
        # The shifted PSF adds a phase ramp. At and above cutoff the OTF
        # is exactly zero and there is no defined phase to evaluate.
        real, imag = contrast, 0.0
        if contrast:
            phase = -tau*fsum((fx*dx, fy*dy))
            if phase:
                real, imag = contrast*cos(phase), contrast*sin(phase)
        otf.append(dict(fx_per_m=fx, fy_per_m=fy, real=real, imag=imag, contrast=contrast))

    return dict(format='meridian-tilt-diffraction-1', diameter_m=disk['diameter_m'],
                image_distance_m=distance, vacuum_wavelength_m=vacuum_m, index=index,
                slope_x=slope_x, slope_y=slope_y, scale_m=scale, shift_x_m=dx, shift_y_m=dy,
                incoherent_cutoff_cycles_per_m=cutoff, psf=psf, otf=otf)


if __name__ == '__main__':
    print(json.dumps(reference(), indent=2, allow_nan=False))
