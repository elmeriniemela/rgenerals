# Next: observer control bar

Milestone 10 is active ([PLAN](PLAN.md#milestones)). A LAN observer, or a local player
defeated while others play on, keeps the ordinary command bar; the observer windows are
not ported ([VIEWER](VIEWER.md#stock-interface) boundaries).

## Outcome

- `ControlBar::setControlBarSchemeByPlayer`: an inactive local player gets the observer
  command bar (CB_CONTEXT_OBSERVER_LIST), hides ButtonPlaceBeacon and ButtonIdleWorker
  and disables ButtonGeneral.
- `populateObserverList`: ButtonPlayer0..7 with each non-observer slot player's
  PlayerTemplate enabled image and tooltip, StaticTextPlayer0..7 in the player's color
  with CONTROLBAR:ObsPlayerLabel and the team (Team:AI for teamless AIs).
- A player button opens ObserverPlayerInfoWindow (`populateObserverInfoWindow`: units,
  buildings, kills and losses, name in color, flag watermark, portrait); ButtonCancel
  returns to the list.
- The money display, power bar and its tooltip follow the looked-at player
  (`getObserverLookAtPlayer`), as do local sounds (`shouldPlayLocally`).

## First reads

- `ControlBarObserver.cpp`, `ControlBar.cpp` (`setControlBarSchemeByPlayer`,
  CB_CONTEXT_OBSERVER_LIST), `InGameUI.cpp` money, `W3DControlBar.cpp` power,
  `GameAudio.cpp` `shouldPlayLocally`.
- The viewer's `scene.rs` contexts and `beacon_button`.

## Acceptance

Exact-name tests: a stock LAN observer's list buttons and labels, a click opening
the info window with the looked-at player's counts and money, and Cancel.
