"""I03 integration. Compare both saved lens exports with the independent construction."""
import csv
import json
from math import cos, fsum, radians, sin, sqrt, tan, tau
from pathlib import Path
import subprocess
import tempfile
import unittest

from achromat_reference import LINES, STOP_R, compare, intercept, reference_v1, surfaces, trace

ROOT = Path(__file__).resolve().parents[1]
MM, UM = 1e-3, 1e-6


def targets(rings, angles):
    """Stop coordinates in mm, followed by zero-weight diagnostic rays."""
    for i in range(rings):
        radius = STOP_R * sqrt((i + 0.5) / rings)
        for j in range(angles):
            phase = tau * j / angles
            yield 'area', radius*cos(phase), radius*sin(phase), 1 / (rings * angles)
    yield 'chief', 0, 0, 0
    for i in range(-10, 11):
        yield 'fan', 0, STOP_R * i / 10, 0


def export(project, dest):
    subprocess.run(['cargo', 'run', '--quiet', '--locked', '-p', 'meridian-cli', '--',
                    'analyze', project, '--out', dest],
                   cwd=ROOT, stdout=subprocess.DEVNULL, check=True)
    return json.loads((dest / 'summary.json').read_text(encoding='utf-8'))


class AchromatExports(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ref = reference_v1()

    def near(self, actual, expected, msg=None):
        # Absolute 1e-12 m for matched samples. See docs/achromat.md.
        self.assertAlmostEqual(float(actual), expected, delta=1e-12, msg=msg)

    def distortion(self, actual, expected):
        if expected is None:
            self.assertIsNone(actual)
        else:
            self.assertAlmostEqual(actual, expected, delta=1e-9)

    def check_metrics(self, result, ref, gap, bundle):
        self.assertEqual(result['transmitted'], len(bundle))
        current = result['current']
        self.near(current['gap_m'], gap * MM)
        self.near(current['rms_radius_m'], ref['rms_um'] * UM)
        x, y = current['centroid_m']
        self.near(x, 0)
        self.near(y, ref['centroid_y_mm'] * MM)
        self.near(result['ee50_m'], ref['r50_um'] * UM)
        self.near(result['ee80_m'], ref['r80_um'] * UM)
        self.near(result['tangential_gap_m'], ref['tangential_gap_mm'] * MM)
        self.near(result['sagittal_gap_m'], ref['sagittal_gap_mm'] * MM)
        self.distortion(result['distortion_percent'], ref['centroid_distortion_pct'])

        # The centroid of an off-axis spot moves as the detector moves.
        best = result['best']
        self.near(best['gap_m'], ref['best_gap_mm'] * MM)
        self.near(best['rms_radius_m'], ref['best_rms_um'] * UM)
        z = self.ref['sensor_z_mm'] - gap + ref['best_gap_mm']
        mean_y = fsum(w * intercept(ray, z)[1] for ray, w in bundle) / sum(w for _, w in bundle)
        x, y = best['centroid_m']
        self.near(x, 0)
        self.near(y, mean_y * MM)

    def check_rays(self, rows, field, line, lens, theta, chief_y):
        samples = []
        points = targets(self.ref['rings'], self.ref['azimuths'])
        for ray_id, (kind, x, y, weight) in enumerate(points):
            row = next(rows, None)
            label = f'field {field}, line {line}, ray {ray_id}'
            self.assertIsNotNone(row, label)
            self.assertNotIn(None, row, label)
            self.assertEqual((int(row['field']), int(row['line']), row['kind'], int(row['ray_id'])),
                             (field, line, kind, ray_id))
            self.assertEqual((row['status'], row['failed_surface']), ('transmitted', ''), label)
            self.assertEqual(float(row['weight']), weight, label)
            self.near(row['target_x_m'], x * MM, label)
            self.near(row['target_y_m'], y * MM, label)
            ray = trace(lens, x, y, theta)
            sx, sy = intercept(ray, self.ref['sensor_z_mm'])
            self.near(row['sensor_x_m'], sx * MM, label)
            self.near(row['sensor_y_m'], sy * MM, label)
            if kind == 'fan':
                self.near(row['fan_y_m'], (sy - chief_y) * MM, label)
            else:
                self.assertEqual(row['fan_y_m'], '', label)
            if kind == 'area':
                samples.append(ray)
        return samples

    def check_fields(self, actual, ref, rows, glasses):
        self.assertEqual(len(actual), len(ref['fields']))
        for i, (field, expected) in enumerate(zip(actual, ref['fields'])):
            self.assertEqual(field['angle_deg'], expected['angle_deg'])
            self.assertEqual(field['weight'], expected['weight'])
            self.near(field['valid_flux'], 1)
            self.assertEqual(field['unresolved_flux'], 0)
            theta = radians(expected['angle_deg'])
            self.near(field['ideal_y_m'], ref['lines']['d']['efl_mm'] * tan(theta) * MM)
            self.distortion(field['distortion_percent'], expected['distortion_pct'])
            self.assertEqual(len(field['lines']), len(LINES))
            combined = []
            for j, name in enumerate(LINES):
                line = field['lines'][j]
                data = expected['lines'][name]
                lens = surfaces(ref['radii_mm'], glasses[name])
                samples = self.check_rays(rows, i, j, lens, theta, data['chief_y_mm'])
                self.assertEqual(line['status_counts'], {'transmitted': len(samples)})
                self.assertEqual(line['chief_status'], 'transmitted')
                self.assertEqual(line['failures_by_surface'], {})
                x, y = line['chief_m']
                self.near(x, 0)
                self.near(y, data['chief_y_mm'] * MM)
                self.assertEqual(len(line['fan_y_m']), len(data['fan_um']))
                for departure, target in zip(line['fan_y_m'], data['fan_um']):
                    self.near(departure, target * UM)
                weighted = [(ray, self.ref['wavelength_weights'][name]) for ray in samples]
                self.check_metrics(line['metrics'], data, ref['detector_gap_mm'], weighted)
                combined.extend(weighted)
            self.check_metrics(field['combined'], expected['polychromatic'],
                               ref['detector_gap_mm'], combined)
        self.assertIsNone(next(rows, None))

    def check_export(self, project, ref, glasses):
        with tempfile.TemporaryDirectory() as temp:
            dest = Path(temp) / 'bundle'
            report = export(project, dest)
            saved = json.loads((dest / 'prescription.json').read_text(encoding='utf-8'))
            self.assertEqual(saved, json.loads(project.read_text(encoding='utf-8')))
            self.assertEqual([s['shape']['radius'] for s in saved['surfaces'][1:]], ref['radii_mm'])
            self.assertEqual(report['format'], 'meridian-imaging-1')
            self.assertEqual((report['backend'], report['precision']), ('cpu', 'f64'))
            self.assertEqual(report['sampling'], saved['analysis'])
            self.assertEqual(report['reference_line'], 1)
            self.assertEqual(report['temperature_k'], 293)
            self.assertEqual(report['air_index'], 1)
            self.near(report['valid_flux'], 1)
            self.assertEqual(report['unresolved_flux'], 0)
            self.near(report['sensor_z_m'], self.ref['sensor_z_mm'] * MM)
            self.near(report['detector_gap_m'], ref['detector_gap_mm'] * MM)
            self.near(report['axial_color_m'], ref['axial_f_minus_c_mm'] * MM)
            self.near(report['rms_radius_m'], ref['weighted_field_rms_um'] * UM)
            self.assertEqual(len(report['wavelengths_m']), len(LINES))
            self.assertEqual(len(report['first_order']), len(LINES))
            for i, (name, wavelength) in enumerate(LINES.items()):
                line = report['wavelengths_m'][i]
                self.assertAlmostEqual(line['value'], float(wavelength) * UM, delta=1e-21)
                self.assertEqual(line['weight'], self.ref['wavelength_weights'][name])
                focal = report['first_order'][i]['focal']
                self.near(focal['efl_m'], ref['lines'][name]['efl_mm'] * MM)
                self.near(focal['bfl_m'], ref['lines'][name]['bfl_mm'] * MM)
            with (dest / 'rays.csv').open(newline='', encoding='utf-8') as file:
                self.check_fields(report['fields'], ref, csv.DictReader(file), glasses)

    def test_crown_singlet(self):
        self.check_export(ROOT / 'examples/crown.json', self.ref['singlet'], self.ref['indices_bk7_f2'])

    def test_cemented_achromat(self):
        self.check_export(ROOT / 'examples/achromat.json', self.ref['achromat'], self.ref['indices_bk7_f2'])

    def test_disposable_glass_trials(self):
        # I17. Reuse the two complete source pins. Keep the original radii,
        # detector position and sampling when changing only one medium.
        examples = ROOT / 'examples'
        original = json.loads((examples / 'achromat.json').read_text(encoding='utf-8'))
        pins = {s['medium']['name']: s['medium'] for s in original['surfaces']
                if s['medium']['kind'] == 'glass'}
        for file, design, surface, glass, index in (
            ('crown.json', 'singlet', 'front', 'N-F2', 1),
            ('achromat.json', 'achromat', 'cement', 'N-BK7', 0),
        ):
            with self.subTest(example=file), tempfile.TemporaryDirectory() as temp:
                trial = json.loads((examples / file).read_text(encoding='utf-8'))
                row = next(s for s in trial['surfaces'] if s['id'] == surface)
                self.assertNotEqual(row['medium']['name'], glass)
                row['medium'] = pins[glass]
                project = Path(temp) / file
                project.write_text(json.dumps(trial), encoding='utf-8')
                # The singlet uses only the first index. For the doublet,
                # equal indices give the retained cement surface zero power.
                glasses = {k: (pair[index],)*2 for k, pair in self.ref['indices_bk7_f2'].items()}
                ref = compare(self.ref[design]['radii_mm'], glasses, self.ref['rings'], self.ref['azimuths'])
                self.check_export(project, ref, glasses)

    def loss_case(self, first_shape, angle):
        # Two interfaces in air, 10 mm apart. Aim at an internal stop.
        project = json.loads((ROOT / 'examples/crown.json').read_text(encoding='utf-8'))
        project['object']['beam_diameter'] = 16
        project['analysis'].update(rings=4, azimuths=4)
        project['wavelengths'] = [project['wavelengths'][1]]
        project['imaging'] = {'reference_line': 0, 'fields': [{'angle_deg': angle, 'weight': 1}]}
        project['stop'] = 'internal'
        project['surfaces'] = [
            dict(id='front', shape=first_shape, semi_diameter=4, gap=10,
                 medium={'kind': 'constant', 'index': 1}),
            dict(id='internal', shape={'kind': 'plane'}, semi_diameter=8, gap=10,
                 medium={'kind': 'constant', 'index': 1}),
        ]
        with tempfile.TemporaryDirectory() as temp:
            source, dest = Path(temp) / 'stop.json', Path(temp) / 'out'
            source.write_text(json.dumps(project), encoding='utf-8')
            summary = export(source, dest)
            with (dest / 'rays.csv').open(newline='', encoding='utf-8') as file:
                rows = list(csv.DictReader(file))
        self.assertEqual(len(rows), 16 + 1 + 21)
        for row in rows:
            if row['status'] != 'transmitted':
                self.assertEqual(row['failed_surface'], 'front')
                self.assertEqual((row['sensor_x_m'], row['sensor_y_m'], row['fan_y_m']),
                                 ('', '', ''))
        self.assertIsNone(summary['rms_radius_m'])
        return summary, rows

    def test_no_flux_or_chief_for_a_blocked_field(self):
        # 10 tan(60°) > 4 + 8, hence no stop point is visible through the front.
        summary, rows = self.loss_case({'kind': 'plane'}, 60)
        self.assertEqual((summary['valid_flux'], summary['unresolved_flux']), (0, 0))
        self.assertTrue(all(r['status'] == 'clipped' for r in rows))
        field = summary['fields'][0]
        self.assertIsNone(field['combined']['current'])
        line = field['lines'][0]
        self.assertIsNone(line['chief_m'])
        self.assertEqual(line['fan_y_m'], [None] * 21)
        self.assertEqual(line['status_counts'], {'clipped': 16})

    def test_unresolved_launches_are_distinct_from_clips(self):
        # Squared radii 8, 24, 40, 56 mm². At 24 the mathematical hit
        # clips. At 40 and 56 the ray misses the entire extended sphere.
        summary, rows = self.loss_case({'kind': 'sphere', 'radius': 5}, 0)
        self.assertEqual((summary['valid_flux'], summary['unresolved_flux']), (0.25, 0.5))
        field = summary['fields'][0]
        self.assertIsNone(field['combined'])
        line = field['lines'][0]
        self.assertIsNone(line['metrics'])
        self.assertEqual(line['status_counts'],
                         {'transmitted': 4, 'clipped': 4, 'aim_trace_miss': 8})
        self.assertEqual(line['failures_by_surface'], {'front': {'clipped': 4, 'aim_trace_miss': 8}})
        for row in rows:
            x, y = float(row['target_x_m']), float(row['target_y_m'])
            radius = sqrt(x*x + y*y)
            if radius > 5 * MM:
                self.assertEqual(row['status'], 'aim_trace_miss')
            elif radius > 4 * MM:
                self.assertEqual(row['status'], 'clipped')
            else:
                self.assertEqual(row['status'], 'transmitted')
                self.near(row['sensor_x_m'], x)
                self.near(row['sensor_y_m'], y)
                if row['kind'] == 'fan':
                    self.near(row['fan_y_m'], y)
