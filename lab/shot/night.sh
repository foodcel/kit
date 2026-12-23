#!/bin/sh
# The night's picture runs, one Studio, one after the other: every kind of wish and who changes the camera's type; what is in the big game.
# usage: sh lab/shot/night.sh 00:25 C:/tmp/kit-new/shot/big2.txt        each run starts only if it can end by then
cd "$(dirname "$0")/../.." && out=C:/tmp/kit-new/shot/night
for run in "small lab/shot/small.txt" "big $2"; do
	echo "== $run"
	python -I -X utf8 lab/shot/shots.py $run "until=$1"
done > $out.out 2>&1
