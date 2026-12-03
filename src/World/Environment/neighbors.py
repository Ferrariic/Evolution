import numpy as np


def nearest_neighbor_index(environment, entity):
    """
        Index (into environment['environment_json']) of the entity closest to `entity`,
        excluding itself, plus the distance to it. Returns (None, None) if alone.

        Looks entities up by name rather than by position, so two entities standing
        on the same spot are never confused with each other (or with themselves).
    """
    locations = environment['all_entity_locations']
    names = environment['all_entity_names']
    if len(locations) < 2 or entity.name not in names:
        return None, None
    self_index = names.index(entity.name)
    deltas = np.asarray(locations, dtype=float) - np.asarray(entity.position, dtype=float)
    distances = np.hypot(deltas[:, 0], deltas[:, 1])
    distances[self_index] = np.inf
    index = int(distances.argmin())
    return index, float(distances[index])
