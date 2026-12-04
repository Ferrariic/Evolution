"""Start menu: a small Tk window that collects the start settings.

ask_settings() returns a settings dict when the user presses Start,
or None when they press Quit or close the window.
"""
import json
import os
import tkinter as tk
from tkinter import messagebox, ttk

from Image.draw_screen import SPEED_NAMES

DEFAULTS = {
    'population': 100,
    'years': 300,
    'generations': 10000,
    'genome_length': 10,
    'world_half': 256,
    'start_food': 90,
    'collapse_pct': 33,
    'seed': '',
    'speed': 'Normal',
    'actions': True,
    'load_latest': False,
}

WORLD_SIZES = {  # label shown -> half-width of the world
    'Small (384 px)': 192,
    'Medium (512 px)': 256,
    'Large (640 px)': 320,
    'Huge (768 px)': 384,
}

# key, label, low, high, hint
NUMBER_FIELDS = [
    ('population', 'Starting population', 2, 1000, 'creatures in each generation'),
    ('years', 'Years per generation', 1, 5000, 'turns before survivors breed'),
    ('generations', 'Generations', 1, 1000000, 'how many generations to run'),
    ('genome_length', 'Genes per creature', 1, 64, 'brain size; longer costs more food'),
    ('start_food', 'Food at birth', 10, 500, 'each newborn gets this, +/- 10'),
    ('collapse_pct', 'End generation early at', 0, 99, '% of population left alive'),
]


def load_saved(path):
    settings = dict(DEFAULTS)
    try:
        with open(path) as f:
            saved = json.load(f)
        settings.update({k: v for k, v in saved.items() if k in DEFAULTS})
    except (OSError, ValueError):
        pass
    if settings['speed'] not in SPEED_NAMES:
        settings['speed'] = DEFAULTS['speed']
    return settings


def save(path, settings):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w') as f:
        json.dump(settings, f, indent=2)


def ask_settings(settings_path, save_exists):
    current = load_saved(settings_path)
    result = {}

    root = tk.Tk()
    root.title('Evolution')
    root.resizable(False, False)

    frame = ttk.Frame(root, padding=16)
    frame.grid()
    ttk.Label(frame, text='Evolution', font=('Segoe UI', 16, 'bold')).grid(row=0, column=0, columnspan=3, sticky='w')
    ttk.Label(frame, text='Start settings').grid(row=1, column=0, columnspan=3, sticky='w', pady=(0, 10))

    variables = {}
    row = 2
    for key, label, low, high, hint in NUMBER_FIELDS:
        ttk.Label(frame, text=label).grid(row=row, column=0, sticky='w', pady=3)
        var = tk.StringVar(value=str(current[key]))
        ttk.Spinbox(frame, from_=low, to=high, textvariable=var, width=10).grid(row=row, column=1, sticky='w', padx=8)
        ttk.Label(frame, text=hint, foreground='#666').grid(row=row, column=2, sticky='w')
        variables[key] = var
        row += 1

    ttk.Label(frame, text='World size').grid(row=row, column=0, sticky='w', pady=3)
    size_label = next((name for name, half in WORLD_SIZES.items() if half == current['world_half']), 'Medium (512 px)')
    size_var = tk.StringVar(value=size_label)
    ttk.Combobox(frame, textvariable=size_var, values=list(WORLD_SIZES), state='readonly', width=16).grid(row=row, column=1, columnspan=2, sticky='w', padx=8)
    row += 1

    ttk.Label(frame, text='Speed').grid(row=row, column=0, sticky='w', pady=3)
    speed_var = tk.StringVar(value=current['speed'])
    ttk.Combobox(frame, textvariable=speed_var, values=SPEED_NAMES, state='readonly', width=10).grid(row=row, column=1, sticky='w', padx=8)
    ttk.Label(frame, text='Turbo draws 1 year in 10; + and - change it while running', foreground='#666').grid(row=row, column=2, sticky='w')
    row += 1

    ttk.Label(frame, text='Random seed').grid(row=row, column=0, sticky='w', pady=3)
    seed_var = tk.StringVar(value=str(current['seed']))
    ttk.Entry(frame, textvariable=seed_var, width=12).grid(row=row, column=1, sticky='w', padx=8)
    ttk.Label(frame, text='same seed, same starting creatures; blank = random', foreground='#666').grid(row=row, column=2, sticky='w')
    row += 1

    actions_var = tk.BooleanVar(value=current['actions'])
    ttk.Checkbutton(frame, text='Show action icons above creatures', variable=actions_var).grid(row=row, column=0, columnspan=3, sticky='w', pady=(8, 0))
    row += 1

    load_var = tk.BooleanVar(value=current['load_latest'] and save_exists)
    load_box = ttk.Checkbutton(frame, text='Continue from the last saved generation', variable=load_var)
    load_box.grid(row=row, column=0, columnspan=3, sticky='w')
    if not save_exists:
        load_box.state(['disabled'])
    row += 1

    ttk.Label(frame, text='While it runs: click a creature to see its stats; + and - change speed; Esc or closing the window returns here.',
              foreground='#666').grid(row=row, column=0, columnspan=3, sticky='w', pady=(10, 0))
    row += 1

    def fill(settings):
        for key, var in variables.items():
            var.set(str(settings[key]))
        size_var.set(next(name for name, half in WORLD_SIZES.items() if half == settings['world_half']))
        seed_var.set(settings['seed'])
        speed_var.set(settings['speed'])
        actions_var.set(settings['actions'])
        load_var.set(False)

    def start(_event=None):
        chosen = {}
        for key, label, low, high, _hint in NUMBER_FIELDS:
            try:
                value = int(variables[key].get())
            except ValueError:
                messagebox.showerror('Evolution', f'{label} must be a whole number.')
                return
            if not low <= value <= high:
                messagebox.showerror('Evolution', f'{label} must be between {low} and {high}.')
                return
            chosen[key] = value
        chosen['world_half'] = WORLD_SIZES[size_var.get()]
        chosen['seed'] = seed_var.get().strip()
        chosen['speed'] = speed_var.get()
        chosen['actions'] = actions_var.get()
        chosen['load_latest'] = load_var.get()
        save(settings_path, chosen)
        result.update(chosen)
        root.destroy()

    buttons = ttk.Frame(frame)
    buttons.grid(row=row, column=0, columnspan=3, sticky='e', pady=(14, 0))
    ttk.Button(buttons, text='Defaults', command=lambda: fill(DEFAULTS)).grid(row=0, column=0, padx=4)
    ttk.Button(buttons, text='Quit', command=root.destroy).grid(row=0, column=1, padx=4)
    ttk.Button(buttons, text='Start', command=start, default='active').grid(row=0, column=2, padx=4)
    root.bind('<Return>', start)
    root.bind('<Escape>', lambda _e: root.destroy())

    root.mainloop()
    return result or None
