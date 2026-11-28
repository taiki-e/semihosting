/* SPDX-License-Identifier: Apache-2.0 OR MIT */

/* The simulators load the ELF segments into RAM directly. */
ENTRY(_start)
MEMORY { RAM (rwx) : ORIGIN = RAM_BASE, LENGTH = 128K }

SECTIONS
{
    .text : { KEEP(*(.text._start)) *(.text .text.*) } > RAM
    .rodata : { *(.rodata .rodata.* .srodata .srodata.*) } > RAM
    .data : { *(.data .data.* .sdata .sdata.*) } > RAM
    .bss (NOLOAD) : { *(.bss .bss.* .sbss .sbss.* COMMON) } > RAM
    _stack = ORIGIN(RAM) + LENGTH(RAM);
    ASSERT(. <= _stack - 4K, "not enough stack space")
    /DISCARD/ : { *(.ARM.exidx* .ARM.extab*) }
}
