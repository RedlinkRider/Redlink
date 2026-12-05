#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./throttle.sh [--quota PERCENT] [--ram SIZE] [--cpu LIST] [Redlink arguments...]

Examples:
  ./throttle.sh --iwad freedoom2.wad --file FrozenT.wad
  ./throttle.sh --iwad freedoom2.wad --file FrozenT.wad --quota 5% --ram 1G --cpu 0,1

Limits are optional. --ram sets a hard memory limit and disables swap for the run.
--cpu accepts systemd CPU IDs/ranges, such as 0,1 or 0-3.
EOF
}

fail() {
  printf 'throttle.sh: %s\n' "$1" >&2
  exit 2
}

quota=
ram=
cpus=
declare -a redlink_args=()

while (($#)); do
  case "$1" in
    --help|-h)
      usage
      exit 0
      ;;
    --quota|--ram|--cpu)
      option=$1
      (($# >= 2)) || fail "missing value for $option"
      case "$option" in
        --quota) quota=$2 ;;
        --ram) ram=$2 ;;
        --cpu) cpus=$2 ;;
      esac
      shift 2
      ;;
    --quota=*) quota=${1#*=}; shift ;;
    --ram=*) ram=${1#*=}; shift ;;
    --cpu=*) cpus=${1#*=}; shift ;;
    --)
      shift
      redlink_args+=("$@")
      break
      ;;
    *)
      redlink_args+=("$1")
      shift
      ;;
  esac
done

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
redlink="$script_dir/target/release/redlink"

if [[ -z $quota && -z $ram && -z $cpus ]]; then
  exec "$redlink" "${redlink_args[@]}"
fi

systemd_args=(--user --scope)
[[ -z $quota ]] || systemd_args+=(-p "CPUQuota=$quota")
if [[ -n $ram ]]; then
  systemd_args+=(-p "MemoryMax=$ram" -p MemorySwapMax=0)
fi
[[ -z $cpus ]] || systemd_args+=(-p "AllowedCPUs=$cpus")

exec systemd-run "${systemd_args[@]}" -- "$redlink" "${redlink_args[@]}"
