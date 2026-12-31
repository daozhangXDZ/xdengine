.PHONY: movie docs roadmap demos schema gpu-test check web serve capture bench smoke
PORT ?= 8080

check:
	python3 scripts/check-docs.py
	python3 scripts/test_feature_docs.py
	python3 scripts/test_pipeline_budget.py
	python3 scripts/test_pipeline_pixels.py
	cargo fmt --all -- --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	cargo clippy --locked --workspace --lib --target wasm32-unknown-unknown -- -D warnings

docs:
	python3 scripts/check-docs.py --write-features

roadmap:
	python3 scripts/check-docs.py --write-roadmap --write-features

gpu-test: export XD_BIN = target/release/xd
gpu-test:
	cargo build --locked --release -p xd-lab --bin xd
	cargo test --locked -p xd-lab --example capture -- --ignored
	cargo test --locked -p xd-lab --test commands -- --ignored
	python3 scripts/check-materials.py
	python3 scripts/check-imaging.py
	python3 scripts/check-gaze.py
	python3 scripts/check-optics.py
	python3 scripts/check-crossing.py
	python3 scripts/check-pipeline.py
	python3 scripts/check-ibl.py
	python3 scripts/check-probes.py

web:
	./scripts/build-web.sh

serve: web
	python3 -m http.server $(PORT) --bind 127.0.0.1 --directory web

capture:
	mkdir -p artifacts
	cargo run --locked --release -p xd-lab --example capture -- artifacts/studio.png 1440 900 512

bench:
	./xd bench studio --mode orbit

schema:
	./xd schema | python3 -c "import sys,json,pathlib; data=json.load(sys.stdin)['data']; pathlib.Path('docs/scene.schema.json').write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n',encoding='utf8')"

movie:
	./scripts/record-crossing.sh

demos:
	@for id in gaze orbis passage headland vitrail arcade laguna atrium; do \
		./xd render $$id --out artifacts/demos/$$id.png --linear artifacts/demos/$$id.pfm || exit 1; \
	done
	./xd bake atrium > artifacts/demos/atrium-sh.json
	./xd render atrium --tick 120 --out artifacts/demos/atrium-door.png
	./xd render atrium --tick 200 --out artifacts/demos/atrium-dark.png
	./xd render atrium --set /render/ibl/probes=null --out artifacts/demos/atrium-global.png
	./xd render atrium --set '/render/ibl/probes/order="sh9"' --out artifacts/demos/atrium-sh9.png
	./xd render atrium --set /render/ibl/probes/visibility=false --out artifacts/demos/atrium-leak.png
	./xd render atrium --set /render/ibl/probes/bounce=false --out artifacts/demos/atrium-bounce-off.png
	./xd render atrium --set '/render/ibl/probes/missing_pages=[7,8]' --set '/render/channel="probe_weight"' --out artifacts/demos/atrium-pages.png
	@for channel in irradiance ibl_diffuse ibl_specular probe_weight; do \
		./xd render atrium --set "/render/channel=\"$$channel\"" --out artifacts/demos/atrium-$$channel.png --linear artifacts/demos/atrium-$$channel.pfm || exit 1; \
	done
	./xd render laguna --set /render/ibl=null --out artifacts/demos/laguna-off.png
	./xd render laguna --set /render/ibl/local_hits=false --out artifacts/demos/laguna-distant.png
	./xd render laguna --set '/render/ibl/source/file="studio_small_09.hdr"' --out artifacts/demos/laguna-studio.png
	./xd render laguna --set '/render/ibl/quality="balanced"' --set '/render/ibl/diffuse="sh9"' --out artifacts/demos/laguna-balanced.png
	@for channel in irradiance ibl_diffuse ibl_specular; do \
		./xd render laguna --set "/render/channel=\"$$channel\"" --out artifacts/demos/laguna-$$channel.png --linear artifacts/demos/laguna-$$channel.pfm || exit 1; \
	done
	./xd render arcade --set '/render/channel="local_lux"' --out artifacts/demos/arcade-lux.png --linear artifacts/demos/arcade-lux.pfm
	./xd render arcade --set /lighting/local=[] --out artifacts/demos/arcade-off.png
	./xd render arcade --audit on --set '/render/channel="light_count"' --out artifacts/demos/arcade-list.png
	./xd render arcade --audit on --set '/render/channel="light_count"' --set /render/pipeline/capacity=1 --out artifacts/demos/arcade-overflow.png
	./xd render arcade --set '/render/channel="local_visibility"' --out artifacts/demos/arcade-shadow.png
	./xd render gaze --preset bare --out artifacts/demos/gaze-off.png
	./xd render orbis --set /optics/refraction=false --out artifacts/demos/orbis-off.png
	./xd render vitrail --set /render/alpha_layers=false --out artifacts/demos/vitrail-off.png
	./xd render crossing --tick 196 --out artifacts/demos/crossing.png
	./xd render headland --set /render/environment=null --out artifacts/demos/headland-off.png
	./xd sequence passage --fps 30 --frames 4 --orbit .62 --aovs beauty,reprojection --out artifacts/demos/track
	./xd sequence passage --fps 30 --frames 4 --orbit .62 --set /render/stroke_history=0 --out artifacts/demos/single
	./xd render studio --out artifacts/demos/studio.png
	./xd render camera --out artifacts/demos/camera.png --linear artifacts/demos/camera.pfm
	./xd render sweep --out artifacts/demos/sweep.png
	./xd render kinetic --tick 36 --out artifacts/demos/kinetic.png
	@for id in lacquer film mirror velvet wax amber patina clay; do \
		./xd render $$id --out artifacts/demos/$$id.png --linear artifacts/demos/$$id.pfm && \
		./xd render $$id --set /render/finishes=false --out artifacts/demos/$$id-off.png || exit 1; \
	done
	./xd render amber --preset opaque --out artifacts/demos/amber-opaque.png --linear artifacts/demos/amber-opaque.pfm
	./xd render amber --set /geometry/blocks/0/center/1=0.82 --out artifacts/demos/amber-blocked.png
	@for preset in bare clear thin thick; do \
		./xd render patina --preset $$preset --out artifacts/demos/patina-$$preset.png || exit 1; \
	done
	./xd render clay --preset lambert --out artifacts/demos/clay-lambert.png --linear artifacts/demos/clay-lambert.pfm
	@for id in alloy ink draft; do \
		./xd render $$id --out artifacts/demos/$$id.png --linear artifacts/demos/$$id.pfm && \
		./xd render $$id --set '/render/shading={"model":"standard"}' --out artifacts/demos/$$id-standard.png || exit 1; \
	done
	./xd render alloy --set /render/shading/multiple_scattering=false --out artifacts/demos/alloy-off.png
	./xd render alloy --set /render/shading/furnace=true --out artifacts/demos/furnace.png
	./xd render alloy --set /render/shading/furnace=true --set /render/shading/multiple_scattering=false --out artifacts/demos/furnace-off.png

smoke: web
	npm run smoke
