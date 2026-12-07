#!/bin/bash
# One article of the prel chain (scripts/POSIX/miz2prel with makeenv in
# place of accom, and transfer -p): in a fresh directory WORK/art, runs
# EBIN/makeenv, EBIN/exporter and, if both succeed, BIN/transfer art -p,
# then moves the produced prel/<x>/art.* into MIZFILES/prel/<x>/ and
# writes OUT/art.txt: RCs, the transfer console (od -c -v) and the SHA-256
# of every produced prel file.  The article directory is removed.
# Usage: BIN=.. EBIN=.. MIZFILES=.. chain_one.sh MMLDIR WORK OUT article
set -u
mml=$1 work=$2 out=$3 a=$4
export LC_ALL=C
d=$work/$a
rm -rf "$d"; mkdir -p "$d"; cd "$d" || exit 2
cp "$mml/$a.miz" .
"$EBIN/makeenv" "$a" > makeenv.log 2>&1; mrc=$?
erc=-
trc=-
if [ $mrc = 0 ]; then
  "$EBIN/exporter" -q "$a" > exporter.log 2>&1; erc=$?
  if [ $erc = 0 ]; then
    "$BIN/transfer" "$a" -p > transfer.log 2>&1; trc=$?
  fi
fi
{
  echo "makeenv RC $mrc"
  echo "exporter RC $erc"
  if [ -f "$a.err" ] && [ -s "$a.err" ]; then echo "err:"; cat "$a.err"; fi
  if [ "$trc" != - ]; then
    echo "transfer console:"; od -c -v transfer.log | sed 's/^[0-7]* *//'
  fi
  echo "transfer RC $trc"
  if [ -d prel ]; then
    (cd prel && find . -type f -printf '%P\n' | sort | while read -r f; do
      echo "$f $(sha256sum < "$f" | cut -d' ' -f1)"; done)
  fi
} > "$out/$a.tmp"
if [ -d prel ]; then
  find prel -mindepth 1 -type d -printf '%P\n' | while read -r s; do
    mkdir -p "$MIZFILES/prel/$s"; done
  find prel -type f -printf '%P\n' | while read -r f; do
    mv -f "prel/$f" "$MIZFILES/prel/$f"; done
fi
mv "$out/$a.tmp" "$out/$a.txt"
cd / && rm -rf "$d"
