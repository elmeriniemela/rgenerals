# Next task: finish the stock USA AI's reached paths (milestone 6 step 8)

A human can play `scenarios/skirmish-play-usa.json` against the stock USA AI
([VIEWER](VIEWER.md#playing)), but the AI still reaches unported script and AI paths.
Its tests stop at tick 100 while its later moves keep changing. Done in step 7: the USA
roster through the command set, plus the first China and GLA units. Later in step 7:
vehicle turrets and the remaining model condition states in the viewer. Then step 5's
damage lifecycle.

## Outcome

A list in [SCRIPTS](SCRIPTS.md) of every script action, condition and AI path the stock
USA AI reaches on Tournament Desert that is still a boundary, and each one ported in
order. Sequential-script waits come first (`setSequentialTimer`, `m_framesToWait`, the
`TEAM_WAIT_FOR_NOT_CONTAINED_*` and `SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_*` steps),
so waves leave on the original timing. When the list is empty, one installed skirmish
test pins the AI's stable outcomes (base built, first attack reaching the enemy, a result
on a long run).

## First reads

- [SCRIPTS](SCRIPTS.md#team-hooks-and-sequential-scripts) and `objects/team_scripts.rs`.
- Original `ScriptEngine.cpp` `evaluateAndProgressAllSequentialScripts`,
  `setSequentialTimer`; `ScriptActions.cpp` for each listed boundary.

## Acceptance

- Each ported path has a focused test as it lands. The whole-skirmish test is added only
  once the list is empty and guards finished behavior.
- A [UAT](UAT.md) entry names what to look at in the AI's play.
