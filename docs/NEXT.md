# Next: complete LAN beacons

Milestone 10 is active ([PLAN](PLAN.md#milestones)). LAN beacons place, pulse and
smoke ([NETWORK](NETWORK.md#frames-and-commands): "Beacons"), but their caption, control
bar context, keys, radar pulse and EVA message are not ported
([NETWORK](NETWORK.md#boundaries), [VIEWER](VIEWER.md#audio)).

## Outcome

- A selected own beacon shows its control bar context (`ControlBar::populateBeacon`:
  EditBeaconText and ButtonDeleteBeacon); typed text goes out as MSG_SET_BEACON_TEXT
  and every ally sees the caption over the beacon (`Drawable::drawCaption`), Delete
  sends MSG_REMOVE_BEACON.
- The PLACE_BEACON and REMOVE_BEACON keys (CommandMap.ini) act as the original's.
- The radar draws each beacon's pulse (`Radar::tryEvent`/`W3DRadar` beacon marker),
  EVA says BeaconDetected's message as its EVA event, and the failsafe smoke takes its
  owner's tint.

## First reads

- `ControlBarBeacon.cpp`, `GameLogicDispatch.cpp` (MSG_*_BEACON), `Drawable.cpp`
  (`drawCaption`), `BeaconClientUpdate.cpp`, `W3DRadar.cpp`, `Eva.cpp`.
- [NETWORK](NETWORK.md) "Beacons" and the viewer's `beacon.rs`.

## Acceptance

Exact-name tests: a placed beacon's text reaching an ally's caption, delete and the
keys, and the radar pulse and EVA event on a stock LAN pair.
