#!/usr/bin/env sh
set -eu

REPO="judexlabs/rostra"
INSTALL_DIR="${ROSTRA_INSTALL_DIR:-${HOME:-}/.local/bin}"
BASE_URL="${ROSTRA_RELEASE_BASE_URL:-https://github.com/${REPO}/releases/download}"
DRY_RUN=0
TMPDIR_WORK=""
STAGED_BIN=""

usage() {
  cat <<'EOF'
Usage: install.sh [--dry-run] [--help]

Install a tagged Rostra CLI release (rostra@<version>) with mandatory SHA-256 verification.

Options:
  --dry-run   Print resolved platform, version, URLs, and destination without downloading.
  -h, --help  Show this help message and exit.

Environment variables:
  ROSTRA_VERSION           Explicit version (optional rostra@ prefix stripped).
  ROSTRA_INSTALL_DIR       Absolute destination directory (default: $HOME/.local/bin).
  ROSTRA_RELEASE_BASE_URL  HTTPS base URL for release downloads.
EOF
}

err() {
  printf '%s\n' "rostra install error: $*" >&2
  exit 1
}

cleanup() {
  if [ -n "$STAGED_BIN" ] && [ -e "$STAGED_BIN" ]; then
    rm -f "$STAGED_BIN"
    STAGED_BIN=""
  fi
  if [ -n "$TMPDIR_WORK" ] && [ -d "$TMPDIR_WORK" ]; then
    rm -rf "$TMPDIR_WORK"
    TMPDIR_WORK=""
  fi
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || err "required command not found: $1"
}

reject_cntrl() {
  label="$1"
  val="$2"
  cleaned="$(printf '%sX' "$val" | tr -d '[:cntrl:]')"
  [ "$cleaned" = "${val}X" ] || err "${label} contains control characters"
}

validate_base_url() {
  url="$1"
  reject_cntrl "ROSTRA_RELEASE_BASE_URL" "$url"
  case "$url" in
    https://*) ;;
    *) err "ROSTRA_RELEASE_BASE_URL must start with https://" ;;
  esac
  case "$url" in
    *".."* | *"?"* | *"#"* | *" "* | *"	"* | *"'"* | *'"'* | *";"* | *"\\"* | *"|"*)
      err "unsafe characters or traversal sequence in ROSTRA_RELEASE_BASE_URL"
      ;;
  esac
  if ! printf '%s\n' "$url" | grep -Eq '^https://[A-Za-z0-9._~:/%-]+$'; then
    err "ROSTRA_RELEASE_BASE_URL contains disallowed characters"
  fi
}

validate_version() {
  ver="$1"
  reject_cntrl "ROSTRA_VERSION" "$ver"
  case "$ver" in
    "" | *".."* | *"/"* | *"\\"*)
      err "invalid release version: ${ver}"
      ;;
  esac
  if ! printf '%s\n' "$ver" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'; then
    err "invalid semver version: ${ver}"
  fi
}

validate_install_dir() {
  dir="$1"
  reject_cntrl "ROSTRA_INSTALL_DIR" "$dir"
  case "$dir" in
    /*) ;;
    *) err "ROSTRA_INSTALL_DIR must be an absolute path: ${dir}" ;;
  esac
  case "$dir" in
    "/") err "refusing to install directly into /" ;;
    *"/.."* | *"../"* | *"\\"* | *"	"*)
      err "unsafe path in ROSTRA_INSTALL_DIR: ${dir}"
      ;;
  esac
}

fetch_to() {
  url="$1"
  dest="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --proto '=https' --tlsv1.2 "$url" -o "$dest"
  elif command -v wget >/dev/null 2>&1; then
    wget --https-only --secure-protocol=TLSv1_2 -qO "$dest" "$url"
  else
    err "either curl or wget is required"
  fi
}

fetch_stdout() {
  url="$1"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --proto '=https' --tlsv1.2 "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget --https-only --secure-protocol=TLSv1_2 -qO- "$url"
  else
    err "either curl or wget is required"
  fi
}

compute_sha256() {
  file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}' | tr 'A-F' 'a-f'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print $1}' | tr 'A-F' 'a-f'
  else
    err "either sha256sum or shasum is required to verify checksums"
  fi
}

detect_target() {
  os_name="${ROSTRA_UNAME_S:-$(uname -s)}"
  arch_name="${ROSTRA_UNAME_M:-$(uname -m)}"

  case "${os_name}:${arch_name}" in
    Darwin:arm64 | Darwin:aarch64)
      printf '%s\n' "aarch64-apple-darwin"
      ;;
    Darwin:x86_64 | Darwin:amd64)
      printf '%s\n' "x86_64-apple-darwin"
      ;;
    Linux:x86_64 | Linux:amd64)
      printf '%s\n' "x86_64-unknown-linux-gnu"
      ;;
    Linux:aarch64 | Linux:arm64)
      printf '%s\n' "aarch64-unknown-linux-gnu"
      ;;
    *)
      err "unsupported platform ${os_name}/${arch_name}; build from source with: cargo install --path crates/rostra-cli"
      ;;
  esac
}

resolve_version() {
  if [ -n "${ROSTRA_VERSION:-}" ]; then
    raw="${ROSTRA_VERSION#rostra@}"
    validate_version "$raw"
    printf '%s\n' "$raw"
    return
  fi

  need_cmd sed
  api_url="https://api.github.com/repos/${REPO}/releases/latest"
  tag_name="$(fetch_stdout "$api_url" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
  [ -n "$tag_name" ] || err "failed to resolve latest release tag from ${api_url}"
  raw="${tag_name#rostra@}"
  validate_version "$raw"
  printf '%s\n' "$raw"
}

verify_archive_entries() {
  archive_file="$1"
  expected_bin="$2"
  verbose_listing="$(tar -tvzf "$archive_file")" || err "failed to list archive entries: ${archive_file}"
  [ -n "$verbose_listing" ] || err "archive is empty: ${archive_file}"
  printf '%s\n' "$verbose_listing" | while IFS= read -r line; do
    [ -n "$line" ] || err "malformed empty entry in archive listing"
    case "$line" in
      -* | d*) ;;
      *) err "disallowed non-regular archive entry type: ${line}" ;;
    esac
    case "$line" in
      *" -> "* | *" link to "*)
        err "disallowed link entry in archive: ${line}"
        ;;
    esac
  done || exit 1

  names_listing="$(tar -tzf "$archive_file")" || err "failed to read archive names: ${archive_file}"
  [ -n "$names_listing" ] || err "archive is empty: ${archive_file}"
  found_bin=0
  verbose_count="$(printf '%s\n' "$verbose_listing" | wc -l | tr -d ' ')"
  names_count="$(printf '%s\n' "$names_listing" | wc -l | tr -d ' ')"
  [ "$verbose_count" = "$names_count" ] || err "archive listing mismatch (possible embedded newline)"

  # Read entry names without subshell so found_bin updates are preserved.
  old_ifs="$IFS"
  IFS='
'
  set -f
  for entry in $names_listing; do
    IFS="$old_ifs"
    case "$entry" in
      /* | .. | ../* | */.. | */../* | *\\* | "")
        set +f
        err "unsafe entry in archive: ${entry}"
        ;;
    esac
    if ! printf '%s\n' "$entry" | grep -Eq '^[A-Za-z0-9._/-]+$'; then
      set +f
      err "disallowed characters in archive entry: ${entry}"
    fi
    if [ "$entry" = "$expected_bin" ]; then
      found_bin=1
    fi
  done
  set +f
  IFS="$old_ifs"
  [ "$found_bin" -eq 1 ] || err "expected binary missing inside archive: ${expected_bin}"
}

parse_args() {
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --dry-run)
        DRY_RUN=1
        shift
        ;;
      -h | --help)
        usage
        exit 0
        ;;
      --)
        shift
        if [ "$#" -gt 0 ]; then
          err "unexpected argument: $1"
        fi
        break
        ;;
      *)
        err "unknown option: $1 (try --help)"
        ;;
    esac
  done
}

main() {
  parse_args "$@"

  validate_base_url "$BASE_URL"
  validate_install_dir "$INSTALL_DIR"
  target="$(detect_target)"

  if [ "$DRY_RUN" -eq 1 ]; then
    if [ -n "${ROSTRA_VERSION:-}" ]; then
      version="${ROSTRA_VERSION#rostra@}"
      validate_version "$version"
      archive_dir="rostra-${version}-${target}"
      archive_name="${archive_dir}.tar.gz"
      release_url="${BASE_URL%/}/rostra@${version}"
      printf 'Dry run:\n'
      printf '  target:      %s\n' "$target"
      printf '  version:     %s\n' "$version"
      printf '  archive:     %s/%s\n' "$release_url" "$archive_name"
      printf '  checksums:   %s/SHA256SUMS.txt\n' "$release_url"
      printf '  destination: %s/rostra\n' "$INSTALL_DIR"
    else
      printf 'Dry run:\n'
      printf '  target:      %s\n' "$target"
      printf '  version:     <latest rostra@* from https://api.github.com/repos/%s/releases/latest>\n' "$REPO"
      printf '  base_url:    %s\n' "${BASE_URL%/}"
      printf '  checksums:   SHA256SUMS.txt (mandatory SHA-256 verification)\n'
      printf '  destination: %s/rostra\n' "$INSTALL_DIR"
    fi
    exit 0
  fi

  need_cmd tar
  need_cmd mktemp
  need_cmd awk
  need_cmd tr
  need_cmd grep
  need_cmd head
  need_cmd wc

  if ! command -v sha256sum >/dev/null 2>&1 && ! command -v shasum >/dev/null 2>&1; then
    err "either sha256sum or shasum is required to verify checksums"
  fi

  version="$(resolve_version)"
  archive_dir="rostra-${version}-${target}"
  archive_name="${archive_dir}.tar.gz"
  release_url="${BASE_URL%/}/rostra@${version}"

  trap cleanup EXIT
  trap 'cleanup; exit 130' INT
  trap 'cleanup; exit 143' TERM
  TMPDIR_WORK="$(mktemp -d)"

  archive_path="${TMPDIR_WORK}/${archive_name}"
  sums_path="${TMPDIR_WORK}/SHA256SUMS.txt"

  printf 'Downloading %s (%s)...\n' "$archive_name" "$version"
  fetch_to "${release_url}/${archive_name}" "$archive_path"
  fetch_to "${release_url}/SHA256SUMS.txt" "$sums_path"

  expected="$(awk -v name="$archive_name" '$2 == name || $2 == "*" name { print $1; exit }' "$sums_path" | tr 'A-F' 'a-f')"
  [ -n "$expected" ] || err "checksum entry not found for ${archive_name} in SHA256SUMS.txt"
  if ! printf '%s\n' "$expected" | grep -Eq '^[0-9a-f]{64}$'; then
    err "malformed SHA-256 checksum for ${archive_name} in SHA256SUMS.txt"
  fi

  actual="$(compute_sha256 "$archive_path")"
  [ "$actual" = "$expected" ] || err "SHA-256 mismatch for ${archive_name} (expected ${expected}, got ${actual})"

  bin_member="${archive_dir}/rostra"
  verify_archive_entries "$archive_path" "$bin_member"
  tar -xzf "$archive_path" -C "$TMPDIR_WORK" -- "$bin_member"

  extracted_dir="${TMPDIR_WORK}/${archive_dir}"
  extracted_bin="${TMPDIR_WORK}/${bin_member}"
  [ -d "$extracted_dir" ] && [ ! -L "$extracted_dir" ] || err "unsafe archive directory: ${archive_dir}"
  [ -f "$extracted_bin" ] && [ ! -L "$extracted_bin" ] || err "expected regular binary missing inside archive: ${bin_member}"

  dest_bin="${INSTALL_DIR}/rostra"
  [ ! -d "$dest_bin" ] || err "destination path is a directory: ${dest_bin}"

  mkdir -p "$INSTALL_DIR"
  STAGED_BIN="$(mktemp "${INSTALL_DIR}/.rostra.tmp.XXXXXX")"
  cat "$extracted_bin" > "$STAGED_BIN"
  chmod +x "$STAGED_BIN"
  mv -f "$STAGED_BIN" "$dest_bin"
  STAGED_BIN=""

  installed_ver="$("$dest_bin" --version)"
  printf 'Installed %s to %s\n' "$installed_ver" "$dest_bin"

  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
      printf 'Add %s to your PATH:\n  export PATH="%s:$PATH"\n' "$INSTALL_DIR" "$INSTALL_DIR"
      ;;
  esac
}

main "$@"
