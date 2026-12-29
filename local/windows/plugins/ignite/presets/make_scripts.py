"""Create local ScriptUI and native-preset exporter scripts. No effect data is bundled."""
import argparse
import json
import math
import re
from pathlib import Path


def values(value):
    if isinstance(value, list):
        return len(value) in (2, 3, 4) and all(number(v) for v in value)
    return number(value)


def number(v):
    return type(v) in (float, int) and math.isfinite(v)


def validate(records):
    if not isinstance(records, list) or not records:
        raise ValueError("A nonempty array is required")
    seen = set()
    for category, title, effect, name, controls in records:
        if not (all(isinstance(x, str) and x for x in (category, title, name))
                and re.fullmatch(r"com\.FXHOME[.\w-]+", effect)
                and (effect, name) not in seen):
            raise ValueError("Invalid or duplicate effect record")
        seen.add((effect, name))
        for index, key, value, is_point, frames in controls:
            if (type(index) != int or index < 2 or not key.startswith(effect+"-")
                    or not values(value) or is_point not in (0, 1)
                    or (is_point and not (isinstance(value, list) and len(value)==2))):
                raise ValueError("Invalid property")
            previous=-1.0
            for time, item in frames:
                if not number(time) or time<0 or time<=previous or not values(item):
                    raise ValueError("Invalid keyframe")
                previous=time


def build(path, out):
    records=json.loads(path.read_text("utf-8-sig"))
    validate(records)
    here=Path(__file__).resolve().parent
    core=(here/"apply.jsxinc").read_text("utf-8-sig")
    data=json.dumps(records, ensure_ascii=True, allow_nan=False, separators=(",",":"))
    out.mkdir(parents=True, exist_ok=False)
    for name in ("panel", "export"):
        template=(here/(name+".jsx.in")).read_text("utf-8-sig")
        (out/(name+".jsx")).write_text(template.replace("__CORE__",core.replace("__LIB__",data)),encoding="utf-8-sig")
    print(len(records), "local presets prepared")


if __name__=="__main__":
    args=argparse.ArgumentParser(description=__doc__)
    args.add_argument("input",type=Path)
    args.add_argument("output",type=Path)
    options=args.parse_args()
    build(options.input,options.output)
