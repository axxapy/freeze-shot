#!/usr/bin/env bash
# Consume the two recipes from this release, never source them in the credentialed job.
set -euo pipefail
umask 077
fail() { echo "AUR: $*" >&2; exit 1; }
case ${GITHUB_REPOSITORY:?} in
    axxapy/freeze-shot|axxapy/hypr-share-picker) project=${GITHUB_REPOSITORY#*/} ;;
    *) fail 'unexpected repository' ;;
esac
[[ ${TAG:?} =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail 'expected a stable vX.Y.Z tag'
version=${TAG#v}
packages=("$project" "$project-bin")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

field() {
    awk -v key="$2" '$1 == key && $2 == "=" {print $3}' "$1"
}

# Verify the tag again after the approval wait. Only accept the exact archives
# hashed by this workflow's upload job, even if a release asset was replaced.
fetch() {
    local dest=$1 api="https://api.github.com/repos/$GITHUB_REPOSITORY" pkg expected archive
    mkdir -p "$dest"
    local -a request=(curl -fsS --retry 3 -H "Authorization: Bearer ${GH_TOKEN:?}")
    "${request[@]}" "$api/releases/latest" > "$work/release.json"
    jq -e --arg tag "$TAG" --arg id "${RELEASE_ID:?}" \
        '.tag_name == $tag and (.id|tostring) == $id and (.draft|not) and (.prerelease|not)' \
        "$work/release.json" >/dev/null || fail 'not the current stable release'
    "${request[@]}" "$api/commits/$TAG" | jq -e --arg sha "${GITHUB_SHA:?}" '.sha == $sha' >/dev/null || fail 'tag moved'
    for pkg in "${packages[@]}"; do
        archive=$pkg-aur.tar.gz
        expected=${SOURCE_SHA:?}
        if [[ $pkg == *-bin ]]; then expected=${BINARY_SHA:?}; fi
        [[ $expected =~ ^[0-9a-f]{64}$ ]] || fail 'missing recipe digest'
        curl -fsSL --retry 3 --proto '=https' --proto-redir '=https' \
            "https://github.com/$GITHUB_REPOSITORY/releases/download/$TAG/$archive" -o "$work/$archive"
        echo "$expected  $work/$archive" | sha256sum -c -
        mkdir "$dest/$pkg"
        for file in PKGBUILD .SRCINFO; do
            bsdtar -xOf "$work/$archive" "$file" > "$dest/$pkg/$file"
            test -s "$dest/$pkg/$file"
        done
    done
}

configure_ssh() {
    [[ ${GITHUB_EVENT_NAME:-} == release && ${GITHUB_REF:-} == "refs/tags/$TAG" ]] || fail 'expected a tagged release'
    [[ -n ${AUR_SSH_PRIVATE_KEY:-} ]] || fail 'missing environment key'
    printf '%s\n' "$AUR_SSH_PRIVATE_KEY" > "$work/key"
    unset AUR_SSH_PRIVATE_KEY
    ssh-keygen -y -P '' -f "$work/key" | awk 'NR==1 {ok=($1=="ssh-mldsa44-ed25519")} END{exit !ok}' || fail 'expected ML-DSA-44 + Ed25519'
    # AUR's official Ed25519 host fingerprint: SHA256:RFzBCUItH9LZS0cKB5UE6ceAYhBD5C8GeOBip8Z11+4
    echo 'aur.archlinux.org ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIEuBKrPzbawxA/k2g6NcyV5jmqwJ2s+zpgZGZ7tpLIcN' > "$work/known_hosts"
    export GIT_SSH_COMMAND="ssh -F /dev/null -i '$work/key' -o IdentityAgent=none -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=15 -o StrictHostKeyChecking=yes -o UpdateHostKeys=no -o GlobalKnownHostsFile=/dev/null -o UserKnownHostsFile='$work/known_hosts' -o HostKeyAlgorithms=ssh-ed25519 -o PubkeyAcceptedAlgorithms=ssh-mldsa44-ed25519 -o KexAlgorithms=mlkem768x25519-sha256"
}

update() {
    local dest=$1 remote=$2 pkg tree info old prior file oid
    local -a pending=()
    for pkg in "${packages[@]}"; do
        tree="$work/$pkg"
        info="$dest/$pkg/.SRCINFO"
        [[ $(field "$info" pkgbase) == "$pkg" && $(field "$info" pkgname) == "$pkg" &&
           $(field "$info" pkgver) == "$version" && $(field "$info" pkgrel) == 1 && -z $(field "$info" epoch) ]] || fail "invalid metadata for $pkg"
        grep -Fxq "pkgname=$pkg" "$dest/$pkg/PKGBUILD" && grep -Fxq "pkgver=$version" "$dest/$pkg/PKGBUILD" || fail "invalid PKGBUILD for $pkg"
        git clone --quiet --no-checkout --single-branch --branch master "$remote/$pkg.git" "$tree"
        git -C "$tree" show HEAD:.SRCINFO > "$work/previous"
        old=$(field "$work/previous" pkgver)
        prior=$(field "$work/previous" pkgrel)
        [[ $(field "$work/previous" pkgbase) == "$pkg" && -n $old && -n $prior && -z $(field "$work/previous" epoch) ]] || fail "unexpected AUR metadata for $pkg"
        # Preserve LICENSE and any other package files. Neither tree is checked out.
        git -C "$tree" read-tree HEAD
        for file in PKGBUILD .SRCINFO; do
            oid=$(git -C "$tree" hash-object -w --stdin < "$dest/$pkg/$file")
            git -C "$tree" update-index --add --cacheinfo "100644,$oid,$file"
        done
        if git -C "$tree" diff --cached --quiet; then
            echo "$pkg already current"
            continue
        fi
        [[ $(vercmp "$version-1" "$old-$prior") == 1 ]] || fail "refusing $pkg $old-$prior -> $version-1"
        git -C "$tree" diff --cached --check
        git -C "$tree" -c user.name='Alexey Manukhin' -c user.email=axxapy@gmail.com commit -qm "Update $pkg to $version-1"
        pending+=("$tree")
    done
    # Preflight both packages before either push. A normal non-force push also
    # rejects concurrent changes. A rerun can finish a partially successful pair.
    for tree in "${pending[@]}"; do
        git -C "$tree" push origin HEAD:refs/heads/master
        [[ $(git -C "$tree" ls-remote origin refs/heads/master | cut -f1) == "$(git -C "$tree" rev-parse HEAD)" ]] || fail 'remote head mismatch'
    done
}

case ${1:-} in
    fetch) fetch "${2:?}" ;;
    publish) configure_ssh; update "${2:?}" ssh://aur@aur.archlinux.org ;;
    test-local)
        [[ -z ${AUR_SSH_PRIVATE_KEY:-} && -d ${3:?} ]] || fail 'expected local test repositories and no key'
        export GIT_ALLOW_PROTOCOL=file
        update "${2:?}" "$(realpath "$3")" ;;
    *) fail 'expected fetch, publish or test-local' ;;
esac
