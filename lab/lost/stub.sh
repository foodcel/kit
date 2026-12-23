# Builds kit with lab/lost/stub.rs in the place of Studio, into C:/tmp/kit-new/lost/stub/kit.exe, for lab/lost/calls.py.
set -e; to=${1:-C:/tmp/kit-new/lost/stub}; mkdir -p $to/lab/fit; rm -rf $to/src; cp -r src Cargo.toml Cargo.lock PAGE.md $to/; cp lab/fit/withpacks.rs $to/lab/fit/
cp lab/lost/stub.rs $to/src/studio.rs; echo 'pub use crate::studio::{End, of_the_hub, quoted};' > $to/src/play.rs; echo > $to/src/shot.rs; cp lab/lost/stub-window.rs $to/src/window.rs
cd $to; nice -n 10 cargo build --bin kit 2>&1 | grep -E "^error|Finished" -A9; mv -f kit.exe old-$$.exe 2>/dev/null || true; cp target/debug/kit.exe kit.exe; rm -f old-*.exe 2>/dev/null || true
