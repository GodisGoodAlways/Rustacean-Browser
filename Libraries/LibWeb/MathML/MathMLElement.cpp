/*
 * Copyright (c) 2023, Jonah Shafran <jonahshafran@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/MathML/MathMLElement.h>

namespace Web::MathML {

MathMLElement::~MathMLElement() = default;

MathMLElement::MathMLElement(DOM::VtableProbe probe)
    : DOM::Element(probe)
{
}

MathMLElement::MathMLElement(DOM::RustMadePrefix prefix)
    : DOM::Element(prefix)
{
}

void MathMLElement::attribute_changed(Utf16FlyString const& local_name, Optional<Utf16String> const& old_value, Optional<Utf16String> const& value, Optional<Utf16FlyString> const& namespace_)
{
    Base::attribute_changed(local_name, old_value, value, namespace_);
    HTMLOrSVGOrMathMLElement::attribute_changed(local_name, old_value, value, namespace_);
}

void MathMLElement::run_cxx_insertion_steps()
{
    HTMLOrSVGOrMathMLElement::inserted();
}

}
