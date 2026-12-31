# 0.9.8: search with its empty button, settings on the film page, the time line, requests, Liquid Glass player
from scenes import S
c=S(); c.d(300,'hold',2500).d(500,'tab',7).d(600,'hold',1500).d(400,'on').d(500,'label','x')
for x in 'lighthose': c.d(120,'type',x)
c.d(450,'hold',2500).d(700,'hold',300).d(500,'label','x').click(784,409,700).d(150,'hold',3000).d(300,'hold',1200).d(1500,'label','x')
c.k('right','right','right','right','right',gap=240).d(500,'key','ok').d(900,'key','right').d(900,'key','back').d(500,'key','down').d(500,'hold',800).d(900,'map').d(150,'hold',3500).d(1900,'key','right').d(450,'key','right').d(700,'key','ok').d(100,'hold',2500).d(2300,'off'); c.save('sc')
d=S(); d.d(300,'hold',2000).d(400,'tab',6).d(600,'hold',2500).d(900,'hold',600).d(100,'on').d(700,'key','down').d(550,'open','Surprise me').d(1500,'key','ok').d(600,'key','right').d(300,'key','right').d(600,'key','ok').d(600,'key','right').d(500,'key','ok').d(650,'key','ok').d(650,'key','ok').d(100,'hold',2500).d(1900,'off').d(100,'close').d(100,'tab',1).d(200,'hold',2000).d(500,'film').d(560,'on')
d.d(1500,'move',960,540,700).d(900,'press').d(110,'release').d(700,'press').d(110,'release')
# time line: over the chapters, then hold and pull up, then back
d.d(500,'label','line').d(0,'move',560,956,800).d(1000,'hold',900).d(700,'move',1030,956,1700).d(1900,'hold',900).d(500,'press').d(250,'move',1060,560,900).d(1100,'hold',900).d(400,'move',1230,540,1500).d(1700,'hold',900).d(200,'move',1130,540,900).d(1100,'hold',900).d(700,'release').d(1300,'label','back').d(0,'move',1447,986,800).d(1150,'press').d(110,'release').d(1500,'label','keep')
d.d(0,'move',1704,877,600).d(900,'press').d(110,'release').d(2200,'move',1802,877,300).d(730,'press').d(110,'release').d(600,'key','up').d(500,'key','right').d(800,'key','right').d(800,'key','back')
d.d(200,'move',960,540,500).d(620,'label','mini').d(300,'key','back').d(230,'key','back').d(1300,'hold',800)
for k in ('down','right','right','right','down','right'): d.d(330,'key',k)
d.d(500,'hold',800).d(1300,'off').d(100,'tab',5).d(300,'hold',2500).d(900,'hold',800).d(100,'on').d(2600,'off'); d.save('sd')
h=S(); h.d(300,'hold',2500).d(400,'tab',6).d(600,'hold',2500).d(700,'on').d(500,'key','down').k('right','right','right',gap=330).d(700,'key','ok').d(600,'hold',3000).d(1200,'hold',1500)
for _ in range(6): h.d(130,'key','right')
h.d(900,'key','right').d(500,'key','right').d(600,'key','ok').d(1300,'key','back').d(500,'label','x')
for x in 'light': h.d(190,'type',x)
h.d(500,'hold',2500).d(900,'hold',2500).d(1500,'move',540,184,800).d(1100,'press').d(110,'release').d(1500,'off'); h.save('sh')
