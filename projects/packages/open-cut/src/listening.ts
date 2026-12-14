import { readFileSync } from 'node:fs';
import { basename } from 'node:path';

/** Bundle existing renders for synchronized offline listening, without a server.
 * Each source starts once on the same Web Audio clock. Switches only move gain. */
export function listeningPage(files: string[]): string {
    if (files.length < 2) throw new Error('Supply two or more equal-length WAV takes');
    const takes = files.map(file => {
        const wav = readFileSync(file);
        if (wav.toString('ascii', 0, 4) !== 'RIFF' || wav.toString('ascii', 8, 12) !== 'WAVE') {
            throw new Error(`Expected a WAV file: ${file}`);
        }
        return { label: basename(file, '.wav'), data: wav.toString('base64') };
    });
    return `<!doctype html><html lang="zh-CN"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>OpenCut · 同步听审</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#151618;color:#f2ecdf;font:16px/1.5 system-ui,sans-serif}
main{width:min(900px,92%);margin:7vh auto}header,section,footer{display:flex;align-items:center;gap:12px;flex-wrap:wrap}
header{justify-content:space-between;font:13px monospace;letter-spacing:.14em;color:#b7b8b6}
h1{font-size:clamp(27px,5vw,50px);line-height:1.12;margin:40px 0 15px;overflow-wrap:anywhere}
p,small{color:#a5a6a4}button,textarea{font:inherit;color:inherit;border-radius:8px;border:1px solid #414347;background:#222427;padding:12px 18px}
button{cursor:pointer}button:hover{border-color:#f4bb71}button[aria-pressed=true],#play{background:#ffbd68;color:#181619;border-color:transparent}
button:disabled{opacity:.4}canvas{width:100%;height:155px;display:block;margin:25px 0 0;background:#1c1e21}
input{width:100%;margin:0 0 18px;accent-color:#ffbd68}#time{font:16px monospace;margin-right:auto}
#takes{margin:26px 0}footer{margin-top:30px}textarea{width:100%;resize:vertical;padding:16px}small{flex:1}
</style><main><header><b>OPENCUT　/　LISTEN</b><span>同步听审</span></header>
<h1 id="label">正在读取音轨</h1><p id="info" role="status">准备就绪后，按空格播放，数字键切换版本。</p>
<canvas width="1600" height="310"></canvas><input aria-label="播放位置" type="range" min="0" max="1" step=".001" value="0">
<section><button id="play" disabled>播放</button><span id="time"></span><button id="mono" aria-pressed="false">单声道</button><button id="blind" aria-pressed="false">随机盲听</button></section>
<section id="takes"></section><textarea rows="3" aria-label="听审记录" placeholder="写下听到变化的时刻、设备和偏好，也可以记录无偏好。"></textarea>
<footer><button id="mark">插入时间点</button><button id="save">保存记录</button><small>整段循环播放。切换时保留当前位置，时间从片段起点算起。</small></footer></main>
<script>
const takes=${JSON.stringify(takes).replaceAll('<', '\\u003c')};
const $=id=>document.getElementById(id),slider=document.querySelector('input'),note=document.querySelector('textarea');
const ctx=new AudioContext(),output=ctx.createGain(),canvas=document.querySelector('canvas'),pen=canvas.getContext('2d');
output.connect(ctx.destination);
let chosen=0,offset=0,started=0,playing=false,blind=false,length=0,order=takes.map((_,i)=>i),sources=[];
function position(){return playing?(Math.max(0,ctx.currentTime-started)+offset)%length:offset}
function tick(){
 const t=position();slider.value=t;$('time').textContent=t.toFixed(2)+' / '+length.toFixed(2)+' s';
 requestAnimationFrame(tick)
}
function draw(){
 canvas.style.visibility=blind?'hidden':'visible';
 const wave=takes[chosen].wave;
 pen.clearRect(0,0,1600,310);pen.fillStyle='#ffbd68';
 wave.forEach((peak,i)=>pen.fillRect(i*4,155-peak*150,2,Math.max(1,peak*300)))
}
function select(i){
 chosen=i;
 takes.forEach((t,j)=>{t.gain.gain.setTargetAtTime(i===j?1:0,ctx.currentTime,.004)});
 $('label').textContent=blind?'试听 '+(order.indexOf(i)+1):takes[i].label;
 $('takes').replaceChildren(...order.map((j,k)=>{
 const b=document.createElement('button');b.textContent=(k+1)+'　'+(blind?'试听':takes[j].label);
 b.setAttribute('aria-pressed',String(i===j));b.onclick=()=>select(j);return b}));
 draw()
}
function stop(){offset=position();playing=false;sources.forEach(s=>s.stop());sources=[];$('play').textContent='播放'}
function start(){
 started=ctx.currentTime+.025;
 sources=takes.map(t=>{const s=ctx.createBufferSource();s.buffer=t.buffer;s.loop=true;s.connect(t.gain);s.start(started,offset);return s});
 playing=true;$('play').textContent='暂停'
}
$('play').onclick=async()=>{await ctx.resume();if(playing)stop();else start()};
slider.oninput=()=>{const run=playing,next=Number(slider.value);stop();offset=next%length;if(run)start()};
$('mono').onclick=()=>{const mono=output.channelCountMode!=='explicit';output.channelCount=mono?1:2;output.channelCountMode=mono?'explicit':'max';$('mono').setAttribute('aria-pressed',String(mono))};
$('blind').onclick=()=>{
 if(!length)return;
 blind=!blind;$('blind').setAttribute('aria-pressed',String(blind));$('blind').textContent=blind?'揭晓版本':'随机盲听';
 if(blind){if(playing)stop();for(let i=order.length-1;i>0;i--){const j=Math.floor(Math.random()*(i+1));[order[i],order[j]]=[order[j],order[i]]}select(order[0])}
 else select(chosen)
};
$('mark').onclick=()=>{note.value+=position().toFixed(2)+' s　'+$('label').textContent+'　';note.focus()};
$('save').onclick=()=>{const key=order.map((i,k)=>(k+1)+' '+takes[i].label).join('\\n');
 const link=document.createElement('a');link.href=URL.createObjectURL(new Blob([note.value,'\\n\\n',key],{type:'text/plain'}));
 link.download='review.txt';link.click();setTimeout(()=>URL.revokeObjectURL(link.href),1000)};
document.onkeydown=e=>{if(!length||e.target===note||e.altKey||e.metaKey||e.ctrlKey)return;
 if(e.code==='Space'){e.preventDefault();$('play').click()}else if(order[Number(e.key)-1]!==undefined)select(order[Number(e.key)-1])};
async function load(){
 for(const [i,t] of takes.entries()){
 t.buffer=await ctx.decodeAudioData(Uint8Array.from(atob(t.data),c=>c.charCodeAt(0)).buffer);delete t.data;
 if(t.buffer.length!==takes[0].buffer.length)throw Error('音轨长度不一致，无法同步');
 t.gain=ctx.createGain();t.gain.gain.value=i===0?1:0;t.gain.connect(output);
 t.wave=new Float32Array(400);
 for(let c=0;c<t.buffer.numberOfChannels;c++){const data=t.buffer.getChannelData(c);
 for(let j=0;j<data.length;j++){const k=Math.floor(j*400/data.length);t.wave[k]=Math.max(t.wave[k],Math.abs(data[j]))}}
 }
 length=takes[0].buffer.duration;slider.max=length;select(0);$('play').disabled=false;tick();
 $('info').textContent='空格播放或暂停，数字键切换版本。拖动波形下方的进度条定位。'
}
load().catch(e=>{$('label').textContent='无法开始听审';$('info').textContent=e.message})
</script></html>`;
}
