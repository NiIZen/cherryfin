import json
T=dict(search=(605,67),home=(727,67),movies=(874,67),shows=(1022,67),discover=(1185,67),gear=(1307,67))
class S:
    def __init__(s): s.t=0; s.a=[]
    def d(s,ms,*x): s.t+=ms; s.a.append([s.t,*x]); return s
    def k(s,*keys,gap=450):
        for k in keys: s.d(gap,'key',k)
        return s
    def tab(s,n,ms=520): s.d(0,'move',*T[n],ms); return s.d(ms+230,'hold',1500)
    def click(s,x,y,ms=500): s.d(0,'move',x,y,ms); s.d(ms+120,'press'); return s.d(110,'release')
    def save(s,n): s.d(200,'end'); json.dump(s.a,open(n+'.json','w')); print(n,s.t)
a=S(); a.d(300,'hold',2500).d(1200,'hold',1500).d(100,'on').d(2600,'key','down').d(500,'key','up').d(600,'key','ok').d(300,'hold',400)
for c in 'demo2027': a.d(190,'type',c)
a.d(700,'key','toggle').d(100,'off'); a.save('sa')
b=S(); b.d(300,'hold',2500).d(1500,'hold',1500).d(50,'on').k('down',gap=1700).k('down',gap=750).d(500,'hold',800).k('right','right','right',gap=330).d(700,'hold',600).k('right','right',gap=330)
b.d(700,'key','back').d(700,'hold',500); b.tab('movies').d(1300,'label','x'); b.tab('shows').d(1000,'label','x'); b.tab('discover').d(1200,'label','x'); b.tab('movies').d(700,'label','x')
b.d(0,'move',1881,395,600).d(750,'press').d(60,'move',1881,815,1300).d(1500,'hold',1500).d(300,'release').d(0,'move',1100,600,600).d(700,'hold',1500).d(1300,'off'); b.save('sb')
c=S(); c.d(300,'hold',2500).d(500,'tab',7).d(600,'hold',1500).d(400,'on').d(500,'label','x')
for x in 'lighthose': c.d(120,'type',x)
c.d(450,'hold',2500).d(500,'hold',800).d(500,'label','x').click(784,409,700).d(150,'hold',3000).d(300,'hold',1200).d(2400,'key','down').d(500,'hold',800).d(1300,'map').d(150,'hold',3500).d(1900,'key','right').d(450,'key','right').d(700,'key','ok').d(100,'hold',2500).d(2300,'off'); c.save('sc')
