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
    if scene == "laguna" and "=null" not in flags:
        assert ibl["active"], ibl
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
    parser.add_argument("--out", type=Path, default=ROOT/"artifacts"/"ibl-bench")
    args = parser.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    cases = []
    if args.baseline_bin:
        cases.append(("studio-before", args.baseline_bin.resolve(), "studio", []))
    cases += [("studio", XD, "studio", []),
              ("off", XD, "laguna", ["=null"]),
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
