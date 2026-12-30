// Both eyes are composited in one operation. A late file decode cannot replace a newer request.
const $ = id => document.getElementById(id);
const canvas = $('screen');
const ctx = canvas.getContext('2d', {alpha:false});
const poster = new Image();
poster.src = './preview/crossing.png';
const names = {beauty:'合成',depth_meters:'深度（米）',motion:'运动向量',normal:'法线',object_id:'物体编号',direct:'直接光',reprojection:'历史有效性'};
let source, selection=0, pending=0, current=0, playing=false, epoch=0, base=0, busy=false;
let frames=[], localURL, video, signals=[];
const rate = () => Number($('speed').value);
function release(){
  for(const frame of frames) frame.close?.();
  frames=[];
}
function stop(){
  playing=false;
  video?.pause();
  $('play').textContent='播放';
}
function clear(){
  stop();release();pending++;selection++;busy=false;
  if(video){video.removeAttribute('src');video.load();video=null;}
  if(localURL){URL.revokeObjectURL(localURL);localURL=null;}
  signals=[];source=null;current=0;
  $('events').replaceChildren();$('status').textContent='读取中…';
  return selection;
}
function fallback(reason){
  clear();
  $('format').textContent='静态图';
  $('status').textContent=reason+'，已显示过桥信使海报。';
  $('shot').textContent='离线预览';
  $('clock').textContent=$('stamp').textContent=$('count').textContent='';
  for(const id of ['play','prev','next','cursor','view','speed','layer','trail']) $(id).disabled=true;
  canvas.width=960;canvas.height=600;
  if(poster.naturalWidth) ctx.drawImage(poster,0,0,960,600);
}
function draw(){
  if(!source || (!video && !frames.length)) return;
  const pair=$('view').value==='pair';
  const w=source.width,h=source.height;
  const views=pair?['L','R']:[$('view').value];
  if(canvas.width!==views.length*w || canvas.height!==h){
    canvas.width=views.length*w;canvas.height=h;
  }
  const time=current/source.fps;
  const number=String(current+1).padStart(3,'0');
  const step=source.ticks?.[current];
  $('cursor').value=current;
  $('count').textContent=number+' / '+source.count;
  $('stamp').textContent=step===undefined?'媒体时间':'物理步 '+step;
  $('clock').textContent=(video?video.currentTime:time).toFixed(3)+' s';
  for(let k=0;k<views.length;k++){
    const right=views[k]==='R';
    ctx.save();ctx.translate(k*w,0);ctx.beginPath();ctx.rect(0,0,w,h);ctx.clip();
    if(video) ctx.drawImage(video,right?w:0,0,w,h,0,0,w,h);
    else ctx.drawImage(frames[+right],0,0,w,h);
    const s=w/960;
    ctx.scale(s,s);
    const bottom=h/s-21;
    // The trace is an x/y orthographic chart in metres, separate from perspective.
    if(signals.length && $('trail').checked){
      ctx.save();ctx.translate(760,bottom-98);ctx.fillStyle='#0d1829cf';ctx.fillRect(0,0,178,98);
      ctx.beginPath();ctx.rect(7,7,164,84);ctx.clip();
      ctx.font='15px sans-serif';ctx.fillStyle='#e3f0f0';ctx.fillText('球心   X / Y',9,22);
      const trail=signals.slice(Math.max(0,current-36),current+1);
      const x=v=>89+v[0]*29, y=v=>81-v[1]*30;
      ctx.beginPath();
      for(const p of trail) ctx.lineTo(x(p),y(p));
      ctx.strokeStyle='#ffc758';ctx.lineWidth=2;ctx.stroke();
      const p=trail.at(-1);
      const light=ctx.createRadialGradient(x(p)-2,y(p)-3,0,x(p),y(p),7);
      light.addColorStop(0,'#fff3ab');light.addColorStop(1,'#ff6633');
      ctx.fillStyle=light;ctx.beginPath();ctx.arc(x(p),y(p),7,0,Math.PI*2);ctx.fill();ctx.restore();
    }
    if($('show-text').checked && $('caption').value){
      ctx.font='500 25px system-ui,sans-serif';ctx.textBaseline='middle';
      const line=$('caption').value;
      const width=Math.min(620,ctx.measureText(line).width);
      ctx.fillStyle='#0a0e15cc';ctx.fillRect(22,bottom-47,width+36,47);
      ctx.fillStyle='#fcfaf4';ctx.textAlign='center';ctx.direction='inherit';
      ctx.fillText(line,40+width/2,bottom-24,620);
    }
    ctx.restore();
  }
}
function setup(data){
  source=data;
  for(const id of ['play','prev','next','cursor','view','speed','layer','trail']) $(id).disabled=false;
  $('shot').textContent=data.title;
  $('format').textContent=data.width+' × '+data.height+(data.stereo?'  /  双眼':'  /  单视图');
  $('caption').value=data.title;
  $('view').value='L';
  $('view').options[0].textContent=data.stereo?'左眼':'单视图';
  $('view').disabled=!data.stereo;
  $('layer').replaceChildren(...data.channels.map(c=>new Option(names[c]||c,c)));
  if(data.channels.includes('beauty')) $('layer').value='beauty';
  $('layer').disabled=data.channels.length<2;
  $('cursor').max=data.count-1;
  $('trail').disabled=!signals.length;
  $('status').textContent=data.info;
  if(signals.length){
    for(const [name,tick] of data.markers){
      const index=data.ticks.findIndex(n=>n>=tick);
      if(index<0||tick<data.ticks[0]) continue;
      const b=document.createElement('button');
      b.textContent=name+'  ·  '+tick;
      b.onclick=()=>seek(index);
      $('events').append(b);
    }
  }
}
async function seek(n,auto=false){
  if(!auto) stop();
  if(!source) return;
  const i=Math.min(source.count-1,Math.max(0,n));
  if(video){
    video.currentTime=Math.min(video.duration,(i+.1)/source.fps);
    return;
  }
  const token=++pending;
  busy=true;
  const photos=[];
  try{
    for(const track of source.tracks.filter(t=>t.channel===$('layer').value)){
      const file=source.files.get(track.frames[i].stem+'.png');
      if(!file) throw Error('缺少帧文件');
      const bitmap=await createImageBitmap(file);
      photos.push(bitmap);
      if(bitmap.width!==source?.width||bitmap.height!==source?.height) throw Error('尺寸不符');
      if(token!==pending) return;
    }
    release();frames=photos.splice(0);current=i;draw();
  }catch(e){if(token===pending) fallback(String(e));}
  finally{for(const bitmap of photos) bitmap.close();if(token===pending) busy=false;}
}
function markers(motion){
  const hit=motion?.events?.find(e=>e.objects.some(x=>x.startsWith('foot:')));
  const points=[];
  if(hit) points.push(['触球',hit.tick]);
  if(motion?.fracture_tick) points.push(['破板',motion.fracture_tick]);
  return points;
}
async function folder(input){
  const token=clear();
  try{
    const files=new Map(Array.from(input,f=>[f.name,f]));
    const take=JSON.parse(await files.get('take.json').text());
    if(token!==selection) return;
    const {width,height}=take.source.render;
    const count=take.frames;
    const stereo=take.ipd_mm>0;
    const tracks=take.tracks.slice().sort((a,b)=>a.eye.localeCompare(b.eye));
    const channels=[...new Set(tracks.map(t=>t.channel))];
    const first=tracks[0].frames;
    const ticks=first.map(f=>f.tick);
    if(take.version!==1 || ![30,60,120].includes(take.fps)||!Number.isInteger(count)||count<1||count>3601||
        width*height>4194304||ticks.some((t,i)=>t!==ticks[0]+i*120/take.fps)||
        channels.some(c=>tracks.filter(t=>t.channel===c).map(t=>t.eye).join()!==(stereo?'L,R':'C'))||
        tracks.some(t=>t.frames.length!==count || t.frames.some((f,i)=>f.tick!==ticks[i] || !files.has(f.stem+'.png'))))
      throw Error('分层缺失或视图不同步');
    if(first.every(f=>Array.isArray(f.motion?.ball))) signals=first.map(f=>f.motion.ball);
    setup({width,height,count,ticks,stereo,tracks,files,channels,fps:take.fps,title:take.source.title,
      markers:markers(first.at(-1).motion),info:take.fps+' fps · 帧序列 · SDR 预览'});
    await seek(0);
  }catch(e){if(token===selection) fallback('无法读取序列');}
}
async function movie(file){
  const token=clear();
  let demo,clip=file;
  if(!file){
    try{
      // Local static servers may ignore byte range requests. The small bundled
      // take must also support random access from such servers.
      [demo,clip]=await Promise.all([
        fetch('./preview/motion.json').then(r=>r.json()),
        fetch('./preview/crossing.webm').then(r=>r.blob())
      ]);
    }
    catch{if(token===selection) fallback('无法读取示例时间线');return;}
  }
  if(token!==selection) return;
  const v=document.createElement('video');
  v.muted=true;v.playsInline=true;v.preload='auto';video=v;
  v.onerror=()=>{if(token===selection) fallback('当前浏览器无法解码');};
  v.onloadeddata=()=>{
    if(token!==selection) return;
    if(!Number.isFinite(v.duration) || !v.videoWidth || v.videoWidth*v.videoHeight>16777216) {fallback('视频尺寸或时间不可用');return;}
    if(demo) signals=demo.ball;
    setup({width:v.videoWidth/(demo?2:1),height:v.videoHeight,stereo:!!demo,count:demo?.tick.length||Math.ceil(v.duration*30),
      fps:30,channels:['beauty'],ticks:demo?.tick,title:file?.name||'过桥信使',markers:demo?.markers,
      info:demo?'30 fps · 双眼同步 · 眼距 64 mm · 在同一视频帧解码两眼':'本地视频 · 以 1/30 秒定位，实际画面由解码器决定'});
    draw();
  };
  v.onseeked=()=>{if(v===video && source){current=Math.min(source.count-1,Math.floor(v.currentTime*30+.001));draw();}};
  v.onended=()=>{if(v===video)stop();};
  localURL=URL.createObjectURL(clip);v.src=localURL;
}
function run(t){
  if(!playing||!source)return;
  if(video){
    if(video.readyState>=2 && !video.seeking){current=Math.min(source.count-1,Math.floor(video.currentTime*30));draw();}
  }else if(!busy){
    const i=base+Math.floor((t-epoch)*rate()*source.fps/1000);
    if(i>=source.count){stop();seek(source.count-1);return;}
    if(i!==current) seek(i,true);
  }
  requestAnimationFrame(run);
}
$('play').onclick=async()=>{
  if(playing){stop();return;}
  if(!source)return;
  if(current===source.count-1) await seek(0);
  base=current;epoch=performance.now();playing=true;$('play').textContent='暂停';
  if(video){video.playbackRate=rate();try{await video.play();}catch{stop();return;}}
  requestAnimationFrame(run);
};
$('prev').onclick=()=>seek(current-1);
$('next').onclick=()=>seek(current+1);
$('cursor').oninput=e=>seek(Number(e.target.value));
$('speed').onchange=()=>{if(video)video.playbackRate=rate();base=current;epoch=performance.now();};
$('view').onchange=draw;
$('layer').onchange=()=>seek(current);
for(const id of ['caption','show-text','trail']) $(id).oninput=draw;
$('demo').onclick=()=>movie();
$('dir-btn').onclick=()=>$('folder').click();
$('movie-btn').onclick=()=>$('movie').click();
$('folder').onchange=e=>folder(e.target.files);
$('movie').onchange=e=>movie(e.target.files[0]);
window.review=Object.freeze({folder,movie,seek,stop,state:()=>({playing,current,loaded:!!source})});
movie();
