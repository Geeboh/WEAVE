#!/bin/sh
# WEAVE user-global release installer. Linux x86-64; no automatic sudo.
# Packaging replaces the one placeholder below with a pinned release version.
set -eu
umask 077
RELEASE_VERSION='@WEAVE_RELEASE_VERSION@'
ACTION=${1:-install}
case "$ACTION" in
  install|update|uninstall|rollback|status) [ "$#" -eq 0 ] || shift ;;
  help|--help|-h)
    printf '%s\n' 'Usage: install.sh install|update|uninstall|rollback|status [--version X.Y.Z] [--prefix ABSOLUTE] [--bin-dir ABSOLUTE] [--artifact-dir DIR]'
    exit 0 ;;
  *) printf '%s\n' "Unknown operation: $ACTION" >&2; exit 2 ;;
esac
PREFIX=${XDG_DATA_HOME:-"$HOME/.local/share"}/weave/app
BIN_DIR=$HOME/.local/bin
VERSION=$RELEASE_VERSION
ARTIFACT_DIR=
STAGE=
LOCK=
SWITCHED=0
COMMITTED=0
NEW_LINK=0
OLD_CURRENT=
OLD_PREVIOUS=
NEW_VERSION=
NEW_HASH=
PUBLISHED_NEW=0

say() { printf 'WEAVE: %s\n' "$*"; }
die() { printf 'WEAVE: %s\n' "$*" >&2; exit 1; }
valid_version() { printf '%s\n' "$1" | LC_ALL=C grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9]+([.-][A-Za-z0-9]+)*)?$'; }
valid_hash() { printf '%s\n' "$1" | LC_ALL=C grep -Eq '^[a-f0-9]{64}$'; }
reject_delimiters() {
  case "$1" in *'|'*|*'
'*|*'\t'*) die 'Paths and options must not contain delimiters or newlines.' ;; esac
  [ "$(printf '%s' "$1" | tr -d '\011\015')" = "$1" ] || die 'Paths and options must not contain tabs or carriage returns.'
}
while [ "$#" -gt 0 ]; do
  [ "$#" -ge 2 ] || die "Missing value for $1"
  case "$1" in
    --version) VERSION=$2 ;;
    --prefix) PREFIX=$2 ;;
    --bin-dir) BIN_DIR=$2 ;;
    --artifact-dir) ARTIFACT_DIR=$2 ;;
    *) die "Unknown option: $1" ;;
  esac
  shift 2
done
for value in "$PREFIX" "$BIN_DIR" "$VERSION" "$ARTIFACT_DIR"; do reject_delimiters "$value"; done
case "$PREFIX" in /*) ;; *) die '--prefix must be absolute.' ;; esac
case "$BIN_DIR" in /*) ;; *) die '--bin-dir must be absolute.' ;; esac
[ "$PREFIX" != / ] && [ "$BIN_DIR" != / ] || die 'Refusing filesystem root as an installation path.'
case "$ACTION" in
  install|update) valid_version "$VERSION" || die 'Use a version-pinned release installer or supply --version X.Y.Z.' ;;
esac
[ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] || die 'This release installer currently supports Linux x86-64 only.'
TARGET=linux-x86_64
for utility in awk grep tar mktemp readlink mv wc tr timeout sed ls cp chmod cat rmdir rm ln uname; do command -v "$utility" >/dev/null 2>&1 || die "Required utility unavailable: $utility"; done
if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | awk '{print $1}'; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | awk '{print $1}'; }
else
  die 'Install sha256sum or shasum before continuing.'
fi

cleanup() {
  result=$?
  trap - EXIT HUP INT TERM
  if [ "$SWITCHED" -eq 1 ] && [ "$COMMITTED" -eq 0 ] && [ -n "$STAGE" ]; then
    if [ -n "$OLD_CURRENT" ]; then
      ln -s "releases/$OLD_CURRENT" "$STAGE/revert-current" && mv -Tf "$STAGE/revert-current" "$PREFIX/current" || true
    elif [ -L "$PREFIX/current" ]; then
      [ "$(readlink "$PREFIX/current")" != "releases/$NEW_VERSION" ] || rm -f "$PREFIX/current"
    fi
    if [ -n "$OLD_PREVIOUS" ]; then
      ln -s "releases/$OLD_PREVIOUS" "$STAGE/revert-previous" && mv -Tf "$STAGE/revert-previous" "$PREFIX/previous" || true
    elif [ -L "$PREFIX/previous" ]; then
      rm -f "$PREFIX/previous"
    fi
    if [ "$NEW_LINK" -eq 1 ] && [ -L "$BIN_DIR/weave" ]; then
      [ "$(readlink "$BIN_DIR/weave")" != "$PREFIX/current/weave" ] || rm -f "$BIN_DIR/weave"
    fi
  fi
  if [ "$PUBLISHED_NEW" -eq 1 ] && [ "$COMMITTED" -eq 0 ]; then
    published=$PREFIX/releases/$NEW_VERSION
    selected=
    [ ! -L "$PREFIX/current" ] || selected=$(readlink "$PREFIX/current")
    # Remove only the exact newly published bytes, and never a selected executable.
    if [ "$selected" != "releases/$NEW_VERSION" ] && [ ! -L "$published" ] && [ -f "$published/weave" ] && [ ! -L "$published/weave" ] && [ "$(sha256 "$published/weave")" = "$NEW_HASH" ]; then
      rm -f "$published/weave"
      rmdir "$published" 2>/dev/null || true
      rmdir "$PREFIX/releases" 2>/dev/null || true
    fi
  fi
  if [ -n "$STAGE" ] && [ -d "$STAGE" ] && [ ! -L "$STAGE" ]; then
    # Only these fixed files can be created in the private staging directory.
    rm -f "$STAGE/archive.tar.gz" "$STAGE/SHA256SUMS" "$STAGE/list" "$STAGE/details" "$STAGE/receipt" "$STAGE/current" "$STAGE/previous" "$STAGE/revert-current" "$STAGE/revert-previous"
    if [ -d "$STAGE/release" ] && [ ! -L "$STAGE/release" ]; then
      rm -f "$STAGE/release/weave"
      rmdir "$STAGE/release" 2>/dev/null || true
    fi
    rmdir "$STAGE" 2>/dev/null || true
  fi
  if [ -n "$LOCK" ]; then rm -f "$LOCK/pid"; rmdir "$LOCK" 2>/dev/null || true; fi
  exit "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' HUP TERM

[ ! -L "$PREFIX" ] || die 'Installation prefix must not itself be a symlink.'
if [ ! -d "$PREFIX" ]; then
  case "$ACTION" in
    install) mkdir -p "$PREFIX" ;;
    status|uninstall) say 'Not installed; no files changed.'; exit 0 ;;
    *) die 'No managed WEAVE installation exists at this prefix.' ;;
  esac
fi
PREFIX=$(CDPATH= cd "$PREFIX" && pwd -P)
RECEIPT=$PREFIX/install-receipt.tsv
RECEIPT_FINGERPRINT=none
[ ! -f "$RECEIPT" ] || RECEIPT_FINGERPRINT=$(sha256 "$RECEIPT")
if [ -f "$RECEIPT" ]; then
  [ ! -L "$RECEIPT" ] || die 'Refusing a symlink installation receipt.'
  [ "$(sed -n '1p' "$RECEIPT")" = 'WEAVE-INSTALL-RECEIPT 1' ] || die 'Unrecognized installation receipt.'
  [ "$(awk -F '\t' '$1=="prefix" {print $2}' "$RECEIPT")" = "$PREFIX" ] || die 'Receipt prefix mismatch.'
  RECEIPT_BIN=$(awk -F '\t' '$1=="bin_dir" {print $2}' "$RECEIPT")
  [ "$RECEIPT_BIN" = "$BIN_DIR" ] || die 'Use the original --bin-dir from the installation receipt.'
  # Validate every record before using any path from it.
  awk -F '\t' 'NR==1 {next} $1=="prefix" || $1=="bin_dir" || $1=="current" || $1=="previous" {if(NF!=2 || seen[$1]++) exit 1; next} $1=="release" {if(NF!=3 || versions[$2]++) exit 1; next} {exit 1} END {if(!seen["prefix"] || !seen["bin_dir"] || !seen["current"] || !seen["previous"]) exit 1}' "$RECEIPT" || die 'Malformed installation receipt.'
  awk -F '\t' '$1=="release" {print $2 " " $3}' "$RECEIPT" | while IFS=' ' read -r release hash; do
    valid_version "$release" && valid_hash "$hash" || exit 1
  done || die 'Unsafe release record in receipt.'
  OLD_CURRENT=$(awk -F '\t' '$1=="current" {print $2}' "$RECEIPT")
  OLD_PREVIOUS=$(awk -F '\t' '$1=="previous" {print $2}' "$RECEIPT")
  valid_version "$OLD_CURRENT" || die 'Receipt has no valid current version.'
  [ -z "$OLD_PREVIOUS" ] || valid_version "$OLD_PREVIOUS" || die 'Receipt has invalid previous version.'
  for release in "$OLD_CURRENT" "$OLD_PREVIOUS"; do
    [ -z "$release" ] || awk -F '\t' -v v="$release" '$1=="release" && $2==v {found=1} END {exit !found}' "$RECEIPT" || die 'Receipt references an unowned release.'
  done
  [ -L "$PREFIX/current" ] && [ "$(readlink "$PREFIX/current")" = "releases/$OLD_CURRENT" ] || die 'Current pointer differs from receipt; inspect the installation before retrying.'
  if [ -n "$OLD_PREVIOUS" ]; then
    [ -L "$PREFIX/previous" ] && [ "$(readlink "$PREFIX/previous")" = "releases/$OLD_PREVIOUS" ] || die 'Previous pointer differs from receipt.'
  elif [ -e "$PREFIX/previous" ] || [ -L "$PREFIX/previous" ]; then
    die 'Unmanaged previous pointer exists.'
  fi
else
  [ ! -L "$RECEIPT" ] || die 'Refusing a symlink receipt.'
  case "$ACTION" in install) ;; status|uninstall) say 'No managed receipt; existing files preserved.'; exit 0 ;; *) die 'No managed WEAVE installation exists.' ;; esac
  [ -z "$(ls -A "$PREFIX")" ] || die 'Refusing a nonempty installation prefix without a WEAVE receipt.'
fi

if [ "$ACTION" = status ]; then
  say "Installed v$OLD_CURRENT at $PREFIX; previous=${OLD_PREVIOUS:-none}."
  say "Command link: $BIN_DIR/weave; data/config/backups are outside installer ownership."
  exit 0
fi

LOCK=$PREFIX/.install-lock
mkdir "$LOCK" 2>/dev/null || { LOCK=; die 'Another installer is active, or a stale .install-lock needs inspection. Do not remove an active lock.'; }
printf '%s\n' "$$" > "$LOCK/pid"
CURRENT_FINGERPRINT=none
[ ! -f "$RECEIPT" ] || CURRENT_FINGERPRINT=$(sha256 "$RECEIPT")
[ "$CURRENT_FINGERPRINT" = "$RECEIPT_FINGERPRINT" ] || die 'Installation changed before the lock was acquired; retry with the current receipt.'
STAGE=$(mktemp -d "$PREFIX/.weave-stage.XXXXXX")
if [ -e "$BIN_DIR/weave" ] || [ -L "$BIN_DIR/weave" ]; then
  [ -L "$BIN_DIR/weave" ] && [ "$(readlink "$BIN_DIR/weave")" = "$PREFIX/current/weave" ] || die 'Refusing to overwrite an unrelated weave command.'
fi
[ ! -L "$PREFIX/releases" ] || die 'Managed release directory must not be a symlink.'

release_hash() { awk -F '\t' -v v="$1" '$1=="release" && $2==v {print $3}' "$RECEIPT"; }
check_release() {
  candidate=$PREFIX/releases/$1/weave
  [ ! -L "$PREFIX/releases/$1" ] && [ -f "$candidate" ] && [ ! -L "$candidate" ] && [ -x "$candidate" ] || die "Invalid owned release: $1"
  [ "$(sha256 "$candidate")" = "$(release_hash "$1")" ] || die "Installed release $1 was modified; it will not be used or deleted automatically."
}
write_receipt() {
  printf '%s\n' 'WEAVE-INSTALL-RECEIPT 1' > "$STAGE/receipt"
  printf 'prefix\t%s\nbin_dir\t%s\ncurrent\t%s\nprevious\t%s\n' "$PREFIX" "$BIN_DIR" "$NEW_VERSION" "$OLD_CURRENT" >> "$STAGE/receipt"
  if [ -f "$RECEIPT" ]; then awk -F '\t' '$1=="release" {print $0}' "$RECEIPT" >> "$STAGE/receipt"; fi
  if [ -n "${NEW_HASH:-}" ]; then printf 'release\t%s\t%s\n' "$NEW_VERSION" "$NEW_HASH" >> "$STAGE/receipt"; fi
}
switch_version() {
  write_receipt
  ln -s "releases/$NEW_VERSION" "$STAGE/current"
  if [ -n "$OLD_CURRENT" ]; then ln -s "releases/$OLD_CURRENT" "$STAGE/previous"; fi
  mkdir -p "$BIN_DIR"
  if [ ! -L "$BIN_DIR/weave" ]; then
    ln -s "$PREFIX/current/weave" "$BIN_DIR/weave"
    NEW_LINK=1
  fi
  SWITCHED=1
  if [ -n "$OLD_CURRENT" ]; then mv -Tf "$STAGE/previous" "$PREFIX/previous"; fi
  mv -Tf "$STAGE/current" "$PREFIX/current"
  mv -Tf "$STAGE/receipt" "$RECEIPT"
  COMMITTED=1
}

case "$ACTION" in
  uninstall)
    # Preserve modified release files and unknown contents; remove only recorded bytes.
    awk -F '\t' '$1=="release" {print $2 " " $3}' "$RECEIPT" | while IFS=' ' read -r release hash; do
      directory=$PREFIX/releases/$release
      binary=$directory/weave
      if [ ! -L "$directory" ] && [ -f "$binary" ] && [ ! -L "$binary" ] && [ "$(sha256 "$binary")" = "$hash" ]; then
        rm -f "$binary"
        rmdir "$directory" 2>/dev/null || true
      else
        say "Preserved modified or unrecognized release files: $release"
      fi
    done
    [ ! -L "$BIN_DIR/weave" ] || rm -f "$BIN_DIR/weave"
    rm -f "$PREFIX/current" "$PREFIX/previous" "$RECEIPT"
    rmdir "$PREFIX/releases" 2>/dev/null || true
    say 'Uninstalled managed command and unchanged release files. Library, configuration, backups and unmanaged files are preserved.'
    exit 0 ;;
  rollback)
    [ -n "$OLD_PREVIOUS" ] || die 'No previous managed version is available.'
    check_release "$OLD_PREVIOUS"
    NEW_VERSION=$OLD_PREVIOUS
    NEW_HASH=
    switch_version
    say "Rolled back to v$NEW_VERSION; previous v$OLD_CURRENT is retained."
    exit 0 ;;
esac

[ -z "$OLD_CURRENT" ] || check_release "$OLD_CURRENT"
ARTIFACT=weave-v$VERSION-$TARGET.tar.gz
if [ -n "$ARTIFACT_DIR" ]; then
  [ -d "$ARTIFACT_DIR" ] || die 'Offline artifact directory does not exist.'
  [ ! -L "$ARTIFACT_DIR/$ARTIFACT" ] && [ -f "$ARTIFACT_DIR/$ARTIFACT" ] || die 'Offline artifact must be a regular file.'
  [ ! -L "$ARTIFACT_DIR/SHA256SUMS" ] && [ -f "$ARTIFACT_DIR/SHA256SUMS" ] || die 'Offline SHA256SUMS must be a regular file.'
  [ "$(wc -c < "$ARTIFACT_DIR/$ARTIFACT")" -le 134217728 ] || die 'Offline archive exceeds size limit.'
  [ "$(wc -c < "$ARTIFACT_DIR/SHA256SUMS")" -le 1048576 ] || die 'Offline checksum file exceeds size limit.'
  cp "$ARTIFACT_DIR/$ARTIFACT" "$STAGE/archive.tar.gz"
  cp "$ARTIFACT_DIR/SHA256SUMS" "$STAGE/SHA256SUMS"
else
  command -v curl >/dev/null 2>&1 || die 'curl is required for release downloads.'
  BASE=https://github.com/Geeboh/WEAVE/releases/download/v$VERSION
  curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 --connect-timeout 15 --max-time 300 --max-filesize 134217728 "$BASE/$ARTIFACT" -o "$STAGE/archive.tar.gz"
  curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 --connect-timeout 15 --max-time 60 --max-filesize 1048576 "$BASE/SHA256SUMS" -o "$STAGE/SHA256SUMS"
fi
[ "$(wc -c < "$STAGE/archive.tar.gz")" -le 134217728 ] || die 'Archive exceeds 128 MiB installer limit.'
EXPECTED=$(awk -v name="$ARTIFACT" '$2==name {print $1; count++} END {if(count!=1) exit 1}' "$STAGE/SHA256SUMS") || die 'Expected exactly one checksum entry for this artifact.'
valid_hash "$EXPECTED" || die 'Invalid SHA-256 checksum entry.'
[ "$(sha256 "$STAGE/archive.tar.gz")" = "$EXPECTED" ] || die 'Release checksum mismatch; current installation is unchanged.'
(ulimit -f 262144; LC_ALL=C timeout 30 tar -tzf "$STAGE/archive.tar.gz" > "$STAGE/list") || die 'Archive listing failed.'
[ "$(wc -l < "$STAGE/list")" -eq 1 ] && [ "$(cat "$STAGE/list")" = weave ] || die 'Archive must contain exactly one weave file; paths, duplicate names and extra members are rejected.'
(ulimit -f 262144; LC_ALL=C timeout 30 tar -tvzf "$STAGE/archive.tar.gz" > "$STAGE/details") || die 'Archive metadata inspection failed.'
awk 'NR==1 && substr($1,1,1)=="-" && $3 ~ /^[0-9]+$/ && $3 <= 134217728 {ok=1} END {exit !(ok && NR==1)}' "$STAGE/details" || die 'Archive member must be a regular file no larger than 128 MiB; links are rejected.'
mkdir "$STAGE/release"
# Stream a single regular member to a new file; never extract archive paths.
(ulimit -f 262144; timeout 60 tar -xOzf "$STAGE/archive.tar.gz" -- weave > "$STAGE/release/weave") || die 'Bounded archive extraction failed.'
[ "$(wc -c < "$STAGE/release/weave")" -le 134217728 ] || die 'Extracted executable exceeds size limit.'
chmod 755 "$STAGE/release/weave"
command -v timeout >/dev/null 2>&1 || die 'The Linux timeout utility is required for a bounded version probe.'
PROBE=$(timeout 10 "$STAGE/release/weave" --version) || die 'Executable version probe failed; old installation is unchanged.'
case "$PROBE" in "$VERSION"|"$VERSION "*|"weave $VERSION"|"weave $VERSION "*) ;; *) die 'Executable version does not match requested release.' ;; esac
NEW_VERSION=$VERSION
NEW_HASH=$(sha256 "$STAGE/release/weave")
mkdir -p "$PREFIX/releases"
if [ -e "$PREFIX/releases/$VERSION" ] || [ -L "$PREFIX/releases/$VERSION" ]; then
  [ -f "$RECEIPT" ] && [ "$(release_hash "$VERSION")" = "$NEW_HASH" ] || die 'Version directory already exists without a matching ownership receipt.'
  check_release "$VERSION"
  NEW_HASH=
else
  mv "$STAGE/release" "$PREFIX/releases/$VERSION"
  PUBLISHED_NEW=1
fi
if [ "$OLD_CURRENT" = "$VERSION" ]; then
  say "v$VERSION is already installed and verified; no pointer changed."
  exit 0
fi
switch_version
say "Installed v$VERSION at $BIN_DIR/weave. Previous version: ${OLD_CURRENT:-none}."
say 'Library, configuration and backups are preserved. Ensure the command directory is on PATH.'
say 'The M3 alpha includes standards, templates, pinned reconciliation, and bounded verification with the native LAN dashboard on port 8767. The second-host check remains waived for this alpha and is required before stable promotion.'
