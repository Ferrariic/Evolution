# Evolution in Rust

A port of the Python simulation in `src/World` to a standalone Rust app. For the same seed and settings, it runs the same simulation as the Python version, year for year. It is much faster and has a new window and menu.

![The Rust app running at Turbo speed](screenshot.png)

## Run it

Install Rust from <https://rustup.rs>, then from this folder:

```
cargo run --release
```

The app is `target/release/evolution.exe`: one file, with no Python or OpenCV needed. `evolution.exe --no-menu` skips the menu and reuses the last settings.

## Using it

The menu has the same settings as the Python one: population, years per generation, generations, genes per creature, world size, food at birth, when a generation ends early, speed, seed, action icons, and continuing from the last save.

While it runs:

- **Click** a creature to follow it. Its stats show in the side panel until it dies or its generation ends.
- **+** and **-** change the speed:

  | Speed | Years per second |
  |---|---|
  | Slow | 5 |
  | Normal | 20 |
  | Fast | 60 |
  | Turbo | as many as fit in each frame, about 800 at 100 creatures |

- **Space** pauses. **Esc** goes back to the menu.
- The side panel shows a survivors chart, the last six generations' stats, and a log of attacks, matings, hunts and births.

Settings and saves go to `%APPDATA%\Evolution`. Set `EVOLUTION_DATA_DIR` to use another folder. Saves use the Python version's `data.json` format, so either version can continue a run saved by the other.

## Speed

Same seed, same 300 years, no drawing, on the same PC:

| Creatures | Python | Rust | Faster by |
|---|---|---|---|
| 100 | 4.7 ms per year | 0.08 ms | about 60 times |
| 300 | 13.4 ms | 0.32 ms | about 40 times |
| 1000 | 52.8 ms | 2.1 ms | about 25 times |

`cargo run --release --bin bench -- <creatures> <years>` times the Rust side.

## Same behaviour as Python

The Rust code mirrors the Python code, including several behaviours that look like bugs. They are kept on purpose so the two versions stay identical (see "Known Python behaviours" below). Python's random-number generator is reproduced exactly in `src/sim/rng.rs`, and every random draw happens in the same order. The result is the same run, bit for bit.

To check it after a change, fingerprint both versions and compare. Every year, the fingerprint hashes the whole world (every creature's fields and brain), the action icons, and the event log:

```
python rust/tools/fingerprint_python.py src/World 100 300 3 myseed py.json
cargo run --release --manifest-path rust/Cargo.toml --bin fingerprint -- 100 300 3 myseed rs.json
python rust/tools/compare.py py.json rs.json
```

Run the Python side with the project's venv. Optional arguments after the output file are `world_half start_food collapse_pct genome_length`. `EVO_LOAD=<data.json>` continues from a save, and `EVO_SAVE=<path>` (Rust side) writes one.

One deliberate difference in the comparison: the Python harness swaps numpy's `tanh` for the C library's `tanh`, which Rust uses. numpy's own `tanh` differs in the last digit for about 15% of inputs. That doesn't change behaviour, but it could break a bit-for-bit match.

At the time of the port, these all matched exactly, every year:

- 60 to 300 creatures, up to 5 generations and 500 years
- small and huge worlds
- 3-gene genomes
- food at birth of 10 and 120
- continuing from a Python save, and Python continuing from a Rust save

`cargo test` also checks the random generator, sprites and brains against Python values, and drives the app's UI headlessly: menu, clicking a creature, speed keys, pause, saving and continuing.

## Drawing

Rust draws the world into a pixel buffer each frame and shows it at whole-number zoom, so pixels stay crisp. Creatures and icons are in the same places as in the Python version. The differences:

- Only lit pixels are drawn, so sprites no longer stamp black squares over their neighbours.
- Sprites at the edge are clipped instead of disappearing.
- The selected creature gets a box and is followed by name.

## Known Python behaviours, kept for now

These are in the Python version too, and fixing them would make the two versions differ:

- **Actions that are lost:** changing direction or speed never writes the creature's record, so the change is lost at the end of the year. The same goes for the energy spent on a move into an occupied spot.
- **Kills that don't stick:** an attack that drops a target's health below zero is undone if that target acts later the same year, because acting writes its own record back. This is why "KILLED" can repeat for the same pair.
- **Genomes grow:** they get about one gene longer each generation, because crossover keeps a "cap" gene plus as many genes as the parents' average.
- **Lone creature (fixed in Rust only):** Python crashes when only one creature is left alive, in the density sensor. Rust reports zero density instead. Up to that point the two runs match.
