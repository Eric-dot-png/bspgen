#pragma once 

#include "utility.h"

namespace bsp 
{
    template < 
        addressable Parent, 
        template < addressable, std::uint32_t > typename Cluster,
        std::uint32_t Offset, 
        std::size_t Stride, 
        std::size_t Dim 
    >
    struct cluster_array_t 
    {
        static constexpr auto kAddress = derived_address_v<Parent, Offset>;

        template < std::size_t Index > requires ( Index < Dim )
        using at = Cluster <
            cluster_array_t,
            Stride * Index
        >;
    };
};
