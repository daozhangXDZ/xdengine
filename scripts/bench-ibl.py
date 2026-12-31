"""Interleave release builds, separating steady frames from first use and GPU queries."""
import argparse
import json
import os
from pathlib import Path
from statistics import median
import subprocess

ROOT = Path(__file__).resolve().parents[1]
XD = ROOT / os.environ.get("XD_BIN", "target/release/xd")
COMMON = ["--mode", "orbit", "--warmup", "300", "--frames", "1800",
          "--set", "/render/width=960", "--set", "/render/height=600"]


def run(tag, binary, scene, flags, rep):
    cmd = [binary, "bench", scene, *COMMON]
    for setting in flags:
        cmd += ["--set", "/render/ibl" + setting]
    if rep == "timed":
        cmd += ["--timestamps", "on"]
    raw = subprocess.check_output(cmd, cwd=ROOT)
    data = json.loads(raw)["data"]
    (args.out / f"{tag}-{rep}.json").write_bytes(raw)
    assert len(data["frame_ms"]) == 1800 and data["stats"]["width"] == 960
    ibl = data["stats"].get("ibl")
    if scene in ("laguna", "atrium") and "=null" not in flags:
        assert ibl["active"], ibl
        if scene == "atrium":
            if "/probes=null" in flags:
                assert "probes" not in ibl
            else:
                probes = ibl["probes"]
                assert probes["nodes"] == 768 and not probes["page_writes"]
                assert probes["terms"] == (9 if '/probes/order="sh9"' in flags else 18)
    else:
        assert ibl is None
    result = {k: round(data["bench"][k], 5) for k in ("p50", "p95", "p99")}
    result.update(first_wait=round(data["startup_ms"]["first_frame_wait"], 4),
                  session=round(data["startup_ms"]["session"], 4))
    print(rep, tag, result, flush=True)
    if rep == "timed":
        result["gpu_main_ms"] = {k: v for k, v in (data["gpu_main_ms"] or {}).items() if k != "sorted"}
        for key in ("host_submit_ms", "host_wait_ms"):
            series = sorted(data[key])
            result[key] = {f"p{p}": round(series[18*p-1], 5) for p in (50, 95, 99)}
        result["ibl"] = ibl
        result["adapter"] = data["adapter"]
        result["backend"] = data["backend"]
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-bin", type=Path, help="release build of the previous renderer")
    parser.add_argument("--probes", action="store_true", help="Measure the two-room probe field")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    args.out = args.out or ROOT/"artifacts"/("probe-bench" if args.probes else "ibl-bench")
    args.out.mkdir(exist_ok=True, parents=True)
    cases = []
    if args.baseline_bin:
        cases.append(("studio-before", args.baseline_bin.resolve(), "studio", []))
    cases.append(("studio", XD, "studio", []))
    if args.probes:
        if args.baseline_bin:
            cases.append(("laguna-before", args.baseline_bin.resolve(), "laguna", []))
        cases += [("laguna", XD, "laguna", []),
                  ("global", XD, "atrium", ["/probes=null"]),
                  ("sh9", XD, "atrium", ['/probes/order="sh9"']),
                  ("sh18-open", XD, "atrium", ["/probes/visibility=false"]),
                  ("sh18", XD, "atrium", [])]
    else:
        cases += [("off", XD, "laguna", ["=null"]),
                  ("balanced", XD, "laguna", ['/quality="balanced"', '/diffuse="sh9"']),
                  ("distant", XD, "laguna", ["/local_hits=false"]),
                  ("high", XD, "laguna", [])]
    rows = {tag: {"runs": []} for tag, *_ in cases}
    for rep in range(1, 4):
        for case in cases[::1 if rep % 2 else -1]:
            rows[case[0]]["runs"].append(run(*case, rep))
    for case in cases:
        row = rows[case[0]]
        row["median"] = {key: median(r[key] for r in row["runs"]) for key in row["runs"][0]}
        row["timed"] = run(*case, "timed")
    summary = {"units": "ms", "options": COMMON, "tracks": rows}
    (args.out/"summary.json").write_text(json.dumps(summary, indent=2)+"\n")
