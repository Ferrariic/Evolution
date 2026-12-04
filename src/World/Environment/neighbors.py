import numpy as np

# Positions and names in an environment are fixed for the whole year (actions replace
# entries in environment_json, never these lists), so build the arrays once per year
# instead of once per lookup. The cache holds the list objects themselves and checks
# identity, so a new year's environment always rebuilds it.
_cache = {'locations': None, 'names': None}


def _year_arrays(environment):
    locations = environment['all_entity_locations']
    names = environment['all_entity_names']
    if _cache['locations'] is not locations or _cache['names'] is not names:
        name_index = {}
        for i, name in enumerate(names):
            name_index.setdefault(name, i)  # first occurrence, like list.index
        _cache.update(
            locations=locations,
            names=names,
            array=np.asarray(locations, dtype=float),
            name_index=name_index,
            occupied={tuple(location) for location in locations},
            mates={True: np.asarray(environment['mate_female_positions'], dtype=float),   # for males
                   False: np.asarray(environment['mate_male_positions'], dtype=float)},   # for females
        )
    return _cache


def name_index(environment, name):
    """environment['all_entity_names'].index(name), in constant time."""
    index = _year_arrays(environment)['name_index'].get(name)
    if index is None:
        raise ValueError(f'{name!r} is not in list')
    return index


def is_occupied(environment, goal):
    """goal in environment['all_entity_locations'], in constant time."""
    return tuple(goal) in _year_arrays(environment)['occupied']


def location_array(environment):
    """environment['all_entity_locations'] as a float array, built once per year."""
    return _year_arrays(environment)['array']


def mate_array(environment, is_male):
    """Positions of possible mates for a male (females) or a female (males), as a float array."""
    return _year_arrays(environment)['mates'][is_male]


def nearest_neighbor_index(environment, entity):
    """
        Index (into environment['environment_json']) of the entity closest to `entity`,
        excluding itself, plus the distance to it. Returns (None, None) if alone.

        Looks entities up by name rather than by position, so two entities standing
        on the same spot are never confused with each other (or with themselves).
    """
    cache = _year_arrays(environment)
    self_index = cache['name_index'].get(entity.name)
    if len(cache['locations']) < 2 or self_index is None:
        return None, None
    deltas = cache['array'] - np.asarray(entity.position, dtype=float)
    distances = np.hypot(deltas[:, 0], deltas[:, 1])
    distances[self_index] = np.inf
    index = int(distances.argmin())
    return index, float(distances[index])
