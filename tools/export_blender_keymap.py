#!/usr/bin/env python3
"""Offline factual key binding index from pinned Blender release generator files.
Pass a directory containing blender-default-{version}.py from the official tags.
The generator is never shipped or run by SayHand at runtime.
"""
import ast
import hashlib
import json
import pathlib
import runpy
import sys
from collections import defaultdict

SOURCES = {
    '4.5': '1881db1460b9d0984aba81a0ec8398efe5ef5de6fb81681d212e1d334d56a819',
    '5.0': '9604ea732b4abf29735434292db36ea3fbf01b8d5b72bd17bf5637d5b0c8c223',
    '5.1': '3c22a6ef46b7881bcec51603e084668f12d47689b100b630f0fae6577556c363',
    '5.2': 'fd8aae31c1e90319e20ff07dc7ec63143d0fb99fe225eaccbcdcdc06091d8c5d',
    '5.3': 'a7869b499a23001f13879b7f782c0337d50d2fff02550ab2c06eead55db30785',
}

def compact(obj):
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(',', ':'))

def main(folder, output):
    rows = defaultdict(set)
    counts = {}
    for version, expected in SOURCES.items():
        path = folder / f'blender-default-{version}.py'
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != expected:
            raise ValueError(f'{path}: unexpected source hash')
        # These pinned upstream generators only import math.pi and take no bpy or I/O.
        imports = [ast.unparse(n) for n in ast.walk(ast.parse(data)) if isinstance(n, (ast.Import, ast.ImportFrom))]
        if imports != ['from math import pi']:
            raise ValueError(f'{path}: unexpected imports {imports}')
        module = runpy.run_path(str(path))
        keymaps = module['generate_keymaps'](module['Params'](
            select_mouse='LEFT', spacebar_action='PLAY', use_fallback_tool=True,
            use_fallback_tool_select_handled=False,
        ))
        count = 0
        for name, context, content in keymaps:
            for operator, event, properties in content['items']:
                # Normalized editor/region, event and operator identifiers are key binding facts.
                # Properties disambiguate bindings such as view_axis FRONT vs TOP and menus.
                row = (name, compact(context), compact(event), operator, compact(properties or {}))
                rows[row].add(version)
                count += 1
        counts[version] = (len(keymaps), count)
    header = '# versions\tkeymap\tcontext\tevent\toperator\tproperties\n'
    with output.open('w', encoding='utf-8', newline='\n') as f:
        f.write(header)
        for row, versions in sorted(rows.items()):
            f.write(','.join(v for v in SOURCES if v in versions) + '\t' + '\t'.join(row) + '\n')
    print('Generated', len(rows), 'distinct factual bindings;', counts)

if __name__ == '__main__':
    main(pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]))
