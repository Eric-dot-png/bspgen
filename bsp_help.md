# Review: `bsp` helper package (`<mcu>/bsp/*.h`)

Scope: `tags.h`, `utility.h`, `register.h`, `bitfield.h`, `cluster.h`, `instance.h`, `operations.h`.
These come from `templates/cpp/bsp/` and are byte-identical across nrf54 / rp2350 / rt1064.
Reviewed by reading plus `g++ -std=c++23 -fsyntax-only` on generated peripheral headers.

## Overall assessment

The design is good. Registers and bitfields are zero-storage types, addresses are
compile-time constants, access rights are checked with concepts, and
read/write/rmw are free functions constrained on those rights. That is the right
shape for an embedded C++ BSP, and `requires` clauses turn misuse such as writing a
`read` field into compile errors. The layering (utility → tags → bitfield →
register → operations) is easy to follow.

The package has not been exercised yet, though. Several parts cannot compile once
instantiated, and a few others silently produce wrong addresses or masks. The
generator's output currently never gets as far as instantiating them, because it
fails first (see `codegen.md`). Treat everything under "Bugs" as something a first
real `bsp::read<>/write<>` call will hit.

## Bugs (fix first)

<!-- 1. **`write()` / `rmw()` use a member that does not exist** (`operations.h`). -->
<!--    They take `typename Fields::value_type... values`, but `bitfield_t` defines -->
<!--    `read_type` and `write_type` only. Any call is a hard error. Use -->
<!--    `typename Fields::write_type`. -->

<!-- 2. **Clusters alias every array element and double-count the offset** -->
<!--    (`cluster.h` + generated `__xxx` structs). -->
<!--    - `cluster_array_t::at<I>` passes `Stride * I` as the `Offset` template argument, but -->
<!--      the generated cluster does `: bsp::scope<Parent, 0x80>` with a literal and ignores -->
<!--      `Offset`. All `Dim` elements therefore resolve to the same address. -->
<!--    - For `subscribe_chg` the array is already placed at `0x80` -->
<!--      (`cluster_array_t<dppic, __subscribe_chg, 0x80, ...>`) and the cluster then adds -->
<!--      `0x80` again through `scope<Parent, 0x80>`. The address is off by `0x80`. -->
<!--    - Fix: the generated cluster should be `: bsp::scope<Parent, Offset>`. The cluster's -->
<!--      own offset belongs only on the `cluster_array_t`. The `0x0` in `__tasks_chg` is -->
<!--      correct by coincidence. -->
<!--    - The `__` prefix is reserved for the implementation in C++. Rename -->
<!--      (`cluster_tasks_chg`, or drop the prefix). -->

<!-- 3. **`bitfield_t` rejects full-width fields** (`bitfield.h`). -->
<!--    `BitLength < bit_sizeof<word>` should be `<=`. 32-bit fields are common -->
<!--    (`timer::cc`, rt1064 `gpio::dr`, `gdir`, `psr`, nrf `ficr` / `uicr` words). -->
<!--    When you relax it, `kMask` must also handle `BitLength == word width`, because -->
<!--    `1u << 32` is undefined. -->

<!-- 4. **Masks are computed in `unsigned int`** (`bitfield.h`). -->
<!--    `((1u << BitLength) - 1u) << BitOffset` is wrong for 64-bit words. For 8/16-bit words, -->
<!--    `kInvMask = ~kMask` is an `int` that is negative after promotion, so narrowing it to -->
<!--    the word type is an error in a constexpr initializer. Compute in `word`: -->
<!--    ```cpp -->
<!--    static constexpr word kMask = static_cast<word>( -->
<!--        (BitLength == bit_sizeof<word> ? ~word{0} : ((word{1} << BitLength) - 1)) << BitOffset); -->
<!--    static constexpr word kInvMask = static_cast<word>(~kMask); -->
<!--    ``` -->

<!-- 5. **`register_array_t` is not a register, and `bitfield_t` requires one.** -->
<!--    It does not derive `register_tag`. Generated code does -->
<!--    `bitfield_t<cc, ...>` where `cc` is the array, which trips -->
<!--    `static_assert(is_register<Parent>)` and also has no `::word`. The `field<Index,...>` -->
<!--    helper inside the array works around this, but the generator doesn't use it. Either -->
<!--    tag the array and give it `word`, or have the generator always emit -->
<!--    `cc::field<I, ...>` / `cc::at<I>`. -->

<!-- 6. **Writes can clobber neighbours** (`bitfield_t::encode`). -->
<!--    `static_cast<word>(value) << kBitOffset` does not mask. An enum/word value wider than the -->
<!--    field bleeds into the adjacent fields. Mask with `kMask` after the shift. For -->
<!--    `no_enum` fields, consider a debug-time or `consteval` range check. -->

<!-- 7. **Missing includes.** `bitfield.h` uses `std::conditional_t`, `std::is_enum_v` and -->
<!--    `std::true_type` without `<type_traits>`. `register.h` uses `std::size_t` without -->
<!--    `<cstddef>`. They only work today through transitive includes. -->

<!-- 8. **Stray `;` after the namespace closing brace** in `tags.h`, `bitfield.h`, `cluster.h` -->
<!--    and `operations.h`, and `utility.h` ends `}   `. `-Wpedantic` (your -->
<!--    `compile_flags.txt`) flags these as extra `;`. -->

## Design feedback

### `PcTesting` as a leading `bool` on every call
<!-- `bsp::read<false, F>()` at every call site is noisy and easy to get backwards. -->
<!-- It is also a global compile-time switch encoded per call, so a test build and a -->
<!-- target build need different source. Better options: -->
<!-- - Make the backend a **policy**: `template <typename Backend = hw_backend>` or a single -->
<!--   `BSP_HOST_TEST` macro / `bsp::backend` alias chosen once, so user code writes -->
<!--   `bsp::read<F>()`. -->
<!-- - Keep the `bool` form as an explicit override only if you really need both in one binary. -->

### The host mock is too weak to test with
- `_debug_word` is a function-local static that is `const` for non-writable
  registers, so a test cannot set up a status register such as `read` / `ro` (UART
  RXNE, busy flags). Give the mock a `bsp::mock::set<Reg>(value)` / `peek<Reg>()`
  hook and drop the `const` in test mode.
- The `@TODO reset value` is already resolved by `static ... { kResetValue }`. Remove
  the stale comment.
- Mock state persists across tests. Provide `bsp::mock::reset()`.
- Write-to-clear and write-1-to-set semantics are not modelled. That is fine to
  document, but note it.

### `write()` overwrites the whole register
It builds the word only from the listed fields, so every other field is written as 0
rather than the reset value or the current value. That is a footgun for registers
with mixed-purpose bits. Options: seed from `kResetValue`, or rename it
(`write_only` / `write_zero_others`) and make `rmw` the obvious default. Also
consider an explicit "whole-register" `write_raw<Reg>(word)` and `read_raw<Reg>()`.
There are none today, and some code needs them (whole-register compare, FIFO data
registers, `cc`).

### `rmw()` on side-effect registers
`rmw` on write-1-to-clear or write-1-to-set registers (the nrf `outset`/`outclr`,
event registers) is a classic bug, since the read-back value gets written back.
The SVD carries `modifiedWriteValues` / `readAction`. Consider having the generator
carry that into a `kModifiedWrite` trait and `requires` it away from `rmw`.

### Naming and API surface
<!-- - `bsp::uint` is a concept named like a type and will collide with `uint` typedefs -->
<!--   in system headers. Use `unsigned_word` / `register_word`. -->
<!-- - `accessable` is misspelled (`accessible`). `readable_v` / `type_readable_v` pairs are -->
<!--   confusing: pick one name each. -->
<!-- - `scope` is generic and `instance` is unused by any generated file. Delete -->
<!--   `instance.h` or wire it into the peripherals file (`using timer0 = mcu::timer<0x...>`). -->
<!--   The base address is currently only a template parameter on each peripheral, and -->
<!--   nothing in the output says what the concrete addresses are. -->
- Pick one word for "register-level constant": `kAddress`, `kAccess`, `kResetValue`
  are consistent, which is good. Keep it.
- `register_t::word` is declared as `using word = Word;` (it is a type, fine) but the
  bitfield version is `using word = Parent::word;` without `typename`. C++20 allows it,
  though it is inconsistent with the line above.

### Missing, worth adding
- `volatile` helpers for **bit-banding / set-clear aliases** if the targets need them
  (nrf has `SET`/`CLR` register pairs, and the `outset` / `outclr` pairs are enough).
- `modify(Field = value, ...)` style or a `field_value<F>` pair type, so call sites read as
  `rmw<F1, F2>(v1, v2)` with positional values that are easy to misorder. Pairing field
  with value removes that class of bug.
- A `static_assert`-based **overlap check** that listed fields do not overlap.
- `constexpr` access to the pure parts (`encode`, `decode`, masks). They are already
  usable at compile time, so add tests.
- Memory barriers or `std::atomic_signal_fence` hooks around MMIO if you ever target
  Cortex-M7 / rt1064 (DSB after clock enables, for example).

## Architecture / process

- The bsp package is copied verbatim into every MCU output. That is fine for
  self-contained deliverables, but it means a fix here has to be regenerated
  everywhere. Consider a version stamp (`#define BSP_HELPER_VERSION`) so you can tell
  which copy a project holds.
- There are no tests for the helper. A tiny `tests/` with `static_assert`s for masks,
  address math, concept rejection (`!requires { write<F>(..) }` for read-only), and
  a host-mock round trip would have caught items 1, 3 and 4 above. The makefile
  already has the hooks (`compile_flags.txt`), so an extra target
  `g++ -std=c++23 -fsyntax-only tests/*.cpp` is cheap.
- Document the header include order. Each peripheral header includes `register.h`,
  `cluster.h`, `utility.h`, `bitfield.h` individually. Provide a single `bsp/bsp.h`
  umbrella (and have `operations.h` be included by it too, since generated files
  never include it).

## Suggested order of work

1. Fix `value_type` → `write_type`, mask math, `<=` width check (items 1, 3, 4).
2. Fix cluster offset handling in both `cluster.h` contract and the template (item 2).
3. Make arrays valid bitfield parents (item 5), and mask in `encode` (item 6).
4. Add a compile-only test file instantiating `read`/`write`/`rmw` on one real peripheral.
5. Replace the `bool PcTesting` parameter with a backend policy and a usable mock.
6. Cleanup: includes, `;`, naming, stale `register.hpp`, unused `instance.h`.
