#!/usr/bin/env bash
# install-script-app.sh: install the collection apps no package manager has.
# Moved from tetron-wm's install-tetron-wm-suite.sh; `tetron-appstore
# collection install` runs it (embedded) for the script and release lines of
# the suite list.
#
#   install-script-app.sh NAME...                      fresh uv catt casttui opencode croft pyradio
#                                                      llm yt-dlp freebuff nerd-font helpers
#                                                      tetron-aimode tetron-browser
#   install-script-app.sh release CHECK REPO AMD64 ARM64   a GitHub release asset, sha256 checked
#
# Exits 1 when any app did not install; each failure is named on stderr.
set -uo pipefail

G=""; Y=""; N=""
[ -t 1 ] && { G=$'\e[32m'; Y=$'\e[33m'; N=$'\e[0m'; }
log()  { printf '%s==>%s %s\n'  "$G" "$N" "$*"; }
warn() { printf '%sWARN:%s %s\n' "$Y" "$N" "$*" >&2; }
have() { command -v "$1" >/dev/null 2>&1; }
have_tool() { have "$1" || [ -x "$HOME/.local/bin/$1" ] || [ -x "/usr/sbin/$1" ] || [ -x "/sbin/$1" ]; }
fetch() {
  if have curl; then curl -fsSL "$1"
  elif have wget; then wget -qO- "$1"
  else warn "need curl or wget to download"; return 1
  fi
}
IS_LINUX=0; [ "$(uname -s)" = Linux ] && IS_LINUX=1
if [ "$(id -u)" -eq 0 ]; then SUDO=""; elif have sudo; then SUDO="sudo"; else SUDO=""; fi
deb_host() { [ "$IS_LINUX" = 1 ] && have dpkg && have apt-get; }
FAILED=""
fail() { warn "$1"; FAILED="$FAILED $2"; }

# fresh is in no Linux distro repository; its official installer picks the
# right method itself (.deb, .rpm, AUR, ...). Homebrew elsewhere.
FRESH_INSTALLER="https://raw.githubusercontent.com/sinelaw/fresh/refs/heads/master/scripts/install.sh"
install_fresh() {
  if [ "$IS_LINUX" = 0 ]; then
    brew install fresh-editor || fail "fresh did not install" fresh; return
  fi
  log "installing fresh with its official installer ($FRESH_INSTALLER)"
  local tmp; tmp="$(mktemp)"
  if fetch "$FRESH_INSTALLER" > "$tmp"; then
    sh "$tmp" || fail "the fresh installer failed; see https://github.com/sinelaw/fresh#installation" fresh
  else
    fail "could not download the fresh installer; see https://github.com/sinelaw/fresh#installation" fresh
  fi
  rm -f "$tmp"
}

# uv: its official installer puts it in ~/.local/bin (apt has no uv).
UV_INSTALLER="https://astral.sh/uv/install.sh"
uv_bin() { if have uv; then echo uv; elif [ -x "$HOME/.local/bin/uv" ]; then echo "$HOME/.local/bin/uv"; fi; }
install_uv() {
  [ -n "$(uv_bin)" ] && return 0
  log "installing uv with its official installer ($UV_INSTALLER)"
  local tmp; tmp="$(mktemp)"
  if fetch "$UV_INSTALLER" > "$tmp"; then
    sh "$tmp" || fail "the uv installer failed; see https://docs.astral.sh/uv/" uv
  else
    fail "could not download the uv installer; see https://docs.astral.sh/uv/" uv
  fi
  rm -f "$tmp"
}

# The uv tools: catt and casttui (casting), pyradio, llm (with its Ollama
# plugin) and yt-dlp (with deno, the JS runtime it needs for YouTube). uv
# comes first when missing. The casttui archive, not git+https: that needs
# git, which a minimal host lacks.
CASTTUI_SRC="https://github.com/tetronos/casttui/archive/refs/heads/main.tar.gz"
PYRADIO_SRC="git+https://github.com/coderholic/pyradio"
install_uv_app() {
  install_uv
  local uv; uv="$(uv_bin)"
  [ -n "$uv" ] || { fail "uv is missing; $1 not installed" "$1"; return; }
  local -a args
  case "$1" in
    catt) args=(catt) ;;
    casttui) args=("$CASTTUI_SRC") ;;
    pyradio) args=("$PYRADIO_SRC" --with rich --with requests --with dnspython --with psutil --with netifaces-plus --with python-dateutil --with charset-normalizer) ;;
    llm) args=(llm --with llm-ollama) ;;
    yt-dlp) args=("yt-dlp[default,deno]") ;;
  esac
  log "installing $1: $uv tool install ${args[*]}"
  "$uv" tool install "${args[@]}" || fail "$1 did not install" "$1"
}

# opencode: the agent of the Assistant. Its GitHub "latest" release tarball
# for this CPU (baseline without AVX2, musl on musl systems), checked against
# the sha256 digest GitHub records, into ~/.local/bin. Homebrew on macOS.
OPENCODE_API="https://api.github.com/repos/anomalyco/opencode/releases/latest"
opencode_asset() {
  local a
  case "$(uname -m)" in
    x86_64|amd64) a=x64; grep avx2 /proc/cpuinfo >/dev/null 2>&1 || a=x64-baseline ;;
    aarch64|arm64) a=arm64 ;;
    *) return 1 ;;
  esac
  grep -i musl <<<"$(ldd --version 2>&1)" >/dev/null && a="$a-musl"
  echo "opencode-linux-$a.tar.gz"
}
install_opencode() {
  if [ "$IS_LINUX" = 0 ]; then
    brew install opencode || fail "opencode did not install; see https://opencode.ai" opencode; return
  fi
  have python3 || { fail "python3 is missing; opencode not installed" opencode; return; }
  local f rel tag url sum tmp
  f="$(opencode_asset)" || { fail "no opencode build for $(uname -m); see https://opencode.ai" opencode; return; }
  rel="$(fetch "$OPENCODE_API" | python3 -c 'import json,sys; r=json.load(sys.stdin); a=[x for x in r["assets"] if x["name"]==sys.argv[1]][0]; print(r["tag_name"], a["browser_download_url"], a["digest"].split(":")[1])' "$f" 2>/dev/null)" || rel=""
  read -r tag url sum <<<"$rel"
  [ -n "${sum:-}" ] || { fail "could not read the opencode release from GitHub; see https://opencode.ai" opencode; return; }
  tmp="$(mktemp -d)"
  log "installing opencode $tag ($f, checked against GitHub's sha256 digest) into ~/.local/bin"
  if fetch "$url" > "$tmp/$f" && sha256sum -c - <<<"$sum  $tmp/$f" >/dev/null && tar xzf "$tmp/$f" -C "$tmp" opencode; then
    mkdir -p "$HOME/.local/bin" && install -m 755 "$tmp/opencode" "$HOME/.local/bin/opencode"
  else
    fail "opencode did not install (download or checksum failed); see https://opencode.ai" opencode
  fi
  rm -rf "$tmp"
}

# croft: its musl build, checked against the release's SHA256SUMS (it updates itself). Linux only.
CROFT_URL="https://github.com/vitali87/croft/releases/latest/download"
install_croft() {
  [ "$IS_LINUX" = 1 ] || { fail "croft: Linux builds only here; see https://github.com/vitali87/croft" croft; return; }
  local f tmp; f="croft-$(uname -m)-unknown-linux-musl"; tmp="$(mktemp -d)"
  log "installing croft ($f, checked against the release's SHA256SUMS) into ~/.local/bin"
  if fetch "$CROFT_URL/$f.tar.gz" > "$tmp/$f.tar.gz" && fetch "$CROFT_URL/SHA256SUMS" > "$tmp/SHA256SUMS" \
    && grep " $f.tar.gz\$" "$tmp/SHA256SUMS" | (cd "$tmp" && sha256sum -c - >/dev/null) \
    && tar xzf "$tmp/$f.tar.gz" -C "$tmp"; then
    mkdir -p "$HOME/.local/bin" && install -m 755 "$tmp/$f/croft" "$HOME/.local/bin/croft"
  else
    fail "croft did not install (download or checksum failed); see https://github.com/vitali87/croft" croft
  fi
  rm -rf "$tmp"
}

# freebuff: the native binary its npm launcher would fetch, checked against
# the sha256 the npm package lists (binaryChecksums), so no node is needed.
# It and tree-sitter.wasm go to ~/.local/share/freebuff; ~/.local/bin links there.
FREEBUFF_NPM="https://registry.npmjs.org/freebuff/latest"
FREEBUFF_DL="https://codebuff.com/api/releases/download"
FREEBUFF_DIR="$HOME/.local/share/freebuff"
freebuff_target() {
  case "$(uname -m)" in
    x86_64|amd64) grep avx2 /proc/cpuinfo >/dev/null 2>&1 && echo linux-x64 || echo linux-x64-baseline ;;
    aarch64|arm64) echo linux-arm64 ;;
    *) return 1 ;;
  esac
}
install_freebuff() {
  [ "$IS_LINUX" = 1 ] || { fail "freebuff: Linux only here; npm install -g freebuff elsewhere" freebuff; return; }
  have python3 || { fail "python3 is missing; freebuff not installed" freebuff; return; }
  local t rel ver sum tmp
  t="$(freebuff_target)" || { fail "no freebuff build for $(uname -m)" freebuff; return; }
  rel="$(fetch "$FREEBUFF_NPM" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["version"], d["binaryChecksums"][sys.argv[1]])' "$t" 2>/dev/null)" || rel=""
  read -r ver sum <<<"$rel"
  case "${ver:-}" in ""|*[!0-9A-Za-z.+-]*) fail "could not read the freebuff release from npm; see https://github.com/CodebuffAI/codebuff" freebuff; return ;; esac
  tmp="$(mktemp -d)"
  log "installing freebuff $ver ($t, checked against the sha256 its npm package lists) into $FREEBUFF_DIR"
  if fetch "$FREEBUFF_DL/$ver/freebuff-$t.tar.gz" > "$tmp/fb.tar.gz" && sha256sum -c - <<<"$sum  $tmp/fb.tar.gz" >/dev/null \
    && tar xzf "$tmp/fb.tar.gz" -C "$tmp" freebuff; then
    mkdir -p "$FREEBUFF_DIR" "$HOME/.local/bin"
    tar xzf "$tmp/fb.tar.gz" -C "$tmp" tree-sitter.wasm 2>/dev/null && install -m 644 "$tmp/tree-sitter.wasm" "$FREEBUFF_DIR/"
    install -m 755 "$tmp/freebuff" "$FREEBUFF_DIR/freebuff" && echo "$ver" > "$FREEBUFF_DIR/version" \
      && ln -sfn "$FREEBUFF_DIR/freebuff" "$HOME/.local/bin/freebuff"
  else
    fail "freebuff did not install (download or checksum failed); see https://github.com/CodebuffAI/codebuff" freebuff
  fi
  rm -rf "$tmp"
}

# The symbols-only Nerd Font: the glyphs tetron-wm draws for icon_style = "nerd".
install_nerd_font() {
  if [ "$IS_LINUX" = 0 ]; then
    brew install --cask font-symbols-only-nerd-font || fail "the Nerd Font did not install" nerd-font; return
  fi
  have unzip || { fail "unzip is missing; Symbols Nerd Font not installed" nerd-font; return; }
  local fdir="$HOME/.local/share/fonts" tmp
  tmp="$(mktemp -d)"
  log "installing Symbols Nerd Font into $fdir"
  if fetch "https://github.com/ryanoasis/nerd-fonts/releases/latest/download/NerdFontsSymbolsOnly.zip" > "$tmp/nf.zip" \
    && mkdir -p "$fdir" && unzip -o -q "$tmp/nf.zip" '*.ttf' -d "$fdir"; then
    have fc-cache && fc-cache -f "$fdir" >/dev/null 2>&1
  else
    fail "the Nerd Font download failed (icon_style = nerd needs one)" nerd-font
  fi
  rm -rf "$tmp"
}

# Small single-file stdlib Python 3 apps into ~/.local/bin: the bookmarks start
# page ("helpers", which the tetron-wm deb already ships) and AI Mode.
own_app_url() {
  case "$1" in
    tetron-aimode) echo "https://raw.githubusercontent.com/tetronos/tetron-aimode/main/tetron-aimode" ;;
    *) echo "https://raw.githubusercontent.com/tetronos/tetron-wm/main/scripts/$1" ;;
  esac
}
install_own_app() {
  have python3 || { fail "python3 is missing; $1 not installed" "$1"; return; }
  have_tool "$1" && return 0
  local d="$HOME/.local/bin"; mkdir -p "$d"
  log "installing $1 into $d"
  if fetch "$(own_app_url "$1")" > "$d/$1.tmp" && [ -s "$d/$1.tmp" ]; then
    chmod +x "$d/$1.tmp" && mv "$d/$1.tmp" "$d/$1"
  else
    rm -f "$d/$1.tmp"; fail "could not download $1 from $(own_app_url "$1")" "$1"
  fi
  [ "$1" = tetron-aimode ] && [ -x "$d/tetron-aimode" ] && [ -z "${GEMINI_API_KEY:-}" ] && [ ! -s "$HOME/.config/aimode/key" ] &&
    log "AI Mode needs a free Gemini API key: https://aistudio.google.com/apikey, its first run asks for it (tetron-aimode --key replaces it)"
  return 0
}

# tetron-browser: where apt has no candidate, its release: the .deb on Debian
# and Ubuntu, the zip under ~/.local elsewhere, each checked against its
# .sha256. amd64 only, like the release.
TB_RELEASES="${TETRON_BROWSER_RELEASES_URL:-https://github.com/tetronos/tetron-browser/releases}"
install_tetron_browser() {
  [ "$IS_LINUX" = 1 ] && [ "$(uname -m)" = x86_64 ] || { fail "tetron-browser: Linux amd64 only" tetron-browser; return; }
  local tag a tmp want got dest
  tag="${TETRON_BROWSER_TAG:-}"
  [ -n "$tag" ] || tag="$(curl -fsSI "https://github.com/tetronos/tetron-browser/releases/latest" 2>/dev/null \
    | tr -d '\r' | awk 'tolower($1)=="location:"{print $2}' | tail -1 | sed 's|.*/releases/tag/||')"
  [ -n "$tag" ] || { fail "tetron-browser: could not find its latest release" tetron-browser; return; }
  if deb_host; then
    a="$(fetch "$TB_RELEASES/expanded_assets/$tag" 2>/dev/null | grep -o 'tetron-browser_[^"/<> ]*_amd64\.deb' | head -1 || true)"
  else
    a=tetron-browser.linux-amd64.zip
  fi
  [ -n "$a" ] || { fail "tetron-browser: release $tag has no .deb" tetron-browser; return; }
  tmp="$(mktemp -d)"
  log "tetron-browser: downloading $a ($tag)"
  if ! fetch "$TB_RELEASES/download/$tag/$a" > "$tmp/$a" || ! fetch "$TB_RELEASES/download/$tag/$a.sha256" > "$tmp/$a.sha256"; then
    fail "tetron-browser: download failed" tetron-browser; rm -rf "$tmp"; return
  fi
  want="$(cut -d' ' -f1 < "$tmp/$a.sha256")"; got="$(sha256sum "$tmp/$a" | cut -d' ' -f1)"
  if [ -z "$want" ] || [ "$want" != "$got" ]; then
    fail "tetron-browser: checksum mismatch for $a; not installed" tetron-browser; rm -rf "$tmp"; return
  fi
  if deb_host; then
    $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y "$tmp/$a" || fail "tetron-browser: apt could not install $a" tetron-browser
  else
    dest="$HOME/.local/share/tetron-browser"
    rm -rf "$dest.new"; mkdir -p "$dest.new" "$HOME/.local/bin"
    if python3 -I -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' "$tmp/$a" "$dest.new" 2>/dev/null \
      && chmod +x "$dest.new"/*/tetron-browser 2>/dev/null; then
      rm -rf "$dest"; mv "$dest.new" "$dest"
      ln -sf "$(ls -d "$dest"/*/tetron-browser | head -1)" "$HOME/.local/bin/tetron-browser"
      log "tetron-browser: installed to $dest (run: tetron-browser)"
    else
      rm -rf "$dest.new"; fail "tetron-browser: could not unpack $a (needs python3)" tetron-browser
    fi
  fi
  rm -rf "$tmp"
}

# A GitHub release asset: a .deb with apt (Debian and Ubuntu only), a
# .tar.gz or .tar.xz whose CHECK command goes to ~/.local/bin, or a bare
# executable installed there as CHECK; checked against the SHA256 digest
# GitHub lists for it.
GH_API="${TETRON_GH_API:-https://api.github.com}"
asset_digest() {  # REPO GLOB: "name url sha256" of the latest release's asset matching GLOB
  local re; re="$(printf '%s' "$2" | sed 's/[.]/\\./g; s/[*]/[^"]*/g')"
  fetch "$GH_API/repos/$1/releases/latest" 2>/dev/null | tr ',' '\n' | awk -v re="^$re\$" '
    /"name":/ { n = $0; sub(/.*"name": *"/, "", n); sub(/".*/, "", n); keep = (n ~ re) }
    keep && /"digest":/ { d = $0; sub(/.*"sha256:/, "", d); sub(/".*/, "", d) }
    keep && /"browser_download_url":/ { u = $0; sub(/.*"browser_download_url": *"/, "", u); sub(/".*/, "", u); print n, u, d; exit }'
}
# tar unpacks .xz with the xz program, which a minimal system lacks.
need_xz() {
  have xz && return 0
  log "installing xz, which unpacks this download"
  if have apt-get; then $SUDO apt-get update -qq; $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y xz-utils
  elif have dnf; then $SUDO dnf install -y xz
  elif have pacman; then $SUDO pacman -S --needed --noconfirm xz
  fi </dev/null
  have xz
}
install_from_release() {  # CHECK REPO AMD64 ARM64
  local check="$1" repo="$2" glob name url want tmp got bin
  [ "$IS_LINUX" = 1 ] || { fail "$check: release builds are for Linux" "$check"; return; }
  case "$(uname -m)" in x86_64|amd64) glob="$3" ;; aarch64|arm64) glob="$4" ;; *) glob="" ;; esac
  [ -n "$glob" ] || { fail "$check: no release build for $(uname -m)" "$check"; return; }
  read -r name url want <<<"$(asset_digest "$repo" "$glob")"
  [ -n "${url:-}" ] || { fail "$check: no release asset $glob in $repo" "$check"; return; }
  [ -n "${want:-}" ] || { fail "$check: GitHub lists no checksum for $name; not installed" "$check"; return; }
  case "$name" in *.deb) deb_host || { fail "$check: $name needs apt" "$check"; return; } ;; esac
  tmp="$(mktemp -d)"
  log "$check: from its release ($repo, $name)"
  if ! fetch "$url" > "$tmp/$name"; then fail "$check: download failed" "$check"; rm -rf "$tmp"; return; fi
  got="$(sha256sum "$tmp/$name" | cut -d' ' -f1)"
  if [ "$got" != "$want" ]; then fail "$check: checksum mismatch for $name; not installed" "$check"; rm -rf "$tmp"; return; fi
  case "$name" in
    *.deb) $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y "$tmp/$name" || fail "$check: apt could not install $name" "$check" ;;
    *.tar.gz|*.tar.xz)
      case "$name" in *.xz) need_xz || warn "$check: xz is missing and could not be installed" ;; esac
      mkdir -p "$tmp/x" "$HOME/.local/bin"
      bin=""
      tar -xf "$tmp/$name" -C "$tmp/x" && bin="$(find "$tmp/x" -type f -name "$check" | head -1)"
      if [ -n "$bin" ]; then install -m 755 "$bin" "$HOME/.local/bin/$check"; else fail "$check: no $check in $name" "$check"; fi ;;
    *.zip|*.rpm|*.apk|*.AppImage|*.whl|*.dmg|*.exe|*.gz|*.xz|*.bz2|*.zst) fail "$check: unknown asset type $name" "$check" ;;
    *)  # a bare executable, such as foo-x86_64-unknown-linux-musl
      mkdir -p "$HOME/.local/bin" && install -m 755 "$tmp/$name" "$HOME/.local/bin/$check" ;;
  esac
  rm -rf "$tmp"
}

[ $# -gt 0 ] || { sed -n '2,13p' "$0" 2>/dev/null | sed 's/^# \{0,1\}//'; exit 2; }
if [ "$1" = release ]; then
  [ $# -eq 5 ] || { warn "usage: release CHECK REPO AMD64 ARM64"; exit 2; }
  install_from_release "$2" "$3" "$4" "$5"
else
  for a in "$@"; do
    case "$a" in
      fresh) install_fresh ;;
      uv) install_uv ;;
      catt|casttui|pyradio|llm|yt-dlp) install_uv_app "$a" ;;
      opencode) install_opencode ;;
      croft) install_croft ;;
      freebuff) install_freebuff ;;
      nerd-font) install_nerd_font ;;
      helpers) install_own_app tetron-wm-startpage ;;
      tetron-aimode) install_own_app tetron-aimode ;;
      tetron-browser) install_tetron_browser ;;
      *) fail "unknown script app: $a" "$a" ;;
    esac
  done
fi
[ -z "$FAILED" ] || { warn "not installed:$FAILED"; exit 1; }
