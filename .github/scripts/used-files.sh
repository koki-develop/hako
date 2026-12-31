# shellcheck shell=bash
# Finds what a job uses, for the checks of the lists of files that do not count.
# It is sourced, not run.

# Prints the scripts, workflows and actions of .github that the files given use,
# and those that these use in turn. A file is used when one that is used names it,
# other than in a comment or, in a list of pathspecs, to leave it out.
#
# usage, at the root of the repository: used_files <file>...
used_files() {
  local -a reading=("$@") used=()
  local i text file name
  for ((i = 0; i < ${#reading[@]}; i++)); do
    text="$(sed -E '/^ *(#|\/\/)/d; /:\(exclude/d' "${reading[i]}")"
    while IFS= read -r file; do
      name="${file##*/}"
      if [[ "$name" == action.yml ]]; then name="${file%/action.yml}"; fi
      if [[ " ${used[*]} " != *" $file "* && "$text" == *"$name"* ]]; then
        used+=("$file")
        reading+=("$file")
      fi
    done < <(git ls-files -- '.github/*.sh' '.github/*.yml')
  done
  if ((${#used[@]} > 0)); then printf '%s\n' "${used[@]}"; fi
}
