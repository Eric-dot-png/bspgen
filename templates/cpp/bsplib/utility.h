#pragma once 

#include <cstdint>
#include <concepts>

namespace bsp 
{
    template < typename T >
    inline constexpr std::uint32_t bit_sizeof = sizeof(T) * 8UL;

    template < typename T >
    concept register_word = std::same_as<T, std::uint8_t> || 
                            std::same_as<T, std::uint16_t> ||
                            std::same_as<T, std::uint32_t> ||
                            std::same_as<T, std::uint64_t>;

    template < typename T >
    concept addressable = requires {
        { T::kAddress } -> std::convertible_to<std::uintptr_t>;
    };

    template < addressable T > 
    inline constexpr std::uintptr_t address_of_v = T::kAddress;

    template < addressable Parent, std::uint32_t Offset >
    inline constexpr std::uintptr_t derived_address_v = Parent::kAddress + Offset;

    enum class access { read , read_write, read_write_once, write_once, write };

    template < typename T >
    concept accessible = requires {
        { T::kAccess } -> std::convertible_to<access>;
    };

    template < access Access >
    inline constexpr bool readable_v = Access == access::read 
                                    || Access == access::read_write
                                    || Access == access::read_write_once;

    template < access Access >
    inline constexpr bool writable_v = Access == access::read_write
                                    || Access == access::read_write_once
                                    || Access == access::write_once
                                    || Access == access::write;

    template < accessible T >
    inline constexpr bool type_readable_v = readable_v<T::kAccess>;

    template < accessible T >
    inline constexpr bool type_writable_v = writable_v<T::kAccess>;

    template < addressable Parent, std::uint32_t Offset >
    struct scope 
    { 
        static constexpr auto kAddress = bsp::derived_address_v<Parent, Offset>;
    };
}   
