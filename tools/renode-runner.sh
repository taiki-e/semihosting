#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
set -CeEuo pipefail
IFS=$'\n\t'

elf=$(realpath -- "${1:?usage: renode-runner.sh ELF}")
work_dir=$(mktemp -d)
trap 'rm -f -- "${work_dir}/guest.elf" "${work_dir}/run.resc" "${work_dir}/log" "${work_dir}/uart.log"; rmdir -- "${work_dir}"' EXIT
ln -s -- "${elf}" "${work_dir}/guest.elf"
cp -- "$(dirname -- "$0")"/../tests/semihosting-hosts/renode.resc "${work_dir}/run.resc"
cd -- "${work_dir}"

# Renode can exit successfully even if the guest failed or never called SYS_EXIT_EXTENDED.
timeout --kill-after=5s 60s renode --disable-gui --plain --console run.resc </dev/null 2>&1 | tee log
grep -Fxq SEMIHOSTING_HOSTS_OK uart.log
grep -Ex '\[[0-9:.]+\] \[INFO\] cpu\.semihosting: Program exited with reason ADP_Stopped_ApplicationExit\(0x20026\) and return code 0' log >/dev/null
