"""Fingerprint the Python simulation year by year through the real World.run loop, for
comparison with the Rust port (see rust/README.md). The window is replaced by a recorder,
print() is captured, and np.tanh is swapped for the C library tanh (the Rust port uses that;
numpy's own tanh differs in the last digit).
argv: <src/World dir> <population> <years> <generations> <seed> <out.json>
      [world_half start_food collapse_pct genome_length] ["[generation,year]" to dump that year]
EVO_LOAD=1 continues from src/World/Data/data.json."""
import builtins, hashlib, json, math, struct, sys
import numpy as np

SRC = sys.argv[1]
POP, YEARS, GENS, SEED, OUT = int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5], sys.argv[6]
extra = [int(v) for v in sys.argv[7:11]] if len(sys.argv) > 7 else [256, 90, 33, 10]
sys.path.insert(0, SRC)

_np_tanh = np.tanh
np.tanh = lambda a: np.array([math.tanh(v) for v in np.asarray(a, dtype=float).ravel()], dtype=float).reshape(np.shape(a))

printed = []
real_print = builtins.print
builtins.print = lambda *a, **k: printed.append(' '.join(map(str, a)))

import World

ICONS = ['mate_interactions', 'healing_interactions', 'attack_interactions', 'up', 'dn', 'l', 'r', 'upr', 'upl',
         'dnr', 'dnl', 'random', 'forward', 'reverse', 'plant', 'halt', 'hunt', 'changing_values']

def fbits(x):
    return struct.pack('<d', float(x)).hex()

def tf(v):
    return 'T' if v else 'F'

def brain_text(b):
    if b is None:
        return 'None'
    return ';'.join(f'{c[0]},{c[1]},{c[2]},{c[3]},{fbits(c[4])}' for c in b)

years, stats = [], []

class Recorder:
    def __init__(self, world_size, speed='Normal'):
        pass
    def should_draw(self, year, last_year=False):
        return True
    def close(self):
        pass
    def draw_environment(self, environment, generation, year, actions=True):
        events = []
        for line in printed:
            (stats if (line.startswith('Survivors:') or not ' -' in line) else events).append(line)
        printed.clear()
        recs = environment['environment_json']
        text = [f'{generation} {year} {len(recs)}']
        for r in recs:
            text.append('|'.join([r['name'], r['genome'], str(r['position'][0]), str(r['position'][1]), str(r['velocity']),
                                  str(r['current_velocity']), str(r['direction']), tf(r['is_Alive']), tf(r['is_Male']),
                                  tf(r['will_Flee']), str(r['generation']), str(r['age']), str(r['size']), str(r['strength']),
                                  str(r['health']), str(r['children']), fbits(r['food']), tf(r['is_starving']), str(r['liked']),
                                  str(r['energy']), tf(r['can_mate']), str(r['cause_of_death']), brain_text(r['brain'])]))
        for key in ICONS:
            text.append(key + ':' + ';'.join(f'{p[0]},{p[1]}' for p in environment[key]))
        text.extend(events)
        digest = hashlib.sha256('\n'.join(text).encode()).hexdigest()[:16]
        years.append([generation, year, len(recs), digest])
        if DUMP is not None and [generation, year] == DUMP:
            open(OUT + '.dump.txt', 'w').write('\n'.join(text))
        return True

import os
LOAD = bool(os.environ.get('EVO_LOAD'))
DUMP = json.loads(sys.argv[11]) if len(sys.argv) > 11 else None
World.DrawImage = Recorder
crashed = None
try:
  World.run({'population': POP, 'years': YEARS, 'generations': GENS, 'genome_length': extra[3], 'world_half': extra[0],
           'start_food': extra[1], 'collapse_pct': extra[2], 'seed': SEED, 'actions': True, 'load_latest': LOAD, 'speed': 'Fast'})
except Exception as e:
  crashed = f'{type(e).__name__}: {e}'
stats.extend(printed)
json.dump({'years': years, 'stats': stats, 'crashed': crashed}, open(OUT, 'w'))
real_print(f'python: {len(years)} years, {len(stats)} stats/other lines' + (f', CRASHED: {crashed}' if crashed else ''))
