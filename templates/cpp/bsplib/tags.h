#pragma once 

#include <concepts>

namespace bsp 
{
    struct register_tag { };
    struct register_array_tag{ };
    struct bitfield_tag { };
    
    template < typename T >
    concept is_register = std::derived_from<T, register_tag>;

    template < typename T >
    concept is_register_array = std::derived_from<T, register_array_tag>;

    template < typename T >
    concept is_bitfield = std::derived_from<T, bitfield_tag>;
}
