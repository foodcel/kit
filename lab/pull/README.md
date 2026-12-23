# Studio edits back into project files, by Rojo alone (23 Dec 2026, no Studio)

Question: does the new tool need a `pull` of its own (the old one: 2,453 lines, and it dropped work silently)?

The try (`try.py <project> <name>`): build the project, let `edit.luau` play somebody's hand in the place, then let `rojo syncback` take the **untouched** and the **edited** place back into two copies of the project. Rojo's own noise is in both copies. What differs between them is the edit.

| Real project | Rojo, both ways back | Noise of one way back alone | Difference of the two copies |
|---|---|---|---|
| 13 files, long project file | 0.1 s | the project file re-sorted, `0.45` becomes `0.44999998807907104` | exactly the edited script and the edited values of the project file |
| 169 files, a 27 MB `.rbxmx` map | 6.6 s one after the other, 3.4 s side by side | 2 files | exactly the new, the deleted and the changed script, the moved part's model, an attribute on `Workspace` |

What Rojo leaves out without a word: a new model right under a service the project only names (`Workspace.HandMade`), a service it does not name (`Teams`, `Lighting`), so the tool must build the project again afterwards, compare with the edited place, and name what is still different. Something the project file itself names and that is gone in the place: Rojo refuses, exit 1, and says so.

So: `pull` = two ways back + take over the files that differ (JSON files value by value, so that `0.45` stays `0.45`) + build again + name the rest. About 250 lines.
