"""Phase 5: ruhiges Wandern ums Bett, stabile Idle-Signatur, Kleinkram des Tamagotchi-Verhaltens."""
import random
from pathlib import Path
from types import SimpleNamespace

from pet_sprites import Pose
from pet_window import PetWindow


def _pet(bed_x=None, px=1000.0, scale=1.0):
    bed = None if bed_x is None else SimpleNamespace(isVisible=lambda: True, get_dock_position=lambda: (bed_x, 0.0))
    pet = SimpleNamespace(pet_bed=bed, scale=scale, _px=px, _walk_target=px, states=[],
                          _x_bounds=lambda: (0.0, 1900.0))
    pet.set_state = lambda st: pet.states.append(st)
    pet._bed_zone = lambda: PetWindow._bed_zone(pet)
    pet._wander_bounds = lambda: PetWindow._wander_bounds(pet)
    return pet


def test_walking_stays_within_250px_of_visible_bed():
    random.seed(7)
    for scale in (1.0, 1.6):
        pet = _pet(bed_x=1000.0, px=1000.0, scale=scale)
        for _ in range(300):
            PetWindow._start_walk(pet)
            assert abs(pet._walk_target - 1000.0) <= 250 * scale + 1e-6
            pet._px = pet._walk_target


def test_cat_far_from_bed_walks_back_towards_it():
    random.seed(3)
    pet = _pet(bed_x=1000.0, px=100.0)
    PetWindow._start_walk(pet)
    assert 100.0 < pet._walk_target <= 1250.0


def test_without_bed_cat_roams_the_whole_bar():
    random.seed(5)
    pet = _pet(bed_x=None)
    targets = []
    for _ in range(200):
        pet._px = random.uniform(100, 1800)
        PetWindow._start_walk(pet)
        targets.append(pet._walk_target)
    assert min(targets) < 500 and max(targets) > 1500


def test_idle_signature_is_stable_and_ignores_clock_and_rig():
    a, b = Pose(t=1.0, tail=0.301, dy=0.01), Pose(t=99.0, tail=0.302, dy=0.02)
    assert PetWindow._signature(a) == PetWindow._signature(b)       # unsichtbare Unterschiede -> kein Neuzeichnen
    assert PetWindow._signature(a) != PetWindow._signature(Pose(tail=0.9))
    assert PetWindow._signature(a) != PetWindow._signature(Pose(eyes="sad"))
    assert PetWindow._signature(a) != PetWindow._signature(Pose(accessories=("wizard_hat",)))


def test_no_wash_left_in_pet_window():
    src = (Path(__file__).resolve().parent.parent / "pet_window.py").read_text(encoding="utf-8")
    assert "wash" not in src.lower()
