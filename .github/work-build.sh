#!/usr/bin/env bash
# The checkout and the build that each work of the engine keeps on the owner's machine, whose runners share a home. The
# jobs of fast.yml and ci.yml that compile the Rust use the work's, whichever runner they are on; work-builds.yml keeps
# what a new work starts from, and removes the builds of no more use.
#
#   work-build.sh take NAME ROLE COMMIT   takes NAME's directory for ROLE, for the rest of the job, and moves its
#                                         checkout to COMMIT; the job finds it in CHECKOUT, and a lint job the newest
#                                         commit of main's the checkout builds on in LINT_BASE
#   work-build.sh box SCRIPT              runs a step's script in the box of the directory taken (the job's shell)
#   work-build.sh release ROLE            gives it back
#   work-build.sh clean                   removes the directories of no more use
#
# NAME is the number of the work; `pr-` and its number for a pull request that is not a work's; the name of the runner
# for any other run; or `main`, what a new one starts from. ROLE is `test`, the Rust tests, or `lint`: the two jobs of a
# run go on at once, so each has a directory of its own.
#
# The directory is $HOME/work-builds/wf-agents/NAME/ROLE: a checkout of the repository with cargo's `target`, the page's
# `node_modules` and its build in it. Beside it, `NAME/ROLE.used` was touched when a job last took it, `NAME/ROLE.from`
# names the commit of main's it was copied at, and main's `ROLE.built` was touched when main's build last ended. git,
# which moves it to a commit, writes only the files that differ: cargo takes a file newer than its build for changed.
#
# What rustc and cargo keep of a build is good only at the path it was made at: a compiled test reads the files of the
# checkout it was built in (`CARGO_MANIFEST_DIR`), and rustc ignores its cache of a crate built at another path. So every
# step of a job that takes a directory runs in a box (`box`, the job's shell) in which the directory stands at one path,
# $HOME/work-builds/box, whichever it is: there every directory is built at the same path, and a new work's directory
# begins as a copy of main's whole build, which compiles nothing that the work has not changed. The box is a mount of the
# directory over that path, seen only by the step's processes (bubblewrap); outside it the path is an empty directory,
# and the steps that make the box and give it back, the checkout of `.github` and the uploads run outside it, on paths
# outside the directory.
#
# After a merge, main's directory for a role becomes the merged work's, which the check before the merge built at the
# tree the merge landed (adopt): the two are exchanged by one call, and main builds nothing the check built. Where there
# is none such, main's own is moved to the merge and builds it. Main keeps only what its own job makes (prune), so that
# what a work's tests and requests kept in its directory is not copied into every new work.
#
# It runs on Linux, with util-linux's flock, rsync, python3, and bubblewrap allowed to make a user namespace.
set -euo pipefail

root="$HOME/work-builds/wf-agents"
# The one path at which a step sees the directory it took.
box="$HOME/work-builds/box"
# A directory no job has taken for this long is removed, in minutes.
unused_minutes=1440

# The lock of NAME's directory for ROLE. Its file stays when the directory is removed: were it removed while a job waits
# for it, the next job would lock another file, and both would hold the directory.
lock_of() { echo "$root/$1.$2.lock"; }

# Fetches a commit into a repository, by the job's token, which git is given in its environment and does not keep. It
# is kept under a branch, without which the next fetch would tell GitHub of no commit that is there already, and get the
# whole history again. GitHub fails at times, so it is asked three times.
fetch() {
    local repository=$1 commit=$2 auth wait
    auth=$(printf 'x-access-token:%s' "${GH_TOKEN:-}" | base64 | tr -d '\n')
    for wait in 5 15 ''; do
        GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="http.$GITHUB_SERVER_URL/.extraheader" \
            GIT_CONFIG_VALUE_0="AUTHORIZATION: basic $auth" \
            git -C "$repository" fetch --quiet --no-tags origin "+${commit}:refs/heads/taken" && return 0
        [ -n "$wait" ] || return 1
        sleep "$wait"
    done
}

# Makes TO a copy of the checkout and the build FROM holds, each file with its times, so that cargo takes for changed
# only what a later checkout writes. A file that nothing writes into is linked, which costs the disk nothing: git's
# objects, the page's dependencies, and what rustc and the linker make (libraries, programs, the caches rustc keeps of a
# crate), which each put a new file in the place of an old one. Every other file is copied, as a build writes into it
# where it stands: cargo's records of what is built (`.fingerprint`), the build scripts' outputs (`build`), the list of a
# crate's sources rustc writes beside it (`*.d`), the locks of rustc's caches, and the checkout itself. So is what rustc
# keeps in its caches for the optimised crates' ThinLTO (`*.bc`, `thin-lto-past-keys.bin`), which it writes where it
# stands: shared, main's next build wrote into a work's, and the work's test programs no longer linked (undefined
# symbols). So is the metadata of a crate that rustc keeps in its cache (`metadata.rmeta`): where the crate's metadata
# did not change, rustc puts a link to that file in the place of the crate's `.rmeta`, and after a check, as clippy's,
# cargo sets the time of the `.rmeta`; linked, the file is main's, and a work's lint sets the time of main's. A kind
# written so that is missing here stops the next copy (written_into).
#
# The links are made first and one rsync then copies what is to be copied. It starts once: rsync 3.5.2 waits two 20 ms
# polls for its own child at the end of every start, about 44 ms, however little it copies, where `cp` takes 1.5 ms
# (research/work-build-test-times-measured.md). A linked file has the times of the one it stands for, so rsync is told
# to copy whatever the times say; it puts a new file in the place of the link, and main's file is left as it was. The
# rules are read in order: the directories are entered first, so that the files a linked directory holds that are to be
# copied are reached; what else a linked directory holds is left to its link.
copy_build() {
    local from=$1 to=$2 profile made
    mkdir -p "$to/.git"
    cp -al "$from/.git/objects" "$to/.git/"
    if [ -d "$from/client/node_modules" ]; then
        mkdir -p "$to/client"
        cp -al "$from/client/node_modules" "$to/client/"
    fi
    for profile in "$from"/target/*/; do
        profile=${profile%/}
        profile=${profile#"$from/"}
        [ -d "$from/$profile" ] || continue
        mkdir -p "$to/$profile"
        for made in deps incremental; do
            [ -d "$from/$profile/$made" ] || continue
            cp -al "$from/$profile/$made" "$to/$profile/"
        done
    done
    rsync -a --ignore-times --exclude=/.git/objects --exclude=/client/node_modules --include='*/' \
        --include='*.d' --include='*.lock' --include='*.bc' --include='thin-lto-past-keys.bin' \
        --include='metadata.rmeta' --exclude='/target/*/deps/**' --exclude='/target/*/incremental/**' \
        "$from/" "$to/"
}

# Stops the job, naming them, where files of main's directory DIR that a copy links were written into after main's own
# build of them ended (DIR.built, touched as main's job gives the directory back). A linked file is shared by main's
# build and every work's, so a tool must only ever put a new file in its place, which leaves the old one's time as it
# was; one that wrote into it where it stands, or set its time, has changed every one of those builds, as cargo takes a
# file newer than its build for changed. Making the linked files read-only would stop such a write at once, but rustc
# refuses to build an output (a library, a test program, an object file it keeps) that cannot be written, though it
# puts a new file in its place. git's objects are left out: git never writes into one, whose name is its content's
# hash, but sets its time anew when it is fetched again. The list is cut by sed, which reads it whole: head would end
# before find, which would then be stopped, and the job with it, with no word of why.
written_into() {
    local dir=$1 profile linked=() found
    [ -f "$dir.built" ] || return 0
    for profile in "$dir/client/node_modules" "$dir"/target/*/deps "$dir"/target/*/incremental; do
        [ ! -d "$profile" ] || linked+=("$profile")
    done
    [ ${#linked[@]} -gt 0 ] || return 0
    found=$(find "${linked[@]}" -type f ! -name '*.d' ! -name '*.lock' ! -name '*.bc' ! -name thin-lto-past-keys.bin \
        ! -name metadata.rmeta -newer "$dir.built" | sed -n 1,5p)
    [ -n "$found" ] || return 0
    echo "::error::Files of $dir, which every work's directory links, were written into or given a new time after" \
        "its build:" \
        "$(echo "$found" | paste -sd ' ')." \
        "Every build that links them has changed: remove $dir, and its job builds it again."
    return 1
}

# Makes a directory anew: a copy of main's (copy_build), or with nothing where there is no main's. The commit of main's
# it was copied at is kept beside it, in DIR.from.
make() {
    local dir=$1 role=$2 new="$1.new" main="$root/main/$2" from=$SECONDS
    rm -rf "$new" "$dir.from"
    if [ "$dir" != "$main" ] && [ -d "$main/.git" ]; then
        # Main's job holds its directory until main's build is whole.
        (
            flock -s 9
            written_into "$main"
            git -C "$main" rev-parse HEAD > "$new.from"
            copy_build "$main" "$new"
        ) 9> "$(lock_of main "$role")"
        # du counts a linked file once, in the first directory it is given, so the second line is the copy's own.
        echo "Made from $main in $((SECONDS - from)) s; its own files take $(du -sh "$main" "$new" | sed -n 2p | cut -f1)"
    else
        git init --quiet "$new"
        git -C "$new" remote add origin "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY"
        echo "Made from nothing"
    fi
    mv "$new" "$dir"
    [ ! -f "$new.from" ] || mv "$new.from" "$dir.from"
}

# Whether a work's directory is made again from main's before it is moved to COMMIT: main's head is another commit than
# the one the directory was made from, and COMMIT holds main's head in its history, as a work caught up with main does.
# Main's build then holds built all that main changed since, and the copy compiles only what the work changed; the
# directory itself would compile again all that main changed. A directory with no record of the commit it was made from
# is taken as made from another.
behind() {
    local dir=$1 role=$2 commit=$3 main="$root/main/$2" head
    [ "$dir" != "$main" ] && [ -d "$main/.git" ] || return 1
    head=$(git -C "$main" rev-parse HEAD)
    [ "$head" != "$(cat "$dir.from" 2> /dev/null)" ] || return 1
    fetch "$dir" "$commit"
    git -C "$dir" merge-base --is-ancestor "$head" "$commit" 2> /dev/null
}

# Makes main's directory DIR for ROLE the one the check of the work that merged COMMIT built, where that one is at
# COMMIT's tree: a squash merge lands the tree the check judged, and the check builds with the commands, the settings
# and at the path main's job builds with, so main's build of COMMIT is what the check built. Says which it took, or why it
# took none, and ends well only where it took one. The two directories are exchanged by one call, renameat2 with
# RENAME_EXCHANGE, through python3, as this machine's mv may lack the option and util-linux's exch is packaged apart: at
# no time is main's directory missing, and no file is written, so the files the two share with other works' directories
# by their links stay as they are. Main's old directory takes the work's place, and goes with it when `clean` finds the
# work merged. The work's directory is taken only where no job holds it, as main's job does not wait for a work's.
adopt() {
    local dir=$1 role=$2 commit=$3 tree n work
    # Called where a failure ends nothing (`||`), so each step that can fail says so itself.
    if ! fetch "$dir" "$commit" || ! tree=$(git -C "$dir" rev-parse "$commit^{tree}"); then
        echo "Builds again: $commit could not be fetched"
        return 1
    fi
    if [ "$(git -C "$dir" rev-parse 'HEAD^{tree}')" = "$tree" ]; then
        echo "Main's directory is at $tree already"
        return 1
    fi
    n=$(git -C "$dir" log -1 --format=%B "$commit" | sed -n 's/^Work: W\([0-9][0-9]*\)$/\1/p' | sed -n 1p)
    if [ -z "$n" ]; then
        echo "Builds again: $commit names no work"
        return 1
    fi
    work="$root/$n/$role"
    if [ ! -d "$work/.git" ]; then
        echo "Builds again: W$n's directory is not there"
        return 1
    fi
    (
        if ! flock -n 9; then
            echo "Builds again: a job holds W$n's directory"
            exit 1
        fi
        if [ "$(git -C "$work" rev-parse 'HEAD^{tree}' 2> /dev/null)" != "$tree" ]; then
            echo "Builds again: W$n's directory is at another tree"
            exit 1
        fi
        if ! said=$(python3 -I -c '
import ctypes, os, sys
libc = ctypes.CDLL(None, use_errno=True)
if not hasattr(libc, "renameat2"):
    sys.exit("the C library has no renameat2")
# AT_FDCWD, and RENAME_EXCHANGE.
if libc.renameat2(-100, os.fsencode(sys.argv[1]), -100, os.fsencode(sys.argv[2]), 2) != 0:
    sys.exit(os.strerror(ctypes.get_errno()))
' "$work" "$dir" 2>&1); then
            echo "::warning::Builds again: the exchange of $dir and $work failed:" \
                "${said:-python3 failed and said nothing}"
            exit 1
        fi
        echo "Took W$n's directory, which its check built at $tree"
    ) 9> "$(lock_of "$n" "$role")"
}

# Removes from main's directory DIR what main's own job does not make, saying what, so that a new work's copy does not
# take it: in `target`, each directory that is not one cargo builds a profile in (which holds `.fingerprint`), such as
# what tests keep in `tmp`, nextest's records and those of the fast checks; and in the page's `node_modules`, each
# directory named with a dot but npm's `.bin`, which is a tool's cache, as Vite's and Vitest's `.vite`. A cache there is
# written where it stands, and main's `node_modules` is linked into every work's whole: a work's tool would write into
# main's file. Main's job makes none of these, but a directory it took from a work holds them. An empty one holds
# nothing a copy could take, and is left.
prune() {
    local dir=$1 kept removed=()
    for kept in "$dir"/target/* "$dir"/target/.[!.]* "$dir"/client/node_modules/.[!.]*; do
        [ -d "$kept" ] && [ ! -L "$kept" ] || continue
        case $kept in
        "$dir"/target/*) [ ! -d "$kept/.fingerprint" ] || continue ;;
        "$dir"/client/node_modules/.bin) continue ;;
        esac
        [ -n "$(ls -A "$kept")" ] || continue
        rm -rf "$kept"
        removed+=("${kept#"$dir"/}")
    done
    [ ${#removed[@]} -eq 0 ] || echo "Removed from main's directory what main's job does not make: ${removed[*]}"
}

# Moves a checkout to a commit, and removes what the last job left in it but for what was built.
move() {
    local dir=$1 commit=$2
    fetch "$dir" "$commit"
    # A forced checkout writes again each file whose times or inode differ from what the index holds, and cargo would
    # take it for changed. The refresh reads those files, and records as they are those whose content is the same.
    git -C "$dir" update-index -q --refresh > /dev/null || :
    git -C "$dir" checkout --quiet --force --detach "$commit"
    git -C "$dir" clean -ffdxq -e target -e client/node_modules -e client/dist
}

# The newest commit of main's that DIR's checkout builds on: the merge base of its HEAD and the head of main's directory
# MAIN. Every commit of main passed the whole check, the lint with it, before it merged, so a lint need only look at what
# differs from this one. None where the two have no commit in common.
passed_base() {
    local dir=$1 main=$2 head
    head=$(git -C "$main" rev-parse HEAD)
    # Main's head is there where the work has caught up with it, and is fetched from main's directory where not.
    git -C "$dir" cat-file -e "$head^{commit}" 2> /dev/null || git -C "$dir" fetch --quiet --no-tags "$main" "$head"
    git -C "$dir" merge-base HEAD "$head" || echo "No commit of main's is in the history of $(git -C "$dir" rev-parse HEAD)" >&2
}

# Whether the work of a number has merged into main: the commit its merge made says its work in a line of its own.
merged() {
    local main="$root/main/test"
    [[ $1 =~ ^[0-9]+$ ]] && [ -d "$main/.git" ] && [ -n "$(git -C "$main" log -1 --format=%h --grep="^Work: W$1\$")" ]
}

case ${1:-} in
take)
    [ $# -eq 4 ] || { echo "usage: work-build.sh take NAME ROLE COMMIT" >&2; exit 2; }
    name=$2 role=$3 commit=$4
    [[ $name =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || { echo "::error::No directory is named $name"; exit 1; }
    [[ $role =~ ^(test|lint)$ ]] || { echo "::error::No directory is for $role"; exit 1; }
    [[ $commit =~ ^[0-9a-f]{40}$ ]] || { echo "::error::$commit is not a commit's 40 digits"; exit 1; }
    # Every later step runs in the box, which this machine must be able to make.
    if ! said=$(bwrap --dev-bind / / -- true 2>&1); then
        echo "::error::bubblewrap cannot make the box the job's steps run in on this machine (it must be installed and" \
            "allowed to make a user namespace): ${said:-bwrap failed and said nothing}"
        exit 1
    fi
    dir="$root/$name/$role"
    mkdir -p "$root"
    holder="$RUNNER_TEMP/work-build-$role" held="$RUNNER_TEMP/work-build-$role-held" built="$RUNNER_TEMP/work-build-$role-built"
    rm -f "$holder" "$held" "$built"
    mkfifo "$held"
    # Held by a process of its own, since the job's later steps are others than this one: it says it holds the lock, and
    # sleeps until a step gives the directory back, or the runner ends it with the job.
    nohup bash -c '{ exec 9> "$1" && flock 9 && echo $$ > "$2" && exec sleep infinity; } || : > "$2"' \
        bash "$(lock_of "$name" "$role")" "$held" < /dev/null > /dev/null 2>&1 &
    read -r pid < "$held" || { echo "::error::The lock of $dir could not be taken"; exit 1; }
    echo "$pid" > "$holder"
    echo "Took $dir after $SECONDS s"
    mkdir -p "$root/$name"
    touch "$dir.used"
    if [ "$name" = main ]; then
        written_into "$dir"
        # Main's build ends when the job gives the directory back, which marks the time.
        echo "$dir.built" > "$built"
    fi
    if [ -d "$dir/.git" ] && behind "$dir" "$role" "$commit"; then
        echo "$commit holds main's head, which $dir was not made from: it is made again from main's"
        rm -rf "$dir"
    fi
    if [ "$name" = main ] && [ -d "$dir/.git" ]; then
        adopt "$dir" "$role" "$commit" || :
    fi
    [ -d "$dir/.git" ] || make "$dir" "$role"
    # Every time, not only after `adopt` took a work's directory: a job stopped between the two leaves it to the next.
    if [ "$name" = main ]; then prune "$dir"; fi
    move "$dir" "$commit"
    echo "It is at $commit after $SECONDS s"
    mkdir -p "$box"
    echo "CHECKOUT=$dir" >> "$GITHUB_ENV"
    if [ "$role" = lint ] && [ "$name" != main ] && [ -d "$root/main/lint/.git" ]; then
        echo "LINT_BASE=$(passed_base "$dir" "$root/main/lint")" >> "$GITHUB_ENV"
    fi
    ;;
box)
    [ $# -eq 2 ] || { echo "usage: work-build.sh box SCRIPT" >&2; exit 2; }
    script=$2
    # Where no directory was taken, as in a step that runs after `take` failed, there is nothing to put in a box, and the
    # step runs where it stands.
    if [ -z "${CHECKOUT:-}" ]; then exec bash --noprofile --norc -eo pipefail "$script"; fi
    # The step starts in the directory taken or in one of its own, which in the box is the same under the box's path.
    case $PWD in
    "$CHECKOUT") here=$box ;;
    "$CHECKOUT"/*) here=$box${PWD#"$CHECKOUT"} ;;
    *) here=$PWD ;;
    esac
    exec bwrap --dev-bind / / --bind "$CHECKOUT" "$box" --chdir "$here" -- \
        bash --noprofile --norc -eo pipefail "$script"
    ;;
release)
    [ $# -eq 2 ] || { echo "usage: work-build.sh release ROLE" >&2; exit 2; }
    # There is none where `take` did not come to hold the lock.
    if [ -f "$RUNNER_TEMP/work-build-$2-built" ]; then touch "$(cat "$RUNNER_TEMP/work-build-$2-built")"; fi
    if [ -f "$RUNNER_TEMP/work-build-$2" ]; then kill "$(cat "$RUNNER_TEMP/work-build-$2")"; fi
    ;;
clean)
    mkdir -p "$root"
    for dir in "$root"/*/; do
        [ -d "$dir" ] || continue
        dir=${dir%/}
        name=${dir##*/}
        [ "$name" != main ] || continue
        if merged "$name"; then
            why="its work has merged"
        elif [ -z "$(find "$dir" -maxdepth 1 -name '*.used' -mmin "-$unused_minutes")" ]; then
            why="no job has taken it for a day"
        else
            continue
        fi
        # What removing it frees: its own files, as `make` says them.
        size=$(du -sh "$root/main" "$dir" | sed -n 2p | cut -f1)
        if flock -n "$(lock_of "$name" test)" flock -n "$(lock_of "$name" lint)" rm -rf "$dir"; then
            echo "Removed $dir, $size: $why"
        else
            echo "Left $dir, $size, which a job holds: $why"
        fi
    done
    du -sh "$root"/*/ 2> /dev/null | sort -rh || :
    df -h "$root"
    ;;
*)
    echo "usage: work-build.sh take NAME ROLE COMMIT | box SCRIPT | release ROLE | clean" >&2
    exit 2
    ;;
esac
