from scipy.spatial import distance
import math
import numpy as np
from Environment.neighbors import nearest_neighbor_index, location_array, mate_array

class Sensors:
    def __init__(self, entity, environment):
        self.Entity = entity
        self.environment = environment
        # A Sensors object lives for one think(), during which the entity does not move,
        # so the nearest neighbour and nearest mate are found once and reused by every sensor.
        self._nearest = None
        self._mate = ()

    def _nearest_index(self):
        if self._nearest is None:
            self._nearest = nearest_neighbor_index(self.environment, self.Entity)[0]
        return self._nearest
        
    def _neighbor(self):
        '''Closest other entity's properties (by name-safe lookup), or None if alone.'''
        index = self._nearest_index()
        return None if index is None else self.environment['environment_json'][index]

    def _neighbor_position(self):
        index = self._nearest_index()
        return None if index is None else self.environment['all_entity_locations'][index]

    def _closest_mate(self):
        '''Position of the closest possible mate of the other sex, or None if there is none.'''
        if self._mate == ():
            nodes = self.environment['mate_female_positions' if self.Entity.is_Male == True else 'mate_male_positions']
            if len(nodes) == 0:
                self._mate = None
            else:
                self._mate = nodes[distance.cdist([self.Entity.position], mate_array(self.environment, self.Entity.is_Male == True)).argmin()]
        return self._mate

    def __sigmoid(self, x):
        return 1 / (1 + math.exp(-x))
        
    def velocity(self):
        return self.Entity.velocity/31
    
    def current_velocity(self):
        return self.Entity.current_velocity/self.Entity.velocity
    
    def direction(self):
        return self.Entity.direction/360
    
    def age(self):
        return (self.Entity.age)/100
    
    def size(self):
        return (self.Entity.size)/20
    
    def strength(self):
        return (self.Entity.strength)/100
    
    def health(self):
        return ((self.Entity.health)-100)/100
    
    def children(self):
        return (self.Entity.children)/10
    
    def food(self):
        return (self.Entity.food-100)/100
    
    def liked(self):
        return (self.Entity.liked)/100
    
    def energy(self):
        return (self.Entity.energy)/100
    
    def starving(self):
        return [1 if self.Entity.is_starving else -1][0]
    
    def mate(self):
        return [1 if self.Entity.can_mate else -1][0]
    
    def proximity_to_neighbor_XY(self):
        node = self.Entity.position
        closest_node = self._neighbor_position()
        if closest_node is None:
            return 0, 0
        
        x0, y0 = node
        x1, y1 = closest_node
        
        x = x0-x1
        y = y0-y1
        return x/1000, y/1000
    
    def direction_to_neighbor(self):
        node = self.Entity.position
        closest_node = self._neighbor_position()
        if closest_node is None:
            return 0
        
        x0, y0 = node
        x1, y1 = closest_node
        direction = math.degrees(math.atan2(int(y1-y0), int(x1-x0)))/360
        return direction
    
    def population_XY(self):
        # Same result as the list version below (remove self, count who is above/below),
        # done on the year's cached array. Removing an entry equal to our own position only
        # changes the denominator, since it is neither greater nor smaller.
        arr = location_array(self.environment)
        x, y = self.Entity.position
        if len(arr) >= 2 and ((arr[:, 0] == x) & (arr[:, 1] == y)).any():
            others = len(arr) - 1
            x_density = (arr[:, 0] > x).sum()/others - (arr[:, 0] < x).sum()/others
            y_density = (arr[:, 1] > y).sum()/others - (arr[:, 1] < y).sum()/others
            return x_density, y_density

        nodes = self.environment['all_entity_locations'][:]
        node = self.Entity.position
        nodes.remove(node)
        
        nodes_arr = np.asarray(nodes)
        node_arr = np.asarray(node)
        
        x_density = (nodes_arr[:,0]>node_arr[0]).sum()/len(nodes_arr[:,0]) - (nodes_arr[:,0]<node_arr[0]).sum()/len(nodes_arr[:,0])
        y_density = (nodes_arr[:,1]>node_arr[1]).sum()/len(nodes_arr[:,1]) - (nodes_arr[:,1]<node_arr[1]).sum()/len(nodes_arr[:,1])
        return x_density, y_density
    
    def proximity_to_mate_XY(self): 
        node = self.Entity.position
        closest_node = self._closest_mate()
        if closest_node is None:
            return 0, 0
        
        x0, y0 = node
        x1, y1 = closest_node
        
        x = x0-x1
        y = y0-y1
        return x/1000, y/1000 # maybe replace with max world size
    
    def direction_to_mate(self):
        node = self.Entity.position
        closest_node = self._closest_mate()
        if closest_node is None:
            return 0
        
        x0, y0 = node
        x1, y1 = closest_node
        direction = math.degrees(math.atan2(int(y1-y0), int(x1-x0)))/360
        return direction
    
    def proximity_liked_intensity(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        liked = math.tanh(interacting_with['liked'])
        return liked

    def proximity_liked_difference(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        liked = math.tanh(self.Entity.liked - interacting_with['liked'])
        return liked
    
    def proximity_energy_intensity(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        energy = (interacting_with['energy']/50)-1
        return energy
    
    def proximity_energy_difference(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        energy_difference = (self.Entity.energy - interacting_with['energy'])/100
        energy = math.tanh(energy_difference)
        return energy
    
    def proximity_food_intensity(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        food = (interacting_with['food']/100) - 1
        return food
    
    def proximity_food_difference(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        food_difference = (self.Entity.food - interacting_with['food'])/100
        food = math.tanh(food_difference)
        return food
    
    def proximity_health_intensity(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        health = (interacting_with['health']-100)/100
        return health
    
    def proximity_health_difference(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        health_difference = (self.Entity.health - interacting_with['health'])/100
        health = math.tanh(health_difference)
        return health
    
    def proximity_strength_intensity(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        strength= (interacting_with['strength']/50)-1
        return strength
    
    def proximity_strength_difference(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        strength_difference = (self.Entity.strength - interacting_with['strength'])/100
        strength = math.tanh(strength_difference)
        return strength
    
    def proximity_current_velocity_intensity(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        current_velocity = (interacting_with['current_velocity']/50)
        return current_velocity
    
    def proximity_current_speed_difference(self):
        interacting_with = self._neighbor()
        if interacting_with is None:
            return 0
        
        current_velocity_difference = (self.Entity.current_velocity - interacting_with['current_velocity'])/100
        current_velocity = math.tanh(current_velocity_difference)
        return current_velocity