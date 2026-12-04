import math
import numpy as np

class Model:
    """
        Takes connection list, builds model, executes model for outputs
    """
    def __init__(self, brain, input_neurons, inner_neurons, output_neurons):
        self.brain = brain
        self.input_neurons = input_neurons
        self.inner_neurons = inner_neurons
        self.output_neurons = output_neurons
    
    def compile_and_run(self):
        try:
            if len(self.brain) == 0:
                '''brain could not be created.'''
                return {'brain_status':'No Thoughts Could Be Created'} 
            
            '''everything that depends only on the wiring is worked out once per brain'''
            plan = _compiled(self.brain)
            
            """
                Solve input layer
            """
            inputs = np.asarray([v for k,v in self.input_neurons.items()])
            input_calculations = np.take(inputs, plan['input_source'])*plan['input_weight'] # calculate input layer to cast into inner and output

            '''assign inner and output values from input solve'''
            outputs = np.bincount(plan['output_idx'], weights=input_calculations[plan['output_mask']].astype(float))
            hiddens = np.bincount(plan['hidden_idx'], weights=input_calculations[plan['hidden_mask']].astype(float))

            """
                Solve Hidden Layer
            """
            hiddens = np.tanh(hiddens) # Normalizes values
            '''solves hidden calculations'''
            
            if len(hiddens) == 0:
                if len(outputs)==0:
                    return {'brain_status':'No Thoughts Could Be Created'} 
                '''If there are no hidden values to solve for, just output outputs with tanh conversion'''
                choice = {'brain_status':str(np.argmax(np.tanh(outputs)))}
                return choice
            
            if plan['hidden_source_max'] is not None:
                # int, not uint8: uint8 subtraction wraps around to ~255 and pads a huge array
                shift = plan['hidden_source_max']-hiddens.shape[0]+1
                hiddens = np.pad(hiddens, (0, max(shift, 0)), 'constant')
            hidden_calculations = np.take(hiddens, plan['hidden_source'])*plan['hidden_weight']

            '''hidden layer merges values'''
            hidden_temp = np.bincount(plan['hidden_merge_idx'], weights=hidden_calculations[plan['hidden_merge_mask']])
            if hidden_temp.shape == hiddens.shape:
                hiddens += hidden_temp
            hiddens = np.tanh(hiddens)

            """
                Solves output layer
            """
            '''output layer merges values'''
            output_temp = np.bincount(plan['output_temp_idx'], weights=hidden_calculations[plan['output_final_mask']])

            '''finalizes'''
            if outputs.shape == output_temp.shape:
                outputs += output_temp
        
            if len(outputs)==0:
                # This error occurs when, for some reason, there is an inability to form a thought.
                return {'brain_status':'No Thoughts Could Be Created'}
            
            outputs = np.tanh(outputs)
            choice = {'brain_status':str(np.argmax(outputs))}
            return choice
        except Exception as e:
            # Don't fail silently: a crashing brain looks exactly like a brain that chose nothing.
            print(f'Brain error: {type(e).__name__}: {e}')
            return {'brain_status':'No Thoughts Could Be Created'}


# A brain's wiring never changes after it is built, so its numeric form is cached by
# identity. Each entry keeps the brain list alive, so an id is never reused while cached.
_cache = {}
_CACHE_LIMIT = 20000


def _compiled(brain):
    entry = _cache.get(id(brain))
    if entry is None or entry[0] is not brain:
        if len(_cache) >= _CACHE_LIMIT:
            _cache.clear()
        entry = (brain, _compile(brain))
        _cache[id(brain)] = entry
    return entry[1]


def _compile(brain):
    '''The wiring as typed arrays. Goes through the same string array as before, so the
    weights and indices come out bit-for-bit the same.'''
    brain = np.asarray(brain)
    from_input = brain[brain[:,0] == 'input']
    from_inner = brain[brain[:,0] == 'inner']
    output_mask = from_input[:,2] == 'output'
    hidden_mask = from_input[:,2] == 'inner'
    hidden_merge_mask = from_inner[:,2] == 'inner'
    output_final_mask = from_inner[:,2] == 'output'
    return {
        'input_source': from_input[:,1].astype('uint8'),
        'input_weight': from_input[:,4].astype(float),
        'output_mask': output_mask,
        'hidden_mask': hidden_mask,
        'output_idx': from_input[output_mask][:,3].astype('uint8'),
        'hidden_idx': from_input[hidden_mask][:,3].astype('uint8'),
        'hidden_source_max': int(np.max(from_inner[:,1].astype(int))) if len(from_inner) else None,
        'hidden_source': from_inner[:,1].astype('uint8'),
        'hidden_weight': from_inner[:,4].astype(float),
        'hidden_merge_mask': hidden_merge_mask,
        'output_final_mask': output_final_mask,
        'hidden_merge_idx': from_inner[hidden_merge_mask][:,3].astype('uint8'),
        'output_temp_idx': from_inner[output_final_mask][:,3].astype('uint8'),
    }
