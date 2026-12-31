"""Guard the binary16 comparison used for linear light-grid readbacks."""
from pathlib import Path
import runpy
import unittest

tools = runpy.run_path(str(Path(__file__).with_name('check-pipeline.py')))
compare, compare_scene = tools['compare'], tools['compare_scene']


class LightGridPrecision(unittest.TestCase):
    def test_observed_hdr_pair_is_reported_only_for_light_grids(self):
        a = [3.037109375] + [0.] * 1023
        b = [3.0390625] + [0.] * 1023
        for left, right in [(a, b), (b, a)]:
            report = compare(left, right, 'grid', light_grid=True)
            self.assertEqual(report['max_abs'], 1 / 512)
            self.assertEqual(report['adjacent_hdr_channels'], 1)
            with self.assertRaises(AssertionError):
                compare(left, right, 'graph')

    def test_clustered_draw_replay_preserves_strict_diagnostics(self):
        a = [2.216796875] + [0.] * 1023
        b = [2.21875] + [0.] * 1023
        data = {'lighting': {'local': [{}]}, 'render': {'pipeline': {'lights': 'clustered'}}}
        report = compare_scene(a, b, 'submission', data, 'beauty')
        self.assertEqual(report['adjacent_hdr_channels'], 1)
        for channel in ('depth_meters', 'object_id', 'normal', 'direct', 'albedo', 'ibl_specular'):
            with self.subTest(channel=channel), self.assertRaises(AssertionError):
                compare_scene(a, b, 'submission', data, channel)
        data['render']['pipeline']['lights'] = 'all'
        with self.assertRaises(AssertionError):
            compare_scene(a, b, 'submission', data, 'beauty')
        data['render']['pipeline']['lights'] = 'clustered'
        data['lighting']['local'] = []
        with self.assertRaises(AssertionError):
            compare_scene(a, b, 'submission', data, 'beauty')

    def test_rejects_two_steps_non_half_and_larger_intervals(self):
        for x, y in [(3., 3. + 2 / 512), (3., 3.0018), (4., 4. + 1 / 256)]:
            with self.subTest(x=x, y=y), self.assertRaises(AssertionError):
                compare([x] + [0.] * 1023, [y] + [0.] * 1023, 'grid', light_grid=True)

    def test_mean_error_still_rejects_systematic_drift(self):
        with self.assertRaises(AssertionError):
            compare([3.], [3. + 1 / 512], 'grid', light_grid=True)


if __name__ == '__main__':
    unittest.main()
