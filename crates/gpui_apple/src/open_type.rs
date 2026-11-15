use core_foundation::{
    array::{
        CFArray, CFArrayAppendValue, CFArrayCreateMutable, CFMutableArrayRef, kCFTypeArrayCallBacks,
    },
    base::{CFRelease, TCFType, kCFAllocatorDefault},
    dictionary::{
        CFDictionaryCreate, kCFTypeDictionaryKeyCallBacks, kCFTypeDictionaryValueCallBacks,
    },
    number::CFNumber,
    string::CFString,
};
use core_foundation_sys::locale::CFLocaleCopyPreferredLanguages;
use core_text::font_descriptor::{
    TraitAccessors, kCTFontFamilyNameAttribute, kCTFontItalicTrait, kCTFontSlantTrait,
    kCTFontTraitsAttribute, kCTFontWeightTrait,
};
use core_text::{
    font::{CTFont, cascade_list_for_languages},
    font_descriptor::{
        CTFontDescriptor, CTFontDescriptorCreateWithAttributes, kCTFontCascadeListAttribute,
        kCTFontFeatureSettingsAttribute,
    },
};
use font_kit::font::Font as FontKitFont;
use gpui::{FontFallbacks, FontFeatures, FontVariations};
use objc2_core_text::{kCTFontOpenTypeFeatureTag, kCTFontOpenTypeFeatureValue};

pub fn apply_features_and_fallbacks(
    font: &mut FontKitFont,
    features: &FontFeatures,
    fallbacks: Option<&FontFallbacks>,
) -> anyhow::Result<()> {
    unsafe {
        let mut keys = vec![kCTFontFeatureSettingsAttribute];
        let mut values = vec![generate_feature_array(features)];
        if let Some(fallbacks) = fallbacks
            && !fallbacks.fallback_list().is_empty()
        {
            keys.push(kCTFontCascadeListAttribute);
            values.push(generate_fallback_array(fallbacks, font));
        }
        let attrs = CFDictionaryCreate(
            kCFAllocatorDefault,
            keys.as_ptr() as _,
            values.as_ptr() as _,
            keys.len() as isize,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );

        for value in &values {
            CFRelease(*value as _);
        }

        let new_descriptor = CTFontDescriptorCreateWithAttributes(attrs);
        CFRelease(attrs as _);
        let new_descriptor = CTFontDescriptor::wrap_under_create_rule(new_descriptor);
        // font-kit uses the older core-text wrappers. Borrow the same CF objects
        // for the generated API, then transfer its create-rule ownership back.
        let native_font = font.native_font();
        let generated_font = &*native_font
            .as_concrete_TypeRef()
            .cast::<objc2_core_text::CTFont>();
        let descriptor = &*new_descriptor
            .as_concrete_TypeRef()
            .cast::<objc2_core_text::CTFontDescriptor>();
        let new_font = generated_font.copy_with_attributes(0.0, std::ptr::null(), Some(descriptor));
        let new_font = CTFont::wrap_under_create_rule(
            objc2_core_foundation::CFRetained::into_raw(new_font)
                .as_ptr()
                .cast(),
        );
        *font = font_kit::font::Font::from_native_font(&new_font);

        Ok(())
    }
}

fn generate_feature_array(features: &FontFeatures) -> CFMutableArrayRef {
    unsafe {
        let feature_array = CFArrayCreateMutable(kCFAllocatorDefault, 0, &kCFTypeArrayCallBacks);
        for (tag, value) in features.tag_value_list() {
            let keys = [
                kCTFontOpenTypeFeatureTag as *const _,
                kCTFontOpenTypeFeatureValue as *const _,
            ];
            let tag = CFString::new(tag);
            let value = CFNumber::from(*value as i32);
            let values = [tag.as_CFTypeRef(), value.as_CFTypeRef()];
            let dict = CFDictionaryCreate(
                kCFAllocatorDefault,
                &keys as *const _ as _,
                &values as *const _ as _,
                2,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            CFArrayAppendValue(feature_array, dict as _);
            CFRelease(dict as _);
        }
        feature_array
    }
}

fn generate_fallback_array(fallbacks: &FontFallbacks, font: &mut FontKitFont) -> CFMutableArrayRef {
    unsafe {
        let symbolic_traits = font.native_font().symbolic_traits();
        let all_traits = font.native_font().all_traits();

        let fallback_array = CFArrayCreateMutable(kCFAllocatorDefault, 0, &kCFTypeArrayCallBacks);
        for user_fallback in fallbacks.fallback_list() {
            let name = CFString::from(user_fallback.as_str());

            let traits_keys = [kCTFontWeightTrait, kCTFontSlantTrait];
            let weight_value = CFNumber::from(all_traits.normalized_weight());
            let slant_value = CFNumber::from(if (symbolic_traits & kCTFontItalicTrait) != 0 {
                1.0
            } else {
                0.0
            });
            let traits_values = [weight_value.as_CFTypeRef(), slant_value.as_CFTypeRef()];
            let traits = CFDictionaryCreate(
                kCFAllocatorDefault,
                &traits_keys as *const _ as _,
                &traits_values as *const _ as _,
                traits_keys.len() as isize,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            drop(weight_value);
            drop(slant_value);

            let attr_keys = [kCTFontFamilyNameAttribute, kCTFontTraitsAttribute];
            let attr_values = [name.as_CFTypeRef(), traits as _];
            let attrs = CFDictionaryCreate(
                kCFAllocatorDefault,
                &attr_keys as *const _ as _,
                &attr_values as *const _ as _,
                attr_keys.len() as isize,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            CFRelease(traits as _);

            let fallback_desc = CTFontDescriptorCreateWithAttributes(attrs);
            CFRelease(attrs as _);

            CFArrayAppendValue(fallback_array, fallback_desc as _);
            CFRelease(fallback_desc as _);
        }

        append_system_fallbacks(fallback_array, &font.native_font());
        fallback_array
    }
}

fn append_system_fallbacks(fallback_array: CFMutableArrayRef, font: &CTFont) {
    unsafe {
        let preferred_languages: CFArray<CFString> =
            CFArray::wrap_under_create_rule(CFLocaleCopyPreferredLanguages());

        let default_fallbacks = cascade_list_for_languages(font, &preferred_languages);

        for desc in default_fallbacks
            .iter()
            .filter(|desc| desc.font_path().is_some())
        {
            CFArrayAppendValue(fallback_array, desc.as_concrete_TypeRef() as _);
        }
    }
}

/// Applies CSS-compatible design coordinates while retaining the selected font face.
pub fn apply_variations(font: &mut FontKitFont, variations: &FontVariations) -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use core_foundation::dictionary::CFDictionary;
    if variations.is_empty() {
        return Ok(());
    }
    let native = font.native_font();
    let Some(axes) = native.get_variation_axes() else {
        // Static faces retain their ordinary weight/style selection.
        return Ok(());
    };
    let mut values = Vec::new();
    let mut expected = Vec::new();
    for (requested_axis, value) in variations.iter() {
        let tag = i64::from(requested_axis.tag());
        let Some(axis) = axes
            .iter()
            .find(|axis| unsafe {
                axis.find(
                    objc2_core_text::kCTFontVariationAxisIdentifierKey as *const _
                        as core_foundation::string::CFStringRef,
                )
                .and_then(|n| n.downcast::<CFNumber>())
                .and_then(|n| n.to_i64())
                    == Some(tag)
            })
        else {
            // An unsupported axis has no effect on this face or the supported axes.
            continue;
        };
        let read = |key: &objc2_core_foundation::CFString| -> anyhow::Result<f64> {
            axis.find(key as *const _ as core_foundation::string::CFStringRef)
                .and_then(|n| n.downcast::<CFNumber>())
                .and_then(|n| n.to_f64())
                .context("CoreText axis metadata must contain a numeric bound")
        };
        let min = read(unsafe { objc2_core_text::kCTFontVariationAxisMinimumValueKey })?;
        let max = read(unsafe { objc2_core_text::kCTFontVariationAxisMaximumValueKey })?;
        let default = read(unsafe { objc2_core_text::kCTFontVariationAxisDefaultValueKey })?;
        ensure!(
            value.is_finite() && min.is_finite() && max.is_finite() && min <= max,
            "Font {} axis {:#010x} has invalid coordinates: requested {}, range {}..={}",
            native.postscript_name(), tag, value, min, max
        );
        let value = f64::from(value).clamp(min, max);
        values.push((CFNumber::from(tag), CFNumber::from(value)));
        expected.push((tag, value, default));
    }
    if values.is_empty() {
        return Ok(());
    }
    let coordinates = CFDictionary::from_CFType_pairs(&values);
    let key = unsafe {
        CFString::wrap_under_get_rule(core_text::font_descriptor::kCTFontVariationAttribute)
    };
    let attrs = CFDictionary::from_CFType_pairs(&[(key, coordinates.as_CFType())]);
    let descriptor = core_text::font_descriptor::new_from_attributes(&attrs);
    unsafe {
        let generated_font = &*native
            .as_concrete_TypeRef()
            .cast::<objc2_core_text::CTFont>();
        let descriptor = &*descriptor
            .as_concrete_TypeRef()
            .cast::<objc2_core_text::CTFontDescriptor>();
        let varied = generated_font.copy_with_attributes(0., std::ptr::null(), Some(descriptor));
        let varied = CTFont::wrap_under_create_rule(
            objc2_core_foundation::CFRetained::into_raw(varied)
                .as_ptr()
                .cast(),
        );
        let generated = &*varied
            .as_concrete_TypeRef()
            .cast::<objc2_core_text::CTFont>();
        let actual = generated
            .variation()
            .context("CoreText did not retain the requested variable font")?;
        let actual: CFDictionary<CFNumber, CFNumber> = CFDictionary::wrap_under_get_rule(
            (&*actual as *const objc2_core_foundation::CFDictionary).cast(),
        );
        for (tag, requested, default) in expected {
            // CoreText omits coordinates equal to the declared axis default.
            let applied = actual
                .find(&CFNumber::from(tag))
                .map(|number| {
                    number
                        .to_f64()
                        .context("CoreText returned a non-numeric variation coordinate")
                })
                .transpose()?
                .unwrap_or(default);
            ensure!(
                (requested - applied).abs() <= 0.0001 * (1. + requested.abs()),
                "CoreText ignored axis {:#010x}: requested {}, applied {}",
                tag,
                requested,
                applied
            );
        }
        *font = FontKitFont::from_native_font(&varied);
    }
    Ok(())
}
