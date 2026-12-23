// Studio makes texture packs (assets) by itself when it opens a map. This reads places that Studio saved: how many surfaces hold a pack, and does the
// same surface have another pack in every copy? usage: node packs.mjs a.rbxl b.rbxl ...     `ids` first: only prints some ids, for packs.py
import fs from 'fs'; import zlib from 'zlib'
const str=(d,p)=>{const n=d.readUInt32LE(p);return [d.subarray(p+4,p+4+n),p+4+n]}
function read(f){const b=fs.readFileSync(f),cls={},names={},packs={};let i=32
 while(i<b.length){const n=b.toString('latin1',i,i+4),c=b.readUInt32LE(i+4),u=b.readUInt32LE(i+8);let r=b.subarray(i+16,i+16+(c||u));i+=16+(c||u);if(n=='END\0')break
  if(n!='INST'&&n!='PROP')continue;if(c&&r.readUInt32LE(0)==0xFD2FB528)r=zlib.zstdDecompressSync(r);else if(c)return null
  const k=r.readUInt32LE(0);let [nm,p]=str(r,4);nm=nm.toString();if(n=='INST'){cls[k]=[nm,r.readUInt32LE(p+1)];continue}
  if(cls[k][0]!='SurfaceAppearance')continue;const v=r.subarray(p+1),cnt=cls[k][1]
  if(nm=='Name'){let q=0;for(let j=0;j<cnt;j++){let x;[x,q]=str(v,q);names[j]=x.toString()}}
  // Content: source types (interleaved int32, zigzag big endian), then count + strings for those that are uris
  if(nm=='TexturePackContent'){const ty=[];for(let j=0;j<cnt;j++){const z=(v[j]<<24|v[cnt+j]<<16|v[2*cnt+j]<<8|v[3*cnt+j])>>>0;ty.push(z>>>1)}
   let q=4*cnt,m=v.readUInt32LE(q);q+=4;const uris=[];for(let j=0;j<m;j++){let x;[x,q]=str(v,q);uris.push(x.toString())}
   let a=0;for(let j=0;j<cnt;j++)if(ty[j]==1)packs[j]=uris[a++]}}
 const num=s=>BigInt((s||'').replace(/\D/g,'')||0),out={};for(const j in packs)out[names[j]]=num(packs[j]);return {out}}
const all={},sets=[];const ask=process.argv[2]=='ids';for(const f of process.argv.slice(ask?3:2)){const r=read(f);if(!r)continue;const o=r.out,v=Object.values(o);sets.push([f.split(/[\\/]/).pop(),new Set(v),fs.statSync(f).mtimeMs]);for(const k in o)(all[k]??=new Map()).set(String(o[k]),f)
 ask||console.log(f.split(/[\\/]/).pop().padEnd(16),v.length,'packs')}
const u=new Set(sets.flatMap(s=>[...s[1]]));if(ask)console.log([...u].map(String).filter((_,i)=>i%Math.ceil(u.size/12)==0).join(','));else console.log('pack ids in all files together:',u.size,'different; surfaces with a pack:',Object.keys(all).length,'; surfaces with more than one pack id over the files:',Object.values(all).filter(m=>m.size>1).length,'; most for one surface:',Math.max(0,...Object.values(all).map(m=>m.size)))
