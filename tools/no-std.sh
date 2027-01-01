#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
set -CeEuo pipefail
IFS=$'\n\t'
trap -- 's=$?; printf >&2 "%s\n" "${0##*/}:${LINENO}: \`${BASH_COMMAND}\` exit with ${s}"; exit ${s}' ERR
trap -- 'printf >&2 "%s\n" "${0##*/}: trapped SIGINT"; exit 1' SIGINT
CDPATH='' cd -P -- "$(dirname -- "$0")"/..

# USAGE:
#    ./tools/no-std.sh [+toolchain] [target]...
#    QEMU_SYSTEM_BIN_DIR=/path/to/qemu-system-bin-dir ./tools/no-std.sh [+toolchain] [target]...
#    LOONGARCH_QEMU_BIN_DIR=/path/to/qemu-bin-dir ./tools/no-std.sh [+toolchain] [target]...
#    TEST_RUNNER=qemu-user ./tools/no-std.sh [+toolchain] [target]...
#    TEST_RUNNER=qemu-user QEMU_USER_BIN_DIR=/path/to/qemu-user-bin-dir ./tools/no-std.sh [+toolchain] [target]...
#    TEST_RUNNER=qemu-user LOONGARCH_QEMU_BIN_DIR=/path/to/qemu-bin-dir ./tools/no-std.sh [+toolchain] [target]...

# rustc -Z unstable-options --print all-target-specs-json | jq -r '. | to_entries[] | if .value.os then empty else .key end'
default_targets=(
  # aarch64
  aarch64-unknown-none
  aarch64-unknown-none-softfloat
  aarch64_be-unknown-none # custom target
  aarch64_be-unknown-none-softfloat

  # arm
  # v4T
  armv4t-none-eabi
  thumbv4t-none-eabi
  # v5TE
  armv5te-none-eabi
  thumbv5te-none-eabi
  # v6
  armv6-none-eabi
  armv6-none-eabihf
  thumbv6-none-eabi
  # v7-A
  armv7a-none-eabi
  armv7a-none-eabihf
  thumbv7a-none-eabi
  thumbv7a-none-eabihf
  # v7-R
  armv7r-none-eabi
  armv7r-none-eabihf
  armebv7r-none-eabi
  armebv7r-none-eabihf
  thumbv7r-none-eabi
  thumbv7r-none-eabihf
  # v8-R
  armv8r-none-eabihf
  armebv8r-none-eabihf # custom target
  thumbv8r-none-eabihf
  # v6-M
  thumbv6m-none-eabi
  # v7-M
  thumbv7m-none-eabi
  thumbv7em-none-eabi
  thumbv7em-none-eabihf
  # v8-M
  thumbv8m.base-none-eabi
  thumbv8m.main-none-eabi
  thumbv8m.main-none-eabihf

  # riscv32
  riscv32i-unknown-none-elf
  riscv32im-unknown-none-elf
  riscv32imc-unknown-none-elf
  riscv32ima-unknown-none-elf
  riscv32imac-unknown-none-elf
  riscv32imafc-unknown-none-elf
  riscv32gc-unknown-none-elf # custom target
  riscv32e-unknown-none-elf
  riscv32em-unknown-none-elf
  riscv32emc-unknown-none-elf
  # riscv64
  riscv64im-unknown-none-elf
  riscv64imac-unknown-none-elf
  riscv64gc-unknown-none-elf

  # loongarch32
  loongarch32-unknown-none
  loongarch32-unknown-none-softfloat
  # loongarch64
  loongarch64-unknown-none
  loongarch64-unknown-none-softfloat

  # mips32r2
  mips-unknown-none # custom target
  mips-mti-none-elf
  mipsel-unknown-none
  mipsel-mti-none-elf
  # mips32r6
  mipsisa32r6-unknown-none   # custom target
  mipsisa32r6el-unknown-none # custom target
  # mips64r2
  mips64-unknown-none   # custom target
  mips64el-unknown-none # custom target
  # mips64r6
  mipsisa64r6-unknown-none   # custom target
  mipsisa64r6el-unknown-none # custom target

  # hexagon
  hexagon-unknown-none-elf
)

x() {
  (
    set -x
    "$@"
  )
}
x_cargo() {
  if [[ -n "${RUSTFLAGS:-}" ]]; then
    printf '%s\n' "+ RUSTFLAGS='${RUSTFLAGS}' \\"
  fi
  x cargo "$@"
  printf '\n'
}
retry() {
  for i in {1..10}; do
    if "$@"; then
      return 0
    else
      sleep "${i}"
    fi
  done
  "$@"
}
bail() {
  printf >&2 'error: %s\n' "$*"
  exit 1
}
info() {
  printf >&2 'info: %s\n' "$*"
}

pre_args=()
is_custom_toolchain=''
if [[ "${1:-}" == "+"* ]]; then
  if [[ "$1" == "+esp" ]]; then
    # shellcheck disable=SC1091
    . "${HOME}/export-esp.sh"
    is_custom_toolchain=1
  fi
  pre_args+=("$1")
  shift
fi
if [[ $# -gt 0 ]]; then
  targets=("$@")
else
  targets=("${default_targets[@]}")
fi
runner="${TEST_RUNNER:-qemu-system}"

rustup_target_list=''
if [[ -z "${is_custom_toolchain}" ]]; then
  rustup_target_list=$(rustup ${pre_args[@]+"${pre_args[@]}"} target list | cut -d' ' -f1)
fi
rustc_target_list=$(rustc ${pre_args[@]+"${pre_args[@]}"} --print target-list)
rustc_version=$(rustc ${pre_args[@]+"${pre_args[@]}"} -vV | grep -E '^release:' | cut -d' ' -f2)
llvm_version=$(rustc ${pre_args[@]+"${pre_args[@]}"} -vV | { grep -E '^LLVM version:' || true; } | cut -d' ' -f3)
llvm_version="${llvm_version%%.*}"
target_dir="${PWD}/target"
nightly=''
if [[ "${rustc_version}" =~ nightly|dev ]]; then
  nightly=1
  if [[ -z "${is_custom_toolchain}" ]]; then
    retry rustup ${pre_args[@]+"${pre_args[@]}"} component add rust-src &>/dev/null
  fi
fi
workspace_root="${PWD}"
qemu_system_bin_dir="${QEMU_SYSTEM_BIN_DIR:+"${QEMU_SYSTEM_BIN_DIR%/}/"}"
export SEMIHOSTING_DENY_WARNINGS=1

run() {
  local target="$1"
  shift
  local target_lower="${target//-/_}"
  local target_lower="${target_lower//./_}"
  local target_upper
  target_upper=$(tr '[:lower:]' '[:upper:]' <<<"${target_lower}")
  local args=(${pre_args[@]+"${pre_args[@]}"})
  local target_rustflags="${RUSTFLAGS:-}"
  if ! grep -Fxq -- "${target}" <<<"${rustc_target_list}" || [[ -f "target-specs/${target}.json" ]]; then
    if [[ "${target}" == "riscv64im-unknown-none-elf" ]]; then
      target=riscv64i-unknown-none-elf # custom target
    fi
    if [[ ! -f "target-specs/${target}.json" ]]; then
      if [[ -n "${ALL_TARGETS_MUST_BE_AVAILABLE:-}" ]]; then
        bail "target '${target}' not available on ${rustc_version}"
      fi
      info "target '${target}' not available on ${rustc_version} (skipped)"
      return 0
    fi
    local target_flags=(--target "${PWD}/target-specs/${target}.json")
    if grep -Fq json-target-spec < <(cargo ${pre_args[@]+"${pre_args[@]}"} -Z help || true); then
      target_flags+=(-Z json-target-spec)
    fi
  else
    local target_flags=(--target "${target}")
  fi
  local subcmd=run
  args+=("${subcmd}" "${target_flags[@]}")
  build_std=()
  if grep -Fxq -- "${target}" <<<"${rustup_target_list}"; then
    retry rustup ${pre_args[@]+"${pre_args[@]}"} target add "${target}" &>/dev/null
  elif [[ -n "${nightly}" ]]; then
    build_std=(-Z build-std="core")
  else
    info "target '${target}' requires nightly compiler (skipped)"
    return 0
  fi
  if [[ "${target_rustflags}" == *"panic=unwind"* ]]; then
    build_std=(-Z build-std="core,alloc")
    args+=(--features panic-unwind)
  elif [[ "${target_rustflags}" == *"force-unwind-tables"* ]]; then
    build_std=(-Z build-std="core")
  fi

  local test_dir=tests/no-std
  case "${target}" in
    armv7a* | thumbv7a*) ;;
    aarch64* | arm* | thumb* | riscv* | loongarch*)
      case "${target}" in
        armebv7r*)
          if [[ "${llvm_version}" -lt 17 ]]; then
            # pre-17 LLD doesn't support big-endian Arm
            target_rustflags+=" -C linker=arm-none-eabi-ld -C link-arg=-EB"
          fi
          ;;
      esac
      case "${runner}" in
        qemu-system)
          case "${target}" in
            aarch64_be*)
              # broken on pre-11.0 QEMU.
              if grep -Eq "QEMU emulator version ([0-9]\.|10\.([01]\.|2\.[^9]))" < <("${qemu_system_bin_dir}qemu-system-aarch64" --version); then
                info "pre-11.0 QEMU bug on aarch64_be (${target}) with system-mode (skipped)"
                return 0
              fi
              ;;
            armv8r* | armebv8r* | thumbv8r*)
              # -machine mps3-an536 requires QEMU 9.0.
              if grep -Eq "QEMU emulator version [0-8]\." < <("${qemu_system_bin_dir}qemu-system-arm" --version); then
                info "QEMU doesn't support machine for Armv8-R (${target}) on QEMU pre-9.0 (skipped)"
                return 0
              fi
              ;;
            loongarch*)
              # TODO: The patched QEMU needed (see README.md for details).
              if [[ -z "${LOONGARCH_QEMU_BIN_DIR:-}" ]]; then
                if [[ -z "${CI:-}" ]]; then
                  info "LoongArch semihosting support hasn't been merged upstream yet (skipped)"
                  return 0
                else
                  bail "LoongArch semihosting support hasn't been merged upstream yet"
                fi
              fi
              ;;
          esac
          case "${target}" in
            armeb*)
              # Workaround for https://github.com/taiki-e/semihosting/issues/18.
              target_rustflags+=" -C link-arg=--be8"
              ;;
          esac
          linker=link.x
          target_rustflags+=" -C link-arg=-T${linker}"
          ;;
        qemu-user)
          case "${target}" in
            loongarch32*)
              info "LoongArch semihosting support hasn't been merged upstream yet (skipped)"
              return 0
              ;;
            loongarch*)
              # TODO: The patched QEMU needed (see README.md for details).
              if [[ -z "${LOONGARCH_QEMU_BIN_DIR:-}" ]]; then
                if [[ -z "${CI:-}" ]]; then
                  info "LoongArch semihosting support hasn't been merged upstream yet (skipped)"
                  return 0
                else
                  bail "LoongArch semihosting support hasn't been merged upstream yet"
                fi
              fi
              ;;
          esac
          ;;
      esac
      ;;
    hexagon*)
      if [[ "${runner}" == qemu-user ]]; then
        info "QEMU doesn't support semihosting for Hexagon (${target}) with user-mode (skipped)"
        return 0
      fi
      if [[ -z "${CARGO_TARGET_HEXAGON_UNKNOWN_NONE_ELF_LINKER:-}" ]]; then
        if [[ -z "${CI:-}" ]] || [[ "$(uname -s)" != Linux ]]; then
          info "no linker for Hexagon (${target}) is set (skipped)"
          return 0
        fi
      fi
      if [[ "${llvm_version}" == 23 ]]; then
        # LLVM 23 generates an incorrect hardware loop in core's UTF-8 validator.
        target_rustflags+=" -C llvm-args=-disable-hexagon-hwloops"
      fi
      ;;
    mips*)
      case "${runner}" in
        qemu-system)
          linker=link.x
          # Allow linker_messages to work around https://github.com/llvm/llvm-project/issues/56192.
          target_rustflags+=" -C link-arg=-T${linker} -A linker_messages"
          ;;
        # As of QEMU 10.2, QEMU doesn't support semihosting for MIPS with user-mode.
        # https://github.com/qemu/qemu/blob/v10.2.0/docs/about/emulation.rst#supported-targets
        qemu-user)
          info "QEMU doesn't support semihosting for MIPS (${target}) with user-mode (skipped)"
          return 0
          ;;
      esac
      ;;
  esac

  args+=(--features "${runner}")
  (
    CDPATH='' cd -P -- "${test_dir}"
    case "$(uname -s)" in
      MINGW* | MSYS* | CYGWIN* | Windows_NT) export "CARGO_TARGET_${target_upper}_RUNNER"="bash ${workspace_root}/tools/${runner}-runner.sh ${target}" ;;
      *) export "CARGO_TARGET_${target_upper}_RUNNER"="${workspace_root}/tools/${runner}-runner.sh ${target}" ;;
    esac
    test_args=(a '' "c d")
    if [[ "${target}" == hexagon* ]]; then
      # Hexagon SYS_ISTTY reflects each host descriptor, including local redirections.
      # https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L538-L549
      if [[ -t 1 ]]; then
        export SEMIHOSTING_TEST_STDOUT_TTY=1
      fi
      if [[ -t 2 ]]; then
        export SEMIHOSTING_TEST_STDERR_TTY=1
      fi
    fi

    RUSTFLAGS="${target_rustflags}" \
      x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} "$@" -- "${test_args[@]}" <<<"stdin"
    RUSTFLAGS="${target_rustflags}" \
      x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} --release "$@" -- "${test_args[@]}" <<<"stdin"

    if [[ "${target}" == hexagon* ]]; then
      # An exit status of zero would hide a failed guest test.
      # https://github.com/qemu/qemu/blob/v11.2.0/target/hexagon/hexswi.c#L465-L471
      status=0
      RUSTFLAGS="${target_rustflags}" \
        x cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} "$@" -- --exit-42 || status=$?
      [[ "${status}" == 42 ]] || bail "expected Hexagon exit status 42, got ${status}"
    fi

    if [[ "${target}" == mips* ]]; then
      # Exercise UHI with just argv[0], including literal quotes, a comma, and a space.
      QEMU_SYSTEM_RUNNER_ARG0="one, 'argument'" \
        RUSTFLAGS="${target_rustflags}" \
        x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} "$@" <<<"stdin"
    else
      QEMU_SYSTEM_RUNNER_ARG_SPACES_SEPARATED=1 \
        RUSTFLAGS="${target_rustflags}" \
        x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} "$@" -- "${test_args[@]}" <<<"stdin"
      QEMU_SYSTEM_RUNNER_ARG_SPACES_SEPARATED=1 \
        RUSTFLAGS="${target_rustflags}" \
        x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} --release "$@" -- "${test_args[@]}" <<<"stdin"
    fi

    case "${target}" in
      arm64* | thumbv6m* | thumbv7m* | thumbv7em* | thumbv8m*) ;;
      arm* | thumb*)
        RUSTFLAGS="${target_rustflags}" \
          x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} --features semihosting/trap-hlt "$@" -- "${test_args[@]}" <<<"stdin"
        RUSTFLAGS="${target_rustflags}" \
          x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} --features semihosting/trap-hlt --release "$@" -- "${test_args[@]}" <<<"stdin"
        ;;
    esac

    if [[ -n "${nightly}" ]]; then
      case "${runner}" in
        # TODO: Skip user mode due to "rust-lld: error: undefined symbol: __eh_frame".
        qemu-system)
          case "${target}" in
            aarch64* | arm64* | riscv* | loongarch64* | mips-* | mipsel-*)
              # Handle targets without atomic CAS
              case "${target}" in
                thumbv[4-5]t* | armv[4-5]t* | thumbv6m*)
                  args+=(--features portable-atomic)
                  target_rustflags+=" --cfg portable_atomic_unsafe_assume_single_core"
                  ;;
                riscv??[ie]-* | riscv??[ie]m-* | riscv??[ie]mc-*)
                  args+=(--features portable-atomic)
                  target_rustflags+=" --cfg portable_atomic_unsafe_assume_single_core --cfg portable_atomic_s_mode"
                  ;;
              esac
              # skip if we already tested with panic=unwind
              if [[ "${target_rustflags}" != *"panic=unwind"* ]]; then
                build_std=(-Z build-std="core,alloc")
                args+=(--features panic-unwind)
                target_rustflags+=" -C panic=unwind"
                CARGO_TARGET_DIR="${target_dir}/panic-unwind" \
                  RUSTFLAGS="${target_rustflags}" \
                  x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} "$@" -- "${test_args[@]}" <<<"stdin"
                CARGO_TARGET_DIR="${target_dir}/panic-unwind" \
                  RUSTFLAGS="${target_rustflags}" \
                  x_cargo "${args[@]}" ${build_std[@]+"${build_std[@]}"} --release "$@" -- "${test_args[@]}" <<<"stdin"
              fi
              ;;
          esac
          ;;
      esac
    fi
  )
}

for target in "${targets[@]}"; do
  run "${target}"
done
