#!/usr/bin/env bash
# Exercise the deployment guardrails with disposable local Git remotes only.
set -euo pipefail
cd "$(dirname "$0")/../.."
project=$(awk -F '"' '/^name = / {print $2; exit}' Cargo.toml)
export GITHUB_REPOSITORY=axxapy/$project GIT_ALLOW_PROTOCOL=file
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export HOME=$work GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=Test GIT_AUTHOR_EMAIL=test@example.invalid GIT_COMMITTER_NAME=Test GIT_COMMITTER_EMAIL=test@example.invalid
unset AUR_SSH_PRIVATE_KEY
mkdir "$work/repos" "$work/new"
packages=("$project" "$project-bin")
recipe() {
    local dest=$1 pkg=$2 version=$3
    mkdir -p "$dest"
    # If an updater executes the PKGBUILD instead of copying it, fail the test.
    printf 'pkgname=%s\npkgver=%s\npkgrel=1\nexit 91\n' "$pkg" "$version" > "$dest/PKGBUILD"
    printf 'pkgbase = %s\n\tpkgver = %s\n\tpkgrel = 1\npkgname = %s\n' "$pkg" "$version" "$pkg" > "$dest/.SRCINFO"
}
update() { TAG=$1 bash .github/scripts/aur.sh test-local "$work/new" "$work/repos"; }
for pkg in "${packages[@]}"; do
    dir=$work/$pkg
    git init -qb master "$dir"
    echo 0BSD > "$dir/LICENSE"
    recipe "$dir" "$pkg" 1.0.0
    git -C "$dir" add -f PKGBUILD .SRCINFO LICENSE
    git -C "$dir" commit -qm initial
    git clone -q --bare "$dir" "$work/repos/$pkg.git"
    recipe "$work/new/$pkg" "$pkg" 1.1.0
done
# Failure on the second package must not publish the first.
if update v1.1.0-rc.1; then exit 1; fi
recipe "$work/new/$project-bin" wrong-name 1.1.0
if update v1.1.0; then exit 1; fi
test "$(git -C "$work/repos/$project.git" rev-list --count master)" = 1
recipe "$work/new/$project-bin" "$project-bin" 1.1.0
update v1.1.0
update v1.1.0
echo '# changed' >> "$work/new/$project/PKGBUILD"
if update v1.1.0; then exit 1; fi
for pkg in "${packages[@]}"; do recipe "$work/new/$pkg" "$pkg" 1.0.0; done
if update v1.0.0; then exit 1; fi
for pkg in "${packages[@]}"; do
    repo=$work/repos/$pkg.git
    test "$(git -C "$repo" rev-list --count master)" = 2
    test "$(git -C "$repo" show master:LICENSE)" = 0BSD
    git -C "$repo" show master:PKGBUILD | grep -Fx 'pkgver=1.1.0'
done
echo 'AUR deployment checks passed'
