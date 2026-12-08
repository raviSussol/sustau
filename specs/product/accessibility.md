# Accessibility

sustau is used all day by people with all kinds of eyesight, hands and sensitivity to motion. Every surface follows
macOS's accessibility settings, and nothing needs a mouse except the parts that follow it.

## Requirements

### ACC-1 · VoiceOver
**Scope** v1

Every control has a name VoiceOver reads, icon-only buttons included; decorative marks (the chautari, the ticking
dial) are hidden from it. A toast is announced when it appears. The break screen reads its title and the time left.
Charts are also tables (HIS-5). Check-ins carry their names for VoiceOver though they show no text (CHK-1).

**Acceptance**

- **AC1** Every control in the panel, the window, the toasts and the break screen has a spoken name, and decorative marks are skipped. → manual
- **AC2** A toast's heading and title are announced when it appears, without moving focus. → test `src/surfaces/Toast.test.tsx::a toast's heading and title are announced when it appears, without moving focus`
- **AC3** On the break screen VoiceOver reads the break's title and the time left. → test `src/surfaces/Overlay.test.tsx::the break screen says its title and the time left`

### ACC-2 · Keyboard
**Scope** v1

Everything in the panel and the window works from the keyboard: Tab moves through the controls in reading order,
focus is always visible, Space or Return presses, arrows move within a group, Esc closes a sheet, a menu or the
panel. Toasts take keys once clicked (PRE-1a); the break screen has Esc Esc (BRK-10); the global shortcuts reach the
four main actions from any app (APP-7).

**Acceptance**

- **AC1** Every control in the panel and the window can be reached with Tab, in reading order, with visible focus, and used with Space or Return. → manual
- **AC2** Esc closes the panel, a sheet or a menu, and focus goes back where it was. → manual

### ACC-3 · Reduce Motion
**Scope** v1

With Reduce Motion on, nothing springs, rolls, bounces or flies: the ticking hand jumps, digits change in place,
check-ins appear and go without building or flying apart, toasts and panels fade instead of sliding.

**Acceptance**

- **AC1** With Reduce Motion on, the countdowns, the dial, check-ins, the orb, toasts and the panel change without movement. → manual

### ACC-4 · Reduce Transparency
**Scope** v1

With Reduce Transparency on, every glass surface (toasts, the panel, the window, check-ins, cursor pills) becomes an
opaque surface in the same colours, and the break screen uses *dusk* whatever its background setting.

**Acceptance**

- **AC1** With Reduce Transparency on, the break screen is dusk whatever its background setting, and every surface is told to be opaque. → test `src/surfaces/Overlay.test.tsx::the break screen is dusk under Reduce Transparency, whatever its background`
- **AC2** Turning it on or off while sustau runs applies at once. → test `src/lib/display.test.ts::the display options reach the page now and on every change`
- **AC3** With Reduce Transparency on, no surface shows what's behind it. → manual

### ACC-5 · Increase Contrast
**Scope** v1

With Increase Contrast on, text is at full strength, controls and cards get visible borders, and focus rings
thicken.

**Acceptance**

- **AC1** With Increase Contrast on, secondary text is at full strength and every control and card has a visible border. → test `src/design/contrast.test.ts::with Increase Contrast, secondary text is at full strength and every control and card has a visible edge`

### ACC-6 · Readable contrast
**Scope** v1

Text and the controls you act on are readable against their surface, at the lightest the glass gets over a white
window: 4.5:1 for text, 3:1 for large text, icons and control edges (WCAG 2.2 AA).

**Acceptance**

- **AC1** Every text and control colour in the design tokens meets its ratio against the lightest surface it sits on. → test `src/design/contrast.test.ts::every text and control colour is readable on the lightest surface it sits on`
