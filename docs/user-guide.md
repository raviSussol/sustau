# sustau user guide

How to use sustau day to day. Installing: [README](../README.md#install). The exact rules behind each feature are
in the [specs](../specs/product/overview.md); this guide links to them where it helps.

- [The menu bar, the panel and the window](#the-menu-bar-the-panel-and-the-window)
- [Breaks](#breaks)
- [Your break types](#your-break-types)
- [Time away](#time-away)
- [Smart Pause](#smart-pause)
- [Check-ins](#check-ins)
- [Sounds](#sounds)
- [Activity](#activity)
- [Shortcuts and keys](#shortcuts-and-keys)
- [Data & privacy](#data--privacy)
- [Accessibility](#accessibility)
- [Updating and removing sustau](#updating-and-removing-sustau)

## The menu bar, the panel and the window

sustau lives in the menu bar and has no Dock icon, except while its window is open.

- **The menu-bar item** shows the sustau mark and the time to the next break ("12m", "45s"). Choose the icon alone
  or the time alone in Settings › General › *Menu bar shows*. The mark shows what sustau is doing: its ring fills as
  you work, and it changes when breaks are held, paused, outside work hours, on a break, or when you're away.
- **The panel** (click the item): the next break in a ticking clock, chips for today's screen time and breaks (they
  open Activity) and for Smart Pause, and four tiles: **Break now ▸** (your break types and *Custom…*), **Long
  break**, **Snooze ▸** (5, 10 or 15 min) and **Pause ▸** (30 min, 1 hour or until tomorrow), or **Resume** while
  paused. The gear opens Settings; the button at the bottom right quits sustau, after asking (turn the question
  off in Settings › General › *Ask before quitting*).
- **The menu** (right-click the item): *Take a break ▸*, snooze, pause, Settings and Quit (it asks in the panel).
  In the window, ⌘Q asks too.
- **The window** has two groups: **Activity** (Today, This week) and **Settings** (General, Breaks, Heads-up &
  alerts, Break screen, Sounds, Check-ins, Smart Pause, Discipline, Data & privacy, About). Changes apply at once,
  and pages with pop-ups have **Preview** buttons to see them.
- **Help and About.** While the window is open, the **Help** menu has the *sustau User Guide* and *Release Notes*
  for your version, *Report an Issue…* (a new GitHub issue with your sustau and macOS versions filled in, which you
  can change before you submit it) and *sustau on GitHub*. Each opens in your browser. Settings › About (also
  *sustau › About sustau*) shows your version, the licence and the same links.
- **New versions.** Once a day sustau asks GitHub whether a newer version is out; if one is, a notice says so once:
  **Install and restart** installs it ([below](#updating-and-removing-sustau)), **What's new** opens its page,
  **Later** keeps it quiet until the next one. *Check for Updates…* (Help menu) or **Check for updates** on
  Settings › About checks by hand. The request sends only sustau's version; turn the daily check off in Settings ›
  General › *Check for updates*.

sustau turns on *Launch at login* the first time it runs; Settings › General switches it off and on.

## Breaks

**The rhythm** (Settings › Breaks). A short break after every 20 minutes at the Mac, 20 seconds long; every third
break is a long one, 5 minutes. Only time you're actually using the Mac counts ([time away](#time-away)). The page
sums up your rhythm in a sentence. Change the interval and lengths, turn long breaks off, or set **work hours**
to have no breaks or reminders outside them:

- With **Same hours every day** on, pick the days and one From–To for all of them. The end can be after midnight
  (22:00 to 02:00): those hours belong to the day they start.
- Turn it off to give each day its own row, Monday first, with its switch and its own From–To: say 09:00–18:00 on
  weekdays and 10:00–13:00 on Saturday. A day starts with the shared hours; turn *Same hours every day* back on
  and every day uses them again, while each day's own are kept for next time.
- A From equal to its To means all day.

**Before a break** (Settings › Heads-up & alerts):

- **The heads-up**: a small toast a minute before the break, at the top of the display with the mouse (centre or
  right). **Start now** takes the break at once; **+1**, **+5** and **+15 min** snooze it (not in Strict). It goes by
  itself if you ignore it.
- **The last seconds**: a countdown in the middle of the screen (*Centre orb*), beside the pointer (*Cursor
  countdown*), or none, for the last 3, 5 or 10 seconds.

**The break screen** covers every display, above full-screen apps. It shows a message, the time left and the time
of day, with the battery beside it while your Mac is on battery (in red at 20% or less) or charging. It has these
buttons:

- **Skip**: skips this break. It counts as used: the next one comes a full interval later.
- **Snooze ▾**: +1 or +5 minutes (not in Strict).
- **End break**: on long breaks, once most of the break has passed (it then replaces Skip); always on your own break
  types. Short breaks don't have it.
- **Lock screen**: locks the Mac; the break keeps counting while it's locked.

Pressing **Esc twice** skips the break (or snoozes it, or does nothing: Settings › Discipline; in Strict it never
skips or snoozes). When the break ends,
the app you were using is in front again. In Settings › Break screen: the background (*Frosted glass*, your
*Wallpaper* blurred, or *Dusk*), the messages, **Wait for Done** (the break waits for you to click Done instead of
ending by itself), **Keep Mac awake** during breaks (long breaks only by default), and **Show battery**.

**How firm breaks are** (Settings › Discipline):

- **Relaxed**: Skip any time.
- **Balanced** (the default): Skip unlocks after a few seconds, shown as a filling ring.
- **Strict**: no Skip and no Snooze. A short break has only *Lock screen*, and the break keeps counting while the Mac
  is locked. You can still pause sustau before a break.

**Snooze limits** (Settings › Discipline): how many snoozes a day and in a row; 0 means no limit (Strict
has none, whatever the limits). Once you're out,
the snooze buttons go and the panel says why. **End break on long breaks** sets how much of a long break must pass
before *End break* appears: 50 %, 80 % (the default), or never.

**Start or pause by hand**: *Break now*, *Long break* and *Pause* in the panel or the menu, or their
[shortcuts](#shortcuts-and-keys). A pause resumes by itself; nothing is skipped while paused.

The rules: [scheduling](../specs/product/scheduling.md), [before a break](../specs/product/before-a-break.md),
[break screen](../specs/product/break-screen.md), [discipline](../specs/product/discipline.md).

## Your break types

Breaks of your own, on Settings › Breaks › *Your breaks*. sustau starts with:

| Type | Length | When it starts |
|---|---|---|
| Lunch | 45 min | locks the Mac |
| Walk | 15 min | shows the break screen |
| Coffee | 10 min | shows the break screen |
| Stepping out | until you're back | locks the Mac; counts as time away |

Edit, reorder, turn off or delete them, or add your own: a name, an icon, a length (or *Until I'm back*), whether it
shows the break screen or locks the Mac, whether it keeps the Mac awake, whether it **counts as a break** in
Activity, and its own messages.

- **Start one** from the panel's *Break now ▸*, the menu's *Take a break ▸*, or a shortcut you give it (Settings ›
  General). **Custom…** asks for a length and starts a one-off break.
- **During it**: **End break** whenever you're done (the time taken is recorded), or **Cancel** in the first minute
  if you started it by mistake (nothing is recorded). *Until I'm back* shows the time away counting up and **I'm
  back**; it also ends when you come back to the Mac.
- **Reminders**: *Remind me at a set time* gives a type a time and days. Then "Lunch is ready when you are" appears,
  with **Start**, **In 10 min** and **Skip today**, and the panel keeps a *Lunch is ready · Start* row for an hour.
  Short breaks due just before it are dropped. If you were away at that time for long enough, the welcome back
  asks "was that Lunch?".
- Taking one of your breaks restarts the rhythm: the next break is a full interval after it.

The rules: [your break types](../specs/product/break-types.md).

## Time away

sustau notices when you aren't at the Mac (no keyboard or mouse for a minute, the screen locked, asleep or the
screensaver) and stops counting.

- **A short absence** passes silently: your work stretch carries on.
- **A long one** (3 minutes by default, Settings › Heads-up & alerts › *Fresh start after*) counts as a break you
  took: the count starts over. Back at the Mac, a toast says "You were away 12 min" with **Fresh start**. Close it
  (×, Esc or a swipe) to **keep going** as if you'd never left.
- While you're away, the menu-bar mark rests, with a small "z", and its dots light up until a fresh start.
- A pause under a minute (reading, thinking) still counts as work. During a call or a video that holds breaks (Smart
  Pause), not touching the Mac isn't away at all.

The rules: [time away](../specs/product/absence.md).

## Smart Pause

Breaks wait instead of interrupting (Settings › Smart Pause):

- **Calls**: any microphone in use, named after the app ("Microphone in use · Zoom"). Apps that keep the microphone
  on without a call (dictation, voice assistants) can be listed under *Never for these apps*, and virtual
  microphones are ignored by default. On macOS 14.0 and 14.1 sustau can't tell which app it is, so there's no name
  and the list has no effect; macOS 14.2 fixes that. **Camera in use** is an extra signal, off by default.
- **Video**: an app playing video in front (or any app, under *Which video*).
- **Full-screen apps**: a game, a presentation or a full-screen video in front.
- **Your apps**: apps that should hold breaks while they're open, in front, or full screen.
- **Typing**: a break that's ready waits up to 30 seconds while you type or drag (*Let me finish typing*).

When the hold ends, the break waits a little more (*Then wait*, a minute by default) and the heads-up shows first.
*Hold for at most* caps how long a break can wait. sustau always says why it's holding: in the panel, the
menu-bar tooltip and menu, and the Smart Pause page. The first time a hold delays a break, a notice offers **Take
breaks anyway** and **Don't show again**.

Smart Pause knows only *that* the microphone or camera is in use, never what they pick up, and asks for no
permissions. Apps that keep the Mac awake or move the mouse for you (Amphetamine, a mouse jiggler…) can make time
away look like screen time; sustau mentions it once a day when it sees one.

The rules: [Smart Pause](../specs/product/smart-pause.md).

## Check-ins

Wordless nudges between breaks, for a few seconds (Settings › Check-ins): **Blink** every 20 minutes and **Sit up
tall** every 30, each a small animation of the sustau tree. Rename, retime or turn them off, and add up to five of
your own with an icon, how often and how long. A check-in can **wait for Done** until you click it.

They come after that much screen time, wait for a quiet moment (never just before a break), and start over after
each break. Choose how they look (*Glass* or *Skeleton*), where they appear, *Dim the screen* and *Ripple*, and
*Hide from screen sharing* (on by default). Clicks pass through them.

The rules: [check-ins](../specs/product/check-ins.md).

## Sounds

Settings › Sounds. Every sound is made by sustau in one **theme**: gentle (*Chime*, the default, *Singing bowl*,
*Kalimba*), bold (*Glass*, *Pulse*), or *None*. Click a theme to hear its whole sequence; each moment (heads-up,
last seconds, break starts, break ends, your break is ready, welcome back, time's up) has its own ▶ and switch.
Two volumes: **Break sounds** and **Alerts and nudges**. The **clock ticking** has its own volume and a switch
for each place it ticks.

**Your own themes**: *Add your own theme*, then drop a sound file (WAV, AIFF, CAF, MP3, M4A or AAC, up to 10
seconds) on any moment; a built-in theme fills the moments you leave empty. sustau copies the files into its data
folder and matches their loudness to the built-in sounds unless you choose *As is*.

The rules: [sounds](../specs/product/sounds.md).

## Activity

The window's **Activity** pages show what sustau has recorded, kept only on your Mac.

- **Today** (or any earlier day, with ‹ ›): screen time; breaks taken, skipped and snoozed; your longest stretch
  without a real break; a timeline of the day; the list of breaks; and short notes.
- **This week** (or earlier weeks): screen time each day, breaks taken and skipped, when you're at the screen hour
  by hour, and patterns.

Every chart has a **Table** view, and hover or keyboard focus shows the numbers. The panel's chips show today's
screen time and breaks.

The rules: [history](../specs/product/history.md).

## Shortcuts and keys

**Global shortcuts** work from any app (Settings › General): ⌃⌥B take a break now, ⌃⌥P pause and resume,
⌃⌥S snooze 5 minutes, ⌃⌥M open the panel, and one for each break type if you give it one. Click a shortcut to record
new keys (Esc cancels, × removes it). The row says when the keys can't be used, such as when another app has them;
it can't tell when they're one of macOS's own shortcuts.

| Where | Keys |
|---|---|
| Panel | arrows move between tiles, Return chooses, **B** break now, **L** long break, **S** snooze, **P** pause, ⌘, Settings, ⌘Q quit (⌘Q again answers the question), Esc closes |
| Toasts | Esc closes any toast; once clicked, Return starts the break and Tab moves between buttons |
| Break screen | Esc twice skips (as set in Discipline) |
| Window | Tab moves through every control; Space or Return presses; Esc closes a sheet |

## Data & privacy

sustau keeps your settings and history in one file on your Mac,
`~/Library/Application Support/local.sustau/sustau.db`, and sends nothing anywhere. Settings › Data & privacy
shows where it is (**Show in Finder**), how much it holds, and:

- **Keep history for** 3 months, 1 year or forever; older days are removed.
- **Delete all history**: asks first; your settings stay.

If the file is damaged, sustau keeps it beside a fresh one (never deletes it) and says so; if the folder can't be
written, breaks still come, on the default settings. Either way Data & privacy shows the problem.

What sustau reads and changes on your Mac: [SECURITY.md](../SECURITY.md). The rules:
[history](../specs/product/history.md#his-6--data--privacy),
[one request a day](../specs/product/overview.md#nfr-3--one-request-a-day).

## Accessibility

- **VoiceOver** reads every control, announces toasts as they appear, and reads the break screen's title and time
  left.
- **Keyboard**: everything in the panel and the window works from the keyboard, whatever the Mac's keyboard
  navigation setting ([keys](#shortcuts-and-keys)).
- sustau follows **System Settings › Accessibility › Display**: *Reduce motion* fades instead of moving; *Reduce
  transparency* makes every surface solid and the break screen *Dusk*; *Increase contrast* gives full-strength text
  and an edge on every control.
- Text and controls meet WCAG AA contrast, and every chart can be read as a table.

The rules: [accessibility](../specs/product/accessibility.md).

## Updating and removing sustau

- **Updating**: sustau tells you when a new version is out ([above](#the-menu-bar-the-panel-and-the-window)), and
  so does **Watch › Custom › Releases** on the project's GitHub page. Nothing installs by itself: choose **Install
  and restart** in the notice or on Settings › About. sustau downloads the new version (About says *Downloading…*),
  checks that it was signed for sustau, and restarts as the new version. If a break, its heads-up or a check-in is
  on screen, it waits until it's over (*Restarts after this break*). Your settings, history and *Launch at login*
  stay. If the download or a check fails, nothing changes and About says *Couldn't update*, with **Download** for the
  release's page. sustau never asks for a password: if it can't replace itself (a standard account, a copy another
  user installed, or one running from the disk image), About says *Update by hand*.
- **Updating by hand** (and to reach 1.2.0, the first version that installs updates itself): quit sustau, install the
  new `.dmg` as in the [README](../README.md#install), and confirm *Open Anyway* again, once. When Finder asks whether
  to replace the older "sustau", click **Replace**, not *Keep Both* (which leaves two copies). Your settings and
  history stay.
- **Removing**: turn off *Launch at login* (Settings › General), quit sustau, and move it from Applications to the
  Bin. To remove your history and settings too, delete the folder `~/Library/Application Support/local.sustau`.
