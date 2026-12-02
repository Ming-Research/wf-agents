#!/usr/bin/env bash
# The checkout and the build that each work of the engine keeps on the owner's machine, whose runners share a home. The
# jobs of fast.yml and ci.yml that compile the Rust use the work's, whichever runner they are on; work-builds.yml keeps
# what a new work starts from, and removes the builds of no more use.
#
#   work-build.sh take NAME ROLE COMMIT   takes NAME's directory for ROLE, for the rest of the job, and moves its
#                                         checkout to COMMIT; the job finds it in CHECKOUT
#   work-build.sh release ROLE            gives it back
#   work-build.sh clean                   removes the directories of no more use
#
# NAME is the number of the work; `pr-` and its number for a pull request that is not a work's; the name of the runner
# for any other run; or `main`, what a new one starts from. ROLE is `test`, the Rust tests, or `lint`: the two jobs of a
# run go on at once, so each has a directory of its own.
#
# The directory is $HOME/work-builds/wf-agents/NAME/ROLE: a checkout of the repository with cargo's `target`, the page's
# `node_modules` and its build in it. `NAME/ROLE.used` beside it was touched when a job last took it. Its path never
# changes, and git, which moves it to a commit, writes only the files that differ: cargo takes a file newer than its
# build for changed, and what rustc keeps to build a crate again is good only at the path it was made at.
#
# It runs on Linux, with util-linux's flock.
set -euo pipefail

root="$HOME/work-builds/wf-agents"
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

# Makes a directory anew: a clone of main's, with the page's dependencies and what cargo has built there, or with
# nothing where there is no main's. The files are linked, which costs the disk next to nothing: npm, cargo and rustc put
# a new file in the place of one of these, and never write into it. cargo does write into its records of what is built,
# so they are copied.
make() {
    local dir=$1 role=$2 new="$1.new" main="$root/main/$2" from=$SECONDS built profile
    rm -rf "$new"
    if [ "$dir" != "$main" ] && [ -d "$main/.git" ]; then
        (
            flock -s 9
            git clone --quiet --no-checkout "$main" "$new"
            mkdir -p "$new/client"
            [ ! -d "$main/client/node_modules" ] || cp -al "$main/client/node_modules" "$new/client/"
            for built in "$main"/target/*/deps; do
                [ -d "$built" ] || continue
                profile=${built%/deps}
                profile=${profile##*/}
                mkdir -p "$new/target/$profile"
                cp -al "$built" "$new/target/$profile/"
                cp -a "$main/target/$profile/.fingerprint" "$main/target/$profile/build" "$new/target/$profile/"
            done
        ) 9> "$(lock_of main "$role")"
        # The clone has checked out the branch of main's that main's HEAD stands on, the one every fetch writes; git
        # refuses to fetch into a branch that is checked out, so the clone's HEAD is detached at the same commit.
        git -C "$new" update-ref --no-deref HEAD "$(git -C "$new" rev-parse HEAD)"
        git -C "$new" remote set-url origin "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY"
        echo "Made from $main in $((SECONDS - from)) s"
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
    echo "CHECKOUT=$dir" >> "$GITHUB_ENV"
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
        size=$(du -sh "$dir" | cut -f1)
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
    echo "usage: work-build.sh take NAME ROLE COMMIT | release ROLE | clean" >&2
    exit 2
    ;;
esac
