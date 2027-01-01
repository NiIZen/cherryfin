# take.sh <script> <folder> ... : records one after the other
while [ $# -gt 1 ]; do echo "== $2 $(date +%T)"; mkdir -p "$2"; bash reel.sh $1.json $2 260 2>&1 | cut -c1-170 | grep -E "KAMERA|dauer|OFFEN|LAEUFT|panic|reel|cherryfin-native|^[0-9]+$|^[0-9]+  "; python over.py $2 30 2>&1 | tail -1; shift 2; done; date +%T
