"""Start settings shared across the simulation.

World.py sets these from the start menu before each run. Everything that
places a new creature or feeds a newborn reads them from here.
"""
import random

WORLD_HALF = 256  # the world spans -WORLD_HALF..WORLD_HALF on both axes
START_FOOD = 90   # food at birth is START_FOOD +/- 10


def spawn_position():
    return [random.randint(-WORLD_HALF, WORLD_HALF), random.randint(-WORLD_HALF, WORLD_HALF)]


def birth_food():
    return random.randint(max(1, START_FOOD - 10), START_FOOD + 10)
