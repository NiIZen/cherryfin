import {film,mood,put} from './film.js'; import {mp4} from './mux.js';
export const W=1920,H=1080,FPS=30;
const load=async(n,u,w)=>{const f=new FontFace(n,`url(${u})`,{weight:w});await f.load();document.fonts.add(f)};
export async function setup(){await load('Inter','regular.ttf','400');await load('Inter','semibold.ttf','600');await load('Inter','bold.ttf','700');const i=await createImageBitmap(await(await fetch('big.png')).blob());return{icon:i,film:film(1920,804),heads:{}}}
const ease=k=>{k=Math.min(1,Math.max(0,k));return k*k*(3-2*k)}, out=k=>1-Math.pow(1-Math.min(1,Math.max(0,k)),3);
export async function frames(s,dir){if(!s.heads[dir])s.heads[dir]=(await(await fetch('/shots/'+dir+'/heads.jsonl')).text()).trim().split('\n').map(JSON.parse);return s.heads[dir]}
export async function pic(dir,h){const n=String(h.n).padStart(5,'0');return createImageBitmap(await(await fetch(`/shots/${dir}/${n}.${h.hole?'png':'jpg'}`)).blob(),h.hole?{premultiplyAlpha:'none'}:{})}
// The interface comes premultiplied over nothing: lay it over the film ourselves.
const tmp=new OffscreenCanvas(W,H),tx=tmp.getContext('2d',{willReadFrequently:true}),und=new OffscreenCanvas(W,H),ux=und.getContext('2d',{willReadFrequently:true});
export function shot(s,c,h,im){
 if(!h.hole){c.drawImage(im,0,0);return}
 ux.fillStyle='#000';ux.fillRect(0,0,W,H);if(h.film&&h.film.on){const f=s.film(h.film.pos/1000,mood(h.film.pos));ux.drawImage(f,h.film.x,h.film.y,h.film.w,h.film.h)}
 const a=ux.getImageData(0,0,W,H),d=a.data;tx.globalCompositeOperation='copy';tx.drawImage(im,0,0);const u=tx.getImageData(0,0,W,H).data;
 for(let i=0;i<d.length;i+=4){const q=u[i+3];if(q===0)continue;if(q===255){d[i]=u[i];d[i+1]=u[i+1];d[i+2]=u[i+2];continue}const k=1-q/255;d[i]=Math.min(255,u[i]+d[i]*k);d[i+1]=Math.min(255,u[i+1]+d[i+1]*k);d[i+2]=Math.min(255,u[i+2]+d[i+2]*k)}
 c.putImageData(a,0,0)}
export function pointer(c,x,y,down,a=1){c.save();c.globalAlpha=a;c.translate(x,y);const k=down?.86:1;c.scale(k,k);c.shadowColor='rgba(0,0,0,.45)';c.shadowBlur=14;c.shadowOffsetY=4;c.beginPath();c.moveTo(0,0);c.lineTo(0,37);c.lineTo(9.5,28.5);c.lineTo(16,43);c.lineTo(23,40);c.lineTo(16.5,26);c.lineTo(29,25.5);c.closePath();c.lineJoin='round';c.fillStyle='#fff';c.fill();c.shadowColor='transparent';c.lineWidth=2.5;c.strokeStyle='#e0457b';c.stroke();c.restore()}
export function caption(c,t,sub,k,up){if(k<=0)return;c.save();c.globalAlpha=ease(k);c.font='700 38px Inter';const w1=c.measureText(t).width;c.font='400 27px Inter';const w2=sub?c.measureText(sub).width:0,w=Math.max(w1,w2)+72,h=sub?116:78,x=(W-w)/2,y=up?(up>1?up:46)-(1-out(k))*30:H-h-46+(1-out(k))*30;
 c.shadowColor='rgba(0,0,0,.5)';c.shadowBlur=30;c.fillStyle='rgba(14,12,20,.90)';c.beginPath();c.roundRect(x,y,w,h,h/2.6);c.fill();c.shadowColor='transparent';c.lineWidth=1.5;c.strokeStyle='rgba(255,255,255,.16)';c.stroke();
 c.textAlign='center';c.textBaseline='middle';c.fillStyle='#fff';c.font='700 38px Inter';c.fillText(t,W/2,y+(sub?41:h/2+1));if(sub){c.fillStyle='rgba(255,255,255,.74)';c.font='400 27px Inter';c.fillText(sub,W/2,y+82)}c.restore()}
export function plain(c){const g=c.createLinearGradient(0,0,W,H);g.addColorStop(0,'#150b16');g.addColorStop(.5,'#0c0910');g.addColorStop(1,'#0a0d1c');c.fillStyle=g;c.fillRect(0,0,W,H);for(const[x,y,r,k]of[[420,260,760,'rgba(200,50,120,.20)'],[1560,860,820,'rgba(96,70,220,.20)']]){const q=c.createRadialGradient(x,y,0,x,y,r);q.addColorStop(0,k);q.addColorStop(1,'rgba(0,0,0,0)');c.fillStyle=q;c.fillRect(0,0,W,H)}}
export function opening(s,c,k){plain(c);const e=out(k*2.4);c.save();c.globalAlpha=e;const z=250*(.9+.1*e);c.drawImage(s.icon,W/2-z/2,250-(1-e)*16,z,z);c.textAlign='center';c.fillStyle='#fff';c.font='700 92px Inter';c.fillText('Cherryfin Native',W/2,640);c.fillStyle='rgba(255,255,255,.74)';c.font='400 38px Inter';c.fillText('A native Jellyfin client for LG webOS TVs, written in Rust',W/2,712);c.restore()}
export function closing(s,c,k,rows){plain(c);c.save();const e=out(k*3);c.globalAlpha=e;c.drawImage(s.icon,150,130,120,120);c.fillStyle='#fff';c.font='700 60px Inter';c.fillText('Cherryfin Native',300,190);c.fillStyle='rgba(255,255,255,.7)';c.font='400 30px Inter';c.fillText('Also on board',302,236);
 rows.forEach((r,i)=>{const q=ease(k*4-.35-i*.10),x=150+(i%2)*830,y=350+(i>>1)*128;c.globalAlpha=q;c.fillStyle='rgba(255,255,255,.07)';c.beginPath();c.roundRect(x,y-52,790,106,26);c.fill();c.fillStyle='#fff';c.font='700 31px Inter';c.fillText(r[0],x+34,y-6);c.fillStyle='rgba(255,255,255,.68)';c.font='400 24px Inter';c.fillText(r[1],x+34,y+30)});c.restore()}
export async function encode(name,total,draw,rate=7e6){const cv=document.createElement('canvas');cv.width=W;cv.height=H;const c=cv.getContext('2d',{willReadFrequently:false});const small=rate<1e6,w=small?1280:W,h=small?720:H,sv=new OffscreenCanvas(w,h),sc=sv.getContext('2d');sc.imageSmoothingQuality='high';const chunks=[];let desc,bad;
 const en=new VideoEncoder({output:(k,m)=>{if(m?.decoderConfig?.description)desc=new Uint8Array(m.decoderConfig.description);const d=new Uint8Array(k.byteLength);k.copyTo(d);chunks.push({data:d,key:k.type==='key'})},error:e=>bad=e});
 en.configure({codec:'avc1.640028',width:w,height:h,bitrate:rate,framerate:FPS,latencyMode:'quality',bitrateMode:'variable',hardwareAcceleration:'prefer-software',avc:{format:'avc'}});
 for(let i=0;i<total;i++){if(bad)throw bad;window.at=i+'/'+total;c.setTransform(1,0,0,1,0,0);c.globalAlpha=1;await draw(c,i);if(small)sc.drawImage(cv,0,0,w,h);const f=new VideoFrame(small?sv:cv,{timestamp:i*1e6/FPS,duration:1e6/FPS});en.encode(f,{keyFrame:i%(small?240:90)===0});f.close();while(en.encodeQueueSize>6)await new Promise(r=>setTimeout(r,2))}
 await en.flush();const b=mp4({w,h,fps:FPS,desc,chunks});await put(name,b);return b.size}
export {ease,out,put};
