"""I20. Verify the pinned Crown and Achromat exported from the desktop demo."""
import gzip
from hashlib import sha256
import json
from pathlib import Path
import runpy


TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
V1 = ROOT / "data/validation/v1"
ROLES = {"reference": "crown", "current": "achromat"}


def _unique(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs) or any(isinstance(x, bool) for x in obj.values()):
        raise ValueError("Unexpected Boolean or duplicate key in pair input")
    return obj


def _record(path):
    return json.loads(path.read_bytes(), object_pairs_hook=_unique)


def _study(folder):
    saved = _record(folder / "study.json")
    if saved["format"] == "meridian-study-1" and "diagram" not in saved:
        return saved
    if saved["format"] == "meridian-study-2" and saved.get("diagram") in ("spot", "ray_fan"):
        return saved
    raise ValueError("Unexpected study format or diagram")


def _checked(data, digest, label):
    if sha256(data).hexdigest() != digest:
        raise ValueError(f"{label} differs from the v1 evidence")
    return data


def _verify(folder):
    # Resolve only fixed files. Never follow any path from a saved study.
    archive = json.loads((V1 / "manifest.json").read_bytes())
    if archive["format"] != "meridian-ray-evidence-1" or archive["length_tolerance_m"] != 1e-12:
        raise ValueError("Expected the v1 trace archive and tolerance")
    frozen = _checked(gzip.decompress((V1 / "reference.csv.gz").read_bytes()),
                      archive["uncompressed_sha256"]["reference.csv"], "reference.csv")
    sources = archive["source_sha256"]
    glass = "data/glass/records.csv"
    _checked((ROOT / glass).read_bytes(), sources[glass], glass)
    tracer = "tools/achromat_reference.py"
    _checked((ROOT / tracer).read_bytes(), sources[tracer], tracer)
    saved = _study(folder)
    expected = dict(index_base=0, field=3, line=0,
                    reference="reference/summary.json", current="current/summary.json",
                    metrics="metrics.csv")
    if any(saved[key] != value for key, value in expected.items()) or set(saved["inputs"]) != ROLES.keys():
        raise ValueError("Expected the full pair at +6 degrees with F selected")

    observed = {}
    for role, case in ROLES.items():
        example = f"examples/{case}.json"
        source = json.loads(_checked((ROOT / example).read_bytes(), sources[example], example))
        if saved["inputs"][role] != source or _record(folder / role / "prescription.json") != source:
            raise ValueError(f"Wrong {role} prescription in desktop pair")
        observed[case] = (folder / role / "rays.csv").read_bytes()
    # These probes also run from isolated package roots outside the checkout.
    compare = runpy.run_path(str(TOOLS / "trace_differences.py"))["compare_pair"]
    metrics = runpy.run_path(str(TOOLS / "pair_metrics.py"))["verify_metrics"]
    cases = compare(frozen, observed)
    ray_error = max(result["max_abs_m"] for lens in cases.values()
                    for result in lens["errors"].values())
    # The archive records positions on just one detector. Recompute the
    # rays independently to obtain slopes, focus and signed ideal heights.
    projected = runpy.run_path(str(ROOT / tracer))["reference_v1"](32, 16)
    metric_error, distortion_error = metrics(folder, frozen, projected)
    print(f"I20 verified 12,816 rays and 32 metric rows, maximum differences "
          f"{ray_error:.3e} m and {metric_error:.3e} m", flush=True)
    print(f"I22 verified projected focus and distortion, maximum distortion difference "
          f"{distortion_error:.3e} percentage points", flush=True)


def verify_pair(folder: Path) -> None:
    """Replay one fixed demonstration pair. Reject incomplete or different exports."""
    try:
        _verify(folder)
    except (OSError, EOFError, TypeError, KeyError, IndexError) as error:
        raise ValueError("Missing or damaged desktop pair or reference data") from error
