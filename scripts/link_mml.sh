#!/bin/sh
# Makes a library directory (MIZFILES) for this version of Mizar from an
# unpacked Mizar distribution. The big directories are linked, not copied.
#
# Why: Mizar refuses a library whose mml.ini names another Mizar version, and
# the public package may carry an older number (for example 8.1.15) although
# its MML is the one this port is tested with. Only mml.ini is written anew.
#
# Usage: scripts/link_mml.sh MIZAR_SHARE DEST
#   then: export MIZFILES=DEST (as an absolute path)
set -eu
[ $# -eq 2 ] || { sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
SHARE=$(CDPATH= cd -- "$1" && pwd)
FILES="mml prel abstr mizar.dct mizar.msg mml.lar mml.vct miz.xml mizar.el mml.ini"
for f in $FILES; do
  [ -e "$SHARE/$f" ] || { echo "link_mml: $SHARE/$f not found"; exit 1; }
done
mkdir -p "$2"
DEST=$(CDPATH= cd -- "$2" && pwd)
[ "$DEST" != "$SHARE" ] || { echo "link_mml: DEST must not be MIZAR_SHARE"; exit 1; }
for f in $FILES; do
  [ "$f" = mml.ini ] || ln -sfn "$SHARE/$f" "$DEST/$f"
done
rm -f "$DEST/mml.ini"
{
  printf '[Mizar verifier]\nMizarReleaseNbr=8\nMizarVersionNbr=2\nMizarVariantNbr=1\n'
  sed -n '/^\[MML\]/,$p' "$SHARE/mml.ini"
} > "$DEST/mml.ini"
echo "library: $DEST ($(sed -n 's/^MMLVersion=/MML /p' "$DEST/mml.ini"))"
