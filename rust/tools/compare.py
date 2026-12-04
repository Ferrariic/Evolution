"""Compare two fingerprint files (Python vs Rust). argv: <python.json> <rust.json>"""
import json, sys
p, r = json.load(open(sys.argv[1])), json.load(open(sys.argv[2]))
first = next((i for i, (a, b) in enumerate(zip(p['years'], r['years'])) if a != b), None)
if first is None and len(p['years']) != len(r['years']):
    first = min(len(p['years']), len(r['years']))
same = first is None and p['stats'] == r['stats']
print(f"{'IDENTICAL' if same else 'DIFFERS'}: {len(p['years'])} python years vs {len(r['years'])} rust years" +
      ('' if first is None else f"; first difference at year index {first}: py {p['years'][first] if first < len(p['years']) else None} rs {r['years'][first] if first < len(r['years']) else None}") +
      ('' if p['stats'] == r['stats'] else '; stats lines differ'))
if p['stats'] != r['stats']:
    for a, b in zip(p['stats'], r['stats']):
        if a != b: print('  py:', repr(a)); print('  rs:', repr(b)); break
