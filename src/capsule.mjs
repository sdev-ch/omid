// SDEV / AIO · SPDX-License-Identifier: AGPL-3.0-only
// ØMP Capsule 1: local carrier codecs. Not an authentication or encryption layer.
import {MAX_CODE} from './protocol.mjs';
const enc=new TextEncoder(),dec=new TextDecoder('utf-8',{fatal:true});
const MAGIC=enc.encode('OMCAP001'),HEADER=49;
const valid=s=>typeof s==='string'&&s.length<=MAX_CODE&&/^OMP1\.[A-Za-z0-9_-]+$/.test(s);
async function hash(data){return new Uint8Array(await crypto.subtle.digest('SHA-256',data));}
const equal=(a,b)=>a.length===b.length&&a.every((v,i)=>v===b[i]);
async function collect(stream,max){
 const reader=stream.getReader(),chunks=[];let n=0;
 try{for(;;){const {done,value}=await reader.read();if(done)break;n+=value.length;if(n>max){await reader.cancel();throw Error('capsule size');}chunks.push(value);}}
 finally{reader.releaseLock();}
 const out=new Uint8Array(n);let at=0;for(const chunk of chunks){out.set(chunk,at);at+=chunk.length;}return out;
}
export async function pack(code){
 if(!valid(code))throw Error('capsule invitation');
 const plain=enc.encode(code);let payload=plain,flag=0;
 if(typeof CompressionStream==='function'){
  const compressed=await collect(new Blob([plain]).stream().pipeThrough(new CompressionStream('gzip')),MAX_CODE+1024);
  if(compressed.length<plain.length){payload=compressed;flag=1;}
 }
 const out=new Uint8Array(HEADER+payload.length),v=new DataView(out.buffer);
 out.set(MAGIC);out[8]=flag;v.setUint32(9,payload.length);v.setUint32(13,plain.length);out.set(await hash(plain),17);out.set(payload,HEADER);
 return out;
}
function bounds(header,max){
 if(header.length<HEADER||!equal(header.subarray(0,8),MAGIC)||header[8]>1)throw Error('capsule header');
 const v=new DataView(header.buffer,header.byteOffset,header.byteLength),n=v.getUint32(9),raw=v.getUint32(13);
 if(!n||!raw||raw>MAX_CODE||n>MAX_CODE||n+HEADER>max||(!header[8]&&n!==raw))throw Error('capsule bounds');
 return {n,raw};
}
export async function unpack(packet){
 const {n,raw}=bounds(packet,MAX_CODE+HEADER);
 if(packet.length!==HEADER+n)throw Error('capsule length');
 const payload=packet.subarray(HEADER);
 const plain=packet[8]===1?await collect(new Blob([payload]).stream().pipeThrough(new DecompressionStream('gzip')),raw):payload;
 if(plain.length!==raw||!equal(await hash(plain),packet.subarray(17,49)))throw Error('capsule integrity');
 const code=dec.decode(plain);if(!valid(code))throw Error('capsule invitation');return code;
}
// Visual profile: four chromatic symbols, four cells per byte. The image
// visibly declares itself an invitation. Exact lossless PNG file import only.
export const VISUAL_SIZE=1024,VISUAL_MAX=12960;
const X=32,Y=128,CELL=4,COLS=240,ROWS=216;
const PALETTE=[[16,17,28],[75,60,200],[169,156,255],[233,229,255]];
export function visualCells(packet){
 if(packet.length>VISUAL_MAX)throw Error('visual capacity');
 bounds(packet,VISUAL_MAX);
 const cells=new Uint8Array(COLS*ROWS);
 for(let i=0;i<cells.length;i++)cells[i]=(i*13+Math.floor(i/COLS)*7)%4;
 for(let i=0;i<packet.length;i++)for(let s=0;s<4;s++)cells[i*4+s]=(packet[i]>>(6-2*s))&3;
 return cells;
}
export function readVisualCells(cells){
 if(cells.length!==COLS*ROWS)throw Error('visual dimensions');
 function bytes(n){const out=new Uint8Array(n);for(let i=0;i<n;i++)for(let s=0;s<4;s++){const v=cells[i*4+s];if(v>3)throw Error('visual symbol');out[i]|=v<<(6-2*s);}return out;}
 const {n}=bounds(bytes(HEADER),VISUAL_MAX);return bytes(HEADER+n);
}
export function paintVisual(canvas,packet){
 const cells=visualCells(packet);canvas.width=canvas.height=VISUAL_SIZE;
 const ctx=canvas.getContext('2d');ctx.fillStyle='#10111c';ctx.fillRect(0,0,VISUAL_SIZE,VISUAL_SIZE);
 ctx.fillStyle='#a99cff';ctx.font='bold 42px system-ui';ctx.fillText('Ømid / Visual',32,66);
 ctx.fillStyle='#e9e5ff';ctx.font='22px system-ui';ctx.fillText('ØMP Capsule 1 · Private invitation · Original PNG',32,102);
 for(let i=0;i<cells.length;i++){ctx.fillStyle='rgb('+PALETTE[cells[i]].join(',')+')';ctx.fillRect(X+(i%COLS)*CELL,Y+Math.floor(i/COLS)*CELL,CELL,CELL);}
}
export async function readVisual(file){
 if(file.size<33||file.size>12*1024*1024)throw Error('image size');
 const h=new Uint8Array(await file.slice(0,33).arrayBuffer()),v=new DataView(h.buffer);
 if(!equal(h.subarray(0,8),Uint8Array.of(137,80,78,71,13,10,26,10))||v.getUint32(8)!==13||String.fromCharCode(...h.subarray(12,16))!=='IHDR'||v.getUint32(16)!==VISUAL_SIZE||v.getUint32(20)!==VISUAL_SIZE)throw Error('PNG dimensions or format');
 const image=await createImageBitmap(file);
 try{
  if(image.width!==VISUAL_SIZE||image.height!==VISUAL_SIZE)throw Error('visual dimensions');
  const canvas=document.createElement('canvas');canvas.width=canvas.height=VISUAL_SIZE;
  const ctx=canvas.getContext('2d',{willReadFrequently:true});ctx.drawImage(image,0,0);
  const data=ctx.getImageData(0,0,VISUAL_SIZE,VISUAL_SIZE).data,cells=new Uint8Array(COLS*ROWS);
  for(let i=0;i<cells.length;i++){
   const k=((Y+Math.floor(i/COLS)*CELL+2)*VISUAL_SIZE+X+(i%COLS)*CELL+2)*4;
   const v=PALETTE.findIndex(p=>p[0]===data[k]&&p[1]===data[k+1]&&p[2]===data[k+2]&&data[k+3]===255);
   cells[i]=v<0?255:v;
  }
  return await unpack(readVisualCells(cells));
 }finally{image.close();}
}
// Sound profile: file-to-file 16-FSK, exact 24 kHz mono signed 16-bit PCM.
// 200 symbols/s, 4 bits/symbol, 1–4 kHz. No microphone synchronization claim.
export const AUDIO_MAX=4096,AUDIO_RATE=24000,SAMPLES=120;
const WAVE_HEADER=44;
const tones=Array.from({length:16},(_,k)=>Float64Array.from({length:SAMPLES},(_,i)=>Math.sin(2*Math.PI*(k+5)*i/SAMPLES)));
const cosines=Array.from({length:16},(_,k)=>Float64Array.from({length:SAMPLES},(_,i)=>Math.cos(2*Math.PI*(k+5)*i/SAMPLES)));
export function sound(packet){
 if(packet.length>AUDIO_MAX)throw Error('sound capacity');bounds(packet,AUDIO_MAX);
 const samples=packet.length*2*SAMPLES,out=new Uint8Array(WAVE_HEADER+samples*2),v=new DataView(out.buffer);
 out.set(enc.encode('RIFF'));v.setUint32(4,out.length-8,true);out.set(enc.encode('WAVEfmt '),8);v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,1,true);v.setUint32(24,AUDIO_RATE,true);v.setUint32(28,AUDIO_RATE*2,true);v.setUint16(32,2,true);v.setUint16(34,16,true);out.set(enc.encode('data'),36);v.setUint32(40,samples*2,true);
 let at=WAVE_HEADER;for(const b of packet)for(const nibble of [b>>4,b&15])for(const x of tones[nibble]){v.setInt16(at,Math.round(x*14000),true);at+=2;}return out;
}
export function readSound(bytes){
 if(bytes.length<WAVE_HEADER+HEADER*4*SAMPLES||bytes.length>WAVE_HEADER+AUDIO_MAX*4*SAMPLES)throw Error('sound size');
 const v=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
 if(dec.decode(bytes.subarray(0,4))!=='RIFF'||dec.decode(bytes.subarray(8,16))!=='WAVEfmt '||dec.decode(bytes.subarray(36,40))!=='data'||v.getUint32(4,true)!==bytes.length-8||v.getUint32(16,true)!==16||v.getUint16(20,true)!==1||v.getUint16(22,true)!==1||v.getUint32(24,true)!==AUDIO_RATE||v.getUint32(28,true)!==AUDIO_RATE*2||v.getUint16(32,true)!==2||v.getUint16(34,true)!==16||v.getUint32(40,true)!==bytes.length-WAVE_HEADER||(bytes.length-WAVE_HEADER)%(4*SAMPLES))throw Error('sound format');
 const out=new Uint8Array((bytes.length-WAVE_HEADER)/(4*SAMPLES));let at=WAVE_HEADER;
 for(let i=0;i<out.length;i++)for(let half=0;half<2;half++){
  const block=new Float64Array(SAMPLES);for(let j=0;j<SAMPLES;j++){block[j]=v.getInt16(at,true);at+=2;}
  let best=-1,power=0,next=0;
  for(let k=0;k<16;k++){let a=0,b=0;for(let j=0;j<SAMPLES;j++){a+=block[j]*tones[k][j];b+=block[j]*cosines[k][j];}const p=a*a+b*b;if(p>power){next=power;power=p;best=k;}else next=Math.max(next,p);}
  if(best<0||power<1e8||power<4*next)throw Error('sound symbol');
  out[i]|=best<<(half?0:4);
 }
 const {n}=bounds(out,AUDIO_MAX);if(out.length!==HEADER+n)throw Error('sound length');return out;
}
