"""The trophies, one function each. The names are the awards' keys in `achievements.rs`."""
import importlib
import pkgutil

from kit import Trophy

ORDER = """first_copy copies_10 copies_100 copies_1000 ratio_2 ratio_5 ratio_10 up_100g up_1t up_10t
first_download downloads_10 downloads_100 down_100g down_1t
first_incoming air_day air_week air_month crowd_25 crowd_100
streak_7 streak_30 streak_100 streak_365 veteran rescuer last_seed
feeds seeker author timetable order night_shift night_owl
phoenix super_seed hush lightspeed new_year hidden""".split()
_DRAW = {}


def trophy(key, fit=None):
    """`fit`: (k, point) draws all of it k times the size about the point, to keep it off the edges."""
    def keep(f):
        assert key in ORDER and key not in _DRAW, key
        _DRAW[key] = f, fit
        return f
    return keep


def build(key):
    t = Trophy(key)
    draw, t.fit = _DRAW[key]
    draw(t)
    return t


for _m in pkgutil.iter_modules(__path__):
    importlib.import_module(f"{__name__}.{_m.name}")
ALL = [k for k in ORDER if k in _DRAW]
