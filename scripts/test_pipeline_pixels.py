"""Guard the binary16 comparison used for linear light-grid readbacks."""
from pathlib import Path
import runpy
import unittest

compare = runpy.run_path(str(Path(__file__).with_name('check-pipeline.py')))['compare']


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

    def test_rejects_two_steps_non_half_and_larger_intervals(self):
        for x, y in [(3., 3. + 2 / 512), (3., 3.0018), (4., 4. + 1 / 256)]:
            with self.subTest(x=x, y=y), self.assertRaises(AssertionError):
                compare([x] + [0.] * 1023, [y] + [0.] * 1023, 'grid', light_grid=True)

    def test_mean_error_still_rejects_systematic_drift(self):
        with self.assertRaises(AssertionError):
            compare([3.], [3. + 1 / 512], 'grid', light_grid=True)


if __name__ == '__main__':
    unittest.main()
