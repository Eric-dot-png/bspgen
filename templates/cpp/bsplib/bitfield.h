#pragma once 

#include "utility.h"
#include "tags.h"

#include <type_traits>
#include <cstdint>
#include <concepts>
#include <cstddef>

namespace bsp 
{ 
    struct no_enum { };

    template < typename T >
    concept bitfield_value_type = std::same_as<T, no_enum> || std::is_enum_v<T>;

    template < 
        typename Parent,
        std::uint32_t BitOffset,
        std::uint32_t BitLength,
        access Access,
        bitfield_value_type ReadEnum = no_enum,
        bitfield_value_type WriteEnum = ReadEnum
    >
    struct bitfield_t : public bitfield_tag
    {
        // Checked in the body rather than the template header: bitfields are
        // declared inside the parent register, which is incomplete there.
        static_assert(is_register<Parent>);
        static_assert(
            BitLength <= bit_sizeof<typename Parent::word> &&
            BitLength > 0 &&
            BitOffset + BitLength <= bit_sizeof<typename Parent::word>
        );

        using parent = Parent;

        using word = Parent::word;

        using read_type = std::conditional_t<
            std::same_as<ReadEnum, no_enum>, typename Parent::word, ReadEnum
        >;
        
        using write_type = std::conditional_t<
            std::same_as<WriteEnum, no_enum>, typename Parent::word, WriteEnum 
        >;

        
        static constexpr std::uint32_t kBitOffset = BitOffset;
        static constexpr std::uint32_t kBitLength = BitLength;
        static constexpr access        kAccess    = Access;
        static constexpr word          kMask      = static_cast<word>(
            BitLength == bit_sizeof<typename Parent::word>
            ? ~word{0}
            : ((word{1} << BitLength) - 1) << BitOffset
        );

        static constexpr word          kInvMask   = static_cast<word>(~kMask);

        [[nodiscard]] static constexpr word encode(write_type value) noexcept {
            return (static_cast<word>(value) << kBitOffset) & kMask;
        }

        [[nodiscard]] static constexpr read_type decode(word register_value) noexcept {
            return static_cast<read_type>(
                (register_value & kMask) >> kBitOffset
            );
        }
    };

    template <
        typename Parent,
        std::uint32_t FieldBitOffset,
        std::uint32_t FieldBitLength,
        access FieldAccess,
        std::size_t Dim,
        std::size_t FieldStride,
        bitfield_value_type FieldReadEnum = no_enum,
        bitfield_value_type FieldWriteEnum = FieldReadEnum
    >
    struct bitfield_array_t 
    {
        template < std::size_t Index > requires (Index < Dim) 
        using at = bitfield_t<
            Parent,
            FieldBitOffset + Index * FieldStride, 
            FieldBitLength,
            FieldAccess,
            FieldReadEnum,
            FieldWriteEnum
        >;
    };

    template < is_bitfield... Fields >
    struct same_bitfield_parent : std::true_type{ };

    template < is_bitfield Head, is_bitfield... Tail >
    struct same_bitfield_parent<Head, Tail...> : 
        std::conditional_t<
            (std::same_as<typename Head::parent, typename Tail::parent> && ...),
            std::true_type, 
            std::false_type
        >
    { };

    template < is_bitfield... Fields >
    inline constexpr bool same_bitfield_parent_v = 
        same_bitfield_parent<Fields...>::value;
    

    template < is_bitfield... Fields >
    struct common_bitfield_parent;

    template < is_bitfield Head, is_bitfield... Tail> 
    struct common_bitfield_parent<Head, Tail...> { using type = typename Head::parent; };

    template < is_bitfield... Fields >
        requires (sizeof...(Fields) >= 1 && same_bitfield_parent_v<Fields...>)
    using common_bitfield_parent_t = common_bitfield_parent<Fields...>::type;
}
