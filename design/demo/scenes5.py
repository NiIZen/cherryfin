# 0.9.8: Liquid Glass with the new time line
from scenes import S
e=S(); e.d(300,'hold',2500).d(400,'tab',1).d(400,'hold',2000).d(400,'tab',0).d(400,'hold',800).d(300,'tab',8).d(400,'hold',500).d(700,'on').d(400,'move',1450,414,700).d(850,'press').d(110,'release').d(900,'key','down').d(700,'key','ok').d(1500,'label','x')
e.tab('home',700).d(1500,'key','down').d(200,'key','down').k('down',gap=500).d(500,'hold',800).k('right','right','down',gap=380).d(600,'context').k('down','down',gap=500).d(700,'key','back').d(300,'label','x')
e.tab('movies',10).d(900,'key','down').k('right','right','right','down',gap=350).d(300,'hold',600).d(700,'key','ok').d(200,'hold',2500).d(400,'hold',800).d(1700,'key','right').k('right','right',gap=300).d(800,'off').d(200,'film').d(560,'on')
e.d(900,'move',960,540,600).d(800,'press').d(110,'release').d(900,'move',1802,877,600).d(750,'press').d(110,'release').k('up',gap=700).k('right',gap=600).d(1300,'key','back').d(300,'label','line').d(0,'move',820,956,800).d(1000,'hold',900).d(200,'move',1180,956,1500).d(1700,'hold',900).d(900,'off'); e.save('se')
