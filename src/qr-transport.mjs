// SDEV / AIO · SPDX-License-Identifier: AGPL-3.0-only
import {MAX_CODE} from './protocol.mjs';
export const CHUNK=750,MAX_FRAMES=48,TILE=512;
const valid=s=>typeof s==='string'&&s.length<=MAX_CODE&&/^OMP1\.[A-Za-z0-9_-]+$/.test(s);
async function digest(s){return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(s))),b=>b.toString(16).padStart(2,'0')).join('');}
export async function frames(code){
 if(!valid(code))throw Error('invitation format');
 if(code.length<=CHUNK)return [code];
 const n=Math.ceil(code.length/CHUNK);if(n>MAX_FRAMES)throw Error('QR capacity');
 const id=await digest(code);return Array.from({length:n},(_,i)=>'OMQF1:'+id+':'+(i+1)+':'+n+':'+code.slice(i*CHUNK,(i+1)*CHUNK));
}
export class Assembly{
 constructor(){this.reset();}
 reset(){this.id=null;this.total=0;this.parts=new Map();this.started=0;}
 async add(frame,now=Date.now()){
  if(valid(frame)){this.reset();return {code:frame,count:1,total:1};}
  if(typeof frame!=='string'||frame.length>CHUNK+90)throw Error('QR bounds');
  const m=/^OMQF1:([a-f0-9]{64}):([1-9]\d?):([1-9]\d?):([A-Za-z0-9_.-]+)$/.exec(frame);
  if(!m)throw Error('QR format');
  const [,id,i0,n0,part]=m,i=Number(i0),n=Number(n0);
  if(n>MAX_FRAMES||i>n||part.length>CHUNK||(i<n&&part.length!==CHUNK))throw Error('QR bounds');
  if(this.id&&now-this.started>600000)this.reset();
  if(!this.id){this.id=id;this.total=n;this.started=now;}
  if(this.id!==id||this.total!==n||this.parts.has(i)&&this.parts.get(i)!==part)throw Error('mixed QR');
  this.parts.set(i,part);const count=this.parts.size;if(count!==n)return {code:null,count,total:n};
  const code=Array.from({length:n},(_,k)=>this.parts.get(k+1)).join('');
  if(!valid(code)||await digest(code)!==id){this.reset();throw Error('QR integrity');}
  this.reset();return {code,count,total:n};
 }
}
export function renderFrame(canvas,frame){
 const qr=globalThis.qrcode(0,'M');qr.addData(frame,'Byte');qr.make();const n=qr.getModuleCount(),scale=Math.floor(TILE/(n+8)),offset=Math.floor((TILE-n*scale)/2);
 canvas.width=canvas.height=TILE;const ctx=canvas.getContext('2d');ctx.fillStyle='#fff';ctx.fillRect(0,0,TILE,TILE);ctx.fillStyle='#000';
 for(let y=0;y<n;y++)for(let x=0;x<n;x++)if(qr.isDark(y,x))ctx.fillRect(offset+x*scale,offset+y*scale,scale,scale);
}
export function readCanvas(canvas){
 const data=canvas.getContext('2d',{willReadFrequently:true}).getImageData(0,0,canvas.width,canvas.height);
 return globalThis.jsQR(data.data,data.width,data.height,{inversionAttempts:'attemptBoth'})?.data||null;
}
export function sheet(parts){
 const cols=Math.min(3,parts.length),rows=Math.ceil(parts.length/cols),canvas=document.createElement('canvas'),tile=document.createElement('canvas');
 canvas.width=cols*TILE;canvas.height=rows*TILE;const ctx=canvas.getContext('2d');ctx.fillStyle='#fff';ctx.fillRect(0,0,canvas.width,canvas.height);
 parts.forEach((part,i)=>{renderFrame(tile,part);ctx.drawImage(tile,i%cols*TILE,Math.floor(i/cols)*TILE);});return canvas;
}
export async function decodeImage(file,onFrame){
 if(file.size>12*1024*1024)throw Error('image size');
 const image=await createImageBitmap(file);
 try{
  const w=image.width,h=image.height;if(!w||!h||w*h>16*1024*1024)throw Error('image dimensions');
  const canvas=document.createElement('canvas');let found=false;
  if(w%TILE===0&&h%TILE===0&&w/TILE<=3&&w*h/(TILE*TILE)<=MAX_FRAMES){
   canvas.width=canvas.height=TILE;const ctx=canvas.getContext('2d',{willReadFrequently:true});
   for(let y=0;y<h;y+=TILE)for(let x=0;x<w;x+=TILE){ctx.drawImage(image,x,y,TILE,TILE,0,0,TILE,TILE);const frame=readCanvas(canvas);if(frame){found=true;if(await onFrame(frame))return;}}
  }else{
   const scale=Math.min(1,1600/Math.max(w,h));canvas.width=Math.max(1,Math.round(w*scale));canvas.height=Math.max(1,Math.round(h*scale));canvas.getContext('2d').drawImage(image,0,0,canvas.width,canvas.height);
   const frame=readCanvas(canvas);if(frame){found=true;await onFrame(frame);}
  }
  if(!found)throw Error('QR not found');
 }finally{image.close();}
}
