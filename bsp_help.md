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

<!-- 2. **Clusters: offset handling fixed, but cluster arrays still do not compile** -->
<!--    (`cluster.h` + generated cluster structs). -->
<!--    - Done: the generator emits `: bsp::scope<Parent, Offset>`, no longer double-counts -->
<!--      the offset, and the `__` prefix is gone (`cluster_<name>`). -->
<!--    - Not done: `cluster_array_t` declares -->
<!--      `template <addressable, std::uint32_t> typename Cluster`, but the generated cluster is -->
<!--      `template <bsp::addressable Parent, std::uint32_t Offset>`. As soon as -->
<!--      `mcu::dppic<...>` is instantiated, clang rejects `tasks_chg` and `subscribe_chg` with -->
<!--      `template template argument 'cluster_tasks_chg' is more constrained than template template parameter 'Cluster'`. -->
<!--      `-fsyntax-only` on `peripherals.h` does not catch it because nothing is instantiated. -->
<!--    - Fix: relax the parameter to `template <typename, std::uint32_t> typename Cluster`. -->
<!--      I tried this in a scratch copy and `at<I>` then resolves to a different address per -->
<!--      element, as intended. -->

<!-- 4. **Masks are computed in `unsigned int`: only half fixed** (`bitfield.h`). -->
<!--    `kInvMask` is now `static_cast<word>(~kMask)`, which is correct. `kMask` is not: -->
<!--    `((1u << BitLength) - 1u) << BitOffset` is still computed in `unsigned int`, so a field -->
<!--    wider than 31 bits in a 64-bit word is wrong or non-constant. -->
<!--    `bitfield_t<register_t<P, std::uint64_t, ...>, 8, 40, ...>` fails with -->
<!--    `constexpr variable 'kMask' must be initialized by a constant expression`. -->
<!--    The full-width case (`~word{0}`) is fine. Compute in `word`: -->
<!--    ```cpp -->
<!--    static constexpr word kMask = static_cast<word>( -->
<!--        (BitLength == bit_sizeof<word> ? ~word{0} : ((word{1} << BitLength) - 1)) << BitOffset); -->
<!--    ``` -->


## Design feedback

### The host mock is too weak to test with
- `_debug_word` is a function-local static that is `const` for non-writable
  registers, so a test cannot set up a status register such as `read` / `ro` (UART
  RXNE, busy flags). Give the mock a `bsp::mock::set<Reg>(value)` / `peek<Reg>()`
  hook and drop the `const` in test mode.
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
- `readable_v<Access>` / `type_readable_v<T>` (and the `writable` pair) are still both
  present, which was the confusing part. They take different arguments (an `access`
  value vs. a type with `kAccess`), but the names do not say so. Pick one name each,
  or rename the value form (for example `access_readable_v`). Keep both only if you
  want that distinction on purpose.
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
