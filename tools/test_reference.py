"""Independent M1 end-to-end checks. See docs/validation.md for derivations."""
import csv
import json
from math import asin, cos, fsum, sin, sqrt, tan, tau
from pathlib import Path
import subprocess
import tempfile
from typing import NamedTuple, Optional
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Interface(NamedTuple):
    # Millimetres, with positive radius toward +z. None denotes a plane.
    radius: Optional[float]
    vertex: float
    index: float
    clear: float = 10

    def last_z(self):
        if self.radius is None or self.radius < 0:
            return self.vertex
        return self.vertex + self.radius - sqrt(self.radius**2 - self.clear**2)


SINGLET = (Interface(50, 0, 1.5), Interface(-50, 5, 1))
MENISCUS = (Interface(25, 0, 1.6), Interface(60, 5, 1))
DIVERGING = (Interface(-50, 0, 1.5, 6), Interface(50, 5, 1, 6))
THICK = (Interface(20, 0, 2), Interface(12, 38, 1))
PLATE = (Interface(None, 0, 1.5), Interface(None, 5, 1))
STEEP = (Interface(None, 0, 1.5, 4.6), Interface(-6, 4, 1, 5))


def through(lens, y):
    """Trace one meridian using signed angles and the distance to each center."""
    z, u, n = -1, 0, 1
    path = []
    for radius, vertex, index, clear in lens:
        if radius is None:
            normal = 0
            y += (vertex - z) * tan(u)
            z = vertex
        else:
            distance = y * cos(u) + (vertex + radius - z) * sin(u)
            normal = u - asin(distance / radius)
            y = -radius * sin(normal)
            z = vertex + 2 * radius * sin(normal / 2)**2
        sine = n / index * sin(u - normal)
        if abs(y) > clear:
            return 'clipped', path + [(y, z, None)]
        if abs(sine) > 1:
            return 'total_internal_reflection', path + [(y, z, None)]
        u = normal + asin(sine)
        n = index
        path.append((y, z, u))
    return 'transmitted', path


def image_height(hit, detector_z):
    y, z, u = hit
    return y + (detector_z - z) * tan(u)


def spot(exits, detector_z):
    """Centroid lies on axis by symmetry. Each surviving annulus has equal area."""
    def variance(z):
        return fsum(image_height(hit, z)**2 for hit in exits) / len(exits)

    # Parabolic interpolation from three independent detector projections.
    step = 5  # mm
    low, mid, high = (variance(detector_z + i * step) for i in (-1, 0, 1))
    if low == mid == high:
        return sqrt(mid), None, None
    optimum = detector_z + step * (low - high) / (2 * (low + high - 2 * mid))
    return sqrt(mid), optimum, sqrt(variance(optimum))


def sample(lens, rings):
    for i in range(rings):
        h = 5 * sqrt((i + 0.5) / rings)
        status, path = through(lens, h)
        yield h, status, path


def prescription(lens, gap, rings, angles):
    design = json.loads((ROOT / 'examples/singlet.json').read_text(encoding='utf-8'))
    if lens == SINGLET:
        return design
    # Change both the source length unit and surface IDs for generated cases.
    design['units']['length'] = 'um'
    design['object'].update(beam_diameter=10000, launch_z=-1000)
    design['analysis'].update(rings=rings, azimuths=angles)
    design['stop'] = 'entry'
    if lens == MENISCUS:
        design['units']['wavelength'] = 'um'
        design['wavelengths'] = [{'value': 0.4861327, 'weight': 0.25},
                                 {'value': 0.6562725, 'weight': 0.75}]
    for row, surface, space, name in zip(design['surfaces'], lens, (lens[-1].vertex, gap),
                                         ('entry', 'exit')):
        row['id'] = name
        row['shape'] = ({'kind': 'plane'} if surface.radius is None else
                        {'kind': 'sphere', 'radius': 1000 * surface.radius})
        row['gap'] = 1000 * space
        row['semi_diameter'] = 1000 * surface.clear
        row['medium']['index'] = surface.index
    return design


def analyze(design):
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / 'lens.json'
        source.write_text(json.dumps(design), encoding='utf-8')
        dest = Path(tmp) / 'bundle'
        subprocess.run(
            ['cargo', 'run', '--quiet', '--locked', '-p', 'meridian-cli', '--',
             'analyze', source, '--out', dest],
            cwd=ROOT, check=True, stdout=subprocess.DEVNULL,
        )

        def rows(name):
            with (dest / name).open(newline='', encoding='utf-8') as f:
                return list(csv.DictReader(f))

        def load(name):
            return json.loads((dest / name).read_text(encoding='utf-8'))

        focused = load('refocused.json') if (dest / 'refocused.json').exists() else None
        return (load('prescription.json'), load('summary.json'), rows('rays.csv'),
                rows('paths.csv'), focused)


class ReferenceTests(unittest.TestCase):
    def test_singlet_convergence(self):
        # The dense reference is separate from the 128-annulus export check.
        detector = 5 + 2900 / 59
        for h, expected in [(1, -0.000614895209878), (2.5, -0.009664194391115),
                            (5, -0.078974677781458)]:
            _, path = through(SINGLET, h)
            self.assertAlmostEqual(image_height(path[-1], detector), expected, delta=1e-9)

        def focus(rings):
            return spot([path[-1] for _, _, path in sample(SINGLET, rings)], detector)

        dense = focus(8192)
        finer = focus(16384)
        for a, b in zip(dense, finer):
            self.assertAlmostEqual(a, b, delta=1e-8)  # mm
        for a, ref, tolerance in zip(focus(128), finer, (2e-6, 2e-5, 2e-6)):
            self.assertAlmostEqual(a, ref, delta=tolerance)

    def test_one_transmitted_radius_does_not_measure_full_aperture_focus(self):
        # U150. The two continuum limits come from the independent
        # impact-parameter integral in docs/spot.md. Distances in mm.
        for clear, rings, gap, limit_um in [
            (10, 1, 48.759503063471434, 16.13937839953748),
            (2.5, 4, 49.05478076353024, 1.97326941990524),
        ]:
            lens = (SINGLET[0]._replace(clear=clear), SINGLET[1])
            design = json.loads((ROOT / 'examples/singlet.json').read_text(encoding='utf-8'))
            design['analysis'].update(rings=rings, azimuths=16)
            design['surfaces'][0]['semi_diameter'] = clear
            _, summary, _, _, focused = analyze(design)
            coarse = summary['spot']
            self.assertEqual(coarse['transmitted_rings'], 1)
            self.assertEqual(coarse['transmitted'], 16)
            self.close(coarse['valid_flux'], (min(5, clear) / 5)**2)
            self.assertIn('Increase the ring count', coarse['sampling_warning'])
            self.assertLess(coarse['best']['rms_radius_m'], 1e-14)
            self.assertAlmostEqual(focused['surfaces'][-1]['gap'], gap, delta=1e-10)

            # Change only the radial grid after moving the detector.
            # Compare every refined trace at that same coarse focus.
            last_error = float('inf')
            for k in (8, 32, 128):
                n = rings * k
                focused['analysis']['rings'] = n
                _, run, _, _, _ = analyze(focused)
                result = run['spot']
                self.assertIsNone(result['sampling_warning'])
                self.assertEqual(result['transmitted_rings'], k)
                exits = [path[-1] for _, s, path in sample(lens, n) if s == 'transmitted']
                radius, _, _ = spot(exits, 5 + gap)
                self.close(result['current']['rms_radius_m'], radius / 1000)
                error = abs(1000 * radius - limit_um)
                self.assertLess(error, last_error / 14)
                last_error = error
            self.assertLess(last_error, 0.001)
            exits = [path[-1] for _, s, path in sample(lens, 32768) if s == 'transmitted']
            self.assertAlmostEqual(1000 * spot(exits, 5 + gap)[0], limit_um, delta=1e-7)

    def close(self, actual, expected):
        self.assertAlmostEqual(float(actual), expected, delta=1e-12)

    def check_first_order(self, result, matrix):
        # Entries in SI units, derived from two paraxial basis rays.
        self.close(result['image_index'], 1)
        self.assertEqual(len(result['matrix']), 2)
        a, b, c, d = matrix
        self.assertEqual(result['afocal'], c == 0)
        for row, expected in zip(result['matrix'], ((a, b), (c, d))):
            self.assertEqual(len(row), 2)
            for got, target in zip(row, expected):
                self.close(got, target)
        focal = result['focal']
        if c == 0:
            self.assertIsNone(focal)
        else:
            self.close(focal['efl_m'], -1 / c)
            self.close(focal['bfl_m'], -a / c)
            self.close(focal['front_principal_m'], (d - 1) / c)
            self.close(focal['rear_principal_m'], (1 - a) / c)
            self.close(focal['f_number'], 100 / abs(c))  # 0.010 m beam

    def check_hit(self, row, hit, cx, cy, prefix=''):
        y, z, u = hit
        self.close(row[prefix + 'x_m'], y * cx / 1000)
        self.close(row[prefix + 'y_m'], y * cy / 1000)
        self.close(row[prefix + 'z_m'], z / 1000)
        if u is None:
            self.assertEqual((row['dx'], row['dy'], row['dz']), ('', '', ''))
        else:
            self.close(row['dx'], sin(u) * cx)
            self.close(row['dy'], sin(u) * cy)
            self.close(row['dz'], cos(u))

    def check_paths(self, lens, rings, angles, detector, rays, paths, ids):
        self.assertEqual(len(rays), rings * angles)
        paths = iter(paths)
        counts = {}
        failures = {}
        exits = []
        for i, (height, status, path) in enumerate(sample(lens, rings)):
            counts[status] = counts.get(status, 0) + angles
            if status == 'transmitted':
                exits.append(path[-1])
            else:
                by_cause = failures.setdefault(ids[len(path) - 1], {})
                by_cause[status] = by_cause.get(status, 0) + angles
            for j in range(angles):
                ray_id = i * angles + j
                row = rays[ray_id]
                self.assertNotIn(None, row)
                cx, cy = cos(tau * j / angles), sin(tau * j / angles)
                self.assertEqual(int(row['ray_id']), ray_id)
                self.assertEqual(row['status'], status)
                self.close(row['weight'], 1 / len(rays))
                self.close(row['launch_x_m'], height * cx / 1000)
                self.close(row['launch_y_m'], height * cy / 1000)
                self.close(row['launch_z_m'], -0.001)
                for surface, hit in zip(ids, path):
                    point = next(paths, None)
                    self.assertIsNotNone(point, f'missing {surface} hit for ray {ray_id}')
                    self.assertNotIn(None, point)
                    self.assertEqual(int(point['ray_id']), ray_id)
                    self.assertEqual(point['surface_id'], surface)
                    self.check_hit(point, hit, cx, cy)
                if status == 'transmitted':
                    self.assertEqual(row['failed_surface'], '')
                    self.check_hit(row, path[-1], cx, cy, 'exit_')
                    radius = image_height(path[-1], detector)
                    self.close(row['sensor_x_m'], radius * cx / 1000)
                    self.close(row['sensor_y_m'], radius * cy / 1000)
                else:
                    self.assertEqual(row['failed_surface'], ids[len(path) - 1])
                    for field in ('exit_x_m', 'exit_y_m', 'exit_z_m', 'dx', 'dy', 'dz',
                                  'sensor_x_m', 'sensor_y_m'):
                        self.assertEqual(row[field], '')
        self.assertIsNone(next(paths, None))
        return counts, failures, exits

    def check_spot(self, metric, gap, radius):
        self.assertIsNotNone(metric)
        self.close(metric['gap_m'], gap / 1000)
        self.close(metric['rms_radius_m'], radius / 1000)
        x, y = metric['centroid_m']
        self.close(x, 0)
        self.close(y, 0)

    def check_bundle(self, lens, gap, rings, angles, matrix):
        design = prescription(lens, gap, rings, angles)
        saved, summary, rays, paths, focused = analyze(design)
        self.assertEqual(saved, design)
        self.check_first_order(summary['first_order'], matrix)
        rear = lens[-1].vertex
        detector = rear + gap
        self.assertEqual((summary['backend'], summary['precision']), ('cpu', 'f64'))
        self.assertEqual(summary['sampling'], design['analysis'])
        self.assertEqual(summary['stop'], design['stop'])
        self.assertEqual(summary['sensor'], design['sensor']['id'])
        self.close(summary['rear_vertex_z_m'], rear / 1000)
        self.close(summary['detector_gap_m'], gap / 1000)
        self.close(summary['beam_diameter_m'], 0.010)
        lines = summary['wavelengths_m']
        self.assertEqual(len(lines), len(design['wavelengths']))
        scale = {'nm': 1e-9, 'um': 1e-6}[design['units']['wavelength']]
        for actual, expected in zip(lines, design['wavelengths']):
            self.assertAlmostEqual(actual['value'], expected['value'] * scale, delta=1e-21)
            self.assertEqual(actual['weight'], expected['weight'])
        ids = [s['id'] for s in design['surfaces']]
        counts, failures, exits = self.check_paths(lens, rings, angles, detector, rays, paths, ids)
        self.assertEqual({k: v for k, v in summary['status_counts'].items() if v}, counts)
        self.assertEqual(summary['failures_by_surface'], failures)
        report = summary['spot']
        self.assertEqual(report['transmitted'], len(exits) * angles)
        self.assertEqual(report['transmitted_rings'], len(exits))
        self.close(report['total_flux'], 1)
        self.close(report['valid_flux'], len(exits) / rings)
        if not exits:
            self.assertIsNone(report['current'])
            self.assertIsNone(report['best'])
            self.assertIsNone(focused)
            return
        rms, optimum, minimum = spot(exits, detector)
        self.check_spot(report['current'], gap, rms)
        if optimum is None or optimum <= max(s.last_z() for s in lens):
            self.assertIsNone(focused)
            self.assertIsNone(report['best'])
        else:
            self.check_spot(report['best'], optimum - rear, minimum)
            self.assertIsNotNone(focused)
            self.assertEqual(focused['units'], design['units'])
            scale = {'mm': 1e-3, 'um': 1e-6}[focused['units']['length']]
            self.close(focused['surfaces'][-1]['gap'] * scale, (optimum - rear) / 1000)

    def test_singlet(self):
        self.check_bundle(SINGLET, 2900 / 59, 128, 16, (29 / 30, 1 / 300, -59 / 3, 29 / 30))

    def test_meniscus(self):
        self.check_bundle(MENISCUS, 65, 32, 7, (37 / 40, 1 / 320, -59 / 4, 33 / 32))

    def test_diverging_lens(self):
        self.check_bundle(DIVERGING, 20, 16, 5, (31 / 30, 1 / 300, 61 / 3, 31 / 30))

    def test_minimum_inside_unsampled_glass(self):
        self.check_bundle(THICK, 12, 16, 4, (1 / 20, 19 / 1000, -275 / 6, 31 / 12))

    def test_afocal_plate(self):
        self.check_bundle(PLATE, 12, 8, 4, (1, 1 / 300, 0, 1))

    def test_clipping_and_total_internal_reflection(self):
        self.check_bundle(STEEP, 12, 50, 8, (1, 1 / 375, -250 / 3, 7 / 9))

    def test_complete_clipping(self):
        blocked = (PLATE[0]._replace(clear=0.1), PLATE[1])
        self.check_bundle(blocked, 12, 8, 4, (1, 1 / 300, 0, 1))
