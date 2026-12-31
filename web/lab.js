'use strict';
const $ = selector => document.querySelector(selector);
const all = selector => [...document.querySelectorAll(selector)];
const canvas = $('canvas');
const ev = $('#ev');
const smooth = $('#smooth');
const scale = $('#scale');
const demos = all('[data-demo]').map(b => b.dataset.demo);
const iblChannels = ['irradiance','ibl_diffuse','ibl_specular'];
const forwardOnly = ['depth', 'roughness', 'coat_normal', 'coverage', 'thickness', 'diffuse_furnace', 'depth_meters','object_id','motion','reprojection','light_count','local_visibility','local_lux', ...iblChannels, 'probe_weight'];
const configUrl = id => './scenes/' + id + '.json';

function fallback(error) {
  document.body.classList.remove('ready');
  $('fieldset').disabled = true;
  for (const button of all('nav button, #export')) button.disabled = true;
  $('#backend').textContent = 'METAL · 静态图';
  $('#title').textContent = '日光展台';
  $('#notice').textContent = '离线预览 · 实时交互需要 WebGPU、localhost 或 HTTPS，以及编译好的 Wasm。';
  $('#tips').textContent = '离线渲染 · 512 SPP';
  $('#resolution').textContent = '1440 × 900';
  $('#state').textContent = '离线';
  console.warn('XD Engine', error);
}

async function main() {
  if (location.protocol === 'file:' || !navigator.gpu) throw Error('WebGPU unavailable');
  const { default: init, Lab } = await import('./pkg/xd_lab.js');
  await init();
  let lab = await Lab.open(canvas);
  let recovering, lastLoss = 0, watching = 0;
  const device = () => ({ ...JSON.parse(lab.device_info()), last_lost_generation: lastLoss, watches_loss: !!watching });
  let generation = device().generation;
  function watchDevice() {
    if (watching === generation) return;
    const current = canvas.getContext('webgpu').getConfiguration?.()?.device;
    if (!current) return;
    const id = generation;
    watching = id;
    current.lost.then(() => {
      lastLoss = Math.max(lastLoss, id);
      if (id !== generation) return;
      lab.mark_lost();
      if (!recovering && scene) recover(false).catch(report);
    });
  }
  const catalog = JSON.parse(lab.features());
  const assets = new Map();
  let scene, original, currentBytes;
  let requestId = 0;
  const maxHdr = 16 * 1024 * 1024;
  const bundledMaps = new WeakSet();
  const localMaps = ['venice_sunset.hdr','studio_small_09.hdr'];
  const emptyMap = new Uint8Array();
  let currentHdr = emptyMap, originalHdr = emptyMap, previousIbl;

  const adjacentHdr = file => typeof file==='string' && file.length<=128 && /^[a-zA-Z0-9_.-]+\.hdr$/.test(file);
  async function panorama(source, supplied) {
    if (source?.kind !== 'hdr') {
      if (supplied != null) throw Error('HDR data requires a matching source');
      return emptyMap;
    }
    const file=source.file;
    if (!adjacentHdr(file)) throw Error('expected adjacent .hdr filename');
    if (supplied != null) return supplied;
    // Only cache the two built-in maps. An unavailable asset can be retried.
    if (assets.has(file)) return assets.get(file);
    let response;
    try { response = await fetch('./scenes/'+file); } catch { return emptyMap; }
    if (response.status === 404) return emptyMap;
    if (!response.ok) throw Error(file+' · HTTP '+response.status);
    if (Number(response.headers.get('content-length'))>maxHdr) throw Error('HDR exceeds 16 MiB');
    const reader=response.body.getReader();
    const chunks=[];
    let length=0;
    for (;;) {
      const {done,value}=await reader.read();
      if (done) break;
      length+=value.length;
      if (length>maxHdr) { await reader.cancel(); throw Error('HDR exceeds 16 MiB'); }
      chunks.push(value);
    }
    if (!length) throw Error('empty HDR');
    const bytes=new Uint8Array(length);
    let offset=0;
    for (const chunk of chunks) { bytes.set(chunk,offset); offset+=chunk.length; }
    // Track provenance independently of the name supplied by a local file.
    if (localMaps.includes(file)) bundledMaps.add(bytes);
    return bytes;
  }

  function probeControls() {
    const grid=scene.render.ibl?.probes;
    const live=grid && stats().ibl?.probes;
    $('#probe-panel').hidden=!live;
    if (!live) return;
    const [nx]=grid.counts;
    const n=nx-grid.missing_pages.length;
    const state=!grid.enabled || !n ? '全局漫射' : n+' / '+nx+' 页';
    $('#probe-report').textContent=live.valid+' / '+live.nodes+' 有效 · '+state+' · '+(live.resident_bytes/1024).toFixed(1)+' KiB';
    for(const key of ['enabled','visibility','contact','bounce']) {
      const input=$('#probe-'+key);
      input.checked=grid[key];
      input.disabled=key!=='enabled' && (!grid.enabled || (key==='contact' && scene.geometry.spheres.length>4));
      input.onchange=()=>editGrid({[key]:input.checked});
    }
    const pages=$('#probe-pages');
    pages.disabled=!grid.enabled;
    pages.replaceChildren(new Option('全部驻留','none'),new Option('全部缺页','all'));
    for(let x=0;x<nx;x++) pages.add(new Option('缺第 '+x+' 页',String(x)));
    if(n<nx-1 && n>0) pages.add(new Option('缺 '+(nx-n)+' 页','custom'));
    pages.value=n===nx?'none':!n?'all':n===nx-1?String(grid.missing_pages[0]):'custom';
    pages.onchange=()=>{
      if(pages.value==='custom') return;
      const missing=pages.value==='none'?[]:pages.value==='all'?Array.from({length:nx},(_,x)=>x):[+pages.value];
      editGrid({missing_pages:missing});
    };
    const order=$('#probe-order');
    order.value=grid.order;
    order.disabled=!grid.enabled;
    order.onchange=()=>editGrid({order:order.value});
    const samples=$('#probe-samples');
    samples.disabled=!grid.enabled;
    samples.replaceChildren();
    for(const count of [128,256,512,1024,2048,4096]) {
      const option=new Option(count+' 条 / 点',count);
      option.disabled=live.nodes*count>2**21 || live.nodes*count*scene.geometry.blocks.length>2**24;
      samples.add(option);
    }
    samples.value=grid.samples;
    samples.onchange=()=>editGrid({samples:+samples.value});
    function editGrid(patch) {
      try { probes(patch); } catch(error) { probeControls(); report(error); }
    }
  }
  function probes(patch) {
    const current=scene.render.ibl?.probes;
    if(!current) throw Error('No probe grid');
    ibl({probes:{...current,...patch}});
    return structuredClone(scene.render.ibl.probes);
  }
  function iblControls() {
    probeControls();
    const cfg=scene.render.ibl;
    const section=$('#ibl-panel');
    section.hidden=!(cfg || previousIbl);
    $('#furnace').parentElement.hidden=!!cfg;
    if (section.hidden) return;
    const status=stats().ibl;
    const select=$('#ibl-source');
    select.querySelector('[data-custom]')?.remove();
    const source=cfg?.source;
    const customFile=source?.kind==='hdr' && !bundledMaps.has(currentHdr);
    const tint=source?.kind==='constant' && source.rgb.some(v=>v!==1);
    const key=customFile || tint ? 'custom' : source?.file ?? source?.kind ?? 'off';
    if (key==='custom') {
      const label=tint ? '恒定光 · '+source.rgb.map(x=>+x.toPrecision(4)).join(', ') :
        (status.active?'自定义 · ':'缺图 · ')+source.file;
      const option=new Option(label,key);
      option.dataset.custom='true';
      select.add(option);
    }
    select.value=key;
    $('#ibl-settings').hidden=!status?.active;
    const message=$('#ibl-report');
    message.dataset.fallback=Boolean(status?.fallback);
    message.textContent=!cfg ? '已切回程序棚灯' : !status.active ? 'HDR 不可用 · 已回退到程序棚灯' :
      status.input_size.join(' × ')+' · '+status.levels+' 级预滤 · '+(status.resident_bytes/1048576).toFixed(2)+' MiB';
    if (!cfg) return;
    $('#ibl-quality').value=cfg.quality;
    $('#ibl-hits').disabled=!!cfg.probes || !!scene.model || scene.physics || scene.geometry.spheres.length+scene.geometry.blocks.length>32;
    iblValues();
  }
  function ibl(patch) {
    const next={...scene.render.ibl,...patch};
    const encoded=JSON.stringify(next);
    if (next.probes && lab.needs_probe_bake(encoded)) {
      lab.switch_ibl(encoded,currentBytes,currentHdr);
      refreshScene(currentBytes,true,currentHdr);
      return structuredClone(scene.render.ibl);
    }
    scene.render.ibl=JSON.parse(lab.ibl(encoded));
    if ('probes' in patch) probeControls();
    iblValues();
    schedule();
    return structuredClone(scene.render.ibl);
  }
  function iblValues() {
    for (const [name,key,unit] of [['rotation','rotation_deg','°'],['intensity','intensity',' ×']]) {
      const input=$('#ibl-'+name);
      input.value=scene.render.ibl[key];
      input.previousElementSibling.querySelector('output').textContent=Number(scene.render.ibl[key].toFixed(3))+unit;
    }
    $('#ibl-diffuse').value=scene.render.ibl.diffuse;
    $('#ibl-background').checked=scene.render.ibl.background;
    $('#ibl-hits').checked=scene.render.ibl.local_hits;
  }
  for (const [name,key] of [['rotation','rotation_deg'],['intensity','intensity'],['background','background'],['hits','local_hits'],['diffuse','diffuse']]) {
    const input=$('#ibl-'+name);
    if(key==='rotation_deg') input.onchange=()=>{
      if(!scene.render.ibl?.probes) return;
      try { ibl({rotation_deg:+input.value}); } catch(error) { report(error); iblControls(); }
    };
    input.oninput=()=>{
      if(key==='rotation_deg' && scene.render.ibl?.probes) {
        input.previousElementSibling.querySelector('output').textContent=input.value+'° · 松开重烘焙';
        return;
      }
      const value=input.type==='range'?+input.value:input.type==='checkbox'?input.checked:input.value;
      try { ibl({[key]:value}); } catch(error) { report(error); iblControls(); }
    };
  }

  async function changeMap(source,quality,file) {
    const id=++requestId;
    try {
      let hdr=emptyMap;
      if (file) {
        if (!file.size || file.size>maxHdr) throw Error('HDR 文件须在 16 MiB 以内');
        hdr=new Uint8Array(await file.arrayBuffer());
      } else if (quality) hdr=currentHdr;
      else hdr=await panorama(source);
      if (recovering) await recovering;
      if (id!==requestId) return;
      // Retain camera and light edits made while loading the new map.
      const old=scene.render.ibl ?? previousIbl;
      const next=source ? {...old,source,quality:quality??old.quality} : null;
      lab.switch_ibl(JSON.stringify(next),currentBytes,hdr);
      if (!next) previousIbl=old;
      refreshScene(currentBytes,true,hdr);
    } catch(error) {
      if (id===requestId) { report(error); iblControls(); }
    }
  }
  $('#ibl-source').onchange=event=>{
    const value=event.target.value;
    if (value==='custom') return;
    const source=value==='off'?null:value==='constant'?{kind:'constant',rgb:[1,1,1]}:
      value==='lobe'?{kind:'lobe',direction:[0,.32,1],rgb:[18,12,6],power:24}:{kind:'hdr',file:value};
    changeMap(source);
  };
  $('#ibl-quality').onchange=event=>changeMap(scene.render.ibl.source,event.target.value);
  $('#ibl-file').onchange=event=>{
    const file=event.target.files[0];
    event.target.value='';
    if (file) changeMap({kind:'hdr',file:adjacentHdr(file.name)?file.name:'local.hdr'},null,file);
  };

  let queued = false;
  let last = 0;
  let spinning = false;
  let stopped = false;
  const stats = () => JSON.parse(lab.stats());
  const config = () => JSON.parse(lab.config());

  // Both involuntary loss and the reproducible destroy button rebuild from CPU state.
  function recover(destroy = true) {
    if (recovering) return recovering;
    stopped = true;
    $('#backend').textContent = '正在重建设备';
    $('fieldset').disabled = true;
    for (const b of all('[data-demo]')) b.disabled = true;
    const old = lab;
    recovering = Promise.resolve().then(async () => {
      if (destroy) old.destroy_device();
      const fresh = await Lab.open(canvas);
      try { fresh.restore(old, currentBytes, currentHdr); }
      catch (e) { fresh.free(); throw e; }
      lab = fresh;
      generation = device().generation;
      watchDevice();
      old.free();
      last = 0;
      stopped = false;
      $('fieldset').disabled = false;
      $('#backend').textContent = 'WebGPU';
      for (const b of all('[data-demo]')) b.disabled = false;
      schedule();
      await new Promise(resolve => requestAnimationFrame(resolve));
      if (stopped) throw Error('恢复首帧失败');
      return stats();
    }).catch(error => {
      stopped = true;
      fallback(error);
      throw error;
    }).finally(() => { recovering = undefined; });
    return recovering;
  }
  $('#rebuild').onclick = () => recover().catch(report);

  let panelStamp = 0;
  function pipelineReport() {
    if (!scene || !$('#pipeline-panel').open || stopped) return;
    const p = stats().pipeline;
    const lines = ['WebGPU · 设备 ' + generation];
    if (!watching) lines.push('此浏览器需手动重建');
    if (p) {
      lines.push(p.graph.passes.join(' → '));
      if (p.list_bytes) lines.push(p.grid.join(' × ') + ' 格 · ' + (p.list_bytes / 1048576).toFixed(2) + ' MiB');
      if (p.shadow_views) lines.push('局部投影更新 ' + p.updated_views + ' / ' + p.shadow_views);
      if (p.direct_fallback) lines.push('回退到直接绘制 · ' + p.direct_fallback);
      else lines.push((p.submission === 'indirect' ? '间接' : '直接') + '绘制 · ' + p.submitted_instances + ' 个实例');
    }
    $('#pipeline-report').textContent = lines.join('\n');
  }
  $('#pipeline-panel').ontoggle = pipelineReport;
  function schedule() {
    if (!queued && !stopped) {
      queued = true;
      requestAnimationFrame(frame);
    }
  }
  function spin(value) {
    spinning = value;
    $('#spin').textContent = spinning ? '停止旋转' : '自动旋转';
    if (value) schedule();
  }
  function frame(now) {
    queued = false;
    if (stopped) return;
    try {
      const dt = last ? Math.min((now - last) * 0.001, 1 / 15) : 0;
      if (spinning) lab.orbit(dt * 0.47, 0, 0);
      const spp = lab.tick(dt);
      const moving = lab.moving;
      if ((!moving && !spinning) || now - panelStamp > 400) {
        pipelineReport();
        panelStamp = now;
      }
      if((scene.motion || scene.launch_velocity) && (moving || $('#launch').disabled)) updateTick();
      const sampling = scene.render.path === 'reference' && spp < scene.render.samples;
      if (spp && !document.body.classList.contains('ready')) document.body.classList.add('ready');
      if ($('#launch').disabled !== moving) $('#launch').disabled = moving;
      if (scene.launch_velocity) $('#pause-roll').disabled=!moving;
      if (scene.render.path === 'reference') {
        $('#spp').textContent = spp;
        $('progress').value = spp;
      }
      const state = moving ? '物理模拟' : spinning ? '旋转中' : sampling ? '采样中' : '静止';
      if ($('#state').textContent !== state) $('#state').textContent = state;
      if (!spp || moving || spinning || sampling) {
        last = now;
        schedule();
      } else last = 0;
    } catch (error) {
      if (device().lost) recover(false).catch(report);
      else { stopped = true; fallback(error); }
    }
  }

  function updateDisplay(channel, exposure, filter) {
    lab.display(channel, exposure, filter);
    $('#probe-key').hidden=channel!=='probe_weight';
    for(const b of all('[data-probe-view]')) b.setAttribute('aria-pressed',String(b.dataset.probeView===channel));
    $('#lux-legend').hidden = channel !== 'local_lux';
    Object.assign(scene.render, { channel, exposure, smooth: filter });
    for (const b of all('[data-mode]')) b.setAttribute('aria-pressed', String(b.dataset.mode === channel));
    const probe=scene.optics && scene.optics.probe!=='none';
    smooth.disabled = channel !== 'beauty' || !!probe;
    if($('#probe')) $('#probe').disabled=channel!=='beauty';
    $('#furnace').disabled = channel !== 'beauty';
    $('#multiple_scattering').disabled = !['beauty', 'direct','ibl_specular','ibl_diffuse'].includes(channel);
    for (const item of all('#illustration input, #illustration select')) item.disabled = channel !== 'beauty';
    smooth.checked = filter;
    ev.disabled = !['beauty', 'direct', ...iblChannels].includes(channel) || (channel==='beauty' && !!probe);
    ev.value = exposure;
    $('#exposure').textContent = ev.disabled ? '—' : Number(exposure).toFixed(2) + ' EV';
    schedule();
  }

  function size(width, height) {
    // Wasm u32 parameters would silently truncate fractions and wrap large numbers.
    if (![width, height].every(n => Number.isInteger(n) && n >= 16 && n <= 4096)) {
      throw new RangeError('expected integer width and height in 16..4096');
    }
    if (width !== canvas.width || height !== canvas.height) lab.resize(width, height);
    Object.assign(scene.render, { width, height });
    $('.screen').style.aspectRatio = width + ' / ' + height;
    $('#resolution').textContent = width + ' × ' + height;
    if (!Array.from(scale.options).some(o => Number(o.value) === width)) {
      scale.add(new Option(width + ' px', String(width)));
    }
    scale.value = width;
    schedule();
  }

  // A finish edit only updates its GPU table row. Changing attachments uses load().
  let selected = 0;
  let initialFinishes = [];
  const picker = $('#finish-name');
  // The values are authored once in features.json. Rust applies the edits.
  function preset(id) {
    scene.finishes = JSON.parse(lab.preset(id));
    controls();
    schedule();
    return structuredClone(scene.finishes);
  }
  function comparisons() {
    const choices = scene.render.finishes && Array.isArray(catalog.presets[scene.id]) ? catalog.presets[scene.id] : [];
    $('#presets').replaceChildren(...choices.map(item => {
      const button = document.createElement('button');
      button.dataset.preset = item.id;
      button.textContent = item.label;
      button.onclick = () => {
        try { preset(item.id); } catch (error) { report(error); }
      };
      return button;
    }));
    // Moving a physical blocker changes the instance and shadow map. Rebuild
    // from the live configuration, preserving the camera and material edits.
    const blocker = catalog.features.find(f => f.scene === scene.id && f.occluder)?.occluder;
    if (scene.render.finishes && blocker && scene.geometry.blocks[blocker.block]) {
      const button = document.createElement('button');
      const closed = Math.abs(scene.geometry.blocks[blocker.block].center[1] - blocker.closed_y) < 1e-6;
      button.id = 'occluder';
      button.setAttribute('aria-pressed', String(closed));
      button.textContent = closed ? '移开挡板' : '半幅遮挡';
      button.onclick = () => {
        const data = config();
        data.geometry.blocks[blocker.block].center[1] = closed ? blocker.open_y : blocker.closed_y;
        try { showScene(data, currentBytes, true); } catch (error) { report(error); }
      };
      $('#presets').append(button);
    }
  }
  function finish(index, patch) {
    if (!Number.isInteger(index) || !scene.finishes[index]) throw Error('invalid finish index');
    const current = scene.finishes[index];
    const next = { ...current, ...structuredClone(patch) };
    const layers = ['varnish', 'thin_transmission', 'skin', 'hair', 'cornea'];
    for (const key of layers) {
      if (patch[key] && typeof patch[key] === 'object' && !Array.isArray(patch[key])) {
        next[key] = { ...current[key], ...next[key] };
      }
    }
    lab.finish(index, JSON.stringify(next));
    const changed = layers.some(key => !!next[key] !== !!current[key]);
    scene.finishes[index] = changed ? config().finishes[index] : next;
    if (index === selected && (changed || (!current.diffuse_roughness && next.diffuse_roughness && !$('#diffuse_roughness')))) {
      controls();
    } else refreshSliders();
    schedule();
    return structuredClone(scene.finishes[index]);
  }
  function refreshSliders() {
    for (const button of all('[data-preset]')) {
      const item = catalog.presets[scene.id].find(choice => choice.id === button.dataset.preset);
      const matches = Object.entries(item.set).every(([path, value]) => {
        const current = path.slice(1).split('/').reduce((data, key) => data?.[key], scene);
        return typeof current === 'number' && Math.abs(current - value) < 1e-6;
      });
      button.setAttribute('aria-pressed', String(matches));
    }
    const row = scene.finishes[selected];
    for (const slider of all('[data-param]')) {
      const key = slider.dataset.param;
      const source = slider.dataset.layer ? row[slider.dataset.layer] : row;
      const value = key === 'sheen' ? Math.max(...row.sheen) :
        slider.dataset.axis === undefined ? source[key] : source[key][slider.dataset.axis];
      // Scripted edits can exceed the initial tuning range.
      if (value > Number(slider.max)) slider.max = value;
      slider.value = value;
      slider.previousElementSibling.querySelector('output').textContent =
        Number(value).toFixed(slider.step === '1' ? 0 : slider.step === '0.001' ? 3 : 2) + slider.dataset.unit;
    }
  }
  // Numeric changes update frame uniforms. Enabling an extra attachment needs load().
  let previousArt;
  function shading(patch) {
    const next = { ...scene.render.shading, ...structuredClone(patch) };
    lab.shading(JSON.stringify(next));
    scene.render.shading = next;
    styleControls();
    schedule();
    return structuredClone(next);
  }
  function styleControls() {
    const s = scene.render.shading;
    const art = s.model === 'illustration';
    $('#metal').hidden = s.model !== 'ggx';
    $('#illustration').hidden = !art && !previousArt;
    $('#art-enabled').checked = art;
    $('#art-controls').hidden = !art;
    $('#steps').hidden = s.tone !== 'cel';
    for (const item of all('#metal input, #art-controls input, #art-controls select')) {
      if (!(item.id in s)) continue;
      if (item.type === 'checkbox') item.checked = s[item.id];
      else item.value = s[item.id];
      if (item.type === 'range') {
        const unit = item.id === 'ink_width' ? ' px' : '';
        item.previousElementSibling.querySelector('output').textContent = item.value + unit;
      }
    }
  }
  for (const item of all('#metal input, #art-controls input, #art-controls select')) {
    item.oninput = () => {
      const value = item.type === 'checkbox' ? item.checked : item.type === 'range' ? Number(item.value) : item.value;
      try { shading({ [item.id]: value }); } catch (e) { report(e); styleControls(); }
    };
  }
  $('#art-enabled').onchange = () => {
    const data = config();
    const enabled = $('#art-enabled').checked;
    if (enabled) {
      data.render.shading = previousArt.shading;
      data.render.stroke_history = previousArt.history;
    } else {
      previousArt = { shading: data.render.shading, history: data.render.stroke_history };
      data.render.shading = { model: 'standard' };
      data.render.stroke_history = 0;
      if (data.render.channel === 'reprojection') data.render.channel = 'beauty';
    }
    try { showScene(data, currentBytes, true); } catch (e) { report(e); styleControls(); }
  };
  function intensity(id, cd) {
    if (!Number.isFinite(cd) || cd<0 || cd>1000000) throw Error('expected 0..1000000 cd');
    const lights=scene.lighting.local;
    const index=lights.findIndex(item=>item.id===id);
    if(index<0) throw Error('unknown light id');
    if(lights[index].candela===Math.fround(cd)) return;
    lab.intensity(id,cd);
    lights[index].candela=Math.fround(cd);
    const slider=$('#lamp-cd');
    if(index===selectedLamp && slider){
      slider.max=Math.max(Number(slider.max),cd);
      slider.value=cd;
      slider.previousElementSibling.querySelector('output').textContent=Number(cd.toFixed(4))+' cd';
    }
    schedule();
  }
  function time(seconds) {
    lab.time(seconds);
    scene.render.environment.time_s=seconds;
    const clock=$('#env-time');
    if(clock) {clock.value=seconds; clock.previousElementSibling.querySelector('output').textContent=seconds.toFixed(2)+' s';}
    schedule();
  }
  function updateTick() {
    const slider=$('#tick');
    if (!slider) return;
    const actual=lab.motion_tick;
    if (actual > +slider.max) slider.max=Math.min(actual,3600);
    slider.value=actual;
    slider.previousElementSibling.querySelector('output').textContent=actual;
  }
  function seek(tick) {
    if (!Number.isInteger(tick)||tick<0||tick>3600) throw Error('invalid tick');
    lab.seek(tick);
    updateTick();
    schedule();
  }
  let selectedLamp = 0;
  function experiments(){
    let box=$('#experiments');
    box.replaceChildren();
    function change(fn){
      const data=config();
      fn(data);
      try { showScene(data,currentBytes,true); } catch(e){experiments(); report(e);}
    }
    function control(id,text,value,edit,options) {
      const label=document.createElement('label');
      const input=document.createElement(Array.isArray(options)?'select':'input');
      input.id=id;label.htmlFor=id; label.className='line';label.append(text);
      box.append(label);
      if(Array.isArray(options)){
        for(const [key,title] of options) input.add(new Option(title,key));
        input.value=value; label.append(input);
      }else if(options){
        const out=document.createElement('output');
        Object.assign(input,{type:'range',...options,value});
        out.textContent=input.value+(options.unit??'');
        input.oninput=()=>{out.textContent=input.value+(options.unit??'');};
        label.append(out);box.append(input);
      }else{
        input.type='checkbox';input.checked=value; label.append(input);
      }
      input.onchange=()=>change(data=>edit(data,input.type==='checkbox'?input.checked:input.type==='range'?Number(input.value):input.value));
      return input;
    }
    const s=scene.render;
    if(s.shading.model==='illustration'){
      control('history','笔触历史',s.stroke_history,(d,v)=>{
        d.render.stroke_history=v;
        if(!v && d.render.channel==='reprojection') d.render.channel='beauty';
      },{min:0,max:.9,step:.01});
    }
    if(scene.optics){
      if(scene.optics.media.length>1 && original?.optics?.media?.[1]?.absorption_per_m) {
        const pure=[.34,.0565,.00922];
        control('pure-water','介质 2 · 纯水吸收',scene.optics.media[1].absorption_per_m.every((x,i)=>Math.abs(x-pure[i])<1e-6),
          (d,v)=>d.optics.media[1].absorption_per_m=v?pure:structuredClone(original.optics.media[1].absorption_per_m));
      }
      for(const [key,title] of [['refraction','界面折射'],['absorption','介质吸收'],['decals_enabled','投影贴花']]){
        control(key,title,scene.optics[key],(d,v)=>d.optics[key]=v);
      }
      control('shadow-mode','透射阴影',scene.optics.shadow_mode,(d,v)=>d.optics.shadow_mode=v,
        [['caustics','焦散采样'],['straight','直线近似']]);
      control('probe','介质诊断',scene.optics.probe,(d,v)=>d.optics.probe=v,
        [['none','合成'],['fresnel','菲涅尔'],['direction','折射方向'],['transmittance','透过率'],['coverage','贴花覆盖']]);
      scene.optics.media.slice(0,2).forEach((m,i)=>control('medium-'+i,'介质 '+(i+1)+' 折射率',m.ior,
        (d,v)=>d.optics.media[i].ior=v,{min:1,max:2.5,step:.001}));
      control('interface-limit','界面次数上限',scene.optics.interface_limit,(d,v)=>d.optics.interface_limit=v,{min:1,max:32,step:1});
    }
    if(s.environment){
      const e=s.environment;
      const t=control('env-time','环境时间',e.time_s,()=>{},{min:0,max:Math.max(60,e.time_s),step:.01,unit:' s'});
      t.oninput=()=>time(+t.value);t.onchange=null;
      control('solar-elevation','日照仰角',Math.asin(scene.lighting.sun[1]/Math.hypot(...scene.lighting.sun))*180/Math.PI,
        (d,v)=>{const [x,,z]=d.lighting.sun;const a=v*Math.PI/180;const b=Math.atan2(z,x);
          d.lighting.sun=[Math.cos(b)*Math.cos(a),Math.sin(a),Math.sin(b)*Math.cos(a)];},
        {min:-8,max:89,step:.1,unit:'°'});
      for(const [key,title,max,step] of [['cloud_cover','云量',1,.01],['cloud_steps','云层积分步数',32,1],
        ['fog_per_m','雾消光 /m',.5,.001],['wave_strength','波幅系数',1,.01]]){
        control(key,title,e[key],(d,v)=>d.render.environment[key]=v,{min:0,max,step});
      }
      control('water','海面',e.water,(d,v)=>d.render.environment.water=v);
      for (const [axis,component] of ['R','G','B'].entries()) {
        control('absorption-'+component,component+' 吸收 /m',e.absorption_per_m[axis],
          (d,v)=>d.render.environment.absorption_per_m[axis]=v,{min:0,max:Math.max(1,e.absorption_per_m[axis]),step:.00001});
      }
    }
    if(stats().raster?.alpha_primitives) {
      control('alpha-layers','透明度与镂空',s.alpha_layers,(d,v)=>d.render.alpha_layers=v);
    }
    const roll=!!scene.launch_velocity;
    $('#trajectory').hidden=!roll;
    $('#scrubber').replaceChildren();
    const anchor=roll?$('#pause-roll'):$('#spin');
    anchor.before($('#launch'));
    if(scene.motion || roll){
      const now=lab.motion_tick;
      const tick=control('tick','定位物理步',now,()=>{},{min:0,max:Math.min(3600,Math.max(now,600,(scene.motion?.step_ticks??0)*9+300)),step:1});
      tick.onchange=()=>seek(+tick.value);
      if (roll) $('#scrubber').append(tick.previousElementSibling,tick);
    }
    if(scene.motion){
      control('breakable','允许挡板碎裂',scene.motion.fracture_impulse<1000,(d,v)=>d.motion.fracture_impulse=v ? 0.28 : 1000);
      control('cloth','围巾模拟',scene.motion.cloth,(d,v)=>d.motion.cloth=v);
      control('particles','冲击粒子上限',scene.motion.particles,(d,v)=>d.motion.particles=v,{min:0,max:96,step:1});
    }
    box.hidden=!box.childElementCount;
    box=$('#pipeline-controls');
    box.replaceChildren();
    if(s.path!=='forward') return;
    const policy=s.pipeline;
    const set=(key,label,options)=>control('pipe-'+key,label,policy[key],(d,v)=>{
      d.render.pipeline[key]=key==='tile'?Number(v):v;
    },options);
    const lights=scene.lighting.local;
    if(lights.length){
      set('lights', '灯光计算', [['all','全灯'],['tiled','Forward+'],['clustered','三维分簇']]);
      if(policy.lights!=='all'){
        set('tile','瓦片边长', [8,16,32].map(n=>[n,n+' px']));
        if(policy.lights==='clustered') set('slices','深度层数',{min:1,max:32,step:1});
        set('capacity','每格容量',{min:1,max:128,step:1});
      }
      set('local_shadows','局部阴影');
      selectedLamp=Math.min(selectedLamp,lights.length-1);
      const light=lights[selectedLamp];
      const selector=control('lamp','灯具',selectedLamp,null,lights.map((l,i)=>[i,l.id]));
      selector.onchange=()=>{selectedLamp=Number(selector.value);experiments();};
      const dimmer=control('lamp-cd','光强',light.candela,null,
        {min:0,max:Math.max(500,light.candela),step:0.1,unit:' cd'});
      dimmer.oninput=dimmer.onchange=()=>intensity(light.id,Number(dimmer.value));
      control('lamp-shadow','投射阴影',light.shadow,(d,v)=>d.lighting.local[selectedLamp].shadow=v);
      set('ambient_scale','环境光系数',{min:0,max:Math.max(1,policy.ambient_scale),step:0.001});
    }
    set('cache_shadows','复用阴影');
    set('schedule','调度', [['fixed','固定顺序'],['graph','帧图']]);
    set('store','附件', [['discard','按需保留'],['retain','全部保留']]);
    set('submission','绘制', [['direct','CPU 直接'],['indirect','GPU 间接']]);
    set('hide_instances','隐藏全部实例');
  }
  function controls() {
    styleControls();
    comparisons();
    const rows = scene.finishes;
    $('#materials').hidden = !rows.length;
    $('#parameters').replaceChildren();
    if (!rows.length) return;
    $('#finishes').checked = scene.render.finishes;
    picker.replaceChildren(...rows.map((row, i) => new Option(row.name, i)));
    picker.value = selected;
    picker.hidden = rows.length < 2;
    if (!scene.render.finishes) return;
    const f = rows[selected];
    // Keep the original tint available as the strength slider passes through zero.
    const initial = initialFinishes[selected];
    const color = f.sheen.some(Boolean) ? f.sheen : initial.sheen;
    const tint = color.map(v => v / (Math.max(...color) || 1));
    function slider(key, title, low = 0, high = 1, step = .01, unit = '', axis, layer = '') {
      const input = document.createElement('input');
      Object.assign(input, { type: 'range', min: low, max: high, step, id: (layer ? layer + '_' : '') + key + (axis ?? '') });
      if (layer) input.dataset.layer = layer;
      Object.assign(input.dataset, { param: key, unit });
      if (axis !== undefined) input.dataset.axis = axis;
      const label = document.createElement('label');
      label.className = 'line';
      label.htmlFor = input.id;
      const value = document.createElement('output');
      value.className = 'mono';
      label.append(title, value);
      input.oninput = () => {
        const v = Number(input.value);
        const current = scene.finishes[selected];
        const data = (layer ? current[layer] : current)[key];
        try {
          const newValue = key === 'sheen' ? tint.map(x => x * v) :
            axis === undefined ? v : data.map((x, i) => i === axis ? v : x);
          const change = { [key]: newValue };
          finish(selected, layer ? { [layer]: change } : change);
        } catch (e) { report(e); refreshSliders(); }
      };
      $('#parameters').append(label, input);
    }
    if (f.mirror) slider('mirror', '镜面反射', .01);
    for (const [layer, title] of [['skin','表皮'],['hair','发丝散射'],['cornea','角膜折射']]) {
      if (f[layer]) slider('weight',title,0,1,.01,'',undefined,layer);
    }
    if(f.skin) slider('oil','表皮油脂',0,1,.01,'',undefined,'skin');
    if(f.cornea) slider('iris_depth_mm','虹膜深度',3,4.5,.01,' mm',undefined,'cornea');
    if (f.skin) slider('melanin','黑色素占比',0,1,.001,'',undefined,'skin');
    if (f.hair) {
      for(let i=0;i<3;i++) slider('r_tt_trt',['R 反射','TT 透射','TRT 内反射'][i],0,1,.01,'',i,'hair');
      slider('tilt_degrees','毛鳞片倾角',0,10,.1,'°',undefined,'hair');
      for (let i=0;i<3;i++) slider('absorption_per_mm','RGB'[i]+' 吸收系数',0,100,.1,' /mm',i,'hair');
    }
    if (f.cornea) slider('pupil_mm','瞳孔直径',1,8,.1,' mm',undefined,'cornea');
    if (f.thin_transmission) {
      const t = f.thin_transmission;
      slider('weight', '背光透射', 0, 1, .01, '', undefined, 'thin_transmission');
      slider('thickness_mm', '薄片厚度', 0, Math.max(4, t.thickness_mm), .01, ' mm', undefined, 'thin_transmission');
      for (let i = 0; i < 3; i++) {
        slider('extinction_per_mm', 'RGB'[i] + ' 消光系数', 0,
          Math.max(6, t.extinction_per_mm[i]), .001, ' /mm', i, 'thin_transmission');
      }
    }
    if (f.diffuse_roughness || initial.diffuse_roughness) {
      slider('diffuse_roughness', '漫反射粗糙度');
    }
    if (f.varnish || f.coat || f.flakes || initial.coat || initial.flakes) {
      slider('coat', f.varnish ? '清漆覆盖率' : '清漆强度');
      slider('coat_roughness', '清漆粗糙度', 0, 1, .001);
    }
    if (f.varnish) {
      slider('thickness_um', '涂层厚度', 0, 1000, 1, ' µm', undefined, 'varnish');
      for (let i = 0; i < 3; i++) {
        slider('absorption_per_mm', 'RGB'[i] + ' 吸收系数', 0, 100, .01, ' /mm', i, 'varnish');
      }
      if (f.varnish.texture !== null) {
        slider('map_strength', '覆盖与厚度遮罩', 0, 1, .01, '', undefined, 'varnish');
        slider('normal_scale', '顶层法线强度', 0, 2, .01, '', undefined, 'varnish');
        slider('rotation', '顶层旋转', -6.284, 6.284, .001, ' rad', undefined, 'varnish');
      }
      if (f.varnish.base_rotation || f.varnish.base_scale !== 1 ||
          initial.varnish?.base_rotation || (initial.varnish && initial.varnish.base_scale !== 1)) {
        slider('base_scale', '底层法线强度', 0, 2, .01, '', undefined, 'varnish');
        slider('base_rotation', '底层旋转', -6.284, 6.284, .001, ' rad', undefined, 'varnish');
      }
    }
    if (f.flakes || initial.flakes) {
      slider('flakes', '金属闪片');
      slider('flake_density', '闪片密度', 1, 4096, 1);
    }
    if (f.iridescence || initial.iridescence) {
      slider('film_nm', '膜厚', 0, 2000, 1, ' nm');
      slider('film_ior', '薄膜折射率', 1, 3);
      slider('iridescence', '干涉强度');
    }
    if (tint.some(Boolean) || f.weave || f.anisotropy || initial.weave || initial.anisotropy) {
      if (tint.some(Boolean)) {
        slider('sheen', '绒光强度');
        slider('sheen_roughness', '绒光粗糙度');
      }
      slider('weave', '经纬起伏');
      slider('anisotropy', '各向异性');
      slider('rotation', '切线旋转', -6.284, 6.284, .001, ' rad');
    }
    if (f.subsurface) {
      slider('ior', '介质折射率', 1, 3);
      slider('subsurface', '散射权重', .01);
      for (let i = 0; i < 3; i++) slider('diffusion_mm', 'RGB'[i] + ' 扩散距离', .001,
        Math.max(100, f.diffusion_mm[i]), .001, ' mm', i);
    }
    if (!$('#parameters').children.length) slider('ior', '介质折射率', 1, 3);
    refreshSliders();
  }
  picker.onchange = () => { selected = Number(picker.value); controls(); };
  $('#finishes').onchange = () => {
    const data = config();
    data.render.finishes = $('#finishes').checked;
    try { showScene(data, currentBytes, true); } catch (e) { report(e); controls(); }
  };

  function showScene(file, bytes, preserveSelection = false, hdr = currentHdr) {
    lab.load(JSON.stringify(file), bytes, hdr);
    refreshScene(bytes,preserveSelection,hdr);
  }

  function refreshScene(bytes,preserveSelection,hdr) {
    currentHdr=hdr;
    if (!preserveSelection) previousIbl=undefined;
    watchDevice();
    currentBytes = bytes;
    scene = config();
    // Only cache successfully decoded built-in assets, never user-supplied bytes.
    if (bundledMaps.has(hdr)) assets.set(scene.render.ibl.source.file,hdr);
    if (!preserveSelection) {
      previousArt = undefined;
      initialFinishes = structuredClone(scene.finishes);
      selected = 0;
      selectedLamp = 0;
      $('#pipeline-panel').open = !!scene.lighting.local.length;
    }
    controls();
    iblControls();
    experiments();
    spin(false);
    last = 0;
    $('#error').hidden = true;
    $('fieldset').disabled = false;
    $('#export').disabled = false;
    $('#title').textContent = scene.title;
    const index = demos.indexOf(scene.id);
    $('#scene-id').textContent = (index >= 0 ? String(index + 1).padStart(2, '0') + ' / ' : '') + scene.id.toUpperCase();
    $('#description').textContent = scene.description;
    $('#backend').textContent = 'WebGPU';
    for (const b of all('[data-demo]')) {
      b.disabled = false;
      b.setAttribute('aria-pressed', String(b.dataset.demo === scene.id));
    }
    const r = scene.render;
    const reference = r.path === 'reference';
    for (const b of all('[data-path]')) {
      b.setAttribute('aria-pressed', String(b.dataset.path === r.path));
      b.disabled = b.dataset.path === 'forward' ? !!scene.optics :
        (!!scene.lighting.local.length || !!scene.motion || !!r.ibl || !!r.environment || !!r.eye_offset_m || r.shading.model !== 'standard' || !!scene.model || scene.finishes.length > 0 || scene.geometry.spheres.length + scene.geometry.blocks.length > 32);
      b.title = b.disabled && scene.optics ? '嵌套介质使用解析路径' : b.disabled ? '路径追踪仅支持无扩展材质的最多 32 个解析图元，暂不支持 GLB' : '';
    }
    const summary=stats();
    for (const b of all('[data-mode]')) {
      if (b.dataset.mode==='probe_weight') b.hidden=!summary.ibl?.probes;
      if (iblChannels.includes(b.dataset.mode)) b.hidden=!summary.ibl?.active;
      if (['light_count','local_visibility','local_lux'].includes(b.dataset.mode)) b.hidden = !scene.lighting.local.length;
      b.disabled = (reference && forwardOnly.includes(b.dataset.mode)) || (b.dataset.mode==='reprojection' && !r.stroke_history);
    }
    $('#sampling').hidden = !reference;
    $('#metrics').hidden = reference;
    const raster = summary.raster;
    $('#metrics').textContent = raster ? raster.triangles.toLocaleString('en-US') + ' 三角形 · ' +
      raster.opaque_draws + ' 次主绘制' +
      (raster.blended_draws?' · 混合 +'+raster.blended_draws:'') +
      (raster.environment_draws?(r.ibl?' · HDR 环境 +1':' · 天空与波面 +1'):'') +
      (raster.mirror_draws ? ' · 镜像 +' + raster.mirror_draws : '') +
      (raster.contour_passes ? ' · 轮廓 +1' : '') +
      (raster.diffusion_passes ? ' · 扩散 +' + raster.diffusion_passes : '') : '';
    $('#limit').textContent = r.samples;
    $('progress').max = r.samples;
    $('#launch').hidden = !scene.physics;
    $('#launch').textContent=scene.motion?'播放过桥':scene.launch_velocity?'回放滚动':'弹起刚体';
    $('#spin').hidden = scene.physics;
    $('#command').textContent = './xd render ' + (index < 0 ? scene.id + '.json' : scene.id) +
      (reference ? ' --set \'/render/path="reference"\'' : '') + (r.finishes ? '' : ' --set /render/finishes=false') + ' --out frame.png';
    size(r.width, r.height);
    updateDisplay(r.channel, r.exposure, r.smooth);
  }
  async function read(url) {
    const response = await fetch(url);
    if (!response.ok) throw Error(url + ' · HTTP ' + response.status);
    return response;
  }
  async function load(input, options = {}) {
    const id = ++requestId;
    if (typeof input === 'string' && !demos.includes(input)) throw Error('unknown scene ' + input);
    // Callers can recycle or transfer the buffer as soon as load returns its promise.
    const external = options.glb;
    if (options.hdr!=null && (!(options.hdr instanceof Uint8Array) || !options.hdr.byteLength || options.hdr.byteLength>maxHdr)) {
      throw Error('expected non-empty HDR as Uint8Array up to 16 MiB');
    }
    const supplied=options.hdr==null?null:new Uint8Array(options.hdr);
    if (external != null && (!(external instanceof Uint8Array) || external.byteLength > 32 * 1024 * 1024)) {
      throw Error('expected GLB as Uint8Array up to 32 MiB');
    }
    let bytes = external == null ? new Uint8Array() : new Uint8Array(external);
    const data = typeof input === 'string' ? await (await read(configUrl(input))).json() : structuredClone(input);
    if (options.finishes !== undefined) data.render.finishes = options.finishes;
    if (options.shading) {
      data.render.shading=structuredClone(options.shading);
      if(options.shading.model!=='illustration') data.render.stroke_history=0;
    }
    if (options.path) data.render.path = options.path;
    if (options.channel) data.render.channel = options.channel;
    if (data.model && external == null) {
      if (!/^[a-zA-Z0-9_.-]+\.glb$/.test(data.model)) throw Error('expected adjacent .glb filename');
      if (!assets.has(data.model)) {
        const response = await read('./scenes/' + data.model);
        assets.set(data.model, new Uint8Array(await response.arrayBuffer()));
      }
      bytes = assets.get(data.model);
    }
    const hdr=await panorama(data.render.ibl?.source,supplied);
    if (recovering) await recovering;
    if (id !== requestId) throw Error('load superseded');
    showScene(data, bytes, false, hdr);
    originalHdr=hdr;
    original = structuredClone(data);
    if(data.optics) experiments();
    return config();
  }
  function orbit(dx, dy, zoom = 0) {
    if (spinning) spin(false);
    lab.orbit(dx, dy, zoom);
    schedule();
  }
  function pauseRoll() {
    lab.pause_roll();
    updateTick();
    schedule();
  }
  function launch() {
    if(!lab.moving && stats().physics_ticks){
      if (scene.motion) showScene(config(),currentBytes,true);
      else if (scene.launch_velocity) seek(0);
    }
    lab.launch();schedule();
  }
  function reset() { ++requestId; showScene(original, currentBytes, false, originalHdr); }
  function display(channel, exposure = scene.render.exposure, filter = scene.render.smooth) {
    updateDisplay(channel, exposure, filter);
  }
  function idle(timeout = 30000) {
    return new Promise((resolve, reject) => {
      const start = performance.now();
      function check() {
        if (stopped) return reject(Error('renderer stopped'));
        if (!queued) return resolve(stats());
        if (performance.now() - start > timeout) return reject(Error('renderer still active'));
        requestAnimationFrame(check);
      }
      check();
    });
  }
  function report(error) {
    $('#error').textContent = String(error);
    $('#error').hidden = false;
  }
  for (const b of all('[data-demo]')) b.onclick = async () => {
    try {
      await load(b.dataset.demo);
      history.replaceState(null, '', '?scene=' + scene.id);
    } catch (e) { report(e); }
  };
  for (const b of all('[data-path]')) b.onclick = () => {
    const data = config();
    if (data.render.path === b.dataset.path) return;
    data.render.path = b.dataset.path;
    if (b.dataset.path === 'reference') delete data.render.pipeline;
    if (forwardOnly.includes(data.render.channel)) data.render.channel = 'beauty';
    showScene(data, currentBytes);
  };
  for (const b of all('[data-mode]')) b.onclick = () => display(b.dataset.mode);
  ev.oninput = smooth.onchange = () => display(scene.render.channel, Number(ev.value), smooth.checked);
  scale.onchange = () => {
    try { size(Number(scale.value), Math.round(scale.value * canvas.height / canvas.width)); }
    catch (e) { scale.value = canvas.width; report(e); }
  };
  $('#reset').onclick = reset;
  $('#launch').onclick = launch;
  $('#pause-roll').onclick=pauseRoll;
  for(const b of all('[data-probe-view]')) b.onclick=()=>display(b.dataset.probeView);
  $('#spin').onclick = () => spin(!spinning);
  $('#export').onclick = () => {
    const a = document.createElement('a');
    a.download = scene.id + '.json';
    a.href = URL.createObjectURL(new Blob([JSON.stringify(config(), null, 2)], { type: 'application/json' }));
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  };
  let pointer;
  canvas.onpointerdown = e => {
    if (!e.isPrimary) return;
    canvas.setPointerCapture(e.pointerId);
    pointer = [e.clientX, e.clientY];
  };
  canvas.onpointermove = e => {
    if (!pointer || !canvas.hasPointerCapture(e.pointerId)) return;
    orbit((pointer[0] - e.clientX) * 0.006, (e.clientY - pointer[1]) * 0.005, 0);
    pointer = [e.clientX, e.clientY];
  };
  canvas.onlostpointercapture = () => { pointer = undefined; };
  canvas.addEventListener('wheel', e => {
    e.preventDefault();
    orbit(0, 0, Math.sign(e.deltaY)*Math.min(.21,scene.camera.distance*.08));
  }, { passive: false });
  canvas.onkeydown = e => {
    const zoom=Math.min(.25,scene.camera.distance*.08);
    const delta = { ArrowUp: [0, .07, 0], ArrowDown: [0, -.07, 0], ArrowLeft: [-.07, 0, 0],
      ArrowRight: [.07, 0, 0], '+': [0, 0, -zoom], '=': [0, 0, -zoom], '-': [0, 0, zoom] }[e.key];
    if (delta) { e.preventDefault(); orbit(...delta); }
  };
  const query = new URLSearchParams(location.search);
  try {
    await load(query.get('scene') || 'studio', { shading: query.get('shading') === 'standard' ? { model: 'standard' } : undefined, path: query.get('path'), channel: query.get('channel'), finishes: query.get('finishes') === 'off' ? false : undefined });
    if (query.has('preset')) preset(query.get('preset'));
    if(query.has('tick')) seek(Number(query.get('tick')));
  } catch (error) {
    await load('studio');
    report(error);
  }
  async function roadmap(id) {
    const plan = await (await read('./roadmap.json')).json();
    if (id === undefined) return plan;
    const task = plan.tasks.find(t => t.id === id);
    if (!task) throw Error('unknown roadmap task ' + id);
    return task;
  }
  window.xd = Object.freeze({ roadmap, version: 1, list: () => [...demos], load, config, stats, resize: size,
    device, recover, features: async () => structuredClone(catalog), preset,
    ibl, probes, intensity, time, seek, waterHeight: (x,z)=>lab.water_height(x,z), finish, shading, display, orbit, spin, launch, pauseRoll, idle, reset });
}
main().catch(fallback);
