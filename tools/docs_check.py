#!/usr/bin/env python3
"""The README and CHANGES.md say what the workspace holds (Plenty Core 0.34.0, plan part 6).

  python3 tools/docs_check.py    fails, naming each difference, when:
    - README.md's crate table doesn't name every folder in crates/, or names one that isn't there;
    - README.md's app count isn't tools/family.py --count (the apps in crates/plenty-model/family.toml);
    - CHANGES.md's top section isn't the workspace version in Cargo.toml.
"""
import pathlib
import re
import subprocess
import sys
import tomllib

HERE = pathlib.Path(__file__).resolve().parent.parent


def main():
    wrong = []

    crates = sorted(p.name for p in (HERE / 'crates').iterdir() if (p / 'Cargo.toml').exists())
    readme = (HERE / 'README.md').read_text()
    table = sorted(set(re.findall(r'^\| `(plenty-[a-z0-9-]+)` \|', readme, re.M)))
    for name in crates:
        if name not in table:
            wrong.append(f'README.md: the crate table has no row for crates/{name}')
    for name in table:
        if name not in crates:
            wrong.append(f'README.md: the crate table names {name}, which isn\'t in crates/')

    count = subprocess.run([sys.executable, str(HERE / 'tools' / 'family.py'), '--count'],
                           capture_output=True, text=True, check=True).stdout.strip()
    said = re.search(r'(\d+) apps in the family list', readme)
    if not said:
        wrong.append('README.md: no "<N> apps in the family list" line (tools/family.py --count)')
    elif said.group(1) != count:
        wrong.append(f'README.md: says {said.group(1)} apps in the family list; family.toml has {count}')

    with open(HERE / 'Cargo.toml', 'rb') as f:
        version = tomllib.load(f)['workspace']['package']['version']
    changes = (HERE / 'CHANGES.md').read_text()
    top = re.search(r'^## (\S+)', changes, re.M)
    if not top:
        wrong.append('CHANGES.md: no release section')
    elif top.group(1) != version:
        wrong.append(f'CHANGES.md: the top section is {top.group(1)}; the workspace is {version}')

    if wrong:
        sys.exit('\n'.join(wrong))
    print(f'README.md names all {len(crates)} crates and {count} apps; CHANGES.md starts at {version}.')


if __name__ == '__main__':
    main()
