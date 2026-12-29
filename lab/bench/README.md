# The benchmarks on the front page

Python 3 with `psutil`, kit installed, Studio signed in, no Studio open.

```
python many.py headless a 1        one agent: Roblox's headless Studio
python many.py window a 1          a normal Studio, on a desktop you do not see
python many.py kit a 1             kit
python many.py kit b 10 mine       ten agents
python many.py kit c 10 mine       right after it, same last word: the Studios stand ready
```

Each prints one line and adds it to `out/mem.jsonl`: `all_done` seconds, `core_s` processor time, `ram_all` GB in use by all Studios at the highest, `ok` jobs that passed. Compare runs that began with about the same `free_before`.

The task for an AI agent is `TASK.md`, with `examples/Town.rbxl`; `kit do out.rbxl check.luau` says whether the result is right. Give every agent its own file name.
