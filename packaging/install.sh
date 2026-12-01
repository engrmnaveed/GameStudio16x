#!/bin/sh
# Install GameStudio16x on a Mac, into ~/Applications, from a release's disk image.
#
# The app has no Developer ID signature and is not notarised, so macOS blocks it the first time when a
# browser downloaded it. This script fetches the disk image with curl, which leaves no download mark,
# checks its SHA-256 against the release's, checks that the app's own signature is whole, and copies it to
# ~/Applications. It needs no administrator's password and changes nothing else.

set -eu

# The release this script came with. The release's workflow writes it here.
RELEASE=@VERSION@
REPOSITORY=engrmnaveed/GameStudio16x
APP=GameStudio16x.app
ID=com.16xbrains.gamestudio16x

usage() {
    cat <<'EOF'
usage: install.sh [--version VERSION] [--from FOLDER]
       install.sh --uninstall

Installs GameStudio16x into ~/Applications and replaces an earlier copy of it there.

--version VERSION  another release than the one this script came with
--from FOLDER      take the disk image and its .sha256 file from a folder instead of downloading them
--uninstall        remove ~/Applications/GameStudio16x.app; your projects and settings stay
EOF
}

fail() {
    printf 'install: %s\n' "$1" >&2
    exit 1
}

version=$RELEASE
from=
uninstall=false
while [ $# -gt 0 ]; do
    case "$1" in
        --version) [ $# -ge 2 ] || fail "--version needs a version."; version=$2; shift 2 ;;
        --from) [ $# -ge 2 ] || fail "--from needs a folder."; from=$2; shift 2 ;;
        --uninstall) uninstall=true; shift ;;
        -h | --help) usage; exit 0 ;;
        *) usage >&2; fail "unknown argument: $1" ;;
    esac
done

[ "$(uname -s)" = Darwin ] || fail "this installs the Mac app. For Linux and Windows, see the release's page."

app_dir=$HOME/Applications
target=$app_dir/$APP
work=
mounted=

cleanup() {
    [ -z "$mounted" ] || hdiutil detach "$mounted" -quiet >/dev/null 2>&1 || true
    [ -z "$work" ] || rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# True when $1 is this app: a real folder whose bundle identifier is ours.
is_ours() {
    [ -d "$1" ] && [ ! -L "$1" ] &&
        [ "$(plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist" 2>/dev/null)" = "$ID" ]
}

# Moves an installed copy into the work folder, which is removed at the end. Anything else at that
# path is left alone.
take_installed() {
    is_ours "$target" || fail "something other than GameStudio16x is at $target. Move it, then run this again."
    if pgrep -f "$target/Contents/MacOS/" >/dev/null 2>&1; then
        fail "quit GameStudio16x, then run this again."
    fi
    mv "$target" "$work/previous.app"
}

work=$(mktemp -d "${TMPDIR:-/tmp}/gamestudio16x-install.XXXXXX")

if "$uninstall"; then
    if [ ! -e "$target" ] && [ ! -L "$target" ]; then
        printf 'No GameStudio16x in %s.\n' "$app_dir" >&2
        exit 0
    fi
    take_installed
    printf 'Removed %s. Your projects and settings stay.\n' "$target" >&2
    exit 0
fi

case "$version" in
    '' | *@*) fail "this copy of the script names no release. Say which with --version." ;;
    *[!A-Za-z0-9.+-]*) fail "that is not a version: $version" ;;
esac
image=gamestudio16x-$version-macos-universal.dmg

if [ -n "$from" ]; then
    cp "$from/$image" "$from/$image.sha256" "$work/" || fail "$from does not hold $image and its .sha256 file."
else
    base=https://github.com/$REPOSITORY/releases/download/v$version
    for file in "$image.sha256" "$image"; do
        curl --disable --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
            --retry 2 --connect-timeout 15 --max-time 600 --output "$work/$file" "$base/$file" ||
            fail "could not download $file of release v$version."
    done
fi

# The checksum file has one line: 64 hexadecimal digits, two spaces, the image's name.
read -r expected name extra < "$work/$image.sha256" || fail "the checksum file is empty or cut off."
[ "$name" = "$image" ] && [ -z "$extra" ] && [ "${#expected}" -eq 64 ] ||
    fail "the checksum file is not for $image."
actual=$(shasum -a 256 < "$work/$image")
[ "${actual%% *}" = "$expected" ] || fail "$image does not match its checksum. Nothing was installed."

mkdir "$work/image"
# Standard input is closed: an image that asked a question would be refused, never answered for the user.
hdiutil attach "$work/$image" -nobrowse -readonly -noautoopen -quiet -mountpoint "$work/image" </dev/null ||
    fail "could not open $image."
mounted=$work/image
is_ours "$mounted/$APP" || fail "$image does not hold GameStudio16x."
ditto "$mounted/$APP" "$work/$APP" || fail "could not copy the app out of $image."
codesign --verify --deep --strict "$work/$APP" 2>/dev/null || fail "the app's signature does not verify."

mkdir -p "$app_dir"
if [ -e "$target" ] || [ -L "$target" ]; then take_installed; fi
if ! mv "$work/$APP" "$target"; then
    [ ! -d "$work/previous.app" ] || mv "$work/previous.app" "$target"
    fail "could not move the app into $app_dir."
fi

printf 'Installed GameStudio16x %s in %s.\n' "$version" "$app_dir" >&2
printf 'Open it from Spotlight or Launchpad. On Home, choose the engine'"'"'s program.\n' >&2
