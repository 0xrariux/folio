import copy
import importlib.util
import json
from pathlib import Path
import tomllib
import unittest

spec = importlib.util.spec_from_file_location("build_app", Path(__file__).parents[1] / "build-app.py")
build_app = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build_app)


class RuneProvenance(unittest.TestCase):
    def setUp(self):
        self.pin = 'a' * 40
        self.repository = 'https://github.com/anomalyco/rune.git'
        source = {'git': self.repository, 'rev': self.pin}
        self.manifest = {'dependencies': {'rune': dict(source), 'rune-kit': dict(source)}}
        self.metadata = {'packages': [
            {'name': name, 'source': f'git+{self.repository}?rev={self.pin}#{self.pin}',
             'manifest_path': f'/checkout/rune/crates/{name}/Cargo.toml'}
            for name in sorted(build_app.RUNE_COMPONENTS)
        ]}

    def test_packaging_resolves_cargos_exact_checkout_without_a_sibling_repository(self):
        self.assertEqual(build_app.rune_checkout(self.metadata, self.manifest, self.pin), Path('/checkout/rune'))

    def test_required_components_exist_in_folios_locked_rune_revision(self):
        pin = json.loads((build_app.ROOT / 'folio-update.json').read_text())['rune_revision']
        packages = tomllib.loads((build_app.ROOT / 'Cargo.lock').read_text())['package']
        source = f'git+{self.repository}?rev={pin}#{pin}'
        locked = {p['name'] for p in packages if p.get('source') == source}
        self.assertLessEqual(build_app.RUNE_COMPONENTS, locked)

    def test_mixed_kit_revision_is_refused_even_if_metadata_claims_the_pin(self):
        self.manifest['dependencies']['rune-kit']['rev'] = 'b' * 40
        with self.assertRaisesRegex(ValueError, 'rune-kit differs'):
            build_app.rune_checkout(self.metadata, self.manifest, self.pin)

    def test_obsolete_rune_patches_are_refused_even_if_unused(self):
        for name in sorted(build_app.RETIRED_RUNE_PATCHES):
            with self.subTest(name=name):
                self.manifest['patch'] = {'crates-io': {name: self.manifest['dependencies']['rune']}}
                with self.assertRaisesRegex(ValueError, f'Obsolete Rune vendor patches: {name}'):
                    build_app.rune_checkout(self.metadata, self.manifest, self.pin)

    def test_missing_internal_components_are_refused(self):
        for name in (
            'rune-a11y', 'rune-runtime-a11y', 'rune-window', 'rune-gpu', 'procwatch',
            'rune-render-core', 'rune-render-fx', 'rune-runtime-paint', 'rune-wgsl-gpu',
            'rune-shell', 'rune-devtools',
        ):
            with self.subTest(name=name):
                metadata = {'packages': [p for p in self.metadata['packages'] if p['name'] != name]}
                with self.assertRaisesRegex(ValueError, f'Missing Rune components: {name}'):
                    build_app.rune_checkout(metadata, self.manifest, self.pin)

    def test_duplicate_components_are_refused(self):
        packages = self.metadata['packages']
        packages.append(next(p for p in packages if p['name'] == 'procwatch'))
        with self.assertRaisesRegex(ValueError, 'procwatch did not resolve'):
            build_app.rune_checkout(self.metadata, self.manifest, self.pin)

    def test_registry_path_and_other_resolved_revisions_are_refused(self):
        for source in [None, 'registry+https://example.org/index',
                       f'git+{self.repository}?rev={self.pin}#{"b" * 40}']:
            with self.subTest(source=source):
                metadata = copy.deepcopy(self.metadata)
                next(p for p in metadata['packages'] if p['name'] == 'rune')['source'] = source
                with self.assertRaisesRegex(ValueError, 'rune did not resolve'):
                    build_app.rune_checkout(metadata, self.manifest, self.pin)

    def test_short_pins_and_unpinned_dependency_forms_are_refused(self):
        with self.assertRaisesRegex(ValueError, 'full reviewed Git revision'):
            build_app.rune_checkout(self.metadata, self.manifest, self.pin[:8])
        self.manifest['dependencies']['rune'] = '0.0.1'
        with self.assertRaisesRegex(ValueError, 'rune differs'):
            build_app.rune_checkout(self.metadata, self.manifest, self.pin)

    def test_transitive_rune_crates_cannot_be_overridden_with_another_source(self):
        self.metadata['packages'].append({'name': 'rune-core', 'source': None,
                                          'manifest_path': '/override/rune-core/Cargo.toml'})
        with self.assertRaisesRegex(ValueError, 'rune-core did not resolve'):
            build_app.rune_checkout(self.metadata, self.manifest, self.pin)


if __name__ == '__main__':
    unittest.main()
