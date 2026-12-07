#pragma once 

#include "bitfield.h"
#include "utility.h"

#include <tuple>

namespace bsp 
{
    template < bool PcTesting, is_register Parent >
    auto& get_word() noexcept
    {
        using word = typename Parent::word;

        if constexpr (PcTesting) 
        {
            using cv_word = std::conditional_t<
                type_writable_v<Parent>, 
                word, 
                const word
            >;

            static cv_word _debug_word { Parent::kResetValue }; // @TODO reset value
            return _debug_word;
        }
        else
        {
            using cv_word = std::conditional_t<
                type_writable_v<Parent>,
                volatile word,
                const volatile word
            >;

            return *reinterpret_cast<cv_word*>(address_of_v<Parent>);
        }
    }   

    template < bool PcTesting, is_bitfield Field >
        requires (
            type_readable_v<Field> && 
            type_readable_v<typename Field::parent> 
        )
    [[nodiscard]] auto read() noexcept 
    {
        using word = typename Field::parent::word;
        word read_word = get_word<PcTesting, typename Field::parent>();
        return Field::decode(read_word);
    }
    
    template < bool PcTesting, is_bitfield... Fields >
        requires (
            sizeof...(Fields) > 1 && 
            same_bitfield_parent_v<Fields...> &&
            (type_readable_v<Fields> && ... ) &&
            type_readable_v<common_bitfield_parent_t<Fields...>>
        )
    [[nodiscard]] auto read() noexcept 
    {
        using parent = common_bitfield_parent_t<Fields...>;
        using word = typename parent::word;
        word read_word = get_word<PcTesting, parent>();
        return std::make_tuple(Fields::decode(read_word)...);
    }

    template < bool PcTesting, is_bitfield ... Fields >
        requires(
            sizeof...(Fields) > 0 &&
            same_bitfield_parent_v<Fields...> &&
            (type_writable_v<Fields> && ...) &&
            (type_writable_v<common_bitfield_parent_t<Fields...>>)
        )
    void write(typename Fields::value_type... values) {
        using parent = common_bitfield_parent_t<Fields...>;
        using word = typename parent::word;
        word set_word = (Fields::encode(values) | ... );
        get_word<PcTesting, parent>() = set_word;
    }

    template < bool PcTesting, is_bitfield ... Fields >
        requires(
            sizeof...(Fields) > 0 &&
            same_bitfield_parent_v<Fields...> && 
            (type_readable_v<Fields> && ...) && 
            (type_readable_v<common_bitfield_parent_t<Fields...>>) &&
            (type_writable_v<Fields> && ...) && 
            (type_writable_v<common_bitfield_parent_t<Fields...>>)
        )
    void rmw(typename Fields::value_type... values) {
        using parent = common_bitfield_parent_t<Fields...>;
        using word = typename parent::word;
        static constexpr word kInvMask = (Fields::kInvMask & ...);

        word read_word = get_word<PcTesting, parent>();
        word set_word = (read_word & kInvMask) | (Fields::encode(values) | ...);
        get_word<PcTesting, parent>() = set_word;
    }


};
