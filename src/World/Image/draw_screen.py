import time
import cv2
import numpy as np
from .Assets import assets
from .MouseHandling import mouse_events
from .text import label

WINDOW = 'Cataclysm-Evolution'
QUIT_KEYS = (27, ord('q'))  # Esc or q
FASTER_KEYS = (ord('+'), ord('='))
SLOWER_KEYS = (ord('-'), ord('_'))

# name, shortest time between frames (seconds), draw one year in every N
SPEEDS = [
    ('Slow', 0.20, 1),
    ('Normal', 0.05, 1),
    ('Fast', 0.0, 1),
    ('Turbo', 0.0, 10),
]
SPEED_NAMES = [name for name, _, _ in SPEEDS]

class DrawImage:

    def __init__(self, world_size, speed='Normal'):
        self.environment = None
        self.world_size = world_size
        self.world_information = None
        self.mouse_position = None
        self.speed = SPEED_NAMES.index(speed) if speed in SPEED_NAMES else 1
        self.last_frame = 0.0
        cv2.namedWindow(WINDOW)
        cv2.setMouseCallback(WINDOW, self.detect_Mouse)

    def close(self):
        try:
            cv2.destroyWindow(WINDOW)
        except cv2.error:
            pass  # the user already closed it
        cv2.waitKey(1)
        
    def should_draw(self, year, last_year=False):
        '''Turbo draws only one year in ten (and the last year of a generation).'''
        _, _, every = SPEEDS[self.speed]
        return last_year or year % every == 0

    def detect_Mouse(self, event,x,y,flags,param):
        if (event == cv2.EVENT_LBUTTONDOWN) or (event == cv2.EVENT_LBUTTONDBLCLK):
            self.mouse_position = [x,y]
        
    def __process_world_coordinates(self, environment):
        self.environment = environment
        locations = self.environment['all_entity_locations']
        images = self.environment['all_entity_images']
        sizes = self.environment['all_entity_sizes']
        
        zipped = list(zip(locations, images, sizes))
        
        self.world_information = []
        for coords, images, size in zipped:
            x = coords[0] + self.world_size[0][1]
            y = coords[1] + self.world_size[1][1]
            self.world_information.append([x, y, images, size])
            
    def draw_environment(self, environment, generation, year, actions=True):
        '''draw world canvas'''
        self.__process_world_coordinates(environment=environment)
        x_max = abs(self.world_size[0][0]) + abs(self.world_size[0][1])
        y_max = abs(self.world_size[1][0]) + abs(self.world_size[1][1])
        world = np.zeros([x_max+5, y_max+5, 3], dtype=np.uint8) # makes blank world
        world[:,:] = [0,0,0] #sets background to zero
        
        '''draws sprites on world'''
        for x, y, image, size in self.world_information:
            image = np.array(image)
            try:
                world[x-(int(image.shape[0]/2)):x+int(image.shape[0]/2),
                      y-int(image.shape[1]/2):y+int(image.shape[1]/2)
                      ] = image
            except:
                pass
        
        '''draws actions of sprites'''
        if actions:
            assets.draw_actions(environment=self.environment, world=world, world_size=self.world_size)
        
        '''draws mouse events'''
        if self.mouse_position is not None:
            world = mouse_events.MouseEvents(mouseposition=self.mouse_position, environment=self.environment, world=world, world_size=self.world_size).process_events()
        
        '''writes world text as overlay'''
        world = cv2.cvtColor(world, cv2.COLOR_BGR2RGB)
        name, frame_time, _ = SPEEDS[self.speed]
        world = label(world, f'Generation: {generation} | Year: {year} | Speed: {name}', (10, world.shape[0]-17))
        world = label(world, '+/- speed   Esc menu', (10, 15), scale=.35, color=(170,170,170))
        cv2.imshow(WINDOW, world)

        '''wait out the rest of the frame time for this speed, while listening for keys'''
        wait_ms = max(1, int(1000 * (frame_time - (time.perf_counter() - self.last_frame))))
        key = cv2.waitKey(delay=wait_ms) & 0xFF
        self.last_frame = time.perf_counter()
        if key in FASTER_KEYS:
            self.speed = min(self.speed + 1, len(SPEEDS) - 1)
        elif key in SLOWER_KEYS:
            self.speed = max(self.speed - 1, 0)
        '''False tells the caller to stop: Esc/q pressed or the window closed'''
        if key in QUIT_KEYS:
            return False
        return cv2.getWindowProperty(WINDOW, cv2.WND_PROP_VISIBLE) >= 1