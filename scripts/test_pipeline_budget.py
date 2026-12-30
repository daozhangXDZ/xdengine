"""Regression checks for the offline examples in docs/pipeline.md."""
import json
from pathlib import Path
import subprocess
import sys
import unittest

SCRIPT = Path(__file__).with_name('pipeline-budget.py')


def run_budget(*args):
    return subprocess.run([sys.executable, str(SCRIPT), *args], capture_output=True, text=True)


class PipelineBudget(unittest.TestCase):
    def test_default(self):
        doc = json.loads(run_budget().stdout)
        self.assertEqual(doc['scope'], 'logical_estimate')
        self.assertEqual(doc['attachments']['standard']['bytes'], 116121600)
        self.assertEqual(doc['attachments']['illustration']['bytes'], 215654400)
        self.assertEqual(doc['attachments']['diffusion'], doc['attachments']['illustration'])
        self.assertLess(doc['attachments']['standard']['remaining_before_history_bytes'], 0)
        self.assertEqual(doc['proposed_lists']['clustered']['bytes'], 51701760)

    def test_partial_tile(self):
        doc = json.loads(run_budget('--width', '17', '--height', '1', '--capacity', '2',
                                    '--slices', '1').stdout)
        lists = doc['proposed_lists']
        self.assertEqual(lists['tiled']['cells'], 2)
        self.assertEqual(lists['tiled']['bytes'], 32)
        self.assertEqual(lists['tiled'], lists['clustered'])

    def test_reject_invalid(self):
        for args in [('--tile', '0'), ('--capacity', '-1'), ('--slices', '1.5')]:
            with self.subTest(args=args):
                self.assertNotEqual(run_budget(*args).returncode, 0)


if __name__ == '__main__':
    unittest.main()
