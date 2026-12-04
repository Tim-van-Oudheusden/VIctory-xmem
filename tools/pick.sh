#!/bin/bash
# Picks other people's commits onto the branch checked out, by this fork's
# rules (AGENTS.md, "Other people's changes").
#
# usage: tools/pick.sh <commit|range>...     pick with -x, in the order given
#        tools/pick.sh --refresh [<commit>]  start of a round: the files of
#                                            docs/upstream-verbatim.txt as
#                                            <commit> (origin/main) has them
#
# What it does with a commit:
# - A commit that touches a file this fork ports by hand (the page mover, the
#   Mesa patch, pull.rs) is not started.
# - A file of docs/upstream-verbatim.txt keeps the text it has here, in
#   conflict or not: the list's files are at upstream's later text already.
# - README.md in conflict keeps this fork's text; the commit's README change
#   is printed, for a row by hand.
# - The translator's version line (TRANSLATOR_VERSION in victory-shader's
#   lib.rs) in conflict by itself becomes the commit's: that line is
#   upstream's, this fork counts in fork.rs.
# - A file in conflict that this tree does not have is left out.
# - Anything else in conflict stops the round with the pick open.
# A commit of which nothing is left is skipped.
set -uo pipefail
cd "$(git -C "$(dirname "$(readlink -f "$0")")" rev-parse --show-toplevel)" || exit 1

list=docs/upstream-verbatim.txt
by_hand=(crates/victory-gpu/src/um/residency.rs patches/mesa.patch crates/victory-gpu/src/pull.rs)
lib=crates/victory-shader/src/lib.rs
fork=crates/victory-shader/src/fork.rs
version='^pub const TRANSLATOR_VERSION: u32 = [0-9]+;$'
mapfile -t verbatim < <(tail -n +2 "$list")
if (( ${#verbatim[@]} == 0 )); then echo "no files in $list"; exit 1; fi

if [ "${1:-}" = --refresh ]; then
  to=$(git rev-parse --verify --quiet "${2:-origin/main}^{commit}") || { echo "no such commit: ${2:-origin/main}"; exit 1; }
  git checkout "$to" -- "${verbatim[@]}" || exit 1
  { echo "$to"; printf '%s\n' "${verbatim[@]}"; } > "$list"
  git add "$list"
  echo "The files of $list are staged as $(git rev-parse --short "$to") has them. Commit them alone, before the round's picks."
  exit 0
fi
if [ "$#" -eq 0 ]; then sed -n '2,8p' "$0"; exit 1; fi
if [ -e "$(git rev-parse --git-path CHERRY_PICK_HEAD)" ]; then
  echo "a cherry-pick is open: finish it first (git cherry-pick --continue, --skip or --abort)"
  exit 1
fi

commits=()
for a in "$@"; do
  if [[ $a == *..* ]]; then
    mapfile -t -O "${#commits[@]}" commits < <(git rev-list --reverse --no-merges "$a")
  else
    c=$(git rev-parse --verify --quiet "$a^{commit}") || { echo "no such commit: $a"; exit 1; }
    commits+=("$c")
  fi
done

has() {
  local want=$1 f
  shift
  for f in "$@"; do [ "$f" = "$want" ] && return 0; done
  return 1
}

# lib.rs has one conflict and each side of it is the version line alone.
version_line_alone() {
  awk -v re="$version" '
    /^<<<<<<< / { n++; side = 1; next }
    /^\|\|\|\|\|\|\| / { side = 3; next }
    /^=======$/ && side { side = 2; next }
    /^>>>>>>> / { side = 0; next }
    side == 1 { ours++; if ($0 !~ re) bad = 1 }
    side == 2 { theirs++; if ($0 !~ re) bad = 1 }
    END { exit !(n == 1 && ours == 1 && theirs == 1 && !bad) }
  ' "$lib"
}

take_their_version_line() {
  local tmp
  tmp=$(mktemp) || return 1
  awk '
    /^<<<<<<< / { side = 1; next }
    /^\|\|\|\|\|\|\| / { side = 3; next }
    /^=======$/ && side { side = 2; next }
    /^>>>>>>> / { side = 0; next }
    side == 0 || side == 2
  ' "$lib" > "$tmp" && cat "$tmp" > "$lib"
  rm -f "$tmp"
  git add -- "$lib"
}

out=$(mktemp) || exit 1
trap 'rm -f "$out"' EXIT
alone=0 fitted=0 rows=0 empty=0
translator=()

# 0: picked. 1: nothing left of it. 2: not started. 3: stopped with the pick open.
pick() {
  local c=$1 short f before files=() unmerged=() left=() helped=0 readme=0
  short=$(git rev-parse --short "$c")
  mapfile -t files < <(git diff-tree --no-commit-id --name-only -r "$c")
  for f in "${files[@]}"; do
    if has "$f" "${by_hand[@]}"; then
      echo "stop: $short touches $f, which this fork ports by hand. Not started."
      return 2
    fi
  done
  before=$(git rev-parse HEAD)
  if ! git cherry-pick -x "$c" > "$out" 2>&1; then
    if [ ! -e "$(git rev-parse --git-path CHERRY_PICK_HEAD)" ]; then
      cat "$out"
      echo "stop: $short could not be started."
      return 2
    fi
    mapfile -t unmerged < <(git diff --name-only --diff-filter=U)
    for f in "${unmerged[@]}"; do
      if has "$f" "${verbatim[@]}"; then
        git checkout -q HEAD -- "$f"
        echo "  $f: kept as it is ($list)"
      elif [ "$f" = README.md ]; then
        git checkout -q HEAD -- "$f"
        readme=1
      elif [ "$f" = "$lib" ] && version_line_alone; then
        take_their_version_line
        echo "  $f: the version line is the commit's"
      elif ! git cat-file -e "HEAD:$f" 2>/dev/null; then
        git rm -q -- "$f"
        echo "  $f: not in this tree, left out"
      else
        left+=("$f")
        continue
      fi
      helped=1
    done
    if (( readme )); then
      echo "  README.md: kept as it is. The commit's change, for a row by hand:"
      git show --format= "$c" -- README.md | sed 's/^/    /'
    fi
    # The list's files the commit changed without a conflict stay as they are too.
    for f in "${files[@]}"; do
      if has "$f" "${verbatim[@]}"; then git checkout -q HEAD -- "$f"; fi
    done
    if (( ${#left[@]} )); then
      echo "stop: $short is in conflict in: ${left[*]}"
      echo "      Resolve, git add, git cherry-pick --continue (or --abort)."
      return 3
    fi
    if git diff --cached --quiet HEAD; then
      git cherry-pick --skip
      echo "skipped $short $(git log -1 --format=%s "$c"): nothing left of it here"
      return 1
    fi
    GIT_EDITOR=true git cherry-pick --continue > "$out" 2>&1 || { cat "$out"; echo "stop: $short could not be committed."; return 2; }
  elif ! git diff --quiet "$before" HEAD -- "${verbatim[@]}"; then
    git checkout -q "$before" -- "${verbatim[@]}"
    helped=1
    echo "  a file of $list changed without a conflict: kept as it was"
    if git diff --cached --quiet "$before"; then
      git reset -q --soft "$before"
      echo "skipped $short $(git log -1 --format=%s "$c"): nothing left of it here"
      return 1
    fi
    git commit -q --amend --no-edit
  fi
  for f in "${files[@]}"; do
    case "$f" in crates/victory-shader/src/emit/*|"$lib") has "$short" ${translator[@]+"${translator[@]}"} || translator+=("$short");; esac
  done
  if (( readme )); then
    rows=$((rows + 1))
  elif (( helped )); then
    fitted=$((fitted + 1))
  else
    alone=$((alone + 1))
  fi
  echo "picked $short $(git log -1 --format=%s "$c")"
  return 0
}

stopped=
for i in "${!commits[@]}"; do
  pick "${commits[i]}"
  case $? in
    1) empty=$((empty + 1));;
    2) stopped=$i; break;;
    3) stopped=$((i + 1)); break;;
  esac
done

echo
echo "picked: $((alone + fitted + rows)) ($alone as they are, $fitted fitted by the rules, $rows with a README row to write by hand); skipped as empty: $empty"
if (( ${#translator[@]} )) && [ -z "$(git status --porcelain -- "$fork")" ]; then
  echo "translator: ${translator[*]} changed what victory-shader emits. Bump FORK_TRANSLATOR_REVISION in $fork."
fi
if [ -n "$stopped" ]; then
  echo "stopped. Not picked yet:"
  for c in "${commits[@]:stopped}"; do git log -1 --format='  %h %s' "$c"; done
  exit 1
fi
