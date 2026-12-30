"""Render a parameter sweep through the public API. No UI or engine imports."""
import json
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parents[1]


def xd(*arguments, scene=None):
    result = subprocess.run(
        [str(root / "xd"), *arguments], cwd=root, capture_output=True,
        input=json.dumps(scene) if scene is not None else "", text=True, check=False,
    )
    if not result.stdout:
        raise RuntimeError(result.stderr)
    message = json.loads(result.stdout)
    if message["api"] != 1 or not message["ok"] or result.returncode:
        raise RuntimeError(message)
    return message["data"]


def main():
    config = xd("inspect", "studio")["scene"]
    config["render"].update(width=640, height=400)
    result = []
    for index, roughness in enumerate([0.1, 0.35, 0.7, 1.0]):
        config["geometry"]["spheres"][0]["material"]["roughness"] = roughness
        xd("validate", "-", scene=config)
        stem = f"artifacts/agent/roughness-{index}"
        frame = xd("render", "-", "--out", stem + ".png", scene=config)
        (root / (stem + ".json")).write_text(json.dumps(config, indent=2), encoding="utf-8")
        result.append(dict(roughness=roughness, config=stem + ".json", **frame))
    print(json.dumps(result))


if __name__ == "__main__":
    main()
