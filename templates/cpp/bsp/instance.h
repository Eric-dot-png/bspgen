#pragma once 

#include <cstdint>

namespace bsp 
{
    template < std::uintptr_t Base >
    struct instance { static constexpr auto kAddress = Base; };
}
