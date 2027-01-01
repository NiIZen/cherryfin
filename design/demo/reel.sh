# reel.sh <script.json> <folder> <secs> [mock] : plays a recording script on the TV with the recording build, then puts the installed program back
cp "$1" serve/reel.json; F="$2"; T=$3; V=http://PC-ADRESSE
python -X utf8 shotreel.py "$F" > "$F.log" 2>&1 & W=$!
python -X utf8 reel/demo.py 8769 $((T+20)) $MARG > mock.txt 2>&1 & M=$!; P="\"testServer\":\"$V:8769\",\"set\":$(cat reelset.json)"
echo "{\"id\":\"org.cherryfin.nativetv\",\"params\":{\"reel\":\"$V:8767/reel.json\",\"locale\":\"en-US\",$P}}" > serve/launch.json
bash srv.sh "$(cat guard.txt shotcmd.txt)
$(sed -n 1p swap.txt)
app closeByAppId '{\"id\":\"org.cherryfin.nativetv\"}' >/dev/null; sleep 1; [ -f \$A/keep ] || cp -p \$A/cherryfin-native \$A/keep; curl -s -o \$A/new $V:8767/reelbin && chmod 755 \$A/new && mv \$A/new \$A/cherryfin-native
: > \$A/data/log.txt; echo '{\"Seerr\":{\"url\":\"$V:8769/seerr\",\"key\":\"demo\"}}' > \$A/data/test-services.json
app launch \"\$(curl -s $V:8767/launch.json)\" >/dev/null
sleep 6; n=0; while [ \$n -lt $T ] && luna-send -n 1 luna://com.webos.applicationManager/getForegroundAppInfo '{}' | grep -q org.cherryfin.nativetv; do sleep 1; n=\$((n+1)); done; echo dauer \$n
if grep -qa 'camera \"' \$A/data/log.txt; then echo KAMERA; else app closeByAppId '{\"id\":\"org.cherryfin.nativetv\"}' >/dev/null; fi; sleep 1; mv \$A/keep \$A/cherryfin-native; rm -f \$A/data/test-*.json; md5sum \$A/cherryfin-native; grep -aE 'panic|reel|fatal|language|no picture' \$A/data/log.txt | tail -12 | cut -c1-200; tail -14 \$A/data/log.txt | cut -c1-220; dmesg 2>/dev/null | grep -iE \"cherry|oom|killed\" | tail -4 | cut -c1-200" $((T+25)) | tail -40
o=-1; while :; do c=$(wc -l < "$F/heads.jsonl"); [ "$c" = "$o" ] && break; o=$c; sleep 2; done; kill $W $M 2>/dev/null; tail -2 "$F.log"; ls "$F" | wc -l
