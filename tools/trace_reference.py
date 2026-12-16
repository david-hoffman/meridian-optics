"""Generate I16 independent stop and detector traces in a new directory.

The only external data are the glass coefficients used by achromat_reference.
All construction and tracing use mm. Only the serialized ray lengths use m.
"""
import argparse
import csv
from functools import partial
from io import StringIO
import json
from math import asin, cos, hypot, isfinite, radians, sin, sqrt, tan, tau
from pathlib import Path

from achromat_reference import LINES, STOP_R, intercept, reference_v1, surfaces, trace


# Each control has one field in degrees and one d line.
CONTROLS = {'blocked': 60, 'vignetted': 14, 'mixed': 0, 'tir': 0, 'singular': 0}
CASES = ('crown', 'achromat', *CONTROLS)
COLUMNS = ('case', 'field', 'line', 'kind', 'ray_id', 'weight', 'target_x_m', 'target_y_m',
           'status', 'failed_surface', 'sensor_x_m', 'sensor_y_m', 'fan_y_m')


def control_project(case):
    """Original version 1.1 prescriptions for the five analytic checks."""
    angle = CONTROLS[case]

    def face(key, radius=None, index=1, clear=8, gap=10):
        shape = dict(kind='plane') if radius is None else dict(kind='sphere', radius=radius)
        return dict(id=key, shape=shape, semi_diameter=clear, gap=gap,
                    medium=dict(kind='constant', index=index))

    if case == 'tir':
        faces = [face('front', index=1.5), face('rear', radius=-10)]
    elif case == 'singular':
        faces = [face('front', radius=50, index=1.5, gap=150), face('rear')]
    else:
        faces = [face('front', radius=5 if case == 'mixed' else None, clear=4), face('rear')]
    return dict(schema=dict(major=1, minor=1), name=case, source='Original analytic control',
                coordinates='right_handed_positive_z', units=dict(length='mm', wavelength='nm'),
                object=dict(kind='infinite_fields', beam_diameter=16, launch_z=-1),
                wavelengths=[dict(value=587.5618, weight=2)],
                stop='front' if case == 'tir' else 'rear', surfaces=faces,
                sensor=dict(kind='plane', id='detector'),
                analysis=dict(sampling='equal_area', rings=4, azimuths=4),
                imaging=dict(reference_line=0, fields=[dict(angle_deg=angle, weight=1)]))


def _control_hit(case, x, y):
    """Return status, failed surface and optional detector xy for a stop target."""
    if case == 'singular':
        # First-order launch coefficient A = 1 − (150 / 1.5)(0.5 / 50) = 0.
        # The aim is singular before any physical ray has been established.
        return 'aim_singular', '', None

    r = hypot(x, y)
    if case == 'tir':
        # The axial incident ray sees the rear normal inclined by asin(r/10).
        # The detector at z=20 lies 20 − sqrt(100 − r²) beyond the rear hit.
        if 1.5*r > 10:
            return 'total_internal_reflection', 'rear', None
        if r:
            angle = asin(r/10) - asin(1.5*r/10)
            scale = 1 + (20 - sqrt(100 - r*r))*tan(angle)/r
            return 'transmitted', '', (x*scale, y*scale)
        return 'transmitted', '', (0, 0)

    # In air, project a rear-stop target back 10 mm to the front and
    # forward 10 mm to the sensor. The matched spherical front is axial.
    if case == 'mixed' and r > 5:
        # No full-sphere intersection exists even with the aperture extended.
        return 'aim_trace_miss', 'front', None
    shift = 10*tan(radians(CONTROLS[case]))
    if hypot(x, y - shift) > 4:
        return 'clipped', 'front', None
    return 'transmitted', '', (x, y + shift)


def _lens_hit(lens, theta, image_z, x, y):
    return 'transmitted', '', intercept(trace(lens, x, y, theta), image_z)


def _targets(rings, azimuths, radius):
    for i in range(rings):
        r = radius * sqrt((i + 0.5) / rings)
        for j in range(azimuths):
            phase = tau * j / azimuths
            yield 'area', r*cos(phase), r*sin(phase), 1 / (rings * azimuths)
    yield 'chief', 0, 0, 0
    for i in range(-10, 11):
        yield 'fan', 0, radius*i/10, 0


def _metres(mm):
    if mm is None:
        return ''
    if not isfinite(mm):
        raise ArithmeticError('non-finite reference length')
    return str(mm / 1000)


def _bundle(case, field, line, targets, hit):
    chief = None
    for ray_id, (kind, x, y, weight) in enumerate(targets):
        status, failed, sensor = hit(x, y)
        sx, sy = sensor if sensor is not None else (None, None)
        if kind == 'chief':
            chief = sy
        fan = sy - chief if kind == 'fan' and sy is not None and chief is not None else None
        yield dict(case=case, field=str(field), line=str(line), kind=kind, ray_id=str(ray_id),
                   weight=str(weight), target_x_m=_metres(x), target_y_m=_metres(y),
                   status=status, failed_surface=failed, sensor_x_m=_metres(sx),
                   sensor_y_m=_metres(sy), fan_y_m=_metres(fan))


def rows():
    """Yield independent CSV records in case, field, line and local ray order."""
    ref = reference_v1(rings=32, angles=16)
    for case, design in [('crown', ref['singlet']), ('achromat', ref['achromat'])]:
        for field, spec in enumerate(design['fields']):
            theta = radians(spec['angle_deg'])
            for line, name in enumerate(LINES):
                lens = surfaces(design['radii_mm'], ref['indices_bk7_f2'][name])
                hit = partial(_lens_hit, lens, theta, ref['sensor_z_mm'])
                targets = _targets(ref['rings'], ref['azimuths'], STOP_R)
                yield from _bundle(case, field, line, targets, hit)
    for case in CONTROLS:
        yield from _bundle(case, 0, 0, _targets(4, 4, 8), partial(_control_hit, case))


def freeze(directory):
    """Build every record before creating the new output directory."""
    table = StringIO()
    writer = csv.DictWriter(table, fieldnames=COLUMNS, lineterminator='\n')
    writer.writeheader()
    count = 0
    for record in rows():
        writer.writerow(record)
        count += 1
    if count != 13006:
        raise ValueError('unexpected reference ray count')
    files = {'reference.csv': table.getvalue()}
    for case in CONTROLS:
        content = json.dumps(control_project(case), sort_keys=True, indent=2, allow_nan=False)
        files[case + '.json'] = content + '\n'
    directory.mkdir()
    for name, text in files.items():
        with (directory / name).open('x', encoding='utf-8', newline='') as out:
            out.write(text)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, help='new directory for reference.csv and controls')
    args = parser.parse_args()
    try:
        freeze(args.directory)
    except (ArithmeticError, OSError, ValueError) as error:
        parser.error(str(error))
