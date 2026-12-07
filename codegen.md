# Review: generated peripheral headers (`<mcu>/*.h`)

Scope: generated files in `outputs/{nrf54,rp2350,rt1064}/` (for example `timer.h`, `gpio.h`,
`dppic.h`, `peripherals.h`), produced from `templates/cpp/peripheral.j2` and
`peripherals.j2`. Checked with `g++ -std=c++23 -fsyntax-only` and by reading.

## Overall assessment

Content extraction from the SVDs is good. Register offsets, reset values, access
modes, descriptions and enumerated values come through accurately, license headers
are preserved, and the doc comments are useful. Peripherals are modelled as
`template <uintptr_t BaseAddress> struct`, which is the right way to cover multi-instance
peripherals (TIMER00/10/20...).

**However, the output does not compile as generated.** The core problem is that a
register and its bitfield are given the same name, and the failure repeats in nearly
every file. Fixing the naming scheme is the single most valuable change.

Compile results (`-fsyntax-only`):

| file | result |
|---|---|
| nrf54 `timer.h` | `redeclaration of using ...::tasks_start` (and every register with a single field) |
| nrf54 `gpio.h` | `redeclaration of ...::pin0` (OUT/OUTSET/OUTCLR/IN/DIR all define `pin0`…`pin31`) |
| rt1064 `gpio.h` | `redeclaration of ...::dr`, `gdir`, `psr`, `icr1` |
| rp2350 `timer.h` | `'time' does not name a type` (description text leaked as code) |
| `peripherals.h` (all MCUs) | emits `#include ".h"` ×N, so it includes nothing real |

## Blocking defects

### 1. Register and bitfield share an identifier
```cpp
using tasks_start = bsp::register_t<timer, std::uint32_t, 0x0, ...>;
using tasks_start = bsp::bitfield_t<tasks_start, 0x0, 1, ...>;   // error: redeclaration
```
This happens when a register has a field named the same as the register (the
common "single-field register" case in nrf and rt1064).
Separately, in `dppic.h` the cluster members do `using en = register_t<...>;`
followed by `using en = bitfield_t<en, ...>`, and the second, already-ambiguous,
reference `bitfield_t<en,...>` is the same self-reference.

**Fix:** put each register's fields in their own scope, so the register is a type and the
fields are members of it. That also solves problem 2 below:
```cpp
struct tasks_start : bsp::register_t<timer, std::uint32_t, 0x0, bsp::access::write, 0x0> {
    enum class trigger_values { Trigger = 1 };
    using trigger = bsp::bitfield_t<tasks_start, 0, 1, bsp::access::write,
                                    trigger_values>;
};
// use: timer<0x40000000>::tasks_start::trigger
```
(The bitfield-in-body `static_assert` comment in `bitfield.h` already anticipates
"bitfields declared inside the parent register", so the helper was designed for this
shape and the generator has not caught up.) The generated register should be a
`struct` deriving from `register_t` (CRTP or alias-in-struct) to hold its fields.
Alternatively, keep the flat layout and suffix: register `tasks_start_reg`, or
fields `tasks_start_f_<name>`. The nested version is better to read and to autocomplete.

### 2. Bitfields collide across registers
`gpio::pin0` is generated for `out`, `outset`, `outclr`, `in`, `dir`, ...
(`pin0` through `pin31` for each, 264 bitfield aliases in nrf54 `gpio.h` alone). The same
applies to `chidx` and `en` in every `subscribe_*` / `publish_*` register of `timer.h`.
Nesting fields inside their register (above) removes all of this. The flat scheme
can't be fixed with deduplication alone.

### 3. `peripherals.h` is empty
It renders `#include ".h"` for every peripheral, so `peripheral.file_stem` and
`extension` are blank in the template context while the same values are used correctly
for the per-peripheral filenames. In `peripherals.j2`:
`#include "{{ peripheral.file_stem }}.{{ extension }}"`. Check that
`peripherals` there carries the same objects (and `extension`) as the main render.
Also add `#pragma once`, and ideally declare the concrete instances here:
`using timer00 = mcu::timer<0x...>;`. As it stands nothing in the output tells a user
the base address of any peripheral.

<!-- ### 4. Description text leaks out of comments (rp2350 `timer.h`) -->
<!-- Multi-line SVD descriptions are emitted after `/// @brief` with only the first line -->
<!-- prefixed: -->
<!-- ``` -->
<!--     /// @brief Controls time and alarms -->
<!---->
<!--             time is a 64 bit value ... -->
<!-- ``` -->
<!-- The remaining lines are bare text and break compilation. Prefix every line -->
<!-- (`/// `) and trim indentation, or collapse whitespace. SVDs commonly contain embedded -->
<!-- newlines, so use a Jinja filter such as `{{ desc | doc_comment }}` and apply it to -->
<!-- all descriptions (peripheral, register, field, enum value). Watch for `*/`, `\` -->
<!-- at end of line (line continuation inside `//`) and `@`/`\` Doxygen commands in vendor text. -->

<!-- ### 5. No include guards in peripheral headers -->
<!-- `timer.h` etc. have no `#pragma once` (42 of the 45 nrf54 headers lack it; only -->
<!-- `bsp/` has it). Including `timer.h` twice, or through `peripherals.h` plus a direct -->
<!-- include, redefines `mcu::timer`. Add `#pragma once` to the template. -->

## Correctness / semantic issues

- **Field access is ignored in some cases.** `rp2350 timer.h` passes
  `bsp::access::write` for a field of a `read_write` register, while nrf passes
  `reg::kAccess`. Pick one rule: field access comes from the SVD field,
  falling back to the register access. Fields inherited as `reg::kAccess` also can't be
  tighter than the register, which is wrong for registers with mixed read-only and
  read-write fields.
<!-- - **Separate read/write enums are always passed twice.** Most fields pass the same -->
<!--   enum as both `ReadEnum` and `WriteEnum`, which is correct but redundant. Emit just -->
<!--   one argument when they are the same, since `WriteEnum` defaults to `ReadEnum`. -->
<!--   The shorter form roughly halves the template argument noise. -->
<!-- - **Register arrays go through `bitfield_t<array, ...>`** (for example `tasks_capture`, -->
<!--   `cc`, `oneshoten` in `timer.h`). `register_array_t` is not a valid bitfield parent -->
<!--   (see `bsp_help.md` item 5). Emit `cc::field<Index, ...>` or generate the fields -->
<!--   against `cc::at<N>`. -->
<!-- - **Cluster arrays have wrong addresses** (`dppic.h`). The cluster body uses -->
<!--   `bsp::scope<Parent, 0x80>` with a hard-coded offset, ignoring its own `Offset` -->
<!--   parameter and duplicating the offset already given to `cluster_array_t`. See -->
<!--   `bsp_help.md` item 2. The template should emit `scope<Parent, Offset>`. -->
<!-- - **`__tasks_chg` identifiers** use a reserved double underscore prefix. -->
<!-- - **Full-width fields** (`cc` is 0..32 bits) are generated but will be rejected by -->
<!--   the `bitfield_t` `static_assert` (`BitLength < width`). -->
- **Enum value names are emitted as the SVD wrote them** (`Disabled`, `Enabled`,
  `Trigger`, `Low`). Enumerators that start with digits, collide with macros
  (`Low`, `High`, `Reserved`), or are C++ keywords (`True`, `delete`, `default`) need
  sanitising. Scan the rp2350 and rt1064 output for names starting with a digit.
  Also `enum class ... { }` with no values or duplicated values should be skipped.
- **Enum underlying type** is not given. `enum class x : std::uint32_t` (or the
  register word) keeps `static_cast` well-defined and the layout predictable.

## Readability / maintainability

- Enum naming is `<register>_<field>_values` (`tasks_start_tasks_start_values`), which
  repeats names. Nested inside the register this becomes `tasks_start::trigger_values`
  or `tasks_start::trigger::values`.
- Reserved/unused documentation: the same `/// @brief Description collection: ...`
  prefix appears for arrays. Fine, but strip the SVD boilerplate such as "Description
  collection:" and "Description cluster:".
- There are 4-5 blank lines between groups and a trailing blank line before
  `};`. Cosmetic, but it adds up in 10k-line files (`usbhscore.h` is 10,825 lines).
  Normalise whitespace in the template (`{%-` / `-%}`).
- `namespace mcu` is hard-coded. Allow `mcu::<device>` (or `--namespace`) so two MCU
  BSPs can be included in the same project or test binary.
- Per-file `#include "bsp/..."` lists four helpers each time. Include `bsp/bsp.h` only
  (and make that pull in `operations.h`, which generated code never includes today).
- License handling is correct and should stay. It makes sense to store it once in
  the `peripherals.h` header and reference it, but only if each file stays compliant
  with BSD-3 redistribution terms, so keeping it in every file is the safe default.
- `file_stem` collisions: `cpu.h` and `general.h` come from `cpu.j2` / `general.j2`.
  Confirm they do not collide with a peripheral named `cpu` / `general` in an SVD.
- The `compile_flags.txt` in every output uses `-xc++-header`, and with no
  `#pragma once` clang warns `#pragma once in main file` for each header.
  Adding the pragma (defect 5) fixes that as well.

## Output folder hygiene

- `outputs/<mcu>/register.hpp` is a leftover from an older template (different
  `reg_base` / `field` design, not produced by the current templates). Delete it
  and clean the output directory before each generation (the makefile does not).
- Add a `check` target to the makefile that compiles every generated header with
  `-fsyntax-only` (and a small TU that instantiates `mcu::timer<0x40000000>` and calls
  `bsp::read<true, ...>`). All defects above would have shown up in CI. Right now the
  `compile_flags.txt` supports manual skimming only.
- Consider recording the generator version and SVD name/version in the file header.
  The `@note THE CONTENTS ... AUTOGENERATED` line is a good start.

## Suggested order of work

1. Nest fields inside register structs (fixes defects 1 and 2 together, and the array case).
2. Fix cluster scope (`scope<Parent, Offset>`) and drop `__` names.
3. Add a `doc_comment` filter for all descriptions (defect 4).
4. Fix `peripherals.j2` context and add `#pragma once` (defects 3 and 5).
5. Sanitise enumerator names and give enums an underlying type.
6. Add the `make check` compile test over all three MCUs.
