"""Build reproducible static font faces from the pinned variable-font originals."""
from pathlib import Path
import hashlib
import io
import json
import re
import fontTools
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont


def main():
    root = Path(__file__).resolve().parent
    source = json.loads((root / 'manifest.json').read_text())
    outputs = []
    prepared = []
    for entry in source['files']:
        if not entry['path'].endswith('.ttf'):
            continue
        original = root / entry['path']
        assert hashlib.sha256(original.read_bytes()).hexdigest() == entry['sha256'], original
        metadata = (original.parent / 'METADATA.pb').read_text()
        match = re.search(r'^name: "([^"]+)"', metadata, re.MULTILINE)
        assert match is not None, original
        family = match.group(1)
        for weight, label in [(400, 'Regular'), (500, 'Medium'), (600, 'SemiBold'), (700, 'Bold')]:
            variable = TTFont(original, recalcTimestamp=False)
            axes = {axis.axisTag: axis.defaultValue for axis in variable['fvar'].axes}
            axes['wght'] = weight
            font = instantiateVariableFont(variable, axes, inplace=False, updateFontNames=False)
            assert 'fvar' not in font, (original, axes)
            font.recalcTimestamp = False
            for record in list(font['name'].names):
                values = {1: family, 2: label, 4: family + ' ' + label,
                          6: family.replace(' ', '') + '-' + label, 16: family, 17: label}
                if record.nameID in values:
                    font['name'].setName(values[record.nameID], record.nameID, record.platformID, record.platEncID, record.langID)
            assert font['OS/2'].usWeightClass == weight
            destination = original.parent / 'static' / (family.replace(' ', '') + '-' + str(weight) + '.ttf')
            buffer = io.BytesIO()
            font.save(buffer, reorderTables=True)
            raw = buffer.getvalue()
            prepared.append((destination, raw))
            outputs.append({'path': str(destination.relative_to(root)), 'family': family,
                            'weight': weight, 'source': entry['path'], 'source_sha256': entry['sha256'],
                            'axes': axes, 'sha256': hashlib.sha256(raw).hexdigest(), 'bytes': len(raw)})
    for destination, raw in prepared:
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(raw)
    script_hash = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    manifest = {'fonttools_version': fontTools.__version__, 'generator': 'generate.py',
                'generator_sha256': script_hash, 'upstream_manifest_sha256': hashlib.sha256((root / 'manifest.json').read_bytes()).hexdigest(),
                'faces': outputs}
    (root / 'faces.json').write_text(json.dumps(manifest, indent=2) + '\n')
    print('Generated', len(outputs), 'static faces;', sum(face['bytes'] for face in outputs), 'bytes')


if __name__ == '__main__':
    main()
