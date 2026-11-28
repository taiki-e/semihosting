#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
set -CeEuo pipefail
IFS=$'\n\t'

# Spike executes the ELF; OpenOCD handles semihosting over its virtual JTAG port.
# Use an isolated network when running locally: this Spike listens on all interfaces.
tmp=$(mktemp -d)
spike_pid=''
cleanup() {
  if [[ -n "${spike_pid}" ]]; then
    kill -KILL "${spike_pid}" 2>/dev/null || true
    wait "${spike_pid}" 2>/dev/null || true
  fi
  rm -f -- "${tmp}/spike.log" "${tmp}/openocd.log"
  rmdir -- "${tmp}"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

: >"${tmp}/spike.log"
spike -H --isa=rv32imac --rbb-port=0 -m0x80000000:0x20000 "${1:?expected guest ELF}" >>"${tmp}/spike.log" 2>&1 &
spike_pid=$!
# Read Spike's announced ephemeral port. Connecting to probe readiness would
# consume the debugger's connection.
port=''
for ((i = 0; i < 100; i++)); do
  port=$(sed -nE 's/^Listening for remote bitbang connection on port ([0-9]+)\.$/\1/p' "${tmp}/spike.log")
  [[ -z "${port}" ]] || break
  kill -0 "${spike_pid}" 2>/dev/null || break
  sleep 0.1
done
if [[ -z "${port}" ]]; then
  cat "${tmp}/spike.log" >&2
  echo 'Spike did not announce a remote bitbang port' >&2
  exit 1
fi

# With no GDB client attached OpenOCD exits with the guest's status.
timeout -k 2s 30s openocd \
  -c 'adapter driver remote_bitbang; transport select jtag' \
  -c "remote_bitbang host 127.0.0.1; remote_bitbang port ${port}" \
  -c 'jtag newtap riscv cpu -irlen 5 -expected-id 0xdeadbeef' \
  -c 'target create riscv.cpu riscv -chain-position riscv.cpu' \
  -c 'gdb_port disabled; tcl_port disabled; telnet_port disabled' \
  -c 'init; halt; arm semihosting enable' \
  -c "arm semihosting_cmdline {p 'a b'}" \
  -c 'resume 0x80000000' 2>&1 | tee "${tmp}/openocd.log"
grep -Fxq SEMIHOSTING_HOSTS_OK "${tmp}/openocd.log"
