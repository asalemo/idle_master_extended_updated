---
name: Idle Master
description: A game library with persistent session controls for Windows, macOS and Linux.
colors:
  canvas: "#13141e"
  navigation: "#1c1d2b"
  panel: "#191b29"
  control: "#292b3e"
  edge: "#333548"
  ink: "#f7f6ff"
  muted: "#b4b6cb"
  selection: "#b8a5ff"
  primary: "#6646d5"
  running: "#73e8b7"
  warning: "#ffd29b"
  white: "#ffffff"
typography:
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "15px"
    lineHeight: 1.45
  heading:
    fontSize: "1.85rem"
    fontWeight: 660
    lineHeight: 1.19
    letterSpacing: "-0.03em"
rounded:
  control: "8px"
  cover: "9px"
spacing:
  gap: "18px"
  control: "8px"
components:
  primary-button:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.white}"
    rounded: "{rounded.control}"
    padding: "8px 24px"
  cover:
    rounded: "{rounded.cover}"
---

# Idle Master desktop

## Overview

**The game stays in view**

Someone returning after an hour needs to see the running game, the observed drops and any interruption. Keep this information anchored in the window while the user browses the collection or checks diagnostics.

An evening illustration introduces the offline option and the Steam sign-in choices. After sign-in, cover art carries the color and the game names provide the structure. Keep the controls quiet until an action is needed.

**Key Characteristics:**

- Portrait covers with a separate detail view.
- Persistent session controls with a time scale and observed card count.
- Diagnostics in the window, with explicit reasons for interruptions.

## Colors

Use ink blue for the background, lighter blue for the inspector and navigation, and violet for primary actions. Lilac outlines the inspected game. Green and the running label identify the current game. Use amber for interruptions and rose for Stop.

## Typography

Follow the platform system font with tabular figures. Let long titles truncate in a cover caption, with the full name available in the inspector. Preserve localized labels in all six languages. Keep numeric counters aligned.

## Layout

At 1200 × 820 show four covers per row with an inspector on the right. Keep the bottom controls available across Library, Queue, Statistics, Diagnostics and Settings. For smaller windows tighten spacing, then use named navigation icons with tooltips. Test at 780 × 550 as well as the default size. Let the inspector scroll independently.

## Elevation & Depth

Use subtle edges between adjacent surfaces. Keep the footer shadow shallow. Fade the lower edge of the inspector artwork into the panel to support the title.

## Shapes

Use the paired trading cards and four-point sparkle from Mark.svelte on every platform. Keep covers at 2:3 and frame the focused one with a narrow outline. Use initials when artwork is unavailable or disabled.

## Components

- A cover opens its details. Only explicit commands change the queue.
- Start becomes Stop in the same area. Clicking the active game clears filters and returns to its details.
- Blockers link to Diagnostics. Keep the last check, remaining count and rotation threshold distinct.
- Offer an offline trial before sign-in. Require separate consent for remembering a session and saving a queue.
- Respect reduced motion. Ctrl+F or Cmd+F focuses search. Escape clears a search or returns to the library.

## Do's and Don'ts

- Keep search and table headings visible when the collection scrolls.
- Show an em dash for unknown numeric values and preserve zero as a valid count.
- Pair colors with labels, icons or accessible names and keep a visible keyboard focus ring.
- Explain that observed drops are estimates. Steam inventory confirms delivery.
- Never automatically start activity after sign-in, inspection, restore or refresh.
- Never expose session values or private titles in the library, artwork requests or diagnostics.
- Never use a blocking dialog for a runtime error.
- Avoid generic metric tiles and decorative charts. Start with the actual game.
