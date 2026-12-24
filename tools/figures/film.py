"""What the film asks of a figure over the game's own (ADR 0369), added to its file here.

    blender -b art/figures/NAME/NAME.blend -P tools/figures/film.py

Run after tools/figures/rework.py, and again after a change to one of those it runs: the ways a
face moves, teeth and a tongue (film_faces.py), the crew's clothes and the lifebelts (film_wear.py),
hair in locks (film_hair.py) and, on the person, the film's moves, those that go round (film_moves.py)
and those done once (film_acts.py). What it made before is made again in its place.
Then `python tools/export_assets.py person woman ...` exports them. The faces need MPFB 2.0.18 and
MakeHuman's system assets (assets/SOURCES.md) in the Blender that runs it, so no --factory-startup.
"""

import os
import sys

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]
import film_acts  # noqa: E402
import film_faces  # noqa: E402
import film_hair  # noqa: E402
import film_moves  # noqa: E402
import film_wear  # noqa: E402


def main():
    path = bpy.data.filepath
    figure = os.path.splitext(os.path.basename(path))[0]
    rig = bpy.data.objects["Rig"]
    film_wear.dress(rig)
    film_hair.grow(rig, figure)
    film_faces.move_faces(figure, rig)
    if figure == "person":
        film_moves.moves(rig)
        film_acts.acts(rig)
    bpy.ops.outliner.orphans_purge(do_local_ids=True, do_linked_ids=True, do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=path, compress=True, relative_remap=False)
    print("film: PASS - %s" % path)


if __name__ == "__main__":
    main()
