# 0.9.9: everybody has a profile (np), the next season (nq), a request and its arrival (nh); the rest again with the picture at the top right
from scenes import S
ME=(1810,66)
p=S(); p.d(300,'hold',2500).d(900,'hold',1500)
def who(s): return s.d(300,'key','back').d(450,'key','left').d(300,'hold',800).d(300,'key','left').d(450,'key','ok').d(900,'hold',900)
who(p).d(300,'key','right').d(300,'key','ok').d(500,'hold',4000); who(p).d(300,'key','right').d(250,'key','right').d(300,'key','ok').d(500,'hold',4000); who(p).d(300,'key','left').d(250,'key','left').d(300,'key','ok').d(500,'hold',4000).d(2500,'hold',1500)
p.d(100,'on').d(900,'move',*ME,900).d(1250,'press').d(110,'release').d(1300,'hold',800).d(500,'move',650,520,700).d(1100,'press').d(110,'release').d(300,'hold',3500).d(2600,'key','down').d(900,'key','up').d(500,'label','keys')
p.d(0,'move',*ME,900).d(1250,'press').d(110,'release').d(1300,'hold',800).d(300,'move',960,520,700).d(1100,'press').d(110,'release').d(300,'hold',3500).d(2600,'off'); p.save('sp')
q=S(); q.d(300,'hold',2500).d(400,'tab',2).d(500,'hold',2500).d(300,'id','x0').d(400,'hold',3500).d(1500,'hold',2500).d(200,'on').d(1500,'key','down').d(750,'key','down').d(750,'key','down').d(1500,'key','right').d(700,'key','right').d(2200,'off'); q.save('sq')
h=S(); h.d(300,'hold',2500).d(400,'tab',6).d(600,'hold',2500).d(700,'on').d(500,'key','down').k('right','right','right',gap=330).d(700,'key','ok').d(600,'hold',3000).d(1200,'hold',1500)
for _ in range(6): h.d(130,'key','right')
h.d(1300,'key','ok').d(1000,'key','ok').d(300,'hold',1500).d(2300,'label','asked').d(500,'label','x')
for x in 'light': h.d(190,'type',x)
h.d(500,'hold',2500).d(900,'hold',2500).d(1700,'off').d(200,'close').d(200,'tab',0).d(400,'hold',2500).d(7000,'hold',2500).d(6500,'hold',2500).d(300,'on').d(700,'label','there').d(0,'arrive').d(200,'hold',1500).d(300,'hold',1500).d(4200,'off'); h.save('sh')
