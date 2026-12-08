# Look and feel

How sustau looks and moves, everywhere: the intent behind the design. Each requirement's own *Look* notes build on
these. The exact values (colours, radii, curves, sizes) live in the design system, `src/design/` (`tokens.css`), and
the chart palette in `src/surfaces/Activity.tsx`; this page says what they're for.

## Type

- **The system's own faces** for UI text and numbers: SF Pro for UI text, SF Pro Rounded with tabular figures for
  the clock, countdowns and stat values. Drawn by macOS, never bundled; Windows falls back to Segoe UI Variable.
- **Instrument Serif italic** (SIL OFL, bundled) for headlines: the break's title, page titles, the panel's "Next
  break in".
- **Tiro Devanagari** (SIL OFL, bundled) for the **सुस्ताउ** wordmark: the window's sidebar, About, the panel's
  footer, the bottom of the break screen. "sustau" in small Latin capitals beside it where people need to read it.

## The ticking clock

Every running count ticks the same way: twelve short marks and a hand that snaps one mark **clockwise** each second
on a quick, bouncy spring, overshooting and settling. Every clock has the chautari (or a break type's icon) in the
middle and the hand round the rim: the heads-up, the break screen, the menu-bar panel; the centre orb puts the marks
round its canopy. The cursor countdown is the chautari alone, its canopy filling, the seconds rolling inside. A tick
and tock sound with it (SND-7). Counts roll digit by digit: the changed digit drops out, the new one drops in from
above. No motion with Reduce Motion.

## Colour

"Himalayan dusk": a tint over the native glass, indigo to glacier teal with a hint of Lali Gurans red. Accents:
marigold for the timer ring and selection, glacier teal for switches and focus, rose and violet for tile icons.

**Charts:** working blue, break amber, call or video violet, skipped a neutral grey, time away the bare
track; the heatmap is one blue in five steps. Checked for colour-blind separation on the dark card surface. Text
never takes a series colour.

## Shape and motion

Glass cards with generous rounded corners, smaller tiles, pill buttons. One soft spring for motion everywhere.
Everything respects Reduce Motion.

## Name and icon

**sustau**, shown in Nepali as **सुस्ताउ**. The icon is the **chautari**, the stone resting platform under a tree
by Nepali paths where walkers set down their load.
