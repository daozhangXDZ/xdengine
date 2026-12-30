"""Exercise the document workflow in a scratch repository."""
import json
import shutil
import tempfile
import unittest
from pathlib import Path

import feature_docs as docs


class FeatureDocs(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.base = self.root/'docs/features'
        shutil.copytree(docs.ROOT/'docs/features/templates', self.base/'templates')
        (self.base/'README.md').write_text('<!-- features:start -->\n<!-- features:end -->\n')
        (self.root/'docs/engine-inventory.md').write_text('| M04 Test |\n')
        (self.root/'web/scenes').mkdir(parents=True)
        (self.root/'web/scenes/wax.json').write_text('{}')
        (self.root/'web/roadmap.json').write_text('{"tasks":[{"id":"surfaces"}]}')
        self.folder = self.create('test_sheet')
        self.catalog = {'features': []}

    def create(self, key):
        return docs.create(self.root, key, '薄片', 'M04', 'wax', 'surfaces')

    def check(self, write=False):
        return docs.sync(self.root, self.catalog, {'surfaces'}, {'M04'}, lambda s: s == 'wax', write)

    def test_create_without_overwriting_or_escaping(self):
        for bad in ('../escape', '', 'templates', 'Bad-ID'):
            with self.assertRaises(ValueError):
                self.create(bad)
        with self.assertRaises(FileExistsError):
            self.create('test_sheet')
        self.assertEqual(self.check(True), [])
        rows = json.loads((self.base/'index.json').read_text(encoding='utf8'))['features']
        self.assertEqual(rows[0]['status'], 'draft')
        self.assertNotIn('evidence', rows[0])
        self.assertEqual(self.check(), [])
        (self.base/'index.json').write_text('{}')
        self.assertIn('stale', str(self.check()))

    def test_missing_design_and_unmapped_requirements(self):
        design = self.folder/'design.md'
        text = design.read_text(encoding='utf8')
        design.write_text(text.replace('AC-2', 'AC-3'), encoding='utf8')
        self.assertIn('AC mismatch', str(self.check()))
        design.write_text(text.replace('AC-2', 'AC-1'), encoding='utf8')
        self.assertIn('unique', str(self.check()))
        design.unlink()
        self.assertIn('design.md', str(self.check()))

    def test_published_entries_require_complete_pairs(self):
        row = {'id': 'other', 'family': 'M04', 'scene': 'wax', 'disable': '/x=0'}
        self.catalog['features'].append(row)
        self.assertIn('missing feature documents', str(self.check()))
        row['id'] = 'test_sheet'
        self.assertIn('disagrees', str(self.check()))
        req = self.folder/'requirements.md'
        req.write_text(req.read_text(encoding='utf8').replace('`draft`', '`experiment`'), encoding='utf8')
        self.assertIn('unfilled', str(self.check()))


if __name__ == '__main__':
    unittest.main()
