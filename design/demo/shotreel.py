# Receives pictures from the TV: python shotreel.py <folder>. Undoes the difference to the picture before, keeps PNG-free raw as zlib-compressed RGBA -> webp lossless is slow, so JPEG for the colours and PNG for alpha when needed.
import socket,struct,sys,zlib,json,os,threading,time
import numpy as np
from PIL import Image
out=sys.argv[1]; os.makedirs(out,exist_ok=True)
for f in os.listdir(out): os.remove(os.path.join(out,f))
got={}; cv=threading.Condition(); heads=open(out+'/heads.jsonl','w',encoding='utf-8')
def rd(c,n):
    b=bytearray()
    while len(b)<n:
        x=c.recv(min(1<<20,n-len(b)))
        if not x: raise EOFError
        b+=x
    return bytes(b)
def one(c):
    try:
        n,h,z=struct.unpack('<III',rd(c,12)); head=rd(c,h).decode(); d=rd(c,z); c.sendall(b'k'); c.close()
        d=np.frombuffer(zlib.decompress(d),np.uint8)
        with cv: got[n]=(head,d); cv.notify_all()
    except Exception as e: print('err',e,flush=True)
def write():
    last=None; n=0
    while True:
        with cv:
            while n not in got: cv.wait()
            head,d=got.pop(n)
        a=d if n%60==0 else np.bitwise_xor(d,last); last=a
        p=a.reshape(1080,1920,4); j=json.loads(head)
        im=Image.fromarray(p); hole=j['film'] is not None or p[...,3].min()<250
        j['hole']=bool(hole)
        if hole: im.save(f'{out}/{n:05}.png',compress_level=1)
        else: im.convert('RGB').save(f'{out}/{n:05}.jpg',quality=95,subsampling=0)
        heads.write(json.dumps(j)+'\n'); heads.flush(); n+=1
        if n%30==0: print(n,j['label'],round(j['ms']),flush=True)
threading.Thread(target=write,daemon=True).start()
s=socket.create_server(('0.0.0.0',8770)); 
while True: threading.Thread(target=one,args=(s.accept()[0],),daemon=True).start()
