#!/usr/bin/env bash
set -euo pipefail

REPO="${SYSLENS_REPO:-kalchan12/syslens}"
INSTALL_DIR="${BINDIR:-$HOME/.local/bin}"
MAN_DIR="${MANDIR:-$HOME/.local/share/man/man1}"
MODE="tarball"
VERSION="${SYSLENS_VERSION:-latest}"

info() { printf "\033[1;34m→\033[0m %s\n" "$*"; }
ok()   { printf "\033[1;32m✓\033[0m %s\n" "$*"; }
err()  { printf "\033[1;31m✗\033[0m %s\n" "$*" >&2; exit 1; }

has_cmd() { command -v "$1" >/dev/null 2>&1; }

usage() {
  cat <<'EOF'
syslens prebuilt installer

Usage:
  install.sh [OPTIONS]

Options:
  --deb               Download and install the .deb package (uses sudo/root dpkg)
  --version <tag>     Install a specific release tag (e.g. v1.0.0; default: latest)
  --uninstall         Remove installed syslens binary/package and man page
  -h, --help          Show this help message

Environment:
  BINDIR              Override binary install directory (default: ~/.local/bin)
  MANDIR              Override man page directory (default: ~/.local/share/man/man1)
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --deb) MODE="deb"; shift ;;
    --uninstall) MODE="uninstall"; shift ;;
    --version)
      [[ $# -ge 2 ]] || err "--version requires an argument"
      VERSION="$2"
      shift 2
      ;;
    -h|--help) usage; exit 0 ;;
    *) err "Unknown option: $1" ;;
  esac
done

uninstall_syslens() {
  local removed=false
  for bin_path in "$INSTALL_DIR/syslens" "/usr/local/bin/syslens"; do
    if [[ -f "$bin_path" ]]; then
      rm -f "$bin_path" 2>/dev/null || sudo rm -f "$bin_path"
      ok "Removed $bin_path"
      removed=true
    fi
  done
  if [[ -f "$MAN_DIR/syslens.1" ]]; then
    rm -f "$MAN_DIR/syslens.1"
    ok "Removed $MAN_DIR/syslens.1"
    removed=true
  fi
  if has_cmd dpkg && dpkg -s syslens >/dev/null 2>&1; then
    if [[ $EUID -eq 0 ]]; then
      dpkg -r syslens
    elif has_cmd sudo; then
      sudo dpkg -r syslens
    else
      err "Root privileges required to remove syslens .deb package"
    fi
    ok "Removed syslens Debian package"
    removed=true
  fi
  if ! $removed; then
    info "No syslens installation found"
  fi
}

if [[ "$MODE" == "uninstall" ]]; then
  uninstall_syslens
  exit 0
fi

has_cmd curl || err "curl is required to download release artifacts"
has_cmd sha256sum || err "sha256sum is required to verify release checksums"

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) MUSL_TARGET="x86_64-unknown-linux-musl"; DEB_ARCH="amd64" ;;
  *) err "Unsupported architecture for prebuilt binaries: $ARCH (build from source with 'make install')" ;;
esac

if [[ "$VERSION" == "latest" ]]; then
  info "Resolving latest release from github.com/${REPO}..."
  TAG="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" | grep -m1 '"tag_name"' | sed -E 's/.*"([^"]+)".*/\1/')"
  [[ -n "$TAG" ]] || err "Failed to determine latest release tag"
else
  TAG="$VERSION"
fi

VER_NUM="${TAG#v}"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

info "Downloading checksums for ${TAG}..."
curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "$TMPDIR/SHA256SUMS.txt"

if [[ "$MODE" == "deb" ]]; then
  ARTIFACT="syslens_${VER_NUM}_${DEB_ARCH}.deb"
  info "Downloading ${ARTIFACT}..."
  curl -fsSL "${BASE_URL}/${ARTIFACT}" -o "$TMPDIR/${ARTIFACT}"
  (cd "$TMPDIR" && grep " ${ARTIFACT}\$" SHA256SUMS.txt | sha256sum -c -)
  if [[ $EUID -eq 0 ]]; then
    dpkg -i "$TMPDIR/${ARTIFACT}"
  elif has_cmd sudo; then
    sudo dpkg -i "$TMPDIR/${ARTIFACT}"
  else
    err "Root privileges required to install .deb package"
  fi
  ok "Installed syslens ${TAG} via .deb package"
  exit 0
fi

ARTIFACT="syslens-v${VER_NUM}-${MUSL_TARGET}.tar.gz"
info "Downloading ${ARTIFACT}..."
curl -fsSL "${BASE_URL}/${ARTIFACT}" -o "$TMPDIR/${ARTIFACT}"
(cd "$TMPDIR" && grep " ${ARTIFACT}\$" SHA256SUMS.txt | sha256sum -c -)

tar -C "$TMPDIR" -xzf "$TMPDIR/${ARTIFACT}"
mkdir -p "$INSTALL_DIR"
install -m 755 "$TMPDIR/syslens" "$INSTALL_DIR/syslens"
if [[ -f "$TMPDIR/syslens.1" ]]; then
  mkdir -p "$MAN_DIR"
  install -m 644 "$TMPDIR/syslens.1" "$MAN_DIR/syslens.1"
fi

ok "Installed syslens ${TAG} to ${INSTALL_DIR}/syslens"
if ! echo ":$PATH:" | grep -q ":${INSTALL_DIR}:"; then
  info "Add ${INSTALL_DIR} to your PATH: export PATH=\"${INSTALL_DIR}:\$PATH\""
fi
