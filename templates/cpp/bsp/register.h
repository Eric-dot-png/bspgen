#pragma once

#include "utility.h"
#include "tags.h"
#include "bitfield.h"

namespace bsp 
{
    template < 
        addressable Parent, 
        uint Word, 
        std::uint32_t Offset, 
        access Access,
        Word ResetValue
    >
    struct register_t : public register_tag
    {
        using word = Word; ///< Word Alias 

        /// Address of this register
        static constexpr auto kAddress = derived_address_v<Parent, Offset>;

        /// Access permissions for this register
        static constexpr auto kAccess = Access;

        /// Value that the register resets to 
        static constexpr auto kResetValue = ResetValue;
    };    
    
    template < addressable Parent, uint Word, std::uint32_t Offset, 
               access Access, Word ResetValue, std::size_t Dim>
    struct register_array_t 
    {
        /// Address of the first element of the register array
        static constexpr auto kAddress = derived_address_v<Parent, Offset>;
    
        /// Access of the registers inside of this array
        static constexpr auto kAccess = Access;

        /// Reset value of the registers inside of this array
        static constexpr auto kResetValue = ResetValue;

        /// Accessor of the register at a templated index 
        template < std::size_t Index > requires (Index < Dim)
        using at = register_t<
            register_array_t, 
            Word, 
            sizeof(Word) * Index, 
            kAccess, 
            kResetValue
        >;

        /// Field alias for a specific register at an index to make 
        /// constructing fields for register arrays easier
        template < 
            std::size_t Index,
            std::uint32_t BitOffset,
            std::uint32_t BitLength,
            access BitFieldAccess,
            bitfield_value_type Enumeration = no_enum
        > requires (Index < Dim)
        using field = bitfield_t<
            at<Index>,
            BitOffset,
            BitLength,
            BitFieldAccess,
            Enumeration
        >;
    };


}
