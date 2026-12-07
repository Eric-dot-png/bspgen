#pragma once

/// @file
/// @brief Building blocks shared by every generated peripheral header.
///
/// A generated register is a struct deriving from @ref bsp::reg_base, and each
/// of its bit fields is a `using` alias of @ref bsp::field. Fields are purely
/// compile-time descriptions: they carry no storage and only compute masks and
/// shifted values, so they work on plain register images as well as on the
/// volatile hardware register held in `reg_base::value`.
///
/// Example (as generated):
/// @code
/// struct ctrl_register : public ::bsp::reg_base<std::uint32_t, access::rw>
/// {
///     using en = ::bsp::field<ctrl_register, 0, 1, access::rw, ::bsp::no_enum>;
/// };
///
/// std::uint32_t image = ctrl_register::en::insert(0u, 1u);
/// @endcode

#include <cstddef>
#include <limits>
#include <type_traits>
#include <concepts>

namespace bsp
{
    /// @brief Access type of a register or field, taken from the SVD file.
    ///
    /// | value | SVD access        | meaning                          |
    /// |-------|-------------------|----------------------------------|
    /// | ro    | read-only         | may be read, never written       |
    /// | rw    | read-write        | may be read and written          |
    /// | rw1   | read-writeOnce    | readable; only the first write counts |
    /// | w1    | writeOnce         | not readable; only the first write counts |
    /// | wo    | write-only        | may be written, reads are undefined |
    enum class access { ro, rw, rw1, w1, wo };

    /// @brief True if an access type permits reading.
    template < access A >
    inline constexpr bool readable_v = (A == access::ro  || A == access::rw
                                        || A == access::rw1);

    /// @brief True if an access type permits writing.
    template < access A >
    inline constexpr bool writable_v = (A == access::rw || A == access::rw1
                                        || A == access::w1 || A == access::wo);

    /// @brief Base type of every generated register.
    ///
    /// Holds the register's single memory-mapped word. The word is `volatile`
    /// so the compiler never caches or elides accesses, and additionally
    /// `const` when the register cannot be written, so writes to a read-only
    /// register fail to compile.
    ///
    /// @tparam Word   Unsigned integer type matching the register width.
    /// @tparam Access How the register may be accessed.
    template < typename Word, access Access >
    struct reg_base
    {
        /// Underlying integer type of the register.
        using word                      = Word;

        /// Access type of the register.
        static constexpr access kAccess = Access;

        /// `word` qualified `volatile`, plus `const` if the register is not writable.
        using volatile_word = std::conditional_t<
            writable_v<kAccess>,
            volatile word,
            const volatile word
        >;

        /// The memory-mapped register value.
        volatile_word value;
    };

    /// @brief Satisfied by any type that looks like a register: it must expose
    /// a `word` type and a `kAccess` value (as @ref reg_base does).
    template < typename R >
    concept register_type = requires {
        typename R::word;
        { R::kAccess } -> std::convertible_to<access>;
    };

    /// @brief Placeholder enum type for fields whose SVD entry defines no
    /// enumerated values. Selects the plain-integer @ref field specialization.
    struct no_enum{ };

    /// @brief Satisfied by @ref no_enum or any scoped enum, i.e. the types a
    /// @ref field may use to name its values.
    template < typename T >
    concept opt_enum = std::is_same_v<T, no_enum> || std::is_scoped_enum_v<T>;

    /// @brief Checks that a field is non-empty and fits inside its register's
    /// word, i.e. `Width > 0` and `Offset + Width <= number of bits in the word`.
    template < typename Reg, std::size_t Offset, std::size_t Width >
    concept valid_field =
        Width > 0
        && Offset + Width <= static_cast<std::size_t>(std::numeric_limits<typename Reg::word>::digits)
    ;

    /// @brief A bit field of a register whose values are named by an enum.
    ///
    /// A purely static, compile-time description of where the field lives in
    /// its register and how to move values in and out of a register image.
    ///
    /// @tparam Reg    The register the field belongs to (a @ref register_type).
    /// @tparam Offset Index of the field's least significant bit.
    /// @tparam Width  Number of bits in the field.
    /// @tparam Access How the field may be accessed.
    /// @tparam Enum   Scoped enum naming the field's values.
    ///
    /// @note Rejected at compile time (via @ref valid_field) if it does not fit
    /// in the register's word.
    template <
        register_type Reg,
        std::size_t Offset,
        std::size_t Width,
        access Access,
        opt_enum Enum
    > requires valid_field<Reg, Offset, Width>
    struct field
    {
        /// Integer type of the owning register.
        using word       = typename Reg::word;
        using value_type = std::conditional_t<std::is_same_v<Enum, no_enum>, word, Enum>;

        /// Index of the field's least significant bit.
        static constexpr std::size_t kOffset = Offset;

        /// Number of bits in the field.
        static constexpr std::size_t kWidth  = Width;

        /// Access type of the field.
        static constexpr access kAccess      = Access;

        /// Mask with the low `Width` bits set, not shifted into position.
        /// `Width == digits` is safe because the shift amount is then zero.
        static constexpr word kValueMask = static_cast<word>(
            std::numeric_limits<word>::max() >> (std::numeric_limits<word>::digits - Width));

        /// Mask of the field's bits in their position within the register.
        static constexpr word kMask = static_cast<word>(kValueMask << Offset);

        static constexpr word encode(value_type v) noexcept requires writable_v<kAccess>
        { return static_cast<word>((static_cast<word>(v) & kValueMask) << Offset); }

        static constexpr value_type extract(word r) noexcept requires readable_v<kAccess>
        { return static_cast<value_type>(static_cast<word>((r & kMask) >> Offset)); }

        static constexpr word insert(word r, value_type v) noexcept requires writable_v<kAccess>
        { return static_cast<word>((r & static_cast<word>(~kMask)) | encode(v)); }

        template <value_type V> requires (static_cast<word>(V) <= kValueMask)
        static constexpr word encode() noexcept requires writable_v<kAccess>
        { return static_cast<word>(static_cast<word>(V) << Offset); }
    };
}
