#!/usr/bin/env bash
# The checkout and the build that each work of the engine keeps on the owner's machine, whose runners share a home. The
# jobs of fast.yml and ci.yml that compile the Rust use the work's, whichever runner they are on; work-builds.yml keeps
# what a new work starts from, and removes the builds of no more use.
#
#   work-build.sh take NAME ROLE COMMIT   takes NAME's directory for ROLE, for the rest of the job, and moves its
#                                         checkout to COMMIT; the job finds it in CHECKOUT
#   work-build.sh box SCRIPT              runs a step's script in the box of the directory taken (the job's shell)
#   work-build.sh release ROLE            gives it back
#   work-build.sh clean                   removes the directories of no more use
#
# NAME is the number of the work; `pr-` and its number for a pull request that is not a work's; the name of the runner
# for any other run; or `main`, what a new one starts from. ROLE is `test`, the Rust tests, or `lint`: the two jobs of a
# run go on at once, so each has a directory of its own.
#
# The directory is $HOME/work-builds/wf-agents/NAME/ROLE: a checkout of the repository with cargo's `target`, the page's
# `node_modules` and its build in it. `NAME/ROLE.used` beside it was touched when a job last took it. git, which moves it
# to a commit, writes only the files that differ: cargo takes a file newer than its build for changed.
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
# It runs on Linux, with util-linux's flock, rsync, and bubblewrap allowed to make a user namespace.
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
# crate's sources rustc writes beside it (`*.d`), the locks of rustc's caches, and the checkout itself.
copy_build() {
    local from=$1 to=$2 profile
    rsync -a --exclude=/.git/objects --exclude=/client/node_modules --exclude='/target/*/deps' \
        --exclude='/target/*/incremental' "$from/" "$to/"
    cp -al "$from/.git/objects" "$to/.git/"
    [ ! -d "$from/client/node_modules" ] || cp -al "$from/client/node_modules" "$to/client/"
    for profile in "$from"/target/*/; do
        profile=${profile%/}
        profile=${profile#"$from/"}
        for made in deps incremental; do
            [ -d "$from/$profile/$made" ] || continue
            cp -al "$from/$profile/$made" "$to/$profile/"
            # A linked file has the times of the one it stands for, so rsync is told to copy whatever the times say.
            rsync -a --ignore-times --include='*/' --include='*.d' --include='*.lock' --exclude='*' \
                "$from/$profile/$made/" "$to/$profile/$made/"
        done
    done
}

# Makes a directory anew: a copy of main's (copy_build), or with nothing where there is no main's.
make() {
    local dir=$1 role=$2 new="$1.new" main="$root/main/$2" from=$SECONDS
    rm -rf "$new"
    if [ "$dir" != "$main" ] && [ -d "$main/.git" ]; then
        # Main's job holds its directory until main's build is whole.
        (
            flock -s 9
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
    holder="$RUNNER_TEMP/work-build-$role" held="$RUNNER_TEMP/work-build-$role-held"
    rm -f "$holder" "$held"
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
    [ -d "$dir/.git" ] || make "$dir" "$role"
    move "$dir" "$commit"
    echo "It is at $commit after $SECONDS s"
    mkdir -p "$box"
    echo "CHECKOUT=$dir" >> "$GITHUB_ENV"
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
