import sys,glob
from PIL import Image,ImageDraw
d,step=sys.argv[1],int(sys.argv[2]); f=sorted(glob.glob(d+'/0*'))[::step]; im=Image.new('RGB',(1920,270*((len(f)+3)//4)),(90,70,60))
for i,x in enumerate(f):
    p=Image.open(x).resize((480,270)); im.paste(p.convert('RGB'),(i%4*480,i//4*270),p.getchannel('A') if p.mode=='RGBA' else None); ImageDraw.Draw(im).text((i%4*480+6,i//4*270+254),x[-9:-4],fill='yellow')
im.save(d+'.jpg',quality=82)
