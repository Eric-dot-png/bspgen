#pragma once 

#include <concepts>

namespace bsp 
{
    struct register_tag { };
    struct bitfield_tag { };
    
    template < typename T >
    concept is_register = std::derived_from<T, register_tag>;

    template < typename T >
    concept is_bitfield = std::derived_from<T, bitfield_tag>;
};
