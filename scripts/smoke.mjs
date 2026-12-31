import assert from 'node:assert/strict';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { extname } from 'node:path';
import { chromium } from 'playwright';

const types = { '.webm':'video/webm', '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript',
  '.hdr': 'application/octet-stream', '.wasm': 'application/wasm', '.png': 'image/png', '.json': 'application/json', '.glb': 'model/gltf-binary' };
const server = createServer(async (request, response) => {
  try {
    const pathname = new URL(request.url, 'http://localhost').pathname;
    const path = pathname === '/' ? '/index.html' : pathname;
    if (!/^\/((pkg|scenes|preview)\/)?[a-z0-9_]+\.[a-z]+$/.test(path)) throw Error();
    const data = await readFile('web' + path);
    response.writeHead(200, { 'content-type': types[extname(path)] });
    response.end(data);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const url = 'http://127.0.0.1:' + server.address().port;
let browser;
try {
  await mkdir('artifacts', { recursive: true });
  browser = await chromium.launch({ channel: 'chromium' });
  const page = await browser.newPage({ viewport: { width: 1360, height: 850 } });
  const errors = [];
  page.on('pageerror', error => errors.push(String(error)));
  page.on('console', m => {
    if (m.type() === 'error') errors.push(m.text());
    if (['warning', 'error'].includes(m.type())) console.log(m.text());
  });
  await page.goto(url);
  console.log('Chromium', browser.version(), 'WebGPU', await page.evaluate(async () => {
    const a = await navigator.gpu?.requestAdapter();
    return a && [a.info.vendor, a.info.architecture, a.info.isFallbackAdapter];
  }));
  await page.waitForSelector('body.ready');
  const idle = () => page.evaluate(() => window.xd.idle());
  const load = async id => {
    await page.click('[data-demo="' + id + '"]');
    await page.waitForFunction(id => window.xd.stats().id === id, id);
    return idle();
  };
  const canvas = page.locator('canvas');
  // Read the actual composited image. A sample counter alone cannot detect a black canvas.
  async function probe() {
    await page.evaluate(()=>scrollTo(0,0));
    const png = await canvas.screenshot();
    return page.evaluate(async data => {
      const blob = new Blob([Uint8Array.from(atob(data), c => c.charCodeAt(0))], { type: 'image/png' });
      const image = await createImageBitmap(blob);
      const ctx = new OffscreenCanvas(160, 100).getContext('2d');
      ctx.drawImage(image, 0, 0, 160, 100);
      const pixels = ctx.getImageData(0, 0, 160, 100).data;
      const at = (x, y) => Array.from(pixels.slice(4 * (y * 160 + x), 4 * (y * 160 + x) + 3));
      const samples = [];
      for (let y = 4; y < 100; y += 5) for (let x = 4; x < 160; x += 5) samples.push(...at(x,y));
      return { samples, center: at(82, 39), lower: at(80, 48), teal: at(121, 68), edge: at(53, 30), enamel: at(40, 54), sweep: [27, 45, 62, 80, 98, 115, 133].map(x => at(x, 49)[0]) };
    }, png.toString('base64'));
  }
  const plan = await page.evaluate(() => window.xd.roadmap());
  assert.deepEqual(plan, JSON.parse(await readFile('web/roadmap.json', 'utf8')));
  const task = await page.evaluate(() => window.xd.roadmap('forward_plus'));
  assert.deepEqual(task, plan.tasks.find(t => t.id === 'forward_plus'));
  assert.ok(await page.evaluate(id => window.xd.list().includes(id), task.baseline));
  await assert.rejects(page.evaluate(() => window.xd.roadmap('missing')), /unknown roadmap task/);
  const manifest = await page.evaluate(() => window.xd.features());
  assert.equal(manifest.features.length,27);
  assert.deepEqual(manifest, JSON.parse(await readFile('web/features.json', 'utf8')));
  const first = await idle();
  assert.equal(first.path, 'forward');
  assert.equal(first.submitted_frames, 1);
  assert.equal(first.raster.opaque_draws, 2);
  const { center, teal } = await probe();
  assert.ok(center[0] - center[1] > 50 && teal[2] - teal[0] > 25, 'expected orange and teal surfaces');
  await page.screenshot({ path: 'artifacts/web.png', fullPage: true });
  assert.equal((await idle()).submitted_frames, 1, 'no idle work');
  await page.click('[data-mode="normal"]');
  assert.ok(await page.isDisabled('#ev'));
  await idle();
  const before = await probe();
  for (let i = 0; i < 7; i++) await canvas.press('ArrowLeft');
  assert.equal((await idle()).raster.shadow_frames, 1, 'sun shadow must be reused');
  const after = await probe();
  assert.ok(before.edge.some((c, i) => Math.abs(c - after.edge[i]) > 15), 'normal view must change');
  await page.selectOption('#scale', '640');
  assert.equal((await idle()).width, 640);
  await page.click('#launch');
  await page.waitForFunction(() => window.xd.stats().moving);
  const end = await idle();
  assert.ok(end.physics_ticks > 120 && end.raster.shadow_frames > 10);
  await page.click('#reset');
  assert.equal((await idle()).width, 960);
  await page.click('[data-path="reference"]');
  const ref = await idle();
  assert.equal(ref.path, 'reference');
  assert.equal(ref.samples, 128);
  await page.evaluate(() => window.xd.display('beauty', 0.5, false));
  assert.equal((await idle()).samples, 128, 'display controls preserve bounded reference accumulation');
  await page.click('[data-path="forward"]');
  const model = await load('camera');
  assert.ok(model.raster.triangles > 30000);
  assert.ok(await page.isDisabled('[data-path="reference"]'));
  const camera = await probe();
  assert.ok(camera.enamel[0] - camera.enamel[2] > 60, 'camera enamel should be warm');
  await page.screenshot({ path: 'artifacts/camera-web.png', fullPage: true });
  const sweep = await load('sweep');
  assert.equal(sweep.raster.instances, 37);
  assert.equal(sweep.raster.opaque_draws, 2);
  await page.click('[data-mode="roughness"]');
  await idle();
  const roughness = (await probe()).sweep;
  assert.ok(roughness.every((x, i) => !i || x > roughness[i - 1]), 'roughness gradient ' + roughness);
  await page.click('[data-mode="depth"]');
  await idle();
  for (const id of ['lacquer', 'film', 'mirror', 'velvet', 'patina', 'clay', 'amber', 'wax']) {
    const data = await load(id);
    assert.equal(data.raster.diffusion_passes, id === 'wax' ? 2 : 0);
    assert.equal(data.raster.mirror_draws, id === 'mirror' ? data.raster.opaque_draws : 0);
    const on = await probe();
    await page.screenshot({ path: 'artifacts/' + id + '-web.png', fullPage: true });
    await page.click('#finishes');
    const off = await idle();
    assert.equal(off.raster.diffusion_passes + off.raster.mirror_draws, 0);
    assert.notDeepEqual(on, await probe(), 'visible effect in ' + id);
    await page.click('#finishes');
    await idle();
    if (manifest.presets[id]) {
      const { camera, finishes } = await page.evaluate(() => window.xd.config());
      const choices = manifest.presets[id];
      for (const item of choices) {
        const control = '[data-preset="' + item.id + '"]';
        await page.click(control);
        assert.equal((await idle()).raster.shadow_frames, 1);
        assert.equal(await page.getAttribute(control, 'aria-pressed'), 'true');
        const current = await page.evaluate(() => window.xd.config());
        assert.deepEqual(current.camera, camera);
        for (const [pointer, value] of Object.entries(item.set)) {
          const x = pointer.slice(1).split('/').reduce((obj, key) => obj[key], current);
          assert.ok(Math.abs(x - value) < 1e-6);
        }
        if (item === choices[0]) assert.notDeepEqual(on, await probe());
      }
      await assert.rejects(page.evaluate(() => window.xd.preset('bad')), /unknown preset/);
      await page.evaluate(id => window.xd.preset(id), { patina: 'blue', clay: 'eon', amber: 'steps' }[id]);
      await idle();
      assert.deepEqual(await page.evaluate(() => window.xd.config().finishes), finishes);
      // Sticky positioning and compositor filtering can shift a CSS screenshot by a subpixel.
      const restored = await probe();
      const mae = restored.samples.reduce((sum, x, k) => sum + Math.abs(x - on.samples[k]), 0) / on.samples.length;
      assert.ok(mae < 1.5, id + ' restored pixel error ' + mae);
    }
    if (id === 'amber') {
      await page.click('#occluder');
      await idle();
      const blocked = await probe();
      assert.ok(on.lower[0] - blocked.lower[0] > 60, 'the lower screen must be shadowed');
      assert.ok(Math.abs(on.center[0] - blocked.center[0]) < 4, 'upper screen remains lit');
      await page.click('#occluder');
      await idle();
      assert.ok(Math.abs((await probe()).lower[0] - on.lower[0]) < 4, 'removed blocker');
      await page.selectOption('#finish-name', '1');
      await page.locator('#thin_transmission_thickness_mm').fill('3');
      assert.equal((await idle()).raster.shadow_frames, 1);
      const edited = await probe();
      assert.ok(on.center[1] - edited.center[1] > 30, 'thicker wax dims the green channel');
      const data = await page.evaluate(() => window.xd.config());
      assert.equal(data.finishes[1].thin_transmission.thickness_mm, 3);
      assert.deepEqual(data.finishes[1].thin_transmission.extinction_per_mm, [0.7, 1.8, 3.4]);
      for (const patch of [{thin_transmission: { thickness_mm: -1 }},
        {thin_transmission: { extinction_per_mm: [1, -1, 1] }}, {coat: 1}]) {
        await assert.rejects(page.evaluate(p => window.xd.finish(1, p), patch), /thin_transmission/);
      }
      assert.deepEqual(await page.evaluate(() => window.xd.config()), data);
      const [download] = await Promise.all([page.waitForEvent('download'), page.click('#export')]);
      assert.equal(download.suggestedFilename(), 'amber.json');
      await download.saveAs('artifacts/amber-replay.json');
      const exported = JSON.parse(await readFile('artifacts/amber-replay.json', 'utf8'));
      assert.deepEqual(exported, data);
      await page.evaluate(async file => {
        window.xd.preset('opaque');
        await window.xd.idle();
        await window.xd.load(file);
      }, exported);
      const replay = await idle();
      assert.deepEqual(await page.evaluate(() => window.xd.config()), data);
      const restored = await probe();
      const mae = edited.samples.reduce((sum, x, k) => sum + Math.abs(x - restored.samples[k]), 0) / edited.samples.length;
      assert.ok(mae < 1.5, 'export/reload pixel error ' + mae);
      assert.equal((await idle()).submitted_frames, replay.submitted_frames);
      console.log('amber export/reload MAE', mae, 'lower red open/blocked', on.lower[0], blocked.lower[0]);
      await page.evaluate(() => window.xd.finish(0, { thin_transmission: { thickness_mm: 8 } }));
      assert.equal(await page.inputValue('#thin_transmission_thickness_mm'), '8');
      assert.equal((await idle()).raster.shadow_frames, 1);
    }
    if (id === 'patina') {
      await page.locator('#varnish_thickness_um').evaluate(e => { e.value = '0'; });
      await page.dispatchEvent('#varnish_thickness_um', 'input');
      assert.equal((await idle()).raster.shadow_frames, 1);
      assert.notDeepEqual(on, await probe());
      assert.equal(await page.evaluate(() => window.xd.config().finishes[0].varnish.thickness_um), 0);
      assert.ok(await page.evaluate(() => {
        window.xd.finish(0, { varnish: { thickness_um: 178 } });
        for (const change of [{ texture: 0 }, { base_scale: 3 }, { thickness_um: -1 }]) {
          try { window.xd.finish(0, { varnish: change }); return false; } catch {}
        }
        const v = window.xd.config().finishes[0].varnish;
        return v.thickness_um === 178 && v.texture === 1 && v.base_scale < 1;
      }));
      for (const mode of ['coat_normal', 'coverage', 'thickness']) {
        await page.click('[data-mode="' + mode + '"]');
        assert.equal((await idle()).channel, mode);
        assert.notDeepEqual(await probe(), on);
      }
    }
    if (id === 'clay') {
      await page.locator('#diffuse_roughness').evaluate(e => { e.value = '0'; });
      await page.dispatchEvent('#diffuse_roughness', 'input');
      await idle();
      assert.notDeepEqual(on, await probe());
      await page.click('[data-mode="diffuse_furnace"]');
      assert.equal((await idle()).channel, 'diffuse_furnace');
    }
    if (id === 'film') {
      await page.locator('#film_nm').evaluate(e => { e.value = '285'; });
      await page.dispatchEvent('#film_nm', 'input');
      const edit = await idle();
      assert.equal(edit.raster.shadow_frames, 1);
      assert.ok(edit.submitted_frames > 1);
      assert.equal(await page.evaluate(() => window.xd.config().finishes[0].film_nm), 285);
      assert.notDeepEqual(on, await probe());
      assert.ok(await page.evaluate(() => {
        try { window.xd.finish(0, { film_nm: -2 }); } catch {
          return window.xd.config().finishes[0].film_nm === 285;
        }
        return false;
      }));
    }
    if (id === 'velvet') {
      await page.locator('#sheen').evaluate(e => { e.value = '0'; });
      await page.dispatchEvent('#sheen', 'input');
      await idle();
      assert.deepEqual(await page.evaluate(() => window.xd.config().finishes[0].sheen), [0, 0, 0]);
      await page.selectOption('#finish-name', '1');
      assert.ok(await page.isVisible('#anisotropy'));
      await page.selectOption('#finish-name', '0');
      assert.ok(await page.isVisible('#sheen'));
      assert.equal(await page.inputValue('#sheen'), '0');
    }
    if (id === 'wax' || id === 'mirror') {
      await page.selectOption('#scale', '640');
      assert.equal((await idle()).width, 640);
      assert.ok((await probe()).center.some(x => x > 15));
    }
    if (id === 'wax') {
      const sheet = { weight: 1, thickness_mm: 1, extinction_per_mm: [1, 1, 1] };
      await assert.rejects(page.evaluate(t => window.xd.finish(0, { thin_transmission: t }), sheet), /GLB binding/);
      assert.equal(await page.evaluate(() => window.xd.config().finishes[0].thin_transmission), undefined);
    }
  }
  // Exercise both optional passes together, including the resize path.
  const combined = await page.evaluate(async () => {
    const data = window.xd.config();
    data.geometry.blocks[0].material.finish = data.finishes.length;
    data.finishes.push({ name: 'base_mirror', mirror: .76 });
    await window.xd.load(data);
    window.xd.resize(800, 500);
    return window.xd.idle();
  });
  assert.equal(combined.raster.diffusion_passes, 2);
  assert.equal(combined.raster.mirror_draws, combined.raster.opaque_draws);
  assert.ok((await probe()).center.some(x => x > 15));
  for (const id of ['alloy', 'ink', 'draft']) {
    const data = await load(id);
    const metal = id === 'alloy';
    assert.equal(data.raster.contour_passes, metal ? 0 : 1);
    assert.equal(data.raster.ggx_lut_bytes, metal ? 38416 : 0);
    const before = await probe();
    await page.screenshot({ path: 'artifacts/' + id + '-web.png', fullPage: true });
    if (metal) {
      await page.click('#furnace');
      await idle();
      const white = await probe();
      assert.notDeepEqual(before, white);
      await page.click('#multiple_scattering');
      assert.equal((await idle()).shading.multiple_scattering, false);
      assert.notDeepEqual(white, await probe());
    } else {
      await page.selectOption('#tone', id === 'ink' ? 'gooch' : 'cel');
      await idle();
      assert.notDeepEqual(before, await probe());
      await page.evaluate(() => window.xd.shading({ hatch: 0, ink_width: 0 }));
      assert.equal((await idle()).raster.shadow_frames, 1);
      assert.equal(await page.inputValue('#hatch'), '0');
      assert.ok(await page.evaluate(() => {
        try { window.xd.shading({ bands: 9 }); } catch {
          return window.xd.config().render.shading.bands === 3;
        }
        return false;
      }));
      await page.click('#art-enabled');
      assert.equal((await idle()).raster.contour_passes, 0);
      await page.click('#art-enabled');
      assert.equal((await idle()).shading.hatch, 0);
    }
    await page.selectOption('#scale', '640');
    assert.equal((await idle()).width, 640);
    await page.click('[data-mode="normal"]');
    await idle();
    assert.ok(await page.isDisabled(metal ? '#furnace' : '#tone'));
    await canvas.press('ArrowRight');
    await idle();
    assert.notDeepEqual(before, await probe());
  }
  assert.equal((await load('kinetic')).raster.instances, 50);
  await page.click('#launch');
  await page.waitForFunction(() => window.xd.stats().physics_ticks > 10);
  await page.click('#reset');
  assert.equal((await idle()).physics_ticks, 0);
  const state = await page.evaluate(async () => {
    const f = window.xd.config();
    f.render.width = 15;
    try { await window.xd.load(f); } catch (e) { return [String(e), window.xd.stats().id]; }
    return [];
  });
  assert.ok(state[0].includes('/render') && state[1] === 'kinetic');
  await load('studio');
  await page.evaluate(async () => {
    const data = window.xd.config();
    data.geometry.spheres[0].material.base_color = [0.02, 0.12, 0.75];
    await window.xd.load(data);
    await window.xd.idle();
  });
  const blue = (await probe()).center;
  assert.ok(blue[2] - blue[0] > 50, 'programmatic material update should change pixels');
  await load('gaze');
  const eye = await probe();
  await page.click('[data-preset="dilated"]');
  await idle();
  const dilated = await probe();
  assert.ok(dilated.samples.some((v,i)=> Math.abs(v-eye.samples[i])>22));
  await page.click('[data-preset="portrait"]');
  assert.equal(await page.evaluate(()=>window.xd.config().finishes[2].cornea.pupil_mm.toFixed(1)), '3.6');
  await page.evaluate(()=>window.xd.finish(1,{hair:{tilt_degrees:4.5}}));
  await assert.rejects(page.evaluate(()=>window.xd.finish(1,{hair:{tilt_degrees:-5}})));
  assert.equal(await page.evaluate(()=>window.xd.config().finishes[1].hair.tilt_degrees),4.5);
  await load('orbis');
  assert.ok(await page.isDisabled('[data-path="forward"]'));
  const orb=await probe();
  await page.uncheck('#refraction');
  await idle();
  const flatOrb=await probe();
  assert.ok(flatOrb.samples.some((v,i)=>Math.abs(v-orb.samples[i])>25));
  await page.selectOption('#probe','fresnel');
  await idle();
  assert.equal(await page.evaluate(()=>window.xd.config().optics.probe),'fresnel');
  await page.check('#pure-water');
  await idle();
  assert.ok(await page.evaluate(()=>Math.abs(window.xd.config().optics.media[1].absorption_per_m[0]-.34)<1e-5));
  const glass=await load('vitrail');
  assert.equal(glass.raster.blended_draws,2);
  const clearVitrail=await probe();
  await page.uncheck('#alpha-layers');
  assert.equal((await idle()).raster.blended_draws,0);
  const solid=await probe();
  assert.ok(clearVitrail.samples.some((v,i)=>Math.abs(v-solid.samples[i])>25));
  await load('passage');
  await page.click('[data-mode="reprojection"]');
  assert.equal((await idle()).raster.history_valid,false);
  await page.evaluate(()=>window.xd.orbit(.01,0));
  assert.equal((await idle()).raster.history_valid,true);
  await page.evaluate(()=>window.xd.orbit(1,0));
  assert.equal((await idle()).raster.history_valid,false);
  await page.evaluate(()=>window.xd.resize(640,400));
  assert.equal((await idle()).raster.history_valid,false);
  await page.click('[data-mode="beauty"]');
  await page.uncheck('#art-enabled');
  assert.equal((await idle()).raster.history_bytes,0);
  await page.check('#art-enabled');
  const restoredInk = await idle();
  assert.ok(restoredInk.raster.history_bytes > 0 && !restoredInk.raster.history_valid);
  assert.ok(await page.evaluate(()=>Math.abs(window.xd.config().render.stroke_history-.63)<1e-6));
  await load('crossing');
  await page.evaluate(()=>window.xd.seek(196));
  const step=await idle();
  assert.ok(step.motion.fragments>0 && step.motion.tick===196 && !step.moving);
  await page.evaluate(()=>window.xd.seek(0));
  assert.equal((await idle()).motion.fragments,0);
  await page.evaluate(()=>window.xd.seek(196));
  assert.deepEqual((await idle()).motion,step.motion);
  await load('headland');
  const headland=await probe();
  const height=await page.evaluate(()=>window.xd.waterHeight(0,0));
  assert.ok(Math.abs(height+.110564)<.0001);
  await page.evaluate(()=>window.xd.time(17.5));
  const later=await idle();
  assert.notEqual(later.environment.height_at_origin_m,height);
  const waves=await probe();
  assert.ok(waves.samples.some((v,i)=>Math.abs(v-headland.samples[i])>10));
  await page.uncheck('#water');
  await idle();
  await assert.rejects(page.evaluate(()=>window.xd.waterHeight(0,0)));
  console.log('Checking lights, submission, frame graph, and GPU loss');
  const closePixels = (a,b) => assert.ok(Math.max(...a.samples.map((v,i)=>Math.abs(v-b.samples[i]))) <= 2);
  console.log('Checking HDR panorama, isolated light terms and restoration');
  const lagoon=await load('laguna');
  assert.ok(lagoon.ibl.active && lagoon.ibl.face_size===256);
  assert.ok(lagoon.pipeline.graph.resources.some(x=>x.name==='ibl' && x.bytes===lagoon.ibl.resident_bytes));
  const sunset=await probe();
  await page.screenshot({path:'artifacts/laguna-web.png',fullPage:true});
  const oldMap=await page.evaluate(()=>window.xd.config().render.ibl);
  await page.evaluate(()=>window.xd.ibl({rotation_deg:45,intensity:.5,background:false,diffuse:'sh9',local_hits:false}));
  assert.equal((await idle()).pipeline.graph.generation,lagoon.pipeline.graph.generation);
  assert.ok((await probe()).samples.some((v,i)=>Math.abs(v-sunset.samples[i])>30));
  await assert.rejects(page.evaluate(()=>window.xd.ibl({intensity:-1})));
  await assert.rejects(page.evaluate(()=>window.xd.ibl({quality:'balanced'})));
  assert.equal((await idle()).ibl.settings.intensity,.5);
  await page.evaluate(cfg=>window.xd.ibl(cfg),oldMap);
  await idle();
  closePixels(sunset,await probe());
  for (const [width,height] of [[480,300],[960,600]]) {
    await page.evaluate(([w,h])=>window.xd.resize(w,h),[width,height]);
    const resized=await idle();
    assert.equal(resized.width,width);
    assert.equal(resized.ibl.resident_bytes,lagoon.ibl.resident_bytes);
    assert.equal(resized.ibl.precompute_dispatches,lagoon.ibl.precompute_dispatches);
  }
  closePixels(sunset,await probe());
  for (const channel of ['irradiance','ibl_diffuse','ibl_specular','beauty']) {
    await page.click('[data-mode="'+channel+'"]');
    assert.equal((await idle()).channel,channel);
    assert.ok(Math.max(...(await probe()).samples)>40,channel);
  }
  await page.evaluate(()=>window.xd.display('ibl_specular'));
  await page.selectOption('#ibl-source','studio_small_09.hdr');
  await page.waitForFunction(()=>window.xd.stats().ibl.settings.source.file==='studio_small_09.hdr');
  assert.equal((await idle()).channel,'ibl_specular');
  await page.evaluate(()=>window.xd.display('beauty'));
  await idle();
  const indoor=await probe();
  assert.ok(indoor.samples.some((v,i)=>Math.abs(v-sunset.samples[i])>40));
  await page.evaluate(()=>window.xd.display('irradiance'));
  await page.selectOption('#ibl-quality','balanced');
  await page.waitForFunction(()=>window.xd.stats().ibl.face_size===128);
  assert.equal((await idle()).channel,'irradiance');
  await page.uncheck('#ibl-hits');
  assert.equal((await idle()).ibl.settings.local_hits,false);
  await page.selectOption('#ibl-source','off');
  await page.waitForFunction(()=>!window.xd.stats().ibl);
  assert.equal((await idle()).raster.environment_draws,0);
  assert.equal((await idle()).channel,'beauty');
  await page.evaluate(()=>window.xd.reset());
  await idle();
  closePixels(sunset,await probe());
  await page.locator('#ibl-file').setInputFiles({name:'我的棚灯 09.HDR',mimeType:'application/octet-stream',
    buffer:await readFile('web/scenes/studio_small_09.hdr')});
  await page.waitForFunction(()=>window.xd.stats().ibl.settings.source.file==='local.hdr');
  await idle();
  closePixels(indoor,await probe());
  await page.locator('#ibl-file').setInputFiles({name:'venice_sunset.hdr',mimeType:'application/octet-stream',
    buffer:await readFile('web/scenes/studio_small_09.hdr')});
  await page.waitForFunction(()=>window.xd.stats().ibl.settings.source.file==='venice_sunset.hdr');
  await idle();
  assert.equal(await page.inputValue('#ibl-source'),'custom');
  closePixels(indoor,await probe());
  await page.selectOption('#ibl-source','venice_sunset.hdr');
  await page.waitForFunction(()=>window.xd.stats().ibl.mean_rgb[0]<.6);
  await idle();
  closePixels(sunset,await probe());
  await page.evaluate(async cfg=>{
    const data=await window.xd.load('crossing');
    data.render.ibl={...cfg,source:{kind:'constant',rgb:[3,.2,0]},local_hits:false};
    await window.xd.load(data);
    window.xd.seek(82);
    await window.xd.idle();
  },oldMap);
  assert.equal(await page.inputValue('#ibl-source'),'custom');
  assert.match(await page.textContent('#ibl-source option:checked'),/3, 0.2, 0/);
  const checkPausedTick=async(expected=82)=>{
    const current=await idle();
    assert.equal(current.physics_ticks,expected);
    assert.equal(current.motion.tick,expected);
    assert.equal(await page.inputValue('#tick'),String(expected));
    assert.equal(await page.textContent('label[for="tick"] output'),String(expected));
  };
  await checkPausedTick();
  await page.selectOption('#ibl-source','venice_sunset.hdr');
  await page.waitForFunction(()=>window.xd.stats().ibl.settings.source.kind==='hdr');
  await checkPausedTick();
  await page.selectOption('#ibl-quality','balanced');
  await page.waitForFunction(()=>window.xd.stats().ibl.face_size===128);
  await checkPausedTick();
  await page.selectOption('#ibl-source','off');
  await page.waitForFunction(()=>!window.xd.stats().ibl);
  await checkPausedTick();
  await page.evaluate(()=>window.xd.seek(600));
  const stoppedAt=(await idle()).physics_ticks;
  assert.ok(stoppedAt>82 && stoppedAt<600);
  await checkPausedTick(stoppedAt);
  await page.evaluate(async()=>{
    const hdr=new Uint8Array(await (await fetch('scenes/venice_sunset.hdr')).arrayBuffer());
    const task=window.xd.load('laguna',{hdr});
    hdr.fill(0);
    await task;
    await window.xd.idle();
    await window.xd.recover();
  });
  closePixels(sunset,await probe());
  await assert.rejects(page.evaluate(()=>window.xd.load('laguna',{hdr:new Uint8Array([1,2])})));
  await idle();
  closePixels(sunset,await probe());
  // Simulate a network failure without generating a console HTTP 404.
  await page.evaluate(async()=>{
    const fetchAsset=window.fetch;
    const data=window.xd.config();
    data.render.ibl.source.file='absent.hdr';
    window.fetch=(url,...args)=>String(url).endsWith('absent.hdr')?
      Promise.resolve(new Response(null,{status:404})):fetchAsset(url,...args);
    try { await window.xd.load(data); } finally { window.fetch=fetchAsset; }
  });
  assert.equal((await idle()).ibl.fallback,'studio');
  assert.match(await page.textContent('#ibl-report'),/回退/);
  await assert.rejects(page.evaluate(()=>window.xd.display('irradiance')));
  await page.setViewportSize({width:390,height:844});
  await page.evaluate(()=>window.xd.load('laguna'));
  assert.ok((await idle()).ibl.active);
  assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await page.evaluate(()=>scrollTo(0,0));
  await page.screenshot({path:'artifacts/laguna-mobile.png',fullPage:true});
  const rotation=page.locator('#ibl-rotation');
  await rotation.evaluate(e=>e.scrollIntoView({block:'center'}));
  const screen=await canvas.boundingBox();
  assert.ok(screen.y>=-1 && screen.y+screen.height<(await rotation.boundingBox()).y);
  await rotation.press('ArrowRight');
  assert.equal((await idle()).ibl.settings.rotation_deg,137);
  await page.selectOption('#ibl-source','constant');
  await page.waitForFunction(()=>window.xd.stats().ibl.settings.source.kind==='constant');
  await page.selectOption('#ibl-source','lobe');
  await page.waitForFunction(()=>window.xd.stats().ibl.settings.source.kind==='lobe');
  await page.selectOption('#ibl-source','studio_small_09.hdr');
  await page.waitForFunction(()=>window.xd.stats().ibl.settings.source.file==='studio_small_09.hdr');
  await idle();
  await page.setViewportSize({width:1360,height:850});
  console.log('Checking baked probes, rolling sphere, page eviction and recovery');
  await assert.rejects(page.evaluate(()=>window.xd.display('probe_weight')));
  await assert.rejects(page.evaluate(()=>window.xd.pauseRoll()));
  const room=await load('atrium');
  assert.equal(room.ibl.probes.nodes,768);
  assert.equal(room.ibl.probes.resident_bytes,768*304);
  assert.ok(room.pipeline.graph.resources.some(r=>r.name==='light_probes' && r.bytes===768*304));
  assert.equal(room.ibl.probes.page_writes,0);
  assert.ok(await page.isVisible('#probe-panel'));
  await page.evaluate(()=>scrollTo(0,0));
  await page.screenshot({path:'artifacts/atrium-web.png',fullPage:true});
  const bright=await probe();
  await page.click('#launch');
  await page.waitForFunction(()=>window.xd.stats().physics_ticks>21);
  await page.click('#pause-roll');
  const stopped=await idle();
  assert.ok(!stopped.moving && stopped.sphere_centers[0][0] > -2.1);
  assert.equal(await page.inputValue('#tick'),String(stopped.physics_ticks));
  await page.evaluate(()=>{window.xd.launch();window.xd.pauseRoll();});
  const restarted=await idle();
  assert.equal(restarted.physics_ticks,0);
  assert.deepEqual(restarted.sphere_centers,room.sphere_centers);
  await page.evaluate(()=>window.xd.seek(120));
  await page.evaluate(()=>window.xd.orbit(.07,.015));
  const door=await idle();
  const roomCamera=await page.evaluate(()=>window.xd.config().camera);
  assert.ok(Math.abs(door.sphere_centers[0][0])<.15 && door.physics_ticks===120);
  const occupied=await probe();
  assert.notDeepEqual(bright.samples,occupied.samples);
  const checkDoor=async()=>{
    const current=await idle();
    assert.equal(current.physics_ticks,120);
    assert.deepEqual(current.sphere_centers,door.sphere_centers);
    assert.deepEqual(await page.evaluate(()=>window.xd.config().camera),roomCamera);
    assert.equal(await page.inputValue('#tick'),'120');
    return current.ibl.probes;
  };
  await page.selectOption('#probe-pages','7');
  const partial=await checkDoor();
  assert.equal(partial.missing_mask,128);
  assert.equal(partial.page_writes,1);
  await page.selectOption('#probe-pages','all');
  const emptyGrid=await checkDoor();
  assert.equal(emptyGrid.missing_mask,65535);
  assert.equal(emptyGrid.page_writes,16);
  const globalSky=await probe();
  assert.notDeepEqual(globalSky.samples,occupied.samples);
  await page.evaluate(()=>window.xd.recover());
  assert.equal((await checkDoor()).missing_mask,65535);
  closePixels(globalSky,await probe());
  await page.selectOption('#probe-pages','none');
  assert.equal((await checkDoor()).page_writes,32);
  closePixels(occupied,await probe());
  const generation=(await idle()).pipeline.graph.generation;
  const fullGrid=await page.evaluate(()=>window.xd.config().render.ibl.probes);
  for (const [missing_pages,writes] of [[[7],33],[[7],33],[[],34]]) {
    await page.evaluate(g=>window.xd.probes(g),{...fullGrid,missing_pages});
    assert.equal((await checkDoor()).page_writes,writes);
    assert.equal((await idle()).pipeline.graph.generation,generation);
  }
  closePixels(occupied,await probe());
  await page.uncheck('#probe-enabled');
  await checkDoor();
  closePixels(globalSky,await probe());
  await page.check('#probe-enabled');
  await page.uncheck('#probe-contact');
  assert.equal((await idle()).ibl.settings.probes.contact,false);
  await page.check('#probe-contact');
  await checkDoor();
  closePixels(occupied,await probe());
  await page.click('[data-probe-view=probe_weight]');
  await idle();
  assert.ok(await page.isDisabled('#ev'));
  assert.ok(await page.isVisible('#probe-key'));
  const weights=await probe();
  await page.uncheck('#probe-visibility');
  await checkDoor();
  assert.notDeepEqual(weights.samples,(await probe()).samples);
  await page.check('#probe-visibility');
  await page.selectOption('#probe-order','sh9');
  assert.equal((await checkDoor()).resident_bytes,768*160);
  await page.selectOption('#probe-order','sh18');
  assert.equal((await checkDoor()).resident_bytes,768*304);
  await page.uncheck('#probe-bounce');
  assert.equal((await checkDoor()).page_writes,0);
  assert.equal((await idle()).channel,'probe_weight');
  await page.check('#probe-bounce');
  await page.evaluate(()=>window.xd.display('beauty'));
  await checkDoor();
  closePixels(occupied,await probe());
  for (const patch of [{missing_pages:[16]},{missing_pages:[2,2]},{counts:[17,2,2]}]) {
    await assert.rejects(page.evaluate(p=>window.xd.probes(p),patch));
  }
  await checkDoor();
  closePixels(occupied,await probe());
  await page.evaluate(()=>window.xd.seek(202));
  assert.ok((await idle()).sphere_centers[0][0]>1.4);
  await page.evaluate(()=>window.xd.reset());
  await idle();
  closePixels(bright,await probe());
  await page.setViewportSize({width:390,height:844});
  assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await page.evaluate(()=>scrollTo(0,0));
  await page.screenshot({path:'artifacts/atrium-mobile.png',fullPage:true});
  await page.selectOption('#probe-samples','256');
  assert.equal((await idle()).ibl.settings.probes.samples,256);
  await page.selectOption('#ibl-source','lobe');
  await page.waitForFunction(()=>window.xd.stats().ibl.settings.source.kind==='lobe');
  await idle();
  const roomLobe=await probe();
  await assert.rejects(page.evaluate(()=>window.xd.ibl({rotation_deg:90,source:{kind:'constant',rgb:[1,1,1]}})));
  await page.evaluate(()=>window.xd.ibl({rotation_deg:130}));
  await idle();
  assert.notDeepEqual(roomLobe.samples,(await probe()).samples);
  await page.selectOption('#ibl-source','off');
  await page.waitForFunction(()=>!window.xd.stats().ibl);
  assert.ok(await page.isHidden('#probe-panel'));
  await page.selectOption('#ibl-source','constant');
  await page.waitForFunction(()=>window.xd.stats().ibl?.probes?.nodes===768);
  await idle();
  await page.setViewportSize({width:1360,height:850});
  // Reuse the caller's GLB immediately, before the scene JSON has arrived.
  await page.evaluate(async () => {
    const glb = new Uint8Array(await (await fetch('./scenes/camera.glb')).arrayBuffer());
    const loaded = window.xd.load('camera', { glb });
    glb.fill(0);
    await loaded;
    await window.xd.idle();
    window.xd.reset();
  });
  const resetModel = await idle();
  assert.equal(resetModel.raster.triangles, model.raster.triangles);
  closePixels(camera, await probe());
  const rebuiltModel = await page.evaluate(() => window.xd.recover());
  assert.ok(rebuiltModel.device_generation > resetModel.device_generation);
  closePixels(camera, await probe());
  const arc=await load('arcade');
  assert.equal(arc.device_generation,rebuiltModel.device_generation);
  assert.ok(arc.pipeline.graph.generation>rebuiltModel.pipeline.graph.generation);
  assert.equal(arc.pipeline.lights, 'clustered');
  assert.equal(arc.pipeline.shadow_views,2);
  assert.ok(arc.pipeline.graph.passes.includes('Bin'));
  const originalArc=await probe();
  assert.ok(Math.max(...originalArc.samples)>180 && Math.min(...originalArc.samples)<60);
  await page.evaluate(()=>scrollTo(0,0));
  await page.screenshot({path:'artifacts/arcade-web.png',fullPage:true});
  for(const mode of ['all','tiled','clustered']) {
    await page.selectOption('#pipe-lights',mode);
    assert.equal((await idle()).pipeline.lights,mode);
    closePixels(originalArc,await probe());
  }
  const changeNumber=(selector,v)=>page.locator(selector).evaluate((e,v)=>{
    e.value=String(v);e.dispatchEvent(new Event('change',{bubbles:true}));
  },v);
  const beforeLamp=await idle();
  const cameraBefore=await page.evaluate(()=>window.xd.config().camera);
  await changeNumber('#lamp-cd',0);
  const dimmed=await idle();
  assert.equal(dimmed.submitted_frames,beforeLamp.submitted_frames+1);
  assert.equal(dimmed.pipeline.updated_views,0);
  assert.equal(dimmed.raster.shadow_updated,false);
  await assert.rejects(page.evaluate(()=>window.xd.intensity('missing',35)),/unknown light/);
  await assert.rejects(page.evaluate(()=>window.xd.intensity('lamp_00',-1)),/expected/);
  assert.equal(await page.evaluate(()=>window.xd.config().lighting.local[0].candela),0);
  assert.deepEqual(await page.evaluate(()=>window.xd.config().camera),cameraBefore);
  assert.ok((await probe()).samples.some((v,i)=>Math.abs(v-originalArc.samples[i])>20));
  await page.click('#reset');
  await idle();
  closePixels(originalArc,await probe());
  await page.click('[data-mode="local_lux"]');
  assert.equal((await idle()).channel,'local_lux');
  assert.ok(await page.isVisible('#lux-legend'));
  const lux=await probe();
  assert.ok(lux.samples.some((v,i)=>i%3===0 && Math.abs(v-lux.samples[i+2])>100));
  await page.click('[data-mode="beauty"]');
  await idle();
  assert.equal(await page.isVisible('#lux-legend'),false);
  await page.uncheck('#pipe-local_shadows');
  assert.equal((await idle()).pipeline.shadow_views,0);
  await page.check('#pipe-local_shadows');
  await idle();
  await page.click('[data-mode="local_visibility"]');
  assert.equal((await idle()).pipeline.updated_views,0);
  const visibility=await probe();
  assert.ok(Math.max(...visibility.samples)>240 && Math.min(...visibility.samples)<20);
  await changeNumber('#pipe-capacity',1);
  await idle();
  closePixels(visibility,await probe());
  await page.click('[data-mode="light_count"]');
  assert.equal((await idle()).pipeline.capacity,1);
  const hot=await probe();
  assert.ok(hot.samples.some((v,i)=>i%3===0 && v-hot.samples[i+1]>160));
  await page.click('[data-mode="beauty"]');
  await idle();
  closePixels(originalArc,await probe());
  await page.evaluate(()=>window.xd.intensity('lamp_00',42.5));
  await idle();
  const editedArc=await probe();
  const preLoss=await page.evaluate(()=>window.xd.device());
  assert.equal(preLoss.timestamps.enabled,false);
  assert.equal(preLoss.ray_query.requested,false);
  await page.click('#rebuild');
  await page.waitForFunction(g=>window.xd.device().generation!==g,preLoss.generation);
  const rebuilt=await idle();
  assert.equal(rebuilt.pipeline.capacity,1);
  assert.equal(rebuilt.submitted_frames,1);
  await page.waitForFunction(g=>window.xd.device().last_lost_generation===g,preLoss.generation);
  closePixels(editedArc,await probe());
  assert.equal(await page.evaluate(()=>window.xd.config().lighting.local[0].candela),42.5);
  // Lose the configured browser device without calling the manual recovery API.
  await page.evaluate(()=>document.querySelector('canvas').getContext('webgpu').getConfiguration().device.destroy());
  await page.waitForFunction(g=>window.xd.device().generation>g,rebuilt.device_generation);
  const beforeResize=await idle();
  assert.equal(beforeResize.pipeline.capacity,1);
  closePixels(editedArc,await probe());
  const resolution=await page.textContent('#resolution');
  for(const size of [[640.9,400],[640,4294967696],[15,400],[4096,4096]]) {
    await assert.rejects(page.evaluate(([w,h])=>window.xd.resize(w,h),size));
    const unchanged=await idle();
    assert.equal(unchanged.pipeline.graph.generation,beforeResize.pipeline.graph.generation);
    assert.equal(await page.textContent('#resolution'),resolution);
    assert.deepEqual([unchanged.width,unchanged.height],[beforeResize.width,beforeResize.height]);
  }
  await page.evaluate(()=>window.xd.resize(647,405));
  const resized=await idle();
  assert.deepEqual(resized.pipeline.grid,[41,26,16]);
  assert.equal(resized.device_generation,beforeResize.device_generation);
  assert.ok(resized.pipeline.graph.generation>beforeResize.pipeline.graph.generation);
  await page.evaluate(()=>window.xd.resize(647,405));
  assert.equal((await idle()).pipeline.graph.generation,resized.pipeline.graph.generation);
  await page.evaluate(()=>window.xd.resize(960,600));
  const originalSize=await idle();
  assert.equal(originalSize.device_generation,resized.device_generation);
  assert.ok(originalSize.pipeline.graph.generation>resized.pipeline.graph.generation);
  closePixels(editedArc,await probe());
  await load('passage');
  await page.evaluate(()=>window.xd.orbit(.07,0));
  assert.equal((await idle()).raster.history_valid,true);
  assert.equal((await page.evaluate(()=>window.xd.recover())).raster.history_valid,false);
  await load('crossing');
  await page.evaluate(()=>window.xd.seek(196));
  const frozen=await idle();
  const restored=await page.evaluate(()=>window.xd.recover());
  assert.deepEqual(restored.motion,frozen.motion);
  await load('sweep');
  const cpuSweep=await probe();
  await page.click('#pipeline-panel summary');
  await page.selectOption('#pipe-schedule','graph');
  await page.selectOption('#pipe-store','retain');
  await page.selectOption('#pipe-submission','indirect');
  const gpuSweep=(await idle()).pipeline;
  assert.equal(gpuSweep.submission,'indirect');
  assert.ok(gpuSweep.graph.passes.includes('Prepare'));
  assert.equal(gpuSweep.graph.store,'retain');
  closePixels(cpuSweep,await probe());
  await page.check('#pipe-hide_instances');
  const hidden=await idle();
  assert.equal(hidden.pipeline.submitted_instances,0);
  assert.equal(hidden.pipeline.candidates,gpuSweep.candidates);
  assert.equal(hidden.raster.triangles,0);
  assert.ok((await probe()).samples.some((v,i)=>Math.abs(v-cpuSweep.samples[i])>25));
  await load('studio');
  await page.setViewportSize({ width: 390, height: 844 });
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.screenshot({ path: 'artifacts/mobile.png', fullPage: true });
  if (process.env.XD_BENCH) {
    const measurements = [];
    const onlyIbl = process.env.XD_BENCH==='ibl';
    const onlyProbes=process.env.XD_BENCH==='probes';
    const tracks = [...new Set(['studio','laguna', ...(onlyProbes?['atrium']:onlyIbl ? [] : ['atrium','arcade','crossing', ...manifest.features.map(f => f.scene)])])]
      .flatMap(id => id === 'amber' ? [{ id, preset: 'opaque' }, { id }] : [{ id }]);
    for (const {id, preset} of tracks) {
      // Consecutive tracks may have the same ID. Wait for the new session
      // before taking the counter baseline, even when the ID already matches.
      await page.evaluate(async ({id, preset}) => {
        await window.xd.load(id);
        if (preset) window.xd.preset(preset);
        await window.xd.idle();
      }, {id, preset});
      const result = await page.evaluate(async () => {
        const next = () => new Promise(resolve => requestAnimationFrame(resolve));
        const start = window.xd.stats().submitted_frames;
        for (let i = 0; i < 90; i++) await next();
        const idleSubmits = window.xd.stats().submitted_frames - start;
        const intervals = [];
        let last = await next();
        for (let i = 0; i < 140; i++) {
          window.xd.orbit(i % 40 < 20 ? 0.01 : -0.01, 0);
          const t = await next();
          if (i >= 20) intervals.push(t - last);
          last = t;
        }
        const d = [...intervals].sort((a, b) => a - b);
        return { idleSubmits, p50: d[59], p95: d[113], p99: d[118], stats: window.xd.stats(), intervals };
      });
      assert.equal(result.idleSubmits, 0);
      measurements.push({ ...result, preset });
      console.log(id, preset ?? 'default', 'idle submissions', result.idleSubmits, 'rAF p95', result.p95);
    }
    await writeFile(onlyProbes?'artifacts/probes-web.json':onlyIbl?'artifacts/ibl-web.json':'artifacts/materials-web.json', JSON.stringify({ chromium: browser.version(), measurements }) + '\n');
  }
  await load('ink');
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.screenshot({path:'artifacts/ink-mobile.png', fullPage:true});
  for (const id of ['crossing','passage','gaze','orbis','headland','vitrail','arcade']) {
    await load(id);
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
    await page.evaluate(()=>window.scrollTo(0,0));
    await page.screenshot({path:'artifacts/'+id+'-mobile.png',fullPage:true});
  }
  for (const id of ['patina', 'clay', 'amber']) {
    await load(id);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await page.evaluate(() => window.scrollTo(0,0));
    await page.screenshot({path:'artifacts/' + id + '-mobile.png', fullPage:true});
    const control = page.locator({ clay: '#diffuse_roughness', patina: '#varnish_base_rotation',
      amber: '#thin_transmission_extinction_per_mm2' }[id]);
    await control.evaluate(e => e.scrollIntoView({ block: 'center' }));
    const view = await canvas.boundingBox();
    assert.ok(view.y >= -1 && view.y + view.height < (await control.boundingBox()).y);
    await page.screenshot({path:'artifacts/' + id + '-tuning.png'});
  }
  await load('velvet');
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.screenshot({path:'artifacts/velvet-mobile.png', fullPage:true});
  const review=await browser.newPage({viewport:{width:1240,height:840}});
  review.on('pageerror',e=>errors.push(String(e)));
  await review.goto(url+'/review.html');
  await review.waitForFunction(()=>window.review?.state().loaded);
  await review.selectOption('#view','pair');
  await review.locator('#events button').last().click();
  await review.waitForFunction(()=>window.review.state().current>=40);
  const disparity=await review.evaluate(()=>{
    const c=document.querySelector('canvas');
    const a=c.getContext('2d').getImageData(0,0,c.width,c.height).data;
    let d=0;
    for(let y=100;y<400;y+=5) for(let x=0;x<c.width/2;x+=5){
      const i=(y*c.width+x)*4;
      d+=Math.abs(a[i]-a[i+c.width*2]);
    }
    return d;
  });
  assert.ok(disparity>500);
  await review.fill('#caption','过桥 · e\u0301 · مرحبا ١٢٣');
  await review.screenshot({path:'artifacts/review.png',fullPage:true});
  await review.click('#play');
  await review.waitForFunction(()=>window.review.state().current>50);
  await review.click('#play');
  await review.waitForFunction(()=>!window.review.state().playing);
  const ft=await review.evaluate(()=>window.review.state().current);
  await review.waitForTimeout(160);
  assert.equal(await review.evaluate(()=>window.review.state().current),ft);
  await review.setViewportSize({width:390,height:844});
  assert.ok(await review.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await review.setInputFiles('#movie',{name:'bad.webm',mimeType:'video/webm',buffer:Buffer.from('broken')});
  await review.waitForFunction(()=>document.querySelector('#status').textContent.includes('海报'));
  await review.setInputFiles('#movie','web/preview/crossing.webm');
  await review.waitForFunction(()=>window.review.state().loaded);
  assert.ok(await review.isDisabled('#view'));
  await review.evaluate(async()=>{
    const files=await Promise.all(['crossing','gaze'].map(async(id,i)=>{
      const blob=await (await fetch('preview/'+id+'.png')).blob();
      return new File([blob],i+'.png');
    }));
    const take={version:1,source:{title:'样片',render:{width:320,height:200}},ipd_mm:64,frames:1,fps:60,
        tracks:['L','R'].map((eye,i)=>({eye,channel:'beauty',frames:[{stem:i,tick:0}]}))};
    const feed=()=>window.review.folder([new File([JSON.stringify(take)],'take.json'),...files]);
    await feed();
    if(!window.review.state().loaded)throw Error('file playback failed');
    take.tracks[1].frames[0].tick=15;
    await feed();
    if(window.review.state().loaded)throw Error('unsynchronised tracks accepted');
  });
  // Optional integration pass with a native CLI take, including directory selection.
  if (process.env.XD_TAKE) {
    const dir = process.env.XD_TAKE;
    const take = JSON.parse(await readFile(dir + '/take.json','utf8'));
    await review.setInputFiles('#folder',dir);
    await review.waitForFunction(()=>window.review.state().loaded);
    if (take.ipd_mm>0) await review.selectOption('#view','pair');
    const end = take.frames - 1;
    for (const channel of new Set(take.tracks.map(track=>track.channel))) {
      await review.selectOption('#layer',channel);
      await review.evaluate(async n=>window.review.seek(n),end);
      assert.equal(await review.textContent('#stamp'), '物理步 '+take.tracks[0].frames[end].tick);
      assert.equal(await review.evaluate(()=>document.querySelector('#screen').width),
        take.source.render.width*(take.ipd_mm>0 ? 2 : 1));
      await review.evaluate(async()=>window.review.seek(0));
    }
    console.log('Verified native take',take.frames,'frames',take.tracks.length,'tracks');
  }
  await review.close();
  assert.deepEqual(errors, []);
  console.log('Simulating missing WebGPU for offline preview');
  await page.addInitScript(() => Object.defineProperty(navigator, 'gpu', { value: undefined }));
  await page.reload();
  await page.waitForFunction(() => document.querySelector('#state').textContent === '离线');
  assert.ok(await page.isDisabled('#launch'));
  assert.ok(await page.locator('#poster').evaluate(img => img.naturalWidth > 0));
  console.log('PASS · render, channels, camera, resize, physics, reset, mobile layout, offline preview');
} finally {
  await browser?.close();
  server.close();
}
