#!/usr/bin/env python3
"""Everything made from Plenty Core's one family list, crates/plenty-model/family.toml (Plenty Core 0.34.0, plan 1.4).

  tools/family.py            writes the shell manifest's <queries> block (between its markers) and tools/family.json
  tools/family.py --check    fails if either differs from family.toml (a hand edit, or family.toml changed alone)
  tools/family.py --queries  prints the <queries> block
  tools/family.py --count    prints how many apps the family has (for the README at a release)

family.json is for the screens walk and the Household check: every app with its package, short name, slug, whether it
syncs and answers the family door, its key and its collections, in family.toml's order.
"""
import json
import pathlib
import sys
import tomllib

HERE = pathlib.Path(__file__).resolve().parent.parent
TOML = HERE / 'crates' / 'plenty-model' / 'family.toml'
MANIFEST = HERE / 'crates' / 'plenty-shell' / 'android' / 'src' / 'main' / 'AndroidManifest.xml'
JSON = HERE / 'tools' / 'family.json'
START = '        <!-- family.toml\'s apps: written by tools/family.py, never by hand -->\n'
END = '        <!-- end of family.toml\'s apps -->\n'


def apps():
    with open(TOML, 'rb') as f:
        listed = tomllib.load(f)['app']
    out = []
    for a in listed:
        out.append({
            'package': a['package'],
            'short': a['short'],
            'slug': a['slug'],
            'syncs': bool(a.get('syncs', False)),
            'door': bool(a.get('door', False)),
            'key': a.get('key', 'plenty'),
            'collections': list(a.get('collections', [])),
        })
    return out


def queries(family):
    lines = [START]
    for a in family:
        for p in (a['package'], a['package'] + '.debug'):
            lines.append(f'        <package android:name="{p}" />\n')
    lines.append(END)
    return ''.join(lines)


def manifest_with(block):
    text = MANIFEST.read_text()
    if text.count(START) != 1 or text.count(END) != 1:
        sys.exit(f'{MANIFEST}: the family markers must be there once each')
    before, rest = text.split(START)
    _, after = rest.split(END)
    return before + block + after


def family_json(family):
    return json.dumps({'source': 'crates/plenty-model/family.toml', 'apps': family}, indent=2, ensure_ascii=False) + '\n'


def main():
    family = apps()
    args = sys.argv[1:]
    if args == ['--queries']:
        sys.stdout.write(queries(family))
    elif args == ['--count']:
        print(len(family))
    elif args == ['--check']:
        wrong = []
        if MANIFEST.read_text() != manifest_with(queries(family)):
            wrong.append(str(MANIFEST.relative_to(HERE)))
        if not JSON.exists() or JSON.read_text() != family_json(family):
            wrong.append(str(JSON.relative_to(HERE)))
        if wrong:
            sys.exit('Not as family.toml says (run tools/family.py and commit): ' + ', '.join(wrong))
        print(f'The manifest and family.json agree with family.toml ({len(family)} apps).')
    elif not args:
        MANIFEST.write_text(manifest_with(queries(family)))
        JSON.write_text(family_json(family))
        print(f'Wrote the manifest\'s <queries> block and tools/family.json ({len(family)} apps).')
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()
