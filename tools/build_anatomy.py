"""Fetch licensed BodyParts3D meshes, preserve geometry and bake a compact Bevy buffer.

Python standard library only. Downloads are cached in .anatomy-cache/.
Coordinates rotate from source millimetres (Z up) to viewer units (Y up),
1 viewer unit = 100 mm. No smoothing, decimation or synthetic gyri are added.
"""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import csv
import hashlib
import io
import json
import math
import struct
import urllib.parse
import urllib.request
import time

ROOT = Path(__file__).resolve().parents[1]
CACHE = ROOT / '.anatomy-cache'
OUT = ROOT / 'assets' / 'anatomy'
REPO = 'olivercase/body_parts_3d_api'

def fetch(url, dest):
    if dest.exists():
        return dest.read_bytes()
    for attempt in range(4):
        try:
            with urllib.request.urlopen(url, timeout=120) as response:
                data = response.read()
            if len(data) < 500:
                raise ValueError('Empty mesh or LFS pointer: ' + url)
            dest.write_bytes(data)
            return data
        except Exception:
            if attempt == 3:
                raise
            time.sleep(2 ** attempt)

def group(name, kind):
    name = name.lower()
    if kind == 'skull': return 'skull'
    if any(w in name for w in ['frontal', 'precentral', 'orbital', 'straight gyrus']): return 'frontal'
    if any(w in name for w in ['parietal', 'postcentral', 'precuneus', 'supramarginal', 'angular']): return 'parietal'
    if any(w in name for w in ['occipital', 'cuneus', 'lingual']): return 'occipital'
    if any(w in name for w in ['temporal', 'fusiform']): return 'temporal'
    if 'cerebellum' in name: return 'cerebellum'
    if any(w in name for w in ['pons', 'medulla', 'colliculus', 'cerebral crus']): return 'brainstem'
    if 'gyrus' in name or 'insula' in name: return 'limbic'
    return 'deep'

def parse_obj(data):
    vertices, normals, faces = [], [], []
    for line in data.decode().splitlines():
        s = line.split()
        if not s: continue
        if s[0] == 'v':
            x,y,z = map(float,s[1:4]); vertices.append((x*.01,(z-1540)*.01,(-y-80)*.01))
        elif s[0] == 'vn':
            x,y,z = map(float,s[1:4]); normals.append((x,z,-y))
        elif s[0] == 'f':
            poly=[]
            for token in s[1:]:
                v=token.split('/')
                vi=int(v[0]); ni=int(v[2]) if len(v)>2 and v[2] else 0
                poly.append((vi-1 if vi>0 else len(vertices)+vi, ni-1 if ni>0 else len(normals)+ni if ni<0 else -1))
            for j in range(1,len(poly)-1): faces.append((poly[0],poly[j],poly[j+1]))
    if not vertices or not faces: raise ValueError('No mesh geometry')
    return vertices, normals, faces

def main():
    CACHE.mkdir(exist_ok=True); OUT.mkdir(parents=True,exist_ok=True)
    manifest = fetch(f'https://raw.githubusercontent.com/{REPO}/main/MANIFEST.csv', CACHE/'MANIFEST.csv')
    tree = json.loads(fetch(f'https://api.github.com/repos/{REPO}/git/trees/main?recursive=1',CACHE/'tree.json'))
    paths={x['path'].split('/')[-1].split('_')[0]:x['path'] for x in tree['tree'] if x['path'].endswith('.obj')}
    selected=[]
    for r in csv.DictReader(io.StringIO(manifest.decode())):
        num=int(r['fj_id'][2:].rstrip('M')); name=r['name'].lower()
        kind=None
        if r['fj_id']=='FJ2810': kind='skin'
        elif r['fj_id'] in {'FJ1289','FJ1297','FJ1317','FJ1340','FJ1348','FJ1368'}: kind='eye'
        elif 1730<=num<=1842 or 7462<=num<=7505:
            # New temporal surfaces replace overlapping legacy surfaces; keep both
            # sides of brainstem/cerebellum, which share source anatomical names.
            if num in {1746,1747,1758,1806,1835,1836,1837,1838,1839,1840,7500}: continue
            if 7483<=num<=7497: continue  # overlapping alternative hypothalamic nuclei
            if num in {7503,7504,7505}: continue
            kind='brain'
        elif any(w in name for w in ['frontal bone','parietal bone','temporal bone','occipital bone','sphenoid bone','zygomatic bone','nasal bone','maxilla','mandible','ethmoid bone','lacrimal bone','palatine bone','vomer','inferior nasal concha']):
            kind='skull'
        if kind:
            if kind == 'skull' and any(w in name for w in ['nerve', 'artery', 'vein', 'gingiva']):
                continue
            r['kind']=kind; r['group']=group(r['name'],kind); r['path']=paths[r['fj_id']]; selected.append(r)
    best_bones = {}
    for r in selected:
        if r['kind'] == 'skull' and int(r['faces']) > int(best_bones.get(r['name'], {'faces': '-1'})['faces']):
            best_bones[r['name']] = r
    selected = [r for r in selected if r['kind'] != 'skull' or best_bones[r['name']] is r]
    def download(r):
        url=f"https://media.githubusercontent.com/media/{REPO}/main/"+urllib.parse.quote(r['path'])
        data=fetch(url,CACHE/(r['fj_id']+'.obj'))
        print('Downloaded',r['fj_id'],r['name'],len(data),flush=True)
        return r,data
    data=list(ThreadPoolExecutor(max_workers=6).map(download,selected))
    buffer=bytearray(); meshes=[]
    def emit(r, vertices, normals, faces, kind):
        remap={}; packed=[]; indices=[]
        for face in faces:
            for key in face:
                if key not in remap:
                    remap[key]=len(packed)
                    p=vertices[key[0]]; n=normals[key[1]] if key[1]>=0 else (0.,1.,0.)
                    packed.append((*p,*n))
                indices.append(remap[key])
        start=len(buffer)
        for vertex in packed: buffer.extend(struct.pack('<6f',*vertex))
        for index in indices: buffer.extend(struct.pack('<I',index))
        meshes.append({'id':r['fj_id'], 'name':r['name'] if r['kind']!='skin' else ({'head':'Head contour surface','face':'Face and short neck'}[kind]), 'kind':kind, 'group':r['group'], 'offset':start, 'vertices':len(packed),'indices':len(indices)})
    sources=[]
    for r,raw in data:
        vertices,normals,faces=parse_obj(raw)
        if r['kind']=='skin':
            # Split triangles at exact planes instead of classifying centroids:
            # this keeps a continuous, clean cutaway rim at the forehead.
            groups={'head':[], 'face':[]}
            vertex_map={}
            def split(poly,axis,plane):
                positive=[]; negative=[]
                for i,current in enumerate(poly):
                    previous=poly[i-1]
                    dc=current[0][axis]-plane; dp=previous[0][axis]-plane
                    if (dc>0) != (dp>0):
                        t=dp/(dp-dc)
                        pos=tuple(previous[0][j]+t*(current[0][j]-previous[0][j]) for j in range(3))
                        n=tuple(previous[1][j]+t*(current[1][j]-previous[1][j]) for j in range(3))
                        length=math.sqrt(sum(x*x for x in n)) or 1
                        intersection=(pos,tuple(x/length for x in n))
                        positive.append(intersection); negative.append(intersection)
                    (positive if dc>0 else negative).append(current)
                return positive,negative
            def add(poly,kind):
                if len(poly)<3:return
                keys=[]
                for pos,n in poly:
                    key=(tuple(round(x,8) for x in pos),tuple(round(x,8) for x in n))
                    if key not in vertex_map:
                        vertex_map[key]=(len(vertices),len(normals)); vertices.append(pos); normals.append(n)
                    keys.append(vertex_map[key])
                for j in range(1,len(keys)-1):groups[kind].append((keys[0],keys[j],keys[j+1]))
            for face in faces:
                poly=[(vertices[v],normals[n]) for v,n in face]
                upper,_=split(poly,1,-1.65)  # Keep the head only; omit shoulders and body.
                cap,lower=split(upper,1,.12);add(cap,'head')
                middle,lower=split(lower,1,-.55);add(lower,'face')
                front,back=split(middle,2,.45);add(front,'face');add(back,'head')
            boundary={}
            for face in groups['face']:
                for vi,ni in face:
                    v=vertices[vi]
                    if abs(v[1]+1.65)<1e-6:boundary[(round(v[0],7),round(v[2],7))]=v
            rim=sorted(boundary.values(),key=lambda v:math.atan2(v[2],v[0]))
            if rim:
                center=(sum(v[0] for v in rim)/len(rim),-1.65,sum(v[2] for v in rim)/len(rim))
                for i in range(len(rim)):
                    add([(center,(0.,-1.,0.)),(rim[i],(0.,-1.,0.)),(rim[(i+1)%len(rim)],(0.,-1.,0.))],'face')
            emit(r,vertices,normals,groups['head']+groups['face'],'head')
        else: emit(r,vertices,normals,faces,r['kind'])
        sources.append({'id':r['fj_id'],'name':r['name'],'url':f"https://github.com/{REPO}/blob/main/"+urllib.parse.quote(r['path']),'sha256':hashlib.sha256(raw).hexdigest()})
    (OUT/'anatomy.bin').write_bytes(buffer)
    (OUT/'anatomy.json').write_text(json.dumps(meshes,indent=2))
    (OUT/'sources.json').write_text(json.dumps(sources,indent=2))
    print(f'Baked {len(meshes)} meshes, {sum(x["indices"] for x in meshes)//3:,} triangles, {len(buffer):,} bytes',flush=True)

if __name__=='__main__': main()
