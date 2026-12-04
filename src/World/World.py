import os
import random
import sys
import json

import config
import menu
from Entity.entity import Entity
from Environment.environment import Environment
from Environment.rebuild_generation import Generation
from Image.draw_screen import DrawImage
from Environment.filter import Filter

DATA_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'Data')
DATA_PATH = os.path.join(DATA_DIR, 'data.json')
SETTINGS_PATH = os.path.join(DATA_DIR, 'settings.json')


def run(settings):
    '''Runs the simulation until the generations finish, the population dies out, or the user leaves the window.'''
    config.WORLD_HALF = settings['world_half']
    config.START_FOOD = settings['start_food']
    if settings['seed']:
        random.seed(settings['seed'])

    world_size = [[-config.WORLD_HALF, config.WORLD_HALF], [-config.WORLD_HALF, config.WORLD_HALF]]
    starting_population = settings['population']
    lower_bound_threshold = int(starting_population * settings['collapse_pct'] / 100)

    draw = DrawImage(world_size=world_size, speed=settings['speed'])

    if settings['load_latest'] and os.path.exists(DATA_PATH): # Loads the latest savefile
        with open(DATA_PATH) as f:
            environment = json.load(f)
        entities = Entity.update_entity_values(environment=environment, world_size=world_size)
    else: # Otherwise, builds new entity object list
        entities = [Entity(genome_length=settings['genome_length']) for entity in range(starting_population)]

    for generation in range(settings['generations']):
        for year in range(settings['years']):

            '''Exports current environment variables'''
            environment = Environment(environment_json=[entity.export_entity_values() for entity in entities]).export_environment_variables()
            '''Entities perform actions and update environment'''
            [entity.next(environment) for entity in entities] # entities do actions
            '''Draw environment to screen (Turbo skips most years); stop if the user pressed Esc or closed the window'''
            if draw.should_draw(year, last_year=(year == settings['years'] - 1)):
                if not draw.draw_environment(environment=environment, generation=generation, year=year, actions=settings['actions']):
                    draw.close()
                    return
            '''Check to see if failsafe needs to be triggered, lower population bound hit.'''
            if len(environment['environment_json']) <= lower_bound_threshold:
                break
            '''Update entities based upon the environment'''
            entities = Entity.update_entity_values(environment=environment, world_size=world_size) # update environment entities

        '''Optional filter'''
        #entities = Filter(entities=entities).filter_population()
        '''Generation statistics'''
        Generation(entities=entities, population_limit=starting_population).statistics()
        '''Rebuilding the population after each generation based upon the survivors.'''
        entities = Generation(entities=entities, population_limit=starting_population).rebuild_population(environment=environment)
        if not entities:
            print('The population died out.')
            break
    draw.close()


if __name__ == '__main__':
    if '--no-menu' in sys.argv: # skip the menu and run with the last saved settings
        run(menu.load_saved(SETTINGS_PATH))
    else:
        while True:
            settings = menu.ask_settings(SETTINGS_PATH, save_exists=os.path.exists(DATA_PATH))
            if settings is None:
                break
            run(settings)
