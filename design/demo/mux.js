// A small MP4 writer for one H.264 track with constant frame rate.
const u32=n=>[n>>>24&255,n>>>16&255,n>>>8&255,n&255],u16=n=>[n>>8&255,n&255],str=s=>[...s].map(c=>c.charCodeAt(0));
const cat=l=>{const n=l.reduce((a,b)=>a+b.length,0),o=new Uint8Array(n);let p=0;for(const x of l){o.set(x,p);p+=x.length}return o};
const box=(t,...b)=>{const c=cat(b.map(x=>x instanceof Uint8Array?x:Uint8Array.from(x)));return cat([Uint8Array.from([...u32(c.length+8),...str(t)]),c])};
const full=(t,v,f,...b)=>box(t,[v,f>>16&255,f>>8&255,f&255],...b);
export function mp4({w,h,fps,desc,chunks}){ // chunks: {data,key}
 const ts=fps*1000,d=1000,n=chunks.length,M=[0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,64,0,0,0];
 const build=off=>{const sizes=[],offs=[],keys=[];let p=off;chunks.forEach((c,i)=>{sizes.push(...u32(c.data.length));offs.push(...u32(p));p+=c.data.length;if(c.key)keys.push(i+1)});
  const colr=box('colr',str('nclx'),u16(1),u16(1),u16(1),[0]);
  const avc1=box('avc1',[0,0,0,0,0,0,0,1],new Uint8Array(16),u16(w),u16(h),u32(0x480000),u32(0x480000),u32(0),u16(1),new Uint8Array(32),u16(24),[255,255],box('avcC',desc),colr);
  const stbl=box('stbl',full('stsd',0,0,u32(1),avc1),full('stts',0,0,u32(1),u32(n),u32(d)),full('stss',0,0,u32(keys.length),keys.flatMap(u32)),full('stsc',0,0,u32(1),u32(1),u32(1),u32(1)),full('stsz',0,0,u32(0),u32(n),sizes),full('stco',0,0,u32(n),offs));
  const minf=box('minf',full('vmhd',0,1,new Uint8Array(8)),box('dinf',full('dref',0,0,u32(1),full('url ',0,1))),stbl);
  const mdia=box('mdia',full('mdhd',0,0,u32(0),u32(0),u32(ts),u32(n*d),u16(0x55c4),u16(0)),full('hdlr',0,0,u32(0),str('vide'),new Uint8Array(12),str('Video\0')),minf);
  const trak=box('trak',full('tkhd',0,3,u32(0),u32(0),u32(1),u32(0),u32(n*d),new Uint8Array(8),u16(0),u16(0),u16(0),u16(0),M,u32(w<<16>>>0),u32(h<<16>>>0)),mdia);
  return box('moov',full('mvhd',0,0,u32(0),u32(0),u32(ts),u32(n*d),u32(0x10000),u16(0x100),new Uint8Array(10),M,new Uint8Array(24),u32(2)),trak)};
 const ftyp=box('ftyp',str('isom'),u32(512),str('isomiso2avc1mp41')),l=build(0).length;const moov=build(ftyp.length+l+8);const body=chunks.reduce((a,c)=>a+c.data.length,0);
 return new Blob([ftyp,moov,Uint8Array.from([...u32(body+8),...str('mdat')]),...chunks.map(c=>c.data)],{type:'video/mp4'})}
