#!/bin/bash
# Render surfaces to PNG for design review, without running the app:
#   scripts/preview/scenarios.sh <out-dir> [only]      (build the UI first: npm run vite:build)
#   PREVIEW_LANG=qps scripts/preview/scenarios.sh <out-dir>   in the test language: each view also lists the text it
#   shows unmarked, which the catalogues left out (APP-11 AC8). Text from fixtures (names, apps) is English on purpose.
#   PREVIEW_LANG=ne: in नेपाली, each view also lists the text it shows with English words or 0–9 in it.
#   PREVIEW_FIT=1: each view also lists text cut off by its box, out past its sides, or over other text (APP-11 AC9).
# Each view loads in an offscreen WKWebView with a mocked Tauri runtime (mock.js + fixtures.js).
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"; DIST="$HERE/../../dist"; OUT="${1:-$HERE/out}"; ONLY="$2"; mkdir -p "$OUT"
[ -f "$HERE/fixtures.js" ] || "$HERE/make-fixtures.sh"
PORT=1499
python3 -m http.server $PORT --directory "$DIST" >/dev/null 2>&1 & SRV=$!; trap "kill $SRV" EXIT; sleep 0.6
GLASS="radial-gradient(120% 120% at 20% 0%, #3b4a6b, #2a2633 70%)"
DESK="linear-gradient(135deg, #5d6f8c, #8b7d74 60%, #4b5466)"
WIN="linear-gradient(#14182c,#14182c)"
# (a scenario that clicks by its words matches English, which the test language keeps, and नेपाली)
snap() { [ -n "$ONLY" ] && [ "$ONLY" != "$1" ] && return 0; echo "$3" > "$OUT/$1.js"; swift "$HERE/snap.swift" "http://localhost:$PORT/?view=$2${PREVIEW_LANG:+&lang=$PREVIEW_LANG}${PREVIEW_FIT:+&fit=1}" "$4" "$5" "$OUT/$1.png" "$OUT/$1.js" "$6"; }
STATUS='__emit("status",{phase:"working",next:278,nextLong:false,held:null,paused:0,breakLeft:null,snoozesLeft:2,worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300});'
snap panel panel "$STATUS" 340 452 "$GLASS"
# your breaks (TYP-2/3/9): Break now ▸ open, Custom…, the ready row, one of your breaks running
CLICK() { echo "setTimeout(() => document.querySelector('$1').click(), ${2:-300});"; }
snap panel-break panel "$STATUS $(CLICK '[data-nav=break]')" 340 452 "$GLASS"
snap panel-snooze panel "$STATUS $(CLICK '[data-nav=snooze]')" 340 452 "$GLASS"
snap panel-snooze-none panel "${STATUS/snoozesLeft:2/snoozesLeft:0} $(CLICK '[data-nav=snooze]')" 340 452 "$GLASS"
snap panel-custom panel "$STATUS setTimeout(() => __emit('panel-open',{custom:true}), 300);" 340 452 "$GLASS"
# APP-12: Quit asks first
snap panel-quit panel "$STATUS $(CLICK '[data-nav=quit]')" 340 452 "$GLASS"
snap panel-ready panel '__emit("status",{phase:"working",next:278,nextLong:false,held:null,paused:0,breakLeft:null,snoozesLeft:2,worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300,ready:{id:"lunch",name:"Lunch",icon:"fork"}});' 340 452 "$GLASS"
snap panel-snooze panel "$STATUS $(CLICK '[data-nav=snooze]')" 340 452 "$GLASS"
# out of snoozes (DSC-2/3): the row says why
snap panel-snooze-out panel '__emit("status",{phase:"working",next:278,nextLong:false,held:null,paused:0,breakLeft:null,snoozesLeft:0,snoozeOut:"No snoozes left until you take a break",worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300});'" $(CLICK '[data-nav=snooze]')" 340 452 "$GLASS"
# Strict (DSC-3): the row says so, and offers the strictness
snap panel-snooze-strict panel "setTimeout(() => { __emit('settings', { ...window.__MOCK__.get_settings, strictness: 'strict' }); __emit('status',{phase:'working',next:278,nextLong:false,held:null,paused:0,breakLeft:null,snoozesLeft:0,snoozeOut:\"Strict mode: breaks can't be snoozed\",worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300}); $(CLICK '[data-nav=snooze]') }, 200);" 340 452 "$GLASS"
snap panel-away panel '__emit("status",{phase:"away",next:754,nextLong:false,held:null,paused:0,breakLeft:null,snoozesLeft:2,worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300,awayFor:100,freshAt:180});' 340 452 "$GLASS"
snap panel-away-fresh panel '__emit("status",{phase:"away",next:754,nextLong:false,held:null,paused:0,breakLeft:null,snoozesLeft:2,worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300,awayFor:412,freshAt:180});' 340 452 "$GLASS"
snap panel-own panel '__emit("status",{phase:"break",next:1200,nextLong:false,held:null,paused:0,breakLeft:-1325,snoozesLeft:2,worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300,own:{id:"stepping-out",name:"Stepping out",icon:"door",open:true},ready:null});' 340 452 "$GLASS"
# Smart Pause (SMP-9): a hold before the break is due, and a due break waiting for it
snap panel-holding panel '__emit("status",{phase:"working",next:278,nextLong:false,held:null,holding:"Microphone in use · zoom.us",paused:0,breakLeft:null,snoozesLeft:2,worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300});' 340 452 "$GLASS"
snap panel-held panel '__emit("status",{phase:"held",next:0,nextLong:false,held:"Video playing · Safari",holding:"Video playing · Safari",paused:0,breakLeft:null,snoozesLeft:2,worked:2820,breaks:3,interval:1200,breakFor:20,longFor:300});' 340 452 "$GLASS"
HU='{kind:"heads-up",next:"short",length:20,secs:42,total:60,canSnooze:true,canSkip:true,preview:false}'
snap toast toast "__emit('toast',$HU); __emit('toast-tick',{secs:42,total:60});" 420 116 "$GLASS"
snap toast-hover toast "__emit('toast',$HU); __emit('toast-tick',{secs:42,total:60}); __emit('toast-hover',{inside:true});" 420 116 "$GLASS"
snap toast-long toast '__emit("toast",{kind:"heads-up",next:"long",length:300,secs:58,total:60,canSnooze:false,snoozeOut:"No snoozes left today",canSkip:false,preview:false}); __emit("toast-tick",{secs:58,total:60}); __emit("toast-key",{key:true});' 420 116 "$GLASS"
# Strict (DSC-1/3): nothing but Start now
snap toast-strict toast '__emit("toast",{kind:"heads-up",next:"short",length:20,secs:42,total:60,canSnooze:false,canSkip:false,preview:false}); __emit("toast-tick",{secs:42,total:60});' 420 116 "$GLASS"
snap toast-welcome toast '__emit("toast",{kind:"welcome",awaySecs:262,long:false,undoSecs:20,preview:false});' 420 116 "$GLASS"
snap toast-ready toast '__emit("toast",{kind:"ready",id:"lunch",name:"Lunch",icon:"fork",preview:false});' 420 116 "$GLASS"
snap toast-welcome-long toast '__emit("toast",{kind:"welcome",awaySecs:2820,long:true,undoSecs:20,preview:false}); setTimeout(() => window.dispatchEvent(new Event("focus")), 200);' 420 116 "$GLASS"
# NOT-3 / NOT-4
snap toast-smart toast '__emit("toast",{kind:"smart",eyebrow:"Microphone in use · zoom.us",title:"Breaks paused during your call",hold:"microphone",preview:false});' 420 116 "$GLASS"
snap toast-smart-app toast '__emit("toast",{kind:"smart",eyebrow:"Full screen · Keynote",title:"Breaks paused for this app",hold:"fullscreen",preview:false});' 420 116 "$GLASS"
snap toast-keepawake toast '__emit("toast",{kind:"keepawake",tools:["Amphetamine"],preview:false});' 420 116 "$GLASS"
# APP-14: a new version is out
snap toast-update toast '__emit("toast",{kind:"update",version:"1.1.0",preview:false});' 420 116 "$GLASS"
# APP-10: a version that can be installed
snap toast-update-install toast '__emit("toast",{kind:"update",version:"1.1.0",installable:true,preview:false});' 420 116 "$GLASS"
snap toast-was toast '__emit("toast",{kind:"welcome",awaySecs:2820,long:true,undoSecs:20,maybe:{id:"lunch",name:"Lunch",icon:"fork"},preview:false});' 420 116 "$GLASS"
# break screen: view + progress as the stage sends them (BreakView / Progress)
brk() { echo "__emit('break',{view:{kind:'$1',secs:$2,skipIn:$3,canSnooze:$4,own:null,messages:null,message:2,seed:0,lockButton:true,escEsc:'skip',background:'$5',preview:${6:-false}},progress:{elapsed:$7,secs:$2,skipIn:$8,canEnd:$9,overtime:${10}}});"; }
snap overlay overlay "$(brk short 20 5 true frosted false 2 3 false false)" 1200 750 "$DESK"
snap overlay-skip overlay "$(brk short 20 5 true frosted false 17 0 false false)" 1200 750 "$DESK"
snap overlay-overtime overlay "$(brk long 300 5 true frosted false 374 0 true true)" 1200 750 "$DESK"
snap overlay-strict-dusk overlay "$(brk long 300 null false dusk true 40 null false false)" 1200 750 "$DESK"
snap overlay-long-end overlay "$(brk long 300 5 true frosted false 250 0 true false)" 1200 750 "$DESK"
# the battery beside the clock (BRK-13): on battery, low, charging, and none (plugged in and full, or no battery)
BAT() { echo "setTimeout(() => __emit('battery',$1), 200);"; }
snap overlay-battery overlay "$(brk short 20 5 true frosted false 2 3 false false) $(BAT '{percent:64,charging:false,low:false}')" 1200 750 "$DESK"
snap overlay-battery-low overlay "$(brk short 20 5 true frosted false 2 3 false false) $(BAT '{percent:18,charging:false,low:true}')" 1200 750 "$DESK"
snap overlay-battery-charging overlay "$(brk short 20 5 true frosted false 2 3 false false) $(BAT '{percent:64,charging:true,low:false}')" 1200 750 "$DESK"
snap overlay-battery-none overlay "$(brk short 20 5 true frosted false 2 3 false false) $(BAT null)" 1200 750 "$DESK"
snap overlay-battery-preview-dusk overlay "$(brk long 300 5 true dusk true 40 0 false false) $(BAT '{percent:18,charging:false,low:true}')" 1200 750 "$DESK"
# your break types (TYP-5/6): own(<id|null> <name> <icon> <secs> <open> <elapsed> <canCancel>)
own() { echo "__emit('break',{view:{kind:'own',secs:$4,skipIn:null,canSnooze:false,own:{id:$1,name:'$2',icon:'$3',open:$5},messages:null,message:1,seed:0,lockButton:true,escEsc:'skip',background:'dusk',preview:false},progress:{elapsed:$6,secs:$4,skipIn:null,canEnd:true,overtime:false,canCancel:$7}});"; }
snap overlay-walk overlay "$(own "'walk'" Walk walk 900 false 34 true)" 1200 750 "$DESK"
snap overlay-back overlay "$(own "'stepping-out'" 'Stepping out' door 0 true 1325 false)" 1200 750 "$DESK"
snap overlay-custom overlay "$(own null 'Custom break' mark 1200 false 300 false)" 1200 750 "$DESK"
# a long message of your own: it wraps, balanced, within the card
snap overlay-long-message overlay "$(own "'walk'" Walk walk 900 false 34 true | sed "s/messages:null/messages:['Stand up, roll your shoulders back, look at something far away and take three slow breaths before you sit down again']/")" 1200 750 "$DESK"
snap orb orb '__emit("countdown",{secs:2,total:3,run:1});' 176 176 "$DESK"
snap orb-last orb '__emit("countdown",{secs:3,total:3,run:1}); setTimeout(() => __emit("countdown",{secs:2,total:3,run:1}), 700); setTimeout(() => __emit("countdown",{secs:1,total:3,run:1}), 1400);' 176 176 "$DESK"
snap orb-ten orb '__emit("countdown",{secs:7,total:10,run:1});' 176 176 "$DESK"
snap countdown countdown '__emit("countdown",{secs:4,total:5,run:1});' 56 56 "$DESK"
# no glass round them (PRE-2): the halo keeps the skeleton readable on a white page too
PAGE="linear-gradient(#f6f6f4,#f6f6f4)"
snap orb-white orb '__emit("countdown",{secs:2,total:3,run:1});' 176 176 "$PAGE"
snap countdown-white countdown '__emit("countdown",{secs:4,total:5,run:1});' 56 56 "$PAGE"
snap pill hugger '__emit("pill",{icon:"lock",text:"Skip unlocks in 3s"});' 200 40 "$GLASS"
# check-ins (CHK): the page is transparent (the orb is native glass), so these show it on the glass colour
RV() { echo "__emit('check-in',{items:[$1],held:${2:-false},secs:${3:-6},pos:'top-center',dim:false,ripple:false,hidden:true,preview:${4:-false}});"; }
BLINK="{id:'blink',kind:'blink',name:'Blink',message:'Close your eyes slowly, twice',icon:'eye'}"
POSTURE="{id:'posture',kind:'posture',name:'Sit up tall',message:'Shoulders back, chin level',icon:'leaf'}"
WATER="{id:'check-in-1',kind:'custom',name:'Drink some water',message:'A glass now, before the next call',icon:'drop'}"
# window = glass (60 pt orb, +46 per extra check-in) + 14 pt margin all round
snap check-in-blink check-in "$(RV "$BLINK")" 88 88 "$GLASS"
snap check-in-posture check-in "$(RV "$POSTURE")" 88 88 "$GLASS"
snap check-in-held check-in "$(RV "$WATER" true 120)" 88 88 "$GLASS"
snap check-in-together check-in "$(RV "$BLINK,$POSTURE,$WATER" false 6 true)" 180 88 "$GLASS"
snap check-in-done check-in "$(RV "$WATER" true 120) $(CLICK '.check-in' 1500)" 88 88 "$GLASS"
# Skeleton look (CHK-5): a filmstrip. Animations run for real here (the snapper's freeze is lifted) and the
# timeline is paused at a moment: building itself (in-<ms>), then flying apart as it goes (out-<ms>)
SK() { echo "${1/hidden:true/look:'skeleton',hidden:true}"; }
LIVE="document.querySelectorAll('style').forEach((s) => s.textContent.includes('animation-duration: 0s') && s.remove());"
AT() { echo "setTimeout(() => document.getAnimations().forEach((a) => { a.pause(); a.currentTime = $1; }), 60);"; }
OUT() { echo "setTimeout(() => { const old = new Set(document.getAnimations()); old.forEach((a) => a.finish()); __emit('check-in', null);
  setTimeout(() => document.getAnimations().filter((a) => !old.has(a)).forEach((a) => { a.pause(); a.currentTime = $1; }), 60); }, 80);"; }
for ms in 200 450 700 1500; do snap "check-in-skel-in-$ms" check-in "$LIVE $(SK "$(RV "$POSTURE")") $(AT $ms)" 112 112 "$DESK"; done
for ms in 150 350 600 850; do snap "check-in-skel-out-$ms" check-in "$LIVE $(SK "$(RV "$BLINK")") $(OUT $ms)" 112 112 "$DESK"; done
snap check-in-skel-together check-in "$(SK "$(RV "$BLINK,$POSTURE,$WATER" false 6 true)")" 232 112 "$GLASS"
snap check-in-skel-white check-in "$(SK "$(RV "$WATER")")" 112 112 "${PAGE:-linear-gradient(#f6f6f4,#f6f6f4)}"
snap main-check-ins-look "main&page=check-ins" "" 940 660 "$WIN"
# Smart Pause (SMP): exclusions, chosen apps, the add-an-app menu
snap main-smart "main&page=smart" "" 940 "${TALL:-1100}" "$WIN"
snap main-smart-add "main&page=smart" "$(CLICK '.applist .addapp .link')" 940 660 "$WIN"
for pg in today week breaks alerts screen sounds check-ins discipline data about; do snap "main-$pg" "main&page=$pg" "" 940 "${TALL:-660}" "$WIN"; done
# APP-14: About's answer to Check for updates, in place
for st in checking current newer failed; do
  snap "main-about-$st" "main&page=about" "setTimeout(() => __emit('update', {state:'$st',version:'1.1.0'}), 300);" 940 "${TALL:-660}" "$WIN"
done
# APP-10: Install and restart, and how the install goes
for st in installable downloading ready restarting install-failed by-hand; do
  [ $st = installable ] && u="{state:'newer',version:'1.1.0',installable:true}" || u="{state:'$st',version:'1.1.0'}"
  snap "main-about-$st" "main&page=about" "setTimeout(() => __emit('update', $u), 300);" 940 "${TALL:-660}" "$WIN"
done
# a snoozed break: the interval stays, the line under it says when the break comes now
snap main-breaks-snoozed "main&page=breaks" "setTimeout(() => __emit('status', {phase:'working',next:874,snoozed:true}), 300);" 940 660 "$WIN"
snap main-breaks-types "main&page=breaks" "setTimeout(() => document.querySelector('.types').scrollIntoView(), 300);" 940 660 "$WIN"
snap main-breaks-delete "main&page=breaks" "setTimeout(() => { document.querySelector('.types').scrollIntoView(); document.querySelector('.types li:nth-child(3) .tdel').click(); }, 300);" 940 660 "$WIN"
snap main-breaks-sheet "main&page=breaks" "$(CLICK '.types .trow')" 940 660 "$WIN"
snap main-breaks-sheet-back "main&page=breaks" "$(CLICK '.types li:nth-child(4) .trow')" 940 660 "$WIN"
# SCH-3: work hours with the same hours every day; then per day (Same hours every day off): a short Saturday, an
# overnight Friday, Sunday off, all day on Thursday; the same with Work hours off (all dimmed), and at the narrowest width
HOURS() { echo "setTimeout(() => { __emit('settings', { ...window.__MOCK__.get_settings, workHours: $1, workSameHours: ${2:-false}, workDays: ['Mon','Tue','Wed','Thu','Fri','Sat'], workByDay: { Thu: {start:'08:00',end:'08:00'}, Fri: {start:'22:00',end:'02:00'}, Sat: {start:'10:00',end:'13:00'} } }); setTimeout(() => [...document.querySelectorAll('.card')].at(-1).scrollIntoView(), 100); }, 300);"; }
snap main-breaks-hours "main&page=breaks" "$(HOURS true true)" 940 "${TALL:-760}" "$WIN"
snap main-breaks-days "main&page=breaks" "$(HOURS true)" 940 "${TALL:-760}" "$WIN"
snap main-breaks-days-off "main&page=breaks" "$(HOURS false)" 940 "${TALL:-760}" "$WIN"
snap main-breaks-days-narrow "main&page=breaks" "$(HOURS true)" 820 "${TALL:-760}" "$WIN"
# the narrowest the window goes (its min_inner_size)
snap main-sounds-narrow "main&page=sounds" "" 820 "${TALL:-900}" "$WIN"
# PRE-1: a 60 s interval caps the 60 s heads-up at half of it, and the row says so
snap main-alerts-cap "main&page=alerts" "setTimeout(() => __emit('settings', { ...window.__MOCK__.get_settings, shortEverySecs: 60, headsUpLead: 60, headsUp: true }), 300);" 940 660 "$WIN"
snap main-alerts-back "main&page=alerts" "setTimeout(() => [...document.querySelectorAll('.card h3')].find((h) => /come back|तपाईं फर्केपछि/.test(h.textContent)).scrollIntoView(), 300);" 940 660 "$WIN"
snap main-sounds-themes "main&page=sounds" "" 940 "${TALL:-760}" "$WIN"
snap main-sounds-sheet "main&page=sounds" "$(CLICK '.choice.mine .edit')" 940 "${TALL:-900}" "$WIN"
snap main-sounds-delete "main&page=sounds" "$(CLICK '.choice.mine .edit') setTimeout(() => document.querySelector('.sheetfoot .ghost').click(), 600); setTimeout(() => { document.querySelector('.sheetfoot .danger').click(); setTimeout(() => document.body.setAttribute('data-errs', JSON.stringify(window.__errors)), 100); }, 900);" 940 "${TALL:-760}" "$WIN"
snap main-sounds-sheet-error "main&page=sounds" "$(CLICK '.choice.mine .edit') setTimeout(() => document.querySelector('[data-slot=ready] .link').click(), 700);" 940 "${TALL:-900}" "$WIN"
snap main-check-ins-sheet "main&page=check-ins" "$(CLICK '.types li:nth-child(3) .trow')" 940 660 "$WIN"
snap main-breaks-sheet-short "main&page=breaks" "$(CLICK '.types .trow')" 820 480 "$WIN"
# Data & privacy (HIS-6): Delete all asks first
DELALL="setTimeout(() => [...document.querySelectorAll('.card .link')].find((b) => /Delete all|सबै मेटाउनुहोस्/.test(b.textContent)).click(), 300);"
snap main-data-delete "main&page=data" "$DELALL" 940 660 "$WIN"
# Keep history for: a shorter time that would delete days asks first
snap main-data-keep "main&page=data" "window.__MOCK__.history_days_before = {days: 4, from: \"2026-09-06\"}; setTimeout(() => [...document.querySelectorAll('.seg button')].find((b) => /3 months|३ महिना/.test(b.textContent)).click(), 300);" 940 660 "$WIN"
# HIS-9: the history file couldn't be used at launch: the toast, then Data & privacy (the page reads data_info as it
# opens, so these start on Today, swap the answer and go to it)
HDIR='/Users/you/Library/Application Support/local.sustau'
DAMAGED="{kind:'fresh-after-damage',broken:'$HDIR/sustau.db.broken-2026-12-07',error:'not a database'}"
UNAVAIL="{kind:'unavailable',path:'$HDIR/sustau.db',diskFull:false,error:'unable to open database file'}"
FULL="{kind:'unavailable',path:'$HDIR/sustau.db',diskFull:true,error:'database or disk is full'}"
snap toast-history toast "__emit('toast',{kind:'history',problem:$DAMAGED,preview:false});" 420 116 "$GLASS"
snap toast-history-unavailable toast "__emit('toast',{kind:'history',problem:$UNAVAIL,preview:false});" 420 116 "$GLASS"
snap toast-history-full toast "__emit('toast',{kind:'history',problem:$FULL,preview:false});" 420 116 "$GLASS"
GODATA="setTimeout(() => __emit('goto','data'), 300);"
snap main-data-damaged "main&page=today" "window.__MOCK__.data_info = {path:'$HDIR/sustau.db',bytes:24576,segments:3,events:2,days:1,demo:0,firstDay:'2026-12-07',problem:$DAMAGED}; $GODATA" 940 660 "$WIN"
snap main-data-unavailable "main&page=today" "window.__MOCK__.data_info = {path:'$HDIR/sustau.db',problem:$UNAVAIL}; $GODATA" 940 660 "$WIN"
snap main-data-full "main&page=today" "window.__MOCK__.data_info = {path:'$HDIR/sustau.db',problem:$FULL}; $GODATA" 940 660 "$WIN"
# General (APP-6/7): launch at login, the shortcuts (one refused by macOS, one recording, one taken already)
snap main-general "main&page=general" "" 940 "${TALL:-900}" "$WIN"
snap main-general-recording "main&page=general" "$(CLICK '.kbd.rec.empty')" 940 "${TALL:-900}" "$WIN"
snap main-general-taken "main&page=general" "setTimeout(() => [...document.querySelectorAll('.row')].find((r) => /Coffee|कफी/.test(r.textContent)).querySelector('.kbd.rec').click(), 300); setTimeout(() => window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyB', key: 'b', ctrlKey: true, altKey: true })), 600);" 940 "${TALL:-900}" "$WIN"
snap main-general-approval "main&page=general" "window.__MOCK__.login_item = { status: 'needs-approval', bundle: '/Applications/sustau.app' }; setTimeout(() => window.dispatchEvent(new Event('focus')), 200);" 940 660 "$WIN"
# ACC-4/5: Reduce Transparency and Increase Contrast, forced with ?display= (src/lib/display.ts). Under Reduce
# Transparency the native glass is the opaque --solid, so that's the page's backdrop; the break screen is dusk
# whatever its setting (frosted here).
SOLID="linear-gradient(#212645,#212645)"
for d in rt ic rt,ic; do
  n=${d/,/-}; B=$([ "$d" = ic ] && echo "$GLASS" || echo "$SOLID")
  snap "a11y-$n-toast" "toast&display=$d" "__emit('toast',$HU); __emit('toast-tick',{secs:42,total:60});" 420 116 "$B"
  snap "a11y-$n-panel" "panel&display=$d" "$STATUS" 340 452 "$B"
  snap "a11y-$n-panel-snooze" "panel&display=$d" "$STATUS $(CLICK '[data-nav=snooze]')" 340 452 "$B"
  snap "a11y-$n-overlay-battery" "overlay&display=$d" "$(brk short 20 5 true frosted false 2 3 false false) $(BAT '{percent:18,charging:false,low:true}')" 1200 750 "$DESK"
  snap "a11y-$n-overlay" "overlay&display=$d" "$(brk short 20 5 true frosted false 2 3 false false) setTimeout(() => document.querySelector('.snooze button').click(), 300);" 1200 750 "$DESK"
  snap "a11y-$n-main" "main&page=breaks&display=$d" "" 940 660 "$WIN"
  snap "a11y-$n-sheet" "main&page=breaks&display=$d" "$(CLICK '.types .trow')" 940 660 "$WIN"
  snap "a11y-$n-today" "main&page=today&display=$d" "" 940 660 "$WIN"
done
# Activity (HIS-5): every chart's Table view, and a tooltip by keyboard focus
TABLES="setTimeout(() => document.querySelectorAll('.chart .cright .link').forEach((b) => b.click()), 400);"
snap main-today-table "main&page=today" "$TABLES" 940 "${TALL:-900}" "$WIN"
snap main-week-table "main&page=week" "$TABLES" 940 "${TALL:-1300}" "$WIN"
snap main-today-tip "main&page=today" "setTimeout(() => document.querySelector('.tl-seg.k-break')?.focus(), 400);" 940 660 "$WIN"
snap main-week-tip "main&page=week" "setTimeout(() => document.querySelectorAll('.heat .cell')[30]?.focus(), 400);" 940 900 "$WIN"
